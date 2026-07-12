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
