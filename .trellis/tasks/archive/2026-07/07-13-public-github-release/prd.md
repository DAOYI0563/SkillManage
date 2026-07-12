# 准备并发布公开 GitHub 仓库

## 目标

在不泄露密钥、个人邮箱、本机用户名、绝对路径、本地数据库或生成产物的前提下，将当前 SkillManage 源码以公开仓库发布到 `DaoyiWeiwo/SkillManage`，并确保 Git 历史、最终跟踪文件、GitHub 可见性和 SSH 推送结果均可验证。

## 背景与已确认事实

- GitHub CLI `2.96.0` 已安装并登录 `DaoyiWeiwo`；Git 操作协议配置为 SSH，SSH 公钥已加入 GitHub。
- `DaoyiWeiwo/SkillManage` 尚未创建；当前仓库没有 `origin` remote，也没有任何内容推送到 GitHub。
- 当前分支为 `master`。现有历史只有三个本地提交，源码主体仍未跟踪。
- 三个现有提交的 author/committer 邮箱均为个人邮箱；公开前统一改为 GitHub noreply 邮箱 `57880540+DaoyiWeiwo@users.noreply.github.com`，并为本仓库设置相同的本地 Git 身份。
- `.env` 含真实 LLM 凭据，但已由根 `.gitignore` 排除；`data/skillmanage.db` 和数据库派生文件也已排除。
- 根 `.gitignore` 尚未排除 `artifacts/` 和根目录的前端渲染生成物。`artifacts/` 约 59 MB，包含 EXE、MSI、安装器和 portable ZIP；渲染图片约 4.4 MB，metadata 还记录了本机绝对路径。
- `.agents/`、`.claude/`、`.codex/`、`.cursor/`、`.opencode/` 和 `.trellis/` 中的非运行态文件是项目级 Trellis/Agent 配置、技能、钩子和规范，可作为开发者工作流公开保留。
- `.trellis/.developer`、`.trellis/.runtime/`、Python cache 等本地状态已由 `.trellis/.gitignore` 排除。
- 当前源码中需要去标识化的个人路径位于：
  - `legacy/python/backend/Dockerfile:6`
  - `legacy/python/backend/app/scanner.py:175`
  - `legacy/python/backend/tests/test_core.py:52,57,61,68,72,77`
  - `legacy/python/docker-compose.yml:7,18`
  - `legacy/python/scripts/ptest.ps1:2`
  - `legacy/python/scripts/test-clean-launch.ps1:2`
  - `skillmanage-frontend-render.metadata.json:5-6`，该文件整体排除而非修改后提交。
- 高置信度私钥、GitHub token、AWS key、Slack token 和 OpenAI 风格 key 扫描在待公开源码中未发现命中；仍须在最终暂存快照和完整可达历史上重新扫描。
- 当前 README 把 `artifacts/SkillManage-0.2.1/` 描述为仓库内下载位置。排除二进制产物后必须同步改写，避免公开仓库文档指向不存在的跟踪文件。

## 范围

### 包含

- 去标识化旧 Python 参考实现中的个人用户名和本机绝对路径，同时保留通用 WSL UNC、Docker 挂载和 Windows 路径测试覆盖。
- 完善 `.gitignore`，明确排除真实配置、数据库、构建目录、安装产物、渲染图片、提示词和渲染 metadata。
- 更新 README，明确 Git 仓库只跟踪源码；本地构建产物写入 `artifacts/`，正式二进制应通过单独审计后的 GitHub Releases 分发。
- 保留当前产品源码、fixture、文档、报告、锁文件、构建脚本、旧实现参考以及项目级 Agent/Trellis 配置。
- 运行前端、Windows Rust/Tauri 和被修改的 legacy Python 测试。
- 对最终 Git 索引、单文件大小、隐私模式、密钥模式、提交 author/committer 和所有可达提交内容进行审计。
- 将现有三个本地提交的 author/committer 改为 GitHub noreply 邮箱；后续提交也使用该邮箱。
- 使用 GitHub CLI 创建公开仓库 `DaoyiWeiwo/SkillManage`，设置 SSH remote，并推送当前 `master` 分支。
- 推送后验证仓库 URL、公开可见性、默认分支和本地/远端 HEAD 一致。

### 不包含

- 不提交 `.env`、本地数据库、trash、本地 Agent/会话状态、缓存、依赖目录或编译目录。
- 不把 `artifacts/` 中的 EXE、MSI、安装器或 ZIP 作为普通 Git blob 上传。
- 不在本任务中创建 GitHub Release 或上传二进制附件；二进制分发需要单独的构建来源与隐私审计。
- 不删除 `legacy/python/`，不重构当前 Rust/Tauri 或 React 产品逻辑。
- 不新增开源许可证；公开可见性不自动授予第三方复用许可，许可证选择留待用户另行决定。
- 不重命名当前 `master` 分支，不创建 CI、Issue 模板、主页或额外 GitHub 社区文件。
- 不修改用户全局 Git 邮箱；只在当前仓库设置 noreply 身份。

## 需求

### R1：公开文件边界必须显式且最小化

