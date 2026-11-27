use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub coach: CoachConfig,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct CoachConfig {
    pub cmd: String,
    #[serde(default)]
    pub args: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            coach: CoachConfig {
                cmd: "agy".to_string(),
                args: Vec::new(),
            },
        }
    }
}
