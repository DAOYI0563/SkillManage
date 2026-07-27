import { useEffect, useMemo, useState, type RefObject } from 'react'
import { Check, Cloud, X } from 'lucide-react'
import {
  TauriCommandError,
  type CloudSyncConflictDecision,
  type CloudSyncConflictResolution,
  type CloudSyncEntry,
  type CloudSyncKey,
  type CloudSyncOperation,
  type CloudSyncOperationKind,
  type CloudSyncPreview,
  type CloudSyncResult
} from '../api'
import { ModalDialog } from './ModalDialog'

type Props = {
  open: boolean
  preview: CloudSyncPreview | null
  busy: boolean
  returnFocusRef: RefObject<HTMLButtonElement | null>
  onClose: () => void
  onApply: (previewId: string, resolutions: CloudSyncConflictResolution[]) => Promise<CloudSyncResult>
}

const operationLabels: Record<CloudSyncOperationKind, string> = {
  upload: '上传',
  download: '下载',
  delete: '删除',
  skip: '跳过'
}

const decisionLabels: Record<CloudSyncConflictDecision, string> = {
  keep_local: '保留本地',
  use_cloud: '采用云端',
  keep_both: '保留两者'
}

function keyId(key: CloudSyncKey): string {
  return JSON.stringify([key.agent_name, key.directory_name])
}

function entrySummary(entry: CloudSyncEntry | null): string {
  if (!entry) return '无记录'
  if (entry.state === 'deleted') return '删除标记'
  const status = entry.status === 'active' ? '活跃' : '停用'
  const hash = entry.content_hash ? entry.content_hash.slice(0, 10) : '无哈希'
  return '存在 · ' + status + ' · ' + hash
}

function operationDetail(operation: CloudSyncOperation): string {
  if (operation.kind === 'upload') {
    return '将本地内容和状态写入云端专用目录。'
  }
  if (operation.kind === 'download') {
    return '将云端内容下载到同名且已配置的本机 Agent，并通过临时目录验证后替换。'
  }
  if (operation.kind === 'delete') {
    return operation.source === 'cloud'
      ? '云端删除标记会安全移除本机同名 Skill。'
      : '本机删除会发布云端删除标记；云端历史副本保留 30 天。'
  }
  return '不会写入本机或云端。'
}

function formatTime(value: string): string {
  const timestamp = Date.parse(value)
  return Number.isNaN(timestamp) ? value : new Date(timestamp).toLocaleString()
}

