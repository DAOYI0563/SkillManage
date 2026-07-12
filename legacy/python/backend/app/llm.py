from __future__ import annotations

import json
from concurrent.futures import ThreadPoolExecutor, as_completed
import os
import threading
import uuid
import re
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import httpx
from dotenv import load_dotenv
from fastapi import HTTPException

from .db import connect
from .paths import is_system_skill_path_str


def load_llm_env() -> None:
    """Load .env for local uv runs; Docker Compose also reads the root .env."""
    candidates = [
        Path.cwd() / ".env",
        Path.cwd().parent / ".env",
        Path(__file__).resolve().parents[2] / ".env",
    ]
    for candidate in candidates:
        if candidate.is_file():
            load_dotenv(candidate, override=False)
            return


load_llm_env()

DEFAULT_CATEGORIES = [
    "图像与多媒体生成",
    "文档/PPT/排版",
    "学术论文与研究",
    "代码开发与调试",
    "云服务与基础设施",
    "浏览器与自动化",
    "思维视角与顾问",
    "数据分析与科研工具",
    "Agent/工作流编排",
    "其他",
]


ANALYZE_JOBS: dict[str, dict[str, Any]] = {}
ANALYZE_JOBS_LOCK = threading.Lock()


def _copy_job(job_id: str) -> dict[str, Any]:
    with ANALYZE_JOBS_LOCK:
        job = ANALYZE_JOBS.get(job_id)
        if not job:
            raise HTTPException(status_code=404, detail="AI 分析任务不存在")
        copied = dict(job)
        copied["errors"] = list(job.get("errors", []))
        return copied


def _update_job(job_id: str, **updates: Any) -> None:
    with ANALYZE_JOBS_LOCK:
        job = ANALYZE_JOBS.get(job_id)
        if not job:
            return
        job.update(updates)
        job["updated_at"] = utc_now()


def _append_job_error(job_id: str, message: str) -> None:
    with ANALYZE_JOBS_LOCK:
        job = ANALYZE_JOBS.get(job_id)
        if not job:
            return
        job.setdefault("errors", []).append(message)
        job["updated_at"] = utc_now()



def utc_now() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat()


def _read_positive_int_env(name: str, default: int) -> int:
    raw = os.getenv(name, str(default)).strip()
    try:
        value = int(raw)
    except ValueError:
        return default
    return max(1, value)


def llm_config() -> dict[str, Any]:
    base_url = _effective_llm_value("LLM_BASE_URL").rstrip("/")
    api_key = _effective_llm_value("LLM_API_KEY")
    model = _effective_llm_value("LLM_MODEL")
    timeout = float(_effective_llm_value("LLM_TIMEOUT", "60") or "60")
    concurrency = _read_positive_int_env("LLM_CONCURRENCY", 5)
    try:
        concurrency = max(1, int(_effective_llm_value("LLM_CONCURRENCY", str(concurrency)) or concurrency))
    except ValueError:
        concurrency = 5
    return {
        "configured": bool(base_url and api_key and model),
        "base_url": base_url,
        "model": model,
        "timeout": timeout,
        "concurrency": concurrency,
    }


def public_llm_config(include_secret: bool = False) -> dict[str, Any]:
    cfg = llm_config()
    result = {
        "configured": cfg["configured"],
        "base_url": cfg["base_url"],
        "model": cfg["model"],
        "timeout": cfg["timeout"],
        "concurrency": cfg["concurrency"],
    }
    if include_secret:
        result["api_key"] = _effective_llm_value("LLM_API_KEY")
    return result


def load_skill_context(path: str) -> str:
    skill_md = Path(path) / "SKILL.md"
    if not skill_md.is_file():
        return ""
    text = skill_md.read_text(encoding="utf-8", errors="replace")
    return text[:12000]


def _extract_json(text: str) -> dict[str, Any]:
    text = text.strip()
    try:
        data = json.loads(text)
        if isinstance(data, dict):
            return data
    except json.JSONDecodeError:
        pass

    fenced = re.search(r"```(?:json)?\s*(\{.*?\})\s*```", text, flags=re.S)
    if fenced:
        return json.loads(fenced.group(1))

    start = text.find("{")
    end = text.rfind("}")
    if start >= 0 and end > start:
        return json.loads(text[start : end + 1])
    raise ValueError("LLM 未返回可解析 JSON")


