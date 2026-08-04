mod application;
mod commands;
mod contracts;
mod domain;
mod error;
mod infra;
mod ports;

use application::cloud_sync::CloudSyncService;
use application::jobs::JobManager;
use application::presets::PresetService;
use directories::ProjectDirs;
use infra::cloud_sync_state::CloudSyncStateStore;
use infra::config::ConfigStore;
use infra::db::SqliteRepository;
use infra::llm::LlmService;
use infra::scanner::SkillEngine;
use infra::webdav::ReqwestWebDavTransportFactory;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState {
    repo: SqliteRepository,
    engine: SkillEngine,
    config: ConfigStore,
    llm: LlmService,
    jobs: JobManager,
    cloud_sync: CloudSyncService,
    presets: PresetService,
}

impl AppState {
    fn initialize() -> Result<Self, Box<dyn std::error::Error>> {
        let root = app_data_root();
        let repo = SqliteRepository::new(root.join("data/skillmanage.db"));
        repo.initialize()?;
        repo.ensure_default_agents()?;
        let legacy_env = legacy_env_path();
        let config = ConfigStore::new(root.join("settings.json"), legacy_env);
        let engine = SkillEngine::new(repo.clone());
        let presets = PresetService::new(repo.clone(), engine.clone());
        let llm = LlmService::new(repo.clone(), config.clone());
        let cloud_sync = CloudSyncService::new(
            repo.clone(),
            engine.clone(),
            config.clone(),
            CloudSyncStateStore::new(root.join("cloud-sync-state.json")),
            Arc::new(ReqwestWebDavTransportFactory),
        );
        Ok(Self {
            repo,
            engine,
            config,
            llm,
            jobs: JobManager::default(),
            cloud_sync,
            presets,
        })
    }
}

fn app_data_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("SkillManage");
    }
    ProjectDirs::from("site", "haolinzhang", "SkillManage")
        .map(|dirs| dirs.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("data"))
}

fn legacy_env_path() -> Option<PathBuf> {
    let candidates = [app_data_root().join(".env"), PathBuf::from(".env")];
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .init();
    let state = AppState::initialize().expect("failed to initialize SkillManage");
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::list_agents,
            commands::create_agent,
            commands::delete_agent,
            commands::update_agent_path,
            commands::list_skills,
            commands::sync_agent,
            commands::set_skill_status,
            commands::enable_skill_for_agent,
            commands::delete_skill,
            commands::list_presets,
            commands::create_preset,
            commands::update_preset,
            commands::delete_preset,
            commands::preview_preset_apply,
            commands::apply_preset,
            commands::get_skill_document,
            commands::get_llm_config,
            commands::update_llm_config,
            commands::get_webdav_config,
            commands::test_webdav_connection,
            commands::update_webdav_config,
            commands::clear_webdav_config,
            commands::get_theme,
            commands::set_theme,
            commands::preview_cloud_sync,
            commands::apply_cloud_sync,
            commands::analyze_skill,
            commands::analyze_agent,
            commands::start_analyze_agent_job,
            commands::get_analyze_job,
            commands::cancel_analyze_job,
            commands::open_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SkillManage");
}
