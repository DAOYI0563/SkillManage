use crate::contracts::CloudSyncManifest;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudSyncState {
    #[serde(default)]
    pub remote_etag: Option<String>,
    #[serde(default)]
    pub manifest: CloudSyncManifest,
}

impl Default for CloudSyncState {
    fn default() -> Self {
        Self {
            remote_etag: None,
            manifest: CloudSyncManifest::empty(""),
        }
    }
}

#[derive(Clone)]
pub struct CloudSyncStateStore {
    path: PathBuf,
}

impl CloudSyncStateStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> AppResult<CloudSyncState> {
        if !self.path.is_file() {
            return Ok(CloudSyncState::default());
        }
        let state = serde_json::from_slice(&fs::read(&self.path)?)?;
        Ok(state)
    }

    pub fn save(&self, state: &CloudSyncState) -> AppResult<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| AppError::InvalidInput("云同步状态路径无效".into()))?;
        fs::create_dir_all(parent)?;
        let temporary = self
            .path
            .with_extension(format!("json.tmp-{}", uuid::Uuid::new_v4()));
        fs::write(&temporary, serde_json::to_vec_pretty(state)?)?;
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{CloudSyncEntry, CloudSyncSkillStatus};
    use tempfile::tempdir;

    #[test]
    fn state_round_trip_contains_no_paths_or_credentials() {
        let temp = tempdir().unwrap();
        let store = CloudSyncStateStore::new(temp.path().join("cloud-sync-state.json"));
        let state = CloudSyncState {
            remote_etag: Some("\"etag\"".into()),
            manifest: CloudSyncManifest {
                schema_version: 1,
                updated_at: "2026-07-22T10:00:00Z".into(),
                entries: vec![CloudSyncEntry::present(
                    "Codex",
                    "demo",
                    &"a".repeat(64),
                    CloudSyncSkillStatus::Active,
                    "2026-07-22T10:00:00Z",
                )],
            },
        };
        store.save(&state).unwrap();
        let serialized = fs::read_to_string(temp.path().join("cloud-sync-state.json")).unwrap();
        assert!(!serialized.contains("C:\\"));
        assert!(!serialized.contains("password"));
        assert_eq!(store.load().unwrap().manifest.entries.len(), 1);
    }
}
