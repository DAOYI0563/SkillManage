# 前端目录结构

## 真实目录

```text
frontend/
├── index.html
├── package.json
├── tsconfig.json
├── vite.config.ts
├── public/
│   └── icons/                 # Codex、Claude、OpenCode 静态图标
└── src/
    ├── api.ts                 # 唯一 Tauri IPC 与 DTO 边界
    ├── skill-groups.ts        # 纯聚合、排序、摘要与展示模型
    ├── components/
    │   ├── CloudSyncDialog.tsx
    │   ├── ModalDialog.tsx    # 共用原生 dialog、动效、焦点与关闭合同
    │   ├── SkillCard.tsx
    │   ├── SkillDetailDialog.tsx
    │   └── SystemSettingsDialog.tsx
    ├── main.tsx               # App 装配、应用状态和用例处理器
    ├── styles.css             # 全局视觉 token 与组件类
    └── vite-env.d.ts
```

依据：`README.md` 的项目结构、`frontend/src/` 当前文件集合以及 `frontend/vite.config.ts`。

## 文件职责

### `src/api.ts`

- 拥有前端 IPC DTO、command 名、参数映射、返回泛型和错误归一化。
- 只有该文件可导入 `@tauri-apps/api/core` 或 `@tauri-apps/api/event`。
- 新 command 必须先在这里形成一个具名 API 方法，再由组件或状态层调用。

参考：`command<T>()`、`api.syncAgent()`、`api.startAnalyzeAgentJob()` 和 `api.onAnalyzeProgress()`。

### `src/skill-groups.ts`

- 放置不访问 React、Tauri 或浏览器状态的纯展示模型。
- 当前负责同名 Skill 聚合、排序、分类色调、Agent 图标和唯一 Skill 统计。
- 新的可测试派生逻辑优先与其数据所有者放在一起，不复制到组件事件处理器。

参考：`groupSkills()`、`summarizeUniqueSkills()`、`agentIcon()`。

### `src/components/`

- 放置可通过 props 完整描述的具名组件。
- `ModalDialog` 统一原生 `<dialog>`、进入/退出展示状态、Escape/遮罩关闭、busy 保护、焦点进入/恢复和背景滚动锁；业务 Dialog 通过 render prop 的 `requestClose()` 接线，不复制这套生命周期。
- `SkillDetailDialog` 只渲染 `SkillGroup` 详情并上抛打开目录意图，不直接调用 Tauri API。
- 组件可拥有仅服务自身交互的短生命周期状态，如 `SystemSettingsDialog` 的路径草稿、保存中 ID 和局部错误。
- 跨组件业务状态、数据刷新和破坏性确认仍由 `App` 或未来的领域 hook 负责。

### `src/main.tsx`

- 当前是根装配点：加载 Agents/Skills/LLM 配置、维护应用级状态、组合页面并协调 mutations。
- `main.tsx` 已是 500 行以上的现存热点。新增独立功能时，不要继续把 DTO、纯转换、可复用视图或自包含状态机塞进该文件。
- 若一个新功能同时引入多组 state、effect 和 handlers，应抽到领域组件或 `src/hooks/use<Domain>.ts`，同时保持根文件只负责装配。

### `src/styles.css`

- 当前项目使用单一全局 CSS 文件与 kebab-case 类名。
- 颜色和阴影优先复用 `:root` 中的 `--primary`、`--muted`、`--line`、`--glass`、`--shadow` 等 token。
- 新样式应与对应组件类相邻，避免无语义的全局元素覆盖。

## 新文件放置规则

| 新内容 | 位置 |
|---|---|
| Tauri command 封装或 IPC DTO | `frontend/src/api.ts` |
| 纯 Skill/Agent 展示转换 | 与 `skill-groups.ts` 同类的领域 helper 文件 |
| 可复用视图 | `frontend/src/components/<PascalCase>.tsx` |
| 自包含状态/副作用 | `frontend/src/hooks/use<Domain>.ts`，仅在确有完整领域职责时创建 |
| 静态品牌图标 | `frontend/public/icons/` |
| 全局视觉规则 | `frontend/src/styles.css` |

不要为了“分层好看”创建空的 `services/`、`utils/`、`stores/` 或 `hooks/` 目录。先有稳定职责和第二个消费者，再建立共享层。

## 命名约定

- 组件文件与导出：PascalCase，例如 `SkillCard.tsx`、`SystemSettingsDialog`。
- Hook：`use<Domain>`，例如未来的 `useAnalysisJobs`。
- 普通函数、状态和 handler：camelCase；事件处理器使用 `handle...`。
- DTO 字段保持 Rust serde contract 的 snake_case，例如 `skills_path`、`agent_id`。
- CSS 类使用 kebab-case，并用状态修饰类组合，例如 `agent-icon lit`、`notice error`。

## 禁止与反例

- 不得在组件中新增直接 `invoke()`、`listen()` 或 command 字符串。
- 不得在多个组件重复实现 `groupSkills()`、分类色调或 Agent 图标映射。
- 不得从 `legacy/python/` 中的旧 FastAPI/Qt 实现推导新目录结构。
- 不得把 `main.tsx` 当前的大文件形态当成继续集中所有功能的理由。
