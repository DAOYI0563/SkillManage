# 现代化技能详情 UI：实施计划

## 启动门禁

- [x] 用户已审阅并批准 `prd.md`、`design.md` 和本文件。
- [x] 运行 `uv run python ./.trellis/scripts/task.py start .trellis/tasks/07-27-modern-skill-detail-ui`，确认状态由 `planning` 变为 `in_progress`。
- [x] 进入 Phase 2 后先加载 `trellis-before-dev`，重新读取前端规范与三份任务文档。
- [x] 记录实施前基线：`git status --short`、前端 typecheck/build；保留用户已有的 `legacy/python/` 删除，不恢复、不暂存。

## 1. 依赖与纯展示逻辑

- [x] 通过 npm 在 `frontend/package.json` 与 `frontend/package-lock.json` 增加 `lucide-react`，不升级其他依赖。
- [x] 在 `frontend/src/skill-groups.ts` 增加 `parseFunctionTags(value)`：只接受 JSON 字符串数组，trim、过滤空值并去重，解析失败返回空数组。
- [x] 核对 `groupSkills()` 的 key、排序、摘要与分类行为保持不变；不改变批量选择合同。
- [x] 运行前端 typecheck，先隔离依赖和 helper 的类型问题。

## 2. 共用 Modal 基础

- [x] 新建 `frontend/src/components/ModalDialog.tsx`，实现原生 `<dialog>`、透明全屏外层和 `.modal-surface` 内容层。
- [x] 实现 `showModal()` 生命周期、`cancel`/Escape、非 busy 遮罩关闭、busy 关闭保护、背景滚动锁和关闭后焦点恢复。
- [x] 实现初始焦点优先级，并保证组件卸载、open 快速切换或触发元素消失时不会抛错。
- [x] 为外层点击使用 pointer 起止判断，避免拖拽从内容区释放到遮罩时意外关闭。
- [x] 增加共用 modal、surface、backdrop、focus-visible 和 reduced-motion CSS。
- [x] 运行 typecheck/build；在浏览器支持的最小样例中验证 Tab 不进入背景。

## 3. Skill 详情与事件语义

- [x] 新建 `frontend/src/components/SkillDetailDialog.tsx`，按设计展示标题、分类、双语总结、标签、原始描述和 Agent 平铺列表。
- [x] 覆盖 active、inactive、未安装、空总结、空描述、空/非法标签、null/无效时间；不构造缺失数据。
- [x] “打开目录”只对已有 Skill item 显示，通过 props 上抛真实路径；组件不得导入 `api`。
- [x] 修改 `SkillCard.tsx`：新增 `onOpenDetails`，卡片点击/Enter/Space 打开详情，更新 title/ARIA，复选框和全部嵌套按钮继续阻止冒泡。
- [x] 使用 Lucide 替换卡片 AI/删除/关闭等 Unicode 工具图标；保留现有 Agent SVG 与文字 fallback。
- [x] 在 `main.tsx` 增加 `detailGroupKey` 和派生 `detailGroup`，接线 `SkillDetailDialog` 与 `api.openPath()`；不要把 `SkillGroup` 复制进 state。
- [x] 更新空白区域取消选择的 selector，modal 内点击不得清除既有选择。
- [x] 手工执行卡片事件矩阵，确认详情和 `selectedKeys` 没有耦合。

## 4. 主工作区视觉重构

- [x] 重写 `styles.css` 顶层 token：中性背景/表面、蓝色主操作、多色语义状态、6-8px 圆角、克制阴影、`letter-spacing: 0`。
- [x] 移除 body 光斑/网格/渐变、`min-width: 1100px`、玻璃 blur 和页面浮动大卡片效果。
- [x] 把 app shell、侧栏、内容区改为边到边工具布局；页面区段使用间距和边框分层，不把 section 做成卡片。
- [x] 收紧页头、工具栏、批量栏、分类标题、空状态和反馈状态；保持按钮/图标稳定尺寸和 pending 布局。
- [x] 重做 Skill 卡片为 8px 圆角的紧凑摘要单元，hover 不位移；选中、focus、Agent 状态同时有非颜色线索。
- [x] 用 Lucide 替换主工具栏、批量栏、Agent 列表、系统设置中的 Unicode 工具字符；图标按钮补齐 `title` 与 `aria-label`。
- [x] 删除无行为的侧栏折叠按钮，并清理触碰区域内重复或误导的控件；不改变添加 Agent、LLM 或筛选流程。
- [x] 增加 `1440x920`、`1060x680`、`390x844` 对应的稳定 grid/flex 断点和 dialog 内滚动规则。

