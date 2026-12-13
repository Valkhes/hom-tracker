use std::time::{Duration, Instant};

use egui::RichText;
use hom_application::{SyncState, TrackerSnapshot};

use crate::runtime::{UiCommand, WorkerEvent, WorkerHandle};
use crate::theme::{self, BG_PANEL, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, WARNING};
use crate::ui::focus_view::FocusViewState;
use crate::ui::settings_view::SettingsViewState;
use crate::ui::tracker_view::TrackerViewState;
use crate::ui::{dashboard, focus_view, settings_view, tracker_view};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Dashboard,
    Focus,
    Tracker,
    Settings,
}

#[derive(Debug)]
struct ToastMessage {
    text: String,
    is_error: bool,
    created_at: Instant,
}

pub struct HomTrackerApp {
    worker: WorkerHandle,
    snapshot: TrackerSnapshot,
    active_tab: ActiveTab,
    is_syncing: bool,
    focus_state: FocusViewState,
    tracker_state: TrackerViewState,
    settings_state: SettingsViewState,
    toast: Option<ToastMessage>,
}

impl std::fmt::Debug for HomTrackerApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HomTrackerApp")
            .field("active_tab", &self.active_tab)
            .field("is_syncing", &self.is_syncing)
            .finish_non_exhaustive()
    }
}

impl HomTrackerApp {
    #[must_use]
    pub fn new(worker: WorkerHandle, initial_snapshot: TrackerSnapshot) -> Self {
        Self {
            worker,
            snapshot: initial_snapshot,
            active_tab: ActiveTab::Dashboard,
            is_syncing: false,
            focus_state: FocusViewState::default(),
            tracker_state: TrackerViewState::default(),
            settings_state: SettingsViewState::default(),
            toast: None,
        }
    }

    fn process_worker_events(&mut self) {
        for event in self.worker.drain_events() {
            match event {
                WorkerEvent::Snapshot(snap) => {
                    self.snapshot = *snap;
                    self.is_syncing = false;
                }
                WorkerEvent::LiveContextUpdated(live) => {
                    self.snapshot.live = live;
                }
                WorkerEvent::SyncStarted => {
                    self.is_syncing = true;
                }
                WorkerEvent::ToastInfo(text) => {
                    self.toast = Some(ToastMessage {
                        text,
                        is_error: false,
                        created_at: Instant::now(),
                    });
                }
                WorkerEvent::ToastError(text) => {
                    self.is_syncing = false;
                    self.toast = Some(ToastMessage {
                        text,
                        is_error: true,
                        created_at: Instant::now(),
                    });
                }
            }
        }

        if let Some(toast) = &self.toast
            && toast.created_at.elapsed() > Duration::from_secs(6)
        {
            self.toast = None;
        }
    }
}

