use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::Utc;
use hom_domain::aggregate::AccountAchievementState;
use hom_domain::ports::{
    CuratedCatalogRepository, Gw2PortError, Gw2ProgressPort, LiveGameTelemetryPort,
    PersistenceError, TokenInfo, UserPreferencesRepository,
};
use hom_domain::{
    AchievementId, ApiKey, ApiKeyError, CategoryId, CuratedCatalog, FocusFilter,
    FocusRecommendation, HallOfMonuments, LiveContext, PriorityEngine, SessionSummary,
    UserPreferences,
};
use thiserror::Error;
use tracing::{info, warn};

use crate::demo::build_demo_account_progress;
use crate::dto::{SyncState, TrackerSnapshot};

#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error(transparent)]
    InvalidApiKey(#[from] ApiKeyError),
    #[error(transparent)]
    Gw2Api(#[from] Gw2PortError),
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
}

/// Application Facade grouping all Hall of Monuments use cases.
pub struct TrackerApplication {
    gw2_port: Arc<dyn Gw2ProgressPort>,
    telemetry_port: Arc<dyn LiveGameTelemetryPort>,
    prefs_repo: Arc<dyn UserPreferencesRepository>,
    catalog_repo: Arc<dyn CuratedCatalogRepository>,
    catalog: CuratedCatalog,
    prefs: UserPreferences,
    last_progress: BTreeMap<AchievementId, AccountAchievementState>,
    session: Option<SessionSummary>,
    sync_state: SyncState,
}

impl std::fmt::Debug for TrackerApplication {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackerApplication")
            .field("objectives", &self.catalog.objectives.len())
            .field("sync_state", &self.sync_state)
            .finish_non_exhaustive()
    }
}

impl TrackerApplication {
    /// Initializes the application by loading the curated catalog and persisted user preferences.
    pub fn bootstrap(
        gw2_port: Arc<dyn Gw2ProgressPort>,
        telemetry_port: Arc<dyn LiveGameTelemetryPort>,
        prefs_repo: Arc<dyn UserPreferencesRepository>,
        catalog_repo: Arc<dyn CuratedCatalogRepository>,
    ) -> Result<Self, ApplicationError> {
        let catalog = catalog_repo.load_catalog()?;
        let prefs = match prefs_repo.load() {
            Ok(p) => p,
            Err(err) => {
                warn!("Impossible de charger les préférences ({err}), valeurs par défaut utilisées");
                UserPreferences::default()
            }
        };

        let mut app = Self {
            gw2_port,
            telemetry_port,
            prefs_repo,
            catalog_repo,
            catalog,
            prefs,
            last_progress: BTreeMap::new(),
            session: None,
            sync_state: SyncState::Idle,
        };

        if app.prefs.demo_mode {
            app.last_progress = build_demo_account_progress(&app.catalog);
            app.sync_state = SyncState::DemoMode;
        }

        Ok(app)
    }

    /// Returns a fresh snapshot for the UI without triggering network calls.
    #[must_use]
    pub fn snapshot(&self) -> TrackerSnapshot {
        let live = self.telemetry_port.read_live_context();
        let hom = HallOfMonuments::build(
            &self.catalog,
            &self.last_progress,
            &self.prefs,
            self.session.as_ref(),
            self.prefs.demo_mode,
        );
        TrackerSnapshot {
            hom,
            prefs: self.prefs.clone(),
            live,
            sync_state: self.sync_state.clone(),
        }
    }

    /// Reads only live MumbleLink telemetry (fast, local shared memory, 0 network).
    #[must_use]
    pub fn poll_live_context(&self) -> LiveContext {
        self.telemetry_port.read_live_context()
    }

