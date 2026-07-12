# SkillManage Rust/Tauri 重写依赖图

```mermaid
flowchart TD
  subgraph P1[Phase 1 契约与骨架]
    T11[T1.1 Git与基线] --> T12[T1.2 Tauri骨架]
    T11 --> T13[T1.3 IPC契约]
    T11 --> T14[T1.4 Golden fixtures]
    T12 --> T15[T1.5 验证命令]
    T13 --> T15
  end

  subgraph P2[Phase 2 核心与数据]
    T13 --> T21[T2.1 Domain]
    T13 --> T22[T2.2 Ports]
    T21 --> T23[T2.3 SQLite]
    T22 --> T23
    T14 --> T23
    T22 --> T24[T2.4 Windows/UNC/WSL路径]
    T14 --> T24
    T24 --> T25[T2.5 离线状态]
    T24 --> T26[T2.6 默认Agent发现]
  end

  subgraph P3[Phase 3 文件操作]
    T21 --> T31[T3.1 SKILL解析]
    T14 --> T31
    T23 --> T32[T3.2 扫描同步]
    T24 --> T32
    T31 --> T32
    T23 --> T33[T3.3 安全移动]
    T24 --> T33
    T33 --> T34[T3.4 跨Agent复制]
    T33 --> T35[T3.5 安全删除]
    T32 --> T36[T3.6 差分测试]
    T34 --> T36
    T35 --> T36
  end

  subgraph P4[Phase 4 LLM任务]
    T22 --> T41[T4.1 Credential Manager]
    T22 --> T42[T4.2 LLM Adapter]
    T41 --> T42
    T23 --> T43[T4.3 分析Service]
    T31 --> T43
    T42 --> T43
    T43 --> T44[T4.4 Tokio Job]
    T13 --> T45[T4.5 Tauri事件]
    T44 --> T45
  end

  subgraph P5[Phase 5 React产品]
    T36 --> T51[T5.1 IPC适配层]
    T45 --> T51
    T51 --> T52[T5.2 前端拆分]
    T52 --> T53[T5.3 路径与离线UI]
    T52 --> T54[T5.4 破坏性操作UI]
    T35 --> T54
    T52 --> T55[T5.5 LLM进度UI]
    T45 --> T55
    T53 --> T56[T5.6 前端与E2E测试]
    T54 --> T56
    T55 --> T56
  end

  subgraph P6[Phase 6 发行退役]
    T56 --> T61[T6.1 安装器/WebView2]
    T56 --> T62[T6.2 升级回滚]
    T41 --> T62
    T61 --> T63[T6.3 性能体积]
    T62 --> T63
    T63 --> T64[T6.4 安全与回归]
    T64 --> T65[T6.5 删除旧栈]
  end
```

## 并行说明

- Phase 1 的 IPC 契约与 fixtures 可并行，但必须在实现层开始前冻结。
- Phase 2 的 SQLite 和 Windows 路径适配在 ports 完成后可并行。
- Phase 3 与 Phase 4 的大部分工作可并行，交汇点是 repository、parser 和 IPC contracts。
- Phase 5 内不同 UI 功能可并行，但共享 hooks/组件时合并风险较高，应先完成 T5.2。
- Phase 6 的安装器与数据升级可并行，性能验收必须使用最终组合产物。
