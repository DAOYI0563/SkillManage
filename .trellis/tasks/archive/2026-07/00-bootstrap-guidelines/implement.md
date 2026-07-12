# Trellis 规范引导执行计划

## 执行前门禁

- [x] 用户审阅并批准 `prd.md`、`design.md` 和本文件。
- [x] 执行前加载 `trellis-before-dev`，重新读取相关 spec index 和项目约束。
- [x] 确认工作区已有改动均为用户资产；只编辑本任务范围内文件。

## 实施步骤

### 1. 重写前端规范

- [x] 重写 `.trellis/spec/frontend/directory-structure.md`。
- [x] 重写 `.trellis/spec/frontend/component-guidelines.md`。
- [x] 重写 `.trellis/spec/frontend/hook-guidelines.md`。
- [x] 重写 `.trellis/spec/frontend/state-management.md`。
- [x] 重写 `.trellis/spec/frontend/type-safety.md`。
- [x] 重写 `.trellis/spec/frontend/quality-guidelines.md`。
- [x] 重写 `.trellis/spec/frontend/index.md` 并核对导航。

### 2. 新增 Rust/Tauri 规范

- [x] 创建 `.trellis/spec/rust-tauri/index.md`。
- [x] 创建 `.trellis/spec/rust-tauri/architecture.md`。
- [x] 创建 `.trellis/spec/rust-tauri/contracts-commands-errors.md`。
- [x] 创建 `.trellis/spec/rust-tauri/persistence-and-filesystem.md`。
- [x] 创建 `.trellis/spec/rust-tauri/configuration-llm-jobs.md`。
- [x] 创建 `.trellis/spec/rust-tauri/testing-and-quality.md`。

### 3. 新增跨层规范

- [x] 创建 `.trellis/spec/cross-layer/index.md`。
- [x] 创建 `.trellis/spec/cross-layer/ipc-data-flow.md`。

### 4. 内容一致性检查

- [x] 每个重要规则至少带一个真实路径或符号依据。
- [x] 检查所有路径确实存在，排除迁移计划中的不存在路径。
- [x] 检查 `legacy/python/` 只被标注为兼容参考/反例。
- [x] 检查当前实现与强制新代码约束有明确区分。
- [x] 检查所有 index 只列出现存文件。

## 验证命令

```bash
rg -n "To be filled|TODO: fill|placeholder|Replace with your actual|Document your project's" .trellis/spec
rg --files .trellis/spec | sort
uv run --no-project python ./.trellis/scripts/get_context.py --mode packages
uv run --no-project python ./.trellis/scripts/task.py current --source
```

另执行一个只读相对链接检查，确保 `.trellis/spec/**/*.md` 中的本地 Markdown 链接均能解析到存在文件。若需要 Python，使用 `uv run --no-project python`。

## 质量审查

- [x] 加载并执行 `trellis-check` 与 `review-and-verification`。
- [x] 对照 PRD 的 R1-R5 和全部验收标准逐项核验。
- [x] 仓库尚无首个 Git commit，`git diff HEAD` 不可用；全部 `apply_patch` 写操作均限定在本任务的 spec/task 文件，构建输出目录已确认受 `.gitignore` 管理。
- [x] 未运行 Windows Release/安装包构建；已运行前端 typecheck/build 与 Windows Rust fmt/check/clippy/test。

## 验证结果

- 占位符、模板注释与尾随空白：0 个命中。
- 本地 Markdown 链接：39 个全部有效；三个 layer index 与文件集合精确一致。
- 显式仓库路径：20 个核验存在。
- IPC 静态审计：17 个 Rust command、17 个 handler 注册、17 个前端唯一 invoke 集合完全一致。
- Trellis 发现：`cross-layer`、`frontend`、`rust-tauri` 三个 spec layers。
- 前端：TypeScript typecheck 通过；Vite production build 通过。
- Rust/Windows：fmt、check、clippy、test 通过；16 passed，0 failed。

## 回滚点

- 前端模板重写、新增 Rust/Tauri 层、新增跨层层次分别形成三个逻辑回滚点。
- 若规范边界被证明不适用，删除新增层并恢复 `frontend/index.md` 即可；不涉及数据库、产品代码或构建产物。
