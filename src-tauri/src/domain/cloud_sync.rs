use crate::contracts::{
    CloudSyncConflict, CloudSyncConflictDecision, CloudSyncConflictResolution, CloudSyncEntry,
    CloudSyncEntryState, CloudSyncKey, CloudSyncManifest, CloudSyncOperation,
    CloudSyncOperationKind, CloudSyncOperationSource,
};
use crate::error::{AppError, AppResult};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudSyncPlan {
    pub operations: Vec<CloudSyncOperation>,
    pub conflicts: Vec<CloudSyncConflict>,
}

pub fn validate_manifest(manifest: &CloudSyncManifest) -> AppResult<()> {
    if manifest.schema_version != 1 {
        return Err(AppError::CloudProtocol(format!(
            "不支持的云端清单版本: {}",
            manifest.schema_version
        )));
    }
    let mut keys = BTreeSet::new();
    for entry in &manifest.entries {
        validate_entry(entry)?;
        if !keys.insert(entry.key()) {
            return Err(AppError::CloudProtocol(format!(
                "云端清单包含重复的 Skill: {}/{}",
                entry.agent_name, entry.directory_name
            )));
        }
    }
    Ok(())
}

pub fn entries_by_key(entries: &[CloudSyncEntry]) -> BTreeMap<CloudSyncKey, CloudSyncEntry> {
    entries
        .iter()
        .cloned()
        .map(|entry| (entry.key(), entry))
        .collect()
}

pub fn same_entry_versions(left: &[CloudSyncEntry], right: &[CloudSyncEntry]) -> bool {
    let left_entries = entries_by_key(left);
    let right_entries = entries_by_key(right);
    left_entries.len() == right_entries.len()
        && left_entries
            .iter()
            .all(|(key, entry)| versions_equal(Some(entry), right_entries.get(key)))
}

fn materialize_local_entries(
    baseline: &CloudSyncManifest,
    current_present: &[CloudSyncEntry],
    online_agents: &BTreeSet<String>,
    protected_keys: &BTreeMap<CloudSyncKey, String>,
    now: &str,
) -> BTreeMap<CloudSyncKey, CloudSyncEntry> {
    let mut result = entries_by_key(current_present);
    for baseline_entry in &baseline.entries {
        let key = baseline_entry.key();
        if !online_agents.contains(&key.agent_name)
            || result.contains_key(&key)
            || protected_keys.contains_key(&key)
        {
            continue;
        }
        match baseline_entry.state {
            CloudSyncEntryState::Present => {
                result.insert(
                    key,
                    CloudSyncEntry::tombstone(
                        &baseline_entry.agent_name,
                        &baseline_entry.directory_name,
                        now,
                    ),
                );
            }
            CloudSyncEntryState::Deleted => {
                result.insert(key, baseline_entry.clone());
            }
        }
    }
    result
}

