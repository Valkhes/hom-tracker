use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use hom_domain::CuratedCatalog;
use hom_domain::ports::{CuratedCatalogRepository, PersistenceError};
use tracing::{info, warn};

const EMBEDDED_CATALOG_JSON: &str = include_str!("../../../../data/hom_catalog.json");

/// Loads the curated Hall of Monuments catalog embedded in the binary,
/// allowing an optional local override at `%APPDATA%\hom-tracker\catalog_override.json`.
#[derive(Debug, Clone)]
pub struct EmbeddedCuratedCatalogRepository {
    override_path: Option<PathBuf>,
}

impl EmbeddedCuratedCatalogRepository {
    #[must_use]
    pub fn new() -> Self {
        let override_path = ProjectDirs::from("com", "Valkhes", "hom-tracker")
            .map(|d| d.config_dir().join("catalog_override.json"));
        Self { override_path }
    }
}

impl Default for EmbeddedCuratedCatalogRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl CuratedCatalogRepository for EmbeddedCuratedCatalogRepository {
    fn load_catalog(&self) -> Result<CuratedCatalog, PersistenceError> {
        if let Some(path) = &self.override_path
            && path.exists()
        {
            match fs::read_to_string(path).and_then(|raw| {
                serde_json::from_str::<CuratedCatalog>(&raw)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
            }) {
                Ok(custom) => {
                    info!("Catalogue HoM personnalisé chargé depuis {}", path.display());
                    return Ok(custom);
                }
                Err(err) => {
                    warn!(
                        "Impossible de lire catalog_override.json ({err}), fallback sur le catalogue embarqué"
                    );
                }
            }
        }

        serde_json::from_str(EMBEDDED_CATALOG_JSON)
            .map_err(|e| PersistenceError::ReadFailed(format!("catalogue embarqué invalide : {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_parses_cleanly_with_all_102_objectives() {
        let repo = EmbeddedCuratedCatalogRepository {
            override_path: None,
        };
        let catalog = repo.load_catalog().expect("embedded catalog must parse");
        assert_eq!(catalog.categories.len(), 3);
        assert_eq!(catalog.objectives.len(), 102);
    }
}
