"""Application service layer used by both the API and the desktop GUI."""

from __future__ import annotations

from collections import defaultdict
from typing import Any

from .db import connect, init_db
from .llm import (
    analyze_agent,
    analyze_skill,
    get_analyze_job,
    public_llm_config,
    start_analyze_agent_job,
    update_llm_env_config,
)
from .paths import normalize_input_path
from .scanner import (
    delete_skill_permanently,
    enable_skill_for_agent,
    ensure_default_agents,
    set_skill_status,
    sync_agent,
)


def _is_system_path(path: str) -> bool:
    from .paths import is_system_skill_path_str

    return is_system_skill_path_str(path)


def bootstrap() -> None:
    init_db()
    ensure_default_agents()


def list_agents() -> list[dict[str, Any]]:
    with connect() as conn:
        rows = conn.execute(
            """
            SELECT a.*, COUNT(CASE WHEN s.status = 'active' THEN 1 END) AS skill_count
            FROM agents a
            LEFT JOIN skills s ON s.agent_id = a.id
            GROUP BY a.id
            ORDER BY a.name COLLATE NOCASE
            """
        ).fetchall()
        result = []
        for row in rows:
            item = dict(row)
            # recount excluding system skills
            with connect() as c2:
                count = c2.execute(
                    "SELECT path FROM skills WHERE agent_id = ? AND status = 'active'",
                    (item["id"],),
                ).fetchall()
            item["skill_count"] = sum(1 for r in count if not _is_system_path(r["path"]))
            result.append(item)
        return result


def create_agent(name: str, skills_path: str) -> dict[str, Any]:
    name = name.strip()
    if not name:
        raise ValueError("Agent 名称不能为空")
    path = normalize_input_path(skills_path)
    with connect() as conn:
        try:
            cur = conn.execute(
                "INSERT INTO agents(name, skills_path) VALUES (?, ?)",
                (name, path),
            )
        except Exception as exc:
            raise ValueError(f"Agent 名称或路径已存在: {exc}") from exc
        row = conn.execute(
            "SELECT a.*, 0 AS skill_count FROM agents a WHERE id = ?",
            (cur.lastrowid,),
        ).fetchone()
        return dict(row)


def remove_agent(agent_id: int) -> None:
    with connect() as conn:
        cur = conn.execute("DELETE FROM agents WHERE id = ?", (agent_id,))
        if cur.rowcount == 0:
            raise ValueError("Agent 不存在")


def list_skills(status: str = "all", agent_id: int | None = None) -> list[dict[str, Any]]:
    with connect() as conn:
        if agent_id is None:
            if status == "all":
                rows = conn.execute(
                    """
                    SELECT s.*, a.name AS agent_name
                    FROM skills s JOIN agents a ON a.id = s.agent_id
                    WHERE s.status IN ('active', 'inactive')
                    ORDER BY s.name COLLATE NOCASE, a.name COLLATE NOCASE
                    """
                ).fetchall()
            else:
                rows = conn.execute(
                    """
                    SELECT s.*, a.name AS agent_name
                    FROM skills s JOIN agents a ON a.id = s.agent_id
                    WHERE s.status = ?
                    ORDER BY s.name COLLATE NOCASE, a.name COLLATE NOCASE
                    """,
                    (status,),
                ).fetchall()
        else:
            if status == "all":
                rows = conn.execute(
                    """
                    SELECT s.*, a.name AS agent_name
                    FROM skills s JOIN agents a ON a.id = s.agent_id
                    WHERE s.agent_id = ? AND s.status IN ('active', 'inactive')
                    ORDER BY s.name COLLATE NOCASE
                    """,
                    (agent_id,),
                ).fetchall()
            else:
                rows = conn.execute(
                    """
                    SELECT s.*, a.name AS agent_name
                    FROM skills s JOIN agents a ON a.id = s.agent_id
                    WHERE s.agent_id = ? AND s.status = ?
                    ORDER BY s.name COLLATE NOCASE
                    """,
                    (agent_id, status),
                ).fetchall()
    return [dict(row) for row in rows if not _is_system_path(row["path"])]


def group_skills(skills: list[dict[str, Any]]) -> list[dict[str, Any]]:
    buckets: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for skill in skills:
        key = (skill.get("name") or "").strip().lower() or str(skill["id"])
        buckets[key].append(skill)

    groups: list[dict[str, Any]] = []
    for key, items in buckets.items():
        sorted_items = sorted(
            items,
            key=lambda s: (0 if s.get("status") == "active" else 1, (s.get("agent_name") or "").lower()),
        )
        summary = next((s.get("function_summary_zh") for s in sorted_items if s.get("function_summary_zh")), None)
        category = next((s.get("function_category") for s in sorted_items if s.get("function_category")), None) or "未分类"
        groups.append(
            {
                "key": key,
                "name": sorted_items[0].get("name") or key,
                "items": sorted_items,
                "summary": summary,
                "category": category,
            }
        )
    groups.sort(key=lambda g: (g["category"], g["name"].lower()))
    return groups


def sync_all_agents() -> dict[str, Any]:
    agents = list_agents()
    scanned = active = inactive = removed = 0
    errors: list[str] = []
    for agent in agents:
        try:
            result = sync_agent(int(agent["id"]))
            scanned += result.get("scanned", 0)
            active += result.get("active", 0)
            inactive += result.get("inactive", 0)
            removed += result.get("removed", 0)
            errors.extend(result.get("errors") or [])
        except Exception as exc:
            errors.append(f"{agent.get('name')}: {exc}")
    return {
        "agents": len(agents),
        "scanned": scanned,
        "active": active,
        "inactive": inactive,
        "removed": removed,
        "errors": errors,
    }


def analyze_all_agents(refresh: bool = False) -> dict[str, Any]:
    agents = list_agents()
    requested = analyzed = failed = 0
    errors: list[str] = []
    for agent in agents:
        try:
            result = analyze_agent(int(agent["id"]), refresh=refresh)
            requested += result.get("requested", 0)
            analyzed += result.get("analyzed", 0)
            failed += len(result.get("errors") or [])
            errors.extend(result.get("errors") or [])
        except Exception as exc:
            errors.append(f"{agent.get('name')}: {exc}")
            failed += 1
    return {
        "agents": len(agents),
        "requested": requested,
        "analyzed": analyzed,
        "failed": failed,
        "errors": errors,
    }


def get_llm_config(include_secret: bool = True) -> dict[str, Any]:
    return public_llm_config(include_secret=include_secret)


def save_llm_config(payload: dict[str, Any]) -> dict[str, Any]:
    return update_llm_env_config(payload)


# Re-export core ops for GUI
__all__ = [
    "bootstrap",
    "list_agents",
    "create_agent",
    "remove_agent",
    "list_skills",
    "group_skills",
    "sync_agent",
    "sync_all_agents",
    "set_skill_status",
    "delete_skill_permanently",
    "enable_skill_for_agent",
    "analyze_skill",
    "analyze_agent",
    "analyze_all_agents",
    "start_analyze_agent_job",
    "get_analyze_job",
    "get_llm_config",
    "save_llm_config",
]