impl eframe::App for HomTrackerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_worker_events();

        // Top bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::NONE
                    .fill(BG_PANEL)
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("🏛 HoM Tracker")
                            .size(18.0)
                            .strong()
                            .color(GOLD),
                    );
                    ui.label(
                        RichText::new("GW2 -> GW3")
                            .size(12.0)
                            .color(PRISMATIC),
                    );

                    ui.separator();

                    // Live MumbleLink status indicator
                    if self.snapshot.live.game_running {
                        let label = match (
                            &self.snapshot.live.character_name,
                            self.snapshot.live.current_mode,
                        ) {
                            (Some(name), Some(mode)) => {
                                format!("LIVE : {name} ({})", mode.label_fr())
                            }
                            _ => "LIVE : GW2 détecté".to_owned(),
                        };
                        theme::badge(ui, &label, SUCCESS);
                    } else {
                        theme::badge(ui, "GW2 hors ligne", TEXT_MUTED);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_label = if self.is_syncing {
                            "⏳ Synchro..."
                        } else {
                            "🔄 Synchroniser"
                        };
                        if ui
                            .add_enabled(!self.is_syncing, egui::Button::new(btn_label))
                            .clicked()
                        {
                            self.worker.send(UiCommand::SyncNow);
                        }

                        match &self.snapshot.sync_state {
                            SyncState::Synced { at, account_label } => {
                                let local_time = at.with_timezone(&chrono::Local);
                                ui.label(
                                    RichText::new(format!(
                                        "{account_label} • MàJ {}",
                                        local_time.format("%H:%M:%S")
                                    ))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            }
                            SyncState::DemoMode => {
                                theme::badge(ui, "MODE DÉMO", PRISMATIC);
                            }
                            SyncState::Error(msg) => {
                                theme::badge(ui, "ERREUR API", DANGER);
                                ui.label(RichText::new(msg).size(11.5).color(DANGER));
                            }
                            SyncState::Syncing => {
                                ui.label(RichText::new("Synchronisation...").color(PRISMATIC));
                            }
                            SyncState::Idle => {
                                ui.label(
                                    RichText::new("Non synchronisé").size(12.0).color(TEXT_MUTED),
                                );
                            }
                        }
                    });
                });
            });

        // Left navigation sidebar
        egui::SidePanel::left("nav_sidebar")
            .exact_width(195.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                nav_button(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Dashboard,
                    "📊 Vue d'ensemble",
                );
                nav_button(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Focus,
                    "🎯 Quoi focus",
                );
                nav_button(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Tracker,
                    "📜 Tous les succès",
                );
                nav_button(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Settings,
                    "⚙ Paramètres",
                );

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new("Raccourcis").size(12.0).color(TEXT_MUTED));
                if ui.button("🌐 Portail GW3 HoM").clicked() {
                    let _ = open::that("https://hom.guildwars3.com/fr/progress");
                }
                if ui.button("⭐ Favoris uniquement").clicked() {
                    self.tracker_state.state_filter =
                        crate::ui::tracker_view::StateFilter::Favorites;
                    self.active_tab = ActiveTab::Tracker;
                }
                if self.snapshot.hom.meta.total_ready_to_claim > 0
                    && ui
                        .button(
                            RichText::new(format!(
                                "🔔 {} à revendiquer",
                                self.snapshot.hom.meta.total_ready_to_claim
                            ))
                            .color(WARNING),
                        )
                        .clicked()
                {
                    self.tracker_state.state_filter =
                        crate::ui::tracker_view::StateFilter::ReadyToClaim;
                    self.active_tab = ActiveTab::Tracker;
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("Clean Archi + DDD • Rust")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });
            });

        // Main content area
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(toast) = &self.toast {
                let color = if toast.is_error { DANGER } else { SUCCESS };
                theme::card_frame()
                    .stroke(egui::Stroke::new(1.2_f32, color))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&toast.text).color(color).strong());
                    });
                ui.add_space(8.0);
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut go_focus = false;
                    let mut go_settings = false;
                    match self.active_tab {
                        ActiveTab::Dashboard => dashboard::render(
                            ui,
                            &self.snapshot,
                            &self.worker,
                            &mut go_focus,
                            &mut go_settings,
                        ),
                        ActiveTab::Focus => focus_view::render(
                            ui,
                            &self.snapshot,
                            &mut self.focus_state,
                            &self.worker,
                        ),
                        ActiveTab::Tracker => tracker_view::render(
                            ui,
                            &self.snapshot,
                            &mut self.tracker_state,
                            &self.worker,
                        ),
                        ActiveTab::Settings => settings_view::render(
                            ui,
                            &self.snapshot,
                            &mut self.settings_state,
                            &self.worker,
                        ),
                    }
                    if go_focus {
                        self.active_tab = ActiveTab::Focus;
                    }
                    if go_settings {
                        self.active_tab = ActiveTab::Settings;
                    }
                });
        });
    }
}

fn nav_button(ui: &mut egui::Ui, active: &mut ActiveTab, tab: ActiveTab, label: &str) {
    let selected = *active == tab;
    let text = RichText::new(label).size(14.0).color(if selected {
        GOLD
    } else {
        egui::Color32::WHITE
    });
    let btn = egui::Button::new(text)
        .min_size(egui::vec2(ui.available_width(), 34.0))
        .selected(selected);
    if ui.add(btn).clicked() {
        *active = tab;
    }
}
