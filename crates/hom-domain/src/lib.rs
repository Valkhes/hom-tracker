//! Pure Domain layer for the GW2 -> GW3 Hall of Monuments tracker.
//!
//! This crate follows Clean Architecture & Domain-Driven Design:
//! - Zero I/O, zero network, zero UI, zero runtime dependencies.
//! - Defines Ubiquitous Language value objects, entities, the [`HallOfMonuments`]
//!   aggregate root, domain services ([`PriorityEngine`]), and outbound [`ports`].

pub mod aggregate;
pub mod entities;
pub mod ports;
pub mod services;
pub mod value_objects;

pub use aggregate::{HallOfMonuments, MetaSummary, SessionSummary};
pub use entities::{
    CategoryGoal, CuratedCatalog, CuratedCategoryMeta, CuratedObjectiveMeta, MasteryReward,
    MonumentCategory, MonumentObjective, UserPreferences,
};
pub use services::recommendation::{
    FocusFilter, FocusRecommendation, PriorityEngine, RecommendationReason,
};
pub use value_objects::{
    AchievementId, ApiKey, ApiKeyError, CategoryId, CompletionState, Difficulty, DurationEstimate,
    GameMode, LiveContext, Progress,
};
