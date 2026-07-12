import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type Agent = {
  id: number
  name: string
  skills_path: string
  created_at: string
  last_synced_at: string | null
  skill_count: number
  availability: 'online' | 'offline'
}

export type Skill = {
  id: number
  agent_id: number
  agent_name: string | null
  name: string
  description: string
  path: string
  status: 'active' | 'inactive'
  updated_at: string | null
  last_scanned_at: string
  function_summary_zh: string | null
  function_summary_en: string | null
  function_category: string | null
  function_tags: string | null
  analyzed_at: string | null
}

export type LlmConfig = {
  configured: boolean
  base_url: string
  model: string
  concurrency: number
  timeout: number
  api_key?: string | null
}

export type LlmConfigUpdate = {
  base_url: string
  api_key: string
  model: string
  timeout: number
  concurrency: number
}

export type AnalyzeAgentResult = {
  agent_id: number
  requested: number
  analyzed: number
  errors: string[]
}

export type AnalyzeJob = {
  id: string
  agent_id: number
  refresh: boolean
  status: 'queued' | 'running' | 'cancelling' | 'cancelled' | 'completed' | 'completed_with_errors' | string
  total: number
  completed: number
  succeeded: number
  failed: number
  errors: string[]
  concurrency: number
  created_at: string
  updated_at: string
  started_at: string | null
  finished_at: string | null
}

export type SyncResult = {
  agent_id: number
  scanned: number
  active: number
  inactive: number
  removed: number
  offline: boolean
  errors: string[]
}

type CommandError = { code?: string; message?: string } | string

async function command<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(name, args)
  } catch (error) {
    const value = error as CommandError
    if (typeof value === 'string') throw new Error(value)
    throw new Error(value?.message || JSON.stringify(value))
  }
}

export const api = {
  llmConfig: (includeSecret = false) => command<LlmConfig>('get_llm_config', { includeSecret }),
  updateLlmConfig: (payload: LlmConfigUpdate) => command<LlmConfig>('update_llm_config', { payload }),
  agents: () => command<Agent[]>('list_agents'),
  addAgent: (payload: { name: string; skills_path: string }) => command<Agent>('create_agent', { name: payload.name, skillsPath: payload.skills_path }),
  deleteAgent: (id: number) => command<void>('delete_agent', { agentId: id }),
  updateAgentPath: (id: number, skillsPath: string) => command<Agent>('update_agent_path', { agentId: id, skillsPath }),
  syncAgent: (id: number) => command<SyncResult>('sync_agent', { agentId: id }),
  analyzeAgent: (id: number, refresh = false) => command<AnalyzeAgentResult>('analyze_agent', { agentId: id, refresh }),
  startAnalyzeAgentJob: (id: number, refresh = false) => command<AnalyzeJob>('start_analyze_agent_job', { agentId: id, refresh }),
  analyzeJob: (id: string) => command<AnalyzeJob>('get_analyze_job', { jobId: id }),
  cancelAnalyzeJob: (id: string) => command<AnalyzeJob>('cancel_analyze_job', { jobId: id }),
  onAnalyzeProgress: (handler: (job: AnalyzeJob) => void): Promise<UnlistenFn> => listen<AnalyzeJob>('analysis-progress', event => handler(event.payload)),
  allSkills: (status = 'all') => command<Skill[]>('list_skills', { status, agentId: null }),
  skills: (agentId: number, status = 'active') => command<Skill[]>('list_skills', { status, agentId }),
  analyzeSkill: (id: number) => command<Skill>('analyze_skill', { skillId: id }),
  setSkillStatus: (id: number, status: 'active' | 'inactive') => command<Skill>('set_skill_status', { skillId: id, status }),
  enableSkillForAgent: (source_skill_id: number, target_agent_id: number) => command<Skill>('enable_skill_for_agent', { sourceSkillId: source_skill_id, targetAgentId: target_agent_id }),
  deleteSkill: (id: number) => command<{ skill_id: number; original_path: string; removed: boolean }>('delete_skill', { skillId: id }),
  openPath: (path: string) => command<void>('open_path', { path })
}