pub fn plan_sync_with_protected_keys(
    baseline: &CloudSyncManifest,
    current_present: &[CloudSyncEntry],
    remote: &CloudSyncManifest,
    online_agents: &BTreeSet<String>,
    protected_keys: &BTreeMap<CloudSyncKey, String>,
    now: &str,
) -> AppResult<CloudSyncPlan> {
    validate_manifest(baseline)?;
    validate_manifest(remote)?;
    for entry in current_present {
        validate_entry(entry)?;
        if entry.state != CloudSyncEntryState::Present {
            return Err(AppError::InvalidInput(
                "本机快照只能包含当前存在的 Skill".into(),
            ));
        }
    }

    let baseline_entries = entries_by_key(&baseline.entries);
    let local_entries = materialize_local_entries(
        baseline,
        current_present,
        online_agents,
        protected_keys,
        now,
    );
    let remote_entries = entries_by_key(&remote.entries);
    let keys = baseline_entries
        .keys()
        .chain(local_entries.keys())
        .chain(remote_entries.keys())
        .chain(protected_keys.keys())
        .cloned()
        .collect::<BTreeSet<_>>();

    let mut operations = Vec::new();
    let mut conflicts = Vec::new();
    for key in keys {
        let baseline_entry = baseline_entries.get(&key).cloned();
        let local = local_entries.get(&key).cloned();
        let cloud = remote_entries.get(&key).cloned();
        if let Some(reason) = protected_keys.get(&key) {
            operations.push(CloudSyncOperation::skip(key, local, cloud, reason));
            continue;
        }
        if !online_agents.contains(&key.agent_name) {
            operations.push(CloudSyncOperation::skip(
                key,
                local,
                cloud,
                "此设备未配置同名 Agent，已跳过",
            ));
            continue;
        }
        if versions_equal(local.as_ref(), cloud.as_ref()) {
            continue;
        }

        let local_changed = !versions_equal(local.as_ref(), baseline_entry.as_ref());
        let cloud_changed = !versions_equal(cloud.as_ref(), baseline_entry.as_ref());
        match (baseline_entry.is_some(), local_changed, cloud_changed) {
            (false, _, _) => match (local.as_ref(), cloud.as_ref()) {
                (Some(local), None) => operations.push(from_local(key, local.clone(), None)),
                (None, Some(cloud)) => operations.push(from_cloud(key, None, cloud.clone())),
                (Some(local), Some(cloud)) => conflicts.push(CloudSyncConflict::new(
                    key,
                    Some(local.clone()),
                    Some(cloud.clone()),
                )),
                (None, None) => {}
            },
            (true, true, false) => {
                if let Some(local) = local {
                    operations.push(from_local(key, local, cloud));
                }
            }
            (true, false, true) => {
                if let Some(cloud) = cloud {
                    operations.push(from_cloud(key, local, cloud));
                } else {
                    conflicts.push(CloudSyncConflict::new(key, local, None));
                }
            }
            (true, true, true) => {
                conflicts.push(CloudSyncConflict::new(key, local, cloud));
            }
            (true, false, false) => {}
        }
    }
    Ok(CloudSyncPlan {
        operations,
        conflicts,
    })
}

#[cfg(test)]
fn plan_sync(
    baseline: &CloudSyncManifest,
    current_present: &[CloudSyncEntry],
    remote: &CloudSyncManifest,
    online_agents: &BTreeSet<String>,
    now: &str,
) -> AppResult<CloudSyncPlan> {
    plan_sync_with_protected_keys(
        baseline,
        current_present,
        remote,
        online_agents,
        &BTreeMap::new(),
        now,
    )
}

pub fn resolve_conflicts(
    conflicts: &[CloudSyncConflict],
    resolutions: &[CloudSyncConflictResolution],
    reserved_directory_names: &BTreeMap<String, BTreeSet<String>>,
) -> AppResult<Vec<CloudSyncOperation>> {
    let choices = resolutions
        .iter()
        .map(|resolution| (resolution.key.clone(), resolution.decision.clone()))
        .collect::<BTreeMap<_, _>>();
    if choices.len() != resolutions.len() {
        return Err(AppError::InvalidInput(
            "同一冲突只能选择一次处理方式".into(),
        ));
    }
    if choices.len() != conflicts.len()
        || conflicts
            .iter()
            .any(|conflict| !choices.contains_key(&conflict.key))
    {
        return Err(AppError::InvalidInput(
            "必须为每个冲突选择处理方式后才能继续".into(),
        ));
    }

    let mut result = Vec::new();
    let mut reserved = reserved_directory_names.clone();
    for conflict in conflicts {
        let decision = choices
            .get(&conflict.key)
            .expect("all conflict choices were validated");
        match decision {
            CloudSyncConflictDecision::KeepLocal => {
                let local = conflict
                    .local
                    .clone()
                    .ok_or_else(|| AppError::InvalidInput("无法保留不存在的本地 Skill".into()))?;
                result.push(from_local(
                    conflict.key.clone(),
                    local,
                    conflict.remote.clone(),
                ));
            }
            CloudSyncConflictDecision::UseCloud => {
                let cloud = conflict
                    .remote
                    .clone()
                    .ok_or_else(|| AppError::InvalidInput("无法采用不存在的云端 Skill".into()))?;
                result.push(from_cloud(
                    conflict.key.clone(),
                    conflict.local.clone(),
                    cloud,
                ));
            }
            CloudSyncConflictDecision::KeepBoth => {
                let local = conflict.local.clone().ok_or_else(|| {
                    AppError::InvalidInput("仅当本地和云端 Skill 都存在时才能保留两者".into())
                })?;
                let cloud = conflict.remote.clone().ok_or_else(|| {
                    AppError::InvalidInput("仅当本地和云端 Skill 都存在时才能保留两者".into())
                })?;
                if local.state != CloudSyncEntryState::Present
                    || cloud.state != CloudSyncEntryState::Present
                {
                    return Err(AppError::InvalidInput(
                        "删除标记冲突不能选择保留两者".into(),
                    ));
                }
                let names = reserved.entry(conflict.key.agent_name.clone()).or_default();
                let directory_name = keep_both_directory_name(
                    &conflict.key.directory_name,
                    cloud.content_hash.as_deref().unwrap_or_default(),
                    names,
                );
                names.insert(directory_name.clone());
                let copied_key = CloudSyncKey {
                    agent_name: conflict.key.agent_name.clone(),
                    directory_name: directory_name.clone(),
                };
                let mut copied_cloud = cloud.clone();
                copied_cloud.directory_name = directory_name.clone();
                result.push(from_local(
                    conflict.key.clone(),
                    local,
                    conflict.remote.clone(),
                ));
                let mut operation = from_cloud(copied_key, None, copied_cloud);
                operation.target_directory_name = Some(directory_name);
                result.push(operation);
            }
        }
    }
    Ok(result)
}

