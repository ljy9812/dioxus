# ohos-desktop-tray Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p2. Update Purpose after archive.

## Requirements

### Requirement: OHOS 托盘 Route A 公开面与类型对齐

`dioxus-desktop::trayicon` SHALL 在 OHOS 上经 `#[cfg(target_env = "ohos")] pub(crate) use tray_icon_ohos as tray_icon;` 别名（Cargo 1.95 拒绝同名跨 target 异源，见 packaging spec）无条件 `pub use tray_icon::*;` 带出桌面同名类型与 `menu`/`dpi` 子模块；`DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` MUST 分别等于 `tray_icon::menu::Menu`/`tray_icon::Icon`/`tray_icon::TrayIcon`，移除 `()` 占位；legacy `ohos_model` 类型 MUST 经 `trayicon::legacy` 暴露，legacy `TrayIconEvent` MUST 仅位于 `trayicon::legacy::TrayIconEvent`。

#### Scenario: trayicon 重导出 tray-icon 类型与 menu/dpi 子模块
- **WHEN** 审查 `packages/desktop/src/trayicon.rs` 生产段
- **THEN** 存在 OHOS 别名 `#[cfg(target_env = "ohos")] pub(crate) use tray_icon_ohos as tray_icon;` 与无 cfg 限定的 `pub use tray_icon::*;`（带出 `TrayIcon`、`TrayIconBuilder`、`TrayIconEvent`、`TrayIconId`、`Icon`、`BadIcon`、`Error`、`TrayOhosError`、`StatusBarClient`、`Rect`、`MouseButton`、`MouseButtonState`）；顶层 `TrayIconEvent` 即 `tray_icon::TrayIconEvent`（顶层 `#[cfg(target_env = "ohos")] pub use ohos_model::{...}` 列表不含 `TrayIconEvent`）；`menu` 与 `dpi` 可经 `dioxus_desktop::trayicon::{menu, dpi}` 访问

#### Scenario: DioxusTrayMenu/DioxusTrayIcon/DioxusTray 与桌面同类型
- **WHEN** 审查 `trayicon.rs` 的类型别名
- **THEN** 生产段含 `pub type DioxusTrayMenu = tray_icon::menu::Menu;`、`pub type DioxusTrayIcon = tray_icon::Icon;`、`pub type DioxusTray = tray_icon::TrayIcon;`，且不含 `= ();` 占位

#### Scenario: legacy 托盘类型保留在 trayicon::legacy 与兼容导出
- **WHEN** 审查 `trayicon.rs` 的 legacy 模块与顶层重导出
- **THEN** `#[cfg(any(test, target_env = "ohos"))] pub mod legacy { pub use super::ohos_model::{...}; }` 含 `TrayIconEvent` 与全部 legacy 名（`builtin_tray_click_action`、`TrayAddPayload`、`TrayClickAction`、`TrayError`、`TrayIconImage`、`TrayItem`、`TrayMenuAction`、`TrayMenuEvent`、`TrayMenuItem`、`TrayMenuItemOptions`、`TrayQuickOperation`、`TraySubMenuItem`、`TrayUpdateIconPayload`）；顶层 OHOS 重导出含除 `TrayIconEvent` 外的 13 项

### Requirement: OHOS 托盘初始化与默认托盘

OHOS `init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray>` SHALL 使用传入的 `menu` 与 `icon` 经 `tray_icon::TrayIconBuilder` 构建托盘（`with_id("main")`、`with_menu(Box::new(menu))`、`with_menu_on_left_click(false)`），缺省图标回退 `crate::default_icon`，成功后 `provide_context(tray.clone())` 并返回 `Some(tray)`，构建失败记录 `tracing::error!` 并返回 `None`（不 panic）；`default_tray_icon()` 与 `use_tray_icon()` MUST 在 OHOS 可用；桌面 `init_tray_icon -> DioxusTray` 保持非回归。

#### Scenario: init_tray_icon 使用传入菜单与图标构建托盘
- **WHEN** 在 OHOS 调用 `init_tray_icon(menu, Some(icon))`
- **THEN** 构建器链为 `TrayIconBuilder::new().with_id("main").with_menu(Box::new(menu)).with_menu_on_left_click(false).with_icon(icon)`，`build()` 成功后 `provide_context(tray.clone())` 并返回 `Some(tray)`；函数签名 `pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray>`；生产段不含 `let _ = (menu, icon);`

#### Scenario: init_tray_icon 缺省图标回退默认图标
- **WHEN** 在 OHOS 调用 `init_tray_icon(menu, None)`
- **THEN** 执行 `let icon = icon.map(Ok).unwrap_or_else(crate::default_icon);`；`default_icon` 成功时 `.with_icon(icon)`，失败时仅 `tracing::trace!("No tray icon: {err:?}")` 并继续构建（无 panic）

#### Scenario: init_tray_icon 构建失败返回 None 并记录错误
- **WHEN** `tray_icon::TrayIconBuilder::build()` 返回 `Err(err)`（例如单托盘守卫或未初始化）
- **THEN** 记录 `tracing::error!("failed to build the OHOS tray icon: {err}")` 并返回 `None`，不调用 `.expect(`/`.unwrap(`

