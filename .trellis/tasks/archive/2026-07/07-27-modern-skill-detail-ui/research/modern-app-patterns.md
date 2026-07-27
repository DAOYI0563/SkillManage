# 现代桌面应用详情交互调研

## Sources

### Linear Peek

- 来源：https://linear.app/docs/peek
- 关键事实：Peek 在列表或看板之上展示 issue/project 详情，不离开当前上下文；支持 Space 切换、方向键浏览相邻对象、Escape 关闭。
- 本项目含义：卡片保持摘要，详情作为轻量覆盖层；首版至少支持点击/Enter/Space 打开与 Escape 关闭，相邻卡片键盘浏览可作为后续增强而非首版必需。

### Fluent 2 Accessibility

- 来源：https://fluent2.microsoft.design/accessibility
- 关键事实：结构应可扫读；临时 UI 关闭后焦点不能丢失；标准文本、图形控件与焦点指示需要满足可辨识对比；缩放后内容应重排而非裁切。
- 本项目含义：详情关闭后焦点返回原卡片；卡片、徽章、按钮和状态不能只靠低对比颜色；最小窗口下工具栏与弹窗必须重排。

### React Aria Modal Overlay

- 来源：https://react-aria.adobe.com/Modal/useModalOverlay.html
- 关键事实：modal 应隐藏/阻止背景交互，支持 Escape 与可选遮罩关闭；焦点进入并约束在窗内，关闭后恢复到触发项；打开期间锁定背景滚动。
- 本项目含义：即使不引入 React Aria 依赖，也要实现同等行为；详情窗与现有 Dialog 应避免各自复制不完整的键盘逻辑。

### Material Design 3 Cards / Dialogs

- 来源：https://m3.material.io/components/cards/guidelines
- 来源：https://m3.material.io/components/dialogs/specs
- 关键事实：卡片表达单一主题的内容和动作；dialog 是会打断当前流程的临时层，应只在详情确实需要聚焦时使用。
- 本项目含义：技能卡片只保留标题、分类、Agent 状态、摘要与高频动作；完整描述、路径、标签和时间进入详情。详情应是可快速关闭的检查视图，不变成多步骤表单。

## Modal Motion Update（2026-07-27）

本轮通过 AnySearch 定向检索并核对以下来源：

- Fluent 2 Motion：https://fluent2.microsoft.design/motion
  - 动效应快速、自然且有明确目的；进入/退出适用于 dialog；减少动态偏好下应移除非必要运动。
- Chrome for Developers：https://developer.chrome.com/blog/entry-exit-animations
  - top-layer 元素进入可使用 `@starting-style`；退出时不能立即移除 DOM，必须让元素留在 top layer 直至动效完成。
- Material Motion：https://m1.material.io/motion/duration-easing.html
  - 桌面过渡通常为 `150-200ms`；进入略长于退出，进入使用 ease-out，退出使用 ease-in。
- Nielsen Norman Group：https://www.nngroup.com/articles/animation-duration/
  - modal 常见区间为 `200-300ms`，但高频、任务导向工具应使用更短、更克制的运动，不能让用户等待内容。

SkillManage 是高频桌面工具，因此采用上述区间的短端：surface 进入 `180ms`、退出 `140ms`，backdrop 进入 `160ms`、退出 `120ms`。surface 只变化 opacity 与 `translateY(8px) scale(.985)`，不动画尺寸、阴影或布局；进入与退出分别使用强调减速和加速的 cubic-bezier。reduced-motion 完全取消 surface 位移/缩放，并直接完成关闭。

修复前 Chromium + Tauri mock 基线为：打开后 surface `getAnimations().length === 0`，关闭 16ms 后 dialog 已离开 top layer。修复后实测：打开 18ms 时动画数为 2、72ms 存在中间 opacity/transform、231ms 稳定；关闭 20ms 和 85ms 仍保持 `dialog.open === true`，193ms 后卸载并恢复触发卡片焦点。可信鼠标打开后的真实 Escape、遮罩、三个弹窗的显式关闭入口均复用同一时序；busy 状态阻止全部关闭入口；reduced-motion 下 transform 为 `none`、动画数为 0，16ms 内完成关闭。

## Local Evidence

- 当前卡片整面点击用于选择，和复选框语义重复。
- 现有 DTO 足以构建只读详情，无需新 IPC。
- 现有两个 Dialog 共享遮罩样式但缺少完整 modal 行为，存在抽取共用交互基础的机会。
- 当前全局 CSS 的渐变、玻璃、超大圆角与阴影较多；现代化方向应优先改善信息密度、层级、对比和交互反馈，而不是增加装饰。

## Recommended Product Shape

首轮聚焦完整 Skills 主工作区：应用壳层、侧栏、标题/工具栏、批量栏、分类段、技能卡片、详情窗、空状态与反馈状态形成统一视觉；系统设置和云同步只同步基础 token 与 modal 行为，不重做业务信息架构。这样能让第一屏形成完整体验，同时控制风险和验收面。
