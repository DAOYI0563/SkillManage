# React 组件规范

## 当前组件形态

项目使用具名函数组件与文件内 `Props` 类型：

```tsx
type Props = {
  open: boolean
  busy: boolean
  onClose: () => void
  onSavePath: (agent: Agent, path: string) => Promise<void>
}

export function SystemSettingsDialog(
  { open, agents, busy, onClose, onSavePath }: Props
) {
  // 只维护该对话框的路径草稿、保存状态和局部错误
}
```

参考：`frontend/src/components/SkillCard.tsx`、`frontend/src/components/SystemSettingsDialog.tsx`。上例为后者真实签名的换行展示。

## 组件职责

- 组件负责渲染、输入、键盘/鼠标交互和局部展示状态。
- 父层负责业务用例、Tauri 调用、全局刷新和破坏性确认。
- `SkillCard` 通过 `onAgentClick`、`onAnalyze`、`onDelete` 上抛意图，不直接调用 `api`。
- `SystemSettingsDialog` 可维护表单草稿和单行保存状态，但真实保存由 `onSavePath` 完成。

如果组件必须同时知道 Agent、Skill、数据库路径、LLM 配置和多个 command，说明边界过宽，应把业务协调移出组件。

## Props 约定

- 在只有一个组件使用时，使用文件内 `type Props`；不要创建泛化的 `types.ts`。
- 领域对象从 `frontend/src/api.ts` 或领域 helper 导入，禁止复制一份相似接口。
- 回调应表达用户意图，而不是暴露 DOM event；例如 `onDelete(group)` 优于 `onClick(event)`。
- 异步回调用 `Promise<void>` 明确表示等待关系，如 `onSavePath`。
- 多个互斥值使用联合类型，不使用自由字符串。
- `busy`、`disabled` 等 pending 状态必须从拥有异步操作的父层传入，叶组件据此禁止重复提交。

## 事件传播

可选择卡片内部还包含按钮和 checkbox。嵌套交互必须阻止冒泡，避免一次点击同时触发父卡片选择：

```tsx
onClick={(event) => {
  event.stopPropagation()
  onAnalyze(group)
}}
```

参考 `SkillCard` 的 Agent 图标、AI 分析和删除按钮。只有存在真实嵌套点击语义时才使用 `stopPropagation()`。

## 可访问性

- 优先使用原生 `button`、`input`、`select`。
- 非原生可点击容器必须同时提供 `role="button"`、`tabIndex={0}`、Enter/Space 键盘处理和可见 focus 样式。
- Toggle/选择状态使用 `aria-pressed` 或真实 checkbox。
- 图标按钮必须有 `aria-label` 或有意义的 `title`；装饰性 `<img>` 使用空 `alt`，其可访问名称由外层按钮提供。
- Dialog 使用 `role="dialog"`、`aria-modal="true"` 和标题关联。参考 `SystemSettingsDialog`。
- pending 状态下禁用会触发写操作或关闭流程的控件。

## 样式约定

- 使用 `styles.css` 中的全局类和 CSS variables，不在 JSX 中堆叠 inline style。
- 状态通过语义类组合：`selected`、`lit`、`dim`、`success`、`error`、`path-offline`。
- 新类名描述组件/状态职责，不使用仅表示颜色的名称作为业务类。
- 响应式规则与所属组件样式放在同一逻辑区域；当前设置对话框在 `@media (max-width: 900px)` 下折为单列。
- 颜色一律复用 `:root` 语义 token（`--surface-*`、`--text-*`、`--primary-soft-*`、`--success/warning/danger-*` 等），不在组件或规则中写死色值。
- 暗色主题由 `styles.css` 顶部 `:root[data-theme="dark"]` 覆盖同一套 token 实现；前端根据偏好设置 `html[data-theme]`（“跟随系统”时用 `matchMedia('(prefers-color-scheme: dark)')` 实时解析），主题偏好经 `get_theme`/`set_theme` 持久化在 `settings.json`。新增浅色/深色配色只需改 token，不复制组件样式。
- 分类 tone 徽章（`.tone-*`）浅色值写在类内，深色变体放在 `:root[data-theme="dark"] .tone-*` 中覆盖。

## Dialog 与破坏性操作

