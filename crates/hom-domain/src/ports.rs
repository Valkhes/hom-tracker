use std::collections::BTreeMap;

use thiserror::Error;

use crate::aggregate::AccountAchievementState;
use crate::entities::{CuratedCatalog, UserPreferences};
use crate::value_objects::{AchievementId, ApiKey, LiveContext};

/// Domain-level error for external GW2 API operations.
#[derive(Debug, Error)]
pub enum Gw2PortError {
    #[error("clé API invalide ou révoquée (HTTP 401/403)")]
    Unauthorized,
    #[error("permissions insuffisantes sur la clé API (requis : account, progression)")]
    MissingPermissions,
    #[error("API Guild Wars 2 temporairement indisponible : {0}")]
    Unavailable(String),
    #[error("réponse inattendue de l'API GW2 : {0}")]
    InvalidResponse(String),
}

/// Domain-level error for local persistence operations.
#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("impossible de lire les données locales : {0}")]
    ReadFailed(String),
    #[error("impossible d'enregistrer les données locales : {0}")]
    WriteFailed(String),
}

/// Metadata returned when verifying an ArenaNet API key via `/v2/tokeninfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    pub name: String,
    pub permissions: Vec<String>,
}

impl TokenInfo {
    #[must_use]
    pub fn has_progression_scope(&self) -> bool {
        self.permissions.iter().any(|p| p == "progression")
    }
}

/// Outbound Port: Fetches account progression and live catalog metadata from Guild Wars 2.
pub trait Gw2ProgressPort: Send + Sync {
    /// Verifies an API key and returns its token metadata.
    fn verify_token(&self, api_key: &ApiKey) -> Result<TokenInfo, Gw2PortError>;

    /// Fetches account achievement progress for the Hall of Monuments.
    fn fetch_account_achievements(
        &self,
        api_key: &ApiKey,
    ) -> Result<BTreeMap<AchievementId, AccountAchievementState>, Gw2PortError>;

    /// Fetches live French titles/requirements from GW2 API to keep the catalog fresh
    /// when ArenaNet adds new categories or adjusts text.
    fn enrich_catalog(&self, catalog: &mut CuratedCatalog) -> Result<(), Gw2PortError>;
}

/// Outbound Port: Reads real-time game telemetry (GW2 MumbleLink shared memory).
pub trait LiveGameTelemetryPort: Send + Sync {
    fn read_live_context(&self) -> LiveContext;
}

/// Outbound Port: Loads and saves local user preferences (API key, favorites, goals, notes).
pub trait UserPreferencesRepository: Send + Sync {
    fn load(&self) -> Result<UserPreferences, PersistenceError>;
    fn save(&self, prefs: &UserPreferences) -> Result<(), PersistenceError>;
}

/// Outbound Port: Loads the curated Hall of Monuments catalog (mappings, duration estimates, tips).
pub trait CuratedCatalogRepository: Send + Sync {
    fn load_catalog(&self) -> Result<CuratedCatalog, PersistenceError>;
}
