import { useEffect, useState } from 'react'
import type { Agent } from '../api'

type Props = {
  open: boolean
  agents: Agent[]
  busy: boolean
  onClose: () => void
  onSavePath: (agent: Agent, path: string) => Promise<void>
}

export function SystemSettingsDialog({ open, agents, busy, onClose, onSavePath }: Props) {
  const [drafts, setDrafts] = useState<Record<number, string>>({})
  const [savingId, setSavingId] = useState<number | null>(null)
  const [saveError, setSaveError] = useState('')

  useEffect(() => {
    if (!open) return
    setDrafts(Object.fromEntries(agents.map((agent) => [agent.id, agent.skills_path])))
    setSaveError('')
  }, [open, agents])

  if (!open) return null

  async function save(agent: Agent) {
    const path = (drafts[agent.id] ?? '').trim()
    if (!path || path === agent.skills_path) return
    setSavingId(agent.id)
    setSaveError('')
    try {
      await onSavePath(agent, path)
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : String(error))
    } finally {
      setSavingId(null)
    }
  }

  return (
    <div className="dialog-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !busy) onClose() }}>
      <section className="settings-dialog" role="dialog" aria-modal="true" aria-labelledby="system-settings-title">
        <header>
          <div>
            <h2 id="system-settings-title">系统设置</h2>
            <p>修改每个 Agent 的 Skills 根目录，支持 Windows、UNC 和 WSL 路径。</p>
          </div>
          <button className="dialog-close" onClick={onClose} disabled={busy} aria-label="关闭系统设置">×</button>
        </header>

        <div className="settings-warning">
          保存新路径会清除该 Agent 的旧索引并立即扫描新目录，但不会删除或移动旧目录中的文件。
        </div>
        {saveError && <div className="settings-error">{saveError}</div>}

        <div className="agent-path-settings">
          {agents.map((agent) => {
            const value = drafts[agent.id] ?? agent.skills_path
            const changed = value.trim() !== agent.skills_path
            return (
              <div className="agent-path-row" key={agent.id}>
                <div className="agent-path-meta">
                  <strong>{agent.name}</strong>
                  <span className={agent.availability === 'online' ? 'path-online' : 'path-offline'}>
                    {agent.availability === 'online' ? '当前路径在线' : '当前路径离线'}
                  </span>
                </div>
                <input
                  value={value}
                  onChange={(event) => setDrafts((current) => ({ ...current, [agent.id]: event.target.value }))}
                  placeholder="例如 C:\\Users\\you\\.codex\\skills 或 \\\\wsl.localhost\\Ubuntu\\home\\you\\.codex\\skills"
                  disabled={busy}
                />
                <button
                  className="primary"
                  onClick={() => save(agent)}
                  disabled={busy || savingId !== null || !changed || !value.trim()}
                >
                  {savingId === agent.id ? '保存并同步中…' : '保存并同步'}
                </button>
              </div>
            )
          })}
          {agents.length === 0 && <div className="settings-empty">还没有 Agent，请先在左侧添加 Agent 路径。</div>}
        </div>
      </section>
    </div>
  )
}
