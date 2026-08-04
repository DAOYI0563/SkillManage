use crate::contracts::{
    LlmConfig, LlmConfigUpdate, ThemeConfig, ThemeConfigUpdate, ThemePreference, WebDavConfig,
    WebDavConfigUpdate,
};
use crate::error::{AppError, AppResult};
use crate::ports::SecretStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use url::Url;

#[cfg(windows)]
const SERVICE: &str = "SkillManage";
const LLM_ACCOUNT: &str = "llm-api-key";
const WEBDAV_ACCOUNT: &str = "webdav-password";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct WebDavSettings {
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    username: String,
}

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
    #[serde(default = "default_theme")]
    theme: ThemePreference,
    #[serde(default)]
    webdav: WebDavSettings,
}

fn default_timeout() -> f64 {
    60.0
}
fn default_concurrency() -> usize {
    5
}

fn default_theme() -> ThemePreference {
    ThemePreference::System
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            model: String::new(),
            timeout: default_timeout(),
            concurrency: default_concurrency(),
            theme: default_theme(),
            webdav: WebDavSettings::default(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct WebDavCredentials {
    pub endpoint: String,
    pub username: String,
    pub password: String,
}

#[derive(Clone)]
pub struct ConfigStore {
    path: PathBuf,
    credential: Arc<dyn SecretStore>,
    legacy_env: Option<PathBuf>,
}

impl ConfigStore {
    pub fn new(path: PathBuf, legacy_env: Option<PathBuf>) -> Self {
        Self {
            path,
            credential: default_secret_store(),
            legacy_env,
        }
    }

    pub fn load(&self, include_secret: bool) -> AppResult<LlmConfig> {
        self.import_legacy_if_needed()?;
        let settings = self.read_settings()?;
        let secret = self.credential.get(LLM_ACCOUNT)?.unwrap_or_default();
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
        let mut settings = self.read_settings()?;
        settings.base_url = update.base_url.trim().trim_end_matches('/').to_owned();
        settings.model = update.model.trim().to_owned();
        settings.timeout = update.timeout.max(1.0);
        settings.concurrency = update.concurrency.clamp(1, 32);
        self.write_settings(&settings)?;
        if update.api_key.trim().is_empty() {
            self.credential.delete(LLM_ACCOUNT)?;
        } else {
            self.credential.set(LLM_ACCOUNT, update.api_key.trim())?;
        }
        self.load(true)
    }

    pub fn load_webdav(&self) -> AppResult<WebDavConfig> {
        let settings = self.read_settings()?;
        let password = self.credential.get(WEBDAV_ACCOUNT)?.unwrap_or_default();
        Ok(WebDavConfig {
            configured: !settings.webdav.endpoint.is_empty()
                && !settings.webdav.username.is_empty()
                && !password.is_empty(),
            endpoint: settings.webdav.endpoint,
            username: settings.webdav.username,
        })
    }

    pub fn save_webdav(&self, update: WebDavConfigUpdate) -> AppResult<WebDavConfig> {
        let (endpoint, username) = validate_webdav_input(&update.endpoint, &update.username)?;
        let previous_password = self.credential.get(WEBDAV_ACCOUNT)?;
        let next_password = update
            .password
            .as_deref()
            .map(str::trim)
            .filter(|password| !password.is_empty());
        if previous_password
            .as_deref()
            .is_none_or(|password| password.trim().is_empty())
            && next_password.is_none()
        {
            return Err(AppError::InvalidInput(
                "首次保存 WebDAV 配置时必须填写密码或应用专用密码".into(),
            ));
        }

        if let Some(password) = next_password {
            self.credential.set(WEBDAV_ACCOUNT, password)?;
        }
        let mut settings = self.read_settings()?;
        settings.webdav = WebDavSettings { endpoint, username };
        if let Err(error) = self.write_settings(&settings) {
            let _ = match previous_password {
                Some(password) => self.credential.set(WEBDAV_ACCOUNT, &password),
                None => self.credential.delete(WEBDAV_ACCOUNT),
            };
            return Err(error);
        }
        self.load_webdav()
    }

    pub fn clear_webdav(&self) -> AppResult<()> {
        self.credential.delete(WEBDAV_ACCOUNT)?;
        let mut settings = self.read_settings()?;
        settings.webdav = WebDavSettings::default();
        self.write_settings(&settings)
    }

    pub fn load_theme(&self) -> AppResult<ThemeConfig> {
        let settings = self.read_settings()?;
        Ok(ThemeConfig {
            theme: settings.theme,
        })
    }

    pub fn save_theme(&self, update: ThemeConfigUpdate) -> AppResult<ThemeConfig> {
        let mut settings = self.read_settings()?;
        settings.theme = update.theme;
        self.write_settings(&settings)?;
        Ok(ThemeConfig {
            theme: settings.theme,
        })
    }

    pub(crate) fn webdav_credentials(&self) -> AppResult<WebDavCredentials> {
        let config = self.load_webdav()?;
        if !config.configured {
            return Err(AppError::InvalidInput("WebDAV 尚未配置完成".into()));
        }
        let password = self
            .credential
            .get(WEBDAV_ACCOUNT)?
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| AppError::Credential("未找到 WebDAV 密码".into()))?;
        Ok(WebDavCredentials {
            endpoint: config.endpoint,
            username: config.username,
            password,
        })
    }

    fn read_settings(&self) -> AppResult<Settings> {
        if !self.path.is_file() {
            return Ok(Settings::default());
        }
        Ok(serde_json::from_slice(&fs::read(&self.path)?)?)
    }

    fn write_settings(&self, settings: &Settings) -> AppResult<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| AppError::InvalidInput("配置文件路径无效".into()))?;
        fs::create_dir_all(parent)?;
        let temporary = self
            .path
            .with_extension(format!("json.tmp-{}", uuid::Uuid::new_v4()));
        fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
        Ok(())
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
                .and_then(|value| value.parse().ok())
                .unwrap_or(60.0),
            concurrency: values
                .get("LLM_CONCURRENCY")
                .and_then(|value| value.parse().ok())
                .unwrap_or(5),
        })?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn with_secret_store(
        path: PathBuf,
        legacy_env: Option<PathBuf>,
        credential: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            path,
            credential,
            legacy_env,
        }
    }
}

