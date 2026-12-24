# ohos-desktop-menu Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p2. Update Purpose after archive.

## Requirements

### Requirement: OHOS 菜单 Route A 公开面与类型对齐

`dioxus-desktop` SHALL 在桌面/BSD 上以 `#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))] pub use muda;` 重导出 crates.io `muda`，在 OHOS 上以 `#[cfg(target_env = "ohos")] pub use muda_ohos as muda;` 重导出改名依赖（Cargo 1.95 拒绝同名跨 target 异源，见 packaging spec），使 `dioxus_desktop::muda::*` 与桌面同名可用；`DioxusMenu` MUST 为 `muda::Menu`、`DioxusMenuIcon` MUST 为 `muda::Icon`（`()` 占位仅保留给 ios/android）；legacy `menu_model` MUST 保持私有内部模块（`#[cfg(any(target_env = "ohos", test))] mod menu_model;`），仅经 `menubar` 的兼容重导出对外可见。

#### Scenario: OHOS 公开重导出 muda 且菜单类型与桌面一致
- **WHEN** 审查 `packages/desktop/src/lib.rs` 与 `packages/desktop/src/menubar.rs` 的生产段并在 OHOS target 上编译
- **THEN** `lib.rs` 含 `#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]` + `pub use muda;` 与 `#[cfg(target_env = "ohos")] pub use muda_ohos as muda;`；`menubar.rs` 含 `pub type DioxusMenu = muda::Menu;`、`pub type DioxusMenuIcon = muda::Icon;` 以及 `const _: Option<fn(muda::Menu) -> DioxusMenu>` 与 `const _: Option<fn(muda::Icon) -> DioxusMenuIcon>` 编译期同一性断言；OHOS 编译门控通过

#### Scenario: legacy 菜单模型降为内部兼容层
- **WHEN** 审查 `lib.rs` 与 `menubar.rs` 的模块可见性与类型定义
- **THEN** `lib.rs` 含 `mod menu_model;` 且不含 `pub mod menu_model;`；`menubar.rs` 不再定义 `pub type DioxusMenu = crate::menu_model::Menu;`，但保留 `#[cfg(target_env = "ohos")] pub use crate::menu_model::{...}` 兼容重导出

#### Scenario: 默认菜单栏返回 muda::Menu 且 debug 含开发菜单项
- **WHEN** 审查 OHOS `default_menu_bar` 的实现
- **THEN** 其返回 `muda::Menu`，使用 `muda::Menu::new()`、`Submenu`、`PredefinedMenuItem`（含 `fullscreen`、`hide`、`hide_others`、`show_all`、`maximize`、`minimize`、`close_window`、`quit`、`undo`、`redo`、`cut`、`copy`、`paste`、`select_all`），`Window`/`Edit` 子菜单齐全，debug 下 `Help` 子菜单含 `MenuItem::with_id("dioxus-toggle-dev-tools", "Toggle Developer Tools", true, None)` 与 `MenuItem::with_id("dioxus-float-top", "Float on Top (dev mode only)", true, None)`；不调用 `crate::menu_model::default_menu`，不使用 `.unwrap()`

#### Scenario: 兼容层类型保留供移动端运行器使用
- **WHEN** 审查 `menubar` 与 `trayicon` 的 OHOS 兼容重导出
- **THEN** `menubar` 保留 `pub use crate::menu_model::{default_menu, AboutMetadata, CheckMenuItem, Menu, MenuCommandItem, MenuEntry, MenuError, MenuEvent, MenuItem, MenuItemData, PredefinedMenuItem, PredefinedType, Submenu};`；`trayicon` 顶层 OHOS 兼容导出包含 legacy `TrayItem`、`TrayIconImage`、`TrayQuickOperation`、`TrayError`、`TrayMenuEvent`、`TrayMenuItem`、`TrayMenuItemOptions`、`TraySubMenuItem`、`TrayMenuAction`、`TrayAddPayload`、`TrayUpdateIconPayload`、`TrayClickAction`、`builtin_tray_click_action`

### Requirement: OHOS 菜单栏初始化错误传播

OHOS `init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>` SHALL 同步解析窗口 key、调用 `muda::Menu::refresh_menubar(&key)` 并在成功后写入窗口菜单快照；校验/编码/派发失败 MUST 返回 `Err(String)`（经 `crate::ohos_boot::menu_bar_window_error` 格式化），MUST NOT 派生初始化线程、MUST NOT 只记录日志。

#### Scenario: init_menu_bar 成功刷新菜单并更新快照
- **WHEN** 审查 OHOS `init_menu_bar` 的实现与 `webview.rs` 调用点
- **THEN** OHOS 区域包含 `window_key_for`、`refresh_menubar`、`map_err` 与 `SNAPSHOT` 写入；`webview.rs` 保持 `crate::menubar::init_menu_bar(menu, &window).map_err(|err| format!("failed to initialize the menu bar: {err}"))?;`