## 5. 既有 Dialog 迁移

- [x] 把 `SystemSettingsDialog` 的自定义遮罩/section 迁移到 `ModalDialog`；以 `busy || savingId !== null || webdavAction !== null` 控制全部关闭入口，保留草稿重置、路径保存和 WebDAV 行为。
- [x] 把 `CloudSyncDialog` 迁移到 `ModalDialog`；执行同步期间禁止关闭，保留预览失效、冲突决策、结果与警告语义。
- [x] 对设置和云同步内部的嵌套“卡片”样式做平铺化，只统一 token、图标和 modal 行为，不重排业务步骤。
- [x] 分别验证关闭按钮、Escape、遮罩、焦点恢复，以及 busy 时三种关闭入口都无效。

## 6. 静态质量门禁

- [x] 运行 `npm --prefix frontend run typecheck`。
- [x] 运行 `npm --prefix frontend run build`。
- [x] 运行 `rg -n "@tauri-apps/api|\\binvoke\\(|\\blisten\\(" frontend/src`，确认 Tauri 边界仍只在 `api.ts`。
- [x] 运行 `rg -n "radial-gradient|linear-gradient|backdrop-filter|letter-spacing:\\s*-|min-width:\\s*1100px" frontend/src/styles.css`，逐项确认没有违背视觉约束的残留。
- [x] 运行 `git diff --check`，检查空白错误；复查 `git diff -- frontend`，确认没有 Rust/IPC/业务流程漂移。

## 7. 交互与视觉验证

- [x] 优先用 `kimi-webbridge` 驱动浏览器；若扩展仍未连接，则用 `opencli` 辅助，最后使用本地 Playwright 临时脚本和 Tauri invoke mock，不把 mock 或截图依赖提交到产品代码。
- [x] 在 `1440x920`、`1060x680`、`390x844` 截图；检查横向滚动、长名称/路径、工具栏换行、卡片高度、modal 越界和内容遮挡。
- [x] 用 DOM 尺寸检查 `document.documentElement.scrollWidth <= clientWidth`，并核对关键控件固定尺寸没有因 loading、长标签或 hover 改变。
- [x] 键盘验证：卡片 Tab -> Enter/Space 打开；modal 初始焦点；Tab/Shift+Tab 不离开；Escape 关闭并回到原卡片。
- [x] 鼠标验证：卡片打开详情；复选框只选择；Agent/分析/删除不打开；遮罩关闭；内容点击不关闭。
- [x] 数据验证：同名 Skill 多 Agent、active/inactive/未安装、空分析字段、合法/非法标签 JSON、超长中英文和路径。
- [ ] 在真实 Windows Tauri/WebView2 完整交互冒烟：详情、批量选择、Agent 启停、系统设置路径、WebDAV 设置、云同步预览/关闭；0.3.0 便携版已完成主窗口启动、响应与定向关闭验证，当前 WSL 会话仍无法由浏览器桥驱动桌面 WebView2，详细交互已用 Chromium + Tauri invoke mock 覆盖，待人工补验。

## 8. 最终审查与回滚点

- [x] 对照 PRD 每条 acceptance criterion 逐项记录结果；无法在当前环境验证的项目必须明确报告，不能按通过处理。
- [x] 复查 `ModalDialog` 没有形成第二个业务状态源，`SkillDetailDialog` 没有直接调用 IPC，`SkillGroup.key` 和批量逻辑未变。
- [x] 复查依赖树只新增 `lucide-react`，lockfile 没有无关升级。
- [x] 回滚点 A：若原生 dialog 在 WebView2 不可靠，只回滚三个调用者及 `ModalDialog`，保留详情数据/样式工作。
- [x] 回滚点 B：若视觉重构破坏最小窗口，只回滚 `styles.css`，保留详情状态与组件。
- [x] 回滚点 C：若设置/云同步迁移回归，只恢复两个既有 Dialog 的外壳，详情 modal 独立保留。
- [x] 完成 Trellis quality check 与必要的 spec 更新。
- [ ] 完成提交和归档流程；等待用户确认提交计划，且不得包含用户原有 `legacy/python/` 删除。

