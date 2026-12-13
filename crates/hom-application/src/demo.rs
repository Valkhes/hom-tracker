use std::collections::BTreeMap;

use hom_domain::aggregate::AccountAchievementState;
use hom_domain::{AchievementId, CuratedCatalog, Difficulty};

/// Generates deterministic, realistic account progress for Demo Mode so the user
/// can explore every tracker screen (ReadyToClaim alerts, Quick Wins, partial progress,
/// category margins) without needing an API key right away.
#[must_use]
pub fn build_demo_account_progress(
    catalog: &CuratedCatalog,
) -> BTreeMap<AchievementId, AccountAchievementState> {
    let mut map = BTreeMap::new();

    // Mark intro done
    map.insert(
        catalog.intro_achievement_id,
        AccountAchievementState {
            id: catalog.intro_achievement_id,
            current: 7,
            max: 7,
            done: true,
        },
    );

    for (idx, obj) in catalog.objectives.iter().enumerate() {
        let bucket = idx % 10;
        match bucket {
            // ~30% already claimed
            0..=2 if obj.difficulty != Difficulty::LongGrind => {
                map.insert(
                    obj.wrapper_id,
                    AccountAchievementState {
                        id: obj.wrapper_id,
                        current: 2,
                        max: 2,
                        done: true,
                    },
                );
            }
            // ~10% Ready to Claim in-game!
            3 => {
                map.insert(
                    obj.wrapper_id,
                    AccountAchievementState {
                        id: obj.wrapper_id,
                        current: 1,
                        max: 2,
                        done: false,
                    },
                );
                if let Some(src) = obj.source_id {
                    map.insert(
                        src,
                        AccountAchievementState {
                            id: src,
                            current: obj.default_max,
                            max: obj.default_max,
                            done: true,
                        },
                    );
                }
            }
            // ~20% high partial progress (75%-92%) -> great Quick Wins!
            4..=5 => {
                if let Some(src) = obj.source_id
                    && obj.default_max > 1
                {
                    let cur = ((obj.default_max as f32) * 0.84).round().max(1.0) as u32;
                    map.insert(
                        src,
                        AccountAchievementState {
                            id: src,
                            current: cur.min(obj.default_max.saturating_sub(1)),
                            max: obj.default_max,
                            done: false,
                        },
                    );
                }
            }
            // ~20% mid partial progress (30%-55%)
            6..=7 => {
                if let Some(src) = obj.source_id
                    && obj.default_max > 1
                {
                    let cur = ((obj.default_max as f32) * 0.42).round().max(1.0) as u32;
                    map.insert(
                        src,
                        AccountAchievementState {
                            id: src,
                            current: cur.min(obj.default_max.saturating_sub(1)),
                            max: obj.default_max,
                            done: false,
                        },
                    );
                }
            }
            // Remaining ~20% not started yet
            _ => {}
        }
    }

    map
}