def _limit_chinese_summary(text: str) -> str:
    text = re.sub(r"\s+", " ", text).strip()
    if not text:
        return ""
    match = re.match(r"^(.+?[。！？!?])", text)
    sentence = match.group(1).strip() if match else text
    sentence = sentence[:90].rstrip("，,；;：:、 ")
    if sentence and sentence[-1] not in "。！？!?":
        sentence += "。"
    return sentence


def _clean_result(data: dict[str, Any]) -> dict[str, Any]:
    category = str(data.get("category") or "其他").strip() or "其他"
    if category not in DEFAULT_CATEGORIES:
        # 保留 LLM 判断，但避免过长或注入式文本污染 UI。
        category = category[:40]
    tags = data.get("tags") or []
    if not isinstance(tags, list):
        tags = []
    tags = [str(tag).strip()[:24] for tag in tags if str(tag).strip()][:6]
    return {
        "function_summary_zh": _limit_chinese_summary(str(data.get("summary_zh") or data.get("function_summary_zh") or "").strip()),
        "function_summary_en": str(data.get("summary_en") or data.get("function_summary_en") or "").strip()[:1200],
        "function_category": category,
        "function_tags": json.dumps(tags, ensure_ascii=False),
        "analyzed_at": utc_now(),
    }


def analyze_skill_payload(name: str, description: str, body: str) -> dict[str, Any]:
    cfg = llm_config()
    if not cfg["configured"]:
        raise HTTPException(
            status_code=400,
            detail="LLM 未配置：请设置 LLM_BASE_URL、LLM_API_KEY、LLM_MODEL",
        )

    prompt = f"""
你是一个本地 Agent Skill 管理器的分析服务。请阅读 skill 的元数据和 SKILL.md 内容，完成三件事：
1. 用一句简短的简体中文总结这个 skill 对应的功能，必须只有一句话，建议 20-45 个汉字，不要换行，不要列点。
2. 将核心功能翻译/总结成英文。
3. 按功能归入一个中文分类，并给出 2-6 个中文标签。

分类必须尽量从以下列表选择：{', '.join(DEFAULT_CATEGORIES)}。
如果确实不匹配，可以输出一个短中文分类名。

只返回 JSON，不要 markdown，不要解释。格式：
{{
  "summary_zh": "一句简短的中文功能介绍。",
  "summary_en": "...",
  "category": "...",
  "tags": ["...", "..."]
}}

Skill 名称：{name}
原始 description：{description}
SKILL.md 内容：
{body}
""".strip()

    url = cfg["base_url"]
    if not url.endswith("/chat/completions"):
        url = f"{url}/chat/completions" if url.endswith("/v1") else f"{url}/v1/chat/completions"

    headers = {"Authorization": f"Bearer {_effective_llm_value('LLM_API_KEY')}", "Content-Type": "application/json"}
    payload = {
        "model": cfg["model"],
        "messages": [
            {"role": "system", "content": "You return strict JSON only."},
            {"role": "user", "content": prompt},
        ],
        "temperature": 0.2,
        "response_format": {"type": "json_object"},
    }

    try:
        with httpx.Client(timeout=cfg["timeout"]) as client:
            response = client.post(url, headers=headers, json=payload)
            if response.status_code >= 400 and "response_format" in response.text:
                payload.pop("response_format", None)
                response = client.post(url, headers=headers, json=payload)
            response.raise_for_status()
            body_json = response.json()
    except httpx.HTTPError as exc:
        raise HTTPException(status_code=502, detail=f"LLM 请求失败: {exc}") from exc

    try:
        content = body_json["choices"][0]["message"]["content"]
        return _clean_result(_extract_json(content))
    except Exception as exc:
        raise HTTPException(status_code=502, detail=f"LLM 响应解析失败: {exc}") from exc


