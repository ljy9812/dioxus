# ohos-desktop-hygiene Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: tokio 依赖按目标与 feature 门控
`dioxus-desktop` 的 `tokio` 依赖 SHALL 从通用 `[dependencies]` 移出，仅作为非 OHOS 目标的可选依赖并由 `tokio_runtime` feature 启用；`edits.rs` SHALL 不再使用 `tokio::sync::Notify` 或 `tokio::task::yield_now`，改用本地 `ServerLocationNotify`。

#### Scenario: Notify 行为等价
- **WHEN** 通知在等待 future 被 poll 之前调用
- **THEN** 等待 future 立即完成
- **AND** 多个等待者均被唤醒
- **AND** `owned_notify_future` 在 `notify_waiters()` 后完成

### Requirement: OHOS 专用模块 cfg 收敛
`lib.rs` SHALL 以 `#[cfg(any(target_env = "ohos", test))]` 门控 `clipboard`、`permission`、`notification`、`window_ops` 及其 re-export，以及 `autostart`、`deep_link`；非 OHOS 非测试构建 SHALL 不导出这些 OHOS 专用类型与函数。

#### Scenario: host 检查与测试
- **WHEN** 运行 `cargo check -p dioxus-desktop` 与 `cargo test -p dioxus-desktop --lib`
- **THEN** 非 OHOS 非测试构建无 OHOS 模块导出
- **AND** host 测试仍可编译并访问 OHOS 纯逻辑模块
- **AND** `cargo clippy -p dioxus-desktop --all-targets -- -D warnings` 通过

### Requirement: Cargo 路径依赖布局说明
`packages/desktop/Cargo.toml` SHALL 以注释说明 `../../../deps-tauri3/openharmony-ability/crates/*` 兄弟目录路径依赖布局及本地工作区限定；examples 侧说明归 p3。

#### Scenario: 布局注释存在
- **WHEN** 查阅 `packages/desktop/Cargo.toml` OHOS 目标依赖块
- **THEN** 包含 sibling 路径布局与本地限定说明注释
