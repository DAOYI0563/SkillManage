from __future__ import annotations

import shutil
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import yaml
from fastapi import HTTPException

from .db import connect
from .paths import default_agent_skill_paths, to_storage_path

SYSTEM_SKILL_DIR_NAMES = {".system"}
DISABLED_SKILLS_DIR_SUFFIX = ".disabled"


def utc_now() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat()


def is_system_skill_path(path: Path | str) -> bool:
    """Return True for built-in/system skill paths that SkillManage should ignore."""
    return any(part in SYSTEM_SKILL_DIR_NAMES for part in Path(path).parts)


def should_scan_skill_dir(path: Path) -> bool:
    return path.is_dir() and not is_system_skill_path(path) and (path / "SKILL.md").is_file()


def disabled_root_for_skills_root(root: Path) -> Path:
    """Return the sibling directory used to park disabled skills.

    /home/user/.claude/skills -> /home/user/.claude/skills.disabled
    C:\\Users\\user\\.codex\\skills -> C:\\Users\\user\\.codex\\skills.disabled
    """
    return root.with_name(f"{root.name}{DISABLED_SKILLS_DIR_SUFFIX}")


def _scan_root(
    conn: Any,
    *,
    agent_id: int,
    root: Path,
    status: str,
    now: str,
    errors: list[str],
) -> tuple[int, set[str]]:
    if not root.exists() or not root.is_dir() or is_system_skill_path(root):
        return 0, set()

    scanned = 0
    seen_paths: set[str] = set()
    for child in sorted(root.iterdir(), key=lambda p: p.name.lower()):
        if not should_scan_skill_dir(child):
            continue
        skill_md = child / "SKILL.md"
        scanned += 1
        path_str = to_storage_path(child)
        seen_paths.add(path_str)
        try:
            name, description = parse_skill_md(skill_md, child.name)
            updated_at = datetime.fromtimestamp(skill_md.stat().st_mtime, timezone.utc).replace(microsecond=0).isoformat()
            conn.execute(
                """
                INSERT INTO skills(agent_id, name, description, path, status, updated_at, last_scanned_at)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(agent_id, path) DO UPDATE SET
                  name = excluded.name,
                  description = excluded.description,
                  status = excluded.status,
                  updated_at = excluded.updated_at,
                  last_scanned_at = excluded.last_scanned_at
                """,
                (agent_id, name, description, path_str, status, updated_at, now),
            )
        except Exception as exc:  # keep sync resilient per skill
            errors.append(f"{child.name}: {exc}")
    return scanned, seen_paths


def _move_skill_dir(source: Path, target: Path) -> Path:
    if not source.is_dir() or not (source / "SKILL.md").is_file():
        raise HTTPException(status_code=400, detail=f"源目录或 SKILL.md 不存在: {source}")
    if target.exists():
        if source.resolve() == target.resolve():
            return Path(to_storage_path(target))
        raise HTTPException(status_code=409, detail=f"目标目录已存在，拒绝覆盖: {target}")
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.move(str(source), str(target))
    return Path(to_storage_path(target))


def _is_direct_child_of(path: Path, root: Path) -> bool:
    try:
        return path.parent.resolve() == root.resolve()
    except OSError:
        return False


def _migrate_legacy_inactive_rows_to_disabled(
    conn: Any,
    *,
    agent_id: int,
    root: Path,
    disabled_root: Path,
    errors: list[str],
) -> None:
    """Move old DB-only inactive skills out of the live skills directory.

    Previous versions represented inactive only in SQLite, so the runtime could
    still load those skills from <agent>/skills.  Under the physical-state model,
    inactive rows must live in <agent>/skills.disabled.
    """
    rows = conn.execute(
        "SELECT id, path FROM skills WHERE agent_id = ? AND status = 'inactive'",
        (agent_id,),
    ).fetchall()
    for row in rows:
        source = Path(row["path"])
        if not _is_direct_child_of(source, root):
            continue
        target = disabled_root / source.name
        try:
            if target.is_dir() and (target / "SKILL.md").is_file() and not source.exists():
                new_path = to_storage_path(target)
            else:
                new_path = str(_move_skill_dir(source, target))
            conn.execute("UPDATE skills SET path = ? WHERE id = ?", (new_path, row["id"]))
        except Exception as exc:
            errors.append(f"{source.name}: legacy inactive move failed: {exc}")