#### Scenario: init_menu_bar 失败返回错误字符串
- **WHEN** 窗口 key 解析失败或 `refresh_menubar` 返回错误
- **THEN** 函数返回 `Err` 且消息来自 `crate::ohos_boot::menu_bar_window_error`（前缀 `failed to initialize the OHOS menu bar: `），调用方 `?` 使窗口创建失败；签名保持 `pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>`

#### Scenario: init_menu_bar 不派生初始化线程且不使用 spawn 错误消息
- **WHEN** 审查 OHOS `init_menu_bar` 实现与文档
- **THEN** OHOS 区域不含 `spawn`、`dioxus-menu-init`、`menu_bar_spawn_error`，文档不含 `non-blocking` 与 `cannot propagate`

### Requirement: OHOS MenubarMenu 适配与兼容入口

OHOS `menubar` SHALL 提供 `MenubarMenu` trait 与泛型 `set_menubar<M: MenubarMenu + ?Sized>`/`popup_menu<M: MenubarMenu + ?Sized>`，使 `muda::Menu` 走 p1 `refresh_menubar`/`popup` 路径、legacy `Menu` 走 `muda::dispatch_menu_bridge_call` + `muda::menu_client()` 路径（不新建 `MenuClient`）；`set_menubar` MUST 在成功后更新窗口快照；`popup_menu` MUST 拒绝非有限坐标（`MenuError::InvalidPosition`）；`popup_commands`/`popup_menubar`/`set_menubar_visible`/`menubar_visible`/`execute_predefined` MUST 保留兼容签名并复用共享 client。

#### Scenario: muda::Menu 走 refresh_menubar 与 popup 路径
- **WHEN** 审查 `impl MenubarMenu for muda::Menu`
- **THEN** `ohos_set_menubar` 调用 `self.refresh_menubar(window_key)` 并经 `map_muda_error` 映射，`ohos_popup` 调用 `self.popup(Some(x), Some(y), window_key)` 并经 `map_muda_error` 映射，`ohos_snapshot` 调用 `snapshot_muda_menu`

#### Scenario: legacy Menu 走共享菜单 bridge client
- **WHEN** 审查 `impl MenubarMenu for Menu` 与 `dispatch_menu_result`
- **THEN** 实现经 `to_plugin_menu_item` 构造 `MenuSetMenubarRequest`/`MenuPopupRequest`，通过 `dispatch_menu_result` 派发；`dispatch_menu_result` 使用 `muda::dispatch_menu_bridge_call`、`muda::menu_client()` 与 `futures_channel::oneshot`，`block_on` 仅出现在 worker 闭包内

#### Scenario: set_menubar 成功后更新窗口快照
- **WHEN** 调用 `set_menubar(&menu, &window).await` 且 `ohos_set_menubar` 成功
- **THEN** 函数先 `window_key_for` 解析 key，再 `menu.ohos_set_menubar(&key).await?`，随后 `menu.ohos_snapshot()?` 写入 `SNAPSHOT` 对应窗口 key；失败时不更新快照

#### Scenario: popup_menu 拒绝非有限坐标
- **WHEN** 调用 `popup_menu(&menu, &window, x, y)` 且 `x` 或 `y` 为 `NaN`/`±INFINITY`
- **THEN** `validate_popup_position(x, y)` 返回 `Err(MenuError::InvalidPosition)`，`popup_menu` 在解析 window key 与派发之前返回该错误；有限坐标返回 `Ok(())`

#### Scenario: popup_commands 与 popup_menubar 保留校验与 bridge 派发
- **WHEN** 审查 `popup_commands` 与 `popup_menubar`
- **THEN** `popup_commands` 先调用 `validate_command_popup` 再经 `dispatch_menu_result` 调用 `client.popup_commands(request)`；`popup_menubar` 先调用 `validate_menubar_popup` 再经 `dispatch_menu_result` 调用 `client.popup_menubar(request)`

#### Scenario: set_menubar_visible、menubar_visible 与 execute_predefined 使用共享 client
- **WHEN** 审查 OHOS `menubar` 生产段
- **THEN** `set_menubar_visible` 调用 `muda::set_menubar_visible(visible, &key)`；`menubar_visible` 经 `muda::menu_client()` 调用 `is_menubar_visible(&key)`；`execute_predefined` 经 `dispatch_menu_result` 调用 `client.execute_predefined(MenuPredefinedRequest { action: kind.as_str().to_string(), window_id: Some(key) })`；生产段不含 `MenuClient::new`、`MENU_CLICK_SENDER`、`MenuWriteCoordinator`、`register_menu_event_sender`、`reset_session`

### Requirement: OHOS 菜单事件路由与 hooks

OHOS `menubar::init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>` SHALL 记录事件 proxy、安装 `muda::set_menu_open_handler` 并启动进程内唯一事件线程读取 `muda::MenuEvent::receiver()`，把点击转为 `UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick { menu_id, window_id })`、打开事件转为 `WillOpen { window_id }`；MUST NOT 调用 `muda::MenuEvent::set_event_handler`、MUST NOT 创建第二套 `MenuClient`。OHOS hooks MUST 提供与桌面同名的 `use_muda_event_handler(&muda::MenuEvent)` 与 `use_tray_menu_event_handler(&tray_icon::menu::MenuEvent)`。

