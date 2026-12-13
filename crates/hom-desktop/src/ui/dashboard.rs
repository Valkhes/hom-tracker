use egui::RichText;
use hom_application::{TrackerApplication, TrackerSnapshot};
use hom_domain::{Difficulty, DurationEstimate, FocusFilter};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{
    self, ACCENT, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
    WARNING,
};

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
        theme::accent_card(ui, ACCENT, |ui| {
            ui.label(
                RichText::new("Bienvenue dans HoM Tracker (GW2 -> GW3)")
                    .size(16.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Connecte ta clé API ArenaNet en lecture seule (account + progression) pour suivre ta vraie progression, ou explore l'application avec le Mode Démo.",
                )
                .color(TEXT_SECONDARY),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "Configurer ma clé API").clicked() {
                    *open_settings_tab = true;
                }
                if ui.button("Activer le Mode Démo").clicked() {
                    worker.send(UiCommand::SetDemoMode(true));
                }
            });
        });
        ui.add_space(14.0);
    }

    // KPI overview strip
    theme::section_label(ui, "Vue globale du Panthéon");
    ui.add_space(6.0);
    ui.columns(4, |cols| {
        let session_sub = if hom.session.newly_claimed > 0 {
            format!("+{} validés cette session", hom.session.newly_claimed)
        } else {
            "Sur les 3 catégories actives".to_owned()
        };
        kpi_card(
            &mut cols[0],
            "SUCCÈS VALIDÉS",
            &format!(
                "{} / {}",
                hom.meta.total_claimed_objectives, hom.meta.total_objectives
            ),
            &session_sub,
            GOLD,
        );
        kpi_card(
            &mut cols[1],
            "À REVENDIQUER",
            &hom.meta.total_ready_to_claim.to_string(),
            if hom.meta.total_ready_to_claim > 0 {
                "En attente de clic en jeu"
            } else {
                "Tout est à jour"
            },
            if hom.meta.total_ready_to_claim > 0 {
                WARNING
            } else {
                SUCCESS
            },
        );
        kpi_card(
            &mut cols[2],
            "MAÎTRISES MÉTA GW3",
            &format!(
                "{} / {}",
                hom.meta.masteries_completed, hom.meta.masteries_target
            ),
            "3 catégories live sur 10 prévues",
            PRISMATIC,
        );
        kpi_card(
            &mut cols[3],
            "CAMPAGNES COMMANDANTS",
            &format!(
                "{} / {}",
                hom.meta.campaigns_progress, hom.meta.campaigns_target
            ),
            if hom.meta.intro_done {
                "Intro Œil du Nord terminée"
            } else {
                "Intro Œil du Nord à faire"
            },
            if hom.meta.intro_done { SUCCESS } else { TEXT_MUTED },
        );
    });

    ui.add_space(16.0);

    // Urgent "Ready to Claim" alert card
    let claimable = hom.claimable_objectives();
    if !claimable.is_empty() {
        theme::accent_card(ui, WARNING, |ui| {
            ui.horizontal(|ui| {
                theme::status_pill(ui, "À REVENDIQUER EN JEU", WARNING);
                ui.label(
                    RichText::new(format!(
                        "{} objectif(s) complété(s) — ouvre le panneau Panthéon dans GW2 pour encaisser tes points",
                        claimable.len()
                    ))
                    .size(13.0)
                    .strong()
                    .color(TEXT_PRIMARY),
                );
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                for (i, (cat, obj)) in claimable.iter().take(6).enumerate() {
                    cols[i % 2].horizontal(|ui| {
                        theme::status_dot(ui, WARNING, 6.0);
                        ui.label(RichText::new(&obj.name).size(13.0).color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!("• {}", cat.name))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    });
                }
            });
            if claimable.len() > 6 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("+ {} autre(s) dans l'onglet « Tous les succès »", claimable.len() - 6))
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            }
        });
        ui.add_space(16.0);
    }

    // Categories progression with sleek milestone progress bars
    theme::section_label(ui, "Progression par catégorie & paliers GW3");
    ui.add_space(6.0);

    for cat in &hom.categories {
        let bar_color = if cat.is_mastery_complete() {
            SUCCESS
        } else {
            GOLD
        };
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&cat.name).size(15.5).strong().color(TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::pill(
                        ui,
                        &format!("Marge : {} skippables", cat.skip_margin()),
                        PRISMATIC,
                    );
                    if cat.ready_to_claim_count() > 0 {
                        theme::pill(
                            ui,
                            &format!("+{} à revendiquer", cat.ready_to_claim_count()),
                            WARNING,
                        );
                    }
                });
            });

            ui.add_space(8.0);

            // Clean stats header above slim bar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} / {} requis", cat.claimed_count(), cat.target_count))
                        .size(13.0)
                        .strong()
                        .color(bar_color),
                );
                ui.label(
                    RichText::new(format!("(catalogue : {} succès)", cat.total_objectives()))
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0}%", cat.mastery_ratio() * 100.0))
                            .size(12.5)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                });
            });

            ui.add_space(4.0);

            let milestones: Vec<f32> = cat
                .tier_thresholds
                .iter()
                .map(|&t| t as f32 / cat.target_count.max(1) as f32)
                .collect();
            theme::slim_progress_bar(ui, cat.mastery_ratio(), bar_color, 9.0, &milestones);

            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                if let Some(next) = cat.next_reward() {
                    let rem = next.threshold.saturating_sub(cat.claimed_count());
                    ui.label(
                        RichText::new(format!(
                            "Prochain palier ({} pts • encore {}) :",
                            next.threshold, rem
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                    ui.label(RichText::new(&next.label).size(12.0).color(TEXT_SECONDARY));
                } else {
                    ui.label(
                        RichText::new("Maîtrise de catégorie complétée !")
                            .size(12.5)
                            .strong()
                            .color(SUCCESS),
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
                    let resp = ui.add(
                        egui::DragValue::new(&mut goal_val)
                            .range(1..=(cat.total_objectives() as u32)),
                    );
                    if resp.changed() {
                        worker.send(UiCommand::SetCategoryGoal(cat.id, Some(goal_val)));
                    }
                    ui.label(RichText::new("Objectif perso :").size(12.0).color(TEXT_MUTED));
                });
            });
        });
        ui.add_space(10.0);
    }

    // Top 5 Quick Focus Preview
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        theme::section_label(ui, "Top 5 — Quoi focus maintenant");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Voir le plan complet  →").clicked() {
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
        theme::card_frame().show(ui, |ui| {
            ui.label(RichText::new("Tous les objectifs sont validés !").color(SUCCESS));
        });
    } else {
        theme::card_frame().show(ui, |ui| {
            for (idx, rec) in recs.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(2.0);
                    ui.separator();
                    ui.add_space(2.0);
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("#{}", idx + 1))
                            .size(13.5)
                            .strong()
                            .color(GOLD),
                    );
                    ui.label(RichText::new(&rec.name).size(13.5).strong().color(TEXT_PRIMARY));
                    ui.label(
                        RichText::new(format!("• {}", rec.category_name))
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        theme::pill(
                            ui,
                            &DurationEstimate::format_human(rec.estimated_remaining_minutes),
                            PRISMATIC,
                        );
                        if rec.state.is_ready_to_claim() {
                            theme::pill(ui, "À revendiquer", WARNING);
                        } else if rec.progress_percent > 0.0 {
                            theme::pill(ui, &format!("{:.0}%", rec.progress_percent), SUCCESS);
                        } else if rec.difficulty == Difficulty::LongGrind {
                            theme::pill(ui, "Grind", DANGER);
                        }
                    });
                });
                if let Some(first_reason) = rec.reasons.first() {
                    ui.label(
                        RichText::new(format!("     {}", first_reason.label_fr()))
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
    theme::accent_card(ui, accent, |ui| {
        ui.set_min_height(74.0);
        ui.label(RichText::new(title).size(11.0).strong().color(TEXT_MUTED));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(26.0).strong().color(accent));
        ui.add_space(3.0);
        ui.label(RichText::new(subtitle).size(11.5).color(TEXT_SECONDARY));
    });
}
