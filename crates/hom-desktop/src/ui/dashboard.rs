use egui::{ProgressBar, RichText};
use hom_application::{TrackerApplication, TrackerSnapshot};
use hom_domain::{DurationEstimate, FocusFilter};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{self, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, WARNING};

pub fn render(
    ui: &mut egui::Ui,
    snapshot: &TrackerSnapshot,
    worker: &WorkerHandle,
    open_focus_tab: &mut bool,
    open_settings_tab: &mut bool,
) {
    let hom = &snapshot.hom;

    // Onboarding banner if neither API key nor Demo Mode is active
    if snapshot.prefs.api_key.is_none() && !snapshot.prefs.demo_mode {
        theme::card_frame()
            .stroke(egui::Stroke::new(1.2_f32, GOLD))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Bienvenue dans HoM Tracker (GW2 -> GW3) !")
                            .size(16.0)
                            .strong()
                            .color(GOLD),
                    );
                });
                ui.add_space(4.0);
                ui.label(
                    "Ajoute ta clé API ArenaNet (lecture seule, permissions account + progression) pour suivre ta vraie progression, ou teste tout de suite avec le Mode Démo.",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("⚙ Configurer ma clé API").clicked() {
                        *open_settings_tab = true;
                    }
                    if ui.button("✨ Activer le Mode Démo").clicked() {
                        worker.send(UiCommand::SetDemoMode(true));
                    }
                });
            });
        ui.add_space(10.0);
    }

    // Top KPI row
    ui.columns(4, |cols| {
        let session_sub = if hom.session.newly_claimed > 0 {
            format!("+{} cette session", hom.session.newly_claimed)
        } else {
            "Toutes catégories actives".to_owned()
        };
        kpi_card(
            &mut cols[0],
            "Succès validés",
            &format!(
                "{} / {}",
                hom.meta.total_claimed_objectives, hom.meta.total_objectives
            ),
            &session_sub,
            GOLD,
        );
        kpi_card(
            &mut cols[1],
            "À revendiquer en jeu",
            &hom.meta.total_ready_to_claim.to_string(),
            if hom.meta.total_ready_to_claim > 0 {
                "Clique en jeu pour valider !"
            } else {
                "Rien en attente"
            },
            if hom.meta.total_ready_to_claim > 0 {
                WARNING
            } else {
                SUCCESS
            },
        );
        kpi_card(
            &mut cols[2],
            "Maîtrises HoM (Méta)",
            &format!(
                "{} / {}",
                hom.meta.masteries_completed, hom.meta.masteries_target
            ),
            "3 catégories actives sur 10 prévues",
            PRISMATIC,
        );
        kpi_card(
            &mut cols[3],
            "Campagnes Commandants",
            &format!(
                "{} / {}",
                hom.meta.campaigns_progress, hom.meta.campaigns_target
            ),
            if hom.meta.intro_done {
                "Intro Œil du Nord : terminée"
            } else {
                "Intro Œil du Nord : à faire"
            },
            if hom.meta.intro_done { SUCCESS } else { TEXT_MUTED },
        );
    });

    ui.add_space(12.0);

    // Urgent "Ready to Claim" alert box
    let claimable = hom.claimable_objectives();
    if !claimable.is_empty() {
        theme::card_frame()
            .stroke(egui::Stroke::new(1.5_f32, WARNING))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::badge(ui, "À REVENDIQUER EN JEU", WARNING);
                    ui.label(
                        RichText::new(format!(
                            "{} objectif(s) terminé(s) attendent ton clic dans le panneau Panthéon des Hauts Faits !",
                            claimable.len()
                        ))
                        .strong(),
                    );
                });
                ui.add_space(6.0);
                for (cat, obj) in claimable.iter().take(6) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("•").color(WARNING).strong());
                        ui.label(RichText::new(&obj.name).strong());
                        ui.label(RichText::new(format!("({})", cat.name)).color(TEXT_MUTED));
                    });
                }
                if claimable.len() > 6 {
                    ui.label(
                        RichText::new(format!("... et {} autre(s)", claimable.len() - 6))
                            .color(TEXT_MUTED),
                    );
                }
            });
        ui.add_space(12.0);
    }

    // Category cards
    ui.label(
        RichText::new("Progression par catégorie")
            .size(16.0)
            .strong()
            .color(GOLD),
    );
    ui.add_space(6.0);

    for cat in &hom.categories {
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&cat.name).size(15.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let margin_label = format!("Marge : {} skippables", cat.skip_margin());
                    theme::badge(ui, &margin_label, PRISMATIC);
                    if cat.ready_to_claim_count() > 0 {
                        theme::badge(
                            ui,
                            &format!("+{} à revendiquer", cat.ready_to_claim_count()),
                            WARNING,
                        );
                    }
                });
            });

            ui.add_space(6.0);
            let bar_text = format!(
                "{} / {} requis pour la maîtrise (total : {} succès)",
                cat.claimed_count(),
                cat.target_count,
                cat.total_objectives()
            );
            ui.add(
                ProgressBar::new(cat.mastery_ratio())
                    .text(bar_text)
                    .desired_height(20.0)
                    .fill(if cat.is_mastery_complete() {
                        SUCCESS
                    } else {
                        GOLD
                    }),
            );

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(next) = cat.next_reward() {
                    let rem = next.threshold.saturating_sub(cat.claimed_count());
                    ui.label(
                        RichText::new(format!(
                            "Prochain palier ({} pts, -{} rest.) : {}",
                            next.threshold, rem, next.label
                        ))
                        .color(TEXT_MUTED),
                    );
                } else {
                    ui.label(
                        RichText::new("Maîtrise de catégorie complétée !").color(SUCCESS),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let current_goal = snapshot
                        .prefs
                        .category_goals
                        .get(&cat.id)
                        .copied()
                        .unwrap_or(cat.target_count);
                    let mut goal_val = current_goal;
                    ui.label(RichText::new("Objectif perso :").color(TEXT_MUTED));
                    let resp = ui.add(
                        egui::DragValue::new(&mut goal_val)
                            .range(1..=(cat.total_objectives() as u32)),
                    );
                    if resp.changed() {
                        worker.send(UiCommand::SetCategoryGoal(cat.id, Some(goal_val)));
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    // Quick preview of Top 5 Priority Focus
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Top 5 — Quoi focus maintenant")
                .size(16.0)
                .strong()
                .color(GOLD),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Voir le plan complet ->").clicked() {
                *open_focus_tab = true;
            }
        });
    });
    ui.add_space(6.0);

    let filter = FocusFilter {
        hide_long_grinds_when_margin_allows: true,
        max_results: 5,
        ..FocusFilter::default()
    };
    let recs = TrackerApplication::compute_focus_plan(snapshot, &filter);
    if recs.is_empty() {
        ui.label(RichText::new("Tous les objectifs sont déjà validés !").color(SUCCESS));
    } else {
        theme::card_frame().show(ui, |ui| {
            for (idx, rec) in recs.iter().enumerate() {
                if idx > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("#{}", idx + 1))
                            .strong()
                            .color(GOLD),
                    );
                    ui.label(RichText::new(&rec.name).strong());
                    ui.label(
                        RichText::new(format!("({})", rec.category_name))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let time_txt =
                            DurationEstimate::format_human(rec.estimated_remaining_minutes);
                        theme::badge(ui, &time_txt, PRISMATIC);
                        if rec.state.is_ready_to_claim() {
                            theme::badge(ui, "À revendiquer !", WARNING);
                        } else if rec.progress_percent > 0.0 {
                            theme::badge(
                                ui,
                                &format!("{:.0}%", rec.progress_percent),
                                SUCCESS,
                            );
                        } else if rec.difficulty == hom_domain::Difficulty::LongGrind {
                            theme::badge(ui, "Grind", DANGER);
                        }
                    });
                });
                if let Some(first_reason) = rec.reasons.first() {
                    ui.label(
                        RichText::new(format!("   -> {}", first_reason.label_fr()))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                }
            }
        });
    }
}

fn kpi_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    subtitle: &str,
    accent: egui::Color32,
) {
    theme::card_frame().show(ui, |ui| {
        ui.set_min_height(78.0);
        ui.label(RichText::new(title).size(12.0).color(TEXT_MUTED));
        ui.add_space(2.0);
        ui.label(RichText::new(value).size(24.0).strong().color(accent));
        ui.add_space(2.0);
        ui.label(RichText::new(subtitle).size(11.5).color(TEXT_MUTED));
    });
}