def analyze_skill(skill_id: int) -> dict[str, Any]:
    with connect() as conn:
        skill = conn.execute("SELECT * FROM skills WHERE id = ?", (skill_id,)).fetchone()
        if not skill:
            raise HTTPException(status_code=404, detail="Skill 不存在")
        if is_system_skill_path_str(skill["path"]):
            raise HTTPException(status_code=400, detail="系统内置 Skill 不由当前项目分析")

    body = load_skill_context(skill["path"])
    result = analyze_skill_payload(skill["name"], skill["description"], body)

    with connect() as conn:
        conn.execute(
            """
            UPDATE skills SET
              function_summary_zh = ?,
              function_summary_en = ?,
              function_category = ?,
              function_tags = ?,
              analyzed_at = ?
            WHERE id = ?
            """,
            (
                result["function_summary_zh"],
                result["function_summary_en"],
                result["function_category"],
                result["function_tags"],
                result["analyzed_at"],
                skill_id,
            ),
        )
        row = conn.execute("SELECT * FROM skills WHERE id = ?", (skill_id,)).fetchone()
        return dict(row)


def _select_agent_skill_ids(agent_id: int, refresh: bool) -> list[int]:
    with connect() as conn:
        agent = conn.execute("SELECT id FROM agents WHERE id = ?", (agent_id,)).fetchone()
        if not agent:
            raise HTTPException(status_code=404, detail="Agent 不存在")
        rows = conn.execute(
            """
            SELECT id, path, analyzed_at, function_summary_zh, function_category
            FROM skills
            WHERE agent_id = ? AND status = 'active'
            ORDER BY name COLLATE NOCASE
            """,
            (agent_id,),
        ).fetchall()
    skill_ids: list[int] = []
    for row in rows:
        if is_system_skill_path_str(row["path"]):
            continue
        if not refresh and row["analyzed_at"] and row["function_summary_zh"] and row["function_category"]:
            continue
        skill_ids.append(row["id"])
    return skill_ids



def analyze_agent(agent_id: int, refresh: bool = False) -> dict[str, Any]:
    analyzed = 0
    errors: list[str] = []
    skill_ids = _select_agent_skill_ids(agent_id, refresh)
    if skill_ids:
        max_workers = min(llm_config()["concurrency"], len(skill_ids))
        with ThreadPoolExecutor(max_workers=max_workers, thread_name_prefix="skill-llm") as executor:
            futures = {executor.submit(analyze_skill, skill_id): skill_id for skill_id in skill_ids}
            for future in as_completed(futures):
                skill_id = futures[future]
                try:
                    future.result()
                    analyzed += 1
                except Exception as exc:
                    errors.append(f"skill_id={skill_id}: {exc}")

    return {"agent_id": agent_id, "requested": len(skill_ids), "analyzed": analyzed, "errors": errors}


def _run_analyze_agent_job(job_id: str, skill_ids: list[int]) -> None:
    _update_job(job_id, status="running", started_at=utc_now())
    if not skill_ids:
        _update_job(job_id, status="completed", finished_at=utc_now())
        return

    max_workers = min(llm_config()["concurrency"], len(skill_ids))
    _update_job(job_id, concurrency=max_workers)
    with ThreadPoolExecutor(max_workers=max_workers, thread_name_prefix=f"skill-job-{job_id[:8]}") as executor:
        futures = {executor.submit(analyze_skill, skill_id): skill_id for skill_id in skill_ids}
        for future in as_completed(futures):
            skill_id = futures[future]
            try:
                future.result()
                with ANALYZE_JOBS_LOCK:
                    job = ANALYZE_JOBS.get(job_id)
                    if job:
                        job["completed"] += 1
                        job["succeeded"] += 1
                        job["updated_at"] = utc_now()
            except Exception as exc:
                with ANALYZE_JOBS_LOCK:
                    job = ANALYZE_JOBS.get(job_id)
                    if job:
                        job["completed"] += 1
                        job["failed"] += 1
                        job.setdefault("errors", []).append(f"skill_id={skill_id}: {exc}")
                        job["updated_at"] = utc_now()

    final = _copy_job(job_id)
    _update_job(job_id, status="completed" if final["failed"] == 0 else "completed_with_errors", finished_at=utc_now())


