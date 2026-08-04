use crate::AppState;
use crate::contracts::{
    Agent, AnalyzeJob, AnalyzeResult, CloudSyncConflictResolution, CloudSyncPreview,
    CloudSyncResult, DeleteResult, LlmConfig, LlmConfigUpdate, Preset, PresetApplyPreview,
    PresetApplyRequest, PresetApplyResult, PresetPayload, Skill, SkillDocument, SkillDocumentName,
    SyncResult, ThemeConfig, ThemeConfigUpdate, WebDavConfig, WebDavConfigUpdate,
    WebDavConnectionResult,
};
use crate::error::{AppError, AppResult};
use crate::infra::filesystem::WindowsFileSystem;
use crate::ports::FileSystem;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn list_agents(state: State<'_, AppState>) -> AppResult<Vec<Agent>> {
    state.repo.list_agents()
}

#[tauri::command]
pub fn create_agent(
    state: State<'_, AppState>,
    name: String,
    skills_path: String,
) -> AppResult<Agent> {
    let path = WindowsFileSystem.normalize_input(&skills_path)?;
    state.repo.create_agent(&name, &path)
}

#[tauri::command]
pub fn delete_agent(state: State<'_, AppState>, agent_id: i64) -> AppResult<()> {
    state.repo.delete_agent(agent_id)
}

#[tauri::command]
pub fn update_agent_path(
    state: State<'_, AppState>,
    agent_id: i64,
    skills_path: String,
) -> AppResult<Agent> {
    let path = WindowsFileSystem.normalize_input(&skills_path)?;
    state.repo.update_agent_path(agent_id, &path)
}

#[tauri::command]
pub fn list_skills(
    state: State<'_, AppState>,
    status: Option<String>,
    agent_id: Option<i64>,
) -> AppResult<Vec<Skill>> {
    state
        .repo
        .list_skills(status.as_deref().unwrap_or("all"), agent_id)
}

#[tauri::command]
pub async fn sync_agent(state: State<'_, AppState>, agent_id: i64) -> AppResult<SyncResult> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.sync_agent(agent_id))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn set_skill_status(
    state: State<'_, AppState>,
    skill_id: i64,
    status: String,
) -> AppResult<Skill> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.set_status(skill_id, &status))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn enable_skill_for_agent(
    state: State<'_, AppState>,
    source_skill_id: i64,
    target_agent_id: i64,
) -> AppResult<Skill> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine.enable_for_agent(source_skill_id, target_agent_id)
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn delete_skill(state: State<'_, AppState>, skill_id: i64) -> AppResult<DeleteResult> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.delete_skill(skill_id))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub fn list_presets(state: State<'_, AppState>) -> AppResult<Vec<Preset>> {
    state.presets.list()
}

#[tauri::command]
pub fn create_preset(state: State<'_, AppState>, payload: PresetPayload) -> AppResult<Preset> {
    state.presets.create(payload)
}

#[tauri::command]
pub fn update_preset(
    state: State<'_, AppState>,
    preset_id: i64,
    payload: PresetPayload,
) -> AppResult<Preset> {
    state.presets.update(preset_id, payload)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, AppState>, preset_id: i64) -> AppResult<()> {
    state.presets.delete(preset_id)
}

