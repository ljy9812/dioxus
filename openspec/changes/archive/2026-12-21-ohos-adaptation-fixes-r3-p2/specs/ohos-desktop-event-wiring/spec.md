# Spec Delta

## ADDED Requirements

### Requirement: Shutdown 事件仅在非 OHOS 编译

`UserWindowEvent::Shutdown` 变体 SHALL 仅在 `not(target_env = "ohos")` 编译；OHOS 事件循环
MUST NOT 包含 `Shutdown` 处理分支；非 OHOS 桌面平台 SHALL 保留 `Shutdown` 变体、信号处理
注册与事件循环分支；OHOS 不得编译 `signal-hook` 依赖。

#### Scenario: 非 OHOS 保留 Shutdown 与信号处理

- **WHEN** 在 host 目标构造 `UserWindowEvent::Shutdown` 并编译事件循环
- **THEN** 变体存在且可构造；非 OHOS 信号处理分支保留

#### Scenario: OHOS 不含 Shutdown 分支与 signal-hook

- **WHEN** 检查 `ipc.rs`、`launch_ohos.rs` 与 `packages/desktop/Cargo.toml`
- **THEN** `Shutdown` 变体带 `#[cfg(not(target_env = "ohos"))]`，`launch_ohos.rs` 无 `Shutdown` arm，`signal-hook` 目标 cfg 为 `all(unix, not(target_env = "ohos"))`
