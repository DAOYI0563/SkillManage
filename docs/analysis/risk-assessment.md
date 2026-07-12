# SkillManage Rust/Tauri 重写风险评估

## 1. 总体判断

采用 Tauri 2 + React + Rust 能直接移除约 639 MB 的 PySide6 运行库，并消除 Python、FastAPI、Uvicorn 和两套 UI。技术路线正确，但文件破坏性操作、SQLite 兼容、LLM 后台任务和 Windows 路径语义必须先被规格化，不能逐函数照搬 Python。

## 2. P0 风险

### 2.1 删除和移动目录的安全边界

现有 `scanner.py` 使用 `shutil.rmtree`、`shutil.move`、`shutil.copytree` 直接操作用户 Skill 目录。Rust 版本必须：

- canonicalize 后验证目录确实是已登记 Agent 根目录的直接子目录；
- 拒绝 `.system`、根目录、Agent 根目录自身以及非 Skill 目录；
- 处理 junction/reparse point，避免越界删除；
- 移动前检查冲突，禁止静默覆盖；
- 对“文件操作成功但 DB 提交失败”提供补偿或事务日志。

### 2.2 SQLite 数据兼容

- 默认应复用 `%LOCALAPPDATA%/SkillManage/data/skillmanage.db`。
- Rust schema/migration 必须兼容现有列、状态值和唯一约束。
- `last_scanned_at` 等时间字段目前是 SQLite 文本时间，不能无计划改变格式。
- 正式切换前需要自动备份数据库，并能回滚到旧版。

### 2.3 API key 明文配置

当前配置可写入 `.env`。Windows-only 新版应迁移到 Windows Credential Manager；SQLite 或普通配置文件只保存非敏感字段。升级时可读取旧 `.env`，成功导入后由用户确认是否删除旧明文。

### 2.4 功能重复导致验收口径不清

Qt UI 和 React UI 并不保证行为完全一致。必须先冻结“新版以哪套交互和功能为准”。建议以当前 React 视觉稿/聚合视图为产品基线，以 Python 测试和 scanner 规则为业务基线。

## 3. P1 风险

### 3.1 LLM 任务生命周期

当前后台 job 位于内存全局字典中，没有持久化和取消机制。Tauri 版需要明确：

- 并发上限和超时；
- 应用退出时取消任务；
- 单 Skill 去重，避免重复请求覆盖；
- 进度事件丢失后的状态查询；
- 错误重试、限流和部分成功语义。

### 3.2 WebView2 依赖

Tauri 本体不携带 Chromium，但依赖 Windows WebView2 Runtime。安装包必须选择 Evergreen 模式并设计缺失时的引导/安装策略。离线环境是否需要捆绑 bootstrapper 需要在实施前确定。

### 3.3 React 代码可维护性

`main.tsx` 集中 13 个以上 state 和全部用例处理。若只替换后端而不拆前端，Rust 迁移后仍会保留主要维护热点。

### 3.4 Windows 长路径与权限

- 路径可能包含中文、空格、UNC、长路径以及被安全软件占用的文件。
- 目标限定 Windows 后，应明确是否支持 `\\wsl.localhost\...` 路径；它虽可从 Windows 访问，但行为和性能不同于本地 NTFS。
- 文件移动可能跨卷，不能假设 rename 总是原子操作。

## 4. P2 风险

- 当前只有 Python 核心测试，前端没有测试，Rust 重写需要建立契约测试和 UI 冒烟测试。
- PyInstaller 构建脚本、Docker、bat 启动文件和 Python 环境会在切换后成为历史资产，应分阶段删除，避免早删导致无法对照回归。
- 现有数据库包含 `trash_records` 历史表，但当前删除语义已是永久删除；需要决定保留迁移还是清理废弃结构。

## 5. S.U.P.E.R 架构健康摘要

| 原则 | 当前评分 | 主要违规热点 | 重写要求 |
|---|---:|---|---|
| Single Purpose | 1/5 | `desktop_gui.py`、`llm.py`、`main.tsx` | command、service、domain、infra 分层 |
| Unidirectional Flow | 2/5 | React/HTTP 与 Qt/service 双路径 | UI -> command -> application -> port -> infra |
| Ports over Implementation | 1/5 | SQL、文件系统、HTTP 均被直接调用 | repository/filesystem/llm traits |
| Environment-Agnostic | 2/5 | Windows/WSL/Linux/PyInstaller/Docker 分支 | 明确 Windows 能力适配层 |
| Replaceable Parts | 1/5 | Qt/FastAPI/Python 与业务相互渗透 | Tauri commands 保持薄，基础设施可替换 |

## 6. 推荐迁移策略

推荐“兼容性重写 + 一次产品切换”，而非逐步在同一进程混跑 Python/Rust：

1. 冻结业务契约和 SQLite fixture。
2. 建立 Tauri 壳、Rust domain/ports 和只读数据访问。
3. 迁移扫描与状态切换，并通过与 Python 版本的 golden tests 对比。
4. 迁移 LLM 配置和分析任务。
5. 将 React UI 改接 Tauri IPC，并拆分主组件。
6. 完成破坏性操作、安全测试、升级备份与安装器。
7. 验收后移除 Python/Qt/FastAPI/旧构建链。

不推荐让 Tauri 长期 sidecar 启动 Python：它只能短期降低迁移风险，却无法充分降低体积和维护成本。

## 7. 建议验收指标

- 安装包/portable 压缩包不超过 30 MB（不内置 WebView2 Runtime）。
- 冷启动至可交互界面不超过 1.5 秒（常规 Windows 11 设备）。
- 空闲私有工作集目标低于 80 MB，需在真实 Windows 上测量。
- 现有 SQLite 数据无损打开，升级前自动备份。
- Python `test_core.py` 覆盖的路径与状态行为全部有 Rust 对等测试。
- 删除、移动、复制的越界/冲突/权限失败测试全部通过。
- LLM 并发可控，应用退出后无遗留后台进程。

以上性能数字是目标而非当前实测承诺，最终以 Windows Release 构建测量结果为准。
