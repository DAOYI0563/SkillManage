# 现代化技能详情 UI：技术设计

## 设计摘要

本次只改 React/TypeScript 展示层。现有 Rust command、SQLite、文件系统、WebDAV、LLM 和 `Skill` DTO 均保持不变。主工作区从“点击整卡选择”改为“点击整卡查看详情”，批量选择只由复选框触发；新增一个共用 modal 基础组件，并让详情、系统设置和云同步使用一致的键盘、焦点和关闭行为。

视觉上把当前玻璃拟态工作区收敛为安静、紧凑的桌面工具：边到边应用壳层、侧栏边界、低层级表面、8px 左右圆角、有限阴影、蓝色主操作和清晰的绿/黄/红语义状态。卡片继续是重复内容单元，页面区段和详情内部不再套装饰性卡片。

## 架构边界

| 文件 | 责任与变更 |
|---|---|
| `frontend/package.json`、`frontend/package-lock.json` | 增加 `lucide-react`，只用于工具与命令图标；不引入组件库、状态库或 CSS 框架。 |
| `frontend/src/components/ModalDialog.tsx` | 新增原生 `<dialog>` 封装，统一 top layer、Escape、遮罩、焦点、滚动锁和 busy 关闭保护。 |
| `frontend/src/components/SkillDetailDialog.tsx` | 新增只读 SkillGroup 详情及“打开目录”命令。 |
| `frontend/src/components/SkillCard.tsx` | 卡片主体改为打开详情；复选框保留唯一的单项批量选择入口；嵌套命令阻止冒泡。 |
| `frontend/src/components/SystemSettingsDialog.tsx` | 保留所有表单和 WebDAV 流程，只迁移到共用 modal 并统一图标。 |
| `frontend/src/components/CloudSyncDialog.tsx` | 保留预览、冲突决策和执行流程，只迁移到共用 modal 并统一图标。 |
| `frontend/src/skill-groups.ts` | 增加纯 `function_tags` JSON 解析 helper；不改变 `SkillGroup.key`、分组、排序或批量语义。 |
| `frontend/src/main.tsx` | 持有详情 key、派生当前详情、接线卡片/详情；替换 Unicode 工具图标；清理无行为的侧栏折叠按钮。 |
| `frontend/src/styles.css` | 重构视觉 token、应用壳层、工作区、卡片、modal、详情和三个验收视口的响应式规则。 |

组件继续只上抛用户意图，不能直接导入 `api`。`api.openPath()` 仍由 `App` 调用，因此 `frontend/src/api.ts` 和 Rust command 不需要修改。

## 状态与数据流

### 详情打开状态

`App` 新增 `detailGroupKey: string | null`，不保存 `SkillGroup` 对象。卡片列表继续使用按 Agent 筛选后的分组，详情则从全量 Skills 分组派生，避免把被筛掉但实际已安装的 Agent 误报为“未安装”：

```text
SkillCard onOpenDetails(group.key)
        -> detailGroupKey
        -> allSkillGroups.find(group.key)
        -> SkillDetailDialog(group)
```

当前详情从 `allSkillGroups` 派生，因此 Skills 刷新后不会保留过期 DTO，且在单 Agent 列表中打开时仍能列出所有配置 Agent 的真实状态。若刷新让 key 消失，详情按 `group === null` 关闭。详情状态与 `selectedKeys` 完全独立，打开或关闭详情都不会改变批量选择。

### 卡片事件边界

| 入口 | 结果 |
|---|---|
| 卡片主体点击 | 打开对应详情。 |
| 卡片获得焦点后 Enter/Space | 阻止默认滚动并打开对应详情。 |
| 复选框点击/键盘操作 | 只切换 `selectedKeys`；不打开详情。 |
| Agent、AI 分析、删除按钮 | 只执行原有命令；不打开详情。 |

卡片保留非原生可点击容器的 `role="button"` 与 `tabIndex={0}`，移除表示选择状态的 `aria-pressed`，改用 `aria-haspopup="dialog"` 和指向详情意图的可访问名称。选中视觉只表达复选框状态，不改变卡片主动作。

### 详情数据

详情不发起新的 IPC。展示规则如下：

- 名称与分类来自当前 `SkillGroup`。
- 中文总结、英文总结和原始描述按 `group.items` 的既有排序选择第一个非空值；当前排序优先 active，再按 Agent 名称，保证结果稳定。
- 标签对所有 item 的 `function_tags` 做 JSON 数组解析、去空白和去重；非法 JSON、非数组或非字符串成员被忽略并显示“暂无标签”，不把原始 JSON 当作标签。
- Agent 区域按当前配置的 `agents` 顺序逐行展示。存在 item 时显示 active/inactive、实际路径、更新时间、扫描时间和分析时间；不存在 item 时明确显示“未安装”，不构造路径或时间。
- 路径使用可换行的等宽文本；只有存在 item 时显示“打开目录”，并把真实 `item.path` 上抛给 `App`。
- 时间使用本地格式化；`null` 使用“未记录”或“尚未分析”，无效字符串原样显示，避免伪造时间。

