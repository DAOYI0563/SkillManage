from __future__ import annotations

import os
import sqlite3
from contextlib import contextmanager
from pathlib import Path
from typing import Iterator

def _default_data_dir() -> Path:
    if env := os.getenv("DATA_DIR"):
        return Path(env)
    try:
        from .runtime_paths import user_data_dir
        return user_data_dir()
    except Exception:
        return Path(__file__).resolve().parents[2] / "data"


DATA_DIR = _default_data_dir()
DB_PATH = Path(os.getenv("DB_PATH", str(DATA_DIR / "skillmanage.db")))

SCHEMA = """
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

CREATE TABLE IF NOT EXISTS trash_records (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  skill_id INTEGER,
  agent_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  original_path TEXT NOT NULL,
  trash_path TEXT NOT NULL,
  deleted_at TEXT NOT NULL DEFAULT (datetime('now')),
  FOREIGN KEY(agent_id) REFERENCES agents(id) ON DELETE CASCADE
);
"""


def init_db() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    with connect() as conn:
        conn.executescript(SCHEMA)
        migrate_db(conn)


def migrate_db(conn: sqlite3.Connection) -> None:
    columns = {row["name"] for row in conn.execute("PRAGMA table_info(skills)").fetchall()}
    migrations = {
        "function_summary_zh": "ALTER TABLE skills ADD COLUMN function_summary_zh TEXT",
        "function_summary_en": "ALTER TABLE skills ADD COLUMN function_summary_en TEXT",
        "function_category": "ALTER TABLE skills ADD COLUMN function_category TEXT",
        "function_tags": "ALTER TABLE skills ADD COLUMN function_tags TEXT",
        "analyzed_at": "ALTER TABLE skills ADD COLUMN analyzed_at TEXT",
    }
    for column, sql in migrations.items():
        if column not in columns:
            conn.execute(sql)
    conn.execute("UPDATE skills SET status = 'inactive' WHERE status = 'missing'")
    conn.execute("DELETE FROM skills WHERE status IN ('deleted', 'trashed')")
    # Built-in/system skills are owned by the agent runtime and should not be
    # managed, analyzed, toggled, or deleted by this project.
    # Use pattern that works for both POSIX and Windows separators.
    conn.execute(
        """
        DELETE FROM skills
        WHERE path LIKE '%/.system/%'
           OR path LIKE '%\\.system\\%'
           OR path LIKE '%/.system'
           OR path LIKE '%\\.system'
        """
    )


def _is_system_path(path: str) -> bool:
    parts = Path(path).parts
    return ".system" in parts


@contextmanager
def connect() -> Iterator[sqlite3.Connection]:
    DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(DB_PATH))
    conn.row_factory = sqlite3.Row
    try:
        conn.execute("PRAGMA foreign_keys = ON")
        yield conn
        conn.commit()
    except Exception:
        conn.rollback()
        raise
    finally:
        conn.close()
