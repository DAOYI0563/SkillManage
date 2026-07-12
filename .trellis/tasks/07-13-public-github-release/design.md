# 公开 GitHub 发布技术设计

## 1. 设计结论

采用“先建立可证明安全的本地发布快照，再创建远端”的单向发布流程：

```text
仓库取证
  -> 去标识化与忽略规则
  -> README 对齐
  -> 产品/legacy 验证
  -> noreply 历史
  -> Git 索引与完整历史审计
  -> 创建 public 仓库
  -> SSH 推送
  -> 远端一致性验证
```

远端创建是最后阶段。所有可在本地发现的问题都必须在 GitHub 仓库出现前解决，以降低公开后撤回、强推或改私有的风险。

## 2. 公开内容边界

### 2.1 纳入 Git 的内容

| 类别 | 路径示例 | 原因 |
|---|---|---|
| 当前产品源码 | `frontend/`、`src-tauri/` | SkillManage 0.2 的 React/Tauri/Rust 实现 |
| 可复现依赖 | `package-lock.json`、`frontend/package-lock.json`、`src-tauri/Cargo.lock`、legacy `uv.lock` | 固定构建与测试依赖 |
| 测试与兼容数据 | `fixtures/`、Rust 测试、legacy tests | 验证 Windows/UNC/WSL、SQLite 和 Skill 行为 |
| 构建与启动脚本 | `scripts/`、根 `start-windows*.bat` | Windows 开发、检查与打包入口 |
| 文档与报告 | `README.md`、`docs/`、`reports/` | 架构、迁移和验证证据 |
| 旧实现参考 | `legacy/python/` | 迁移对照；提交前去标识化 |
| 项目级 AI 工作流 | `AGENTS.md`、`.agents/`、`.claude/`、`.codex/`、`.cursor/`、`.opencode/`、`.trellis/` | Trellis 规范、skills、hooks 与多工具项目配置 |
| 安全示例配置 | `.env.example` | 仅空 key 和示例 URL，不含真实凭据 |

项目级 Agent/Trellis 目录不含用户级登录 token。`.trellis/.developer`、`.trellis/.runtime/`、cache 等通过 `.trellis/.gitignore` 留在本机。

### 2.2 排除 Git 的内容

| 类别 | 路径 | 处理 |
|---|---|---|
| 真实配置 | `.env` | 保留本机，永不 stage |
| 本地数据 | `data/*.db*`、`data/trash/` | 保留本机，永不 stage |
| 依赖与构建缓存 | `node_modules/`、`dist/`、`src-tauri/target/`、Python cache | 由现有规则排除 |
| Windows 二进制 | `artifacts/` | 新增根忽略规则；不进入 Git 历史 |
| UI 生成过程文件 | `skillmanage-frontend-render-selected.png`、`skillmanage-frontend-render.png/`、相关 prompt 与 metadata | 新增根忽略规则；metadata 含本机路径 |
| Trellis 本地状态 | `.trellis/.developer`、`.trellis/.runtime/` | 保持内部忽略规则 |

不把安装包作为普通 Git blob。未来若需要分发 0.2.1，使用独立任务重新构建、校验 SHA-256、检查二进制来源与隐私后，再上传 GitHub Release assets。

## 3. 去标识化设计

### 3.1 legacy 路径 fixture

- WSL/POSIX 测试统一使用 `/home/test-user`。
- Windows 测试使用 `C:\Users\test-user`。
- WSL UNC 测试使用 `\\wsl.localhost\Ubuntu\home\test-user\...`。
- 预期规范化结果保持原样，例如 Docker 场景仍映射到 `/host-home/...`。

这类 fixture 明确是虚构数据，既保留路径解析覆盖，也不暴露开发者身份。

### 3.2 legacy 默认路径与迁移

- Dockerfile 默认 `HOST_HOME` 改为通用示例 home。
- Compose 通过环境变量/default expression 提供 host home，并把同一值挂载到 `/host-home`。
- `ensure_default_agents` 删除对真实 `/home/<developer>/` 的一次性特判，只保留通用 `/host-home/` Docker 旧存储路径迁移。
- 不把判断放宽为任意 `/home/*`，因为这可能覆盖用户明确配置的自定义 Agent 路径。

### 3.3 PowerShell 脚本

`ptest.ps1` 与 `test-clean-launch.ps1` 从 `$PSScriptRoot` 计算 repo-relative `dist/SkillManage/SkillManage.exe`，不依赖某个盘符或 checkout 位置。

## 4. README 与二进制策略

README 的下载/运行段落改为区分：

1. Git 仓库跟踪源码、锁文件和构建脚本。
2. `scripts/build-windows.ps1` 在本机生成 `artifacts/SkillManage-0.2.1/`，但该目录被忽略。
3. 正式二进制应放在 GitHub Releases，而不是源码历史；本任务不上传 release assets。

这样既保留现有构建文件名说明，也避免新克隆用户误以为安装包存在于仓库中。

## 5. Git 历史与身份设计

