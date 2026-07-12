# 公开 GitHub 发布执行计划

## 执行前门禁

- [ ] 用户已审阅并批准 `prd.md`、`design.md` 和本文件。
- [ ] 运行 `task.py start`，任务状态从 `planning` 变为 `in_progress`。
- [ ] 加载 `trellis-before-dev`，读取 cross-layer、frontend、rust-tauri 规范及项目专属 Rust/Tauri 约束。
- [ ] 再次确认 `DaoyiWeiwo/SkillManage` 尚未创建/尚为空，且当前没有 `origin`。
- [ ] 记录当前 HEAD、分支、现有三个提交和工作区状态；不覆盖用户未跟踪资产。

## 实施步骤

### 1. 固定仓库级 Git 身份并重写未发布历史

- [ ] 设置仓库级 `user.name=DaoyiWeiwo`。
- [ ] 设置仓库级 `user.email=57880540+DaoyiWeiwo@users.noreply.github.com`；不改全局配置。
- [ ] 对现有三个未发布提交执行 root rebase/amend，使 author 与 committer 使用 noreply。
- [ ] 验证提交数量、顺序、subject 和 tree 内容等价，仅 SHA/身份元数据发生预期变化。
- [ ] 确认 rebase 完成、没有临时分支/tag/remote，也没有进行任何 push。

### 2. 建立公开文件边界

- [ ] 在根 `.gitignore` 增加 `/artifacts/`。
- [ ] 排除 `skillmanage-frontend-render-selected.png`。
- [ ] 排除 `skillmanage-frontend-render.png/`。
- [ ] 排除 `skillmanage-frontend-render*.prompt.txt`。
- [ ] 排除 `skillmanage-frontend-render.metadata.json`。
- [ ] 保持 `.env`、数据库、trash、Node/Rust/Python 构建与缓存规则。
- [ ] 使用 `git check-ignore -v` 验证所有敏感和生成路径；若有一项未命中，先修规则再继续。

### 3. 去标识化 legacy 参考实现

- [ ] 将 Dockerfile 的真实 Linux home 改为通用示例值。
- [ ] 将 Compose 的 `HOST_HOME` 和 host volume source 改为可配置的通用值。
- [ ] 从 `ensure_default_agents` 删除真实 home prefix 特判，只保留 `/host-home/` 兼容迁移。
- [ ] 将 WSL/POSIX tests 改为 `/home/test-user` 与对应 UNC。
- [ ] 将 Windows test 改为 `C:\Users\test-user\...`。
- [ ] 将两个 legacy PowerShell 测试脚本改为从 `$PSScriptRoot` 推导 exe 路径。
- [ ] 使用运行时获取的本机用户名、全局邮箱、主机名和当前 checkout 绝对路径做定值复扫；命令只报告命中文件，不打印敏感值，结果必须为空。

### 4. 对齐公开 README

- [ ] 明确源码仓库不跟踪 `artifacts/` 和其他生成产物。
- [ ] 保留本地 Windows 构建命令和产物文件名说明。
- [ ] 把正式二进制分发说明改为“经单独审计后上传 GitHub Releases”。
- [ ] 确保 README 没有指向仓库内不存在的已跟踪安装包。

### 5. 运行产品与兼容验证

- [ ] 前端 typecheck：`npm --prefix frontend run typecheck`。
- [ ] 前端 production build：`npm --prefix frontend run build`。
- [ ] Windows Rust/Tauri：`cmd.exe /d /c scripts\\check-rust-windows.cmd`。
- [ ] Legacy Python：`cd legacy/python/backend && uv run --frozen pytest`。
- [ ] 不运行显式真实 LLM 测试，不读取或打印 `.env`。
- [ ] 验证测试生成的 `dist/`、`target/`、cache、数据库和 artifacts 仍为 ignored/untracked。

### 6. 构造并审计最终 Git 索引

- [ ] 先查看 `git status --short --ignored`，按类别确认 ignored 与待提交文件。
- [ ] 显式 stage 项目源码、文档、锁文件、脚本、fixture、项目级 Agent/Trellis 配置和本任务材料。
- [ ] 不 stage `.env`、数据库、artifacts、render 生成物、依赖、cache、`dist/` 或 `target/`。
- [ ] 审阅完整 `git diff --cached --stat` 和 `git diff --cached`；特别检查删除、二进制和大文件。
- [ ] 审阅最终 `git ls-files`，确保所有纳入文件均属于 PRD 公开边界。
- [ ] 统计跟踪文件大小；任何 >10 MB 文件都阻断发布并回到边界审查。

### 7. 运行最终隐私与历史门禁