def start_analyze_agent_job(agent_id: int, refresh: bool = False) -> dict[str, Any]:
    cfg = llm_config()
    if not cfg["configured"]:
        raise HTTPException(status_code=400, detail="LLM 未配置：请设置 LLM_BASE_URL、LLM_API_KEY、LLM_MODEL")

    skill_ids = _select_agent_skill_ids(agent_id, refresh)
    now = utc_now()
    job_id = str(uuid.uuid4())
    job = {
        "id": job_id,
        "agent_id": agent_id,
        "refresh": refresh,
        "status": "queued",
        "total": len(skill_ids),
        "completed": 0,
        "succeeded": 0,
        "failed": 0,
        "errors": [],
        "concurrency": min(cfg["concurrency"], len(skill_ids)) if skill_ids else cfg["concurrency"],
        "created_at": now,
        "updated_at": now,
        "started_at": None,
        "finished_at": None,
    }
    with ANALYZE_JOBS_LOCK:
        ANALYZE_JOBS[job_id] = job

    thread = threading.Thread(target=_run_analyze_agent_job, args=(job_id, skill_ids), daemon=True)
    thread.start()
    return _copy_job(job_id)


def get_analyze_job(job_id: str) -> dict[str, Any]:
    return _copy_job(job_id)

def _default_llm_env_path() -> Path:
    env = os.getenv("LLM_ENV_PATH")
    if env:
        return Path(env)
    try:
        from .runtime_paths import default_env_path
        return default_env_path()
    except Exception:
        root_env = Path(__file__).resolve().parents[2] / ".env"
        if root_env.parent.is_dir():
            return root_env
        return Path("/config/.env")


LLM_ENV_PATH = _default_llm_env_path()
LLM_ENV_KEYS = ["LLM_BASE_URL", "LLM_API_KEY", "LLM_MODEL", "LLM_TIMEOUT", "LLM_CONCURRENCY"]


def _read_env_file_values() -> dict[str, str]:
    candidates = [LLM_ENV_PATH, Path.cwd() / ".env", Path.cwd().parent / ".env"]
    for candidate in candidates:
        if candidate.is_file():
            values: dict[str, str] = {}
            for line in candidate.read_text(encoding="utf-8", errors="ignore").splitlines():
                stripped = line.strip()
                if not stripped or stripped.startswith("#") or "=" not in stripped:
                    continue
                key, value = stripped.split("=", 1)
                values[key.strip()] = value.strip().strip('"').strip("'")
            return values
    return {}


def _effective_llm_value(key: str, default: str = "") -> str:
    file_values = _read_env_file_values()
    return file_values.get(key, os.getenv(key, default)).strip()


def update_llm_env_config(payload: dict[str, Any]) -> dict[str, Any]:
    current = _read_env_file_values()
    next_values = {
        "LLM_BASE_URL": str(payload.get("base_url", current.get("LLM_BASE_URL", ""))).strip(),
        "LLM_API_KEY": str(payload.get("api_key", current.get("LLM_API_KEY", ""))).strip(),
        "LLM_MODEL": str(payload.get("model", current.get("LLM_MODEL", ""))).strip(),
        "LLM_TIMEOUT": str(payload.get("timeout", current.get("LLM_TIMEOUT", "60"))).strip() or "60",
        "LLM_CONCURRENCY": str(payload.get("concurrency", current.get("LLM_CONCURRENCY", "5"))).strip() or "5",
    }

    target = LLM_ENV_PATH
    target.parent.mkdir(parents=True, exist_ok=True)
    existing_lines = target.read_text(encoding="utf-8", errors="ignore").splitlines() if target.exists() else []
    written = set()
    output: list[str] = []
    for line in existing_lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#") or "=" not in stripped:
            output.append(line)
            continue
        key, _ = stripped.split("=", 1)
        key = key.strip()
        if key in next_values:
            output.append(f"{key}={next_values[key]}")
            written.add(key)
        else:
            output.append(line)
    for key in LLM_ENV_KEYS:
        if key not in written:
            output.append(f"{key}={next_values[key]}")
    target.write_text("\n".join(output).rstrip() + "\n", encoding="utf-8")

    # Keep current process in sync immediately; Docker Compose will also see .env on next recreate.
    for key, value in next_values.items():
        os.environ[key] = value
    return public_llm_config(include_secret=True)
