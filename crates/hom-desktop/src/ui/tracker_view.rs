use egui::{ProgressBar, RichText};
use hom_application::TrackerSnapshot;
use hom_domain::{CategoryId, CompletionState, Difficulty, DurationEstimate, MonumentObjective};

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{self, DANGER, GOLD, PRISMATIC, SUCCESS, TEXT_MUTED, WARNING};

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
            Self::ReadyToClaim => "À revendiquer !",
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
        RichText::new("Catalogue complet du Panthéon des Hauts Faits")
            .size(18.0)
            .strong()
            .color(GOLD),
    );
    ui.add_space(6.0);

    // Search & filter toolbar
    theme::card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Recherche :");
            ui.add(
                egui::TextEdit::singleline(&mut state.search)
                    .hint_text("fractale, légendaire, archiviste, McM...")
                    .desired_width(220.0),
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

    ui.add_space(8.0);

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
        RichText::new(format!("{} objectif(s) affiché(s)", rows.len()))
            .size(12.0)
            .color(TEXT_MUTED),
    );
    ui.add_space(4.0);

    for (cat_name, obj) in rows {
        theme::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                let star = if obj.is_favorite { "★" } else { "☆" };
                if ui
                    .button(RichText::new(star).color(if obj.is_favorite { GOLD } else { TEXT_MUTED }))
                    .clicked()
                {
                    worker.send(UiCommand::ToggleFavorite(obj.wrapper_id));
                }

                ui.label(RichText::new(&obj.name).size(14.5).strong());
                ui.label(RichText::new(format!("({cat_name})")).size(12.0).color(TEXT_MUTED));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Wiki").clicked() {
                        let _ = open::that(obj.wiki_url());
                    }
                    let state_color = match obj.state {
                        CompletionState::Claimed => SUCCESS,
                        CompletionState::ReadyToClaim => WARNING,
                        CompletionState::InProgress => PRISMATIC,
                        CompletionState::NotStarted => TEXT_MUTED,
                    };
                    theme::badge(ui, obj.state.label_fr(), state_color);
                    if !obj.state.is_claimed() {
                        theme::badge(
                            ui,
                            &DurationEstimate::format_human(obj.estimated_remaining_minutes()),
                            PRISMATIC,
                        );
                    }
                    if obj.requires_archivist_visit {
                        theme::badge(ui, "Archiviste", GOLD);
                    }
                    if obj.difficulty == Difficulty::LongGrind {
                        theme::badge(ui, "Long grind", DANGER);
                    }
                });
            });

            ui.add_space(4.0);
            ui.label(RichText::new(&obj.requirement).size(12.0).color(TEXT_MUTED));
            ui.add_space(4.0);

            ui.add(
                ProgressBar::new(obj.progress.ratio())
                    .text(format!(
                        "{} / {} ({:.0}%)",
                        obj.progress.current(),
                        obj.progress.max(),
                        obj.progress.percent()
                    ))
                    .desired_height(14.0)
                    .fill(match obj.state {
                        CompletionState::Claimed => SUCCESS,
                        CompletionState::ReadyToClaim => WARNING,
                        _ => PRISMATIC,
                    }),
            );

            if let Some(tip) = &obj.tip {
                ui.add_space(3.0);
                ui.label(RichText::new(format!("💡 {tip}")).size(11.5).color(GOLD));
            }
        });
        ui.add_space(6.0);
    }
}
