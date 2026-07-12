use crate::contracts::{LlmConfig, LlmConfigUpdate};
use crate::error::{AppError, AppResult};
use crate::ports::SecretStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
const SERVICE: &str = "SkillManage";
#[cfg(windows)]
const ACCOUNT: &str = "llm-api-key";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default = "default_timeout")]
    timeout: f64,
    #[serde(default = "default_concurrency")]
    concurrency: usize,
}

fn default_timeout() -> f64 {
    60.0
}
fn default_concurrency() -> usize {
    5
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            model: String::new(),
            timeout: default_timeout(),
            concurrency: default_concurrency(),
        }
    }
}

#[derive(Clone)]
pub struct ConfigStore {
    path: PathBuf,
    credential: CredentialStore,
    legacy_env: Option<PathBuf>,
}

impl ConfigStore {
    pub fn new(path: PathBuf, legacy_env: Option<PathBuf>) -> Self {
        Self {
            path,
            credential: CredentialStore,
            legacy_env,
        }
    }

    pub fn load(&self, include_secret: bool) -> AppResult<LlmConfig> {
        self.import_legacy_if_needed()?;
        let settings = self.read_settings()?;
        let secret = self.credential.get()?.unwrap_or_default();
        Ok(LlmConfig {
            configured: !settings.base_url.is_empty()
                && !settings.model.is_empty()
                && !secret.is_empty(),
            base_url: settings.base_url,
            model: settings.model,
            concurrency: settings.concurrency.max(1),
            timeout: settings.timeout.max(1.0),
            api_key: include_secret.then_some(secret),
        })
    }

    pub fn save(&self, update: LlmConfigUpdate) -> AppResult<LlmConfig> {
        let settings = Settings {
            base_url: update.base_url.trim().trim_end_matches('/').to_owned(),
            model: update.model.trim().to_owned(),
            timeout: update.timeout.max(1.0),
            concurrency: update.concurrency.clamp(1, 32),
        };
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.path, serde_json::to_vec_pretty(&settings)?)?;
        if update.api_key.trim().is_empty() {
            self.credential.delete()?;
        } else {
            self.credential.set(update.api_key.trim())?;
        }
        self.load(true)
    }

    fn read_settings(&self) -> AppResult<Settings> {
        if !self.path.is_file() {
            return Ok(Settings::default());
        }
        Ok(serde_json::from_slice(&fs::read(&self.path)?)?)
    }

    fn import_legacy_if_needed(&self) -> AppResult<()> {
        if self.path.exists() {
            return Ok(());
        }
        let Some(path) = self.legacy_env.as_deref().filter(|path| path.is_file()) else {
            return Ok(());
        };
        let values = read_env(path)?;
        let base_url = values.get("LLM_BASE_URL").cloned().unwrap_or_default();
        let model = values.get("LLM_MODEL").cloned().unwrap_or_default();
        let api_key = values.get("LLM_API_KEY").cloned().unwrap_or_default();
        if base_url.is_empty() && model.is_empty() && api_key.is_empty() {
            return Ok(());
        }
        self.save(LlmConfigUpdate {
            base_url,
            api_key,
            model,
            timeout: values
                .get("LLM_TIMEOUT")
                .and_then(|v| v.parse().ok())
                .unwrap_or(60.0),
            concurrency: values
                .get("LLM_CONCURRENCY")
                .and_then(|v| v.parse().ok())
                .unwrap_or(5),
        })?;
        Ok(())
    }
}

fn read_env(path: &Path) -> AppResult<std::collections::HashMap<String, String>> {
    let mut values = std::collections::HashMap::new();
    for line in fs::read_to_string(path)?.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values.insert(
                key.trim().to_owned(),
                value.trim().trim_matches(['"', '\'']).to_owned(),
            );
        }
    }
    Ok(values)
}

#[derive(Clone, Copy)]
struct CredentialStore;

impl SecretStore for CredentialStore {
    fn get(&self) -> AppResult<Option<String>> {
        #[cfg(windows)]
        {
            let entry = keyring::Entry::new(SERVICE, ACCOUNT)
                .map_err(|e| AppError::Credential(e.to_string()))?;
            match entry.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(AppError::Credential(error.to_string())),
            }
        }
        #[cfg(not(windows))]
        {
            Ok(std::env::var("SKILLMANAGE_LLM_API_KEY").ok())
        }
    }

    fn set(&self, value: &str) -> AppResult<()> {
        #[cfg(windows)]
        {
            keyring::Entry::new(SERVICE, ACCOUNT)
                .and_then(|entry| entry.set_password(value))
                .map_err(|e| AppError::Credential(e.to_string()))
        }
        #[cfg(not(windows))]
        {
            let _ = value;
            Ok(())
        }
    }

    fn delete(&self) -> AppResult<()> {
        #[cfg(windows)]
        {
            let entry = keyring::Entry::new(SERVICE, ACCOUNT)
                .map_err(|e| AppError::Credential(e.to_string()))?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(AppError::Credential(error.to_string())),
            }
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn loads_defaults() {
        let temp = tempdir().unwrap();
        let config = ConfigStore::new(temp.path().join("settings.json"), None)
            .load(false)
            .unwrap();
        assert_eq!(config.timeout, 60.0);
        assert_eq!(config.concurrency, 5);
    }
}
