import type { Skill } from './api'

export type SkillGroup = {
  key: string
  name: string
  items: Skill[]
  summary: string | null
  category: string
  tags: string[]
}

export const UNTAGGED_TAG = '__untagged__'

export function parseFunctionTags(value: string | null | undefined): string[] {
  if (!value?.trim()) return []
  try {
    const parsed: unknown = JSON.parse(value)
    if (!Array.isArray(parsed)) return []
    return Array.from(new Set(
      parsed
        .filter((tag): tag is string => typeof tag === 'string')
        .map((tag) => tag.trim())
        .filter(Boolean)
    ))
  } catch {
    return []
  }
}

function limitChineseSummary(value: string) {
  const normalized = value.replace(/\s+/g, ' ').trim()
  const first = normalized.match(/^.+?[。！？!?]/)?.[0] ?? normalized
  const clipped = first.slice(0, 90).replace(/[，,；;：:、\s]+$/, '')
  return clipped && !/[。！？!?]$/.test(clipped) ? `${clipped}。` : clipped
}

export function agentIcon(name: string | null | undefined) {
  const value = (name || '?').trim()
  const normalized = value.toLowerCase()
  if (normalized === 'codex') return { src: '/icons/codex.svg', label: 'Codex' }
  if (normalized === 'claude') return { src: '/icons/claude.svg', label: 'Claude' }
  if (normalized === 'opencode' || normalized === 'open-code') return { src: '/icons/opencode.svg', label: 'OpenCode' }
  return { src: '', label: /^[a-z0-9]/i.test(value) ? value.slice(0, 2).toUpperCase() : value.slice(0, 2) }
}

export function categoryTone(category: string) {
  const tones = ['violet', 'blue', 'teal', 'orange', 'pink']
  const total = Array.from(category || '未分类').reduce((acc, char) => acc + char.charCodeAt(0), 0)
  return tones[total % tones.length]
}

export function groupSkills(skills: Skill[]): SkillGroup[] {
  const map = new Map<string, Skill[]>()
  for (const skill of skills) {
    const key = skill.name.trim().toLowerCase() || String(skill.id)
    const list = map.get(key) ?? []
    list.push(skill)
    map.set(key, list)
  }
  return Array.from(map.entries()).map(([key, items]) => {
    const sorted = [...items].sort((a, b) => {
      if (a.status !== b.status) return a.status === 'active' ? -1 : 1
      return (a.agent_name || '').localeCompare(b.agent_name || '')
    })
    const summarySource = sorted.find((item) => item.function_summary_zh)?.function_summary_zh ?? null
    const category = sorted.find((item) => item.function_category)?.function_category || '未分类'
    const tags = Array.from(new Set(sorted.flatMap((item) => parseFunctionTags(item.function_tags)))).sort((a, b) => a.localeCompare(b))
    return { key, name: sorted[0]?.name ?? key, items: sorted, summary: summarySource ? limitChineseSummary(summarySource) : null, category, tags }
  }).sort((a, b) => a.category.localeCompare(b.category) || a.name.localeCompare(b.name))
}

export function groupMatchesTag(group: SkillGroup, tag: string) {
  return tag === UNTAGGED_TAG ? group.tags.length === 0 : group.tags.includes(tag)
}

export function summarizeUniqueSkills(skills: Skill[]) {
  const groups = groupSkills(skills)
  const active = groups.filter((group) => group.items.some((item) => item.status === 'active')).length
  return { total: groups.length, active, inactive: groups.length - active }
}
