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

export type SkillDocumentName = 'SKILL.md' | 'README.md'

export type SkillDocument = {
  filename: SkillDocumentName
  content: string
  size_bytes: number
}

export type Preset = {
  id: number
  name: string
  skill_keys: string[]
  created_at: string
  updated_at: string
}

export type PresetPayload = {
  name: string
  skill_keys: string[]
}

export type PresetApplyMode = 'activate' | 'deactivate'
export type PresetActionKind = 'copy' | 'enable' | 'disable' | 'skip' | 'unavailable' | 'failed'

export type PresetApplyRequest = {
  preset_id: number
  target_agent_ids: number[]
  mode: PresetApplyMode
}

export type PresetAction = {
  agent_id: number
  agent_name: string
  skill_key: string
  action: PresetActionKind
  skill_id: number | null
  source_skill_id: number | null
  reason: string | null
}

export type PresetApplyPreview = {
  preset_id: number
  mode: PresetApplyMode
  target_count: number
  member_count: number
  to_enable: number
  to_disable: number
  to_copy: number
  skipped: number
  unavailable: number
  actions: PresetAction[]
  warnings: string[]
}

export type PresetApplyResult = {
  preset_id: number
  mode: PresetApplyMode
  added: number
  enabled: number
  disabled: number
  skipped: number
  unavailable: number
  failed: number
  actions: PresetAction[]
  warnings: string[]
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

export type WebDavConfig = {
  configured: boolean
  endpoint: string
  username: string
}

export type WebDavConfigUpdate = {
  endpoint: string
  username: string
  password?: string | null
}

export type WebDavConnectionResult = {
  endpoint: string
  workspace_ready: boolean
}

export type ThemePreference = 'system' | 'light' | 'dark'

export type ThemeConfig = {
  theme: ThemePreference
}

export type ThemeConfigUpdate = {
  theme: ThemePreference
}

export type CloudSyncKey = {
  agent_name: string
  directory_name: string
}

export type CloudSyncEntryState = 'present' | 'deleted'
export type CloudSyncSkillStatus = 'active' | 'inactive'

export type CloudSyncEntry = {
  agent_name: string
  directory_name: string
  state: CloudSyncEntryState
  content_hash: string | null
  status: CloudSyncSkillStatus | null
  changed_at: string
  deleted_at: string | null
}

export type CloudSyncOperationKind = 'upload' | 'download' | 'delete' | 'skip'
export type CloudSyncOperationSource = 'local' | 'cloud' | 'none'

export type CloudSyncOperation = {
  key: CloudSyncKey
  kind: CloudSyncOperationKind
  source: CloudSyncOperationSource
  local: CloudSyncEntry | null
  remote: CloudSyncEntry | null
  reason: string | null
  target_directory_name: string | null
}

export type CloudSyncConflictDecision = 'keep_local' | 'use_cloud' | 'keep_both'

export type CloudSyncConflict = {
  key: CloudSyncKey
  local: CloudSyncEntry | null
  remote: CloudSyncEntry | null
  choices: CloudSyncConflictDecision[]
}

export type CloudSyncConflictResolution = {
  key: CloudSyncKey
  decision: CloudSyncConflictDecision
}

export type CloudSyncPreview = {
  id: string
  created_at: string
  expires_at: string
  operations: CloudSyncOperation[]
  conflicts: CloudSyncConflict[]
  warnings: string[]
}

export type CloudSyncResult = {
  uploaded: number
  downloaded: number
  deleted: number
  skipped: number
  conflicts_resolved: number
  warnings: string[]
  partial_failure: boolean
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

type CommandErrorPayload = { code?: unknown; message?: unknown } | string

export class TauriCommandError extends Error {
  constructor(public readonly code: string, message: string) {
    super(message)
    this.name = 'TauriCommandError'
  }
}

async function command<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(name, args)
  } catch (error) {
    const value = error as CommandErrorPayload
    if (typeof value === 'string') throw new TauriCommandError('internal_error', value)
    const code = typeof value?.code === 'string' ? value.code : 'internal_error'
    const message = typeof value?.message === 'string' ? value.message : '操作失败'
    throw new TauriCommandError(code, message)
  }
}

export const api = {
  llmConfig: (includeSecret = false) => command<LlmConfig>('get_llm_config', { includeSecret }),
  updateLlmConfig: (payload: LlmConfigUpdate) => command<LlmConfig>('update_llm_config', { payload }),
  webdavConfig: () => command<WebDavConfig>('get_webdav_config'),
  testWebDavConnection: (payload: WebDavConfigUpdate) => command<WebDavConnectionResult>('test_webdav_connection', { payload }),
  updateWebDavConfig: (payload: WebDavConfigUpdate) => command<WebDavConfig>('update_webdav_config', { payload }),
  clearWebDavConfig: () => command<void>('clear_webdav_config'),
  theme: () => command<ThemeConfig>('get_theme'),
  setTheme: (payload: ThemeConfigUpdate) => command<ThemeConfig>('set_theme', { payload }),
  previewCloudSync: () => command<CloudSyncPreview>('preview_cloud_sync'),
  applyCloudSync: (previewId: string, resolutions: CloudSyncConflictResolution[]) => command<CloudSyncResult>('apply_cloud_sync', { previewId, resolutions }),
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
  listPresets: () => command<Preset[]>('list_presets'),
  createPreset: (payload: PresetPayload) => command<Preset>('create_preset', { payload }),
  updatePreset: (id: number, payload: PresetPayload) => command<Preset>('update_preset', { presetId: id, payload }),
  deletePreset: (id: number) => command<void>('delete_preset', { presetId: id }),
  previewPresetApply: (request: PresetApplyRequest) => command<PresetApplyPreview>('preview_preset_apply', { request }),
  applyPreset: (request: PresetApplyRequest) => command<PresetApplyResult>('apply_preset', { request }),
  getSkillDocument: (id: number, filename: SkillDocumentName) => command<SkillDocument>('get_skill_document', { skillId: id, filename }),
  openPath: (path: string) => command<void>('open_path', { path })
}
