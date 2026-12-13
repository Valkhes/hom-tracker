use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Strongly-typed GW2 achievement identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AchievementId(pub u32);

impl fmt::Display for AchievementId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Strongly-typed GW2 achievement category identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CategoryId(pub u32);

impl fmt::Display for CategoryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Validation errors for an ArenaNet API key.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApiKeyError {
    #[error("la clé API ne peut pas être vide")]
    Empty,
    #[error("format de clé API ArenaNet invalide (attendu : 72 caractères hexadécimaux séparés par des tirets)")]
    InvalidFormat,
}

/// Validated ArenaNet API key value object.
///
/// Redacts the secret in `Debug` output so keys never leak into logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApiKey(String);

impl ApiKey {
    /// Parses and validates an ArenaNet API key.
    pub fn parse(raw: &str) -> Result<Self, ApiKeyError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ApiKeyError::Empty);
        }
        // Standard ArenaNet API v2 key length is 72 characters (UUID-UUID style, alphanumeric + '-').
        let valid_chars = trimmed
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-');
        if trimmed.len() < 32 || !valid_chars || !trimmed.contains('-') {
            return Err(ApiKeyError::InvalidFormat);
        }
        Ok(Self(trimmed.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns a masked representation suitable for display in UI/logs.
    #[must_use]
    pub fn masked(&self) -> String {
        let len = self.0.len();
        if len <= 10 {
            return "****".to_owned();
        }
        format!("{}...{}", &self.0[..6], &self.0[len - 4..])
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ApiKey").field(&self.masked()).finish()
    }
}

/// Quantitative progress on an underlying GW2 achievement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    current: u32,
    max: u32,
}

impl Progress {
    #[must_use]
    pub fn new(current: u32, max: u32) -> Self {
        let safe_max = max.max(1);
        Self {
            current: current.min(safe_max),
            max: safe_max,
        }
    }

    #[must_use]
    pub const fn zero(max: u32) -> Self {
        let safe_max = if max == 0 { 1 } else { max };
        Self {
            current: 0,
            max: safe_max,
        }
    }

    #[must_use]
    pub const fn completed(max: u32) -> Self {
        let safe_max = if max == 0 { 1 } else { max };
        Self {
            current: safe_max,
            max: safe_max,
        }
    }

    #[must_use]
    pub const fn current(self) -> u32 {
        self.current
    }

    #[must_use]
    pub const fn max(self) -> u32 {
        self.max
    }

    #[must_use]
    pub const fn remaining(self) -> u32 {
        self.max.saturating_sub(self.current)
    }

    /// Completion ratio in `[0.0, 1.0]`.
    #[must_use]
    pub fn ratio(self) -> f32 {
        self.current as f32 / self.max as f32
    }

    /// Completion percentage in `[0.0, 100.0]`.
    #[must_use]
    pub fn percent(self) -> f32 {
        self.ratio() * 100.0
    }

    #[must_use]
    pub const fn is_complete(self) -> bool {
        self.current >= self.max
    }
}

/// Completion lifecycle of a GW2 -> GW3 Hall of Monuments objective.
///
/// Reflects ArenaNet's 2-layer architecture (`tiers: [{ count: 2 }]` on wrapper):
/// - `current == 0` -> `NotStarted` or `InProgress` (depending on underlying source achievement)
/// - `current == 1` -> `ReadyToClaim` (finished in-game, user just needs to click Claim!)
/// - `current >= 2` / `done == true` -> `Claimed`
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CompletionState {
    NotStarted,
    InProgress,
    ReadyToClaim,
    Claimed,
}

impl CompletionState {
    #[must_use]
    pub fn from_api_state(
        wrapper_current: u32,
        wrapper_done: bool,
        source_progress: Option<Progress>,
    ) -> Self {
        if wrapper_done || wrapper_current >= 2 {
            Self::Claimed
        } else if wrapper_current == 1 {
            Self::ReadyToClaim
        } else if let Some(p) = source_progress {
            if p.is_complete() {
                Self::ReadyToClaim
            } else if p.current() > 0 {
                Self::InProgress
            } else {
                Self::NotStarted
            }
        } else {
            Self::NotStarted
        }
    }

    #[must_use]
    pub const fn is_claimed(self) -> bool {
        matches!(self, Self::Claimed)
    }

