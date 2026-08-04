use crate::contracts::{
    Agent, PathAvailability, Preset, PresetAction, PresetActionKind, PresetApplyMode,
    PresetApplyPreview, PresetApplyRequest, PresetApplyResult, PresetPayload, Skill,
};
use crate::error::{AppError, AppResult};
use crate::infra::db::SqliteRepository;
use crate::infra::scanner::SkillEngine;
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct PresetService {
    repo: SqliteRepository,
    engine: SkillEngine,
}

struct PresetPlan {
    preset_id: i64,
    mode: PresetApplyMode,
    agents: Vec<Agent>,
    actions: Vec<PresetAction>,
    warnings: Vec<String>,
}

impl PresetService {
    pub fn new(repo: SqliteRepository, engine: SkillEngine) -> Self {
        Self { repo, engine }
    }

    pub fn list(&self) -> AppResult<Vec<Preset>> {
        self.repo.list_presets()
    }

    pub fn create(&self, payload: PresetPayload) -> AppResult<Preset> {
        self.repo.create_preset(&payload.name, &payload.skill_keys)
    }

    pub fn update(&self, id: i64, payload: PresetPayload) -> AppResult<Preset> {
        self.repo
            .update_preset(id, &payload.name, &payload.skill_keys)
    }

    pub fn delete(&self, id: i64) -> AppResult<()> {
        self.repo.delete_preset(id)
    }

    pub fn preview(&self, request: PresetApplyRequest) -> AppResult<PresetApplyPreview> {
        let plan = self.build_plan(request)?;
        let actions = plan.actions;
        Ok(PresetApplyPreview {
            preset_id: plan.preset_id,
            mode: plan.mode,
            target_count: plan.agents.len(),
            member_count: actions.len() / plan.agents.len().max(1),
            to_enable: count_actions(&actions, PresetActionKind::Enable),
            to_disable: count_actions(&actions, PresetActionKind::Disable),
            to_copy: count_actions(&actions, PresetActionKind::Copy),
            skipped: count_actions(&actions, PresetActionKind::Skip),
            unavailable: count_actions(&actions, PresetActionKind::Unavailable),
            actions,
            warnings: plan.warnings,
        })
    }

    pub fn apply(&self, request: PresetApplyRequest) -> AppResult<PresetApplyResult> {
        let plan = self.build_plan(request)?;
        let target_ids: Vec<i64> = plan.agents.iter().map(|agent| agent.id).collect();
        let mut result = PresetApplyResult {
            preset_id: plan.preset_id,
            mode: plan.mode,
            added: 0,
            enabled: 0,
            disabled: 0,
            skipped: 0,
            unavailable: 0,
            failed: 0,
            actions: Vec::with_capacity(plan.actions.len()),
            warnings: plan.warnings,
        };

        for mut action in plan.actions {
            match action.action {
                PresetActionKind::Copy => {
                    let Some(source_skill_id) = action.source_skill_id else {
                        action.action = PresetActionKind::Failed;
                        action.reason = Some("缺少可用的来源 Skill".into());
                        result.failed += 1;
                        result.actions.push(action);
                        continue;
                    };
                    match self
                        .engine
                        .enable_for_agent(source_skill_id, action.agent_id)
                    {
                        Ok(_) => {
                            action.reason = Some("已复制并启用".into());
                            result.added += 1;
                        }
                        Err(error) => {
                            action.action = PresetActionKind::Failed;
                            action.reason = Some(error.to_string());
                            result.failed += 1;
                        }
                    }
                }
                PresetActionKind::Enable => {
                    let Some(skill_id) = action.skill_id else {
                        action.action = PresetActionKind::Failed;
                        action.reason = Some("缺少目标 Skill".into());
                        result.failed += 1;
                        result.actions.push(action);
                        continue;
                    };
                    match self.engine.set_status(skill_id, "active") {
                        Ok(_) => {
                            action.reason = Some("已启用".into());
                            result.enabled += 1;
                        }
                        Err(error) => {
                            action.action = PresetActionKind::Failed;
                            action.reason = Some(error.to_string());
                            result.failed += 1;
                        }
                    }
                }
                PresetActionKind::Disable => {
                    let Some(skill_id) = action.skill_id else {
                        action.action = PresetActionKind::Failed;
                        action.reason = Some("缺少目标 Skill".into());
                        result.failed += 1;
                        result.actions.push(action);
                        continue;
                    };
                    match self.engine.set_status(skill_id, "inactive") {
                        Ok(_) => {
                            action.reason = Some("已停用".into());
                            result.disabled += 1;
                        }
                        Err(error) => {
                            action.action = PresetActionKind::Failed;
                            action.reason = Some(error.to_string());
                            result.failed += 1;
                        }
                    }
                }
                PresetActionKind::Skip => result.skipped += 1,
                PresetActionKind::Unavailable => result.unavailable += 1,
                PresetActionKind::Failed => result.failed += 1,
            }
            result.actions.push(action);
        }

        for agent_id in target_ids {
            match self.engine.sync_agent(agent_id) {
                Ok(sync) if sync.offline => result
                    .warnings
                    .push(format!("Agent {} 路径离线，索引已保留", agent_id)),
                Ok(_) => {}
                Err(error) => result
                    .warnings
                    .push(format!("Agent {} 执行后刷新失败: {error}", agent_id)),
            }
        }
        Ok(result)
    }