    /// Use Case: Synchronizes account progress from GW2 API v2 (or Demo Mode).
    pub fn sync_progress(&mut self) -> Result<TrackerSnapshot, ApplicationError> {
        if self.prefs.demo_mode {
            self.last_progress = build_demo_account_progress(&self.catalog);
            self.sync_state = SyncState::DemoMode;
            let snap = self.snapshot();
            self.session = Some(snap.hom.session.clone());
            return Ok(snap);
        }

        let Some(api_key) = self.prefs.api_key.clone() else {
            self.sync_state = SyncState::Idle;
            return Ok(self.snapshot());
        };

        // Best-effort live catalog refresh (titles/requirements) without blocking progress sync
        if let Err(err) = self.gw2_port.enrich_catalog(&mut self.catalog) {
            warn!("Enrichissement catalogue GW2 ignoré : {err}");
        }

        let token_info = self.gw2_port.verify_token(&api_key)?;
        if !token_info.has_progression_scope() {
            let err = Gw2PortError::MissingPermissions;
            self.sync_state = SyncState::Error(err.to_string());
            return Err(ApplicationError::Gw2Api(err));
        }

        match self.gw2_port.fetch_account_achievements(&api_key) {
            Ok(progress) => {
                info!("Synchronisé {} entrées de succès GW2", progress.len());
                self.last_progress = progress;
                self.sync_state = SyncState::Synced {
                    at: Utc::now(),
                    account_label: token_info.name,
                };
                let snap = self.snapshot();
                self.session = Some(snap.hom.session.clone());
                Ok(snap)
            }
            Err(err) => {
                self.sync_state = SyncState::Error(err.to_string());
                Err(ApplicationError::Gw2Api(err))
            }
        }
    }

    /// Use Case: Validates and persists an ArenaNet API key.
    pub fn set_api_key(&mut self, raw_key: &str) -> Result<TokenInfo, ApplicationError> {
        let key = ApiKey::parse(raw_key)?;
        let info = self.gw2_port.verify_token(&key)?;
        if !info.has_progression_scope() {
            return Err(ApplicationError::Gw2Api(Gw2PortError::MissingPermissions));
        }
        self.prefs.api_key = Some(key);
        self.prefs.demo_mode = false;
        self.session = None;
        self.prefs_repo.save(&self.prefs)?;
        Ok(info)
    }

    /// Use Case: Clears saved API key.
    pub fn clear_api_key(&mut self) -> Result<TrackerSnapshot, ApplicationError> {
        self.prefs.api_key = None;
        self.last_progress.clear();
        self.session = None;
        self.sync_state = SyncState::Idle;
        self.prefs_repo.save(&self.prefs)?;
        Ok(self.snapshot())
    }

    /// Use Case: Toggles Demo Mode on/off.
    pub fn set_demo_mode(&mut self, enabled: bool) -> Result<TrackerSnapshot, ApplicationError> {
        self.prefs.demo_mode = enabled;
        self.session = None;
        if enabled {
            self.last_progress = build_demo_account_progress(&self.catalog);
            self.sync_state = SyncState::DemoMode;
        } else {
            self.last_progress.clear();
            self.sync_state = SyncState::Idle;
        }
        self.prefs_repo.save(&self.prefs)?;
        let snap = self.snapshot();
        self.session = Some(snap.hom.session.clone());
        Ok(snap)
    }

    /// Use Case: Toggles favorite state on a Hall of Monuments objective.
    pub fn toggle_favorite(
        &mut self,
        wrapper_id: AchievementId,
    ) -> Result<TrackerSnapshot, ApplicationError> {
        if !self.prefs.favorites.remove(&wrapper_id) {
            self.prefs.favorites.insert(wrapper_id);
        }
        self.prefs_repo.save(&self.prefs)?;
        Ok(self.snapshot())
    }

    /// Use Case: Sets or clears a personal category goal.
    pub fn set_category_goal(
        &mut self,
        category_id: CategoryId,
        target: Option<u32>,
    ) -> Result<TrackerSnapshot, ApplicationError> {
        match target {
            Some(t) => {
                self.prefs.category_goals.insert(category_id, t);
            }
            None => {
                self.prefs.category_goals.remove(&category_id);
            }
        }
        self.prefs_repo.save(&self.prefs)?;
        Ok(self.snapshot())
    }

    /// Use Case: Updates auto-sync polling interval in seconds (clamped to `[60, 1800]`).
    pub fn set_auto_sync_seconds(
        &mut self,
        seconds: u64,
    ) -> Result<TrackerSnapshot, ApplicationError> {
        self.prefs.auto_sync_seconds = seconds.clamp(60, 1800);
        self.prefs_repo.save(&self.prefs)?;
        Ok(self.snapshot())
    }

    /// Use Case: Reloads catalog from repository (e.g. if user edited an override file).
    pub fn reload_catalog(&mut self) -> Result<TrackerSnapshot, ApplicationError> {
        self.catalog = self.catalog_repo.load_catalog()?;
        Ok(self.snapshot())
    }