- 最终跟踪内容应以源码、文档、fixture、锁文件、构建脚本和项目级开发配置为主。
- `artifacts/`、`skillmanage-frontend-render-selected.png`、`skillmanage-frontend-render.png/`、`skillmanage-frontend-render*.prompt.txt` 和 `skillmanage-frontend-render.metadata.json` 必须被根 `.gitignore` 排除。
- `.env`、`data/*.db*`、`data/trash/`、`node_modules/`、`dist/`、`src-tauri/target/`、Trellis runtime/developer state 和 Python cache 必须继续保持忽略。
- 最终 `git ls-files` 中不得出现任何上述排除项；任何大于 10 MB 的跟踪文件都必须人工复核并默认拒绝发布。

### R2：所有个人环境信息必须去标识化

- 待公开文本不得包含真实本机用户名、主机名、个人邮箱、项目本机绝对路径或 SSH 密钥路径。
- legacy 测试使用 `test-user` 等明确的虚构身份；Windows、WSL UNC 和 POSIX 路径语义保持不变。
- legacy PowerShell 脚本从 `$PSScriptRoot` 推导可执行文件路径，不再依赖某个盘符下的硬编码 checkout 路径。
- `ensure_default_agents` 仅保留通用 `/host-home/` 旧 Docker 挂载迁移，不把某个真实 Linux home 写成产品规则，也不扩大为会覆盖任意用户自定义路径的宽泛迁移。
- Docker 示例使用通用、可配置的 host home，而不是开发者真实 home。

### R3：README 必须与公开仓库内容一致

- README 不得声称被忽略的二进制已经位于 Git 仓库中。
- README 应说明本地构建仍会生成 `artifacts/`，但该目录不进入源码历史。
- README 可以保留 0.2.1 文件名和构建命令，但应把二进制分发描述为独立的 GitHub Releases 流程。

### R4：修改后必须通过与风险相称的验证

- 前端必须通过 TypeScript typecheck 和 Vite production build。
- Windows Rust/Tauri 必须通过项目脚本中的 fmt、check、clippy `-D warnings` 和 test。
- legacy Python 路径/扫描测试必须通过 `uv` 运行；默认测试不得访问真实 LLM 网络或真实用户目录。
- 构建或测试产生的 `dist/`、`target/`、cache 和 `artifacts/` 必须保持未跟踪。

### R5：Git 身份与可达历史必须适合公开

- 当前仓库本地 `user.name` 为 `DaoyiWeiwo`，`user.email` 为 GitHub noreply 邮箱；用户全局设置不变。
- 现有三个提交的 author 和 committer 邮箱都必须改为 noreply，提交内容与顺序保持等价。
- 最终所有从待推送分支可达的提交都不得含个人邮箱、秘密、真实 `.env`、数据库、个人路径或排除产物。
- 历史重写和最终源码提交完成后，工作区必须干净，且不得存在会被误推送的额外 remote/ref。

### R6：远端创建与推送必须在本地门禁全部通过后进行

- 创建前再次确认目标仓库不存在或为空，当前登录账号为 `DaoyiWeiwo`，Git 协议为 SSH。
- 使用 `gh repo create DaoyiWeiwo/SkillManage --public --source=. --remote=origin` 创建仓库，但不把创建操作与未审计的自动 push 合并。
- `origin` 必须为 `git@github.com:DaoyiWeiwo/SkillManage.git` 或等价 SSH URL。
- 使用显式 `git push -u origin master` 推送；不得使用 `--mirror`、`--all` 或推送临时/备份 refs。
- 推送后核对 GitHub visibility 为 public、本地与远端 commit SHA 一致、默认分支为 `master`。

## 验收标准

- [x] 根 `.gitignore` 覆盖全部本地秘密、数据库、构建目录、安装产物和渲染生成物；`git check-ignore -v` 能说明每个敏感路径的匹配规则。
- [x] 待公开文本中不再出现个人用户名、个人邮箱、本机项目绝对路径、SSH 路径或主机名；保留的路径示例均为通用/虚构 fixture。
- [x] README 与“源码仓库不跟踪二进制产物”的实际策略一致。
- [x] `npm --prefix frontend run typecheck` 与 `npm --prefix frontend run build` 通过。
- [x] `scripts\check-rust-windows.cmd` 在 Windows 工具链下通过 fmt、check、clippy 和全部 Rust tests。
- [x] `legacy/python/backend` 的 `uv run --frozen pytest` 通过。
- [x] 最终 `git ls-files` 不包含 `.env`、数据库、`artifacts/`、render 生成物、依赖目录、`dist/` 或 `target/`；不存在未经批准的 >10 MB 跟踪文件。
- [x] 最终工作树与所有待推送提交通过高置信度 secret scan、个人标识 scan 和绝对路径 scan。
- [x] `git log` 显示所有待推送提交的 author/committer 邮箱均为 `57880540+DaoyiWeiwo@users.noreply.github.com`。
- [x] `DaoyiWeiwo/SkillManage` 已创建为 public，`origin` 使用 SSH，`master` 已成功推送并设置 upstream。
- [x] GitHub 报告的默认分支为 `master`，远端 HEAD 与本地 HEAD SHA 一致。
