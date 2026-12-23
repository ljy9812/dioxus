# Spec Delta: ohos-desktop-service

## REMOVED Requirements

### Requirement: Shutdown 事件变体 cfg 统一
**Reason**: OHOS 没有 signal-hook 等关闭事件发送方，`UserWindowEvent::Shutdown` 在 OHOS 零消费却强制全目标编译并在 `launch_ohos` 保留空匹配臂，造成 cfg 漂移与死分支；该要求与 `ohos-desktop-event-wiring`「Shutdown 事件仅在非 OHOS 编译」矛盾。
**Migration**: 非 OHOS 目标行为不变，继续编译 `UserWindowEvent::Shutdown`、保留信号处理发送路径与 `launch.rs` 退出匹配臂；OHOS 目标不再编译该变体与空匹配臂，OHOS 代码无需引用 `Shutdown`。若未来 OHOS 需要关闭事件，应重新定义发送源后再引入该变体。

## ADDED Requirements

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
