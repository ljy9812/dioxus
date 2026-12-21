# Spec Delta

## ADDED Requirements

### Requirement: OHOS 启动入口拥有 App 不泄漏

OHOS `launch_virtual_dom_blocking` SHALL 将 `App` 值 move 进事件循环闭包持有，MUST NOT 使用
`Box::leak` 泄漏 `App`；事件循环结束时 `App` 随闭包释放；非 OHOS 启动路径保持返回 `!` 与既有
事件处理行为。

#### Scenario: OHOS 启动不泄漏 App

- **WHEN** 检查 `packages/desktop/src/launch_ohos.rs`
- **THEN** 不存在 `Box::leak`；`App::new` 产出的 `app` 以可变绑定 move 进 `EventLoop::run` 闭包并调用其 `tick` 等方法

#### Scenario: 非 OHOS 启动路径不变

- **WHEN** 在 host 目标编译 `launch.rs` 并运行既有启动相关测试
- **THEN** `launch_virtual_dom_blocking` 仍返回 `!`，`Shutdown` 分支保留，测试通过
