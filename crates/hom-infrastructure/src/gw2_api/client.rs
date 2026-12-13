use std::collections::BTreeMap;
use std::time::Duration;

use hom_domain::aggregate::AccountAchievementState;
use hom_domain::ports::{Gw2PortError, Gw2ProgressPort, TokenInfo};
use hom_domain::{AchievementId, ApiKey, CuratedCatalog};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use tracing::debug;

use crate::gw2_api::models::{WireAccountAchievement, WireAchievement, WireTokenInfo};

const GW2_API_BASE: &str = "https://api.guildwars2.com/v2";
const MAX_IDS_PER_BATCH: usize = 180;

/// HTTP adapter communicating with the official Guild Wars 2 API v2.
#[derive(Debug, Clone)]
pub struct Gw2ApiAdapter {
    client: Client,
    base_url: String,
    lang: String,
}

impl Gw2ApiAdapter {
    pub fn new(lang: impl Into<String>) -> Result<Self, Gw2PortError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("hom-tracker-rust/0.1")
            .build()
            .map_err(|e| Gw2PortError::Unavailable(e.to_string()))?;

        Ok(Self {
            client,
            base_url: GW2_API_BASE.to_owned(),
            lang: lang.into(),
        })
    }

    fn map_status(status: StatusCode, body: &str) -> Gw2PortError {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                if body.to_lowercase().contains("requires scope") {
                    Gw2PortError::MissingPermissions
                } else {
                    Gw2PortError::Unauthorized
                }
            }
            _ => Gw2PortError::Unavailable(format!("HTTP {status}: {body}")),
        }
    }

    fn strip_gw2_markup(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut inside_tag = false;
        for ch in input.chars() {
            match ch {
                '<' => inside_tag = true,
                '>' => inside_tag = false,
                _ if !inside_tag => out.push(ch),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl Gw2ProgressPort for Gw2ApiAdapter {
    fn verify_token(&self, api_key: &ApiKey) -> Result<TokenInfo, Gw2PortError> {
        let url = format!("{}/tokeninfo", self.base_url);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(api_key.as_str())
            .send()
            .map_err(|e| Gw2PortError::Unavailable(e.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            return Err(Self::map_status(status, &body));
        }

        let wire: WireTokenInfo = resp
            .json()
            .map_err(|e| Gw2PortError::InvalidResponse(e.to_string()))?;

        Ok(TokenInfo {
            name: wire.name,
            permissions: wire.permissions,
        })
    }

    fn fetch_account_achievements(
        &self,
        api_key: &ApiKey,
    ) -> Result<BTreeMap<AchievementId, AccountAchievementState>, Gw2PortError> {
        let url = format!("{}/account/achievements", self.base_url);
        debug!("Fetching GW2 account achievements from {url}");

        let resp = self
            .client
            .get(&url)
            .bearer_auth(api_key.as_str())
            .send()
            .map_err(|e| Gw2PortError::Unavailable(e.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            return Err(Self::map_status(status, &body));
        }

        let entries: Vec<WireAccountAchievement> = resp
            .json()
            .map_err(|e| Gw2PortError::InvalidResponse(e.to_string()))?;

        let mut map = BTreeMap::new();
        for entry in entries {
            let id = AchievementId(entry.id);
            map.insert(
                id,
                AccountAchievementState {
                    id,
                    current: entry.current,
                    max: entry.max.max(1),
                    done: entry.done,
                },
            );
        }

        Ok(map)
    }

    fn enrich_catalog(&self, catalog: &mut CuratedCatalog) -> Result<(), Gw2PortError> {
        let mut ids: Vec<u32> = catalog
            .objectives
            .iter()
            .filter_map(|o| o.source_id.map(|id| id.0))
            .collect();
        ids.sort_unstable();
        ids.dedup();

        let mut fetched: BTreeMap<u32, WireAchievement> = BTreeMap::new();
        for chunk in ids.chunks(MAX_IDS_PER_BATCH) {
            let id_csv = chunk
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let url = format!(
                "{}/achievements?ids={id_csv}&lang={}",
                self.base_url, self.lang
            );
            let resp = self
                .client
                .get(&url)
                .send()
                .map_err(|e| Gw2PortError::Unavailable(e.to_string()))?;

            if !resp.status().is_success() {
                continue;
            }
            if let Ok(items) = resp.json::<Vec<WireAchievement>>() {
                for item in items {
                    fetched.insert(item.id, item);
                }
            }
        }

        for obj in &mut catalog.objectives {
            if let Some(src_id) = obj.source_id
                && let Some(wire) = fetched.get(&src_id.0)
            {
                if !wire.name.is_empty() {
                    obj.name.clone_from(&wire.name);
                }
                if !wire.requirement.is_empty() {
                    obj.requirement = Self::strip_gw2_markup(&wire.requirement);
                }
                if let Some(last_tier) = wire.tiers.last()
                    && last_tier.count > 0
                {
                    obj.default_max = last_tier.count;
                }
            }
        }

        Ok(())
    }
}