#### Scenario: default_tray_icon 返回含 Quit 的菜单
- **WHEN** 在 OHOS 调用 `default_tray_icon()`
- **THEN** 返回 `tray_icon::menu::Menu`，含 `tray_icon::menu::PredefinedMenuItem::quit(None)` 预定义项；`append_items` 失败时 `tracing::warn!("failed to build the default OHOS tray menu: {err}")`，无 `.unwrap()`

#### Scenario: use_tray_icon 读取上下文中的托盘句柄
- **WHEN** 在 OHOS hook 中于 `init_tray_icon` 成功后调用 `use_tray_icon()`
- **THEN** 返回 `Some(tray_icon::TrayIcon)`（`use_hook(try_consume_context)` 读取 `provide_context` 写入的句柄）；未初始化时返回 `None`；`pub fn use_tray_icon() -> Option<tray_icon::TrayIcon>` 无条件编译

### Requirement: OHOS 托盘事件路由与 hooks

OHOS `trayicon::init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>` SHALL 记录事件 proxy 并启动进程内唯一事件线程读取 `tray_icon::TrayIconEvent::receiver()`，把 `Click { button, .. }` 归一化为 legacy `TrayIconEvent::{RightClick, LeftClick, Unknown("middleClick")}` 并发送 `UserWindowEvent::OhosTrayIconEvent(legacy)`；MUST NOT 创建 `StatusBarClient` 或订阅状态栏事件；OHOS hooks MUST 提供与桌面同名的 `use_tray_icon_event_handler(&tray_icon::TrayIconEvent)` 与 `use_tray_menu_event_handler(&tray_icon::menu::MenuEvent)`。

#### Scenario: 托盘点击经单一事件线程派发
- **WHEN** `trayicon::init` 成功且 `tray_icon::TrayIconEvent::receiver()` 收到 `Click { button: Right, .. }`
- **THEN** 单一 `"dioxus-tray-events"` 线程读取 receiver 通道，经 `EVENT_PROXY.get_cloned()` 发送 `UserWindowEvent::OhosTrayIconEvent(legacy::TrayIconEvent::RightClick)`；`EVENT_THREAD_STARTED` 防止重复线程；spawn 失败返回 `Err(crate::ohos_boot::statusbar_thread_spawn_error(err))` 并重置标志；生产段不含 `StatusBarClient::new`、`subscribe_events`、`reset_state`、`SHUTDOWN`、`dioxus-statusbar-events`

#### Scenario: 托盘点击按钮归一化字段
- **WHEN** 分别以 `MouseButton::Right`、`Left`、`Middle` 的 `TrayIconEvent::Click` 调用 `tray_icon_event_from_tray_event`，并以 `RightClick`、`LeftClick`、`Unknown("x")` 调用 `ohos_tray_icon_event_from_legacy`
- **THEN** 前者依次返回 `Some(RightClick)`、`Some(LeftClick)`、`Some(Unknown("middleClick"))`，非 Click 事件（如 `Enter`）返回 `None`；后者返回 `TrayIconEvent::Click { id: TrayIconId::new("main"), position: PhysicalPosition::new(0.0, 0.0), rect: Rect::default(), button: Right/Left/Left, button_state: MouseButtonState::Up }`

#### Scenario: OHOS use_tray_icon_event_handler 接收 tray-icon 事件
- **WHEN** 应用在 OHOS 调用 `use_tray_icon_event_handler(|event: &tray_icon::TrayIconEvent| ...)` 并收到 `OhosTrayIconEvent(legacy::TrayIconEvent::RightClick)`
- **THEN** 回调收到 `tray_icon::TrayIconEvent::Click { id: TrayIconId::new("main"), position: (0.0, 0.0), rect: Rect::default(), button: MouseButton::Right, button_state: MouseButtonState::Up }`；`hooks.rs` 中 `use_tray_icon_event_handler` 仅有一个 `pub fn` 定义且签名为 `&tray_icon::TrayIconEvent`；`trayicon.rs` 顶层含 `#[cfg(target_env = "ohos")] pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;`

#### Scenario: OHOS use_tray_menu_event_handler 保留桌面同名签名
- **WHEN** 审查 `hooks.rs` 的 `use_tray_menu_event_handler`
- **THEN** 签名为 `&tray_icon::menu::MenuEvent`；OHOS 分支把 `OhosTrayMenuEvent(legacy::TrayMenuEvent { menu_code })` 映射为 `muda::MenuEvent { id: MenuId::new(menu_code) }` 回调；桌面分支保持 `TrayMenuEvent(event)`；文档注明 OHOS 托盘菜单点击实际经 `use_muda_event_handler` 交付

### Requirement: OHOS legacy 状态栏操作与错误映射