pub(crate) fn validate_webdav_input(endpoint: &str, username: &str) -> AppResult<(String, String)> {
    let endpoint = endpoint.trim().trim_end_matches('/');
    let username = username.trim();
    if username.is_empty() {
        return Err(AppError::InvalidInput("WebDAV 用户名不能为空".into()));
    }
    let parsed =
        Url::parse(endpoint).map_err(|_| AppError::InvalidInput("WebDAV 地址格式无效".into()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::InvalidInput(
            "WebDAV 仅接受受系统信任证书保护的 HTTPS 地址".into(),
        ));
    }
    if parsed.host_str().is_none() {
        return Err(AppError::InvalidInput("WebDAV 地址缺少主机名".into()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::InvalidInput(
            "WebDAV 地址中不能包含用户名或密码".into(),
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(AppError::InvalidInput(
            "WebDAV 地址不能包含查询参数或片段".into(),
        ));
    }
    Ok((endpoint.to_owned(), username.to_owned()))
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

#[cfg(windows)]
#[derive(Clone, Copy, Default)]
struct CredentialStore;

#[cfg(windows)]
impl SecretStore for CredentialStore {
    fn get(&self, account: &str) -> AppResult<Option<String>> {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|error| AppError::Credential(error.to_string()))?;
        match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(AppError::Credential(error.to_string())),
        }
    }

    fn set(&self, account: &str, value: &str) -> AppResult<()> {
        keyring::Entry::new(SERVICE, account)
            .and_then(|entry| entry.set_password(value))
            .map_err(|error| AppError::Credential(error.to_string()))
    }

    fn delete(&self, account: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(SERVICE, account)
            .map_err(|error| AppError::Credential(error.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(AppError::Credential(error.to_string())),
        }
    }
}

#[cfg(not(windows))]
#[derive(Default)]
struct CredentialStore {
    values: parking_lot::Mutex<std::collections::BTreeMap<String, String>>,
}

#[cfg(not(windows))]
impl SecretStore for CredentialStore {
    fn get(&self, account: &str) -> AppResult<Option<String>> {
        if let Some(value) = self.values.lock().get(account).cloned() {
            return Ok(Some(value));
        }
        let variable = match account {
            LLM_ACCOUNT => "SKILLMANAGE_LLM_API_KEY",
            WEBDAV_ACCOUNT => "SKILLMANAGE_WEBDAV_PASSWORD",
            _ => return Ok(None),
        };
        Ok(std::env::var(variable).ok())
    }

    fn set(&self, account: &str, value: &str) -> AppResult<()> {
        self.values
            .lock()
            .insert(account.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, account: &str) -> AppResult<()> {
        self.values.lock().remove(account);
        Ok(())
    }
}

#[cfg(windows)]
fn default_secret_store() -> Arc<dyn SecretStore> {
    Arc::new(CredentialStore)
}

#[cfg(not(windows))]
fn default_secret_store() -> Arc<dyn SecretStore> {
    Arc::new(CredentialStore::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[derive(Default)]
    struct MemorySecretStore {
        values: parking_lot::Mutex<std::collections::BTreeMap<String, String>>,
    }

    impl SecretStore for MemorySecretStore {
        fn get(&self, account: &str) -> AppResult<Option<String>> {
            Ok(self.values.lock().get(account).cloned())
        }

        fn set(&self, account: &str, value: &str) -> AppResult<()> {
            self.values
                .lock()
                .insert(account.to_owned(), value.to_owned());
            Ok(())
        }

        fn delete(&self, account: &str) -> AppResult<()> {
            self.values.lock().remove(account);
            Ok(())
        }
    }

    fn isolated_config(path: PathBuf) -> ConfigStore {
        ConfigStore::with_secret_store(path, None, Arc::new(MemorySecretStore::default()))
    }

    #[test]
    fn loads_defaults() {
        let temp = tempdir().unwrap();
        let config = isolated_config(temp.path().join("settings.json"))
            .load(false)
            .unwrap();
        assert_eq!(config.timeout, 60.0);
        assert_eq!(config.concurrency, 5);
    }

    #[test]
    fn persists_theme_preference() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let config = isolated_config(path.clone());
        assert_eq!(config.load_theme().unwrap().theme, ThemePreference::System);
        config
            .save_theme(ThemeConfigUpdate {
                theme: ThemePreference::Dark,
            })
            .unwrap();
        assert_eq!(config.load_theme().unwrap().theme, ThemePreference::Dark);
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"theme\": \"dark\""));
    }

    #[test]
    fn stores_webdav_password_only_in_secret_store() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let config = isolated_config(path.clone());
        let saved = config
            .save_webdav(WebDavConfigUpdate {
                endpoint: "https://dav.example.test/remote.php/dav/files/user".into(),
                username: "user".into(),
                password: Some("top-secret".into()),
            })
            .unwrap();
        assert!(saved.configured);
        assert_eq!(saved.username, "user");
        assert!(!fs::read_to_string(path).unwrap().contains("top-secret"));
        assert!(config.webdav_credentials().is_ok());
    }

    #[test]
    fn blank_webdav_password_keeps_existing_secret() {
        let temp = tempdir().unwrap();
        let config = isolated_config(temp.path().join("settings.json"));
        config
            .save_webdav(WebDavConfigUpdate {
                endpoint: "https://dav.example.test/root".into(),
                username: "first".into(),
                password: Some("secret".into()),
            })
            .unwrap();
        let saved = config
            .save_webdav(WebDavConfigUpdate {
                endpoint: "https://dav.example.test/changed".into(),
                username: "second".into(),
                password: Some("   ".into()),
            })
            .unwrap();
        assert!(saved.configured);
        let credentials = config.webdav_credentials().unwrap();
        assert_eq!(credentials.endpoint, "https://dav.example.test/changed");
        assert_eq!(credentials.username, "second");
        assert_eq!(credentials.password, "secret");
    }

    #[test]
    fn rejects_insecure_or_embedded_credential_webdav_urls() {
        for endpoint in [
            "http://dav.example.test/root",
            "https://user:secret@dav.example.test/root",
            "https://dav.example.test/root?token=secret",
        ] {
            assert!(validate_webdav_input(endpoint, "user").is_err());
        }
    }

    #[test]
    fn clear_webdav_removes_non_secret_configuration() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let config = isolated_config(path.clone());
        config
            .save_webdav(WebDavConfigUpdate {
                endpoint: "https://dav.example.test/root".into(),
                username: "user".into(),
                password: Some("secret".into()),
            })
            .unwrap();
        config.clear_webdav().unwrap();
        assert!(!config.load_webdav().unwrap().configured);
        let serialized = fs::read_to_string(path).unwrap();
        assert!(!serialized.contains("dav.example.test"));
    }
}