    /// Use Case: Computes ranked focus recommendations using [`PriorityEngine`].
    #[must_use]
    pub fn compute_focus_plan(
        snapshot: &TrackerSnapshot,
        filter: &FocusFilter,
    ) -> Vec<FocusRecommendation> {
        PriorityEngine::recommend(
            &snapshot.hom,
            &snapshot.prefs.category_goals,
            &snapshot.live,
            filter,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use hom_domain::{
        CuratedCategoryMeta, CuratedObjectiveMeta, Difficulty, DurationEstimate, GameMode,
        MasteryReward,
    };

    use super::*;

    struct FakeGw2Port;
    impl Gw2ProgressPort for FakeGw2Port {
        fn verify_token(&self, _api_key: &ApiKey) -> Result<TokenInfo, Gw2PortError> {
            Ok(TokenInfo {
                name: "TestKey".to_owned(),
                permissions: vec!["account".to_owned(), "progression".to_owned()],
            })
        }

        fn fetch_account_achievements(
            &self,
            _api_key: &ApiKey,
        ) -> Result<BTreeMap<AchievementId, AccountAchievementState>, Gw2PortError> {
            let mut m = BTreeMap::new();
            m.insert(
                AchievementId(1),
                AccountAchievementState {
                    id: AchievementId(1),
                    current: 1,
                    max: 2,
                    done: false,
                },
            );
            Ok(m)
        }

        fn enrich_catalog(&self, _catalog: &mut CuratedCatalog) -> Result<(), Gw2PortError> {
            Ok(())
        }
    }

    struct FakeTelemetry;
    impl LiveGameTelemetryPort for FakeTelemetry {
        fn read_live_context(&self) -> LiveContext {
            LiveContext::disconnected()
        }
    }

    struct InMemoryPrefs(Mutex<UserPreferences>);
    impl UserPreferencesRepository for InMemoryPrefs {
        fn load(&self) -> Result<UserPreferences, PersistenceError> {
            Ok(self.0.lock().expect("lock").clone())
        }
        fn save(&self, prefs: &UserPreferences) -> Result<(), PersistenceError> {
            *self.0.lock().expect("lock") = prefs.clone();
            Ok(())
        }
    }

    struct StaticCatalog;
    impl CuratedCatalogRepository for StaticCatalog {
        fn load_catalog(&self) -> Result<CuratedCatalog, PersistenceError> {
            Ok(CuratedCatalog {
                schema_version: 1,
                group_id: "g".to_owned(),
                categories: vec![CuratedCategoryMeta {
                    id: CategoryId(499),
                    name: "Les fondamentaux".to_owned(),
                    mastery_achievement_id: AchievementId(10076),
                    mastery_claim_id: AchievementId(9588),
                    target_count: 1,
                    tier_thresholds: vec![1],
                    gw3_rewards: vec![MasteryReward {
                        threshold: 1,
                        label: "Reward".to_owned(),
                    }],
                }],
                meta_mastery_id: AchievementId(9639),
                meta_campaigns_id: AchievementId(10059),
                intro_achievement_id: AchievementId(10122),
                objectives: vec![CuratedObjectiveMeta {
                    wrapper_id: AchievementId(1),
                    source_id: None,
                    category_id: CategoryId(499),
                    name: "Test Objective".to_owned(),
                    default_max: 1,
                    requirement: "Req".to_owned(),
                    mode: GameMode::PvE,
                    difficulty: Difficulty::Easy,
                    estimated_minutes: DurationEstimate(20),
                    solo_friendly: true,
                    requires_archivist_visit: false,
                    tags: vec![],
                    tip: None,
                }],
            })
        }
    }

    #[test]
    fn toggle_favorite_and_sync_use_cases_work() {
        let mut app = TrackerApplication::bootstrap(
            Arc::new(FakeGw2Port),
            Arc::new(FakeTelemetry),
            Arc::new(InMemoryPrefs(Mutex::new(UserPreferences::default()))),
            Arc::new(StaticCatalog),
        )
        .expect("bootstrap");

        app.set_api_key("12345678-1234-1234-1234-1234567890ABCDEF1234-1234-1234-1234-1234567890AB")
            .expect("set key");
        let snap = app.sync_progress().expect("sync");
        assert_eq!(snap.hom.meta.total_ready_to_claim, 1);

        let snap = app.toggle_favorite(AchievementId(1)).expect("fav");
        assert!(snap.prefs.favorites.contains(&AchievementId(1)));
    }
}
