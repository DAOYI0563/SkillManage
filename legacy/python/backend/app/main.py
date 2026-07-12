from __future__ import annotations

import os
from pathlib import Path

from fastapi import FastAPI, HTTPException, Query
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles

from .db import connect, init_db
from .llm import analyze_agent, analyze_skill, get_analyze_job, public_llm_config, start_analyze_agent_job, update_llm_env_config
from .models import AgentCreate, AgentOut, AnalyzeAgentResult, AnalyzeJobOut, DeleteResult, LlmConfigOut, LlmConfigUpdate, SkillEnableRequest, SkillOut, SkillStatusUpdate, SyncResult
from .paths import normalize_input_path
from .scanner import delete_skill_permanently, enable_skill_for_agent, ensure_default_agents, set_skill_status, sync_agent


def _is_system_skill_sql_clause(column: str = "path") -> str:
    """SQL fragment matching system skills on POSIX and Windows path separators."""
    return (
        f"({column} LIKE '%/.system/%' OR {column} LIKE '%\\.system\\%' "
        f"OR {column} LIKE '%/.system' OR {column} LIKE '%\\.system')"
    )


app = FastAPI(title="SkillManage API", version="0.1.0")

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_credentials=False,
    allow_methods=["*"],
    allow_headers=["*"],
)


@app.on_event("startup")
def startup() -> None:
    init_db()
    ensure_default_agents()


@app.get("/api/health")
def health() -> dict[str, str]:
    return {"status": "ok"}


@app.get("/api/llm/config", response_model=LlmConfigOut)
def get_llm_config(include_secret: bool = False) -> dict:
    return public_llm_config(include_secret=include_secret)


@app.put("/api/llm/config", response_model=LlmConfigOut)
def update_llm_config(payload: LlmConfigUpdate) -> dict:
    return update_llm_env_config(payload.model_dump())


@app.get("/api/agents", response_model=list[AgentOut])
def list_agents() -> list[dict]:
    with connect() as conn:
        rows = conn.execute(
            f"""
            SELECT a.*, COUNT(CASE WHEN s.status = 'active' THEN 1 END) AS skill_count
            FROM agents a
            LEFT JOIN skills s ON s.agent_id = a.id
              AND NOT {_is_system_skill_sql_clause('s.path')}
            GROUP BY a.id
            ORDER BY a.name COLLATE NOCASE
            """
        ).fetchall()
        return [dict(row) for row in rows]


@app.post("/api/agents", response_model=AgentOut, status_code=201)
def create_agent(payload: AgentCreate) -> dict:
    name = payload.name.strip()
    if not name:
        raise HTTPException(status_code=400, detail="Agent 名称不能为空")
    try:
        skills_path = normalize_input_path(payload.skills_path)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc

    with connect() as conn:
        try:
            cur = conn.execute(
                "INSERT INTO agents(name, skills_path) VALUES (?, ?)",
                (name, skills_path),
            )
        except Exception as exc:
            raise HTTPException(status_code=409, detail=f"Agent 名称或路径已存在: {exc}") from exc
        row = conn.execute(
            """
            SELECT a.*, 0 AS skill_count
            FROM agents a WHERE id = ?
            """,
            (cur.lastrowid,),
        ).fetchone()
        return dict(row)


@app.delete("/api/agents/{agent_id}", status_code=204)
def delete_agent(agent_id: int) -> None:
    with connect() as conn:
        cur = conn.execute("DELETE FROM agents WHERE id = ?", (agent_id,))
        if cur.rowcount == 0:
            raise HTTPException(status_code=404, detail="Agent 不存在")


@app.post("/api/agents/{agent_id}/sync", response_model=SyncResult)
def sync(agent_id: int) -> dict:
    return sync_agent(agent_id)


@app.get("/api/skills", response_model=list[SkillOut])
def list_all_skills(
    status: str = Query("all", pattern="^(active|inactive|all)$"),
) -> list[dict]:
    with connect() as conn:
        if status == "all":
            rows = conn.execute(
                f"""
                SELECT s.*, a.name AS agent_name
                FROM skills s JOIN agents a ON a.id = s.agent_id
                WHERE s.status IN ('active', 'inactive')
                  AND NOT {_is_system_skill_sql_clause('s.path')}
                ORDER BY s.name COLLATE NOCASE, a.name COLLATE NOCASE
                """
            ).fetchall()
        else:
            rows = conn.execute(
                f"""
                SELECT s.*, a.name AS agent_name
                FROM skills s JOIN agents a ON a.id = s.agent_id
                WHERE s.status = ?
                  AND NOT {_is_system_skill_sql_clause('s.path')}
                ORDER BY s.name COLLATE NOCASE, a.name COLLATE NOCASE
                """,
                (status,),
            ).fetchall()
        return [dict(row) for row in rows]