#[tauri::command]
pub async fn preview_preset_apply(
    state: State<'_, AppState>,
    request: PresetApplyRequest,
) -> AppResult<PresetApplyPreview> {
    let presets = state.presets.clone();
    tauri::async_runtime::spawn_blocking(move || presets.preview(request))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn apply_preset(
    state: State<'_, AppState>,
    request: PresetApplyRequest,
) -> AppResult<PresetApplyResult> {
    let presets = state.presets.clone();
    tauri::async_runtime::spawn_blocking(move || presets.apply(request))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub async fn get_skill_document(
    state: State<'_, AppState>,
    skill_id: i64,
    filename: SkillDocumentName,
) -> AppResult<SkillDocument> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.read_document(skill_id, filename))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
pub fn get_llm_config(
    state: State<'_, AppState>,
    include_secret: Option<bool>,
) -> AppResult<LlmConfig> {
    state.config.load(include_secret.unwrap_or(false))
}

#[tauri::command]
pub fn update_llm_config(
    state: State<'_, AppState>,
    payload: LlmConfigUpdate,
) -> AppResult<LlmConfig> {
    state.config.save(payload)
}

#[tauri::command]
pub fn get_webdav_config(state: State<'_, AppState>) -> AppResult<WebDavConfig> {
    state.cloud_sync.webdav_config()
}

#[tauri::command]
pub async fn test_webdav_connection(
    state: State<'_, AppState>,
    payload: WebDavConfigUpdate,
) -> AppResult<WebDavConnectionResult> {
    state.cloud_sync.test_webdav_connection(payload).await
}

#[tauri::command]
pub fn update_webdav_config(
    state: State<'_, AppState>,
    payload: WebDavConfigUpdate,
) -> AppResult<WebDavConfig> {
    state.cloud_sync.update_webdav_config(payload)
}

#[tauri::command]
pub fn clear_webdav_config(state: State<'_, AppState>) -> AppResult<()> {
    state.cloud_sync.clear_webdav_config()
}

#[tauri::command]
pub fn get_theme(state: State<'_, AppState>) -> AppResult<ThemeConfig> {
    state.config.load_theme()
}

#[tauri::command]
pub fn set_theme(state: State<'_, AppState>, payload: ThemeConfigUpdate) -> AppResult<ThemeConfig> {
    state.config.save_theme(payload)
}

#[tauri::command]
pub async fn preview_cloud_sync(state: State<'_, AppState>) -> AppResult<CloudSyncPreview> {
    state.cloud_sync.preview().await
}

#[tauri::command]
pub async fn apply_cloud_sync(
    state: State<'_, AppState>,
    preview_id: String,
    resolutions: Vec<CloudSyncConflictResolution>,
) -> AppResult<CloudSyncResult> {
    state.cloud_sync.apply(preview_id, resolutions).await
}

#[tauri::command]
pub async fn analyze_skill(state: State<'_, AppState>, skill_id: i64) -> AppResult<Skill> {
    state.llm.analyze_skill(skill_id).await
}

#[tauri::command]
pub async fn analyze_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    agent_id: i64,
    refresh: Option<bool>,
) -> AppResult<AnalyzeResult> {
    let config = state.config.load(false)?;
    if !config.configured {
        return Err(AppError::InvalidInput("LLM 未配置".into()));
    }
    let job = state.jobs.start(
        app,
        state.repo.clone(),
        state.llm.clone(),
        agent_id,
        refresh.unwrap_or(false),
        config.concurrency,
    )?;
    loop {
        let current = state.jobs.get(&job.id)?;
        if matches!(
            current.status.as_str(),
            "completed" | "completed_with_errors" | "cancelled"
        ) {
            return Ok(AnalyzeResult {
                agent_id,
                requested: current.total,
                analyzed: current.succeeded,
                errors: current.errors,
            });
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
}

#[tauri::command]
pub fn start_analyze_agent_job(
    app: AppHandle,
    state: State<'_, AppState>,
    agent_id: i64,
    refresh: Option<bool>,
) -> AppResult<AnalyzeJob> {
    let config = state.config.load(false)?;
    if !config.configured {
        return Err(AppError::InvalidInput("LLM 未配置".into()));
    }
    state.jobs.start(
        app,
        state.repo.clone(),
        state.llm.clone(),
        agent_id,
        refresh.unwrap_or(false),
        config.concurrency,
    )
}

#[tauri::command]
pub fn get_analyze_job(state: State<'_, AppState>, job_id: String) -> AppResult<AnalyzeJob> {
    state.jobs.get(&job_id)
}

#[tauri::command]
pub fn cancel_analyze_job(state: State<'_, AppState>, job_id: String) -> AppResult<AnalyzeJob> {
    state.jobs.cancel(&job_id)
}

#[tauri::command]
pub fn open_path(path: String) -> AppResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&path)
            .spawn()
            .map_err(AppError::Io)?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(AppError::InvalidInput("open_path 仅支持 Windows".into()))
    }
}