- Dialog 局部校验和保存错误可以留在 Dialog 内。
- 删除等破坏性操作由业务容器生成精确路径预览并确认；`SkillCard` 只上抛 `onDelete`。
- 确认文案必须说明删除文件还是只移除配置。参考 `main.tsx` 的 Skill 删除与 Agent 移除采用不同文案。

### 共用 Modal 合同

可关闭的业务弹窗使用 `ModalDialog`，由父层 React `open` 保持唯一业务事实源。`ModalDialog` 可以持有仅用于退出帧的局部 `closing` 展示状态，但调用者不得直接操作 DOM `close()`；`busy` 为 true 时关闭按钮、Escape 和遮罩都必须失效。

`ModalDialog.children` 是 render prop，向弹窗内容提供统一的 `requestClose()`。所有页头、页脚关闭按钮都必须调用它；Escape 与遮罩也走同一路径。`requestClose()` 先进入退出状态，surface transition 完成后才调用父层 `onClose()`，这样 React 不会在第一帧就卸载 dialog：

```tsx
// 错误：父状态立即变 false，退出 transition 没有 DOM 可以播放。
<ModalDialog open={open} onClose={onClose}>
  {() => <button onClick={onClose}>关闭</button>}
</ModalDialog>

// 正确：ModalDialog 控制短暂的 closing 展示状态，父层仍拥有 open。
<ModalDialog open={open} onClose={onClose}>
  {(requestClose) => <button onClick={requestClose}>关闭</button>}
</ModalDialog>
```

当前 motion 合同是：surface 进入 `180ms`、退出 `140ms`，backdrop 进入 `160ms`、退出 `120ms`；只动画 opacity、transform 与 backdrop 色值。进入起点为 `translateY(8px) scale(.985)`，使用 `@starting-style` 和 ease-out；退出由 `data-closing` 驱动并使用 ease-in。transition 结束是主完成信号，同时保留有限 fallback，避免浏览器未派发事件时弹窗卡死。`prefers-reduced-motion: reduce` 下 surface 必须是 `transform: none`、无动画，并直接调用父层关闭。

`ModalDialog` 打开后把焦点移入窗体并约束焦点，关闭后恢复到触发控件。同步打开时可从 `document.activeElement` 捕获触发项；异步打开若会先把触发按钮设为 disabled，必须传稳定的 `returnFocusRef`，因为按钮被禁用后 `document.activeElement` 会先退回 `body`。

```tsx
// 错误：preview 期间 loading 会禁用按钮，dialog 挂载时已丢失触发项。
<button disabled={loading} onClick={loadPreview}>云同步</button>
<ModalDialog open={preview !== null} onClose={close}>
  {(requestClose) => <button onClick={requestClose}>关闭</button>}
</ModalDialog>

// 正确：异步流程显式声明关闭后的返回焦点目标。
const triggerRef = useRef<HTMLButtonElement>(null)
<button ref={triggerRef} disabled={loading} onClick={loadPreview}>云同步</button>
<ModalDialog open={preview !== null} returnFocusRef={triggerRef} onClose={close}>
  {(requestClose) => <button onClick={requestClose}>关闭</button>}
</ModalDialog>
```

验证至少覆盖：进入存在非最终 opacity/transform 中间帧；关闭 16ms 后仍在 top layer、完成后才卸载；关闭按钮、Escape、遮罩时序一致；初始焦点在窗内；Tab/Shift+Tab 不进入背景；禁用当前焦点控件时焦点仍留在窗内；busy 期间不能关闭；关闭后焦点回到触发项；打开期间背景不可滚动；reduced-motion 没有位移、缩放或关闭等待。

> **自动化 gotcha**：Chromium 的 dialog close watcher 需要可信用户激活才能产生可取消的 Escape `cancel` 事件。用 `element.click()` 合成打开时，CDP Escape 可能得到 `cancelable=false` 并立即离开 top layer，造成错误失败。Escape 动效回归应以 CDP/Playwright 可信鼠标点击打开卡片，再发送真实 Escape，并同时断言 `event.defaultPrevented` 与 `dialog.open`。

## 常见错误

- 在叶组件中导入 `api`，导致视图与 Tauri command 耦合。
- 复制 DTO 或用可选字段掩盖前后端不一致。
- 给可点击 `<div>` 只绑定鼠标事件，不提供键盘行为。
- 忘记 nested button 的 `stopPropagation()`，导致卡片选择状态误切换。
- 异步期间仍允许多次点击。
- 把一次性页面片段过早抽成参数众多的“通用组件”。
