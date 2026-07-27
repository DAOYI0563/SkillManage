# 现代化技能详情 UI

## Goal

让用户在 Skills 主工作区中快速扫读、筛选并查看完整详情，同时不丢失当前列表上下文；明确区分“打开详情”和“选择批量操作”两种意图，并把现有界面收敛为安静、紧凑、适合重复操作的现代 Windows 桌面应用。

## Confirmed Facts

- `frontend/src/components/SkillCard.tsx:18-30` 将整张卡片声明为按钮，鼠标点击或 Enter/Space 都调用 `onToggleSelect()`；卡内复选框在 `:33-35` 又执行同一选择动作。因此当前没有“打开详情”的主交互。
- `frontend/src/main.tsx:31` 已用 `selectedKeys` 维护批量选择，卡片装配位于 `:598-609`；详情打开状态可以作为独立 UI 状态，不应复用选择集合。
- `frontend/src/api.ts:14-29` 的既有 `Skill` DTO 已包含名称、原始描述、路径、状态、更新时间、扫描时间、中英文总结、分类、标签与分析时间。首版详情不需要新增 Tauri command 或 IPC 字段。
- 同名 Skill 会由 `frontend/src/skill-groups.ts` 聚合为一个 `SkillGroup`，其中 `items` 保留各 Agent 的独立安装记录；详情需要同时表达聚合信息与逐 Agent 状态，不能只展示第一项。
- `SystemSettingsDialog` 与 `CloudSyncDialog` 已复用 `.dialog-backdrop`，但代码搜索未发现 Escape 关闭、焦点进入/约束/恢复或背景滚动锁。新详情窗不能继续复制这一缺口。
- `frontend/src/styles.css` 是唯一全局样式入口，当前没有 Tailwind、CSS Modules、组件库或前端测试框架；新视觉应沿用现有文件边界，除非规划阶段确认引入依赖有明确收益。
- 当前视觉大量使用径向/线性渐变、20px 以上圆角、悬浮大阴影与玻璃效果，并在 `frontend/src/styles.css:38` 设置 `body { min-width: 1100px; }`。这与本次期望的安静、清晰、可扫读的工具界面存在偏差。
- Tauri 主窗口当前默认 `1440x920`、最小 `1060x680`；产品是 Windows-only 桌面应用，但固定格式控件仍需在最小窗口、常规桌面和窄预览下保持无重叠、无裁切。

## Research Direction

- Linear Peek：在不离开列表/看板上下文的前提下查看完整对象信息，并支持 Escape 关闭；适合作为“卡片 -> 轻量详情层”的信息架构参考。
- Fluent 2：临时 UI 关闭后焦点不能丢失，交互与文本需要足够对比度，布局缩放后仍应保持层级与可操作性。
- React Aria modal guidance：可关闭详情层应进入并约束焦点、阻止背景滚动、支持 Escape/遮罩关闭，并在卸载后把焦点还给触发项。
- Material 3 card guidance：卡片用于单一主题的摘要与主要动作；完整元数据应进入详情视图，避免把所有字段继续堆入卡片。

详细来源与设计含义见 `research/modern-app-patterns.md`。

## Requirements

1. 现代化范围覆盖完整 Skills 主工作区：应用壳层、侧栏、页头、搜索/筛选工具栏、批量栏、分类段、技能卡片、详情窗、空状态和反馈状态形成统一体验。
2. 系统设置与云同步保留现有信息架构和业务流程，只同步新的视觉 token、图标语言和共用 modal 行为。
3. 点击卡片主体或通过键盘激活卡片时打开对应 SkillGroup 的详情小窗；复选框是批量选择的唯一单项入口，不能同时打开详情。
4. Agent 图标、AI 分析、删除等卡内命令保持独立动作，触发时不得误开详情；破坏性操作语义和 pending 禁用逻辑保持不变。
5. 详情窗展示名称、分类、标签、中文/英文总结、原始描述，以及每个 Agent 的安装/启用状态、路径和时间信息；缺失字段使用克制的空状态，不展示伪造数据。
6. 详情窗支持显式关闭按钮、Escape、非忙碌状态下的遮罩关闭、初始焦点、Tab 焦点约束、背景滚动锁与关闭后的触发卡片焦点恢复。
7. 卡片继续承担可扫读摘要：标题、分类、Agent 状态、简短总结与少量高频动作；长描述和次要元数据只出现在详情窗。
8. 现代化视觉使用清晰层级、稳定间距、有限圆角、克制阴影与多色语义状态；避免营销式大标题、装饰性渐变/光斑、卡片套卡片和仅靠颜色表达状态。
9. 保留现有搜索、分类筛选、Agent 筛选、批量操作、分析、启停、删除、云同步和系统设置业务能力，不修改 Rust/SQLite/WebDAV/LLM 合同。
10. 所有新增按钮使用熟悉图标并提供可访问名称/tooltip；文本、徽章、工具栏、卡片和详情内容在支持的窗口尺寸下不得重叠或改变固定控件尺寸。
11. 详情、系统设置与云同步弹窗使用一致、克制的进入/退出动效；关闭时必须先播放退出帧再卸载，`prefers-reduced-motion` 下不得产生位移或缩放。

## Acceptance Criteria

- [x] 鼠标点击卡片主体以及键盘 Enter/Space 会打开正确的详情；点击复选框只改变批量选择，点击 Agent/分析/删除只执行原命令。
- [x] 同名 Skill 的详情完整列出各 Agent 记录，状态、路径与时间来自既有 DTO；null/空标签/未分析等情况有明确且不误导的展示。
- [x] 详情可由关闭按钮、Escape 和遮罩关闭；打开后焦点进入窗体，Tab 不进入背景，关闭后返回触发卡片，背景在打开期间不可滚动。
- [x] 主工作区在 Tauri 最小窗口 `1060x680`、常规 `1440x920` 与窄预览 `390x844` 下无横向溢出、文字遮挡、工具栏/卡片跳动或弹窗越界。
- [x] 视觉检查确认主次层级清楚、卡片便于扫读、颜色对比可辨、没有新增装饰性光斑/大面积渐变或嵌套卡片。
- [x] 三个弹窗进入时存在可观测的 opacity/transform 中间帧；关闭按钮、Escape 与遮罩在退出期间保持 top layer，完成后再恢复焦点；reduced-motion 无位移、缩放或关闭延迟。
- [ ] `npm --prefix frontend run typecheck` 与 `npm --prefix frontend run build` 已通过；卡片详情、批量选择、Agent 状态与已有两个 Dialog 已在 Chromium + Tauri mock 中覆盖，真实 Windows WebView2 窗口级手工冒烟待补。

## Out Of Scope

- Rust、SQLite、WebDAV、LLM prompt/分析任务或 IPC DTO 变更。
- 新增 Skill 内容编辑、Markdown 渲染、文件树浏览或路径修改能力。
- 暗色主题、主题切换、品牌重命名或新的导航层级。
- 重写系统设置与云同步的业务流程。