### 5.1 身份范围

只设置仓库级配置：

```bash
git config user.name DaoyiWeiwo
git config user.email 57880540+DaoyiWeiwo@users.noreply.github.com
```

不修改用户全局 Git 配置。

### 5.2 历史重写

现有历史只有三个本地提交且从未推送，适合在发布前用非交互 root rebase 逐提交 amend author/committer。重写仅改变身份元数据和必然产生的 commit SHA，不改变 tree、父子顺序或提交说明。

重写后以及最终源码提交完成后验证：

- 提交数量与顺序仍为三条基线提交，加上本任务最终提交。
- 每条待推送提交的 author/committer 都是 noreply。
- 没有额外 branch/tag/remote 被意外创建或推送。

不使用 `git push --force`：远端创建发生在历史定稿之后，因此第一次 push 就是最终公开历史。

## 6. 隐私与完整历史审计

审计分三层：

### 6.1 文件系统边界

- `git check-ignore -v` 验证每个敏感/生成路径确实命中规则。
- `git ls-files` 验证排除项没有进入索引。
- 统计跟踪文件大小，任何 >10 MB 文件默认阻断发布。

### 6.2 当前快照内容

仅对最终跟踪文件运行：

- 个人标识：用户名、个人邮箱、主机名、SSH key 路径、本机项目绝对路径。
- 私钥/token：PEM/OpenSSH private key、GitHub PAT、AWS access key、Slack token、OpenAI 风格 key 等高置信度模式。
- 配置敏感词只作为人工复核入口，不能把 `.env.example` 中空的 `LLM_API_KEY=` 误判为泄露。

### 6.3 可达提交历史

对 `master` 的每个可达 commit 重复内容扫描，并单独审计 `git log` 的 author/committer 邮箱。只推送 `master`，不使用 `--all` 或 `--mirror`，避免本地临时 refs 被带到 GitHub。

## 7. 验证矩阵

| 层 | 命令/入口 | 目的 |
|---|---|---|
| Frontend | `npm --prefix frontend run typecheck` | 严格 TypeScript 校验 |
| Frontend | `npm --prefix frontend run build` | Vite production build |
| Rust/Tauri Windows | `cmd.exe /d /c scripts\\check-rust-windows.cmd` | fmt、check、clippy `-D warnings`、tests |
| Legacy Python | `cd legacy/python/backend && uv run --frozen pytest` | 被修改路径/扫描行为回归 |
| Git ignore | `git check-ignore -v ...` | 敏感和生成路径隔离 |
| Git index | `git ls-files` + size audit | 发布 manifest 与大文件门禁 |
| Git history | per-commit `git grep`/metadata audit | 历史无泄露且身份为 noreply |
| Remote | `gh repo view`、`git ls-remote` | public/branch/SHA/SSH 结果 |

真实 LLM 测试不运行，因为它会读取 `.env` 并访问外部 API，与本次去标识化和发布验证无关。

## 8. 远端发布设计

### 8.1 前置门禁

必须同时满足：

- 所有测试通过。
- 最终工作区干净。
- 跟踪文件与完整历史扫描通过。
- Git author/committer 全为 noreply。
- GitHub CLI 当前账号为 `DaoyiWeiwo`，Git 协议为 SSH。
- 目标仓库不存在或为空。

### 8.2 创建与推送

分离执行：

```bash
gh repo create DaoyiWeiwo/SkillManage --public --source=. --remote=origin
git remote get-url origin
git push -u origin master
```

若 `gh` 返回 HTTPS remote，则在 push 前改为 `git@github.com:DaoyiWeiwo/SkillManage.git`。不使用 `--push`，确保创建和数据公开之间仍保留最后一道 remote/manifest 检查。

### 8.3 发布后验证

- `gh repo view DaoyiWeiwo/SkillManage` 返回 public。
- default branch 为 `master`。
- `git rev-parse HEAD` 与 `git ls-remote origin refs/heads/master` 一致。
- remote URL 为 SSH，本地 `master` upstream 为 `origin/master`。

## 9. 风险与回滚

### 主要风险

- 忽略规则遗漏导致安装包、渲染 metadata、数据库或 `.env` 被 stage。
- 仅扫描当前文件，遗漏旧提交中的个人邮箱或敏感内容。
- 为去掉个人路径而把 legacy 迁移规则放宽，误改产品行为。
- 先创建/推送再审计，导致公开后只能强推、删仓库或改私有。
- README 与实际公开文件不一致。

### 控制与回滚

- 所有文件使用显式 `git add`/索引复核，不使用未经检查的自动 push。
- 历史重写在无 remote、无已发布提交时完成；rebase 中途失败则 abort，不继续发布。
- 远端创建前保留完整本地验证结果；创建后 push 失败时仓库仍为空，可修复 SSH/remote 后重试。
- 若推送后发现隐私门禁异常，立即停止传播并先把仓库改为 private，再修复历史；不得仅删除工作区文件后继续保留已泄露历史。
