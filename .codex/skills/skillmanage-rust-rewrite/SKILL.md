---
name: skillmanage-rust-rewrite
description: 执行或恢复 SkillManage 的 Windows-only Tauri 2、Rust、React 大规模重写。当任务涉及 SkillManage Rust 迁移、Tauri 开发、SQLite 兼容、Windows/UNC/WSL Skill 路径、LLM 后台任务、Windows 打包、性能验收或旧 Python/Qt 栈退役时使用。
---

# SkillManage Rust Rewrite

## 1. 跨会话连续性

开始任何工作前必须读取：

1. `docs/progress/MASTER.md`
2. 当前 active phase 的 `docs/progress/phase-*.md`
3. 对应任务在 `docs/plan/task-breakdown.md` 中的依赖和验收标准

本项目当前使用 `LOCAL_ONLY` 跟踪。进度文件是唯一事实来源。除非用户明确要求，不跳过任务、不提前删除旧 Python/Qt 实现。

## 2. S.U.P.E.R Architecture — Mandatory Coding Standard

> Write code like building with LEGO — each brick has a single job, a standard interface, a clear direction, runs anywhere, and can be swapped at will.

All code produced in this project MUST conform to these five principles. Violations are treated as bugs.

### S — Single Purpose
- Each module, file, and function solves exactly one problem
- Prefer decomposition; power comes from composition
- **Litmus test**: Can you describe this module's responsibility in a single sentence? If not, split it.

### U — Unidirectional Flow
- Data flows in one direction: input → processing → output
- Dependencies point inward: outer layers depend on inner, inner layers know nothing about outer
- No circular imports, no reverse dependencies
- **Litmus test**: Can the core logic run unit tests with zero external services?

### P — Ports over Implementation
- Define interface contracts (JSON Schema, types, data structures) BEFORE writing implementation
- All cross-module I/O must be serializable
- Swapping a data source, render layer, or notification channel requires zero changes to core logic
- **Practice**: Every module boundary communicates via explicit, schema-defined contracts

### E — Environment-Agnostic
- Configuration via environment variables or config files, never hardcoded
- All dependencies explicitly declared (requirements.txt / package.json / Cargo.toml)
- Processes are stateless; persistence delegated to external storage
- Logs to stdout. Same codebase runs locally, in Docker, on cloud
- **Config precedence**: Environment variables > .env > config file > in-code defaults

对本 Windows-only 项目，E 表示平台差异必须隔离在 adapter 内，而不是要求重新支持 Linux/Docker。用户填写的 Windows、本地/网络、UNC、WSL UNC 路径必须作为外部配置处理。

### R — Replaceable Parts
- Any layer can be replaced without affecting others
- Replacement cost is THE core metric of architecture quality
- If replacing one component triggers cascading changes, the architecture is broken
- **Validation**: For each module, ask "Can I swap this with a different implementation by only touching this module's directory?"

## 3. S.U.P.E.R Code Review — Run After Every Task

| # | Check | Principle | Pass? |
|---|---|---|---|
| 1 | Every new module/file has exactly one responsibility | S | |
| 2 | No function does more than one conceptual thing | S | |
| 3 | Data flows input → processing → output, no reverse deps | U | |
| 4 | No circular imports introduced | U | |
| 5 | Cross-module interfaces are schema-defined | P | |
| 6 | Module I/O is serializable | P | |
| 7 | No hardcoded paths, URLs, keys, or config values | E | |
| 8 | All new dependencies explicitly declared | E | |
| 9 | New modules can be replaced without unrelated changes | R | |
| 10 | All relevant tests pass | — | |

**Scoring**: All pass = proceed. 1-2 fail = fix before completion. 3+ fail = stop and refactor.

## 4. 技术与代码标准

### Rust/Tauri

- Rust edition 使用当前 Tauri 2 稳定模板选择的 edition；锁定依赖版本并提交 `Cargo.lock`。
- 目录边界：`contracts/`、`domain/`、`application/`、`ports/`、`infra/`、`commands/`。
- `domain/` 禁止依赖 Tauri、rusqlite、reqwest、Windows API。
- Tauri command 只做参数转换、调用 application service、映射错误。
- 使用 `thiserror` 定义内部错误；IPC 暴露稳定错误码和安全消息，不直接返回 debug 字符串。
- 使用 `tracing`，日志严禁 API key、完整 prompt、凭据和私人 Skill 内容。
- 异步网络与 job 使用 Tokio；阻塞 SQLite/文件系统操作使用明确的阻塞边界。
- 禁止无界任务和无界并发；LLM 批处理使用 `Semaphore`、取消 token 和退出清理。
- 所有破坏性文件操作先 canonicalize/检查管理边界；不跟随 reparse point 越界。
- 跨卷移动采用 copy → verify → delete，并提供失败补偿。