如果同名 Skill 在不同 Agent 中的描述不一致，首版展示稳定的主描述，并由逐 Agent 路径与状态说明记录来源；不新增版本对比能力。

## 共用 Modal 设计

`ModalDialog` 使用 WebView2 支持的原生 `<dialog>.showModal()`，外层 dialog 覆盖视口且背景透明，内层 `.modal-surface` 承载实际内容。这样 `::backdrop` 负责遮罩，点击 surface 之外才算遮罩点击。

建议 props：

```ts
type Props = {
  open: boolean
  busy?: boolean
  labelledBy: string
  describedBy?: string
  className?: string
  initialFocusRef?: RefObject<HTMLElement | null>
  returnFocusRef?: RefObject<HTMLElement | null>
  onClose: () => void
  children: (requestClose: () => void) => ReactNode
}
```

生命周期合同：

1. `open` 从 false 变 true 时优先记录显式 `returnFocusRef`，否则记录 `document.activeElement`；随后调用 `showModal()`、锁定 `body` 滚动，并把焦点放到 `initialFocusRef`、`[data-autofocus]` 或第一个可聚焦控件。云同步在异步预览期间会禁用触发按钮，因此必须传显式返回引用。
2. 原生 modal 让背景 inert，并把 Tab/Shift+Tab 约束在 top layer；不额外维护一份手写 focus trap。
3. `cancel` 事件始终 `preventDefault()`；非 busy 时调用共用 `requestClose()`，busy 时保持打开。
4. 点击外层 dialog 且 pointer 起止都未进入 `.modal-surface` 时，非 busy 状态调用 `requestClose()`；内容区点击不关闭。
5. `requestClose()` 先设置内部 `closing` 展示状态；surface 的 opacity transition 完成后才调用父层 `onClose()`，并用有限 fallback 防止 transition 事件缺失导致弹窗卡死。
6. `open` 变 false 或组件卸载时关闭 dialog、恢复原 `body.style.overflow`，并在记录的返回元素仍连接 DOM 时恢复焦点。
7. 所有显式关闭按钮通过 render prop 获得同一个 `requestClose()`，父层 `onClose()` 仍是业务 open 状态的唯一写入口，不形成第二个业务状态源。

动效合同基于 Fluent 2、Chrome、Material 与 NN/g 的主流建议：surface 进入 `180ms`、退出 `140ms`，backdrop 进入 `160ms`、退出 `120ms`；只动画 opacity 与 transform，起点为 `translateY(8px) scale(.985)`。进入使用 `cubic-bezier(.2, 0, 0, 1)`，退出使用 `cubic-bezier(.4, 0, 1, 1)`。进入由 `@starting-style` 支持 top-layer 初始帧，退出期间保留 `<dialog open>`，不能先卸载 React DOM。`prefers-reduced-motion: reduce` 下 surface 固定为 `transform: none`，关闭直接通知父层，不等待 transition。

当前三个 modal 不会嵌套；`App` 保持一次只打开一个 modal 的交互约束。若将来需要嵌套，再把滚动锁扩展为引用计数，而不在本次预先增加复杂度。

## 详情信息结构

详情 surface 最大宽度约 820px、最大高度受视口约束，内部独立滚动：

```text
标题栏：名称 / 分类 / 关闭
摘要区：中文总结、英文总结
标签行：去重后的标签
描述区：原始描述或空状态
Agent 列表：Agent、状态、路径、时间、打开目录
底部：关闭
```

Agent 记录使用带分隔线的平铺列表，不再把每一行做成卡片。详情只提供低风险的“打开目录”和“关闭”；分析、启停、复制与删除继续留在卡片和批量栏，避免在首版创造第二套写操作流程。

## 视觉系统

### Token

- 背景：`#f4f6f8`；主表面：`#ffffff`；次表面：`#f8fafc`。
- 主文本：`#18212f`；次文本：`#5f6b7a`；边框：`#d8dee7`。
- 主操作：蓝色 `#2563eb`，hover 使用更深蓝；不使用紫蓝渐变。
- 语义色：绿色 active/success、琥珀色 inactive/offline/warning、红色 destructive/error；均同时配文字或图标，不能只靠颜色。
- 圆角：表单/按钮 6px，卡片/modal 8px，圆形图标和状态点可保留 50%。
- 阴影：只给 top-layer modal 和必要的悬停层级使用轻量阴影；侧栏、工具栏、页面区段不用漂浮大阴影。
- 字体沿用 Segoe UI/system stack；字号不随 viewport 宽度缩放；所有 `letter-spacing` 归零。

