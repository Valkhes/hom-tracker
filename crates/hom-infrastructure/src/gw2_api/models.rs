use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct WireTokenInfo {
    pub name: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct WireAccountAchievement {
    pub id: u32,
    #[serde(default)]
    pub current: u32,
    #[serde(default)]
    pub max: u32,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Deserialize)]
pub struct WireAchievementTier {
    pub count: u32,
    #[allow(dead_code)]
    pub points: u32,
}

#[derive(Debug, Deserialize)]
pub struct WireAchievement {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub requirement: String,
    #[serde(default)]
    pub tiers: Vec<WireAchievementTier>,
}
