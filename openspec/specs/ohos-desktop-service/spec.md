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

### Requirement: Shutdown 事件变体 cfg 统一
`UserWindowEvent::Shutdown` SHALL 在所有目标编译存在，不再带 `#[cfg(not(target_env = "ohos"))]`；OHOS 事件循环 SHALL 显式忽略该变体。

#### Scenario: 所有目标可匹配 Shutdown
- **WHEN** 在 host 与 OHOS 目标上匹配 `UserWindowEvent::Shutdown`
- **THEN** 变体存在且可匹配
- **AND** OHOS `launch_ohos` 匹配臂为空操作且注释说明不发出该事件
