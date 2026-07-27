use crate::contracts::{
    Agent, CloudSyncConflict, CloudSyncConflictResolution, CloudSyncEntry, CloudSyncEntryState,
    CloudSyncKey, CloudSyncManifest, CloudSyncOperation, CloudSyncOperationKind,
    CloudSyncOperationSource, CloudSyncPreview, CloudSyncResult, CloudSyncSkillStatus,
    WebDavConfig, WebDavConfigUpdate, WebDavConnectionResult,
};
use crate::domain::cloud_sync::{
    entries_by_key, plan_sync_with_protected_keys, resolve_conflicts, same_entry_versions,
};
use crate::error::{AppError, AppResult};
use crate::infra::cloud_sync_state::{CloudSyncState, CloudSyncStateStore};
use crate::infra::config::{ConfigStore, validate_webdav_input};
use crate::infra::db::SqliteRepository;
use crate::infra::filesystem::WindowsFileSystem;
use crate::infra::scanner::SkillEngine;
use crate::infra::skill_archive::{SkillArchive, package_skill, unpack_skill};
use crate::ports::webdav::{
    ManifestWriteCondition, RemoteManifest, WebDavTransport, WebDavTransportFactory,
};
use chrono::{DateTime, Duration, Utc};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PREVIEW_TTL_MINUTES: i64 = 15;
const HISTORY_RETENTION_DAYS: i64 = 30;

#[derive(Clone)]
pub struct CloudSyncService {
    repo: SqliteRepository,
    engine: SkillEngine,
    config: ConfigStore,
    state: CloudSyncStateStore,
    transport_factory: Arc<dyn WebDavTransportFactory>,
    previews: Arc<Mutex<HashMap<String, PendingPreview>>>,
}

#[derive(Clone)]
struct PendingPreview {
    expires_at: DateTime<Utc>,
    remote: RemoteManifest,
    snapshot: LocalSnapshot,
    operations: Vec<CloudSyncOperation>,
    conflicts: Vec<CloudSyncConflict>,
}

#[derive(Clone, PartialEq, Eq)]
struct AgentTarget {
    id: i64,
    root: PathBuf,
}

#[derive(Clone)]
struct LocalSnapshot {
    entries: Vec<CloudSyncEntry>,
    paths: BTreeMap<CloudSyncKey, PathBuf>,
    protected_keys: BTreeMap<CloudSyncKey, String>,
    online_agents: BTreeSet<String>,
    targets: BTreeMap<String, AgentTarget>,
    directory_names: BTreeMap<String, BTreeSet<String>>,
    warnings: Vec<String>,
}