export function CloudSyncDialog({ open, preview, busy, returnFocusRef, onClose, onApply }: Props) {
  const [decisions, setDecisions] = useState<Record<string, CloudSyncConflictDecision>>({})
  const [applying, setApplying] = useState(false)
  const [applyError, setApplyError] = useState('')
  const [applyFailed, setApplyFailed] = useState(false)
  const [result, setResult] = useState<CloudSyncResult | null>(null)

  useEffect(() => {
    if (!open || !preview) return
    setDecisions({})
    setApplying(false)
    setApplyError('')
    setApplyFailed(false)
    setResult(null)
  }, [open, preview?.id])

  const operationGroups = useMemo(() => {
    if (!preview) return []
    const grouped = new Map<string, CloudSyncOperation[]>()
    for (const operation of preview.operations) {
      const operations = grouped.get(operation.key.agent_name) ?? []
      operations.push(operation)
      grouped.set(operation.key.agent_name, operations)
    }
    return Array.from(grouped.entries())
  }, [preview])

  const operationCounts = useMemo(() => {
    const counts: Record<CloudSyncOperationKind, number> = {
      upload: 0,
      download: 0,
      delete: 0,
      skip: 0
    }
    for (const operation of preview?.operations ?? []) {
      counts[operation.kind] += 1
    }
    return counts
  }, [preview])

  if (!open || !preview) return null

  const allConflictsResolved = preview.conflicts.every((conflict) => Boolean(decisions[keyId(conflict.key)]))
  const isApplying = applying || busy
  const canApply = allConflictsResolved && !isApplying && !applyFailed && result === null

  async function apply() {
    if (!canApply) return
    const previewToApply = preview
    if (!previewToApply) return
    const resolutions: CloudSyncConflictResolution[] = []
    for (const conflict of previewToApply.conflicts) {
      const decision = decisions[keyId(conflict.key)]
      if (!decision) return
      resolutions.push({ key: conflict.key, decision })
    }

    setApplying(true)
    setApplyError('')
    try {
      const nextResult = await onApply(previewToApply.id, resolutions)
      setResult(nextResult)
    } catch (error) {
      setApplyFailed(true)
      if (error instanceof TauriCommandError && error.code === 'cloud_preview_stale') {
        setApplyError('同步预览已失效。请关闭此窗口后重新预览，确认最新变更再执行。')
      } else {
        setApplyError(error instanceof Error ? error.message : String(error))
      }
    } finally {
      setApplying(false)
    }
  }

  function close() {
    if (isApplying) return
    onClose()
  }

  return (
    <ModalDialog
      open={open}
      busy={isApplying}
      labelledBy="cloud-sync-title"
      describedBy="cloud-sync-description"
      className="cloud-sync-dialog"
      returnFocusRef={returnFocusRef}
      onClose={close}
    >
      {(requestClose) => (
        <>
          <header className="modal-header">
            <div>
              <h2 id="cloud-sync-title">WebDAV 云同步预览</h2>
              <p id="cloud-sync-description">本页仅展示计划变更；点击确认前，本机 Skill 与云端清单都不会被修改。</p>
            </div>
            <button className="icon-button modal-close" onClick={requestClose} disabled={isApplying} title="关闭" aria-label="关闭云同步预览">
              <X aria-hidden="true" />
            </button>
          </header>

          <div className="cloud-sync-summary" aria-label="同步预览摘要">
            <span><strong>{operationCounts.upload}</strong> 上传</span>
            <span><strong>{operationCounts.download}</strong> 下载</span>
            <span><strong>{operationCounts.delete}</strong> 删除</span>
            <span><strong>{operationCounts.skip}</strong> 跳过</span>
            <span><strong>{preview.conflicts.length}</strong> 冲突</span>
          </div>
          <p className="cloud-sync-expiry">预览有效至 {formatTime(preview.expires_at)}。本机或云端发生变化后，执行会被安全拒绝并要求重新预览。</p>

          {preview.warnings.length > 0 && (
            <div className="cloud-sync-warning">
              <strong>需要注意</strong>
              <ul>{preview.warnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul>
            </div>
          )}

          <section className="cloud-sync-section" aria-labelledby="cloud-sync-operations-title">
            <div className="cloud-sync-section-heading">
              <h3 id="cloud-sync-operations-title">计划变更</h3>
              <span>{preview.operations.length} 项</span>
            </div>
            {operationGroups.length === 0 ? (
              <p className="cloud-sync-empty">两端内容已一致，没有需要执行的自动变更。</p>
            ) : operationGroups.map(([agentName, operations]) => (
              <div className="cloud-sync-agent-group" key={agentName}>
                <h4>{agentName}<span>{operations.length} 项</span></h4>
                <div className="cloud-sync-operation-list">
                  {operations.map((operation) => (
                    <article className={'cloud-sync-operation ' + operation.kind} key={keyId(operation.key) + operation.source}>
                      <span className={'sync-operation-badge ' + operation.kind}>{operationLabels[operation.kind]}</span>
                      <div>
                        <strong>{operation.key.directory_name}</strong>
                        <p>{operationDetail(operation)}</p>
                        {operation.target_directory_name && <p className="cloud-sync-target">云端副本将保存为：{operation.target_directory_name}</p>}
                        {operation.reason && <p className="cloud-sync-reason">{operation.reason}</p>}
                      </div>
                    </article>
                  ))}
                </div>
              </div>
            ))}
          </section>

          <section className="cloud-sync-section cloud-sync-conflicts" aria-labelledby="cloud-sync-conflicts-title">
            <div className="cloud-sync-section-heading">
              <h3 id="cloud-sync-conflicts-title">冲突处理</h3>
              <span>{preview.conflicts.length} 项</span>
            </div>
            {preview.conflicts.length === 0 ? (
              <p className="cloud-sync-empty">没有冲突；确认后将按上方预览执行。</p>
            ) : preview.conflicts.map((conflict) => {
              const id = keyId(conflict.key)
              const selected = decisions[id]
              return (
                <article className="cloud-sync-conflict" key={id}>
                  <div className="cloud-sync-conflict-meta">
                    <h4>{conflict.key.agent_name} / {conflict.key.directory_name}</h4>
                    <p>本地：{entrySummary(conflict.local)}</p>
                    <p>云端：{entrySummary(conflict.remote)}</p>
                  </div>
                  <div className="cloud-sync-conflict-options" role="radiogroup" aria-label={conflict.key.agent_name + ' / ' + conflict.key.directory_name + ' 的冲突处理'}>
                    {conflict.choices.map((decision) => (
                      <label className={selected === decision ? 'selected' : ''} key={decision}>
                        <input
                          type="radio"
                          name={'cloud-conflict-' + id}
                          checked={selected === decision}
                          disabled={isApplying || applyFailed || result !== null}
                          onChange={() => setDecisions((current) => ({ ...current, [id]: decision }))}
                        />
                        <span>
                          <strong>{decisionLabels[decision]}</strong>
                          <small>
                            {decision === 'keep_local' && '以本机版本为准并更新云端。'}
                            {decision === 'use_cloud' && '以云端版本或删除状态为准。'}
                            {decision === 'keep_both' && '保留本机原目录，并把云端版本另存为副本。'}
                          </small>
                        </span>
                      </label>
                    ))}
                  </div>
                </article>
              )
            })}
          </section>

          {applyError && <div className="cloud-sync-error" role="alert">{applyError}</div>}
          {result && (
            <div className={'cloud-sync-result ' + (result.partial_failure ? 'warning' : 'success')} aria-live="polite">
              <strong>{result.partial_failure ? '云同步已部分完成' : '云同步已完成'}</strong>
              <p>上传 {result.uploaded} 项，下载 {result.downloaded} 项，删除 {result.deleted} 项，跳过 {result.skipped} 项，已处理冲突 {result.conflicts_resolved} 项。</p>
              {result.warnings.length > 0 && <ul>{result.warnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul>}
            </div>
          )}

          <footer className="cloud-sync-footer">
            <p>确认后才会写入。云端删除历史保留 30 天；同步内容未做端到端加密，WebDAV 服务端可读取 Skill 内容。</p>
            <div>
              <button onClick={requestClose} disabled={isApplying}><X aria-hidden="true" />{result ? '关闭' : '取消'}</button>
              <button className="primary" onClick={apply} disabled={!canApply}>
                {result ? <Check aria-hidden="true" /> : <Cloud aria-hidden="true" />}
                {isApplying ? '正在执行云同步…' : applyFailed ? '请重新预览' : result ? '已执行' : '确认执行同步'}
              </button>
            </div>
          </footer>
        </>
      )}
    </ModalDialog>
  )
}
