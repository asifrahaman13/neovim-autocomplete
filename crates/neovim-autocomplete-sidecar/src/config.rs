use std::time::Duration;

use crate::models::CompleteParams;
use crate::provider::{PrepareError, Prepared, Settings};

#[derive(Clone)]
pub struct Config {
    pub settings: Settings,
    pub timeout: Duration,
    pub connect_timeout: Duration,
}

impl Config {
    pub fn from_env() -> Self {
        Self::from_settings(Settings::from_env())
    }

    pub fn from_settings(settings: Settings) -> Self {
        Self {
            settings,
            timeout: Duration::from_secs(45),
            connect_timeout: Duration::from_secs(5),
        }
    }

    pub fn prepare(
        &self,
        params: &CompleteParams,
        messages: &[serde_json::Value],
    ) -> Result<Prepared, PrepareError> {
        self.settings.prepare(messages, params.max_tokens)
    }

    pub fn provider_name(&self) -> &str {
        self.settings.label()
    }
}
