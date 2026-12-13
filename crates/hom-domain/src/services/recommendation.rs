use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::aggregate::HallOfMonuments;
use crate::entities::{MonumentCategory, MonumentObjective};
use crate::value_objects::{
    AchievementId, CategoryId, CompletionState, Difficulty, GameMode, LiveContext,
};

/// Human-readable reason explaining why the [`PriorityEngine`] ranked an objective high.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecommendationReason {
    ReadyToClaim,
    Favorite,
    MatchesActiveGoal { remaining_to_goal: u32 },
    AlmostDone { percent: u32 },
    QuickWin { estimated_remaining_min: u32 },
    MatchesLiveGameMode(GameMode),
    NeedsArchivistSync,
    HelpsNextRewardTier { remaining_for_tier: u32 },
}

impl RecommendationReason {
    #[must_use]
    pub fn label_fr(&self) -> String {
        match self {
            Self::ReadyToClaim => "Déjà terminé : clique sur Revendiquer en jeu !".to_owned(),
            Self::Favorite => "Épinglé dans tes favoris".to_owned(),
            Self::MatchesActiveGoal { remaining_to_goal } => {
                format!("Avance ton objectif perso (plus que {remaining_to_goal})")
            }
            Self::AlmostDone { percent } => format!("Presque fini ({percent}%)"),
            Self::QuickWin {
                estimated_remaining_min,
            } => format!("Rapide (~{estimated_remaining_min} min rest.)"),
            Self::MatchesLiveGameMode(mode) => {
                format!("Tu es actuellement en {}", mode.label_fr())
            }
            Self::NeedsArchivistSync => {
                "Parle à l'Archiviste (Œil du Nord) pour synchro rétroactive".to_owned()
            }
            Self::HelpsNextRewardTier { remaining_for_tier } => {
                format!("Plus que {remaining_for_tier} pour le prochain palier GW3")
            }
        }
    }
}

/// Optional filters applied when generating focus recommendations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FocusFilter {
    pub category_id: Option<CategoryId>,
    pub mode: Option<GameMode>,
    pub solo_only: bool,
    pub favorites_only: bool,
    pub hide_long_grinds_when_margin_allows: bool,
    pub max_results: usize,
}

/// A scored recommendation produced by [`PriorityEngine`].
#[derive(Debug, Clone, PartialEq)]
pub struct FocusRecommendation {
    pub wrapper_id: AchievementId,
    pub category_id: CategoryId,
    pub category_name: String,
    pub name: String,
    pub score: f32,
    pub estimated_remaining_minutes: u32,
    pub progress_percent: f32,
    pub state: CompletionState,
    pub mode: GameMode,
    pub difficulty: Difficulty,
    pub is_favorite: bool,
    pub reasons: Vec<RecommendationReason>,
}

/// Pure Domain Service that ranks incomplete Hall of Monuments objectives
/// to answer: *"What should I focus on next for the fastest GW3 progress?"*
#[derive(Debug, Default)]
pub struct PriorityEngine;

