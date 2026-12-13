use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use hom_domain::UserPreferences;
use hom_domain::ports::{PersistenceError, UserPreferencesRepository};

/// Atomic JSON repository storing user preferences in `%APPDATA%\hom-tracker\preferences.json`.
#[derive(Debug, Clone)]
pub struct JsonUserPreferencesRepository {
    file_path: PathBuf,
}

impl JsonUserPreferencesRepository {
    pub fn default_location() -> Result<Self, PersistenceError> {
        let dirs = ProjectDirs::from("com", "Valkhes", "hom-tracker").ok_or_else(|| {
            PersistenceError::ReadFailed(
                "impossible de déterminer le dossier AppData de l'utilisateur".to_owned(),
            )
        })?;
        Ok(Self {
            file_path: dirs.config_dir().join("preferences.json"),
        })
    }

    #[must_use]
    pub fn with_path(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    #[must_use]
    pub fn file_path(&self) -> &PathBuf {
        &self.file_path
    }
}

impl UserPreferencesRepository for JsonUserPreferencesRepository {
    fn load(&self) -> Result<UserPreferences, PersistenceError> {
        if !self.file_path.exists() {
            return Ok(UserPreferences::default());
        }
        let raw = fs::read_to_string(&self.file_path)
            .map_err(|e| PersistenceError::ReadFailed(e.to_string()))?;
        serde_json::from_str(&raw).map_err(|e| PersistenceError::ReadFailed(e.to_string()))
    }

    fn save(&self, prefs: &UserPreferences) -> Result<(), PersistenceError> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| PersistenceError::WriteFailed(e.to_string()))?;
        }
        let json = serde_json::to_string_pretty(prefs)
            .map_err(|e| PersistenceError::WriteFailed(e.to_string()))?;

        // Atomic write via temporary file in the same directory
        let tmp_path = self.file_path.with_extension("json.tmp");
        fs::write(&tmp_path, json).map_err(|e| PersistenceError::WriteFailed(e.to_string()))?;
        fs::rename(&tmp_path, &self.file_path)
            .map_err(|e| PersistenceError::WriteFailed(e.to_string()))?;
        Ok(())
    }
}