#### Scenario: 菜单点击经单一事件线程派发
- **WHEN** `menubar::init` 成功且 `muda::MenuEvent` 通道收到 `MenuEvent { id: MenuId("item") }`
- **THEN** 单一 `"dioxus-menu-events"` 线程读取 `muda::MenuEvent::receiver()`，经 `EVENT_PROXY.get_cloned()` 发送 `UserWindowEvent::OhosMenuEvent(menu_event_from_click("item", window_id))`；`EVENT_THREAD_STARTED` 防止重复线程；`init` 重复调用仅刷新 `EVENT_PROXY` 并返回 `Ok(())`；spawn 失败返回 `Err("failed to spawn the OHOS menu event thread: ...")` 并重置标志

#### Scenario: 菜单打开事件映射为 WillOpen
- **WHEN** `muda::set_menu_open_handler` 收到 `MenuOpenEvent { window_id: "main" }`
- **THEN** handler 发送 `UserWindowEvent::OhosMenuEvent(MenuEvent::WillOpen { window_id: "main" })`（`menu_event_from_open` 映射）；`menu_event_from_click("x", Some("main"))` 映射为 `MenuEvent::ItemClick { menu_id: "x", window_id: Some("main") }`

#### Scenario: OHOS use_muda_event_handler 接收菜单点击
- **WHEN** 应用在 OHOS 调用 `use_muda_event_handler(|event: &muda::MenuEvent| ...)` 并收到 `OhosMenuEvent(MenuEvent::ItemClick { menu_id, .. })`
- **THEN** 回调收到 `muda::MenuEvent { id: muda::MenuId::new(menu_id) }`，`event.id() == menu_id`；`WillOpen` 不触发回调；桌面 cfg 分支保持匹配 `UserWindowEvent::MudaMenuEvent(event)`

#### Scenario: OHOS use_tray_menu_event_handler 保留桌面同名签名
- **WHEN** 审查 `hooks.rs`
- **THEN** `use_tray_menu_event_handler` 仅有一个 `pub fn` 定义，签名为 `&tray_icon::menu::MenuEvent`；OHOS 分支匹配 `OhosTrayMenuEvent(crate::trayicon::legacy::TrayMenuEvent { menu_code })` 并经 `muda_menu_event_from_id(menu_code.clone())` 构造事件；桌面分支匹配 `TrayMenuEvent(event)`

#### Scenario: 不创建第二套菜单 client
- **WHEN** 审查 `menubar.rs` 与 `launch_ohos.rs` 生产段
- **THEN** `menubar.rs` 生产段不含 `MenuClient::new`，全部菜单操作经 `muda::menu_client()`/`muda::set_ohos_app`/`muda::dispatch_menu_bridge_call`；`launch_ohos.rs` 在 `menubar::init` 之前调用 `muda::set_ohos_app(ohos_app.clone())`

### Requirement: OHOS autotest 菜单钩子门控

`simulate_menu_click` 与 `query_menu_items` MUST 仅在 `#[cfg(all(feature = "autotest", target_env = "ohos"))]` 下编译；`simulate_menu_click` MUST 经 `EVENT_PROXY` 派发 `UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick { menu_id, window_id: Some(key) })`；`query_menu_items` MUST 经 `muda::menu_client()` 校验会话后读取 `SNAPSHOT`；生产路径 MUST NOT 引用 `simulate_click_error`，release 产物 MUST NOT 含 autotest 钩子字符串。

#### Scenario: simulate_menu_click 与 query_menu_items 在 autotest 下工作
- **WHEN** 以 `--features mobile,autotest` 构建 OHOS 并调用 `simulate_menu_click("runner-menu-click")` 与 `query_menu_items()`
- **THEN** `simulate_menu_click` 在 `EVENT_PROXY` 可用且 `WINDOW_REGISTRY.resolve()` 成功时派发 `OhosMenuEvent(ItemClick { menu_id: "runner-menu-click", window_id: Some(non-empty key) })`，否则返回 `simulate_click_error(false, false)`/`simulate_click_error(true, true)` 对应消息；`query_menu_items` 经 `muda::menu_client()` 后返回最近一次 `set_menubar` 写入的快照（无快照返回空 `Vec`）

#### Scenario: release 构建不包含 autotest 钩子字符串
- **WHEN** 审查 `menubar.rs`/`trayicon.rs` 生产段并运行 `scripts/ohos/scan-release-hooks.ps1`
- **THEN** `simulate_menu_click`、`query_menu_items`、`query_statusbar_items` 均带 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`；`simulate_click_error` 仅在 `simulate_menu_click` 函数体内引用；生产段不含 `DIOXUS_AUTOTEST`；release `.so`/HAP 扫描不命中 forbidden tokens，feature 树不含 `dioxus-desktop feature "autotest"`