    fn build_plan(&self, request: PresetApplyRequest) -> AppResult<PresetPlan> {
        let preset = self.repo.get_preset(request.preset_id)?;
        if request.target_agent_ids.is_empty() {
            return Err(AppError::InvalidInput("至少需要一个目标 Agent".into()));
        }

        let mut seen_agents = HashSet::new();
        let mut agents = Vec::new();
        for id in request.target_agent_ids {
            if seen_agents.insert(id) {
                agents.push(self.repo.get_agent(id)?);
            }
        }
        let mut active_sources = HashMap::<String, Skill>::new();
        for skill in self.repo.list_skills("active", None)? {
            let source_agent = self.repo.get_agent(skill.agent_id)?;
            if source_agent.availability == PathAvailability::Online {
                active_sources
                    .entry(skill_key(&skill.name))
                    .or_insert(skill);
            }
        }
        let mut actions = Vec::with_capacity(agents.len() * preset.skill_keys.len());
        let mut warnings = Vec::new();

        for agent in &agents {
            if agent.availability == PathAvailability::Offline {
                warnings.push(format!("Agent {} 路径离线，应用时不会写入磁盘", agent.name));
            }
            let target_skills = self.repo.list_skills("all", Some(agent.id))?;
            let target_by_key = index_skills(target_skills);
            for key in &preset.skill_keys {
                let target = target_by_key.get(key);
                let action = match request.mode {
                    PresetApplyMode::Activate => {
                        if agent.availability == PathAvailability::Offline {
                            unavailable_action(agent, key, target, "Agent 路径离线")
                        } else if let Some(skill) = target {
                            if skill.status == "active" {
                                action(
                                    agent,
                                    key,
                                    PresetActionKind::Skip,
                                    Some(skill.id),
                                    None,
                                    "已经启用",
                                )
                            } else {
                                action(
                                    agent,
                                    key,
                                    PresetActionKind::Enable,
                                    Some(skill.id),
                                    None,
                                    "已找到停用成员",
                                )
                            }
                        } else if let Some(source) = active_sources.get(key) {
                            action(
                                agent,
                                key,
                                PresetActionKind::Copy,
                                None,
                                Some(source.id),
                                "存在在线来源",
                            )
                        } else {
                            unavailable_action(agent, key, None, "没有在线的 active 来源")
                        }
                    }
                    PresetApplyMode::Deactivate => {
                        if agent.availability == PathAvailability::Offline && target.is_some() {
                            unavailable_action(agent, key, target, "Agent 路径离线")
                        } else if let Some(skill) = target {
                            if skill.status == "active" {
                                action(
                                    agent,
                                    key,
                                    PresetActionKind::Disable,
                                    Some(skill.id),
                                    None,
                                    "当前已启用",
                                )
                            } else {
                                action(
                                    agent,
                                    key,
                                    PresetActionKind::Skip,
                                    Some(skill.id),
                                    None,
                                    "当前已停用",
                                )
                            }
                        } else {
                            action(
                                agent,
                                key,
                                PresetActionKind::Skip,
                                None,
                                None,
                                "目标 Agent 未安装",
                            )
                        }
                    }
                };
                actions.push(action);
            }
        }

        Ok(PresetPlan {
            preset_id: preset.id,
            mode: request.mode,
            agents,
            actions,
            warnings,
        })
    }
}

