use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Agent {
    pub id: i64,
    pub name: String,
    pub skills_path: String,
    pub created_at: String,
    pub last_synced_at: Option<String>,
    pub skill_count: i64,
    pub availability: PathAvailability,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PathAvailability {
    Online,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Skill {
    pub id: i64,
    pub agent_id: i64,
    pub agent_name: Option<String>,
    pub name: String,
    pub description: String,
    pub path: String,
    pub status: String,
    pub updated_at: Option<String>,
    pub last_scanned_at: String,
    pub function_summary_zh: Option<String>,
    pub function_summary_en: Option<String>,
    pub function_category: Option<String>,
    pub function_tags: Option<String>,
    pub analyzed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillDocument {
    pub filename: String,
    pub content: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SkillDocumentName {
    #[serde(rename = "SKILL.md")]
    SkillMd,
    #[serde(rename = "README.md")]
    ReadmeMd,
}

impl SkillDocumentName {
    pub fn filename(self) -> &'static str {
        match self {
            Self::SkillMd => "SKILL.md",
            Self::ReadmeMd => "README.md",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Preset {
    pub id: i64,
    pub name: String,
    pub skill_keys: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PresetPayload {
    pub name: String,
    pub skill_keys: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PresetApplyMode {
    Activate,
    Deactivate,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PresetApplyRequest {
    pub preset_id: i64,
    pub target_agent_ids: Vec<i64>,
    pub mode: PresetApplyMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PresetActionKind {
    Copy,
    Enable,
    Disable,
    Skip,
    Unavailable,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PresetAction {
    pub agent_id: i64,
    pub agent_name: String,
    pub skill_key: String,
    pub action: PresetActionKind,
    pub skill_id: Option<i64>,
    pub source_skill_id: Option<i64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PresetApplyPreview {
    pub preset_id: i64,
    pub mode: PresetApplyMode,
    pub target_count: usize,
    pub member_count: usize,
    pub to_enable: usize,
    pub to_disable: usize,
    pub to_copy: usize,
    pub skipped: usize,
    pub unavailable: usize,
    pub actions: Vec<PresetAction>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PresetApplyResult {
    pub preset_id: i64,
    pub mode: PresetApplyMode,
    pub added: usize,
    pub enabled: usize,
    pub disabled: usize,
    pub skipped: usize,
    pub unavailable: usize,
    pub failed: usize,
    pub actions: Vec<PresetAction>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub agent_id: i64,
    pub scanned: usize,
    pub active: i64,
    pub inactive: i64,
    pub removed: usize,
    pub offline: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteResult {
    pub skill_id: i64,
    pub original_path: String,
    pub removed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub configured: bool,
    pub base_url: String,
    pub model: String,
    pub concurrency: usize,
    pub timeout: f64,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfigUpdate {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub concurrency: usize,
    pub timeout: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebDavConfig {
    pub configured: bool,
    pub endpoint: String,
    pub username: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebDavConfigUpdate {
    pub endpoint: String,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WebDavConnectionResult {
    pub endpoint: String,
    pub workspace_ready: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeConfig {
    pub theme: ThemePreference,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ThemeConfigUpdate {
    pub theme: ThemePreference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CloudSyncKey {
    pub agent_name: String,
    pub directory_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncEntryState {
    Present,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncSkillStatus {
    Active,
    Inactive,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudSyncEntry {
    pub agent_name: String,
    pub directory_name: String,
    pub state: CloudSyncEntryState,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub status: Option<CloudSyncSkillStatus>,
    pub changed_at: String,
    #[serde(default)]
    pub deleted_at: Option<String>,
}

impl CloudSyncEntry {
    pub fn present(
        agent_name: &str,
        directory_name: &str,
        content_hash: &str,
        status: CloudSyncSkillStatus,
        changed_at: &str,
    ) -> Self {
        Self {
            agent_name: agent_name.to_owned(),
            directory_name: directory_name.to_owned(),
            state: CloudSyncEntryState::Present,
            content_hash: Some(content_hash.to_owned()),
            status: Some(status),
            changed_at: changed_at.to_owned(),
            deleted_at: None,
        }
    }

    pub fn tombstone(agent_name: &str, directory_name: &str, deleted_at: &str) -> Self {
        Self {
            agent_name: agent_name.to_owned(),
            directory_name: directory_name.to_owned(),
            state: CloudSyncEntryState::Deleted,
            content_hash: None,
            status: None,
            changed_at: deleted_at.to_owned(),
            deleted_at: Some(deleted_at.to_owned()),
        }
    }

    pub fn key(&self) -> CloudSyncKey {
        CloudSyncKey {
            agent_name: self.agent_name.clone(),
            directory_name: self.directory_name.clone(),
        }
    }
}

fn cloud_sync_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudSyncManifest {
    #[serde(default = "cloud_sync_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub entries: Vec<CloudSyncEntry>,
}

impl CloudSyncManifest {
    pub fn empty(updated_at: &str) -> Self {
        Self {
            schema_version: cloud_sync_schema_version(),
            updated_at: updated_at.to_owned(),
            entries: Vec::new(),
        }
    }
}

impl Default for CloudSyncManifest {
    fn default() -> Self {
        Self::empty("")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncOperationKind {
    Upload,
    Download,
    Delete,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncOperationSource {
    Local,
    Cloud,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudSyncOperation {
    pub key: CloudSyncKey,
    pub kind: CloudSyncOperationKind,
    pub source: CloudSyncOperationSource,
    pub local: Option<CloudSyncEntry>,
    pub remote: Option<CloudSyncEntry>,
    pub reason: Option<String>,
    pub target_directory_name: Option<String>,
}

impl CloudSyncOperation {
    pub fn skip(
        key: CloudSyncKey,
        local: Option<CloudSyncEntry>,
        remote: Option<CloudSyncEntry>,
        reason: &str,
    ) -> Self {
        Self {
            key,
            kind: CloudSyncOperationKind::Skip,
            source: CloudSyncOperationSource::None,
            local,
            remote,
            reason: Some(reason.to_owned()),
            target_directory_name: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncConflictDecision {
    KeepLocal,
    UseCloud,
    KeepBoth,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudSyncConflict {
    pub key: CloudSyncKey,
    pub local: Option<CloudSyncEntry>,
    pub remote: Option<CloudSyncEntry>,
    pub choices: Vec<CloudSyncConflictDecision>,
}

impl CloudSyncConflict {
    pub fn new(
        key: CloudSyncKey,
        local: Option<CloudSyncEntry>,
        remote: Option<CloudSyncEntry>,
    ) -> Self {
        let mut choices = vec![
            CloudSyncConflictDecision::KeepLocal,
            CloudSyncConflictDecision::UseCloud,
        ];
        if local
            .as_ref()
            .is_some_and(|entry| entry.state == CloudSyncEntryState::Present)
            && remote
                .as_ref()
                .is_some_and(|entry| entry.state == CloudSyncEntryState::Present)
        {
            choices.push(CloudSyncConflictDecision::KeepBoth);
        }
        Self {
            key,
            local,
            remote,
            choices,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct CloudSyncConflictResolution {
    pub key: CloudSyncKey,
    pub decision: CloudSyncConflictDecision,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudSyncPreview {
    pub id: String,
    pub created_at: String,
    pub expires_at: String,
    pub operations: Vec<CloudSyncOperation>,
    pub conflicts: Vec<CloudSyncConflict>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudSyncResult {
    pub uploaded: usize,
    pub downloaded: usize,
    pub deleted: usize,
    pub skipped: usize,
    pub conflicts_resolved: usize,
    pub warnings: Vec<String>,
    pub partial_failure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeResult {
    pub agent_id: i64,
    pub requested: usize,
    pub analyzed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeJob {
    pub id: String,
    pub agent_id: i64,
    pub refresh: bool,
    pub status: String,
    pub total: usize,
    pub completed: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub errors: Vec<String>,
    pub concurrency: usize,
    pub created_at: String,
    pub updated_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppErrorPayload {
    pub code: String,
    pub message: String,
}
