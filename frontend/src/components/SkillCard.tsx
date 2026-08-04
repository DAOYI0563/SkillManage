import { Sparkles, Trash2 } from 'lucide-react'
import type { Agent } from '../api'
import { agentIcon, categoryTone, type SkillGroup } from '../skill-groups'

type Props = {
  group: SkillGroup
  agents: Agent[]
  checked: boolean
  disabled: boolean
  llmConfigured: boolean
  onOpenDetails: (key: string) => void
  onToggleSelect: (key: string) => void
  onAgentClick: (group: SkillGroup, agent: Agent) => void
  onAnalyze: (group: SkillGroup) => void
  onDelete: (group: SkillGroup) => void
}

export function SkillCard({ group, agents, checked, disabled, llmConfigured, onOpenDetails, onToggleSelect, onAgentClick, onAnalyze, onDelete }: Props) {
  return (
    <article
      className={`skill-card selectable-card ${checked ? 'selected' : ''}`}
      role="button"
      tabIndex={0}
      aria-haspopup="dialog"
      aria-label={`查看 ${group.name} 详情`}
      title="查看 Skill 详情"
      onClick={(event) => {
        event.currentTarget.focus()
        onOpenDetails(group.key)
      }}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault()
          onOpenDetails(group.key)
        }
      }}
    >
      <div className="skill-card-top">
        <label className="select-box" title="选择用于批量操作" onClick={(event) => event.stopPropagation()}>
          <input type="checkbox" checked={checked} onChange={() => onToggleSelect(group.key)} aria-label={`选择 ${group.name}`} />
        </label>
        <span className={`category-badge tone-${categoryTone(group.category)}`}>{group.category}</span>
      </div>
      <h3>{group.name}</h3>
      <div className="skill-card-tags" aria-label={group.tags.length > 0 ? `标签：${group.tags.join('、')}` : '暂无标签'}>
        {group.tags.slice(0, 3).map((tag) => <span key={tag}>{tag}</span>)}
        {group.tags.length > 3 && <span className="tag-overflow">+{group.tags.length - 3}</span>}
        {group.tags.length === 0 && <span className="tag-empty">Untagged</span>}
      </div>
      <div className="agent-icon-row">
        {agents.map((agent) => {
          const item = group.items.find((entry) => entry.agent_id === agent.id)
          const active = item?.status === 'active'
          const icon = agentIcon(agent.name)
          const stateLabel = active ? '使用中' : item ? '暂不使用' : '未安装'
          return (
            <button
              key={agent.id}
              className={`agent-icon ${active ? 'lit' : 'dim'}`}
              title={`${agent.name}：${active ? '使用中，点击设为暂不使用' : item ? '暂不使用，点击点亮' : '未安装，点击复制并启用'}`}
              onClick={(event) => { event.stopPropagation(); onAgentClick(group, agent) }}
              disabled={disabled}
              aria-label={`${icon.label} ${stateLabel}`}
            >
              {icon.src ? <img src={icon.src} alt="" /> : <span>{icon.label}</span>}
            </button>
          )
        })}
      </div>
      {group.summary ? <p className="description primary-summary">{group.summary}</p> : <div className="unanalysed">尚未生成 AI 总结。点击“AI分析”或批量分析后展示一句中文功能介绍。</div>}
      <div className="card-actions">
        <button className="spark-button" onClick={(event) => { event.stopPropagation(); onAnalyze(group) }} disabled={!llmConfigured || disabled}>
          <Sparkles aria-hidden="true" />
          AI 分析
        </button>
        <button className="danger ghost-danger" onClick={(event) => { event.stopPropagation(); onDelete(group) }} disabled={disabled}>
          <Trash2 aria-hidden="true" />
          删除
        </button>
      </div>
    </article>
  )
}
