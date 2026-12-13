use egui::RichText;
use hom_application::{TrackerApplication, TrackerSnapshot};
use hom_domain::{
    CategoryId, Difficulty, DurationEstimate, FocusFilter, GameMode, RecommendationReason,
};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{
    self, ACCENT, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    WARNING,
};

#[derive(Debug)]
pub struct FocusViewState {
    pub category_filter: Option<CategoryId>,
    pub mode_filter: Option<GameMode>,
    pub solo_only: bool,
    pub favorites_only: bool,
    pub hide_long_grinds: bool,
    pub max_results: usize,
}

impl Default for FocusViewState {
    fn default() -> Self {
        Self {
            category_filter: None,
            mode_filter: None,
            solo_only: false,
            favorites_only: false,
            hide_long_grinds: true,
            max_results: 25,
        }
    }
}

pub fn render(
    ui: &mut egui::Ui,
    snapshot: &TrackerSnapshot,
    state: &mut FocusViewState,
    worker: &WorkerHandle,
) {
    ui.label(
        RichText::new("Quoi focus en priorité")
            .size(19.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.label(
        RichText::new(
            "Classe tes objectifs selon les gains immédiats (À revendiquer), tes favoris, ton avancement, la durée estimée et ton mode GW2 en direct.",
        )
        .size(13.0)
        .color(TEXT_SECONDARY),
    );
    ui.add_space(10.0);

    // Live MumbleLink banner if GW2 is running
    if snapshot.live.game_running {
        theme::accent_card(ui, SUCCESS, |ui| {
            ui.horizontal_wrapped(|ui| {
                theme::status_pill(ui, "GW2 CONNECTÉ (MumbleLink)", SUCCESS);
                if let Some(name) = &snapshot.live.character_name {
                    ui.label(RichText::new(name).strong().color(TEXT_PRIMARY));
                }
                if let Some(mode) = snapshot.live.current_mode {
                    theme::pill(
                        ui,
                        &format!("Boost actif : {}", mode.label_fr()),
                        PRISMATIC,
                    );
                }
                if let Some(map_id) = snapshot.live.map_id {
                    ui.label(RichText::new(format!("Map #{map_id}")).size(12.0).color(TEXT_MUTED));
                }
            });
        });
        ui.add_space(10.0);
    }

    // Filter bar
    theme::card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label("Catégorie")
                .selected_text(
                    state
                        .category_filter
                        .and_then(|id| snapshot.hom.category(id))
                        .map_or("Toutes", |c| c.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.category_filter, None, "Toutes");
                    for cat in &snapshot.hom.categories {
                        ui.selectable_value(
                            &mut state.category_filter,
                            Some(cat.id),
                            &cat.name,
                        );
                    }
                });

            egui::ComboBox::from_label("Mode")
                .selected_text(state.mode_filter.map_or("Tous", GameMode::label_fr))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.mode_filter, None, "Tous");
                    for mode in GameMode::all() {
                        ui.selectable_value(&mut state.mode_filter, Some(mode), mode.label_fr());
                    }
                });

            ui.separator();
            ui.checkbox(&mut state.solo_only, "Solo");
            ui.checkbox(&mut state.favorites_only, "Favoris ★");
            ui.checkbox(
                &mut state.hide_long_grinds,
                "Masquer gros grinds (marge dispo)",
            );
        });
    });

    ui.add_space(12.0);

    let filter = FocusFilter {
        category_id: state.category_filter,
        mode: state.mode_filter,
        solo_only: state.solo_only,
        favorites_only: state.favorites_only,
        hide_long_grinds_when_margin_allows: state.hide_long_grinds,
        max_results: state.max_results,
    };

    let recs = TrackerApplication::compute_focus_plan(snapshot, &filter);

    if recs.is_empty() {
        theme::card_frame().show(ui, |ui| {
            ui.label(
                RichText::new("Aucun objectif ne correspond à ces filtres (ou tout est validé !).")
                    .color(TEXT_MUTED),
            );
        });
        return;
    }

    for (idx, rec) in recs.iter().enumerate() {
        let obj_opt = snapshot
            .hom
            .category(rec.category_id)
            .and_then(|c| c.objectives.iter().find(|o| o.wrapper_id == rec.wrapper_id));

        let stripe = if rec.state.is_ready_to_claim() {
            WARNING
        } else if rec.is_favorite {
            GOLD
        } else {
            ACCENT
        };

        theme::accent_card(ui, stripe, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("#{}", idx + 1))
                        .size(14.5)
                        .strong()
                        .color(GOLD),
                );
                let star = if rec.is_favorite { "★" } else { "☆" };
                if ui
                    .button(
                        RichText::new(star).color(if rec.is_favorite { GOLD } else { TEXT_MUTED }),
                    )
                    .on_hover_text("Ajouter / retirer des favoris")
                    .clicked()
                {
                    worker.send(UiCommand::ToggleFavorite(rec.wrapper_id));
                }

                ui.label(RichText::new(&rec.name).size(15.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new(format!("• {}", rec.category_name))
                        .size(12.0)
                        .color(TEXT_MUTED),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(obj) = obj_opt
                        && ui.button("Wiki ↗").clicked()
                    {
                        let _ = open::that(obj.wiki_url());
                    }
                    theme::pill(
                        ui,
                        &DurationEstimate::format_human(rec.estimated_remaining_minutes),
                        PRISMATIC,
                    );
                    theme::pill(ui, rec.mode.label_fr(), TEXT_SECONDARY);
                    let diff_color = match rec.difficulty {
                        Difficulty::Trivial | Difficulty::Easy => SUCCESS,
                        Difficulty::Medium => PRISMATIC,
                        Difficulty::Hard => WARNING,
                        Difficulty::LongGrind => DANGER,
                    };
                    theme::pill(ui, rec.difficulty.label_fr(), diff_color);
                });
            });

            if let Some(obj) = obj_opt {
                ui.add_space(6.0);
                ui.label(RichText::new(&obj.requirement).size(12.5).color(TEXT_SECONDARY));
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} / {} ({:.0}%)",
                            obj.progress.current(),
                            obj.progress.max(),
                            obj.progress.percent()
                        ))
                        .size(12.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(obj.state.label_fr())
                                .size(11.5)
                                .color(if obj.state.is_ready_to_claim() {
                                    WARNING
                                } else {
                                    TEXT_MUTED
                                }),
                        );
                    });
                });
                ui.add_space(3.0);
                theme::slim_progress_bar(
                    ui,
                    obj.progress.ratio(),
                    if obj.state.is_ready_to_claim() {
                        WARNING
                    } else {
                        ACCENT
                    },
                    7.0,
                    &[],
                );

                if let Some(tip) = &obj.tip {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Astuce : {tip}")).size(12.0).color(GOLD));
                }
            }

            if !rec.reasons.is_empty() {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for reason in &rec.reasons {
                        let color = match reason {
                            RecommendationReason::ReadyToClaim => WARNING,
                            RecommendationReason::Favorite => GOLD,
                            RecommendationReason::MatchesLiveGameMode(_) => SUCCESS,
                            _ => PRISMATIC,
                        };
                        theme::pill(ui, &reason.label_fr(), color);
                    }
                });
            }
        });
        ui.add_space(8.0);
    }
}
