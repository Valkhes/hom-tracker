use std::time::{Duration, Instant};

use egui::{CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use hom_application::{SyncState, TrackerSnapshot};

use crate::runtime::{UiCommand, WorkerEvent, WorkerHandle};
use crate::theme::{
    self, ACCENT, BG_CANVAS, BG_NAV_ACTIVE, BG_SIDEBAR, BG_TOPBAR, BORDER_SUBTLE, DANGER, GOLD,
    PRISMATIC, SUCCESS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WARNING,
};
use crate::ui::focus_view::FocusViewState;
use crate::ui::settings_view::SettingsViewState;
use crate::ui::tracker_view::{StateFilter, TrackerViewState};
use crate::ui::{dashboard, focus_view, settings_view, tracker_view};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Dashboard,
    Focus,
    Tracker,
    Settings,
}

impl ActiveTab {
    const fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Vue d'ensemble",
            Self::Focus => "Quoi focus",
            Self::Tracker => "Tous les succès",
            Self::Settings => "Paramètres",
        }
    }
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

        // Left Discord / Antigravity Sidebar
        egui::SidePanel::left("nav_sidebar")
            .exact_width(224.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                // Brand block
                ui.horizontal(|ui| {
                    theme::status_dot(ui, GOLD, 10.0);
                    ui.label(
                        RichText::new("HoM Tracker")
                            .size(16.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    theme::pill(ui, "GW3", ACCENT);
                });
                ui.add_space(16.0);

                theme::section_label(ui, "Navigation");
                ui.add_space(6.0);

                let claimable_count = self.snapshot.hom.meta.total_ready_to_claim;
                let fav_count = self.snapshot.prefs.favorites.len() as u32;

                sidebar_nav_item(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Dashboard,
                    "Vue d'ensemble",
                    None,
                );
                sidebar_nav_item(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Focus,
                    "Quoi focus",
                    (claimable_count > 0).then_some((claimable_count, WARNING)),
                );
                sidebar_nav_item(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Tracker,
                    "Tous les succès",
                    (fav_count > 0).then_some((fav_count, GOLD)),
                );
                sidebar_nav_item(
                    ui,
                    &mut self.active_tab,
                    ActiveTab::Settings,
                    "Paramètres",
                    None,
                );

                ui.add_space(18.0);
                theme::section_label(ui, "Raccourcis");
                ui.add_space(6.0);

                if sidebar_action_item(ui, "★  Mes favoris", GOLD) {
                    self.tracker_state.state_filter = StateFilter::Favorites;
                    self.active_tab = ActiveTab::Tracker;
                }
                if claimable_count > 0
                    && sidebar_action_item(
                        ui,
                        &format!("●  {claimable_count} à revendiquer"),
                        WARNING,
                    )
                {
                    self.tracker_state.state_filter = StateFilter::ReadyToClaim;
                    self.active_tab = ActiveTab::Tracker;
                }
                if sidebar_action_item(ui, "Portail GW3 HoM  ↗", TEXT_SECONDARY) {
                    let _ = open::that("https://hom.guildwars3.com/fr/progress");
                }

                // Bottom live telemetry mini-card (Discord user-panel style!)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::NONE
                        .fill(theme::BG_RECESSED)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.snapshot.live.game_running {
                                ui.horizontal(|ui| {
                                    theme::status_dot(ui, SUCCESS, 8.0);
                                    ui.label(
                                        RichText::new(
                                            self.snapshot
                                                .live
                                                .character_name
                                                .as_deref()
                                                .unwrap_or("GW2 actif"),
                                        )
                                        .size(12.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                    );
                                });
                                if let Some(mode) = self.snapshot.live.current_mode {
                                    ui.label(
                                        RichText::new(format!("En jeu • {}", mode.label_fr()))
                                            .size(11.0)
                                            .color(SUCCESS),
                                    );
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    theme::status_dot(ui, TEXT_MUTED, 8.0);
                                    ui.label(
                                        RichText::new("GW2 hors ligne")
                                            .size(12.0)
                                            .strong()
                                            .color(TEXT_SECONDARY),
                                    );
                                });
                                ui.label(
                                    RichText::new("MumbleLink en veille")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                });
            });

        // Clean top header bar (above main canvas)
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::NONE
                    .fill(BG_TOPBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(20, 11)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.active_tab.title())
                            .size(15.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_label = if self.is_syncing {
                            "Synchro..."
                        } else {
                            "↻ Synchroniser"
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
                                        "{account_label}  •  MàJ {}",
                                        local_time.format("%H:%M:%S")
                                    ))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            }
                            SyncState::DemoMode => {
                                theme::status_pill(ui, "MODE DÉMO", PRISMATIC);
                            }
                            SyncState::Error(msg) => {
                                theme::status_pill(ui, "ERREUR API", DANGER);
                                ui.label(RichText::new(msg).size(11.5).color(DANGER));
                            }
                            SyncState::Syncing => {
                                ui.label(RichText::new("Synchronisation...").color(PRISMATIC));
                            }
                            SyncState::Idle => {
                                ui.label(
                                    RichText::new("Non connecté").size(12.0).color(TEXT_MUTED),
                                );
                            }
                        }
                    });
                });
            });

        // Main content canvas
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(egui::Margin::symmetric(22, 18)),
            )
            .show(ctx, |ui| {
                if let Some(toast) = &self.toast {
                    let color = if toast.is_error { DANGER } else { SUCCESS };
                    theme::accent_card(ui, color, |ui| {
                        ui.label(RichText::new(&toast.text).color(color).strong());
                    });
                    ui.add_space(10.0);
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
                        ui.add_space(20.0);
                    });
            });
    }
}

/// Discord/Antigravity-style navigation row with left accent bar and optional counter badge.
fn sidebar_nav_item(
    ui: &mut egui::Ui,
    active: &mut ActiveTab,
    tab: ActiveTab,
    label: &str,
    badge: Option<(u32, egui::Color32)>,
) {
    let selected = *active == tab;
    let height = 34.0;
    let desired = Vec2::new(ui.available_width(), height);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let bg = if selected {
        BG_NAV_ACTIVE
    } else if resp.hovered() {
        theme::BG_CARD
    } else {
        egui::Color32::TRANSPARENT
    };

    if bg != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), bg);
    }

    if selected {
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 2.0, rect.top() + 7.0),
            Pos2::new(rect.left() + 5.0, rect.bottom() - 7.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), ACCENT);
    }

    let text_color = if selected || resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };

    ui.painter().text(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.5),
        text_color,
    );

    if let Some((count, color)) = badge {
        let pill_text = count.to_string();
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 20.0, rect.center().y),
            Vec2::new(26.0, 18.0),
        );
        let fill = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36);
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(9), fill);
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            pill_text,
            egui::FontId::proportional(11.0),
            color,
        );
    }

    if resp.clicked() {
        *active = tab;
    }
}

fn sidebar_action_item(ui: &mut egui::Ui, label: &str, color: egui::Color32) -> bool {
    let desired = Vec2::new(ui.available_width(), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), theme::BG_CARD);
    }
    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        if resp.hovered() { TEXT_PRIMARY } else { color },
    );
    resp.clicked()
}