### SQLite

- 默认复用 `%LOCALAPPDATA%/SkillManage/data/skillmanage.db`。
- 每次 schema 迁移前自动备份；migration 幂等并有 fixture 测试。
- repository 是唯一 SQL 入口；domain/application 不出现 SQL。
- 保持现有时间和 status 兼容，除非已有显式迁移任务。

### Windows 路径

- 支持盘符、本地目录、UNC、网络盘、`\\wsl.localhost\...`、中文、空格和长路径。
- 区分用户显示路径、持久化路径与内部比较键。
- 路径暂时不可用时返回 offline，不得将已索引 Skill 当作删除。
- 用户登记的 Agent 根目录是管理边界；Skill 必须是根目录或 `skills.disabled` 的直接子项。

### React/TypeScript

- `frontend/src/lib/tauri.ts` 是唯一 `invoke/listen` 入口。
- 页面组件不直接进行文件、DB 或 LLM 操作。
- 拆分 Agent、Skill、Job、配置 hooks；避免 `main.tsx` 重新成为状态巨石。
- IPC DTO 与 Rust contract 对齐；错误使用错误码而非字符串判断。
- 批量操作必须展示逐项结果并防止重复提交。

### 测试

- domain/application 单元测试不得访问真实外部服务。
- 文件系统测试只使用临时目录和去标识化 fixture。
- 路径测试覆盖 Windows、UNC、WSL UNC、离线、长路径和 reparse point。
- LLM 使用 mock adapter；不得在默认测试中发真实网络请求。
- 每阶段完成前运行当前可用的完整测试；Release 指标必须在真实 Windows 构建上验证。

## 5. 项目架构上下文

目标流向：

```text
React -> Tauri commands -> application services -> ports -> infrastructure
                                    |
                                    +-> typed events -> React job state
```

必须消除的热点：

- `backend/app/desktop_gui.py` 同时负责 UI、线程和业务。
- `backend/app/llm.py` 同时负责配置、网络、清洗、DB 和 jobs。
- `frontend/src/main.tsx` 集中全部状态和用例。
- `backend/app/main.py` 与 `services.py` 重复 SQL 和业务入口。
- Qt UI 与 React UI 重复实现产品功能。

关键 contracts：Agent、Skill、SkillGroup、SyncResult、LlmConfig、AnalysisJob、AppError、progress events。所有 contract 必须 serde 可序列化并拥有兼容测试。

## 6. 执行和进度更新

1. 将 MASTER.md 的 Active Task 设置为当前任务。
2. 只修改任务需要的文件；若出现未计划依赖，记录 telemetry。
3. 执行验收命令和相关测试。
4. 运行 S.U.P.E.R checklist。
5. 在 MASTER.md Task Telemetry Log 添加一行。
6. 更新对应 phase checkbox、phase count 和 Current Status。

不得仅因代码完成就勾选任务；验收、review、telemetry 缺一不可。

## 7. 并行执行协议

读取 `docs/plan/task-breakdown.md` 的 Lane。只有无相互依赖且文件重叠风险可控的任务才能并行。当前目录未初始化 Git 时不得使用 worktree 并行。合并不同 Lane 后必须运行完整测试并核对 contracts 未发生漂移。

## 8. Archive Trigger

当 6 个 phase 的 33 个任务全部完成时，启动 Spec-Driven Develop Phase 7：将规划与进度材料归档至 `docs/archives/skillmanage-rust-rewrite/`，保留最终报告和可追溯 telemetry。

## 9. Post-Task Telemetry — Execute After Every Task

完成任务后、勾选之前：

1. 记录实际工作量：S=<30 分钟；M=30 分钟–2 小时；L=2–4 小时或显著意外；XL=>4 小时或需要重想方案。
2. 记录 S.U.P.E.R checklist 得分（满分 10）。
3. 统计任务未列出的文件、任务或外部资源数量。
4. 向 `docs/progress/MASTER.md` 的 Task Telemetry Log 写入记录。
5. 更新当前 phase 的 drift score 与 completed tasks。

Drift contribution 建议：工作量每上升一级 +1；SUPER 未通过项每项 +1；每个 unplanned dependency +1。

- `drift_score >= rescope`：停止执行，回到范围确认。
- `drift_score >= replan`：停止执行，重新分解剩余任务。
- `drift_score >= annotate`：给下一任务添加风险提示后谨慎继续。
- 未触发阈值：正常进入下一任务。
