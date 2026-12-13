use egui::RichText;
use hom_application::TrackerSnapshot;
use hom_domain::{CategoryId, CompletionState, Difficulty, DurationEstimate, MonumentObjective};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{
    self, ACCENT, BORDER_STRONG, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, WARNING,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateFilter {
    All,
    Incomplete,
    ReadyToClaim,
    InProgress,
    Claimed,
    Favorites,
}

impl StateFilter {
    const fn label(self) -> &'static str {
        match self {
            Self::All => "Tous",
            Self::Incomplete => "Non validés",
            Self::ReadyToClaim => "À revendiquer",
            Self::InProgress => "En cours",
            Self::Claimed => "Validés",
            Self::Favorites => "Favoris ★",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    CompletionDesc,
    FastestFirst,
    NameAsc,
}

impl SortOrder {
    const fn label(self) -> &'static str {
        match self {
            Self::CompletionDesc => "Avancement (%)",
            Self::FastestFirst => "Plus rapides d'abord",
            Self::NameAsc => "Alphabétique",
        }
    }
}

#[derive(Debug)]
pub struct TrackerViewState {
    pub search: String,
    pub category_filter: Option<CategoryId>,
    pub state_filter: StateFilter,
    pub sort_order: SortOrder,
}

impl Default for TrackerViewState {
    fn default() -> Self {
        Self {
            search: String::new(),
            category_filter: None,
            state_filter: StateFilter::Incomplete,
            sort_order: SortOrder::CompletionDesc,
        }
    }
}

pub fn render(
    ui: &mut egui::Ui,
    snapshot: &TrackerSnapshot,
    state: &mut TrackerViewState,
    worker: &WorkerHandle,
) {
    ui.label(
        RichText::new("Tous les succès du Panthéon")
            .size(19.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.add_space(8.0);

    // Search & filter toolbar
    theme::card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.search)
                    .hint_text("Rechercher (fractale, légendaire, archiviste, McM...)")
                    .desired_width(270.0),
            );

            egui::ComboBox::from_id_salt("tracker_cat")
                .selected_text(
                    state
                        .category_filter
                        .and_then(|id| snapshot.hom.category(id))
                        .map_or("Toutes catégories", |c| c.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.category_filter, None, "Toutes catégories");
                    for cat in &snapshot.hom.categories {
                        ui.selectable_value(&mut state.category_filter, Some(cat.id), &cat.name);
                    }
                });

            egui::ComboBox::from_id_salt("tracker_state")
                .selected_text(state.state_filter.label())
                .show_ui(ui, |ui| {
                    for f in [
                        StateFilter::All,
                        StateFilter::Incomplete,
                        StateFilter::ReadyToClaim,
                        StateFilter::InProgress,
                        StateFilter::Claimed,
                        StateFilter::Favorites,
                    ] {
                        ui.selectable_value(&mut state.state_filter, f, f.label());
                    }
                });

            egui::ComboBox::from_id_salt("tracker_sort")
                .selected_text(state.sort_order.label())
                .show_ui(ui, |ui| {
                    for s in [
                        SortOrder::CompletionDesc,
                        SortOrder::FastestFirst,
                        SortOrder::NameAsc,
                    ] {
                        ui.selectable_value(&mut state.sort_order, s, s.label());
                    }
                });
        });
    });

    ui.add_space(10.0);

    let query = state.search.trim().to_lowercase();
    let mut rows: Vec<(&str, &MonumentObjective)> = snapshot
        .hom
        .all_objectives()
        .filter(|(cat, obj)| {
            if let Some(cid) = state.category_filter
                && cat.id != cid
            {
                return false;
            }
            let state_ok = match state.state_filter {
                StateFilter::All => true,
                StateFilter::Incomplete => !obj.state.is_claimed(),
                StateFilter::ReadyToClaim => obj.state == CompletionState::ReadyToClaim,
                StateFilter::InProgress => obj.state == CompletionState::InProgress,
                StateFilter::Claimed => obj.state == CompletionState::Claimed,
                StateFilter::Favorites => obj.is_favorite,
            };
            if !state_ok {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            obj.name.to_lowercase().contains(&query)
                || obj.requirement.to_lowercase().contains(&query)
                || obj.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .map(|(cat, obj)| (cat.name.as_str(), obj))
        .collect();

    match state.sort_order {
        SortOrder::CompletionDesc => rows.sort_by(|a, b| {
            b.1.state
                .cmp(&a.1.state)
                .then_with(|| {
                    b.1.progress
                        .percent()
                        .partial_cmp(&a.1.progress.percent())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.1.name.cmp(&b.1.name))
        }),
        SortOrder::FastestFirst => rows.sort_by(|a, b| {
            a.1.estimated_remaining_minutes()
                .cmp(&b.1.estimated_remaining_minutes())
                .then_with(|| a.1.name.cmp(&b.1.name))
        }),
        SortOrder::NameAsc => rows.sort_by(|a, b| a.1.name.cmp(&b.1.name)),
    }

    ui.label(
        RichText::new(format!("{} objectif(s)", rows.len()))
            .size(12.0)
            .color(TEXT_MUTED),
    );
    ui.add_space(6.0);

    for (cat_name, obj) in rows {
        let state_color = match obj.state {
            CompletionState::Claimed => SUCCESS,
            CompletionState::ReadyToClaim => WARNING,
            CompletionState::InProgress => ACCENT,
            CompletionState::NotStarted => BORDER_STRONG,
        };

        theme::accent_card(ui, state_color, |ui| {
            ui.horizontal(|ui| {
                let star = if obj.is_favorite { "★" } else { "☆" };
                if ui
                    .button(
                        RichText::new(star).color(if obj.is_favorite { GOLD } else { TEXT_MUTED }),
                    )
                    .clicked()
                {
                    worker.send(UiCommand::ToggleFavorite(obj.wrapper_id));
                }

                ui.label(RichText::new(&obj.name).size(14.5).strong().color(TEXT_PRIMARY));
                ui.label(RichText::new(format!("• {cat_name}")).size(12.0).color(TEXT_MUTED));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Wiki ↗").clicked() {
                        let _ = open::that(obj.wiki_url());
                    }
                    theme::pill(
                        ui,
                        obj.state.label_fr(),
                        if obj.state == CompletionState::NotStarted {
                            TEXT_MUTED
                        } else {
                            state_color
                        },
                    );
                    if !obj.state.is_claimed() {
                        theme::pill(
                            ui,
                            &DurationEstimate::format_human(obj.estimated_remaining_minutes()),
                            PRISMATIC,
                        );
                    }
                    if obj.requires_archivist_visit {
                        theme::pill(ui, "Archiviste", GOLD);
                    }
                    if obj.difficulty == Difficulty::LongGrind {
                        theme::pill(ui, "Long grind", DANGER);
                    }
                });
            });

            ui.add_space(5.0);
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
                    .size(11.5)
                    .color(TEXT_MUTED),
                );
            });
            ui.add_space(2.0);
            theme::slim_progress_bar(ui, obj.progress.ratio(), state_color, 6.0, &[]);

            if let Some(tip) = &obj.tip {
                ui.add_space(5.0);
                ui.label(RichText::new(format!("Astuce : {tip}")).size(12.0).color(GOLD));
            }
        });
        ui.add_space(7.0);
    }
}