fn skill_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn index_skills(skills: Vec<Skill>) -> HashMap<String, Skill> {
    let mut indexed: HashMap<String, Skill> = HashMap::new();
    for skill in skills {
        let key = skill_key(&skill.name);
        let replace = match indexed.get(&key) {
            None => true,
            Some(current) => current.status != "active" && skill.status == "active",
        };
        if replace {
            indexed.insert(key, skill);
        }
    }
    indexed
}

fn action(
    agent: &Agent,
    key: &str,
    action: PresetActionKind,
    skill_id: Option<i64>,
    source_skill_id: Option<i64>,
    reason: &str,
) -> PresetAction {
    PresetAction {
        agent_id: agent.id,
        agent_name: agent.name.clone(),
        skill_key: key.to_owned(),
        action,
        skill_id,
        source_skill_id,
        reason: Some(reason.to_owned()),
    }
}

fn unavailable_action(
    agent: &Agent,
    key: &str,
    target: Option<&Skill>,
    reason: &str,
) -> PresetAction {
    action(
        agent,
        key,
        PresetActionKind::Unavailable,
        target.map(|skill| skill.id),
        None,
        reason,
    )
}

fn count_actions(actions: &[PresetAction], kind: PresetActionKind) -> usize {
    actions.iter().filter(|item| item.action == kind).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::scanner::SkillEngine;
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    #[test]
    fn preview_and_apply_use_existing_copy_and_toggle_paths() {
        let temp = tempdir().unwrap();
        let source_root = temp.path().join("source");
        let target_root = temp.path().join("target");
        fs::create_dir_all(source_root.join("review")).unwrap();
        fs::create_dir_all(&target_root).unwrap();
        fs::write(source_root.join("review/SKILL.md"), "# review").unwrap();

        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let source = repo
            .create_agent("Source", Path::new(&source_root))
            .unwrap();
        let target = repo
            .create_agent("Target", Path::new(&target_root))
            .unwrap();
        let engine = SkillEngine::new(repo.clone());
        engine.sync_agent(source.id).unwrap();
        let preset = repo.create_preset("Daily", &["review".into()]).unwrap();
        let service = PresetService::new(repo.clone(), engine);

        let request = PresetApplyRequest {
            preset_id: preset.id,
            target_agent_ids: vec![target.id],
            mode: PresetApplyMode::Activate,
        };
        let preview = service.preview(request.clone()).unwrap();
        assert_eq!(preview.to_copy, 1);
        let applied = service.apply(request).unwrap();
        assert_eq!(applied.added, 1);
        assert_eq!(
            repo.list_skills("active", Some(target.id)).unwrap().len(),
            1
        );

        let deactivated = service
            .apply(PresetApplyRequest {
                preset_id: preset.id,
                target_agent_ids: vec![target.id],
                mode: PresetApplyMode::Deactivate,
            })
            .unwrap();
        assert_eq!(deactivated.disabled, 1);
        assert_eq!(
            repo.list_skills("inactive", Some(target.id)).unwrap().len(),
            1
        );
    }
}
