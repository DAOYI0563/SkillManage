from __future__ import annotations

from pydantic import BaseModel, Field


class AgentCreate(BaseModel):
    name: str = Field(min_length=1, max_length=80)
    skills_path: str = Field(min_length=1)


class AgentOut(BaseModel):
    id: int
    name: str
    skills_path: str
    created_at: str
    last_synced_at: str | None = None
    skill_count: int = 0


class SkillOut(BaseModel):
    id: int
    agent_id: int
    agent_name: str | None = None
    name: str
    description: str = ""
    path: str
    status: str
    updated_at: str | None = None
    last_scanned_at: str
    function_summary_zh: str | None = None
    function_summary_en: str | None = None
    function_category: str | None = None
    function_tags: str | None = None
    analyzed_at: str | None = None


class SyncResult(BaseModel):
    agent_id: int
    scanned: int
    active: int
    inactive: int
    removed: int = 0
    errors: list[str] = []


class DeleteResult(BaseModel):
    skill_id: int
    original_path: str
    removed: bool = True


class SkillStatusUpdate(BaseModel):
    status: str


class SkillEnableRequest(BaseModel):
    source_skill_id: int
    target_agent_id: int


class LlmConfigOut(BaseModel):
    configured: bool
    base_url: str
    model: str
    concurrency: int
    timeout: float = 60
    api_key: str | None = None


class LlmConfigUpdate(BaseModel):
    base_url: str
    api_key: str
    model: str
    timeout: float = 60
    concurrency: int = 5


class AnalyzeAgentResult(BaseModel):
    agent_id: int
    requested: int
    analyzed: int
    errors: list[str] = []


class AnalyzeJobOut(BaseModel):
    id: str
    agent_id: int
    refresh: bool
    status: str
    total: int
    completed: int
    succeeded: int
    failed: int
    errors: list[str] = []
    concurrency: int
    created_at: str
    updated_at: str
    started_at: str | None = None
    finished_at: str | None = None
