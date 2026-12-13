use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::value_objects::{
    AchievementId, ApiKey, CategoryId, CompletionState, Difficulty, DurationEstimate, GameMode,
    Progress,
};

/// A single GW3 / GW2 reward unlocked at a category mastery threshold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryReward {
    pub threshold: u32,
    pub label: String,
}

/// Curated metadata describing one Hall of Monuments objective and its 2-layer API mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedObjectiveMeta {
    pub wrapper_id: AchievementId,
    pub source_id: Option<AchievementId>,
    pub category_id: CategoryId,
    pub name: String,
    pub default_max: u32,
    pub requirement: String,
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub estimated_minutes: DurationEstimate,
    pub solo_friendly: bool,
    pub requires_archivist_visit: bool,
    pub tags: Vec<String>,
    pub tip: Option<String>,
}

/// Curated metadata describing a Hall of Monuments category & its GW3 milestone track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedCategoryMeta {
    pub id: CategoryId,
    pub name: String,
    pub mastery_achievement_id: AchievementId,
    pub mastery_claim_id: AchievementId,
    pub target_count: u32,
    pub tier_thresholds: Vec<u32>,
    pub gw3_rewards: Vec<MasteryReward>,
}

/// Complete curated Hall of Monuments catalog loaded from embedded or user-overridden JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedCatalog {
    pub schema_version: u32,
    pub group_id: String,
    pub categories: Vec<CuratedCategoryMeta>,
    pub meta_mastery_id: AchievementId,
    pub meta_campaigns_id: AchievementId,
    pub intro_achievement_id: AchievementId,
    pub objectives: Vec<CuratedObjectiveMeta>,
}

/// Entity representing a single trackable Hall of Monuments objective.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonumentObjective {
    pub wrapper_id: AchievementId,
    pub source_id: Option<AchievementId>,
    pub category_id: CategoryId,
    pub name: String,
    pub requirement: String,
    pub state: CompletionState,
    pub progress: Progress,
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub estimated_minutes: DurationEstimate,
    pub solo_friendly: bool,
    pub requires_archivist_visit: bool,
    pub tags: Vec<String>,
    pub tip: Option<String>,
    pub is_favorite: bool,
    pub user_note: Option<String>,
}

impl MonumentObjective {
    #[must_use]
    pub fn estimated_remaining_minutes(&self) -> u32 {
        self.estimated_minutes
            .remaining_for(self.progress, self.state)
    }

    /// URL to search/open this achievement on the French GW2 Wiki.
    #[must_use]
    pub fn wiki_url(&self) -> String {
        let encoded = self.name.replace('\u{a0}', " ").replace(' ', "_");
        format!("https://wiki-fr.guildwars2.com/wiki/Sp%C3%A9cial:Recherche/{encoded}")
    }
}

/// Entity representing a Hall of Monuments category (e.g. Fundamentals, PvP, WvW).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonumentCategory {
    pub id: CategoryId,
    pub name: String,
    pub mastery_achievement_id: AchievementId,
    pub mastery_claim_id: AchievementId,
    pub target_count: u32,
    pub tier_thresholds: Vec<u32>,
    pub gw3_rewards: Vec<MasteryReward>,
    pub objectives: Vec<MonumentObjective>,
}

impl MonumentCategory {
    #[must_use]
    pub fn total_objectives(&self) -> usize {
        self.objectives.len()
    }

    #[must_use]
    pub fn claimed_count(&self) -> u32 {
        self.objectives
            .iter()
            .filter(|o| o.state.is_claimed())
            .count() as u32
    }

    #[must_use]
    pub fn ready_to_claim_count(&self) -> u32 {
        self.objectives
            .iter()
            .filter(|o| o.state.is_ready_to_claim())
            .count() as u32
    }

    /// Number of objectives completed (claimed + ready to claim).
    #[must_use]
    pub fn effective_completed_count(&self) -> u32 {
        self.claimed_count() + self.ready_to_claim_count()
    }

    /// Built-in buffer/margin: how many objectives in this category can be skipped
    /// while still maxing out `target_count`.
    #[must_use]
    pub fn skip_margin(&self) -> u32 {
        (self.objectives.len() as u32).saturating_sub(self.target_count)
    }

    /// How many more objectives are still needed to max this category's mastery track.
    #[must_use]
    pub fn remaining_for_mastery(&self) -> u32 {
        self.target_count.saturating_sub(self.claimed_count())
    }

    /// Next unreached tier threshold & reward label, if any.
    #[must_use]
    pub fn next_reward(&self) -> Option<&MasteryReward> {
        let claimed = self.claimed_count();
        self.gw3_rewards.iter().find(|r| r.threshold > claimed)
    }

    /// Mastery progress ratio capped at `1.0`.
    #[must_use]
    pub fn mastery_ratio(&self) -> f32 {
        if self.target_count == 0 {
            return 1.0;
        }
        (self.claimed_count() as f32 / self.target_count as f32).min(1.0)
    }

    #[must_use]
    pub fn is_mastery_complete(&self) -> bool {
        self.claimed_count() >= self.target_count
    }
}

/// User-defined target for a specific category (e.g., "Reach 21/35 in Fundamentals").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryGoal {
    pub category_id: CategoryId,
    pub target_count: u32,
}

/// Persisted user configuration and customizations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPreferences {
    pub api_key: Option<ApiKey>,
    pub auto_sync_seconds: u64,
    pub favorites: BTreeSet<AchievementId>,
    pub category_goals: BTreeMap<CategoryId, u32>,
    pub notes: BTreeMap<AchievementId, String>,
    pub demo_mode: bool,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            api_key: None,
            auto_sync_seconds: 180,
            favorites: BTreeSet::new(),
            category_goals: BTreeMap::new(),
            notes: BTreeMap::new(),
            demo_mode: false,
        }
    }
}