OHOS legacy 状态栏操作 `add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined` SHALL 经 `tray_icon::statusbar_client()` 复用共享 client，插件/通道错误 MUST 经 `map_tray_error`/`map_plugin_error` 映射为 `TrayError`；`query_statusbar_items` MUST 保持 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`。

#### Scenario: legacy 操作复用共享 statusbar client
- **WHEN** 审查 `trayicon.rs` 生产段的 `add`、`remove`、`update_icon`、`update_menu`、`update_tips`、`execute_predefined`
- **THEN** 每个函数均调用 `tray_icon::statusbar_client()` 并经 `map_tray_error` 映射错误；存在 `fn map_tray_error(err: tray_icon::Error) -> TrayError`；生产段无 `static CLIENT: RefreshableSlot<Arc<StatusBarClient>>`

#### Scenario: tray-icon OHOS 错误映射为 TrayError
- **WHEN** 分别以 `NotSupported`、`InvalidIcon`、`InvalidArgument`、`BridgeUnavailable`、`BridgeCallFailed`、`ChannelClosed` 调用 `tray_error_from_kind(kind, "x".to_string())`
- **THEN** 依次返回 `TrayError::Unsupported("x")`、`TrayError::InvalidInput("x")`、`TrayError::InvalidInput("x")`、`TrayError::BridgeUnavailable`、`TrayError::Plugin("x")`、`TrayError::Plugin("x")`；`map_tray_error` 把 `tray_icon::Error::Ohos` 按变体映射到上述 kind，其它错误映射为 `TrayError::Plugin(err.to_string())`

#### Scenario: query_statusbar_items 保持 autotest 门控
- **WHEN** 审查 `query_statusbar_items` 定义与生产段
- **THEN** 函数带 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`；函数体先调用 `tray_icon::statusbar_client()` 再读取 `ITEM` 快照；生产段不含 `DIOXUS_AUTOTEST`

### Requirement: OHOS 默认图标 trait 实现

OHOS 上 `DioxusTrayIcon = tray_icon::Icon` 与 `DioxusMenuIcon = muda::Icon` SHALL 实现 `DioxusIconTrait`（`get_icon`/`from_memory`/`path` 经既有 `load_image_from_memory`/`load_image_from_path`/`resize_rgba_image` 与 `from_rgba`），`get_icon` 在 OHOS 回退内置 `FALLBACK_ICON_RGBA`（460×460）；`resize_rgba_image` 的缩放与零尺寸拒绝语义 MUST 保持不变。

#### Scenario: OHOS 托盘图标与菜单图标实现 DioxusIconTrait
- **WHEN** 审查 `packages/desktop/src/default_icon.rs` 生产段
- **THEN** `use crate::trayicon::DioxusTrayIcon;` 与 `impl DioxusIconTrait for DioxusTrayIcon` 以 `#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]` 门控（OHOS 的 `target_os = "linux"`，BSD 下 `trayicon` 模块不编译）；`use crate::menubar::DioxusMenuIcon;` 与 `impl DioxusIconTrait for DioxusMenuIcon` 以 `#[cfg(not(any(target_os = "ios", target_os = "android")))]` 门控；生产段不含 `target_env = "ohos"`；`from_resource` 仍仅 `#[cfg(target_os = "windows")]`

#### Scenario: 图标缩放与零尺寸拒绝保持
- **WHEN** 调用 `resize_rgba_image` 处理 4×4 红色 RGBA 到 2×2，以及零宽/零高输入
- **THEN** 2×2 输出为 8 个红色字节（`ut_resize_rgba_image_scales_to_requested_size`）；零宽或零高返回 `Err`（`ut_resize_rgba_image_rejects_zero_dimension`）

### Requirement: OHOS 菜单托盘语义文档

`packages/desktop/src/readme.md` 与 `menubar`/`trayicon`/`menu_model`/`ohos_model`/`hooks` 模块文档 SHALL 描述 OHOS 菜单/托盘语义（Route A 入口、快照语义、white/black 映射、不按 24vp 缩放、API 14+ 与 PC/2in1 边界、兼容层与 `trayicon::legacy`、事件归一化）；readme 的 OHOS 章节 MUST NOT 使用会参与 doctest 的 `rust` 代码块。

#### Scenario: readme 与模块文档描述 OHOS 菜单托盘语义
- **WHEN** 审查 `packages/desktop/src/readme.md` 与 `menubar.rs`/`trayicon.rs` 文档注释
- **THEN** `readme.md` 含 `dioxus_desktop::muda`、`dioxus_desktop::trayicon`、`snapshot`、`white`、`black`、`256`、`API 14`、`PC/2in1`、`dioxus::mobile::menubar`、`dioxus::mobile::trayicon`，其 OHOS 章节切片不含 `"```rust\n"` fence（既有桌面 `rust, ignore` 示例块保留）；`menubar.rs` 文档含快照语义与 `set_menubar` 重应用说明；`trayicon.rs` 文档含点击归一化与 `trayicon::legacy` 说明；文档同时覆盖模板 alpha 阈值 128、`size = min(w, h, 256)` 最近邻、托盘菜单点击经 `use_muda_event_handler`、check 项点击翻转状态并发 `MenuEvent`（同普通项经 `ItemClick` 交付）
