use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::entities::{
    CuratedCatalog, MonumentCategory, MonumentObjective, UserPreferences,
};
use crate::value_objects::{AchievementId, CategoryId, CompletionState, Progress};

/// Raw per-achievement progress fetched from GW2 API `/v2/account/achievements`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountAchievementState {
    pub id: AchievementId,
    pub current: u32,
    pub max: u32,
    pub done: bool,
}

/// Meta-level summary across the entire GW2 -> GW3 Hall of Monuments.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MetaSummary {
    pub masteries_completed: u32,
    pub masteries_target: u32,
    pub total_claimed_objectives: u32,
    pub total_ready_to_claim: u32,
    pub total_objectives: u32,
    pub campaigns_progress: u32,
    pub campaigns_target: u32,
    pub intro_done: bool,
}

/// Delta gained since the application session started.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SessionSummary {
    pub initial_claimed: Option<u32>,
    pub newly_claimed: u32,
    pub newly_ready_to_claim: u32,
}

/// Aggregate Root for the Hall of Monuments domain.
///
/// Owns all categories, objectives, meta-track progress, and session tracking,
/// enforcing domain invariants across the 2-layer wrapper/source data model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HallOfMonuments {
    pub categories: Vec<MonumentCategory>,
    pub meta: MetaSummary,
    pub session: SessionSummary,
    pub is_demo_data: bool,
}

impl HallOfMonuments {
    /// Builds the aggregate from the curated catalog, optional live account progress,
    /// and persisted user preferences.
    #[must_use]
    pub fn build(
        catalog: &CuratedCatalog,
        account_progress: &BTreeMap<AchievementId, AccountAchievementState>,
        prefs: &UserPreferences,
        previous_session: Option<&SessionSummary>,
        is_demo_data: bool,
    ) -> Self {
        let mut categories = Vec::with_capacity(catalog.categories.len());

        for cat_meta in &catalog.categories {
            let mut objectives: Vec<MonumentObjective> = catalog
                .objectives
                .iter()
                .filter(|obj| obj.category_id == cat_meta.id)
                .map(|obj| {
                    let wrapper_state = account_progress.get(&obj.wrapper_id);
                    let source_state = obj
                        .source_id
                        .and_then(|src_id| account_progress.get(&src_id));

                    let source_progress = source_state.map(|s| Progress::new(s.current, s.max));
                    let wrapper_current = wrapper_state.map_or(0, |w| w.current);
                    let wrapper_done = wrapper_state.is_some_and(|w| w.done);

                    let state = CompletionState::from_api_state(
                        wrapper_current,
                        wrapper_done,
                        source_progress,
                    );

                    let progress = match state {
                        CompletionState::Claimed | CompletionState::ReadyToClaim => {
                            let max = source_state.map_or(obj.default_max, |s| s.max);
                            Progress::completed(max)
                        }
                        CompletionState::InProgress | CompletionState::NotStarted => {
                            source_progress.unwrap_or_else(|| Progress::zero(obj.default_max))
                        }
                    };

                    MonumentObjective {
                        wrapper_id: obj.wrapper_id,
                        source_id: obj.source_id,
                        category_id: obj.category_id,
                        name: obj.name.clone(),
                        requirement: obj.requirement.clone(),
                        state,
                        progress,
                        mode: obj.mode,
                        difficulty: obj.difficulty,
                        estimated_minutes: obj.estimated_minutes,
                        solo_friendly: obj.solo_friendly,
                        requires_archivist_visit: obj.requires_archivist_visit,
                        tags: obj.tags.clone(),
                        tip: obj.tip.clone(),
                        is_favorite: prefs.favorites.contains(&obj.wrapper_id),
                        user_note: prefs.notes.get(&obj.wrapper_id).cloned(),
                    }
                })
                .collect();

            objectives.sort_by(|a, b| a.name.cmp(&b.name));

            categories.push(MonumentCategory {
                id: cat_meta.id,
                name: cat_meta.name.clone(),
                mastery_achievement_id: cat_meta.mastery_achievement_id,
                mastery_claim_id: cat_meta.mastery_claim_id,
                target_count: cat_meta.target_count,
                tier_thresholds: cat_meta.tier_thresholds.clone(),
                gw3_rewards: cat_meta.gw3_rewards.clone(),
                objectives,
            });
        }

        let total_claimed: u32 = categories.iter().map(MonumentCategory::claimed_count).sum();
        let total_ready: u32 = categories
            .iter()
            .map(MonumentCategory::ready_to_claim_count)
            .sum();
        let total_objectives: u32 = categories
            .iter()
            .map(|c| c.total_objectives() as u32)
            .sum();
        let masteries_completed = categories
            .iter()
            .filter(|c| c.is_mastery_complete())
            .count() as u32;

        let campaigns_progress = account_progress
            .get(&catalog.meta_campaigns_id)
            .map_or(total_claimed, |s| s.current);
        let intro_done = account_progress
            .get(&catalog.intro_achievement_id)
            .is_some_and(|s| s.done);

        let meta = MetaSummary {
            masteries_completed,
            masteries_target: 8,
            total_claimed_objectives: total_claimed,
            total_ready_to_claim: total_ready,
            total_objectives,
            campaigns_progress,
            campaigns_target: 100,
            intro_done,
        };

        let initial_claimed = previous_session
            .and_then(|s| s.initial_claimed)
            .or(if account_progress.is_empty() {
                None
            } else {
                Some(total_claimed)
            });

        let newly_claimed = initial_claimed.map_or(0, |init| total_claimed.saturating_sub(init));

        let session = SessionSummary {
            initial_claimed,
            newly_claimed,
            newly_ready_to_claim: total_ready,
        };

        Self {
            categories,
            meta,
            session,
            is_demo_data,
        }
    }

    #[must_use]
    pub fn category(&self, id: CategoryId) -> Option<&MonumentCategory> {
        self.categories.iter().find(|c| c.id == id)
    }

    /// Returns all objectives across all categories.
    pub fn all_objectives(&self) -> impl Iterator<Item = (&MonumentCategory, &MonumentObjective)> {
        self.categories
            .iter()
            .flat_map(|cat| cat.objectives.iter().map(move |obj| (cat, obj)))
    }

    /// Returns all objectives currently completed in-game and awaiting Claim.
    #[must_use]
    pub fn claimable_objectives(&self) -> Vec<(&MonumentCategory, &MonumentObjective)> {
        self.all_objectives()
            .filter(|(_, obj)| obj.state.is_ready_to_claim())
            .collect()
    }

    /// Toggles favorite flag on an objective inside the in-memory aggregate.
    pub fn set_favorite(&mut self, id: AchievementId, is_favorite: bool) {
        for cat in &mut self.categories {
            if let Some(obj) = cat.objectives.iter_mut().find(|o| o.wrapper_id == id) {
                obj.is_favorite = is_favorite;
                break;
            }
        }
    }
}