### 布局

- `.app-shell` 改为无外层装饰卡片的两列壳层，侧栏通过右边框与内容区分隔。
- 侧栏宽度在桌面保持约 280-300px；内部配置区用标题、间距和分隔线组织，不套多层浮动卡片。
- 页头使用紧凑标题；搜索和筛选占主要空间，命令按钮形成可换行工具栏。
- 批量栏在未选择时保持稳定高度；按钮禁用而不移除，避免布局跳动。
- Skill 网格用稳定的 `minmax()` 列宽；卡片高度由明确的最小高度和摘要行数控制，hover 不做位移。
- Lucide 图标统一为 16-18px；纯图标按钮维持固定 32/36px 方形并带 `title`、`aria-label`。
- 删除无实际状态或行为的侧栏折叠按钮；不伪造一个不可用控制。

## 响应式设计

| 视口 | 预期布局 |
|---|---|
| `1440x920` | 两列壳层，内容区多列卡片，工具栏单行或自然换行，modal 居中。 |
| `1060x680` | 保持侧栏 + 内容两列；侧栏收窄，工具栏分行，卡片降列，modal 高度内滚动。 |
| `390x844` | 仅用于 CSS 窄预览：移除 `body` 固定最小宽度，壳层改单列，侧栏取消 sticky，工具栏/批量栏折行，卡片单列，modal 接近全宽且内容内滚动。 |

Tauri 实际最小窗口仍是 `1060x680`，本次不修改 `tauri.conf.json`。`390x844` 用于捕获硬编码宽度、长路径和弹窗越界，不代表新增移动端发行目标。

## 可访问性与键盘

- 所有工具命令使用原生 button；非原生卡片和 Agent 项保留完整键盘激活。
- focus-visible 使用高对比轮廓，不能用阴影或颜色变化替代。
- modal 标题通过 `aria-labelledby` 关联，可选说明通过 `aria-describedby` 关联。
- 关闭按钮使用 Lucide `X`，有明确的 `aria-label` 和 tooltip。
- 标签、状态和 pending 均有文字；路径、长单词和中英文内容允许安全换行。
- `prefers-reduced-motion` 下移除非必要 transition；不新增大幅动画。

## 兼容性与权衡

- 选择原生 `<dialog>`：Windows WebView2 已提供 top layer、背景 inert 和焦点约束，代码量和失配风险低于手写 Tab trap；代价是样式需要使用 `::backdrop`，浏览器预览也必须使用支持 dialog 的现代 Chromium。
- 选择 `lucide-react`：能消除 Unicode 字形在不同 Windows 字体下的不一致；代价是新增一个纯前端依赖和 lockfile 变更。
- 不引入 Radix/React Aria：当前只有三个 modal，原生 dialog 足以满足合同，避免为单一能力引入更大的组件体系。
- 不新增前端测试框架：本任务的主要风险是布局与 WebView 交互，先用 strict typecheck、production build、键盘冒烟和截图矩阵验证；纯标签 parser 可通过浏览器/控制台样例和代码审查覆盖。若后续继续增加纯逻辑，再单独规划测试框架。
- 不修改 DTO：详情首版接受稳定主描述规则，避免为了跨 Agent 内容差异扩大 Rust/IPC 范围。

## 迁移、发布与回滚

没有数据库或配置迁移。实现按“共用 modal -> 详情 -> 主工作区样式 -> 既有 dialog 迁移”的顺序推进，每一步都能独立 typecheck/build。

- 若 `<dialog>` 在真实 WebView2 出现兼容问题，回滚 `ModalDialog` 使用者到现有遮罩结构；业务状态和 IPC 不受影响。
- 若完整视觉重构在最小窗口产生回归，可单独回滚 `styles.css`，详情状态与数据结构仍可保留。
- 若 Lucide 造成构建/体积问题，移除依赖并把图标回退为已有静态 Agent 图标和文本按钮；不影响命令合同。
- 设置和云同步迁移放在详情 modal 验证之后；出现行为回归时可只回滚这两个组件的外壳，不撤销详情功能。

## 验证映射

- 卡片/复选框/嵌套按钮事件矩阵验证 PRD 交互要求。
- active、inactive、未安装、null 时间、空描述、合法/非法标签 JSON 验证详情数据要求。
- 关闭按钮、Escape、遮罩、Tab/Shift+Tab、busy、滚动锁、焦点恢复验证 modal 合同。
- `1440x920`、`1060x680`、`390x844` 截图与横向溢出检查验证响应式和视觉要求。
- 系统设置保存路径、WebDAV 配置和云同步预览/冲突流程冒烟验证共用 modal 迁移没有改变业务。
