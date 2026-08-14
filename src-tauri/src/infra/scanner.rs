use crate::contracts::{DeleteResult, Skill, SkillDocument, SkillDocumentName, SyncResult};
use crate::domain::skill::{is_skill_dir, parse_skill_md};
use crate::error::{AppError, AppResult};
use crate::infra::db::SqliteRepository;
use crate::infra::filesystem::WindowsFileSystem;
use crate::ports::FileSystem;
use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, params};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone)]
pub struct SkillEngine {
    repo: SqliteRepository,
}

impl SkillEngine {
    pub fn new(repo: SqliteRepository) -> Self {
        Self { repo }
    }

    pub fn sync_agent(&self, agent_id: i64) -> AppResult<SyncResult> {
        let agent = self.repo.get_agent(agent_id)?;
        let root = PathBuf::from(&agent.skills_path);
        if !root.is_dir() {
            let active = self.repo.list_skills("active", Some(agent_id))?.len() as i64;
            let inactive = self.repo.list_skills("inactive", Some(agent_id))?.len() as i64;
            return Ok(SyncResult {
                agent_id,
                scanned: 0,
                active,
                inactive,
                removed: 0,
                offline: true,
                errors: vec![format!("路径当前不可访问: {}", root.display())],
            });
        }
        let disabled = WindowsFileSystem::disabled_root(&root)?;
        let now = utc_now();
        let mut errors = Vec::new();
        self.migrate_legacy_inactive(agent_id, &root, &disabled, &mut errors)?;
        let mut seen = HashSet::new();
        let active_scanned =
            self.scan_root(agent_id, &root, "active", &now, &mut seen, &mut errors)?;
        let inactive_scanned = self.scan_root(
            agent_id,
            &disabled,
            "inactive",
            &now,
            &mut seen,
            &mut errors,
        )?;
        let conn = self.repo.connect()?;
        let indexed: Vec<(i64, String)> = {
            let mut stmt = conn.prepare(
                "SELECT id,path FROM skills WHERE agent_id=?1 AND status IN ('active','inactive')",
            )?;
            stmt.query_map([agent_id], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let mut removed = 0;
        for (id, path) in indexed {
            if !seen.contains(&path) {
                conn.execute("DELETE FROM skills WHERE id=?1", [id])?;
                removed += 1;
            }
        }
        conn.execute(
            "UPDATE agents SET last_synced_at=?1 WHERE id=?2",
            params![now, agent_id],
        )?;
        let active = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE agent_id=?1 AND status='active'",
            [agent_id],
            |row| row.get(0),
        )?;
        let inactive = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE agent_id=?1 AND status='inactive'",
            [agent_id],
            |row| row.get(0),
        )?;
        Ok(SyncResult {
            agent_id,
            scanned: active_scanned + inactive_scanned,
            active,
            inactive,
            removed,
            offline: false,
            errors,
        })
    }

