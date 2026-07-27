import { FolderOpen, X } from 'lucide-react'
import type { Agent } from '../api'
import { agentIcon, parseFunctionTags, type SkillGroup } from '../skill-groups'
import { ModalDialog } from './ModalDialog'

type Props = {
  open: boolean
  group: SkillGroup | null
  agents: Agent[]
  busy: boolean
  onClose: () => void
  onOpenPath: (path: string) => void
}

function formatTime(value: string | null, fallback = '未记录') {
  if (!value) return fallback
  const timestamp = Date.parse(value)
  return Number.isNaN(timestamp) ? value : new Date(timestamp).toLocaleString()
}

export function SkillDetailDialog({ open, group, agents, busy, onClose, onOpenPath }: Props) {
  if (!group) return null

  const summaryZh = group.items.find((item) => item.function_summary_zh?.trim())?.function_summary_zh?.trim() ?? ''
  const summaryEn = group.items.find((item) => item.function_summary_en?.trim())?.function_summary_en?.trim() ?? ''
  const description = group.items.find((item) => item.description.trim())?.description.trim() ?? ''
  const tags = Array.from(new Set(group.items.flatMap((item) => parseFunctionTags(item.function_tags))))

  return (
    <ModalDialog
      open={open}
      busy={busy}
      labelledBy="skill-detail-title"
      describedBy="skill-detail-description"
      className="skill-detail-dialog"
      onClose={onClose}
    >
      {(requestClose) => (
        <>
          <header className="modal-header skill-detail-header">
            <div>
              <div className="detail-title-row">
                <h2 id="skill-detail-title">{group.name}</h2>
                <span className="category-badge">{group.category}</span>
              </div>
              <p id="skill-detail-description">查看功能说明、分析结果和各 Agent 的安装状态。</p>
            </div>
            <button className="icon-button modal-close" onClick={requestClose} disabled={busy} title="关闭" aria-label="关闭 Skill 详情">
              <X aria-hidden="true" />
            </button>
          </header>

          <div className="skill-detail-content">
            <section className="detail-section" aria-labelledby="skill-summary-title">
              <h3 id="skill-summary-title">功能摘要</h3>
              <div className="summary-list">
                <div>
                  <span>中文</span>
                  <p>{summaryZh || '尚未生成中文总结。'}</p>
                </div>
                <div>
                  <span>English</span>
                  <p lang="en">{summaryEn || 'No English summary yet.'}</p>
                </div>
              </div>
            </section>

            <section className="detail-section" aria-labelledby="skill-tags-title">
              <h3 id="skill-tags-title">标签</h3>
              {tags.length > 0 ? (
                <div className="detail-tags">{tags.map((tag) => <span key={tag}>{tag}</span>)}</div>
              ) : (
                <p className="detail-empty">暂无标签</p>
              )}
            </section>

            <section className="detail-section" aria-labelledby="skill-description-title">
              <h3 id="skill-description-title">原始描述</h3>
              <p className={description ? 'detail-description' : 'detail-empty'}>
                {description || '该 Skill 没有提供原始描述。'}
              </p>
            </section>

            <section className="detail-section" aria-labelledby="skill-agents-title">
              <div className="detail-section-heading">
                <h3 id="skill-agents-title">Agent 状态</h3>
                <span>{group.items.length}/{agents.length} 已安装</span>
              </div>
              <div className="detail-agent-list">
                {agents.map((agent) => {
                  const item = group.items.find((entry) => entry.agent_id === agent.id)
                  const state = item?.status ?? 'missing'
                  const stateLabel = state === 'active' ? '使用中' : state === 'inactive' ? '暂不使用' : '未安装'
                  const icon = agentIcon(agent.name)
                  return (
                    <article className="detail-agent-row" key={agent.id}>
                      <div className="detail-agent-identity">
                        <span className="agent-item-icon">
                          {icon.src ? <img src={icon.src} alt="" /> : <span>{icon.label}</span>}
                        </span>
                        <div>
                          <strong>{agent.name}</strong>
                          <span className={`detail-status ${state}`}>{stateLabel}</span>
                        </div>
                      </div>

                      {item ? (
                        <div className="detail-agent-data">
                          <div className="detail-path-line">
                            <code>{item.path}</code>
                            <button onClick={() => onOpenPath(item.path)} disabled={busy} title={`打开 ${agent.name} Skill 目录`}>
                              <FolderOpen aria-hidden="true" />
                              打开目录
                            </button>
                          </div>
                          <dl className="detail-times">
                            <div><dt>更新时间</dt><dd>{formatTime(item.updated_at)}</dd></div>
                            <div><dt>扫描时间</dt><dd>{formatTime(item.last_scanned_at)}</dd></div>
                            <div><dt>分析时间</dt><dd>{formatTime(item.analyzed_at, '尚未分析')}</dd></div>
                          </dl>
                        </div>
                      ) : (
                        <p className="detail-agent-missing">此 Agent 尚未安装该 Skill。</p>
                      )}
                    </article>
                  )
                })}
              </div>
            </section>
          </div>

          <footer className="modal-footer skill-detail-footer">
            <button onClick={requestClose} disabled={busy}>关闭</button>
          </footer>
        </>
      )}
    </ModalDialog>
  )
}
