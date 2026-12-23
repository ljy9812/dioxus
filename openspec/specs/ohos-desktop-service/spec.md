# ohos-desktop-service Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: drag 错误显式传播
OHOS `DesktopService` SHALL 提供 `try_drag() -> Result<(), String>`，全屏时不执行拖拽并返回 `Ok(())`，否则将 `drag_window` 错误包装为 `"failed to drag window: {e}"`；`drag()` SHALL 在失败时记录 warn。

#### Scenario: 拖拽结果分类
- **WHEN** `drag_outcome(true, || Err("x"))`
- **THEN** 返回 `Ok(())` 且不调用闭包
- **AND** `drag_outcome(false, || Err("denied"))` 返回 `Err("failed to drag window: denied")`

### Requirement: wry 能力错误不被吞掉
`DesktopService` SHALL 不再将 OHOS 上 `delete_cookie`/`focus_parent` 描述为 no-op；调用方通过 `webview` 字段获取 wry 返回的 `Result` 并自行处理；文档 SHALL 说明其显式错误语义。

#### Scenario: 文档与调用路径
- **WHEN** 检查 `DesktopService` 文档与字段可见性
- **THEN** `desktop_context.rs` 中不存在 `"no-op"` 字样，文档注明 OHOS 上按 p3 接口返回显式错误
- **AND** `DesktopService::webview` 为公开字段，调用方直接处理 wry 的 `Result`

### Requirement: Shutdown 事件变体仅非 OHOS 编译
OHOS 目标 SHALL 不编译 `UserWindowEvent::Shutdown` 变体及其事件循环匹配臂；非 OHOS 目标 SHALL 保留该变体、信号处理发送路径与退出匹配臂；`launch_ohos` 生产源码 MUST NOT 包含 `UserWindowEvent::Shutdown`。

#### Scenario: 非 OHOS 保留 Shutdown 与信号处理
- **WHEN** 在 host 目标编译并匹配 `UserWindowEvent::Shutdown`
- **THEN** 变体存在且可匹配
- **AND** `launch.rs` 保留 `UserWindowEvent::Shutdown => app.control_flow = ControlFlow::Exit` 匹配臂
- **AND** Unix signal handler 发送该变体的分支保留

#### Scenario: OHOS 不编译 Shutdown 与事件循环分支
- **WHEN** 检查 `ipc.rs` 与 `launch_ohos.rs` 生产源码并以 OHOS 目标编译
- **THEN** `ipc.rs` 中 `Shutdown` 变体带 `#[cfg(not(target_env = "ohos"))]`
- **AND** `launch_ohos.rs` 生产段不含 `UserWindowEvent::Shutdown`
- **AND** OHOS 目标编译通过