    pub fn read_document(
        &self,
        skill_id: i64,
        filename: SkillDocumentName,
    ) -> AppResult<SkillDocument> {
        const MAX_DOCUMENT_BYTES: u64 = 256 * 1024;

        let skill = self.repo.get_skill(skill_id)?;
        let agent = self.repo.get_agent(skill.agent_id)?;
        let root = PathBuf::from(&agent.skills_path);
        let disabled = WindowsFileSystem::disabled_root(&root)?;
        let path = PathBuf::from(&skill.path);
        let source_root = if WindowsFileSystem::ensure_direct_child(&path, &root).is_ok() {
            root
        } else if WindowsFileSystem::ensure_direct_child(&path, &disabled).is_ok() {
            disabled
        } else {
            return Err(AppError::InvalidInput(
                "来源 Skill 不在 Agent 管理边界内".into(),
            ));
        };
        if !source_root.is_dir() {
            return Err(AppError::Offline("Agent 路径当前不可访问".into()));
        }
        WindowsFileSystem::validate_skill_tree(&path)?;

        let document_path = path.join(filename.filename());
        let metadata = fs::symlink_metadata(&document_path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                AppError::NotFound(format!("来源文档不存在: {}", filename.filename()))
            } else {
                AppError::Io(error)
            }
        })?;
        if !metadata.file_type().is_file() {
            return Err(AppError::InvalidInput("来源文档不是普通文件".into()));
        }
        if metadata.len() > MAX_DOCUMENT_BYTES {
            return Err(AppError::DocumentTooLarge(metadata.len()));
        }
        let bytes = fs::read(&document_path)?;
        if bytes.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(AppError::DocumentTooLarge(bytes.len() as u64));
        }
        let content = String::from_utf8(bytes)
            .map_err(|_| AppError::InvalidInput("来源文档不是 UTF-8 文本".into()))?;
        Ok(SkillDocument {
            filename: filename.filename().into(),
            content,
            size_bytes: metadata.len(),
        })
    }

    fn scan_root(
        &self,
        agent_id: i64,
        root: &Path,
        status: &str,
        now: &str,
        seen: &mut HashSet<String>,
        errors: &mut Vec<String>,
    ) -> AppResult<usize> {
        if !root.is_dir() {
            return Ok(0);
        }
        let mut entries = fs::read_dir(root)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
        let conn = self.repo.connect()?;
        let mut count = 0;
        for entry in entries {
            let path = entry.path();
            // 跳过内部隐藏目录（删除回收、云同步备份等以 . 开头的目录），
            // 避免残留目录被扫回数据库。
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if !is_skill_dir(&path) {
                continue;
            }
            count += 1;
            let stored = WindowsFileSystem::storage_path(&path);
            seen.insert(stored.clone());
            let fallback = entry.file_name().to_string_lossy().into_owned();
            match parse_skill_md(&path.join("SKILL.md"), &fallback) {
                Ok((name, description)) => {
                    let modified = fs::metadata(path.join("SKILL.md"))
                        .and_then(|meta| meta.modified())
                        .unwrap_or(SystemTime::now());
                    let updated_at: DateTime<Utc> = modified.into();
                    conn.execute(
                        "INSERT INTO skills(agent_id,name,description,path,status,updated_at,last_scanned_at) VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(agent_id,path) DO UPDATE SET name=excluded.name,description=excluded.description,status=excluded.status,updated_at=excluded.updated_at,last_scanned_at=excluded.last_scanned_at",
                        params![agent_id,name,description,stored,status,updated_at.to_rfc3339_opts(chrono::SecondsFormat::Secs,true),now],
                    )?;
                }
                Err(error) => errors.push(format!("{fallback}: {error}")),
            }
        }
        Ok(count)
    }

    fn migrate_legacy_inactive(
        &self,
        agent_id: i64,
        root: &Path,
        disabled: &Path,
        errors: &mut Vec<String>,
    ) -> AppResult<()> {
        let conn = self.repo.connect()?;
        let rows: Vec<(i64, String)> = {
            let mut stmt =
                conn.prepare("SELECT id,path FROM skills WHERE agent_id=?1 AND status='inactive'")?;
            stmt.query_map([agent_id], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        for (id, stored) in rows {
            let source = PathBuf::from(&stored);
            if WindowsFileSystem::ensure_direct_child(&source, root).is_err() {
                continue;
            }
            let Some(name) = source.file_name() else {
                continue;
            };
            let target = disabled.join(name);
            match WindowsFileSystem.move_tree(&source, &target) {
                Ok(()) => {
                    conn.execute(
                        "UPDATE skills SET path=?1 WHERE id=?2",
                        params![WindowsFileSystem::storage_path(&target), id],
                    )?;
                }
                Err(error) => errors.push(format!(
                    "{}: legacy inactive move failed: {error}",
                    source.display()
                )),
            }
        }
        Ok(())
    }

    pub fn set_status(&self, skill_id: i64, status: &str) -> AppResult<Skill> {
        if !matches!(status, "active" | "inactive") {
            return Err(AppError::InvalidInput(
                "状态只能设置为 active 或 inactive".into(),
            ));
        }
        let skill = self.repo.get_skill(skill_id)?;
        if skill.status == status {
            return Ok(skill);
        }
        let agent = self.repo.get_agent(skill.agent_id)?;
        let root = PathBuf::from(agent.skills_path);
        let disabled = WindowsFileSystem::disabled_root(&root)?;
        let source = PathBuf::from(&skill.path);
        let source_root = if skill.status == "active" {
            &root
        } else {
            &disabled
        };
        WindowsFileSystem::ensure_direct_child(&source, source_root)?;
        let target_root = if status == "active" { &root } else { &disabled };
        let target = target_root.join(
            source
                .file_name()
                .ok_or_else(|| AppError::InvalidInput("无效 Skill 路径".into()))?,
        );
        WindowsFileSystem.move_tree(&source, &target)?;
        let result = self.repo.connect()?.execute(
            "UPDATE skills SET status=?1,path=?2,last_scanned_at=?3 WHERE id=?4",
            params![
                status,
                WindowsFileSystem::storage_path(&target),
                utc_now(),
                skill_id
            ],
        );
        if let Err(error) = result {
            let _ = WindowsFileSystem.move_tree(&target, &source);
            return Err(error.into());
        }
        self.repo.get_skill(skill_id)
    }

    pub fn enable_for_agent(&self, source_id: i64, target_agent_id: i64) -> AppResult<Skill> {
        let source = self.repo.get_skill(source_id)?;
        let target_agent = self.repo.get_agent(target_agent_id)?;
        let conn = self.repo.connect()?;
        let existing: Option<i64> = conn.query_row("SELECT id FROM skills WHERE agent_id=?1 AND lower(name)=lower(?2) AND status IN ('active','inactive')", params![target_agent_id,source.name], |row| row.get(0)).optional()?;
        drop(conn);
        if let Some(id) = existing {
            return self.set_status(id, "active");
        }
        let source_path = PathBuf::from(&source.path);
        let target_root = PathBuf::from(&target_agent.skills_path);
        if !target_root.is_dir() {
            return Err(AppError::Offline(format!(
                "目标 Agent 路径不可访问: {}",
                target_root.display()
            )));
        }
        let base_name = source_path
            .file_name()
            .ok_or_else(|| AppError::InvalidInput("无效源 Skill 路径".into()))?;
        let mut target = target_root.join(base_name);
        let mut suffix = 1;
        while target.exists() {
            target = target_root.join(format!("{}-{suffix}", base_name.to_string_lossy()));
            suffix += 1;
        }
        WindowsFileSystem.copy_tree(&source_path, &target)?;
        if let Err(error) = self.sync_agent(target_agent_id) {
            let _ = WindowsFileSystem.remove_tree(&target);
            return Err(error);
        }
        self.repo
            .connect()?
            .query_row(
                "SELECT id FROM skills WHERE agent_id=?1 AND path=?2",
                params![target_agent_id, WindowsFileSystem::storage_path(&target)],
                |row| row.get::<_, i64>(0),
            )
            .map_err(AppError::from)
            .and_then(|id| self.repo.get_skill(id))
    }

    pub fn delete_skill(&self, skill_id: i64) -> AppResult<DeleteResult> {
        let skill = self.repo.get_skill(skill_id)?;
        let agent = self.repo.get_agent(skill.agent_id)?;
        let root = PathBuf::from(agent.skills_path);
        let disabled = WindowsFileSystem::disabled_root(&root)?;
        let path = PathBuf::from(&skill.path);
        let allowed = WindowsFileSystem::ensure_direct_child(&path, &root).is_ok()
            || WindowsFileSystem::ensure_direct_child(&path, &disabled).is_ok();
        if !allowed {
            return Err(AppError::InvalidInput(format!(
                "拒绝删除管理边界之外的路径: {}",
                path.display()
            )));
        }
        WindowsFileSystem.remove_tree(&path)?;
        self.repo
            .connect()?
            .execute("DELETE FROM skills WHERE id=?1", [skill_id])?;
        Ok(DeleteResult {
            skill_id,
            original_path: skill.path,
            removed: true,
        })
    }
}

fn utc_now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::filesystem::TRASH_PREFIX;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn sync_and_toggle_preserve_physical_state() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        let skill = root.join("demo");
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: demo\ndescription: test\n---",
        )
        .unwrap();
        let agent = repo.create_agent("Test", &root).unwrap();
        let engine = SkillEngine::new(repo.clone());
        assert_eq!(engine.sync_agent(agent.id).unwrap().active, 1);
        let item = repo.list_skills("all", Some(agent.id)).unwrap().remove(0);
        let disabled = engine.set_status(item.id, "inactive").unwrap();
        assert!(Path::new(&disabled.path).is_dir());
        assert_eq!(disabled.status, "inactive");
    }

    #[test]
    fn offline_sync_does_not_delete_index() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let root = temp.path().join("missing");
        let agent = repo.create_agent("Offline", &root).unwrap();
        let result = SkillEngine::new(repo).sync_agent(agent.id).unwrap();
        assert!(result.offline);
        assert_eq!(result.removed, 0);
    }

    #[test]
    fn refuses_delete_outside_registered_roots() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        let outside = temp.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("SKILL.md"), "# outside").unwrap();
        let agent = repo.create_agent("Test", &root).unwrap();
        let conn = repo.connect().unwrap();
        conn.execute(
            "INSERT INTO skills(agent_id,name,path,status,last_scanned_at) VALUES (?1,'outside',?2,'active',datetime('now'))",
            params![agent.id, WindowsFileSystem::storage_path(&outside)],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        drop(conn);
        let error = SkillEngine::new(repo).delete_skill(id).unwrap_err();
        assert!(matches!(error, AppError::InvalidInput(_)));
        assert!(outside.exists());
    }

    #[test]
    fn sync_ignores_hidden_directories() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        let skill = root.join("demo");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# demo").unwrap();
        // 模拟删除失败残留的回收目录：包含 SKILL.md，但以 . 开头，不应入库。
        let trash = root.join(format!("{TRASH_PREFIX}stale"));
        fs::create_dir_all(&trash).unwrap();
        fs::write(trash.join("SKILL.md"), "# stale").unwrap();
        let agent = repo.create_agent("Test", &root).unwrap();
        let result = SkillEngine::new(repo.clone()).sync_agent(agent.id).unwrap();
        assert_eq!(result.active, 1);
        let items = repo.list_skills("all", Some(agent.id)).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "demo");
    }

    #[test]
    fn copies_skill_to_another_agent_and_indexes_it() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let source_root = temp.path().join("source-skills");
        let target_root = temp.path().join("target-skills");
        let source_dir = source_root.join("demo");
        fs::create_dir_all(&source_dir).unwrap();
        fs::create_dir_all(&target_root).unwrap();
        fs::write(
            source_dir.join("SKILL.md"),
            "---\nname: demo\ndescription: copy test\n---",
        )
        .unwrap();
        let source_agent = repo.create_agent("Source", &source_root).unwrap();
        let target_agent = repo.create_agent("Target", &target_root).unwrap();
        let engine = SkillEngine::new(repo.clone());
        engine.sync_agent(source_agent.id).unwrap();
        let source = repo
            .list_skills("active", Some(source_agent.id))
            .unwrap()
            .remove(0);
        let copied = engine.enable_for_agent(source.id, target_agent.id).unwrap();
        assert_eq!(copied.agent_id, target_agent.id);
        assert_eq!(copied.status, "active");
        assert!(Path::new(&copied.path).join("SKILL.md").is_file());
    }

    #[test]
    fn reads_only_small_text_documents_inside_registered_skill() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        let skill_path = root.join("demo");
        fs::create_dir_all(&skill_path).unwrap();
        fs::write(skill_path.join("SKILL.md"), "# demo").unwrap();
        fs::write(skill_path.join("README.md"), "read me").unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let agent = repo.create_agent("Docs", &root).unwrap();
        let engine = SkillEngine::new(repo.clone());
        engine.sync_agent(agent.id).unwrap();
        let skill = repo
            .list_skills("active", Some(agent.id))
            .unwrap()
            .remove(0);

        let document = engine
            .read_document(skill.id, SkillDocumentName::ReadmeMd)
            .unwrap();
        assert_eq!(document.content, "read me");
        assert_eq!(document.filename, "README.md");

        fs::write(skill_path.join("README.md"), vec![b'x'; 256 * 1024 + 1]).unwrap();
        assert!(matches!(
            engine.read_document(skill.id, SkillDocumentName::ReadmeMd),
            Err(AppError::DocumentTooLarge(_))
        ));
    }

    #[test]
    #[cfg(windows)]
    fn manages_real_wsl_unc_fixture_when_configured() {
        let Ok(base) = std::env::var("SKILLMANAGE_WSL_FIXTURE_ROOT") else {
            return;
        };
        let root = PathBuf::from(base).join(format!("run-{}", uuid::Uuid::new_v4()));
        let source = root.join("demo");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: wsl-demo\ndescription: WSL UNC integration fixture\n---",
        )
        .unwrap();
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("db.sqlite"));
        repo.initialize().unwrap();
        let agent = repo.create_agent("WSL", &root).unwrap();
        let engine = SkillEngine::new(repo.clone());
        assert_eq!(engine.sync_agent(agent.id).unwrap().active, 1);
        let skill = repo.list_skills("all", Some(agent.id)).unwrap().remove(0);
        let inactive = engine.set_status(skill.id, "inactive").unwrap();
        assert_eq!(inactive.status, "inactive");
        let active = engine.set_status(skill.id, "active").unwrap();
        assert_eq!(active.status, "active");
        fs::remove_dir_all(&root).unwrap();
        let disabled = WindowsFileSystem::disabled_root(&root).unwrap();
        if disabled.exists() {
            fs::remove_dir_all(disabled).unwrap();
        }
    }
}
