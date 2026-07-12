import type { Agent } from '../api'
import { agentIcon, categoryTone, type SkillGroup } from '../skill-groups'

type Props = {
  group: SkillGroup
  agents: Agent[]
  checked: boolean
  disabled: boolean
  llmConfigured: boolean
  onToggleSelect: (key: string) => void
  onAgentClick: (group: SkillGroup, agent: Agent) => void
  onAnalyze: (group: SkillGroup) => void
  onDelete: (group: SkillGroup) => void
}

export function SkillCard({ group, agents, checked, disabled, llmConfigured, onToggleSelect, onAgentClick, onAnalyze, onDelete }: Props) {
  return (
    <article
      className={`skill-card selectable-card ${checked ? 'selected' : ''}`}
      role="button"
      tabIndex={0}
      aria-pressed={checked}
      title="点击卡片任意位置选择/取消选择"
      onClick={() => onToggleSelect(group.key)}
      onKeyDown={(event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault()
          onToggleSelect(group.key)
        }
      }}
    >
      <div className="skill-card-top">
        <label className="select-box" title="选择用于批量操作" onClick={(event) => event.stopPropagation()}>
          <input type="checkbox" checked={checked} onChange={() => onToggleSelect(group.key)} />
          <span />
        </label>
        <span className={`category-badge tone-${categoryTone(group.category)}`}>{group.category}</span>
      </div>
      <h3>{group.name}</h3>
      <div className="agent-icon-row">
        {agents.map((agent) => {
          const item = group.items.find((entry) => entry.agent_id === agent.id)
          const active = item?.status === 'active'
          const icon = agentIcon(agent.name)
          return (
            <button
              key={agent.id}
              className={`agent-icon ${active ? 'lit' : 'dim'}`}
              title={`${agent.name}：${active ? '使用中，点击设为暂不使用' : item ? '暂不使用，点击点亮' : '未安装，点击复制并启用'}`}
              onClick={(event) => { event.stopPropagation(); onAgentClick(group, agent) }}
              disabled={disabled}
              aria-label={`${icon.label} ${active ? '使用中' : '未使用'}`}
            >
              {icon.src ? <img src={icon.src} alt="" /> : <span>{icon.label}</span>}
            </button>
          )
        })}
      </div>
      {group.summary ? <p className="description primary-summary">{group.summary}</p> : <div className="unanalysed">尚未生成 AI 总结。点击“AI分析”或批量分析后展示一句中文功能介绍。</div>}
      <div className="card-actions">
        <button className="spark-button" onClick={(event) => { event.stopPropagation(); onAnalyze(group) }} disabled={!llmConfigured || disabled}>✦ AI分析</button>
        <button className="danger ghost-danger" onClick={(event) => { event.stopPropagation(); onDelete(group) }} disabled={disabled}>⌫ 删除</button>
      </div>
    </article>
  )
}
