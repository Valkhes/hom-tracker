use chrono::{DateTime, Utc};
use hom_domain::{HallOfMonuments, LiveContext, UserPreferences};

/// Synchronization status shown in the UI top bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncState {
    Idle,
    Syncing,
    Synced {
        at: DateTime<Utc>,
        account_label: String,
    },
    DemoMode,
    Error(String),
}

/// Immutable snapshot delivered from the application/background worker to the UI.
#[derive(Debug, Clone)]
pub struct TrackerSnapshot {
    pub hom: HallOfMonuments,
    pub prefs: UserPreferences,
    pub live: LiveContext,
    pub sync_state: SyncState,
}
