# ohos-desktop-event-wiring Specification

## Purpose
TBD - created by archiving change ohos-capability-completion-p5. Update Purpose after archive.

## Requirements

### Requirement: OHOS 事件循环与插件接线

OHOS 事件循环 SHALL 在 `setup_ohos_runtime` 中幂等注册 `MenuBridgePlugin` 与 `StatusBarBridgePlugin`（menu 先于 statusbar；仅探测结果为未注册时注册），并在每次初始化时刷新菜单与状态栏客户端/事件转发器；`UserWindowEvent` MUST 包含 OHOS 菜单/托盘/快捷键变体并在 `launch_ohos` 中分发到应用处理器；菜单与状态栏事件发送器/订阅 MUST 在工作线程转发事件，且整个路径 MUST NOT 依赖 tokio 或在主线程阻塞。

#### Scenario: OHOS UserWindowEvent 分发

- **WHEN** 事件循环收到 `OhosMenuEvent`、`OhosTrayIconEvent`、`OhosTrayMenuEvent`、`OhosHotKey` 四种变体
- **THEN** 分别调用 `handle_ohos_menu_event`、`handle_ohos_tray_icon_event`、`handle_ohos_tray_menu_event`、`handle_ohos_hotkey`，不落入桌面分支或丢弃

#### Scenario: 插件注册顺序与幂等

- **WHEN** 执行 `setup_ohos_runtime` 一次或重复执行
- **THEN** `MenuBridgePlugin` 在 `StatusBarBridgePlugin` 之前注册；仅探测 `Ok(None)` 时注册插件，`Ok(Some(_))` 跳过，`Err(_)` 记录错误且不注册；重复调用不会重复注册插件但会刷新运行时客户端与事件转发器；任一插件初始化失败仅记录错误而不 panic

#### Scenario: 菜单事件发送器与转发

- **WHEN** 调用 `register_menu_event_sender` 后插件通道产生 `MenuClickEvent` 与 `MenuOpenEvent`
- **THEN** 分别以 `MenuEvent::ItemClick` 与 `MenuEvent::WillOpen` 发送 `UserWindowEvent::OhosMenuEvent`；通道断开或发送失败时转发线程退出；每次初始化重建 sender 与转发线程并使旧线程退出，不得因旧 sender 存在而跳过注册

#### Scenario: 状态栏事件订阅与转发

- **WHEN** 状态栏订阅线程收到 `StatusBarClickEvent::IconClick` 或 `MenuClick`
- **THEN** 分别以 `TrayIconEvent` 与 `TrayMenuEvent` 发送对应的 OHOS `UserWindowEvent`；订阅失败时客户端不被保存且错误被记录；重复初始化替换客户端并使旧订阅线程退出

#### Scenario: 内置菜单动作与托盘左键行为

- **WHEN** 应用收到 `MenuEvent::ItemClick` 的 `dioxus-float-top`、`dioxus-toggle-dev-tools` 或其他 id，或收到托盘左键事件；或收到托盘右键事件
- **THEN** `dioxus-float-top` 切换所有窗口置顶状态并翻转 `float_all`；`dioxus-toggle-dev-tools` 切换 devtools；其他 id 忽略；托盘左键在开启 `tray_icon_show_window_on_click` 时显示并聚焦所有窗口；托盘右键仅交付用户事件 hook，不改变窗口可见性或焦点

#### Scenario: OHOS 事件钩子分发

- **WHEN** 组件在 OHOS 上注册 `use_menu_event_handler`、`use_tray_icon_event_handler`、`use_tray_menu_event_handler`
- **THEN** 各 handler 仅在对应 OHOS 事件经事件循环到达后、于 `tick` 的 `apply_event` 阶段收到引用参数

#### Scenario: 钩子 cfg 隔离与非 OHOS 不变

- **WHEN** 以非 OHOS 目标（desktop/mobile）编译与运行
- **THEN** OHOS 专属模块/变体/hooks/re-export 不参与编译；桌面 muda/tray-icon/global-hotkey 事件路径、导出与行为保持不变；`mobile_shortcut.rs` 仅为 ios/android 保留存根

#### Scenario: 无线程阻塞与无 tokio

- **WHEN** 检查 OHOS 菜单初始化、事件转发与全局快捷键路径的依赖与线程使用
- **THEN** 不引入 tokio 运行时；菜单初始化在工作线程通过 futures executor 执行；菜单/状态栏事件使用标准线程与 channel；主线程不执行 `block_on`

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
