use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use hom_application::{SyncState, TrackerApplication, TrackerSnapshot};
use hom_domain::{AchievementId, CategoryId, LiveContext};
use tracing::{error, info};

/// Commands sent from the egui UI thread to the background application worker.
#[derive(Debug)]
pub enum UiCommand {
    SyncNow,
    SaveApiKey(String),
    ClearApiKey,
    SetDemoMode(bool),
    ToggleFavorite(AchievementId),
    SetCategoryGoal(CategoryId, Option<u32>),
    SetAutoSyncSeconds(u64),
    Shutdown,
}

/// Events pushed from the background worker back to the egui UI thread.
#[derive(Debug)]
pub enum WorkerEvent {
    Snapshot(Box<TrackerSnapshot>),
    LiveContextUpdated(LiveContext),
    SyncStarted,
    ToastInfo(String),
    ToastError(String),
}

/// Handle owned by the UI to communicate asynchronously with [`TrackerApplication`].
#[derive(Debug)]
pub struct WorkerHandle {
    cmd_tx: Sender<UiCommand>,
    evt_rx: Receiver<WorkerEvent>,
}

impl WorkerHandle {
    pub fn spawn(
        mut app: TrackerApplication,
        egui_ctx: egui::Context,
    ) -> (Self, TrackerSnapshot) {
        let initial_snapshot = app.snapshot();
        let (cmd_tx, cmd_rx) = mpsc::channel::<UiCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

        thread::Builder::new()
            .name("hom-worker".to_owned())
            .spawn(move || {
                run_worker_loop(&mut app, &cmd_rx, &evt_tx, &egui_ctx);
            })
            .expect("failed to spawn hom-worker thread");

        (Self { cmd_tx, evt_rx }, initial_snapshot)
    }

    pub fn send(&self, cmd: UiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        while let Ok(evt) = self.evt_rx.try_recv() {
            events.push(evt);
        }
        events
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(UiCommand::Shutdown);
    }
}

fn run_worker_loop(
    app: &mut TrackerApplication,
    cmd_rx: &Receiver<UiCommand>,
    evt_tx: &Sender<WorkerEvent>,
    egui_ctx: &egui::Context,
) {
    let mut last_sync = Instant::now();
    let mut last_live_poll = Instant::now();

    // Perform an initial sync automatically if an API key is already configured
    let initial = app.snapshot();
    if initial.prefs.api_key.is_some() && !initial.prefs.demo_mode {
        trigger_sync(app, evt_tx, egui_ctx);
        last_sync = Instant::now();
    }

    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(250)) {
            Ok(UiCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                info!("hom-worker shutting down");
                break;
            }
            Ok(cmd) => {
                handle_command(app, cmd, evt_tx, egui_ctx, &mut last_sync);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }

        // Poll MumbleLink every 1s (local shared memory, zero network overhead)
        if last_live_poll.elapsed() >= Duration::from_secs(1) {
            let live = app.poll_live_context();
            let _ = evt_tx.send(WorkerEvent::LiveContextUpdated(live));
            egui_ctx.request_repaint();
            last_live_poll = Instant::now();
        }

        // Periodic GW2 API sync according to user interval (default 180s)
        let snap = app.snapshot();
        let interval = Duration::from_secs(snap.prefs.auto_sync_seconds.max(60));
        if snap.prefs.api_key.is_some()
            && !snap.prefs.demo_mode
            && last_sync.elapsed() >= interval
        {
            trigger_sync(app, evt_tx, egui_ctx);
            last_sync = Instant::now();
        }
    }
}

fn handle_command(
    app: &mut TrackerApplication,
    cmd: UiCommand,
    evt_tx: &Sender<WorkerEvent>,
    egui_ctx: &egui::Context,
    last_sync: &mut Instant,
) {
    match cmd {
        UiCommand::SyncNow => {
            trigger_sync(app, evt_tx, egui_ctx);
            *last_sync = Instant::now();
        }
        UiCommand::SaveApiKey(raw) => {
            let _ = evt_tx.send(WorkerEvent::SyncStarted);
            egui_ctx.request_repaint();
            match app.set_api_key(&raw) {
                Ok(info) => {
                    let _ = evt_tx.send(WorkerEvent::ToastInfo(format!(
                        "Clé API vérifiée ({}) — synchronisation en cours...",
                        info.name
                    )));
                    trigger_sync(app, evt_tx, egui_ctx);
                    *last_sync = Instant::now();
                }
                Err(err) => {
                    error!("SaveApiKey failed: {err}");
                    let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
                    let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(app.snapshot())));
                }
            }
        }
        UiCommand::ClearApiKey => match app.clear_api_key() {
            Ok(snap) => {
                let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
                let _ = evt_tx.send(WorkerEvent::ToastInfo("Clé API supprimée.".to_owned()));
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            }
        },
        UiCommand::SetDemoMode(enabled) => match app.set_demo_mode(enabled) {
            Ok(snap) => {
                let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
                let msg = if enabled {
                    "Mode Démo activé (progression simulée)."
                } else {
                    "Mode Démo désactivé."
                };
                let _ = evt_tx.send(WorkerEvent::ToastInfo(msg.to_owned()));
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            }
        },
        UiCommand::ToggleFavorite(id) => match app.toggle_favorite(id) {
            Ok(snap) => {
                let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            }
        },
        UiCommand::SetCategoryGoal(cat_id, target) => match app.set_category_goal(cat_id, target) {
            Ok(snap) => {
                let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            }
        },
        UiCommand::SetAutoSyncSeconds(sec) => match app.set_auto_sync_seconds(sec) {
            Ok(snap) => {
                let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
            }
            Err(err) => {
                let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            }
        },
        UiCommand::Shutdown => {}
    }
    egui_ctx.request_repaint();
}

fn trigger_sync(
    app: &mut TrackerApplication,
    evt_tx: &Sender<WorkerEvent>,
    egui_ctx: &egui::Context,
) {
    let _ = evt_tx.send(WorkerEvent::SyncStarted);
    egui_ctx.request_repaint();

    match app.sync_progress() {
        Ok(snap) => {
            if matches!(snap.sync_state, SyncState::Synced { .. }) {
                let _ = evt_tx.send(WorkerEvent::ToastInfo(
                    "Progression synchronisée depuis l'API GW2.".to_owned(),
                ));
            }
            let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(snap)));
        }
        Err(err) => {
            error!("Sync failed: {err}");
            let _ = evt_tx.send(WorkerEvent::ToastError(err.to_string()));
            let _ = evt_tx.send(WorkerEvent::Snapshot(Box::new(app.snapshot())));
        }
    }
    egui_ctx.request_repaint();
}

/// Helper to cleanly bootstrap the infrastructure adapters + application facade.
pub fn build_application() -> Result<TrackerApplication, hom_application::ApplicationError> {
    let gw2_port = Arc::new(
        hom_infrastructure::Gw2ApiAdapter::new("fr")
            .map_err(hom_application::ApplicationError::Gw2Api)?,
    );
    let telemetry_port = Arc::new(hom_infrastructure::MumbleLinkAdapter::new());
    let prefs_repo = Arc::new(
        hom_infrastructure::JsonUserPreferencesRepository::default_location()
            .map_err(hom_application::ApplicationError::Persistence)?,
    );
    let catalog_repo = Arc::new(hom_infrastructure::EmbeddedCuratedCatalogRepository::new());

    TrackerApplication::bootstrap(gw2_port, telemetry_port, prefs_repo, catalog_repo)
}
