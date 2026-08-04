import { useMemo, useRef, useState } from 'react'
import {
  Bookmark,
  Check,
  Pencil,
  Play,
  Plus,
  Power,
  PowerOff,
  Save,
  Trash2,
  X
} from 'lucide-react'
import type {
  Preset,
  PresetAction,
  PresetApplyMode,
  PresetApplyPreview,
  PresetApplyResult,
  PresetPayload
} from '../api'
import type { SkillGroup } from '../skill-groups'
import { ModalDialog } from './ModalDialog'

type Props = {
  presets: Preset[]
  groups: SkillGroup[]
  selectedGroups: SkillGroup[]
  selectedPresetId: number | null
  targetLabel: string
  busy: boolean
  onSelectPreset: (id: number | null) => void
  onCreatePreset: (payload: PresetPayload) => Promise<Preset>
  onUpdatePreset: (id: number, payload: PresetPayload) => Promise<Preset>
  onDeletePreset: (preset: Preset) => Promise<void>
  onPreviewApply: (presetId: number, mode: PresetApplyMode) => Promise<PresetApplyPreview>
  onApplyPreset: (presetId: number, mode: PresetApplyMode) => Promise<PresetApplyResult>
}

function actionLabel(action: PresetAction['action']) {
  const labels: Record<PresetAction['action'], string> = {
    copy: '复制并启用',
    enable: '启用',
    disable: '停用',
    skip: '跳过',
    unavailable: '不可用',
    failed: '失败'
  }
  return labels[action]
}

function actionTone(action: PresetAction['action']) {
  if (action === 'failed' || action === 'unavailable') return 'error'
  if (action === 'skip') return 'muted'
  return 'success'
}

