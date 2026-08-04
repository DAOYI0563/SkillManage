use crate::contracts::{Agent, PathAvailability, Preset, Skill};
use crate::error::{AppError, AppResult};
use crate::infra::filesystem::WindowsFileSystem;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS agents (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  skills_path TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  last_synced_at TEXT
);
CREATE TABLE IF NOT EXISTS skills (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  agent_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  path TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active',
  updated_at TEXT,
  last_scanned_at TEXT NOT NULL DEFAULT (datetime('now')),
  function_summary_zh TEXT,
  function_summary_en TEXT,
  function_category TEXT,
  function_tags TEXT,
  analyzed_at TEXT,
  UNIQUE(agent_id, path),
  FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_skills_agent_status ON skills(agent_id, status);
CREATE TABLE IF NOT EXISTS presets (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS preset_skills (
  preset_id INTEGER NOT NULL,
  skill_key TEXT NOT NULL,
  PRIMARY KEY (preset_id, skill_key),
  FOREIGN KEY(preset_id) REFERENCES presets(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_preset_skills_preset ON preset_skills(preset_id);
PRAGMA user_version = 2;
"#;

#[derive(Clone)]
pub struct SqliteRepository {
    path: PathBuf,
}

impl SqliteRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
    pub fn initialize(&self) -> AppResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let existed = self.path.exists();
        let conn = self.connect()?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        drop(conn);
        if existed && version < 2 {
            let backup = self.path.with_extension(format!(
                "db.backup-{}",
                chrono::Utc::now().format("%Y%m%d%H%M%S")
            ));
            fs::copy(&self.path, backup)?;
        }
        let conn = self.connect()?;
        conn.execute_batch(SCHEMA)?;
        ensure_skill_columns(&conn)?;
        Ok(())
    }

    pub fn connect(&self) -> AppResult<Connection> {
        let conn = Connection::open(&self.path)?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        Ok(conn)
    }

    pub fn ensure_default_agents(&self) -> AppResult<()> {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        let Some(home) = home else {
            return Ok(());
        };
        let home = PathBuf::from(home);
        let defaults = [
            ("Codex", home.join(".codex/skills")),
            ("Claude", home.join(".claude/skills")),
            ("OpenCode", home.join(".config/opencode/skills")),
        ];
        let conn = self.connect()?;
        for (name, path) in defaults {
            let stored = WindowsFileSystem::storage_path(&path);
            conn.execute(
                "INSERT OR IGNORE INTO agents(name, skills_path) VALUES (?1, ?2)",
                params![name, stored],
            )?;
        }
        Ok(())
    }

    pub fn list_agents(&self) -> AppResult<Vec<Agent>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare(
            "SELECT a.id,a.name,a.skills_path,a.created_at,a.last_synced_at,COUNT(CASE WHEN s.status='active' THEN 1 END) skill_count FROM agents a LEFT JOIN skills s ON s.agent_id=a.id GROUP BY a.id ORDER BY a.name COLLATE NOCASE"
        )?;
        let rows = stmt.query_map([], |row| {
            let path: String = row.get(2)?;
            Ok(Agent {
                id: row.get(0)?,
                name: row.get(1)?,
                skills_path: path.clone(),
                created_at: row.get(3)?,
                last_synced_at: row.get(4)?,
                skill_count: row.get(5)?,
                availability: if Path::new(&path).is_dir() {
                    PathAvailability::Online
                } else {
                    PathAvailability::Offline
                },
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn create_agent(&self, name: &str, path: &Path) -> AppResult<Agent> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::InvalidInput("Agent 名称不能为空".into()));
        }
        let stored = WindowsFileSystem::storage_path(path);
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO agents(name, skills_path) VALUES (?1, ?2)",
            params![name, stored],
        )
        .map_err(|error| AppError::Conflict(format!("Agent 名称或路径已存在: {error}")))?;
        let id = conn.last_insert_rowid();
        self.get_agent(id)
    }

    pub fn get_agent(&self, id: i64) -> AppResult<Agent> {
        self.list_agents()?
            .into_iter()
            .find(|agent| agent.id == id)
            .ok_or_else(|| AppError::NotFound("Agent 不存在".into()))
    }

    pub fn delete_agent(&self, id: i64) -> AppResult<()> {
        if self
            .connect()?
            .execute("DELETE FROM agents WHERE id=?1", [id])?
            == 0
        {
            return Err(AppError::NotFound("Agent 不存在".into()));
        }
        Ok(())
    }

    pub fn update_agent_path(&self, id: i64, path: &Path) -> AppResult<Agent> {
        let current = self.get_agent(id)?;
        let stored = WindowsFileSystem::storage_path(path);
        if current.skills_path.eq_ignore_ascii_case(&stored) {
            return Ok(current);
        }

        let mut conn = self.connect()?;
        let transaction = conn.transaction()?;
        transaction
            .execute(
                "UPDATE agents SET skills_path=?1,last_synced_at=NULL WHERE id=?2",
                params![stored, id],
            )
            .map_err(|error| {
                AppError::Conflict(format!("Skills 路径已被其他 Agent 使用: {error}"))
            })?;
        transaction.execute("DELETE FROM skills WHERE agent_id=?1", [id])?;
        transaction.commit()?;
        self.get_agent(id)
    }

    pub fn list_skills(&self, status: &str, agent_id: Option<i64>) -> AppResult<Vec<Skill>> {
        if !matches!(status, "all" | "active" | "inactive") {
            return Err(AppError::InvalidInput("无效的 Skill 状态".into()));
        }
        let conn = self.connect()?;
        let mut sql = String::from(
            "SELECT s.id,s.agent_id,a.name,s.name,s.description,s.path,s.status,s.updated_at,s.last_scanned_at,s.function_summary_zh,s.function_summary_en,s.function_category,s.function_tags,s.analyzed_at FROM skills s JOIN agents a ON a.id=s.agent_id WHERE s.status IN ('active','inactive')",
        );
        if status != "all" {
            sql.push_str(" AND s.status=:status");
        }
        if agent_id.is_some() {
            sql.push_str(" AND s.agent_id=:agent_id");
        }
        sql.push_str(" AND REPLACE(s.path,'\\','/') NOT LIKE '%/.system/%' ORDER BY s.name COLLATE NOCASE,a.name COLLATE NOCASE");
        let mut stmt = conn.prepare(&sql)?;
        let mut rows = match (status == "all", agent_id) {
            (true, None) => stmt.query([])?,
            (false, None) => stmt.query(rusqlite::named_params! {":status": status})?,
            (true, Some(id)) => stmt.query(rusqlite::named_params! {":agent_id": id})?,
            (false, Some(id)) => {
                stmt.query(rusqlite::named_params! {":status": status, ":agent_id": id})?
            }
        };
        let mut result = Vec::new();
        while let Some(row) = rows.next()? {
            result.push(skill_from_row(row)?);
        }
        Ok(result)
    }

    pub fn get_skill(&self, id: i64) -> AppResult<Skill> {
        let conn = self.connect()?;
        conn.query_row("SELECT s.id,s.agent_id,a.name,s.name,s.description,s.path,s.status,s.updated_at,s.last_scanned_at,s.function_summary_zh,s.function_summary_en,s.function_category,s.function_tags,s.analyzed_at FROM skills s JOIN agents a ON a.id=s.agent_id WHERE s.id=?1", [id], skill_from_row)
            .optional()?.ok_or_else(|| AppError::NotFound("Skill 不存在".into()))
    }

    pub fn update_analysis(
        &self,
        id: i64,
        zh: &str,
        en: &str,
        category: &str,
        tags: &str,
        at: &str,
    ) -> AppResult<Skill> {
        self.connect()?.execute("UPDATE skills SET function_summary_zh=?1,function_summary_en=?2,function_category=?3,function_tags=?4,analyzed_at=?5 WHERE id=?6", params![zh,en,category,tags,at,id])?;
        self.get_skill(id)
    }

    pub fn list_presets(&self) -> AppResult<Vec<Preset>> {
        let conn = self.connect()?;
        let rows: Vec<(i64, String, String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT id,name,created_at,updated_at FROM presets ORDER BY name COLLATE NOCASE",
            )?;
            stmt.query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut result = Vec::with_capacity(rows.len());
        for (id, name, created_at, updated_at) in rows {
            let mut stmt = conn.prepare(
                "SELECT skill_key FROM preset_skills WHERE preset_id=?1 ORDER BY skill_key COLLATE NOCASE",
            )?;
            let skill_keys = stmt
                .query_map([id], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            result.push(Preset {
                id,
                name,
                skill_keys,
                created_at,
                updated_at,
            });
        }
        Ok(result)
    }

    pub fn get_preset(&self, id: i64) -> AppResult<Preset> {
        self.list_presets()?
            .into_iter()
            .find(|preset| preset.id == id)
            .ok_or_else(|| AppError::NotFound("预设不存在".into()))
    }

    pub fn create_preset(&self, name: &str, skill_keys: &[String]) -> AppResult<Preset> {
        let name = normalize_preset_name(name)?;
        let skill_keys = normalize_skill_keys(skill_keys)?;
        let mut conn = self.connect()?;
        let transaction = conn.transaction()?;
        transaction
            .execute(
                "INSERT INTO presets(name,created_at,updated_at) VALUES (?1,?2,?2)",
                params![name, utc_now()],
            )
            .map_err(|error| AppError::Conflict(format!("预设名称已存在: {error}")))?;
        let id = transaction.last_insert_rowid();
        insert_preset_skills(&transaction, id, &skill_keys)?;
        transaction.commit()?;
        self.get_preset(id)
    }

    pub fn update_preset(&self, id: i64, name: &str, skill_keys: &[String]) -> AppResult<Preset> {
        let name = normalize_preset_name(name)?;
        let skill_keys = normalize_skill_keys(skill_keys)?;
        let mut conn = self.connect()?;
        let transaction = conn.transaction()?;
        let changed = transaction
            .execute(
                "UPDATE presets SET name=?1,updated_at=?2 WHERE id=?3",
                params![name, utc_now(), id],
            )
            .map_err(|error| AppError::Conflict(format!("预设名称已存在: {error}")))?;
        if changed == 0 {
            return Err(AppError::NotFound("预设不存在".into()));
        }
        transaction.execute("DELETE FROM preset_skills WHERE preset_id=?1", [id])?;
        insert_preset_skills(&transaction, id, &skill_keys)?;
        transaction.commit()?;
        self.get_preset(id)
    }

    pub fn delete_preset(&self, id: i64) -> AppResult<()> {
        let mut conn = self.connect()?;
        let transaction = conn.transaction()?;
        transaction.execute("DELETE FROM preset_skills WHERE preset_id=?1", [id])?;
        if transaction.execute("DELETE FROM presets WHERE id=?1", [id])? == 0 {
            return Err(AppError::NotFound("预设不存在".into()));
        }
        transaction.commit()?;
        Ok(())
    }
}

fn normalize_preset_name(value: &str) -> AppResult<String> {
    let name = value.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput("预设名称不能为空".into()));
    }
    Ok(name.to_owned())
}

fn normalize_skill_keys(values: &[String]) -> AppResult<Vec<String>> {
    let mut keys = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for value in values {
        let key = value.trim().to_lowercase();
        if key.is_empty() {
            return Err(AppError::InvalidInput("预设不能包含空 Skill 名称".into()));
        }
        if seen.insert(key.clone()) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        return Err(AppError::InvalidInput("预设至少需要一个 Skill".into()));
    }
    Ok(keys)
}

fn insert_preset_skills(
    transaction: &rusqlite::Transaction<'_>,
    preset_id: i64,
    skill_keys: &[String],
) -> AppResult<()> {
    for key in skill_keys {
        transaction.execute(
            "INSERT INTO preset_skills(preset_id,skill_key) VALUES (?1,?2)",
            params![preset_id, key],
        )?;
    }
    Ok(())
}

fn utc_now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn ensure_skill_columns(conn: &Connection) -> AppResult<()> {
    let columns: std::collections::HashSet<String> = {
        let mut stmt = conn.prepare("PRAGMA table_info(skills)")?;
        stmt.query_map([], |row| row.get(1))?
            .collect::<Result<_, _>>()?
    };
    for (column, sql) in [
        (
            "function_summary_zh",
            "ALTER TABLE skills ADD COLUMN function_summary_zh TEXT",
        ),
        (
            "function_summary_en",
            "ALTER TABLE skills ADD COLUMN function_summary_en TEXT",
        ),
        (
            "function_category",
            "ALTER TABLE skills ADD COLUMN function_category TEXT",
        ),
        (
            "function_tags",
            "ALTER TABLE skills ADD COLUMN function_tags TEXT",
        ),
        (
            "analyzed_at",
            "ALTER TABLE skills ADD COLUMN analyzed_at TEXT",
        ),
    ] {
        if !columns.contains(column) {
            conn.execute(sql, [])?;
        }
    }
    conn.execute(
        "UPDATE skills SET status='inactive' WHERE status='missing'",
        [],
    )?;
    conn.execute(
        "DELETE FROM skills WHERE status IN ('deleted','trashed')",
        [],
    )?;
    Ok(())
}

fn skill_from_row(row: &Row<'_>) -> rusqlite::Result<Skill> {
    Ok(Skill {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        agent_name: row.get(2)?,
        name: row.get(3)?,
        description: row.get(4)?,
        path: row.get(5)?,
        status: row.get(6)?,
        updated_at: row.get(7)?,
        last_scanned_at: row.get(8)?,
        function_summary_zh: row.get(9)?,
        function_summary_en: row.get(10)?,
        function_category: row.get(11)?,
        function_tags: row.get(12)?,
        analyzed_at: row.get(13)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn opens_legacy_schema_and_lists_data() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let path = temp.path().join("skills");
        std::fs::create_dir_all(&path).unwrap();
        let agent = repo.create_agent("Test", &path).unwrap();
        assert_eq!(agent.name, "Test");
        assert!(matches!(agent.availability, PathAvailability::Online));
    }

    #[test]
    #[cfg(windows)]
    fn migrates_real_legacy_database_copy_when_configured() {
        let Ok(source) = std::env::var("SKILLMANAGE_LEGACY_DB") else {
            return;
        };
        if !Path::new(&source).is_file() {
            return;
        }
        let temp = tempdir().unwrap();
        let target = temp.path().join("skillmanage.db");
        std::fs::copy(source, &target).unwrap();
        let repo = SqliteRepository::new(target.clone());
        repo.initialize().unwrap();
        repo.list_agents().unwrap();
        repo.list_skills("all", None).unwrap();
        let backups = std::fs::read_dir(temp.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains("backup"))
            .count();
        assert!(
            backups >= 1,
            "legacy database must be backed up before migration"
        );
    }

    #[test]
    fn updating_agent_path_clears_only_the_old_index() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();
        let old_root = temp.path().join("old-skills");
        let new_root = temp.path().join("new-skills");
        std::fs::create_dir_all(old_root.join("old-demo")).unwrap();
        std::fs::write(old_root.join("old-demo/SKILL.md"), "# old").unwrap();
        std::fs::create_dir_all(new_root.join("new-demo")).unwrap();
        std::fs::write(new_root.join("new-demo/SKILL.md"), "# new").unwrap();
        let agent = repo.create_agent("Test", &old_root).unwrap();
        crate::infra::scanner::SkillEngine::new(repo.clone())
            .sync_agent(agent.id)
            .unwrap();
        assert_eq!(repo.list_skills("all", Some(agent.id)).unwrap().len(), 1);

        let updated = repo.update_agent_path(agent.id, &new_root).unwrap();
        assert_eq!(
            updated.skills_path,
            WindowsFileSystem::storage_path(&new_root)
        );
        assert!(repo.list_skills("all", Some(agent.id)).unwrap().is_empty());
        assert!(old_root.join("old-demo/SKILL.md").is_file());

        crate::infra::scanner::SkillEngine::new(repo.clone())
            .sync_agent(agent.id)
            .unwrap();
        let skills = repo.list_skills("all", Some(agent.id)).unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "new-demo");
    }

    #[test]
    fn preset_crud_normalizes_members_and_keeps_membership_in_sqlite() {
        let temp = tempdir().unwrap();
        let repo = SqliteRepository::new(temp.path().join("skillmanage.db"));
        repo.initialize().unwrap();

        let created = repo
            .create_preset(
                "  Daily work  ",
                &["Review".into(), "review".into(), "Ship".into()],
            )
            .unwrap();
        assert_eq!(created.name, "Daily work");
        assert_eq!(created.skill_keys, vec!["review", "ship"]);

        let updated = repo
            .update_preset(created.id, "Release", &["Ship".into()])
            .unwrap();
        assert_eq!(updated.name, "Release");
        assert_eq!(updated.skill_keys, vec!["ship"]);
        assert_eq!(repo.list_presets().unwrap(), vec![updated]);

        repo.delete_preset(created.id).unwrap();
        assert!(repo.list_presets().unwrap().is_empty());
    }
}