@app.get("/api/agents/{agent_id}/skills", response_model=list[SkillOut])
def list_skills(
    agent_id: int,
    status: str = Query("active", pattern="^(active|inactive|all)$"),
) -> list[dict]:
    with connect() as conn:
        agent = conn.execute("SELECT id FROM agents WHERE id = ?", (agent_id,)).fetchone()
        if not agent:
            raise HTTPException(status_code=404, detail="Agent 不存在")
        if status == "all":
            rows = conn.execute(
                f"""
                SELECT * FROM skills
                WHERE agent_id = ? AND status IN ('active', 'inactive')
                  AND NOT {_is_system_skill_sql_clause('path')}
                ORDER BY name COLLATE NOCASE
                """,
                (agent_id,),
            ).fetchall()
        else:
            rows = conn.execute(
                f"""
                SELECT * FROM skills
                WHERE agent_id = ? AND status = ?
                  AND NOT {_is_system_skill_sql_clause('path')}
                ORDER BY name COLLATE NOCASE
                """,
                (agent_id, status),
            ).fetchall()
        return [dict(row) for row in rows]


@app.patch("/api/skills/{skill_id}/status", response_model=SkillOut)
def update_skill_status(skill_id: int, payload: SkillStatusUpdate) -> dict:
    return set_skill_status(skill_id, payload.status)


@app.post("/api/skills/enable-for-agent", response_model=SkillOut)
def enable_skill_for_agent_route(payload: SkillEnableRequest) -> dict:
    return enable_skill_for_agent(payload.source_skill_id, payload.target_agent_id)


@app.delete("/api/skills/{skill_id}", response_model=DeleteResult)
def delete_skill(skill_id: int) -> dict:
    return delete_skill_permanently(skill_id)


@app.post("/api/skills/{skill_id}/analyze", response_model=SkillOut)
def analyze_one_skill(skill_id: int) -> dict:
    return analyze_skill(skill_id)


@app.post("/api/agents/{agent_id}/analyze", response_model=AnalyzeAgentResult)
def analyze_agent_skills(agent_id: int, refresh: bool = False) -> dict:
    return analyze_agent(agent_id, refresh=refresh)


@app.post("/api/agents/{agent_id}/analyze-jobs", response_model=AnalyzeJobOut)
def start_analyze_agent_job_route(agent_id: int, refresh: bool = False) -> dict:
    return start_analyze_agent_job(agent_id, refresh=refresh)


@app.get("/api/analyze-jobs/{job_id}", response_model=AnalyzeJobOut)
def get_analyze_job_route(job_id: str) -> dict:
    return get_analyze_job(job_id)


def _frontend_dist_dir() -> Path | None:
    try:
        from .runtime_paths import frontend_dist_dir
        found = frontend_dist_dir()
        if found is not None:
            return found
    except Exception:
        pass
    env = os.getenv("FRONTEND_DIST")
    candidates = []
    if env:
        candidates.append(Path(env))
    repo_root = Path(__file__).resolve().parents[2]
    candidates.extend(
        [
            repo_root / "frontend" / "dist",
            Path.cwd() / "frontend" / "dist",
            Path.cwd().parent / "frontend" / "dist",
        ]
    )
    for candidate in candidates:
        if (candidate / "index.html").is_file():
            return candidate
    return None


def _mount_frontend() -> None:
    dist = _frontend_dist_dir()
    if dist is None:
        return
    assets_dir = dist / "assets"
    if assets_dir.is_dir():
        app.mount("/assets", StaticFiles(directory=str(assets_dir)), name="assets")

    @app.get("/")
    def spa_index() -> FileResponse:
        return FileResponse(dist / "index.html")

    @app.get("/{full_path:path}")
    def spa_fallback(full_path: str) -> FileResponse:
        if full_path.startswith("api/"):
            raise HTTPException(status_code=404, detail="Not Found")
        candidate = dist / full_path
        if candidate.is_file():
            return FileResponse(candidate)
        return FileResponse(dist / "index.html")


_mount_frontend()