- [ ] 对最终跟踪快照扫描个人用户名、个人邮箱、主机名、SSH key 路径和本机绝对路径。
- [ ] 对最终跟踪快照扫描高置信度私钥、GitHub PAT、AWS key、Slack token、OpenAI 风格 key。
- [ ] 人工复核包含 `api_key`、`token`、`password`、`authorization` 的文件，区分代码字段/空示例与真实值。
- [ ] 创建本任务源码提交，确认使用 noreply author/committer。
- [ ] 对 `master` 的每个可达 commit 重复内容扫描。
- [ ] 审计 `git log --format`，确认所有 author/committer 邮箱均为 noreply。
- [ ] 确认 `git status --short` 为空，且 `git remote -v` 仍为空。

### 8. Trellis 与项目收尾记录

- [ ] 运行 `trellis-check`，按 PRD R1-R6 与全部验收标准做完整复核。
- [ ] 如本任务形成新的项目级安全约束，使用 `trellis-update-spec` 更新规范。
- [ ] 按项目专属 Skill 的要求记录本任务 telemetry；不得改写已完成的 33 项重写事实。
- [ ] 完成本地 commit 后再次运行历史/索引门禁，确认 Trellis 记录本身没有引入隐私信息。

### 9. 创建公开仓库并通过 SSH 推送

- [ ] 核对 `gh auth status` 的当前账号与 SSH 协议；输出中不得暴露 token。
- [ ] 核对目标仓库仍不存在或为空。
- [ ] 执行 `gh repo create DaoyiWeiwo/SkillManage --public --source=. --remote=origin`。
- [ ] 检查 `git remote get-url origin`；若不是 SSH，改为 `git@github.com:DaoyiWeiwo/SkillManage.git`。
- [ ] 只推送 `master`：`git push -u origin master`；不使用 `--all`、`--mirror` 或 force。

### 10. 远端验收

- [ ] `gh repo view DaoyiWeiwo/SkillManage` 显示 public。
- [ ] GitHub 默认分支为 `master`。
- [ ] `origin` 是 SSH URL，本地 upstream 为 `origin/master`。
- [ ] `git rev-parse HEAD` 与远端 `refs/heads/master` SHA 一致。
- [ ] 远端文件列表不含 `.env`、数据库、artifacts、render 文件、依赖目录、`dist/` 或 `target/`。
- [ ] 向用户报告公开仓库 URL、最终 commit SHA、测试结果和明确未上传的内容。

## 验证命令草案

```bash
# 去标识化复扫：运行时读取本机值，避免把这些值写进任何待提交文件。
# 对每个非空 needle 使用 `git grep -Il -F -- "$needle"`，只报告文件名。
private_user="$(basename "$HOME")"
private_email="$(git config --global --get user.email || true)"
private_host="$(hostname)"
private_repo_posix="$(pwd -P)"
private_repo_windows="$(wslpath -w "$private_repo_posix")"
private_ssh_dir_posix="$HOME/.ssh"
private_ssh_dir_windows="$(wslpath -w "$private_ssh_dir_posix")"

# 忽略边界
git check-ignore -v \
  .env \
  data/skillmanage.db \
  artifacts/SkillManage-0.2.1/SkillManage.exe \
  skillmanage-frontend-render-selected.png \
  skillmanage-frontend-render.metadata.json \
  skillmanage-frontend-render.png/image_001.png

# 产品验证
npm --prefix frontend run typecheck
npm --prefix frontend run build
cmd.exe /d /c scripts\\check-rust-windows.cmd
(cd legacy/python/backend && uv run --frozen pytest)

# 索引边界
git ls-files | sort
git ls-files | rg '(^|/)(\.env|artifacts|node_modules|dist|target|data/.*\.db|skillmanage-frontend-render)'
git ls-files -z | xargs -0 -r du -b | sort -nr | head -30

# 提交身份
git log master --format='%H%x09%an%x09%ae%x09%cn%x09%ce%x09%s'

# 远端一致性
git remote get-url origin
git rev-parse HEAD
git ls-remote origin refs/heads/master
```

高置信度 secret scan 与 per-commit 历史 scan 在执行时使用不打印秘密值的脚本/命令；发现命中时只报告文件、commit 和模式类别，先人工核验再决定是否阻断。

## 审查门禁

- [ ] 规划批准前不修改产品源码、`.gitignore`、README 或 Git 历史。
- [ ] 本地测试/隐私/历史/索引任一门禁失败时，不创建 GitHub 仓库。
- [ ] 仓库创建后、push 前再次检查 remote 和干净工作树。
- [ ] push 后若发现隐私异常，立即停止传播并把仓库切为 private，再修复历史；不以普通后续 commit 掩盖已公开秘密。

## 回滚点

- 历史重写失败：在 push 前 abort rebase，保留原本地历史。
- 去标识化或 README 修改失败：恢复本任务文件改动并重新规划，不影响产品数据。
- 测试失败：不 stage/commit、不创建远端，修复或向用户报告阻断。
- GitHub 创建成功但 push 失败：远端保持空仓库，修复 SSH/remote 后再推送。
- push 后隐私门禁失败：先将仓库改为 private，再重写/重新审计；需要删除仓库时另行向用户确认。