export function PresetPanel({
  presets,
  groups,
  selectedGroups,
  selectedPresetId,
  targetLabel,
  busy,
  onSelectPreset,
  onCreatePreset,
  onUpdatePreset,
  onDeletePreset,
  onPreviewApply,
  onApplyPreset
}: Props) {
  const selectedPreset = presets.find((preset) => preset.id === selectedPresetId) ?? null
  const [editorOpen, setEditorOpen] = useState(false)
  const [editorId, setEditorId] = useState<number | null>(null)
  const [draftName, setDraftName] = useState('')
  const [draftKeys, setDraftKeys] = useState<Set<string>>(new Set())
  const [groupQuery, setGroupQuery] = useState('')
  const [editorError, setEditorError] = useState('')
  const [preview, setPreview] = useState<PresetApplyPreview | null>(null)
  const [applyResult, setApplyResult] = useState<PresetApplyResult | null>(null)
  const [applyError, setApplyError] = useState('')
  const editorTriggerRef = useRef<HTMLButtonElement>(null)
  const applyTriggerRef = useRef<HTMLButtonElement>(null)

  const visibleGroups = useMemo(() => {
    const query = groupQuery.trim().toLowerCase()
    if (!query) return groups
    return groups.filter((group) => `${group.name} ${group.category} ${group.tags.join(' ')}`.toLowerCase().includes(query))
  }, [groupQuery, groups])

  function openCreate() {
    setEditorId(null)
    setDraftName('')
    setDraftKeys(new Set(selectedGroups.map((group) => group.key)))
    setGroupQuery('')
    setEditorError('')
    setEditorOpen(true)
  }

  function openEdit() {
    if (!selectedPreset) return
    setEditorId(selectedPreset.id)
    setDraftName(selectedPreset.name)
    setDraftKeys(new Set(selectedPreset.skill_keys))
    setGroupQuery('')
    setEditorError('')
    setEditorOpen(true)
  }

  function toggleDraftKey(key: string) {
    setDraftKeys((current) => {
      const next = new Set(current)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  async function saveEditor() {
    const name = draftName.trim()
    if (!name) {
      setEditorError('请填写预设名称。')
      return
    }
    if (draftKeys.size === 0) {
      setEditorError('至少选择一个 Skill。')
      return
    }
    setEditorError('')
    try {
      const payload = { name, skill_keys: Array.from(draftKeys) }
      const saved = editorId === null
        ? await onCreatePreset(payload)
        : await onUpdatePreset(editorId, payload)
      onSelectPreset(saved.id)
      setEditorOpen(false)
    } catch (error) {
      setEditorError(error instanceof Error ? error.message : String(error))
    }
  }

  async function deleteSelected() {
    if (!selectedPreset) return
    if (!window.confirm(`确认删除预设“${selectedPreset.name}”？不会删除任何 Skill 目录。`)) return
    setEditorError('')
    try {
      await onDeletePreset(selectedPreset)
      onSelectPreset(null)
    } catch (error) {
      setEditorError(error instanceof Error ? error.message : String(error))
    }
  }

  async function previewMode(mode: PresetApplyMode) {
    if (!selectedPreset || busy) return
    setApplyError('')
    setApplyResult(null)
    try {
      const preview = await onPreviewApply(selectedPreset.id, mode)
      setPreview(preview)
    } catch (error) {
      setApplyError(error instanceof Error ? error.message : String(error))
    }
  }

  async function confirmApply() {
    if (!selectedPreset || !preview || busy) return
    setApplyError('')
    try {
      const result = await onApplyPreset(selectedPreset.id, preview.mode)
      setApplyResult(result)
    } catch (error) {
      setApplyError(error instanceof Error ? error.message : String(error))
    }
  }

  const actionList = applyResult?.actions ?? preview?.actions ?? []
  const modeLabel = preview?.mode === 'activate' ? '激活' : '停用'

  return (
    <>
      <section className="preset-panel" aria-labelledby="preset-panel-title">
        <div className="preset-panel-heading">
          <div className="preset-title-wrap">
            <span className="preset-mark"><Bookmark aria-hidden="true" /></span>
            <div>
              <h3 id="preset-panel-title">命名预设</h3>
              <p>{selectedPreset ? `${selectedPreset.skill_keys.length} 个成员 · 作用于 ${targetLabel}` : '把当前选择保存成可重复应用的成员清单'}</p>
            </div>
          </div>
          <div className="preset-actions">
            <button ref={editorTriggerRef} type="button" className="primary-lite" onClick={openCreate} disabled={busy} title="用当前选择新建预设">
              <Plus aria-hidden="true" />保存为预设
            </button>
            {selectedPreset && (
              <>
                <button type="button" className="icon-button" onClick={openEdit} disabled={busy} title="编辑预设" aria-label="编辑预设">
                  <Pencil aria-hidden="true" />
                </button>
                <button type="button" className="icon-button ghost-danger" onClick={deleteSelected} disabled={busy} title="删除预设" aria-label="删除预设">
                  <Trash2 aria-hidden="true" />
                </button>
              </>
            )}
          </div>
        </div>
        <div className="preset-panel-controls">
          <label className="preset-select-label">
            <span>当前预设</span>
            <select value={selectedPresetId ?? ''} onChange={(event) => onSelectPreset(event.target.value ? Number(event.target.value) : null)} disabled={busy}>
              <option value="">未选择</option>
              {presets.map((preset) => <option key={preset.id} value={preset.id}>{preset.name} · {preset.skill_keys.length}</option>)}
            </select>
          </label>
          <div className="preset-apply-actions">
            <button ref={applyTriggerRef} type="button" onClick={() => previewMode('activate')} disabled={!selectedPreset || busy}>
              <Power aria-hidden="true" />激活预设
            </button>
            <button type="button" onClick={() => previewMode('deactivate')} disabled={!selectedPreset || busy}>
              <PowerOff aria-hidden="true" />停用预设
            </button>
          </div>
        </div>
      </section>

      <ModalDialog
        open={editorOpen}
        busy={busy}
        labelledBy="preset-editor-title"
        describedBy="preset-editor-description"
        className="preset-dialog"
        returnFocusRef={editorTriggerRef}
        onClose={() => setEditorOpen(false)}
      >
        {(requestClose) => (
          <>
            <header className="modal-header">
              <div>
                <h2 id="preset-editor-title">{editorId === null ? '新建预设' : '编辑预设'}</h2>
                <p id="preset-editor-description">成员清单只保存到本机配置，保存时不会改动磁盘。</p>
              </div>
              <button className="icon-button modal-close" onClick={requestClose} disabled={busy} title="关闭" aria-label="关闭预设编辑">
                <X aria-hidden="true" />
              </button>
            </header>
            <div className="preset-editor-content">
              <label className="field-label">
                <span>预设名称</span>
                <input value={draftName} onChange={(event) => setDraftName(event.target.value)} placeholder="例如：日常开发" autoFocus />
              </label>
              <div className="preset-editor-heading">
                <div>
                  <strong>成员 Skill</strong>
                  <span>{draftKeys.size} 已选择</span>
                </div>
                <input value={groupQuery} onChange={(event) => setGroupQuery(event.target.value)} placeholder="筛选成员" aria-label="筛选预设成员" />
              </div>
              <div className="preset-member-list">
                {visibleGroups.map((group) => (
                  <label className={`preset-member ${draftKeys.has(group.key) ? 'selected' : ''}`} key={group.key}>
                    <input type="checkbox" checked={draftKeys.has(group.key)} onChange={() => toggleDraftKey(group.key)} />
                    <span className="preset-member-copy">
                      <strong>{group.name}</strong>
                      <small>{group.category} · {group.items.length} Agent</small>
                    </span>
                    {draftKeys.has(group.key) && <Check aria-hidden="true" />}
                  </label>
                ))}
                {visibleGroups.length === 0 && <p className="preset-empty">没有匹配的 Skill。</p>}
              </div>
              {editorError && <p className="inline-error">{editorError}</p>}
            </div>
            <footer className="modal-footer">
              <button onClick={requestClose} disabled={busy}>取消</button>
              <button className="primary" onClick={saveEditor} disabled={busy}><Save aria-hidden="true" />保存预设</button>
            </footer>
          </>
        )}
      </ModalDialog>

      <ModalDialog
        open={preview !== null}
        busy={busy}
        labelledBy="preset-apply-title"
        describedBy="preset-apply-description"
        className="preset-dialog preset-apply-dialog"
        returnFocusRef={applyTriggerRef}
        onClose={() => { setPreview(null); setApplyResult(null); setApplyError('') }}
      >
        {(requestClose) => (
          <>
            <header className="modal-header">
              <div>
                <h2 id="preset-apply-title">{applyResult ? `${modeLabel}完成` : `${modeLabel}预览`}</h2>
                <p id="preset-apply-description">{selectedPreset?.name} · 目标：{targetLabel}</p>
              </div>
              <button className="icon-button modal-close" onClick={requestClose} disabled={busy} title="关闭" aria-label="关闭预设应用预览">
                <X aria-hidden="true" />
              </button>
            </header>
            {preview && !applyResult && (
              <div className="preset-impact-grid" aria-label="预设影响范围">
                <div><strong>{preview.to_copy}</strong><span>新增</span></div>
                <div><strong>{preview.to_enable}</strong><span>启用</span></div>
                <div><strong>{preview.to_disable}</strong><span>停用</span></div>
                <div><strong>{preview.skipped}</strong><span>跳过</span></div>
                <div><strong>{preview.unavailable}</strong><span>不可用</span></div>
              </div>
            )}
            {applyResult && (
              <div className="preset-result-grid" aria-label="预设执行结果">
                <div><strong>{applyResult.added}</strong><span>新增</span></div>
                <div><strong>{applyResult.enabled}</strong><span>启用</span></div>
                <div><strong>{applyResult.disabled}</strong><span>停用</span></div>
                <div><strong>{applyResult.skipped}</strong><span>跳过</span></div>
                <div><strong>{applyResult.failed + applyResult.unavailable}</strong><span>失败/不可用</span></div>
              </div>
            )}
            <div className="preset-action-list">
              {actionList.slice(0, 18).map((item, index) => (
                <div className="preset-action-row" key={`${item.agent_id}-${item.skill_key}-${index}`}>
                  <span className={`preset-action-kind ${actionTone(item.action)}`}>{actionLabel(item.action)}</span>
                  <strong>{item.skill_key}</strong>
                  <span>{item.agent_name}</span>
                  {item.reason && <small>{item.reason}</small>}
                </div>
              ))}
              {actionList.length > 18 && <p className="preset-list-note">还有 {actionList.length - 18} 项，执行结果会完整保留。</p>}
            </div>
            {(preview?.warnings.length || applyResult?.warnings.length) ? (
              <div className="preset-warnings">
                {(applyResult?.warnings ?? preview?.warnings ?? []).map((warning) => <p key={warning}>{warning}</p>)}
              </div>
            ) : null}
            {applyError && <p className="inline-error">{applyError}</p>}
            <footer className="modal-footer">
              <button onClick={requestClose} disabled={busy}>{applyResult ? '完成' : '取消'}</button>
              {!applyResult && <button className="primary" onClick={confirmApply} disabled={busy}><Play aria-hidden="true" />确认执行</button>}
            </footer>
          </>
        )}
      </ModalDialog>
    </>
  )
}