## 9. 弹窗动效修正

- [x] 用 AnySearch 核对 Fluent 2、Chrome、Material 与 NN/g 的 dialog 动效建议，并记录来源、时长、easing 与 reduced-motion 约束。
- [x] 记录失败基线：surface 无进入动画，关闭时 React 立即卸载，16ms 后已不在 top layer。
- [x] 为 `ModalDialog` 增加统一 `closing` 展示状态、transition 完成回调与 fallback；父层 `onClose()` 仍是业务状态唯一写入口。
- [x] 把详情、系统设置与云同步的页头/页脚按钮统一接到 render prop 提供的 `requestClose()`；Escape、遮罩与 busy 保护复用相同路径。
- [x] 增加 `@starting-style` 进入、`data-closing` 退出和 reduced-motion 覆盖；只动画 opacity、transform 与 backdrop 色值。
- [x] 通过 Kimi WebBridge + Chromium + Tauri mock 验证进入/退出中间帧、可信 Escape、遮罩、三个弹窗显式关闭、busy、焦点恢复、滚动锁和 reduced-motion。

## 执行结果（2026-07-27）

- `npm run check` 通过：前端 strict typecheck、production build 与 Rust fmt check 均为 green；最终 bundle 为 CSS 23.84 kB、JS 239.87 kB。
- IPC 搜索只命中 `frontend/src/api.ts`；视觉禁止模式搜索无命中；`git diff --check` 通过；lockfile 只新增 `lucide-react@1.27.0`。
- `1060x680`：文档无横向溢出，详情 surface 为 `820x632`；`390x844`：文档无横向溢出，详情 surface 为 `370x824` 且内部滚动；`1440x920`：三列网格与 `820px` 详情完整落在视口内。
- 卡片、复选框、嵌套命令、Enter/Space、Escape、遮罩、Tab 焦点约束、busy 防关闭、滚动锁、同步/异步触发后的焦点恢复均已验证。
- 动效回归记录：打开 18ms 为起始帧、72ms 为中间帧、231ms 稳定；关闭 20ms/85ms 仍在 top layer、193ms 后卸载并恢复焦点。可信 Escape 与遮罩同样保持退出时序；reduced-motion 为 `transform: none`、0 个动画并在 16ms 内关闭。
- 数据样例覆盖同名 Skill 的 active/inactive/未安装、合法与非法标签 JSON、重复标签、null/无效时间、空描述和长路径。
- 截图位于 `research/screenshots/`；截图顶部的黑色缺口来自 Kimi WebBridge 注入的 `itab-overlay`，不是应用 DOM 或产品样式。
- 发布版本已同步为 `0.3.0`；`scripts/build-windows.ps1` 从 `tauri.conf.json` 读取版本，生成 EXE、NSIS、MSI、portable ZIP 与稳定排序的 ASCII `SHA256SUMS.txt`，旧版 artifacts 未删除或覆盖。
- 真实 Windows MSVC 门禁通过：Rust fmt、check、clippy `-D warnings`、49/49 tests、Vite production build 与 Tauri release 构建均成功。首次构建暴露 WSL 安装的共享 `node_modules` 缺少 Windows Rolldown 可选绑定；按锁文件在 Windows 侧补齐 optional dependencies 后，Windows 前端构建与完整发布均复测通过。
- `artifacts/SkillManage-0.3.0/` 已覆盖重建并精确包含五个预期文件；四个二进制/压缩产物 SHA-256 全部匹配，portable ZIP 完整且为 5,850,773 bytes，EXE/NSIS/MSI 产品版本均为 `0.3.0`。
- 新便携 `SkillManage.exe` 直接启动通过：主窗口标题为 `SkillManage`、`Responding=True`，并通过 `CloseMainWindow` 只关闭本次 PID 2660；关闭后无残留进程。动态读取版本的 `start-windows.bat` 已在上一轮 0.3.0 发布验证通过；详细 WebView2 业务交互仍按上方未完成项保留。