impl PriorityEngine {
    #[must_use]
    pub fn recommend(
        hom: &HallOfMonuments,
        category_goals: &BTreeMap<CategoryId, u32>,
        live: &LiveContext,
        filter: &FocusFilter,
    ) -> Vec<FocusRecommendation> {
        let mut results = Vec::new();

        for cat in &hom.categories {
            if let Some(target_cat) = filter.category_id
                && cat.id != target_cat
            {
                continue;
            }

            let effective_goal = category_goals
                .get(&cat.id)
                .copied()
                .unwrap_or(cat.target_count);
            let remaining_to_goal = effective_goal.saturating_sub(cat.claimed_count());
            let non_grind_incomplete = cat
                .objectives
                .iter()
                .filter(|o| !o.state.is_claimed() && o.difficulty != Difficulty::LongGrind)
                .count() as u32;
            let can_skip_grinds = non_grind_incomplete >= remaining_to_goal;

            for obj in &cat.objectives {
                if obj.state.is_claimed() {
                    continue;
                }
                if filter.solo_only && !obj.solo_friendly {
                    continue;
                }
                if filter.favorites_only && !obj.is_favorite {
                    continue;
                }
                if let Some(mode) = filter.mode
                    && obj.mode != mode
                {
                    continue;
                }
                if filter.hide_long_grinds_when_margin_allows
                    && can_skip_grinds
                    && obj.difficulty == Difficulty::LongGrind
                    && !obj.is_favorite
                    && !obj.state.is_ready_to_claim()
                    && obj.progress.percent() < 75.0
                {
                    continue;
                }

                let (score, reasons) = Self::score_objective(
                    cat,
                    obj,
                    remaining_to_goal,
                    can_skip_grinds,
                    live,
                );

                results.push(FocusRecommendation {
                    wrapper_id: obj.wrapper_id,
                    category_id: cat.id,
                    category_name: cat.name.clone(),
                    name: obj.name.clone(),
                    score,
                    estimated_remaining_minutes: obj.estimated_remaining_minutes(),
                    progress_percent: obj.progress.percent(),
                    state: obj.state,
                    mode: obj.mode,
                    difficulty: obj.difficulty,
                    is_favorite: obj.is_favorite,
                    reasons,
                });
            }
        }

        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.estimated_remaining_minutes
                        .cmp(&b.estimated_remaining_minutes)
                })
                .then_with(|| a.name.cmp(&b.name))
        });

        if filter.max_results > 0 {
            results.truncate(filter.max_results);
        }

        results
    }

    fn score_objective(
        cat: &MonumentCategory,
        obj: &MonumentObjective,
        remaining_to_goal: u32,
        can_skip_grinds: bool,
        live: &LiveContext,
    ) -> (f32, Vec<RecommendationReason>) {
        let mut score = 0.0_f32;
        let mut reasons = Vec::new();

        // 1. Ready to claim in-game: instant +1 HoM point!
        if obj.state.is_ready_to_claim() {
            score += 500.0;
            reasons.push(RecommendationReason::ReadyToClaim);
        }

        // 2. User favorite boost
        if obj.is_favorite {
            score += 120.0;
            reasons.push(RecommendationReason::Favorite);
        }

        // 3. Almost done boost (nonlinear reward above 50%)
        let pct = obj.progress.percent();
        if !obj.state.is_ready_to_claim() && pct >= 50.0 {
            score += pct * 1.4;
            reasons.push(RecommendationReason::AlmostDone {
                percent: pct.round() as u32,
            });
        } else if pct > 0.0 {
            score += pct * 0.4;
        }

        // 4. Speed / Quick-Win score (inversely proportional to remaining minutes)
        let rem_min = obj.estimated_remaining_minutes();
        if !obj.state.is_ready_to_claim() {
            let speed_score = (300.0 / (rem_min as f32 + 15.0)) * 35.0;
            score += speed_score;
            if rem_min <= 90 {
                reasons.push(RecommendationReason::QuickWin {
                    estimated_remaining_min: rem_min,
                });
            }
        }

        // 5. Archivist retroactive check bonus (often instant progress!)
        if obj.requires_archivist_visit && obj.state == CompletionState::NotStarted {
            score += 35.0;
            reasons.push(RecommendationReason::NeedsArchivistSync);
        }

        // 6. Active category goal & next GW3 reward proximity
        if remaining_to_goal > 0 {
            score += 25.0;
            if remaining_to_goal <= 5 {
                score += 30.0;
                reasons.push(RecommendationReason::MatchesActiveGoal { remaining_to_goal });
            }
        } else {
            // Category mastery/goal already reached: deprioritize unless favorited
            score -= 80.0;
        }

        if let Some(next_reward) = cat.next_reward() {
            let rem_tier = next_reward.threshold.saturating_sub(cat.claimed_count());
            if rem_tier > 0 && rem_tier <= 3 {
                score += 20.0;
                reasons.push(RecommendationReason::HelpsNextRewardTier {
                    remaining_for_tier: rem_tier,
                });
            }
        }

        // 7. Live MumbleLink context boost!
        if live.game_running
            && let Some(live_mode) = live.current_mode
            && live_mode == obj.mode
        {
            score += 65.0;
            reasons.push(RecommendationReason::MatchesLiveGameMode(live_mode));
        }

        // 8. Category margin penalty for LongGrind when plenty of faster objectives remain
        if obj.difficulty == Difficulty::LongGrind
            && can_skip_grinds
            && !obj.is_favorite
            && !obj.state.is_ready_to_claim()
            && pct < 75.0
        {
            score -= 110.0;
        }

        (score, reasons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aggregate::AccountAchievementState;
    use crate::entities::{
        CuratedCatalog, CuratedCategoryMeta, CuratedObjectiveMeta, MasteryReward, UserPreferences,
    };
    use crate::value_objects::DurationEstimate;

    fn sample_catalog() -> CuratedCatalog {
        CuratedCatalog {
            schema_version: 1,
            group_id: "test".to_owned(),
            categories: vec![CuratedCategoryMeta {
                id: CategoryId(499),
                name: "Les fondamentaux".to_owned(),
                mastery_achievement_id: AchievementId(10076),
                mastery_claim_id: AchievementId(9588),
                target_count: 2,
                tier_thresholds: vec![1, 2],
                gw3_rewards: vec![MasteryReward {
                    threshold: 2,
                    label: "Reward".to_owned(),
                }],
            }],
            meta_mastery_id: AchievementId(9639),
            meta_campaigns_id: AchievementId(10059),
            intro_achievement_id: AchievementId(10122),
            objectives: vec![
                CuratedObjectiveMeta {
                    wrapper_id: AchievementId(1),
                    source_id: Some(AchievementId(101)),
                    category_id: CategoryId(499),
                    name: "Ready Objective".to_owned(),
                    default_max: 10,
                    requirement: "Req".to_owned(),
                    mode: GameMode::PvE,
                    difficulty: Difficulty::Medium,
                    estimated_minutes: DurationEstimate(120),
                    solo_friendly: true,
                    requires_archivist_visit: false,
                    tags: vec![],
                    tip: None,
                },
                CuratedObjectiveMeta {
                    wrapper_id: AchievementId(2),
                    source_id: Some(AchievementId(102)),
                    category_id: CategoryId(499),
                    name: "Quick Win".to_owned(),
                    default_max: 10,
                    requirement: "Req".to_owned(),
                    mode: GameMode::PvE,
                    difficulty: Difficulty::Trivial,
                    estimated_minutes: DurationEstimate(15),
                    solo_friendly: true,
                    requires_archivist_visit: false,
                    tags: vec![],
                    tip: None,
                },
                CuratedObjectiveMeta {
                    wrapper_id: AchievementId(3),
                    source_id: Some(AchievementId(103)),
                    category_id: CategoryId(499),
                    name: "Huge Legendary Grind".to_owned(),
                    default_max: 1,
                    requirement: "Req".to_owned(),
                    mode: GameMode::PvE,
                    difficulty: Difficulty::LongGrind,
                    estimated_minutes: DurationEstimate(2000),
                    solo_friendly: true,
                    requires_archivist_visit: false,
                    tags: vec![],
                    tip: None,
                },
                CuratedObjectiveMeta {
                    wrapper_id: AchievementId(4),
                    source_id: Some(AchievementId(104)),
                    category_id: CategoryId(499),
                    name: "WvW Match".to_owned(),
                    default_max: 10,
                    requirement: "Req".to_owned(),
                    mode: GameMode::WvW,
                    difficulty: Difficulty::Medium,
                    estimated_minutes: DurationEstimate(90),
                    solo_friendly: false,
                    requires_archivist_visit: false,
                    tags: vec![],
                    tip: None,
                },
            ],
        }
    }

    #[test]
    fn ready_to_claim_always_outranks_everything_else() {
        let catalog = sample_catalog();
        let mut progress = BTreeMap::new();
        progress.insert(
            AchievementId(1),
            AccountAchievementState {
                id: AchievementId(1),
                current: 1,
                max: 2,
                done: false,
            },
        );
        let prefs = UserPreferences::default();
        let hom = HallOfMonuments::build(&catalog, &progress, &prefs, None, false);

        let recs = PriorityEngine::recommend(
            &hom,
            &prefs.category_goals,
            &LiveContext::disconnected(),
            &FocusFilter::default(),
        );

        assert_eq!(recs[0].wrapper_id, AchievementId(1));
        assert!(recs[0].reasons.contains(&RecommendationReason::ReadyToClaim));
        assert_eq!(recs[1].wrapper_id, AchievementId(2));
        assert_eq!(recs.last().expect("last").wrapper_id, AchievementId(3));
    }

    #[test]
    fn live_mumble_context_boosts_matching_mode() {
        let catalog = sample_catalog();
        let prefs = UserPreferences::default();
        let hom = HallOfMonuments::build(&catalog, &BTreeMap::new(), &prefs, None, false);

        let live = LiveContext {
            game_running: true,
            character_name: Some("Valkhes".to_owned()),
            map_id: Some(38),
            current_mode: Some(GameMode::WvW),
            in_combat: false,
            tick: 42,
        };

        let recs = PriorityEngine::recommend(
            &hom,
            &prefs.category_goals,
            &live,
            &FocusFilter::default(),
        );
        let wvw_rec = recs
            .iter()
            .find(|r| r.wrapper_id == AchievementId(4))
            .expect("wvw recommendation present");
        assert!(
            wvw_rec
                .reasons
                .contains(&RecommendationReason::MatchesLiveGameMode(GameMode::WvW))
        );
    }
}
