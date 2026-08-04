# PRD：前端暗色主题

## 背景

当前 SkillManage 前端只有浅色主题（`styles.css` 中 `color-scheme: light`），夜间/深色系统环境下观感刺眼。暗色主题是此前沟通中“投入小、观感提升最大”的美化项，先落地此项。

## 范围

- 仅修改 `frontend/src/styles.css`；不改组件逻辑、不改 IPC、不引入新依赖。
- 主题跟随系统（`prefers-color-scheme`），并在系统设置中提供“跟随系统 / 浅色 / 深色”手动切换，偏好持久化到 `settings.json`（Rust ConfigStore）。
- 保持浅色模式外观与现状一致（回归基线）。

## 方案

1. `:root` 补充语义 token（文本层级、surface 层级、primary-soft 系列、success/warning/danger 的 line+text、backdrop、状态点、代码块背景、focus ring 等），并把 `styles.css` 中的硬编码颜色替换为 token。
2. 前端根据偏好把 `html[data-theme]` 设为 `light`/`dark`（“跟随系统”时用 `matchMedia('(prefers-color-scheme: dark)')` 实时解析），`:root[data-theme="dark"]` 覆盖全部 token，并对分类 tone 徽章提供深色变体。
3. 新增 Rust `get_theme` / `set_theme` command，主题偏好存入 `settings.json`；系统设置弹窗增加三选一外观主题控件。

## 验收标准

- Windows 系统深色主题下：主界面、侧栏、卡片、弹窗、notices、云同步操作徽章、分类 tone 徽章均显示深色且文字可读。
- 系统设置中可手动切换浅色/深色/跟随系统，重启应用后偏好保持。
- 系统浅色主题下外观与改动前一致。
- `npm --prefix frontend run typecheck` 与 `npm --prefix frontend run build` 通过。
- Rust `cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test` 通过。

## 非目标

- 字体、标题栏、布局重构等其他美化项。