impl CloudSyncService {
    pub fn new(
        repo: SqliteRepository,
        engine: SkillEngine,
        config: ConfigStore,
        state: CloudSyncStateStore,
        transport_factory: Arc<dyn WebDavTransportFactory>,
    ) -> Self {
        Self {
            repo,
            engine,
            config,
            state,
            transport_factory,
            previews: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn webdav_config(&self) -> AppResult<WebDavConfig> {
        self.config.load_webdav()
    }

    pub fn update_webdav_config(&self, update: WebDavConfigUpdate) -> AppResult<WebDavConfig> {
        self.config.save_webdav(update)
    }

    pub fn clear_webdav_config(&self) -> AppResult<()> {
        self.config.clear_webdav()
    }

    pub async fn test_webdav_connection(
        &self,
        update: WebDavConfigUpdate,
    ) -> AppResult<WebDavConnectionResult> {
        let (endpoint, username) = validate_webdav_input(&update.endpoint, &update.username)?;
        let password = update
            .password
            .as_deref()
            .map(str::trim)
            .filter(|password| !password.is_empty())
            .ok_or_else(|| AppError::InvalidInput("测试连接时必须填写 WebDAV 密码".into()))?;
        let transport = self
            .transport_factory
            .connect(&endpoint, &username, password)?;
        transport.ensure_workspace().await?;
        Ok(WebDavConnectionResult {
            endpoint,
            workspace_ready: true,
        })
    }

    pub async fn preview(&self) -> AppResult<CloudSyncPreview> {
        let transport = self.configured_transport()?;
        // 预览必须没有云端写入；缺少工作区时 fetch_manifest 会安全地视为远端为空。
        let (remote, state, snapshot) = tokio::try_join!(
            transport.fetch_manifest(),
            self.load_state(),
            self.collect_snapshot(),
        )?;
        let now = utc_now();
        let plan = plan_sync_with_protected_keys(
            &state.manifest,
            &snapshot.entries,
            &remote.manifest,
            &snapshot.online_agents,
            &snapshot.protected_keys,
            &now,
        )?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = Utc::now();
        let expires_at = created_at + Duration::minutes(PREVIEW_TTL_MINUTES);
        let preview = CloudSyncPreview {
            id: id.clone(),
            created_at: created_at.to_rfc3339(),
            expires_at: expires_at.to_rfc3339(),
            operations: plan.operations.clone(),
            conflicts: plan.conflicts.clone(),
            warnings: snapshot.warnings.clone(),
        };
        self.previews.lock().insert(
            id,
            PendingPreview {
                expires_at,
                remote,
                snapshot,
                operations: plan.operations,
                conflicts: plan.conflicts,
            },
        );
        Ok(preview)
    }

    pub async fn apply(
        &self,
        preview_id: String,
        resolutions: Vec<CloudSyncConflictResolution>,
    ) -> AppResult<CloudSyncResult> {
        let pending = self.take_preview(&preview_id)?;
        let transport = self.configured_transport()?;
        transport.ensure_workspace().await?;
        let (current_remote, current_snapshot) =
            tokio::try_join!(transport.fetch_manifest(), self.collect_snapshot())?;
        if !same_remote(&pending.remote, &current_remote)
            || !same_snapshot(&pending.snapshot, &current_snapshot)
        {
            return Err(AppError::CloudPreviewStale);
        }

        let mut operations = pending.operations;
        operations.extend(resolve_conflicts(
            &pending.conflicts,
            &resolutions,
            &current_snapshot.directory_names,
        )?);
        let now = utc_now();
        let mut desired_manifest = desired_manifest(&current_remote.manifest, &operations, &now)?;
        let manifest_changed = !same_manifest_entries(&desired_manifest, &current_remote.manifest);
        if !manifest_changed {
            desired_manifest = current_remote.manifest.clone();
        }

        for operation in operations.iter().filter(|operation| {
            operation.source == CloudSyncOperationSource::Local
                && operation
                    .local
                    .as_ref()
                    .is_some_and(|entry| entry.state == CloudSyncEntryState::Present)
        }) {
            let entry = operation
                .local
                .as_ref()
                .ok_or_else(|| AppError::CloudPreviewStale)?;
            let expected_hash = entry
                .content_hash
                .as_deref()
                .ok_or_else(|| AppError::CloudPreviewStale)?
                .to_owned();
            let path = current_snapshot
                .paths
                .get(&operation.key)
                .cloned()
                .ok_or(AppError::CloudPreviewStale)?;
            let archive = package_local_skill(path).await?;
            if archive.content_hash != expected_hash {
                return Err(AppError::CloudPreviewStale);
            }
            transport
                .put_object_if_absent(&archive.content_hash, &archive.bytes)
                .await?;
        }

        let final_etag = if manifest_changed {
            if current_remote.exists {
                let etag = current_remote
                    .etag
                    .as_deref()
                    .ok_or_else(|| AppError::CloudProtocol("云端清单缺少 ETag".into()))?;
                transport
                    .save_manifest_history(&history_id(&now, etag), &current_remote.manifest)
                    .await?;
            }
            let condition = match (current_remote.exists, current_remote.etag.clone()) {
                (false, _) => ManifestWriteCondition::Create,
                (true, Some(etag)) => ManifestWriteCondition::Match(etag),
                (true, None) => {
                    return Err(AppError::CloudProtocol("云端清单缺少 ETag".into()));
                }
            };
            let response_etag = transport.put_manifest(&desired_manifest, condition).await?;
            match response_etag {
                Some(etag) => Some(etag),
                None => {
                    let reread = transport.fetch_manifest().await?;
                    if !reread.exists || !same_manifest_entries(&reread.manifest, &desired_manifest)
                    {
                        return Err(AppError::CloudPreconditionFailed);
                    }
                    reread.etag
                }
            }
        } else {
            current_remote.etag.clone()
        };

        let mut result = CloudSyncResult {
            skipped: operations
                .iter()
                .filter(|operation| operation.kind == CloudSyncOperationKind::Skip)
                .count(),
            conflicts_resolved: pending.conflicts.len(),
            warnings: current_snapshot.warnings,
            ..CloudSyncResult::default()
        };
        for operation in operations
            .iter()
            .filter(|operation| operation.source == CloudSyncOperationSource::Local)
        {
            match operation.kind {
                CloudSyncOperationKind::Upload => result.uploaded += 1,
                CloudSyncOperationKind::Delete => result.deleted += 1,
                CloudSyncOperationKind::Download | CloudSyncOperationKind::Skip => {}
            }
        }

        let mut affected_agents = BTreeSet::new();
        for operation in operations
            .iter()
            .filter(|operation| operation.source == CloudSyncOperationSource::Cloud)
        {
            let Some(target) = current_snapshot
                .targets
                .get(&operation.key.agent_name)
                .cloned()
            else {
                result.partial_failure = true;
                result.warnings.push(format!(
                    "{}/{}：本机未找到可写入的同名 Agent，未应用云端变更",
                    operation.key.agent_name, operation.key.directory_name
                ));
                continue;
            };
            let applied = match operation.kind {
                CloudSyncOperationKind::Download => match operation.remote.clone() {
                    Some(entry) => {
                        apply_cloud_download(
                            transport.clone(),
                            target.root,
                            operation.key.directory_name.clone(),
                            entry,
                        )
                        .await
                    }
                    None => Err(AppError::CloudProtocol("下载操作缺少云端清单条目".into())),
                },
                CloudSyncOperationKind::Delete => {
                    apply_cloud_delete(target.root, operation.key.directory_name.clone()).await
                }
                CloudSyncOperationKind::Upload | CloudSyncOperationKind::Skip => Ok(Vec::new()),
            };
            match applied {
                Ok(warnings) => {
                    affected_agents.insert(target.id);
                    result.warnings.extend(warnings);
                    match operation.kind {
                        CloudSyncOperationKind::Download => result.downloaded += 1,
                        CloudSyncOperationKind::Delete => result.deleted += 1,
                        CloudSyncOperationKind::Upload | CloudSyncOperationKind::Skip => {}
                    }
                }
                Err(_) => {
                    result.partial_failure = true;
                    result.warnings.push(format!(
                        "{}/{}：本机应用失败，原有 Skill 已保留；请重新预览后重试",
                        operation.key.agent_name, operation.key.directory_name
                    ));
                }
            }
        }

        for agent_id in affected_agents {
            if self.rescan_agent(agent_id).await.is_err() {
                result.partial_failure = true;
                result
                    .warnings
                    .push("本机 Skill 索引刷新失败；请在路径恢复后重新扫描本地".into());
            }
        }
        if manifest_changed
            && transport
                .cleanup_history_before(Utc::now() - Duration::days(HISTORY_RETENTION_DAYS))
                .await
                .is_err()
        {
            result
                .warnings
                .push("云端历史清理暂时失败，现有历史将保留到下次同步".into());
        }
        if !result.partial_failure {
            let state = CloudSyncState {
                remote_etag: final_etag,
                manifest: desired_manifest,
            };
            if self.save_state(state).await.is_err() {
                result.partial_failure = true;
                result
                    .warnings
                    .push("同步基线保存失败；请重新预览后再次同步".into());
            }
        }
        Ok(result)
    }

    fn configured_transport(&self) -> AppResult<Arc<dyn WebDavTransport>> {
        let credentials = self.config.webdav_credentials()?;
        self.transport_factory.connect(
            &credentials.endpoint,
            &credentials.username,
            &credentials.password,
        )
    }

    fn take_preview(&self, preview_id: &str) -> AppResult<PendingPreview> {
        let pending = self
            .previews
            .lock()
            .remove(preview_id)
            .ok_or(AppError::CloudPreviewStale)?;
        if pending.expires_at <= Utc::now() {
            return Err(AppError::CloudPreviewStale);
        }
        Ok(pending)
    }

    async fn collect_snapshot(&self) -> AppResult<LocalSnapshot> {
        let repo = self.repo.clone();
        let engine = self.engine.clone();
        tokio::task::spawn_blocking(move || collect_local_snapshot(&repo, &engine))
            .await
            .map_err(|_| AppError::Internal("本机 Skill 快照任务异常结束".into()))?
    }

    async fn load_state(&self) -> AppResult<CloudSyncState> {
        let state = self.state.clone();
        tokio::task::spawn_blocking(move || state.load())
            .await
            .map_err(|_| AppError::Internal("云同步状态读取任务异常结束".into()))?
    }

    async fn save_state(&self, state: CloudSyncState) -> AppResult<()> {
        let store = self.state.clone();
        tokio::task::spawn_blocking(move || store.save(&state))
            .await
            .map_err(|_| AppError::Internal("云同步状态写入任务异常结束".into()))?
    }

    async fn rescan_agent(&self, agent_id: i64) -> AppResult<()> {
        let engine = self.engine.clone();
        tokio::task::spawn_blocking(move || engine.sync_agent(agent_id).map(|_| ()))
            .await
            .map_err(|_| AppError::Internal("本机索引刷新任务异常结束".into()))?
    }
}

fn collect_local_snapshot(
    repo: &SqliteRepository,
    engine: &SkillEngine,
) -> AppResult<LocalSnapshot> {
    collect_local_snapshot_with_archiver(repo, engine, package_skill)
}

fn collect_local_snapshot_with_archiver<F>(
    repo: &SqliteRepository,
    engine: &SkillEngine,
    archive_skill: F,
) -> AppResult<LocalSnapshot>
where
    F: Fn(&Path) -> AppResult<SkillArchive>,
{
    let mut snapshot = LocalSnapshot {
        entries: Vec::new(),
        paths: BTreeMap::new(),
        protected_keys: BTreeMap::new(),
        online_agents: BTreeSet::new(),
        targets: BTreeMap::new(),
        directory_names: BTreeMap::new(),
        warnings: Vec::new(),
    };
    for agent in repo.list_agents()? {
        collect_agent_snapshot(repo, engine, &agent, &mut snapshot, &archive_skill)?;
    }
    snapshot.entries.sort_by_key(CloudSyncEntry::key);
    Ok(snapshot)
}

fn collect_agent_snapshot(
    repo: &SqliteRepository,
    engine: &SkillEngine,
    agent: &Agent,
    snapshot: &mut LocalSnapshot,
    archive_skill: &dyn Fn(&Path) -> AppResult<SkillArchive>,
) -> AppResult<()> {
    let root = PathBuf::from(&agent.skills_path);
    if !root.is_dir() {
        snapshot
            .warnings
            .push(format!("{} 的 Skills 路径离线，已跳过", agent.name));
        return Ok(());
    }
    let scan = match engine.sync_agent(agent.id) {
        Ok(scan) if !scan.offline => scan,
        Ok(_) | Err(_) => {
            snapshot
                .warnings
                .push(format!("{} 无法安全扫描，已跳过", agent.name));
            return Ok(());
        }
    };
    if !scan.errors.is_empty() {
        snapshot.warnings.push(format!(
            "{} 有无法解析的 Skill，已仅同步可安全读取的项目",
            agent.name
        ));
    }
    let disabled = WindowsFileSystem::disabled_root(&root)?;
    let now = utc_now();
    let mut agent_entries = Vec::new();
    let mut agent_paths = BTreeMap::new();
    let mut agent_protected_keys = BTreeMap::new();
    let mut names = BTreeSet::new();
    let skills = match repo.list_skills("all", Some(agent.id)) {
        Ok(skills) => skills,
        Err(_) => {
            snapshot
                .warnings
                .push(format!("{} 的 Skill 索引暂时不可用，已跳过", agent.name));
            return Ok(());
        }
    };
    for skill in skills {
        let status = match skill.status.as_str() {
            "active" => CloudSyncSkillStatus::Active,
            "inactive" => CloudSyncSkillStatus::Inactive,
            _ => continue,
        };
        let path = PathBuf::from(&skill.path);
        let expected_root = if skill.status == "active" {
            &root
        } else {
            &disabled
        };
        if WindowsFileSystem::ensure_direct_child(&path, expected_root).is_err() {
            snapshot.warnings.push(format!(
                "{} 的 Skill 管理边界异常，已跳过该 Agent",
                agent.name
            ));
            return Ok(());
        }
        let Some(directory_name) = path.file_name().and_then(|name| name.to_str()) else {
            snapshot.warnings.push(format!(
                "{} 的 Skill 目录名无效，已跳过该 Agent",
                agent.name
            ));
            return Ok(());
        };
        if !names.insert(directory_name.to_owned()) {
            snapshot.warnings.push(format!(
                "{} 同时存在重名 active/inactive Skill，已跳过该 Agent",
                agent.name
            ));
            return Ok(());
        }
        let key = CloudSyncKey {
            agent_name: agent.name.clone(),
            directory_name: directory_name.to_owned(),
        };
        let archive = match archive_skill(&path) {
            Ok(archive) => archive,
            Err(error) => {
                agent_protected_keys.insert(key, package_skip_reason(&error).into());
                continue;
            }
        };
        let entry = CloudSyncEntry::present(
            &agent.name,
            directory_name,
            &archive.content_hash,
            status,
            &now,
        );
        agent_paths.insert(entry.key(), path);
        agent_entries.push(entry);
    }
    snapshot.online_agents.insert(agent.name.clone());
    snapshot
        .targets
        .insert(agent.name.clone(), AgentTarget { id: agent.id, root });
    snapshot.directory_names.insert(agent.name.clone(), names);
    snapshot.entries.extend(agent_entries);
    snapshot.paths.extend(agent_paths);
    snapshot.protected_keys.extend(agent_protected_keys);
    Ok(())
}

fn package_skip_reason(error: &AppError) -> &'static str {
    match error {
        AppError::CloudArchiveUnsafe(_) => {
            "此 Skill 未能通过安全归档检查；本次不会写入、删除或覆盖该项"
        }
        _ => "此 Skill 无法安全读取；本次不会写入、删除或覆盖该项",
    }
}

fn desired_manifest(
    remote: &CloudSyncManifest,
    operations: &[CloudSyncOperation],
    updated_at: &str,
) -> AppResult<CloudSyncManifest> {
    let mut entries = entries_by_key(&remote.entries);
    for operation in operations {
        match operation.source {
            CloudSyncOperationSource::Local => {
                let entry = operation
                    .local
                    .clone()
                    .ok_or_else(|| AppError::CloudProtocol("本地同步操作缺少清单条目".into()))?;
                entries.insert(operation.key.clone(), entry);
            }
            CloudSyncOperationSource::Cloud if !entries.contains_key(&operation.key) => {
                let entry = operation
                    .remote
                    .clone()
                    .ok_or_else(|| AppError::CloudProtocol("云端同步操作缺少清单条目".into()))?;
                entries.insert(operation.key.clone(), entry);
            }
            CloudSyncOperationSource::Cloud | CloudSyncOperationSource::None => {}
        }
    }
    let manifest = CloudSyncManifest {
        schema_version: 1,
        updated_at: updated_at.to_owned(),
        entries: entries.into_values().collect(),
    };
    crate::domain::cloud_sync::validate_manifest(&manifest)?;
    Ok(manifest)
}

fn same_manifest_entries(left: &CloudSyncManifest, right: &CloudSyncManifest) -> bool {
    entries_by_key(&left.entries) == entries_by_key(&right.entries)
}

fn same_remote(left: &RemoteManifest, right: &RemoteManifest) -> bool {
    left.exists == right.exists && left.etag == right.etag
}

fn same_snapshot(left: &LocalSnapshot, right: &LocalSnapshot) -> bool {
    same_entry_versions(&left.entries, &right.entries)
        && left.protected_keys == right.protected_keys
        && left.online_agents == right.online_agents
        && left.targets == right.targets
}

async fn package_local_skill(
    path: PathBuf,
) -> AppResult<crate::infra::skill_archive::SkillArchive> {
    tokio::task::spawn_blocking(move || package_skill(&path))
        .await
        .map_err(|_| AppError::Internal("Skill 打包任务异常结束".into()))?
}

async fn apply_cloud_download(
    transport: Arc<dyn WebDavTransport>,
    root: PathBuf,
    directory_name: String,
    entry: CloudSyncEntry,
) -> AppResult<Vec<String>> {
    let content_hash = entry
        .content_hash
        .as_deref()
        .ok_or_else(|| AppError::CloudProtocol("云端 Skill 缺少内容哈希".into()))?
        .to_owned();
    let status = match entry.status {
        Some(CloudSyncSkillStatus::Active) => "active",
        Some(CloudSyncSkillStatus::Inactive) => "inactive",
        None => return Err(AppError::CloudProtocol("云端 Skill 缺少状态".into())),
    };
    let archive = transport.fetch_object(&content_hash).await?;
    tokio::task::spawn_blocking(move || {
        let temp = tempfile::tempdir().map_err(AppError::Io)?;
        let staging = temp.path().join("skill");
        unpack_skill(&archive, &staging)?;
        let verified = package_skill(&staging)?;
        if verified.content_hash != content_hash {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包内容哈希不匹配".into(),
            ));
        }
        WindowsFileSystem::install_from_staging(&root, &directory_name, status, &staging)
    })
    .await
    .map_err(|_| AppError::Internal("Skill 安装任务异常结束".into()))?
}

