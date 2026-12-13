use egui::{ProgressBar, RichText};
use hom_application::{TrackerApplication, TrackerSnapshot};
use hom_domain::{CategoryId, Difficulty, DurationEstimate, FocusFilter, GameMode};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{self, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, WARNING};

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
        RichText::new("Plan d'action — Quoi focus en priorité")
            .size(18.0)
            .strong()
            .color(GOLD),
    );
    ui.label(
        RichText::new(
            "Classe automatiquement tes objectifs selon : prêt à revendiquer, favoris, % déjà accompli, temps estimé restant, marge par catégorie et contexte MumbleLink en direct.",
        )
        .color(TEXT_MUTED),
    );
    ui.add_space(8.0);

    // Live MumbleLink banner if GW2 is running
    if snapshot.live.game_running {
        theme::card_frame()
            .stroke(egui::Stroke::new(1.0_f32, SUCCESS))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    theme::badge(ui, "GW2 EN DIRECT (MumbleLink)", SUCCESS);
                    if let Some(name) = &snapshot.live.character_name {
                        ui.label(RichText::new(format!("Perso : {name}")).strong());
                    }
                    if let Some(mode) = snapshot.live.current_mode {
                        ui.label(
                            RichText::new(format!(
                                "Mode détecté : {} (boost de priorité actif)",
                                mode.label_fr()
                            ))
                            .color(PRISMATIC),
                        );
                    }
                    if let Some(map_id) = snapshot.live.map_id {
                        ui.label(RichText::new(format!("Map #{map_id}")).color(TEXT_MUTED));
                    }
                });
            });
        ui.add_space(8.0);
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
                .selected_text(
                    state
                        .mode_filter
                        .map_or("Tous", GameMode::label_fr),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.mode_filter, None, "Tous");
                    for mode in GameMode::all() {
                        ui.selectable_value(&mut state.mode_filter, Some(mode), mode.label_fr());
                    }
                });

            ui.checkbox(&mut state.solo_only, "Solo uniquement");
            ui.checkbox(&mut state.favorites_only, "Favoris ★");
            ui.checkbox(
                &mut state.hide_long_grinds,
                "Masquer gros grinds (si marge dispo)",
            );
        });
    });

    ui.add_space(10.0);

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

        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("#{}", idx + 1))
                        .size(16.0)
                        .strong()
                        .color(GOLD),
                );
                let star = if rec.is_favorite { "★" } else { "☆" };
                if ui
                    .button(RichText::new(star).color(if rec.is_favorite { GOLD } else { TEXT_MUTED }))
                    .on_hover_text("Ajouter / retirer des favoris")
                    .clicked()
                {
                    worker.send(UiCommand::ToggleFavorite(rec.wrapper_id));
                }

                ui.label(RichText::new(&rec.name).size(15.0).strong());

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(obj) = obj_opt
                        && ui.button("Wiki").clicked()
                    {
                        let _ = open::that(obj.wiki_url());
                    }
                    theme::badge(
                        ui,
                        &DurationEstimate::format_human(rec.estimated_remaining_minutes),
                        PRISMATIC,
                    );
                    theme::badge(ui, rec.mode.label_fr(), TEXT_MUTED);
                    let diff_color = match rec.difficulty {
                        Difficulty::Trivial | Difficulty::Easy => SUCCESS,
                        Difficulty::Medium => PRISMATIC,
                        Difficulty::Hard => WARNING,
                        Difficulty::LongGrind => DANGER,
                    };
                    theme::badge(ui, rec.difficulty.label_fr(), diff_color);
                });
            });

            if let Some(obj) = obj_opt {
                ui.add_space(4.0);
                ui.label(RichText::new(&obj.requirement).size(12.5).color(TEXT_MUTED));
                ui.add_space(4.0);
                ui.add(
                    ProgressBar::new(obj.progress.ratio())
                        .text(format!(
                            "{} / {} ({:.0}%) — {}",
                            obj.progress.current(),
                            obj.progress.max(),
                            obj.progress.percent(),
                            obj.state.label_fr()
                        ))
                        .desired_height(16.0)
                        .fill(if obj.state.is_ready_to_claim() {
                            WARNING
                        } else {
                            PRISMATIC
                        }),
                );

                if let Some(tip) = &obj.tip {
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("💡 {tip}")).size(12.0).color(GOLD));
                }
            }

            if !rec.reasons.is_empty() {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for reason in &rec.reasons {
                        let color = match reason {
                            hom_domain::RecommendationReason::ReadyToClaim => WARNING,
                            hom_domain::RecommendationReason::Favorite => GOLD,
                            hom_domain::RecommendationReason::MatchesLiveGameMode(_) => SUCCESS,
                            _ => PRISMATIC,
                        };
                        theme::badge(ui, &reason.label_fr(), color);
                    }
                });
            }
        });
        ui.add_space(6.0);
    }
}
