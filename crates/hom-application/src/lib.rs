//! Application layer (Use Cases) for the Hall of Monuments tracker.
//!
//! Orchestrates domain aggregates and domain services strictly through
//! outbound port traits from `hom-domain`. Contains zero UI or HTTP details.

pub mod demo;
pub mod dto;
pub mod use_cases;

pub use dto::{SyncState, TrackerSnapshot};
pub use use_cases::{ApplicationError, TrackerApplication};
