import React, { FormEvent, useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import {
  CheckSquare2,
  ChevronRight,
  Cloud,
  LayoutGrid,
  Power,
  PowerOff,
  RefreshCw,
  RotateCcw,
  ScanLine,
  Search,
  Settings,
  Sparkles,
  Trash2,
  X
} from 'lucide-react'
import {
  type Agent,
  type AnalyzeJob,
  type CloudSyncConflictResolution,
  type CloudSyncPreview,
  type CloudSyncResult,
  type LlmConfig,
  type LlmConfigUpdate,
  type Preset,
  type PresetApplyMode,
  type PresetApplyPreview,
  type PresetApplyResult,
  type PresetPayload,
  type Skill,
  type SkillDocumentName,
  type ThemePreference,
  type WebDavConfig,
  type WebDavConfigUpdate,
  type WebDavConnectionResult,
  api
} from './api'
import { CloudSyncDialog } from './components/CloudSyncDialog'
import { PresetPanel } from './components/PresetPanel'
import { SkillCard } from './components/SkillCard'
import { SkillDetailDialog } from './components/SkillDetailDialog'
import { SystemSettingsDialog } from './components/SystemSettingsDialog'
import { TagFilter } from './components/TagFilter'
import { agentIcon, groupMatchesTag, groupSkills, summarizeUniqueSkills, type SkillGroup } from './skill-groups'
import './styles.css'

function App() {
  const [agents, setAgents] = useState<Agent[]>([])
  const [skills, setSkills] = useState<Skill[]>([])
  const [llmConfig, setLlmConfig] = useState<LlmConfig | null>(null)
  const [webdavConfig, setWebdavConfig] = useState<WebDavConfig | null>(null)
  const [theme, setTheme] = useState<ThemePreference>('system')
  const [searchQuery, setSearchQuery] = useState('')
  const [categoryFilter, setCategoryFilter] = useState('all')
  const [tagFilters, setTagFilters] = useState<Set<string>>(new Set())
  const [selectedAgentId, setSelectedAgentId] = useState<number | null>(null)
  const [selectedKeys, setSelectedKeys] = useState<Set<string>>(new Set())
  const [loading, setLoading] = useState(false)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState<string>('')
  const [error, setError] = useState<string>('')
  const [llmForm, setLlmForm] = useState<LlmConfigUpdate>({ base_url: '', api_key: '', model: '', timeout: 60, concurrency: 5 })
  const [analysisJob, setAnalysisJob] = useState<AnalyzeJob | null>(null)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [cloudSyncOpen, setCloudSyncOpen] = useState(false)
  const [cloudSyncPreview, setCloudSyncPreview] = useState<CloudSyncPreview | null>(null)
  const [detailGroupKey, setDetailGroupKey] = useState<string | null>(null)
  const [presets, setPresets] = useState<Preset[]>([])
  const [selectedPresetId, setSelectedPresetId] = useState<number | null>(null)
  const cloudSyncTriggerRef = useRef<HTMLButtonElement>(null)

  const selectedAgent = useMemo(
    () => agents.find((agent) => agent.id === selectedAgentId) ?? null,
    [agents, selectedAgentId]
  )
  const filteredSkills = useMemo(
    () => selectedAgentId === null ? skills : skills.filter((skill) => skill.agent_id === selectedAgentId),
    [skills, selectedAgentId]
  )
  const allSkillGroups = useMemo(() => groupSkills(skills), [skills])
  const skillGroups = useMemo(
    () => selectedAgentId === null ? allSkillGroups : groupSkills(filteredSkills),
    [allSkillGroups, filteredSkills, selectedAgentId]
  )
  const detailGroup = useMemo(
    () => detailGroupKey === null ? null : allSkillGroups.find((group) => group.key === detailGroupKey) ?? null,
    [allSkillGroups, detailGroupKey]
  )
  const categories = useMemo(
    () => Array.from(new Set(skillGroups.map((group) => group.category))).sort(),
    [skillGroups]
  )
  const availableTags = useMemo(
    () => Array.from(new Set(skillGroups.flatMap((group) => group.tags))).sort((a, b) => a.localeCompare(b)),
    [skillGroups]
  )
  const visibleGroups = useMemo(() => {
    const query = searchQuery.trim().toLowerCase()
    return skillGroups.filter((group) => {
      if (categoryFilter !== 'all' && group.category !== categoryFilter) return false
      if (tagFilters.size > 0 && !Array.from(tagFilters).some((tag) => groupMatchesTag(group, tag))) return false
      if (!query) return true
      const haystack = [
        group.name,
        group.summary ?? '',
        group.category,
        ...group.items.flatMap((item) => [item.agent_name ?? '', item.function_category ?? '', item.function_tags ?? ''])
      ].join(' ').toLowerCase()
      return haystack.includes(query)
    })
  }, [skillGroups, searchQuery, categoryFilter, tagFilters])
  const visibleGroupedByCategory = useMemo(() => {
    return visibleGroups.reduce<Record<string, SkillGroup[]>>((acc, group) => {
      acc[group.category] = acc[group.category] || []
      acc[group.category].push(group)
      return acc
    }, {})
  }, [visibleGroups])
  const selectedGroups = useMemo(
    () => skillGroups.filter((group) => selectedKeys.has(group.key)),
    [skillGroups, selectedKeys]
  )
  const activeSkillCountByAgent = useMemo(() => {
    const counts = new Map<number, number>()
    for (const skill of skills) {
      if (skill.status !== 'active') continue
      counts.set(skill.agent_id, (counts.get(skill.agent_id) ?? 0) + 1)
    }
    return counts
  }, [skills])
  const allVisibleSelected = visibleGroups.length > 0 && visibleGroups.every((group) => selectedKeys.has(group.key))

  async function run(task: () => Promise<void>) {
    setLoading(true)
    setError('')
    setMessage('')
    try {
      await task()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setLoading(false)
    }
  }

  async function loadAgents() {
    setAgents(await api.agents())
  }

  async function loadSkills() {
    const nextSkills = await api.allSkills('all')
    setSkills(nextSkills)
    setSelectedKeys((current) => {
      const validKeys = new Set(groupSkills(nextSkills).map((group) => group.key))
      return new Set(Array.from(current).filter((key) => validKeys.has(key)))
    })
  }

  async function loadPresets() {
    const nextPresets = await api.listPresets()
    setPresets(nextPresets)
    setSelectedPresetId((current) => current !== null && nextPresets.some((preset) => preset.id === current) ? current : nextPresets[0]?.id ?? null)
  }

  async function bootstrap() {
    const [config, nextWebDavConfig, nextTheme, nextAgents, nextSkills, nextPresets] = await Promise.all([
      api.llmConfig(true),
      api.webdavConfig(),
      api.theme(),
      api.agents(),
      api.allSkills('all'),
      api.listPresets()
    ])
    setLlmConfig(config)
    setLlmForm({ base_url: config.base_url || '', api_key: config.api_key || '', model: config.model || '', timeout: config.timeout || 60, concurrency: config.concurrency || 5 })
    setWebdavConfig(nextWebDavConfig)
    setTheme(nextTheme.theme)
    setAgents(nextAgents)
    setSkills(nextSkills)
    setPresets(nextPresets)
    setSelectedPresetId(nextPresets[0]?.id ?? null)
  }

  useEffect(() => {
    run(bootstrap)
  }, [])

  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)')
    function applyTheme(source: MediaQueryList | MediaQueryListEvent) {
      document.documentElement.dataset.theme = theme === 'system'
        ? (source.matches ? 'dark' : 'light')
        : theme
    }
    applyTheme(media)
    if (theme !== 'system') return
    media.addEventListener('change', applyTheme)
    return () => media.removeEventListener('change', applyTheme)
  }, [theme])

  useEffect(() => {
    if (selectedAgentId !== null && !agents.some((agent) => agent.id === selectedAgentId)) {
      setSelectedAgentId(null)
    }
  }, [agents, selectedAgentId])

  useEffect(() => {
    if (detailGroupKey !== null && detailGroup === null) setDetailGroupKey(null)
  }, [detailGroup, detailGroupKey])

  useEffect(() => {
    function clearCardSelectionFromBlankArea(event: MouseEvent) {
      const target = event.target
      if (!(target instanceof Element)) return
      if (target.closest('.skill-card')) return
      if (target.closest('button, input, select, textarea, label, a, dialog, [role="button"]')) return
      setSelectedKeys(new Set())
    }

    document.addEventListener('click', clearCardSelectionFromBlankArea)
    return () => document.removeEventListener('click', clearCardSelectionFromBlankArea)
  }, [])

  function handleSelectAgent(agentId: number | null) {
    setSelectedAgentId((current) => current === agentId ? null : agentId)
    setTagFilters(new Set())
    clearSelection()
  }

  function toggleSelect(key: string) {
    setSelectedKeys((current) => {
      const next = new Set(current)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  function selectVisible() {
    setSelectedKeys((current) => {
      const next = new Set(current)
      for (const group of visibleGroups) next.add(group.key)
      return next
    })
  }

  function clearSelection() {
    setSelectedKeys(new Set())
  }

  function toggleVisibleSelection() {
    if (allVisibleSelected) {
      setSelectedKeys((current) => {
        const next = new Set(current)
        for (const group of visibleGroups) next.delete(group.key)
        return next
      })
    } else {
      selectVisible()
    }
  }

  async function handleSaveLlmConfig(event: FormEvent) {
    event.preventDefault()
    await run(async () => {
      const updated = await api.updateLlmConfig(llmForm)
      setLlmConfig(updated)
      setLlmForm({ base_url: updated.base_url || '', api_key: updated.api_key || llmForm.api_key, model: updated.model || '', timeout: updated.timeout || 60, concurrency: updated.concurrency || 5 })
      setMessage(`LLM 配置已安全保存：${updated.model}`)
    })
  }

  async function handleAddAgent(name: string, path: string): Promise<Agent> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const created = await api.addAgent({ name: name.trim(), skills_path: path.trim() })
      const result = await api.syncAgent(created.id)
      await Promise.all([loadAgents(), loadSkills()])
      setMessage(`已添加并同步 ${created.name}：扫描 ${result.scanned} 个，活跃 ${result.active} 个`)
      return created
    } finally {
      setBusy(false)
    }
  }

  async function handleSyncAll() {
    setBusy(true)
    await run(async () => {
      let removed = 0
      let offline = 0
      for (const agent of agents) {
        const result = await api.syncAgent(agent.id)
        removed += result.removed
        if (result.offline) offline += 1
      }
      await loadAgents()
      const nextSkills = await api.allSkills('all')
      setSkills(nextSkills)
      setSelectedKeys((current) => {
        const validKeys = new Set(groupSkills(nextSkills).map((group) => group.key))
        return new Set(Array.from(current).filter((key) => validKeys.has(key)))
      })
      const summary = summarizeUniqueSkills(nextSkills)
      setMessage(`同步完成：当前共 ${summary.total} 个 skill，使用中 ${summary.active} 个，未使用 ${summary.inactive} 个，移除 ${removed} 条失效记录${offline ? `，${offline} 个路径离线并保留原索引` : ''}`)
    })
    setBusy(false)
  }

  async function analyzeGroups(groups: SkillGroup[]) {
    for (const group of groups) {
      for (const skill of group.items) {
        await api.analyzeSkill(skill.id)
      }
    }
  }

  async function handleAnalyzeAll(refresh = false) {
    setBusy(true)
    await run(async () => {
      let requested = 0
      let analyzed = 0
      let failed = 0
      for (const agent of agents) {
        const started = await api.startAnalyzeAgentJob(agent.id, refresh)
        setAnalysisJob(started)
        let current = started
        while (!['completed', 'completed_with_errors', 'cancelled'].includes(current.status)) {
          await new Promise((resolve) => setTimeout(resolve, 250))
          current = await api.analyzeJob(started.id)
          setAnalysisJob(current)
        }
        requested += current.total
        analyzed += current.succeeded
        failed += current.failed
        if (current.status === 'cancelled') break
      }
      setMessage(`AI 分析完成：请求 ${requested} 个，成功 ${analyzed} 个，失败 ${failed} 个`)
      await loadSkills()
    })
    setAnalysisJob(null)
    setBusy(false)
  }

  async function handleCancelAnalysis() {
    if (!analysisJob) return
    const cancelled = await api.cancelAnalyzeJob(analysisJob.id)
    setAnalysisJob(cancelled)
  }

  async function handleAnalyzeGroups(groups: SkillGroup[]) {
    if (groups.length === 0) return
    setBusy(true)
    await run(async () => {
      await analyzeGroups(groups)
      setMessage(`已 AI 分析 ${groups.length} 个 skill`)
      await loadSkills()
    })
    setBusy(false)
  }

  async function handleSetGroupsStatus(groups: SkillGroup[], status: 'active' | 'inactive') {
    if (groups.length === 0) return
    setBusy(true)
    await run(async () => {
      for (const group of groups) {
        for (const skill of group.items) {
          await api.setSkillStatus(skill.id, status)
        }
      }
      setMessage(`已${status === 'active' ? '点亮' : '熄灭'} ${groups.length} 个 skill`)
      await loadAgents()
      await loadSkills()
    })
    setBusy(false)
  }

  async function handleEnableMissingAgent(group: SkillGroup, agent: Agent) {
    const source = group.items.find((item) => item.status === 'active') ?? group.items[0]
    if (!source) return
    await run(async () => {
      await api.enableSkillForAgent(source.id, agent.id)
      setMessage(`${group.name} 已复制并启用到 ${agent.name}`)
      await loadAgents()
      await loadSkills()
    })
  }

  async function handleAgentIconClick(group: SkillGroup, agent: Agent) {
    const existing = group.items.find((item) => item.agent_id === agent.id)
    if (existing) {
      await handleToggleSkill(existing)
    } else {
      await handleEnableMissingAgent(group, agent)
    }
  }

  async function handleToggleSkill(skill: Skill) {
    const nextStatus = skill.status === 'active' ? 'inactive' : 'active'
    await run(async () => {
      await api.setSkillStatus(skill.id, nextStatus)
      setMessage(`${skill.agent_name || 'Agent'} / ${skill.name} 已${nextStatus === 'active' ? '点亮' : '熄灭'}`)
      await loadAgents()
      await loadSkills()
    })
  }

  async function handleCreatePreset(payload: PresetPayload): Promise<Preset> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const created = await api.createPreset(payload)
      await loadPresets()
      setSelectedPresetId(created.id)
      setMessage(`预设已保存：${created.name}`)
      return created
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      throw err
    } finally {
      setBusy(false)
    }
  }

  async function handleUpdatePreset(id: number, payload: PresetPayload): Promise<Preset> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const updated = await api.updatePreset(id, payload)
      await loadPresets()
      setSelectedPresetId(updated.id)
      setMessage(`预设已更新：${updated.name}`)
      return updated
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      throw err
    } finally {
      setBusy(false)
    }
  }

  async function handleDeletePreset(preset: Preset): Promise<void> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      await api.deletePreset(preset.id)
      await loadPresets()
      setMessage(`已删除预设：${preset.name}；Skill 目录未改动。`)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      throw err
    } finally {
      setBusy(false)
    }
  }

  function presetRequest(presetId: number, mode: PresetApplyMode) {
    const targetAgentIds = selectedAgentId === null ? agents.map((agent) => agent.id) : [selectedAgentId]
    return { preset_id: presetId, target_agent_ids: targetAgentIds, mode }
  }

  async function handlePreviewPresetApply(presetId: number, mode: PresetApplyMode): Promise<PresetApplyPreview> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      return await api.previewPresetApply(presetRequest(presetId, mode))
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      throw err
    } finally {
      setBusy(false)
    }
  }

  async function handleApplyPreset(presetId: number, mode: PresetApplyMode): Promise<PresetApplyResult> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const result = await api.applyPreset(presetRequest(presetId, mode))
      await Promise.all([loadAgents(), loadSkills()])
      setMessage(`预设已执行：新增 ${result.added}，启用 ${result.enabled}，停用 ${result.disabled}，跳过 ${result.skipped}，失败 ${result.failed + result.unavailable}。`)
      return result
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      throw err
    } finally {
      setBusy(false)
    }
  }

  function handleToggleTag(tag: string) {
    setTagFilters((current) => {
      const next = new Set(current)
      if (next.has(tag)) next.delete(tag)
      else next.add(tag)
      return next
    })
  }

  async function handleReadDocument(skillId: number, filename: SkillDocumentName) {
    return api.getSkillDocument(skillId, filename)
  }

  async function handleDeleteGroups(groups: SkillGroup[]) {
    if (groups.length === 0) return
    const paths = groups.flatMap((group) => group.items.map((skill) => skill.path))
    const preview = paths.slice(0, 8).join('\n')
    const remainder = paths.length > 8 ? `\n……以及另外 ${paths.length - 8} 个目录` : ''
    const ok = window.confirm(`确认彻底删除选中的 ${groups.length} 个 skill（共 ${paths.length} 个目录）？\n\n${preview}${remainder}\n\n此操作不可恢复。`)
    if (!ok) return
    setBusy(true)
    await run(async () => {
      for (const group of groups) {
        for (const skill of group.items) {
          await api.deleteSkill(skill.id)
        }
      }
      setMessage(`已彻底删除 ${groups.length} 个 skill`)
      clearSelection()
      await loadAgents()
      await loadSkills()
    })
    setBusy(false)
  }

  async function handleDeleteAgent(agent: Agent) {
    const ok = window.confirm(`确认移除 Agent “${agent.name}” 的配置？不会删除源目录。`)
    if (!ok) return
    await run(async () => {
      await api.deleteAgent(agent.id)
      setMessage(`已移除 Agent 配置：${agent.name}`)
      await loadAgents()
      await loadSkills()
    })
  }

  async function handleUpdateAgentPath(agent: Agent, path: string) {
    setLoading(true)
    setError('')
    setMessage('')
    try {
      await api.updateAgentPath(agent.id, path)
      const result = await api.syncAgent(agent.id)
      await Promise.all([loadAgents(), loadSkills()])
      if (result.offline) {
        setMessage(`${agent.name} 的 Skills 路径已更新，但当前不可访问；索引将在路径恢复后重新同步。`)
      } else {
        setMessage(`${agent.name} 的 Skills 路径已更新：扫描 ${result.scanned} 个，活跃 ${result.active} 个，停用 ${result.inactive} 个。`)
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      setError(message)
      throw error
    } finally {
      setLoading(false)
    }
  }

  function handleTestWebDav(payload: WebDavConfigUpdate): Promise<WebDavConnectionResult> {
    return api.testWebDavConnection(payload)
  }

  async function handleSaveWebDav(payload: WebDavConfigUpdate): Promise<WebDavConfig> {
    const nextConfig = await api.updateWebDavConfig(payload)
    setWebdavConfig(nextConfig)
    return nextConfig
  }

  async function handleClearWebDav(): Promise<void> {
    await api.clearWebDavConfig()
    setWebdavConfig({ configured: false, endpoint: '', username: '' })
  }

  async function handleThemeChange(next: ThemePreference) {
    await run(async () => {
      const updated = await api.setTheme({ theme: next })
      setTheme(updated.theme)
      const labels: Record<ThemePreference, string> = { system: '跟随系统', light: '浅色', dark: '深色' }
      setMessage(`外观主题已切换：${labels[updated.theme]}`)
    })
  }

  async function handleOpenCloudSync() {
    if (!webdavConfig?.configured) {
      setError('')
      setMessage('请先在系统设置中保存 WebDAV 地址、用户名和密码，再发起云同步。')
      setSettingsOpen(true)
      return
    }
    await run(async () => {
      const preview = await api.previewCloudSync()
      setCloudSyncPreview(preview)
      setCloudSyncOpen(true)
    })
  }

  async function handleApplyCloudSync(
    previewId: string,
    resolutions: CloudSyncConflictResolution[]
  ): Promise<CloudSyncResult> {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const result = await api.applyCloudSync(previewId, resolutions)
      let nextResult = result
      try {
        await Promise.all([loadAgents(), loadSkills()])
      } catch {
        nextResult = {
          ...result,
          warnings: [...result.warnings, '同步已执行，但界面刷新失败；请使用“↻ 刷新”重新读取本机状态。']
        }
      }
      setMessage(
        nextResult.partial_failure
          ? '云同步已部分完成；请查看结果中的警告并重新预览未完成项目。'
          : '云同步已完成，本机 Agent 与 Skill 列表已刷新。'
      )
      return nextResult
    } finally {
      setBusy(false)
    }
  }

  function handleCloseCloudSync() {
    setCloudSyncOpen(false)
    setCloudSyncPreview(null)
  }


  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="logo">SM</div>
          <div>
            <h1>SkillManage</h1>
            <p>按 Skill 管理，按功能分类展示</p>
          </div>
        </div>

        <section className="panel llm-panel">
          <div className="panel-heading">
            <h2>LLM 配置</h2>
            <span className={llmConfig?.configured ? 'status-dot ok' : 'status-dot warn'}>{llmConfig?.configured ? '已连接' : '未配置'}</span>
          </div>
          <form className="llm-form" onSubmit={handleSaveLlmConfig}>
            <input value={llmForm.base_url} onChange={(e) => setLlmForm({ ...llmForm, base_url: e.target.value })} placeholder="Base URL，例如 https://api.example.com/v1" />
            <input value={llmForm.api_key} onChange={(e) => setLlmForm({ ...llmForm, api_key: e.target.value })} placeholder="API Key" type="password" />
            <input value={llmForm.model} onChange={(e) => setLlmForm({ ...llmForm, model: e.target.value })} placeholder="模型名，例如 gpt-4.1-mini" />
            <div className="llm-form-row">
              <input value={llmForm.timeout} onChange={(e) => setLlmForm({ ...llmForm, timeout: Number(e.target.value) || 60 })} placeholder="超时" type="number" min="1" />
              <input value={llmForm.concurrency} onChange={(e) => setLlmForm({ ...llmForm, concurrency: Number(e.target.value) || 1 })} placeholder="并发" type="number" min="1" />
            </div>
            <button type="submit" disabled={loading || busy}>安全保存配置</button>
          </form>
          <p className={llmConfig?.configured ? 'llm-ok' : 'llm-missing'}>
            {llmConfig?.configured ? `当前：${llmConfig.model} · 并发 ${llmConfig.concurrency}` : '配置后可批量生成中文总结与分类'}
          </p>
        </section>

        <section className="agent-list">
          <div className="section-header">
            <div className="section-title">Agents</div>
            <button className="icon-button" title="刷新 Agent" aria-label="刷新 Agent" onClick={() => run(loadAgents)} disabled={loading}>
              <RefreshCw aria-hidden="true" />
            </button>
          </div>
          <div
            className={`agent-item clickable ${selectedAgentId === null ? 'active' : ''}`}
            role="button"
            tabIndex={0}
            aria-pressed={selectedAgentId === null}
            onClick={() => handleSelectAgent(null)}
            onKeyDown={(event) => {
              if (event.target !== event.currentTarget) return
              if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault()
                handleSelectAgent(null)
              }
            }}
          >
            <span className="agent-item-icon grid-icon"><LayoutGrid aria-hidden="true" /></span>
            <span>
              <strong>全部 Agents</strong>
              <small>{skills.filter((skill) => skill.status === 'active').length} active skills</small>
            </span>
            <span className="count-badge">{agents.length}</span>
          </div>
          {agents.map((agent) => (
            <div
              className={`agent-item clickable ${selectedAgentId === agent.id ? 'active' : ''}`}
              key={agent.id}
              role="button"
              tabIndex={0}
              aria-pressed={selectedAgentId === agent.id}
              onClick={() => handleSelectAgent(agent.id)}
              onKeyDown={(event) => {
                if (event.target !== event.currentTarget) return
                if (event.key === 'Enter' || event.key === ' ') {
                  event.preventDefault()
                  handleSelectAgent(agent.id)
                }
              }}
            >
              <span className="agent-item-icon">
                {agentIcon(agent.name).src ? <img src={agentIcon(agent.name).src} alt="" /> : agentIcon(agent.name).label}
              </span>
              <span>
                <strong>{agent.name}</strong>
                <small className={agent.availability === 'online' ? '' : 'agent-offline'}><i />{agent.availability === 'online' ? '在线' : '路径离线'}</small>
              </span>
              <span className="agent-actions">
                <span className="count-badge">{activeSkillCountByAgent.get(agent.id) ?? agent.skill_count}</span>
                <button title={`移除 ${agent.name} 配置`} aria-label={`移除 ${agent.name} 配置`} className="icon-button" onClick={(event) => { event.stopPropagation(); handleDeleteAgent(agent) }}>
                  <X aria-hidden="true" />
                </button>
              </span>
            </div>
          ))}
        </section>

        <button className="system-link" onClick={(event) => { event.currentTarget.focus(); setSettingsOpen(true) }}>
          <span><Settings aria-hidden="true" />系统设置</span>
          <ChevronRight aria-hidden="true" />
        </button>
      </aside>

      <section className="content">
        <header className="page-heading">
          <div>
            <h2>{selectedAgent ? `${selectedAgent.name} Skills` : '全部 Skills'}</h2>
            <p>{selectedAgent ? `当前只显示 ${selectedAgent.name} 的 skills；点击左侧“全部 Agents”恢复全局视图。` : '按功能分类展示；Agent 图标点亮表示使用，变暗表示暂时不使用。'}</p>
          </div>
        </header>

        <div className="toolbar">
          <div className="toolbar-actions">
            <label className="search-control">
              <Search aria-hidden="true" />
              <input className="search-input" value={searchQuery} onChange={(e) => setSearchQuery(e.target.value)} placeholder="搜索 Skill、总结或 Agent" aria-label="搜索 Skill" />
            </label>
            <select value={categoryFilter} onChange={(e) => setCategoryFilter(e.target.value)} aria-label="按分类筛选">
              <option value="all">全部分类</option>
              {categories.map((category) => <option value={category} key={category}>{category}</option>)}
            </select>
            <TagFilter tags={availableTags} selectedTags={tagFilters} disabled={loading || busy} onToggle={handleToggleTag} onClear={() => setTagFilters(new Set())} />
            <button onClick={() => run(loadSkills)} disabled={loading}><RefreshCw aria-hidden="true" />刷新</button>
            <button onClick={handleSyncAll} disabled={loading || busy || agents.length === 0}><ScanLine aria-hidden="true" />扫描本地</button>
            <button ref={cloudSyncTriggerRef} className="primary-lite" onClick={handleOpenCloudSync} disabled={loading || busy}><Cloud aria-hidden="true" />云同步</button>
            <button className="primary" onClick={() => handleAnalyzeAll(false)} disabled={!llmConfig?.configured || loading || busy || agents.length === 0}><Sparkles aria-hidden="true" />AI 分析</button>
            <button onClick={() => handleAnalyzeAll(true)} disabled={!llmConfig?.configured || loading || busy || agents.length === 0}><RotateCcw aria-hidden="true" />重新分析</button>
          </div>
        </div>

        <PresetPanel
          presets={presets}
          groups={skillGroups}
          selectedGroups={selectedGroups}
          selectedPresetId={selectedPresetId}
          targetLabel={selectedAgent ? selectedAgent.name : '全部 Agents'}
          busy={loading || busy}
          onSelectPreset={setSelectedPresetId}
          onCreatePreset={handleCreatePreset}
          onUpdatePreset={handleUpdatePreset}
          onDeletePreset={handleDeletePreset}
          onPreviewApply={handlePreviewPresetApply}
          onApplyPreset={handleApplyPreset}
        />

        <div className="meta-line">{selectedAgent ? `${selectedAgent.name} · ` : ''}共 {visibleGroups.length} 个 skill · 已选择 {selectedGroups.length} 个 · 亮起 Agent 图标 = 使用中，变暗 = 暂不使用</div>
        <div className="batch-bar">
          <span className="batch-summary"><CheckSquare2 aria-hidden="true" />已选择 {selectedGroups.length} 项</span>
          <button onClick={toggleVisibleSelection} disabled={visibleGroups.length === 0 || loading || busy}>{allVisibleSelected ? '取消选择当前结果' : '选择当前结果'}</button>
          <button onClick={clearSelection} disabled={selectedGroups.length === 0 || loading || busy}>清空选择</button>
          <button className="primary-lite" onClick={() => handleAnalyzeGroups(selectedGroups)} disabled={!llmConfig?.configured || selectedGroups.length === 0 || loading || busy}><Sparkles aria-hidden="true" />批量 AI 分析</button>
          <button onClick={() => handleSetGroupsStatus(selectedGroups, 'active')} disabled={selectedGroups.length === 0 || loading || busy}><Power aria-hidden="true" />批量启用</button>
          <button onClick={() => handleSetGroupsStatus(selectedGroups, 'inactive')} disabled={selectedGroups.length === 0 || loading || busy}><PowerOff aria-hidden="true" />批量停用</button>
          <button className="danger" onClick={() => handleDeleteGroups(selectedGroups)} disabled={selectedGroups.length === 0 || loading || busy}><Trash2 aria-hidden="true" />批量删除</button>
        </div>
        {message && <div className="notice success">{message}</div>}
        {error && <div className="notice error">{error}</div>}
        {analysisJob && (
          <div className="analysis-progress">
            <div>
              <strong>AI 分析进行中</strong>
              <span>{analysisJob.completed}/{analysisJob.total} · 成功 {analysisJob.succeeded} · 失败 {analysisJob.failed}</span>
            </div>
            <progress value={analysisJob.completed} max={Math.max(analysisJob.total, 1)} />
            <button onClick={handleCancelAnalysis} disabled={!['queued', 'running'].includes(analysisJob.status)}>取消</button>
          </div>
        )}

        <div className="category-view">
          {Object.entries(visibleGroupedByCategory).map(([category, groups]) => (
            <section className="category-section" key={category}>
              <h3>{category}<span>{groups.length}</span></h3>
              <div className="skill-grid">{groups.map((group) => (
                <SkillCard
                  key={group.key}
                  group={group}
                  agents={agents}
                  checked={selectedKeys.has(group.key)}
                  disabled={loading || busy}
                  llmConfigured={Boolean(llmConfig?.configured)}
                  onOpenDetails={setDetailGroupKey}
                  onToggleSelect={toggleSelect}
                  onAgentClick={handleAgentIconClick}
                  onAnalyze={(item) => handleAnalyzeGroups([item])}
                  onDelete={(item) => handleDeleteGroups([item])}
                />
              ))}</div>
            </section>
          ))}
        </div>

        {!loading && visibleGroups.length === 0 && (
          <div className="empty">当前筛选或搜索下没有 Skill。可以清空搜索、切换分类，或扫描本地目录。</div>
        )}
      </section>
      <SkillDetailDialog
        open={detailGroup !== null}
        group={detailGroup}
        agents={agents}
        busy={loading || busy}
        onClose={() => setDetailGroupKey(null)}
        onOpenPath={(path) => run(() => api.openPath(path))}
        onReadDocument={handleReadDocument}
      />
      <SystemSettingsDialog
        open={settingsOpen}
        agents={agents}
        busy={loading || busy}
        webdavConfig={webdavConfig}
        theme={theme}
        onClose={() => setSettingsOpen(false)}
        onAddAgent={handleAddAgent}
        onSavePath={handleUpdateAgentPath}
        onTestWebDav={handleTestWebDav}
        onSaveWebDav={handleSaveWebDav}
        onClearWebDav={handleClearWebDav}
        onThemeChange={handleThemeChange}
      />
      <CloudSyncDialog
        open={cloudSyncOpen}
        preview={cloudSyncPreview}
        busy={loading || busy}
        returnFocusRef={cloudSyncTriggerRef}
        onClose={handleCloseCloudSync}
        onApply={handleApplyCloudSync}
      />
    </main>
  )
}

createRoot(document.getElementById('root')!).render(<App />)
