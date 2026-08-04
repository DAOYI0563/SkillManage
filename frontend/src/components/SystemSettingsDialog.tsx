import { useEffect, useState } from 'react'
import { PlugZap, Plus, Save, Unplug, X } from 'lucide-react'
import type {
  Agent,
  ThemePreference,
  WebDavConfig,
  WebDavConfigUpdate,
  WebDavConnectionResult
} from '../api'
import { ModalDialog } from './ModalDialog'

type Props = {
  open: boolean
  agents: Agent[]
  busy: boolean
  webdavConfig: WebDavConfig | null
  theme: ThemePreference
  onClose: () => void
  onAddAgent: (name: string, path: string) => Promise<Agent>
  onSavePath: (agent: Agent, path: string) => Promise<void>
  onTestWebDav: (payload: WebDavConfigUpdate) => Promise<WebDavConnectionResult>
  onSaveWebDav: (payload: WebDavConfigUpdate) => Promise<WebDavConfig>
  onClearWebDav: () => Promise<void>
  onThemeChange: (theme: ThemePreference) => Promise<void>
}

export function SystemSettingsDialog({
  open,
  agents,
  busy,
  webdavConfig,
  theme,
  onClose,
  onAddAgent,
  onSavePath,
  onTestWebDav,
  onSaveWebDav,
  onClearWebDav,
  onThemeChange
}: Props) {
  const [drafts, setDrafts] = useState<Record<number, string>>({})
  const [savingId, setSavingId] = useState<number | null>(null)
  const [saveError, setSaveError] = useState('')
  const [webdavDraft, setWebdavDraft] = useState<WebDavConfigUpdate>({ endpoint: '', username: '', password: '' })
  const [webdavAction, setWebdavAction] = useState<'test' | 'save' | 'clear' | null>(null)
  const [webdavError, setWebdavError] = useState('')
  const [webdavNotice, setWebdavNotice] = useState('')
  const [addDraft, setAddDraft] = useState({ name: '', path: '' })
  const [addError, setAddError] = useState('')
  const [addNotice, setAddNotice] = useState('')

  useEffect(() => {
    if (!open) return
    setDrafts(Object.fromEntries(agents.map((agent) => [agent.id, agent.skills_path])))
    setSaveError('')
    setAddDraft({ name: '', path: '' })
    setAddError('')
    setAddNotice('')
    setWebdavDraft({
      endpoint: webdavConfig?.endpoint ?? '',
      username: webdavConfig?.username ?? '',
      password: ''
    })
    setWebdavError('')
    setWebdavNotice('')
  }, [open, agents, webdavConfig])

  if (!open) return null

  const isBusy = busy || savingId !== null || webdavAction !== null

  function webdavPayload(): WebDavConfigUpdate {
    return {
      endpoint: webdavDraft.endpoint,
      username: webdavDraft.username,
      password: webdavDraft.password?.trim() ? webdavDraft.password : null
    }
  }

  async function savePath(agent: Agent) {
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

  async function testWebDav() {
    setWebdavAction('test')
    setWebdavError('')
    setWebdavNotice('')
    try {
      const result = await onTestWebDav(webdavPayload())
      setWebdavNotice(`连接成功：已确认可访问 ${result.endpoint} 下的 SkillManage/ 专用目录。`)
    } catch (error) {
      setWebdavError(error instanceof Error ? error.message : String(error))
    } finally {
      setWebdavAction(null)
    }
  }

  async function saveWebDav() {
    setWebdavAction('save')
    setWebdavError('')
    setWebdavNotice('')
    try {
      const saved = await onSaveWebDav(webdavPayload())
      setWebdavDraft((current) => ({ ...current, endpoint: saved.endpoint, username: saved.username, password: '' }))
      setWebdavNotice('WebDAV 配置已安全保存；密码仅保存在 Windows Credential Manager。')
    } catch (error) {
      setWebdavError(error instanceof Error ? error.message : String(error))
    } finally {
      setWebdavAction(null)
    }
  }

  async function clearWebDav() {
    if (!window.confirm('确认断开 WebDAV 云同步？这会移除本机地址、用户名和凭据，不会删除云端 SkillManage/ 内容。')) return
    setWebdavAction('clear')
    setWebdavError('')
    setWebdavNotice('')
    try {
      await onClearWebDav()
      setWebdavDraft({ endpoint: '', username: '', password: '' })
      setWebdavNotice('已断开 WebDAV 云同步并移除本机凭据。')
    } catch (error) {
      setWebdavError(error instanceof Error ? error.message : String(error))
    } finally {
      setWebdavAction(null)
    }
  }

  async function addAgent() {
    const name = addDraft.name.trim()
    const path = addDraft.path.trim()
    if (!name || !path) return
    setAddError('')
    setAddNotice('')
    try {
      const created = await onAddAgent(name, path)
      setAddDraft({ name: '', path: '' })
      setAddNotice(`已添加并同步 ${created.name}。`)
    } catch (error) {
      setAddError(error instanceof Error ? error.message : String(error))
    }
  }

  return (
    <ModalDialog
      open={open}
      busy={isBusy}
      labelledBy="system-settings-title"
      describedBy="system-settings-description"
      className="settings-dialog"
      onClose={onClose}
    >
      {(requestClose) => (
        <>
          <header className="modal-header">
            <div>
              <h2 id="system-settings-title">系统设置</h2>
              <p id="system-settings-description">添加 Agent 的 Skills 根目录、修改现有路径，并配置可选的 WebDAV 云同步。</p>
            </div>
            <button className="icon-button modal-close" onClick={requestClose} disabled={isBusy} title="关闭" aria-label="关闭系统设置">
              <X aria-hidden="true" />
            </button>
          </header>

          <div className="settings-warning">
            保存新路径会清除该 Agent 的旧索引并立即扫描新目录，但不会删除或移动旧目录中的文件。
          </div>
          {saveError && <div className="settings-error">{saveError}</div>}

          <section className="add-agent-settings" aria-labelledby="add-agent-settings-title">
            <div className="webdav-heading">
              <div>
                <h3 id="add-agent-settings-title">添加 Agent 路径</h3>
                <p>扫描该目录以发现 Agent 的 Skills。</p>
              </div>
            </div>
            <div className="add-agent-form">
              <label>
                <span>Agent 名称</span>
                <input
                  value={addDraft.name}
                  onChange={(event) => setAddDraft((current) => ({ ...current, name: event.target.value }))}
                  placeholder="例如 Gemini"
                  disabled={isBusy}
                />
              </label>
              <label>
                <span>Skills 路径</span>
                <input
                  value={addDraft.path}
                  onChange={(event) => setAddDraft((current) => ({ ...current, path: event.target.value }))}
                  placeholder="Windows / UNC / WSL 路径，如 C:\Users\you\.claude\skills"
                  disabled={isBusy}
                />
              </label>
              <button
                className="primary"
                onClick={addAgent}
                disabled={isBusy || !addDraft.name.trim() || !addDraft.path.trim()}
              >
                <Plus aria-hidden="true" />
                添加
              </button>
            </div>
            {addNotice && <div className="settings-notice">{addNotice}</div>}
            {addError && <div className="settings-error">{addError}</div>}
          </section>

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
                    disabled={isBusy}
                  />
                  <button
                    className="primary"
                    onClick={() => savePath(agent)}
                    disabled={isBusy || savingId !== null || !changed || !value.trim()}
                  >
                    <Save aria-hidden="true" />
                    {savingId === agent.id ? '保存并同步中…' : '保存并同步'}
                  </button>
                </div>
              )
            })}
            {agents.length === 0 && <div className="settings-empty">还没有 Agent，请先在左侧添加 Agent 路径。</div>}
          </div>

          <section className="appearance-settings" aria-labelledby="appearance-settings-title">
            <div className="webdav-heading">
              <div>
                <h3 id="appearance-settings-title">外观主题</h3>
                <p>跟随系统会使用 Windows 的深浅色设置；也可在这里手动固定主题。</p>
              </div>
            </div>
            <div className="theme-options" role="radiogroup" aria-label="外观主题">
              {([
                ['system', '跟随系统'],
                ['light', '浅色'],
                ['dark', '深色']
              ] as const).map(([value, label]) => (
                <label key={value} className={theme === value ? 'selected' : ''}>
                  <input
                    type="radio"
                    name="theme"
                    value={value}
                    checked={theme === value}
                    onChange={(event) => {
                      if (event.target.checked) void onThemeChange(value)
                    }}
                    disabled={busy}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
          </section>

          <section className="webdav-settings" aria-labelledby="webdav-settings-title">
            <div className="webdav-heading">
              <div>
                <h3 id="webdav-settings-title">WebDAV 云同步</h3>
                <p>{webdavConfig?.configured ? '已配置；密码不会回显。' : '未配置；仅在保存后可手动发起云同步。'}</p>
              </div>
              <span className={webdavConfig?.configured ? 'status-dot ok' : 'status-dot warn'}>{webdavConfig?.configured ? '已配置' : '未配置'}</span>
            </div>
            <div className="webdav-security-note">
              仅支持受系统信任证书保护的 HTTPS 与 Basic Auth。应用只管理您填写地址下的 <code>SkillManage/</code> 子目录；服务端能够读取同步的 Skill 内容，请不要同步含密钥的 Skill。
            </div>
            <div className="webdav-form">
              <label>
                <span>WebDAV 地址</span>
                <input
                  value={webdavDraft.endpoint}
                  onChange={(event) => setWebdavDraft((current) => ({ ...current, endpoint: event.target.value }))}
                  placeholder="https://dav.example.com/remote.php/dav/files/your-user"
                  disabled={isBusy}
                  inputMode="url"
                />
              </label>
              <label>
                <span>用户名</span>
                <input
                  value={webdavDraft.username}
                  onChange={(event) => setWebdavDraft((current) => ({ ...current, username: event.target.value }))}
                  placeholder="用户名"
                  disabled={isBusy}
                  autoComplete="username"
                />
              </label>
              <label>
                <span>密码 / 应用专用密码</span>
                <input
                  value={webdavDraft.password ?? ''}
                  onChange={(event) => setWebdavDraft((current) => ({ ...current, password: event.target.value }))}
                  placeholder={webdavConfig?.configured ? '留空可保留已保存密码；测试连接时需重新填写' : '不会保存到 settings.json'}
                  disabled={isBusy}
                  type="password"
                  autoComplete="new-password"
                />
              </label>
            </div>
            <div className="webdav-actions">
              <button onClick={testWebDav} disabled={isBusy || !webdavDraft.endpoint.trim() || !webdavDraft.username.trim() || !webdavDraft.password?.trim()}>
                <PlugZap aria-hidden="true" />
                {webdavAction === 'test' ? '测试连接中…' : '测试连接'}
              </button>
              <button className="primary" onClick={saveWebDav} disabled={isBusy || !webdavDraft.endpoint.trim() || !webdavDraft.username.trim()}>
                <Save aria-hidden="true" />
                {webdavAction === 'save' ? '安全保存中…' : '保存 WebDAV 配置'}
              </button>
              <button className="ghost-danger" onClick={clearWebDav} disabled={isBusy || !webdavConfig?.configured}>
                <Unplug aria-hidden="true" />
                {webdavAction === 'clear' ? '断开中…' : '断开云同步'}
              </button>
            </div>
            {webdavNotice && <div className="settings-notice">{webdavNotice}</div>}
            {webdavError && <div className="settings-error">{webdavError}</div>}
          </section>
        </>
      )}
    </ModalDialog>
  )
}