def parse_skill_md(skill_md: Path, fallback_name: str) -> tuple[str, str]:
    try:
        text = skill_md.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        text = skill_md.read_text(encoding="utf-8", errors="replace")

    meta: dict[str, Any] = {}
    if text.startswith("---"):
        parts = text.split("---", 2)
        if len(parts) >= 3:
            try:
                loaded = yaml.safe_load(parts[1])
                if isinstance(loaded, dict):
                    meta = loaded
            except yaml.YAMLError:
                meta = {}

    name = str(meta.get("name") or fallback_name).strip() or fallback_name
    description = meta.get("description") or ""
    if isinstance(description, (list, dict)):
        description = yaml.safe_dump(description, allow_unicode=True, sort_keys=False).strip()
    else:
        description = str(description).strip()
    return name, description


def ensure_default_agents() -> None:
    defaults = default_agent_skill_paths()
    with connect() as conn:
        for name, path in defaults:
            existing = conn.execute("SELECT id, skills_path FROM agents WHERE name = ?", (name,)).fetchone()
            existing_path = conn.execute("SELECT id, name FROM agents WHERE skills_path = ?", (path,)).fetchone()
            if existing is None:
                if existing_path is None:
                    conn.execute(
                        "INSERT INTO agents(name, skills_path) VALUES (?, ?)",
                        (name, path),
                    )
                continue
            # 仅迁移 Docker 挂载约定的旧路径，避免覆盖用户自定义路径
            old = existing["skills_path"]
            if (
                old != path
                and old.startswith("/host-home/")
                and (existing_path is None or existing_path["id"] == existing["id"])
            ):
                conn.execute(
                    "UPDATE agents SET skills_path = ? WHERE id = ?",
                    (path, existing["id"]),
                )


def sync_agent(agent_id: int) -> dict[str, Any]:
    now = utc_now()
    errors: list[str] = []
    with connect() as conn:
        agent = conn.execute("SELECT * FROM agents WHERE id = ?", (agent_id,)).fetchone()
        if not agent:
            raise HTTPException(status_code=404, detail="Agent 不存在")

        root = Path(agent["skills_path"])
        if not root.exists() or not root.is_dir():
            raise HTTPException(status_code=400, detail=f"skills 路径不存在或不是目录: {root}")

        disabled_root = disabled_root_for_skills_root(root)
        _migrate_legacy_inactive_rows_to_disabled(
            conn,
            agent_id=agent_id,
            root=root,
            disabled_root=disabled_root,
            errors=errors,
        )
        active_scanned, active_seen = _scan_root(
            conn,
            agent_id=agent_id,
            root=root,
            status="active",
            now=now,
            errors=errors,
        )
        inactive_scanned, inactive_seen = _scan_root(
            conn,
            agent_id=agent_id,
            root=disabled_root,
            status="inactive",
            now=now,
            errors=errors,
        )
        scanned = active_scanned + inactive_scanned
        seen_paths = active_seen | inactive_seen

        indexed_rows = conn.execute(
            "SELECT id, path FROM skills WHERE agent_id = ? AND status IN ('active', 'inactive')",
            (agent_id,),
        ).fetchall()
        removed = 0
        for row in indexed_rows:
            if row["path"] not in seen_paths:
                removed += 1
                conn.execute("DELETE FROM skills WHERE id = ?", (row["id"],))

        conn.execute("UPDATE agents SET last_synced_at = ? WHERE id = ?", (now, agent_id))
        active = conn.execute(
            "SELECT COUNT(*) AS c FROM skills WHERE agent_id = ? AND status = 'active'",
            (agent_id,),
        ).fetchone()["c"]
        inactive = conn.execute(
            "SELECT COUNT(*) AS c FROM skills WHERE agent_id = ? AND status = 'inactive'",
            (agent_id,),
        ).fetchone()["c"]

    return {"agent_id": agent_id, "scanned": scanned, "active": active, "inactive": inactive, "removed": removed, "errors": errors}