    #[must_use]
    pub const fn is_ready_to_claim(self) -> bool {
        matches!(self, Self::ReadyToClaim)
    }

    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::NotStarted => "À faire",
            Self::InProgress => "En cours",
            Self::ReadyToClaim => "À revendiquer !",
            Self::Claimed => "Validé",
        }
    }
}

/// Primary gameplay mode associated with an objective or current player location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GameMode {
    PvE,
    Fractals,
    Raids,
    PvP,
    WvW,
}

impl GameMode {
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::PvE => "PvE",
            Self::Fractals => "Fractales",
            Self::Raids => "Raids / Convergences",
            Self::PvP => "JcJ",
            Self::WvW => "McM",
        }
    }

    #[must_use]
    pub const fn all() -> [Self; 5] {
        [Self::PvE, Self::Fractals, Self::Raids, Self::PvP, Self::WvW]
    }
}

/// Curated difficulty / grind tier for an objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    Trivial,
    Easy,
    Medium,
    Hard,
    LongGrind,
}

impl Difficulty {
    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Trivial => "Instantané",
            Self::Easy => "Rapide",
            Self::Medium => "Moyen",
            Self::Hard => "Long",
            Self::LongGrind => "Très long grind",
        }
    }
}

/// Curated time estimate in minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DurationEstimate(pub u32);

impl DurationEstimate {
    /// Estimates remaining minutes proportionally to remaining progress.
    #[must_use]
    pub fn remaining_for(self, progress: Progress, state: CompletionState) -> u32 {
        match state {
            CompletionState::Claimed => 0,
            CompletionState::ReadyToClaim => 1,
            CompletionState::NotStarted | CompletionState::InProgress => {
                let remaining_ratio = 1.0 - progress.ratio();
                ((self.0 as f32) * remaining_ratio).ceil().max(5.0) as u32
            }
        }
    }

    #[must_use]
    pub fn format_human(minutes: u32) -> String {
        if minutes < 60 {
            format!("~{minutes} min")
        } else {
            let hours = minutes / 60;
            let mins = minutes % 60;
            if mins == 0 {
                format!("~{hours}h")
            } else {
                format!("~{hours}h{mins:02}")
            }
        }
    }
}

/// Real-time game context exposed legally by Guild Wars 2's MumbleLink shared memory.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LiveContext {
    pub game_running: bool,
    pub character_name: Option<String>,
    pub map_id: Option<u32>,
    pub current_mode: Option<GameMode>,
    pub in_combat: bool,
    pub tick: u32,
}

impl LiveContext {
    #[must_use]
    pub fn disconnected() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_validation_and_redaction() {
        assert_eq!(ApiKey::parse("  "), Err(ApiKeyError::Empty));
        assert_eq!(ApiKey::parse("short"), Err(ApiKeyError::InvalidFormat));
        assert_eq!(
            ApiKey::parse("ZZZZZZZZ-0000-0000-0000-0000000000000000"),
            Err(ApiKeyError::InvalidFormat)
        );

        let key = ApiKey::parse(
            "12345678-1234-1234-1234-1234567890ABCDEF1234-1234-1234-1234-1234567890AB",
        )
        .expect("valid key");
        let debug_str = format!("{key:?}");
        assert!(!debug_str.contains("1234567890ABCDEF"));
        assert!(debug_str.contains("123456...90AB"));
    }

    #[test]
    fn completion_state_respects_two_layer_semantics() {
        assert_eq!(
            CompletionState::from_api_state(2, true, Some(Progress::new(50, 50))),
            CompletionState::Claimed
        );
        assert_eq!(
            CompletionState::from_api_state(1, false, Some(Progress::new(50, 50))),
            CompletionState::ReadyToClaim
        );
        assert_eq!(
            CompletionState::from_api_state(0, false, Some(Progress::new(40, 50))),
            CompletionState::InProgress
        );
        assert_eq!(
            CompletionState::from_api_state(0, false, Some(Progress::new(0, 50))),
            CompletionState::NotStarted
        );
    }

    #[test]
    fn remaining_duration_scales_with_progress() {
        let est = DurationEstimate(100);
        let half = Progress::new(50, 100);
        assert_eq!(est.remaining_for(half, CompletionState::InProgress), 50);
        assert_eq!(est.remaining_for(half, CompletionState::ReadyToClaim), 1);
        assert_eq!(est.remaining_for(half, CompletionState::Claimed), 0);
    }
}