pub fn keep_both_directory_name(
    directory_name: &str,
    cloud_hash: &str,
    reserved: &BTreeSet<String>,
) -> String {
    let short_hash = cloud_hash.chars().take(8).collect::<String>();
    let base = format!("{directory_name}-cloud-{short_hash}");
    if !reserved.contains(&base) {
        return base;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !reserved.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn validate_entry(entry: &CloudSyncEntry) -> AppResult<()> {
    if entry.agent_name.trim().is_empty() {
        return Err(AppError::CloudProtocol("云端清单缺少 Agent 名称".into()));
    }
    validate_directory_name(&entry.directory_name)?;
    if entry.changed_at.trim().is_empty() {
        return Err(AppError::CloudProtocol("云端清单缺少变更时间".into()));
    }
    match entry.state {
        CloudSyncEntryState::Present => {
            let hash = entry
                .content_hash
                .as_deref()
                .ok_or_else(|| AppError::CloudProtocol("存在的 Skill 缺少内容哈希".into()))?;
            if !is_sha256(hash) || entry.status.is_none() {
                return Err(AppError::CloudProtocol(
                    "存在的 Skill 包含无效内容哈希或状态".into(),
                ));
            }
        }
        CloudSyncEntryState::Deleted => {
            if entry
                .deleted_at
                .as_deref()
                .unwrap_or_default()
                .trim()
                .is_empty()
            {
                return Err(AppError::CloudProtocol("删除标记缺少删除时间".into()));
            }
            if entry.content_hash.is_some() || entry.status.is_some() {
                return Err(AppError::CloudProtocol(
                    "删除标记不能携带内容哈希或状态".into(),
                ));
            }
        }
    }
    Ok(())
}

fn validate_directory_name(directory_name: &str) -> AppResult<()> {
    if directory_name.trim().is_empty()
        || directory_name == "."
        || directory_name == ".."
        || directory_name == ".system"
        || directory_name.contains(['/', '\\'])
    {
        return Err(AppError::CloudProtocol("云端清单包含不安全的目录名".into()));
    }
    let path = Path::new(directory_name);
    if path.components().count() != 1
        || !matches!(path.components().next(), Some(Component::Normal(_)))
    {
        return Err(AppError::CloudProtocol("云端清单包含不安全的目录名".into()));
    }
    Ok(())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn versions_equal(left: Option<&CloudSyncEntry>, right: Option<&CloudSyncEntry>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.state == right.state
                && left.content_hash == right.content_hash
                && left.status == right.status
        }
        _ => false,
    }
}

fn from_local(
    key: CloudSyncKey,
    local: CloudSyncEntry,
    remote: Option<CloudSyncEntry>,
) -> CloudSyncOperation {
    let kind = match local.state {
        CloudSyncEntryState::Present => CloudSyncOperationKind::Upload,
        CloudSyncEntryState::Deleted => CloudSyncOperationKind::Delete,
    };
    CloudSyncOperation {
        key,
        kind,
        source: CloudSyncOperationSource::Local,
        local: Some(local),
        remote,
        reason: None,
        target_directory_name: None,
    }
}

fn from_cloud(
    key: CloudSyncKey,
    local: Option<CloudSyncEntry>,
    cloud: CloudSyncEntry,
) -> CloudSyncOperation {
    let kind = match cloud.state {
        CloudSyncEntryState::Present => CloudSyncOperationKind::Download,
        CloudSyncEntryState::Deleted => CloudSyncOperationKind::Delete,
    };
    CloudSyncOperation {
        key,
        kind,
        source: CloudSyncOperationSource::Cloud,
        local,
        remote: Some(cloud),
        reason: None,
        target_directory_name: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{CloudSyncManifest, CloudSyncSkillStatus};

    fn present(
        agent: &str,
        directory: &str,
        hash: &str,
        status: CloudSyncSkillStatus,
    ) -> CloudSyncEntry {
        CloudSyncEntry::present(agent, directory, hash, status, "2026-07-22T10:00:00Z")
    }

    fn empty() -> CloudSyncManifest {
        CloudSyncManifest::empty("2026-07-22T10:00:00Z")
    }

    #[test]
    fn empty_cloud_uploads_local_skill() {
        let local = present(
            "Codex",
            "demo",
            &"a".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let plan = plan_sync(
            &empty(),
            &[local],
            &empty(),
            &BTreeSet::from(["Codex".into()]),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].kind, CloudSyncOperationKind::Upload);
        assert!(plan.conflicts.is_empty());
    }

    #[test]
    fn entry_version_comparison_ignores_collection_timestamps() {
        let original = CloudSyncEntry::tombstone("Codex", "demo", "2026-07-23T10:00:00Z");
        let mut recollected = original.clone();
        recollected.changed_at = "2026-07-23T10:00:01Z".into();
        recollected.deleted_at = Some("2026-07-23T10:00:01Z".into());

        assert!(same_entry_versions(&[original], &[recollected]));
    }

    #[test]
    fn empty_local_downloads_cloud_skill() {
        let remote = CloudSyncManifest {
            entries: vec![present(
                "Codex",
                "demo",
                &"b".repeat(64),
                CloudSyncSkillStatus::Inactive,
            )],
            ..empty()
        };
        let plan = plan_sync(
            &empty(),
            &[],
            &remote,
            &BTreeSet::from(["Codex".into()]),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert_eq!(plan.operations[0].kind, CloudSyncOperationKind::Download);
        assert_eq!(plan.operations[0].source, CloudSyncOperationSource::Cloud);
    }

    #[test]
    fn remote_status_change_downloads_without_conflict() {
        let old = present(
            "Codex",
            "demo",
            &"c".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let baseline = CloudSyncManifest {
            entries: vec![old.clone()],
            ..empty()
        };
        let remote = CloudSyncManifest {
            entries: vec![present(
                "Codex",
                "demo",
                &"c".repeat(64),
                CloudSyncSkillStatus::Inactive,
            )],
            ..empty()
        };
        let plan = plan_sync(
            &baseline,
            &[old],
            &remote,
            &BTreeSet::from(["Codex".into()]),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert_eq!(plan.operations[0].kind, CloudSyncOperationKind::Download);
        assert!(plan.conflicts.is_empty());
    }

    #[test]
    fn local_missing_baseline_skill_becomes_tombstone() {
        let old = present(
            "Codex",
            "demo",
            &"d".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let baseline = CloudSyncManifest {
            entries: vec![old.clone()],
            ..empty()
        };
        let remote = CloudSyncManifest {
            entries: vec![old],
            ..empty()
        };
        let plan = plan_sync(
            &baseline,
            &[],
            &remote,
            &BTreeSet::from(["Codex".into()]),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert_eq!(plan.operations[0].kind, CloudSyncOperationKind::Delete);
        assert_eq!(plan.operations[0].source, CloudSyncOperationSource::Local);
        assert_eq!(
            plan.operations[0].local.as_ref().unwrap().state,
            CloudSyncEntryState::Deleted
        );
    }

    #[test]
    fn protected_skill_is_skipped_without_creating_a_tombstone() {
        let protected_entry = present(
            "Codex",
            "too-large",
            &"e".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let baseline = CloudSyncManifest {
            entries: vec![protected_entry.clone()],
            ..empty()
        };
        let remote = CloudSyncManifest {
            entries: vec![protected_entry.clone()],
            ..empty()
        };
        let key = protected_entry.key();
        let protected_keys = BTreeMap::from([(
            key.clone(),
            "此 Skill 未能通过安全归档检查；本次不会写入、删除或覆盖该项".into(),
        )]);

        let plan = plan_sync_with_protected_keys(
            &baseline,
            &[],
            &remote,
            &BTreeSet::from(["Codex".into()]),
            &protected_keys,
            "2026-07-22T11:00:00Z",
        )
        .unwrap();

        assert!(plan.conflicts.is_empty());
        assert_eq!(plan.operations.len(), 1);
        let operation = &plan.operations[0];
        assert_eq!(operation.key, key);
        assert_eq!(operation.kind, CloudSyncOperationKind::Skip);
        assert_eq!(operation.source, CloudSyncOperationSource::None);
        assert!(operation.local.is_none());
        assert_eq!(operation.remote.as_ref(), Some(&protected_entry));
        assert_eq!(
            operation.reason.as_deref(),
            Some("此 Skill 未能通过安全归档检查；本次不会写入、删除或覆盖该项")
        );
    }

    #[test]
    fn concurrent_changes_are_conflicts() {
        let baseline_entry = present(
            "Codex",
            "demo",
            &"e".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let baseline = CloudSyncManifest {
            entries: vec![baseline_entry],
            ..empty()
        };
        let remote = CloudSyncManifest {
            entries: vec![present(
                "Codex",
                "demo",
                &"f".repeat(64),
                CloudSyncSkillStatus::Active,
            )],
            ..empty()
        };
        let local = present(
            "Codex",
            "demo",
            &"1".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let plan = plan_sync(
            &baseline,
            &[local],
            &remote,
            &BTreeSet::from(["Codex".into()]),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert!(plan.operations.is_empty());
        assert_eq!(plan.conflicts.len(), 1);
    }

    #[test]
    fn offline_agent_is_skipped_and_not_treated_as_deleted() {
        let baseline_entry = present(
            "Codex",
            "demo",
            &"2".repeat(64),
            CloudSyncSkillStatus::Active,
        );
        let baseline = CloudSyncManifest {
            entries: vec![baseline_entry.clone()],
            ..empty()
        };
        let remote = CloudSyncManifest {
            entries: vec![baseline_entry],
            ..empty()
        };
        let plan = plan_sync(
            &baseline,
            &[],
            &remote,
            &BTreeSet::new(),
            "2026-07-22T11:00:00Z",
        )
        .unwrap();
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].kind, CloudSyncOperationKind::Skip);
    }

    #[test]
    fn keep_both_creates_unique_cloud_copy() {
        let key = CloudSyncKey {
            agent_name: "Codex".into(),
            directory_name: "demo".into(),
        };
        let conflict = CloudSyncConflict::new(
            key.clone(),
            Some(present(
                "Codex",
                "demo",
                &"3".repeat(64),
                CloudSyncSkillStatus::Active,
            )),
            Some(present(
                "Codex",
                "demo",
                &"4".repeat(64),
                CloudSyncSkillStatus::Inactive,
            )),
        );
        let operations = resolve_conflicts(
            &[conflict],
            &[CloudSyncConflictResolution {
                key,
                decision: CloudSyncConflictDecision::KeepBoth,
            }],
            &BTreeMap::from([(
                "Codex".into(),
                BTreeSet::from(["demo-cloud-44444444".into()]),
            )]),
        )
        .unwrap();
        assert_eq!(operations.len(), 2);
        assert_eq!(operations[0].kind, CloudSyncOperationKind::Upload);
        assert_eq!(operations[1].kind, CloudSyncOperationKind::Download);
        assert_eq!(operations[1].key.directory_name, "demo-cloud-44444444-2");
    }

    #[test]
    fn rejects_unsafe_remote_directory_name() {
        let invalid = CloudSyncManifest {
            entries: vec![present(
                "Codex",
                "../escape",
                &"5".repeat(64),
                CloudSyncSkillStatus::Active,
            )],
            ..empty()
        };
        assert!(matches!(
            validate_manifest(&invalid),
            Err(AppError::CloudProtocol(_))
        ));
    }
}