async fn apply_cloud_delete(root: PathBuf, directory_name: String) -> AppResult<Vec<String>> {
    tokio::task::spawn_blocking(move || {
        WindowsFileSystem::delete_from_cloud_sync(&root, &directory_name)?;
        Ok(Vec::new())
    })
    .await
    .map_err(|_| AppError::Internal("Skill 删除任务异常结束".into()))?
}

fn history_id(now: &str, etag: &str) -> String {
    let timestamp = DateTime::parse_from_rfc3339(now)
        .map(|value| {
            value
                .with_timezone(&Utc)
                .format("%Y%m%dT%H%M%SZ")
                .to_string()
        })
        .unwrap_or_else(|_| Utc::now().format("%Y%m%dT%H%M%SZ").to_string());
    let digest = Sha256::digest(etag.as_bytes());
    format!("{timestamp}-{:x}", digest)[..24].to_owned()
}

fn utc_now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::skill_archive::package_skill;
    use crate::ports::SecretStore;
    use async_trait::async_trait;
    use chrono::{DateTime, Utc};
    use std::collections::BTreeMap;
    use std::fs;
    use std::sync::Arc;

    #[derive(Default)]
    struct MemorySecretStore {
        values: Mutex<BTreeMap<String, String>>,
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

    struct FakeWebDav {
        remote: Mutex<RemoteManifest>,
        objects: Mutex<BTreeMap<String, Vec<u8>>>,
        next_etag: Mutex<u64>,
        cleanup_cutoffs: Mutex<Vec<DateTime<Utc>>>,
        ensure_workspace_calls: Mutex<usize>,
    }

    impl Default for FakeWebDav {
        fn default() -> Self {
            Self {
                remote: Mutex::new(RemoteManifest {
                    manifest: CloudSyncManifest::empty(""),
                    etag: None,
                    exists: false,
                }),
                objects: Mutex::new(BTreeMap::new()),
                next_etag: Mutex::new(1),
                cleanup_cutoffs: Mutex::new(Vec::new()),
                ensure_workspace_calls: Mutex::new(0),
            }
        }
    }

    impl FakeWebDav {
        fn set_remote(&self, manifest: CloudSyncManifest, etag: &str) {
            *self.remote.lock() = RemoteManifest {
                manifest,
                etag: Some(etag.into()),
                exists: true,
            };
        }
    }

    #[async_trait]
    impl WebDavTransport for FakeWebDav {
        async fn ensure_workspace(&self) -> AppResult<()> {
            *self.ensure_workspace_calls.lock() += 1;
            Ok(())
        }

        async fn fetch_manifest(&self) -> AppResult<RemoteManifest> {
            Ok(self.remote.lock().clone())
        }

        async fn fetch_object(&self, content_hash: &str) -> AppResult<Vec<u8>> {
            self.objects
                .lock()
                .get(content_hash)
                .cloned()
                .ok_or_else(|| AppError::NotFound("测试云端对象不存在".into()))
        }

        async fn put_object_if_absent(&self, content_hash: &str, archive: &[u8]) -> AppResult<()> {
            self.objects
                .lock()
                .entry(content_hash.to_owned())
                .or_insert_with(|| archive.to_vec());
            Ok(())
        }

        async fn save_manifest_history(
            &self,
            _history_id: &str,
            _manifest: &CloudSyncManifest,
        ) -> AppResult<()> {
            Ok(())
        }

        async fn put_manifest(
            &self,
            manifest: &CloudSyncManifest,
            condition: ManifestWriteCondition,
        ) -> AppResult<Option<String>> {
            let mut remote = self.remote.lock();
            let matches = match condition {
                ManifestWriteCondition::Create => !remote.exists,
                ManifestWriteCondition::Match(etag) => remote.etag.as_deref() == Some(&etag),
            };
            if !matches {
                return Err(AppError::CloudPreconditionFailed);
            }
            let mut next_etag = self.next_etag.lock();
            let etag = format!("\"{}\"", *next_etag);
            *next_etag += 1;
            *remote = RemoteManifest {
                manifest: manifest.clone(),
                etag: Some(etag.clone()),
                exists: true,
            };
            Ok(Some(etag))
        }

        async fn cleanup_history_before(&self, cutoff: DateTime<Utc>) -> AppResult<usize> {
            self.cleanup_cutoffs.lock().push(cutoff);
            Ok(0)
        }
    }

    struct FakeFactory(Arc<FakeWebDav>);

    impl WebDavTransportFactory for FakeFactory {
        fn connect(
            &self,
            _endpoint: &str,
            _username: &str,
            _password: &str,
        ) -> AppResult<Arc<dyn WebDavTransport>> {
            Ok(self.0.clone())
        }
    }

    struct TestContext {
        service: CloudSyncService,
        repo: SqliteRepository,
        root: PathBuf,
        state: CloudSyncStateStore,
    }

    fn test_context(temp: &tempfile::TempDir, transport: Arc<FakeWebDav>) -> TestContext {
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        repo.create_agent("Codex", &root).unwrap();
        let config = ConfigStore::with_secret_store(
            temp.path().join("settings.json"),
            None,
            Arc::new(MemorySecretStore::default()),
        );
        config
            .save_webdav(WebDavConfigUpdate {
                endpoint: "https://dav.example.test/root".into(),
                username: "user".into(),
                password: Some("password".into()),
            })
            .unwrap();
        let engine = SkillEngine::new(repo.clone());
        let state = CloudSyncStateStore::new(temp.path().join("cloud-sync-state.json"));
        let service = CloudSyncService::new(
            repo.clone(),
            engine,
            config,
            state.clone(),
            Arc::new(FakeFactory(transport)),
        );
        TestContext {
            service,
            repo,
            root,
            state,
        }
    }

    fn write_skill(root: &Path, name: &str, content: &str) {
        let skill = root.join(name);
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            format!("---\nname: {name}\n---\n{content}"),
        )
        .unwrap();
    }

    #[test]
    fn keeps_other_agent_skills_syncable_when_one_cannot_be_archived() {
        let temp = tempfile::tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        repo.create_agent("Codex", &root).unwrap();
        write_skill(&root, "safe", "safe content");
        write_skill(&root, "blocked", "blocked content");
        let engine = SkillEngine::new(repo.clone());

        let snapshot = collect_local_snapshot_with_archiver(&repo, &engine, |path| {
            if path.file_name().and_then(|name| name.to_str()) == Some("blocked") {
                return Err(AppError::CloudArchiveUnsafe(format!(
                    "private fixture path: {}",
                    path.display()
                )));
            }
            package_skill(path)
        })
        .unwrap();

        let blocked_key = CloudSyncKey {
            agent_name: "Codex".into(),
            directory_name: "blocked".into(),
        };
        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(snapshot.entries[0].directory_name, "safe");
        assert!(snapshot.online_agents.contains("Codex"));
        assert!(snapshot.directory_names["Codex"].contains("blocked"));
        let reason = snapshot.protected_keys.get(&blocked_key).unwrap();
        assert!(!reason.contains("private fixture path"));
        assert!(!reason.contains(&root.display().to_string()));

        let plan = plan_sync_with_protected_keys(
            &CloudSyncManifest::empty("2026-07-22T10:00:00Z"),
            &snapshot.entries,
            &CloudSyncManifest::empty("2026-07-22T10:00:00Z"),
            &snapshot.online_agents,
            &snapshot.protected_keys,
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert!(plan.conflicts.is_empty());
        assert!(plan.operations.iter().any(|operation| {
            operation.key.directory_name == "safe"
                && operation.kind == CloudSyncOperationKind::Upload
        }));
        assert!(plan.operations.iter().any(|operation| {
            operation.key == blocked_key
                && operation.kind == CloudSyncOperationKind::Skip
                && operation.source == CloudSyncOperationSource::None
        }));
    }

    #[test]
    fn discards_protected_skills_when_later_validation_skips_the_agent() {
        let temp = tempfile::tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        let disabled = WindowsFileSystem::disabled_root(&root).unwrap();
        let active = root.join("duplicate");
        let inactive = disabled.join("duplicate");
        fs::create_dir_all(&active).unwrap();
        fs::create_dir_all(&inactive).unwrap();
        fs::write(
            active.join("SKILL.md"),
            "---\nname: a-blocked\n---\nblocked content",
        )
        .unwrap();
        fs::write(
            inactive.join("SKILL.md"),
            "---\nname: z-duplicate\n---\ninactive content",
        )
        .unwrap();
        repo.create_agent("Codex", &root).unwrap();
        let engine = SkillEngine::new(repo.clone());

        let snapshot = collect_local_snapshot_with_archiver(&repo, &engine, |path| {
            if path == active {
                return Err(AppError::CloudArchiveUnsafe("blocked fixture".into()));
            }
            package_skill(path)
        })
        .unwrap();

        assert!(snapshot.entries.is_empty());
        assert!(snapshot.paths.is_empty());
        assert!(snapshot.protected_keys.is_empty());
        assert!(!snapshot.online_agents.contains("Codex"));
        assert!(!snapshot.targets.contains_key("Codex"));
        assert!(!snapshot.directory_names.contains_key("Codex"));
        assert!(
            snapshot
                .warnings
                .iter()
                .any(|warning| warning.contains("重名 active/inactive"))
        );
    }

    #[test]
    fn protected_skill_change_invalidates_a_pending_snapshot() {
        let key = CloudSyncKey {
            agent_name: "Codex".into(),
            directory_name: "blocked".into(),
        };
        let snapshot = LocalSnapshot {
            entries: Vec::new(),
            paths: BTreeMap::new(),
            protected_keys: BTreeMap::from([(
                key.clone(),
                "此 Skill 未能通过安全归档检查；本次不会写入、删除或覆盖该项".into(),
            )]),
            online_agents: BTreeSet::new(),
            targets: BTreeMap::new(),
            directory_names: BTreeMap::new(),
            warnings: Vec::new(),
        };
        let mut changed = snapshot.clone();
        changed.protected_keys.insert(
            key,
            "此 Skill 无法安全读取；本次不会写入、删除或覆盖该项".into(),
        );

        assert!(!same_snapshot(&snapshot, &changed));
    }

    #[test]
    fn recollecting_an_unchanged_skill_at_a_new_time_keeps_snapshot_fresh() {
        let snapshot = LocalSnapshot {
            entries: vec![CloudSyncEntry::present(
                "Codex",
                "demo",
                &"a".repeat(64),
                CloudSyncSkillStatus::Active,
                "2026-07-23T10:00:00Z",
            )],
            paths: BTreeMap::new(),
            protected_keys: BTreeMap::new(),
            online_agents: BTreeSet::from(["Codex".into()]),
            targets: BTreeMap::new(),
            directory_names: BTreeMap::new(),
            warnings: Vec::new(),
        };
        let mut recollected = snapshot.clone();
        recollected.entries[0].changed_at = "2026-07-23T10:00:01Z".into();

        assert!(same_snapshot(&snapshot, &recollected));
    }

    #[test]
    fn content_or_status_change_invalidates_a_pending_snapshot() {
        let snapshot = LocalSnapshot {
            entries: vec![CloudSyncEntry::present(
                "Codex",
                "demo",
                &"a".repeat(64),
                CloudSyncSkillStatus::Active,
                "2026-07-23T10:00:00Z",
            )],
            paths: BTreeMap::new(),
            protected_keys: BTreeMap::new(),
            online_agents: BTreeSet::from(["Codex".into()]),
            targets: BTreeMap::new(),
            directory_names: BTreeMap::new(),
            warnings: Vec::new(),
        };
        let mut changed_hash = snapshot.clone();
        changed_hash.entries[0].content_hash = Some("b".repeat(64));
        let mut changed_status = snapshot.clone();
        changed_status.entries[0].status = Some(CloudSyncSkillStatus::Inactive);

        assert!(!same_snapshot(&snapshot, &changed_hash));
        assert!(!same_snapshot(&snapshot, &changed_status));
    }

    #[tokio::test]
    async fn previews_then_uploads_local_skill_without_real_webdav() {
        let temp = tempfile::tempdir().unwrap();
        let transport = Arc::new(FakeWebDav::default());
        let context = test_context(&temp, transport.clone());
        write_skill(&context.root, "demo", "local");

        let preview = context.service.preview().await.unwrap();
        assert_eq!(preview.operations.len(), 1);
        assert_eq!(preview.operations[0].kind, CloudSyncOperationKind::Upload);
        assert_eq!(*transport.ensure_workspace_calls.lock(), 0);
        context
            .service
            .previews
            .lock()
            .get_mut(&preview.id)
            .unwrap()
            .snapshot
            .entries[0]
            .changed_at = "2026-07-23T10:00:00Z".into();
        let apply_started_at = Utc::now();
        let result = context.service.apply(preview.id, Vec::new()).await.unwrap();
        let apply_finished_at = Utc::now();

        assert_eq!(result.uploaded, 1);
        assert!(!result.partial_failure);
        assert_eq!(transport.remote.lock().manifest.entries.len(), 1);
        assert_eq!(context.state.load().unwrap().manifest.entries.len(), 1);
        assert_eq!(context.repo.list_skills("all", None).unwrap().len(), 1);
        assert_eq!(*transport.ensure_workspace_calls.lock(), 1);
        let cleanup_cutoffs = transport.cleanup_cutoffs.lock();
        assert_eq!(cleanup_cutoffs.len(), 1);
        assert!(cleanup_cutoffs[0] >= apply_started_at - Duration::days(HISTORY_RETENTION_DAYS));
        assert!(cleanup_cutoffs[0] <= apply_finished_at - Duration::days(HISTORY_RETENTION_DAYS));
    }

    #[tokio::test]
    async fn stale_remote_manifest_requires_a_new_preview() {
        let temp = tempfile::tempdir().unwrap();
        let transport = Arc::new(FakeWebDav::default());
        let context = test_context(&temp, transport.clone());
        write_skill(&context.root, "demo", "local");
        let preview = context.service.preview().await.unwrap();
        transport.set_remote(
            CloudSyncManifest::empty("2026-07-22T12:00:00Z"),
            "\"other\"",
        );

        assert!(matches!(
            context.service.apply(preview.id, Vec::new()).await,
            Err(AppError::CloudPreviewStale)
        ));
    }

    #[tokio::test]
    async fn downloads_cloud_skill_to_matching_configured_agent() {
        let temp = tempfile::tempdir().unwrap();
        let transport = Arc::new(FakeWebDav::default());
        let context = test_context(&temp, transport.clone());
        let source = temp.path().join("cloud-source");
        write_skill(&source, "demo", "cloud");
        let archive = package_skill(&source.join("demo")).unwrap();
        transport
            .objects
            .lock()
            .insert(archive.content_hash.clone(), archive.bytes);
        transport.set_remote(
            CloudSyncManifest {
                schema_version: 1,
                updated_at: "2026-07-22T10:00:00Z".into(),
                entries: vec![CloudSyncEntry::present(
                    "Codex",
                    "demo",
                    &archive.content_hash,
                    CloudSyncSkillStatus::Inactive,
                    "2026-07-22T10:00:00Z",
                )],
            },
            "\"cloud\"",
        );

        let preview = context.service.preview().await.unwrap();
        assert_eq!(preview.operations[0].kind, CloudSyncOperationKind::Download);
        let result = context.service.apply(preview.id, Vec::new()).await.unwrap();

        assert_eq!(result.downloaded, 1);
        let disabled = WindowsFileSystem::disabled_root(&context.root).unwrap();
        assert!(disabled.join("demo/SKILL.md").is_file());
        assert_eq!(
            fs::read_to_string(disabled.join("demo/SKILL.md")).unwrap(),
            "---\nname: demo\n---\ncloud"
        );
    }
}