def delete_skill_permanently(skill_id: int) -> dict[str, Any]:
    with connect() as conn:
        skill = conn.execute(
            """
            SELECT s.*, a.name AS agent_name
            FROM skills s JOIN agents a ON a.id = s.agent_id
            WHERE s.id = ?
            """,
            (skill_id,),
        ).fetchone()
        if not skill:
            raise HTTPException(status_code=404, detail="Skill 不存在")

        original = Path(skill["path"])
        if original.exists():
            if not original.is_dir():
                raise HTTPException(status_code=400, detail=f"目标路径存在但不是目录，拒绝删除: {original}")
            shutil.rmtree(original)

        conn.execute("DELETE FROM skills WHERE id = ?", (skill_id,))

    return {"skill_id": skill_id, "original_path": str(original), "removed": True}


def set_skill_status(skill_id: int, status: str) -> dict[str, Any]:
    if status not in {"active", "inactive"}:
        raise HTTPException(status_code=400, detail="状态只能设置为 active 或 inactive")

    with connect() as conn:
        skill = conn.execute(
            """
            SELECT s.*, a.skills_path
            FROM skills s JOIN agents a ON a.id = s.agent_id
            WHERE s.id = ?
            """,
            (skill_id,),
        ).fetchone()
        if not skill:
            raise HTTPException(status_code=404, detail="Skill 不存在")

        active_root = Path(skill["skills_path"])
        disabled_root = disabled_root_for_skills_root(active_root)
        current_path = Path(skill["path"])
        target_root = active_root if status == "active" else disabled_root
        target_path = target_root / current_path.name

        if current_path.resolve() != target_path.resolve():
            duplicate = conn.execute(
                "SELECT id FROM skills WHERE agent_id = ? AND path = ? AND id != ?",
                (skill["agent_id"], to_storage_path(target_path), skill_id),
            ).fetchone()
            if duplicate:
                raise HTTPException(status_code=409, detail=f"目标路径已被其他记录占用: {target_path}")
            new_path = _move_skill_dir(current_path, target_path)
        else:
            if not current_path.is_dir() or not (current_path / "SKILL.md").is_file():
                raise HTTPException(status_code=400, detail=f"源目录或 SKILL.md 不存在: {current_path}")
            new_path = Path(to_storage_path(current_path))

        now = utc_now()
        stored = to_storage_path(new_path)
        conn.execute(
            "UPDATE skills SET status = ?, path = ?, last_scanned_at = ? WHERE id = ?",
            (status, stored, now, skill_id),
        )
        row = conn.execute("SELECT * FROM skills WHERE id = ?", (skill_id,)).fetchone()
        return dict(row)


def enable_skill_for_agent(source_skill_id: int, target_agent_id: int) -> dict[str, Any]:
    with connect() as conn:
        source = conn.execute("SELECT * FROM skills WHERE id = ?", (source_skill_id,)).fetchone()
        if not source:
            raise HTTPException(status_code=404, detail="源 Skill 不存在")
        target_agent = conn.execute("SELECT * FROM agents WHERE id = ?", (target_agent_id,)).fetchone()
        if not target_agent:
            raise HTTPException(status_code=404, detail="目标 Agent 不存在")
        existing = conn.execute(
            "SELECT * FROM skills WHERE agent_id = ? AND name = ? AND status IN ('active', 'inactive')",
            (target_agent_id, source["name"]),
        ).fetchone()
        if existing:
            return set_skill_status(existing["id"], "active")

        source_path = Path(source["path"])
        if not source_path.is_dir() or not (source_path / "SKILL.md").is_file():
            raise HTTPException(status_code=400, detail="源 Skill 目录或 SKILL.md 不存在，无法复制")

        target_root = Path(target_agent["skills_path"])
        if not target_root.is_dir():
            raise HTTPException(status_code=400, detail=f"目标 Agent skills 路径不存在: {target_root}")
        target_path = target_root / source_path.name
        if target_path.exists():
            suffix = 1
            while (target_root / f"{source_path.name}-{suffix}").exists():
                suffix += 1
            target_path = target_root / f"{source_path.name}-{suffix}"
        shutil.copytree(source_path, target_path)

    sync_agent(target_agent_id)
    with connect() as conn:
        row = conn.execute(
            "SELECT * FROM skills WHERE agent_id = ? AND path = ?",
            (target_agent_id, to_storage_path(target_path)),
        ).fetchone()
        if row:
            conn.execute("UPDATE skills SET status = 'active' WHERE id = ?", (row["id"],))
            row = conn.execute("SELECT * FROM skills WHERE id = ?", (row["id"],)).fetchone()
            return dict(row)

    raise HTTPException(status_code=500, detail="复制后未能索引目标 Skill")
