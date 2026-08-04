import { Check, Tags, X } from 'lucide-react'
import { UNTAGGED_TAG } from '../skill-groups'

type Props = {
  tags: string[]
  selectedTags: Set<string>
  disabled: boolean
  onToggle: (tag: string) => void
  onClear: () => void
}

export function TagFilter({ tags, selectedTags, disabled, onToggle, onClear }: Props) {
  const count = selectedTags.size
  return (
    <details className="tag-filter">
      <summary>
        <Tags aria-hidden="true" />
        <span>标签</span>
        {count > 0 && <strong>{count}</strong>}
      </summary>
      <div className="tag-filter-menu">
        <div className="tag-filter-heading">
          <span>按标签缩小目录</span>
          {count > 0 && (
            <button type="button" className="tag-clear" onClick={onClear} disabled={disabled} title="清除标签筛选" aria-label="清除标签筛选">
              <X aria-hidden="true" />
            </button>
          )}
        </div>
        <label className={`tag-option ${selectedTags.has(UNTAGGED_TAG) ? 'selected' : ''}`}>
          <input type="checkbox" checked={selectedTags.has(UNTAGGED_TAG)} onChange={() => onToggle(UNTAGGED_TAG)} disabled={disabled} />
          <span>Untagged</span>
          {selectedTags.has(UNTAGGED_TAG) && <Check aria-hidden="true" />}
        </label>
        {tags.map((tag) => (
          <label className={`tag-option ${selectedTags.has(tag) ? 'selected' : ''}`} key={tag}>
            <input type="checkbox" checked={selectedTags.has(tag)} onChange={() => onToggle(tag)} disabled={disabled} />
            <span>{tag}</span>
            {selectedTags.has(tag) && <Check aria-hidden="true" />}
          </label>
        ))}
        {tags.length === 0 && <p className="tag-filter-empty">当前目录还没有 AI 标签。</p>}
      </div>
    </details>
  )
}
