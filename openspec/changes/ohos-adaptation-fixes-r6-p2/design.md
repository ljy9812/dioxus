# Design — ohos-adaptation-fixes-r6-p2

## Context

See `proposal.md` — Why. 关键现状与约束（已对照源码核实）：

- `packages/desktop/src/lib.rs`：`pub use muda` 仅 `not(any(ios, android, ohos))`；`menu_model` 私有 `#[cfg(any(target_env = "ohos", test))]`；`menubar` OHOS 公开 / 其它平台私有；`trayicon` 仅桌面三平台 + OHOS 编译；`launch_ohos.rs` 仅 OHOS 编译。
- `menubar.rs`：OHOS 仍自建 `MenuClient::new`（`CLIENT` 槽）、`MENU_CLICK_SENDER`、`MenuWriteCoordinator`/`MenuWriteToken`、`crossbeam_channel` 转发线程 `dioxus-menu-events`，`init_menu_bar` 派生 `dioxus-menu-init` 线程且只 log；`DioxusMenu = menu_model::Menu`、`DioxusMenuIcon = ()`。
- `trayicon.rs`：OHOS 自建 `StatusBarClient::new`（`CLIENT` 槽）、`SHUTDOWN` 停止通道、`dioxus-statusbar-events` 线程；`DioxusTray* = ()`；`init_tray_icon` 忽略参数；`default_tray_icon`/`use_tray_icon` 仅桌面；顶层公开 `ohos_model` 的 `TrayIconEvent` 等 legacy 类型。
- `hooks.rs`：桌面 hooks（`use_muda_event_handler`/`use_tray_icon_event_handler`/`use_tray_menu_event_handler`）仅桌面三平台；OHOS 只有 legacy `use_menu_event_handler` 与 legacy 托盘 hooks。
- `default_icon.rs`：`DioxusTrayIcon`/`DioxusMenuIcon` 的 `DioxusIconTrait` 实现排除 OHOS。
- `launch_ohos.rs:243-250`：`menubar::init(&ohos_app, proxy.clone())?; trayicon::init(&ohos_app, proxy)?;`。
- p1 fork（`deps-tauri3/{muda,tray-icon}`）已提供 Route A 契约（`set_ohos_app`/`menu_client`/`set_menu_open_handler`/`Menu::refresh_menubar`/`Menu::popup`/`Menu::to_ohos_items`/`dispatch_menu_bridge_call`/`set_menubar_visible`/`last_bridge_error`/`MenuEvent::receiver`/`MenuOpenEvent`；`tray_icon::set_ohos_app`/`statusbar_client`/`TrayIconBuilder`/`TrayIconEvent::receiver`/`TrayOhosError`/`Error::Ohos`）。
- 跨 phase：p3 拥有 `app.rs`/`ipc.rs`/`ohos_boot.rs`，其中 `ipc.rs:40`、`app.rs:217-222` 仍引用 `crate::trayicon::TrayIconEvent` 与 `TrayClickAction`/`builtin_tray_click_action`（见 Risks 与 Handoff）；p3 的源断言测试读取 `launch_ohos.rs` 生产段（`split("#[cfg(test)]").next()`），p2 必须保持这些不变量。
- 宿主测试：Windows host 使用 crates.io `muda 0.17.2` / `tray-icon 0.21.3`（无 `Error::Ohos`/`TrayOhosError`/`StatusBarClient`），fork-only API 必须 `#[cfg(target_env = "ohos")]`；host 可测逻辑走共享 API 或中性本地类型。
- `#![deny(missing_docs)]`（lib.rs）；release 钩子扫描扫描产物 `.so`（autotest 函数在 feature off 时不进入产物），禁止生产路径引用 `simulate_click_error`。

## Goals / Non-Goals

**Goals:**

- `dioxus_desktop::muda::*`、`dioxus_desktop::trayicon::*` 在 OHOS 上以桌面同名同类型暴露；菜单/托盘全部经由 p1 的 `set_ohos_app` 共享 client，无第二套 `MenuClient`/`StatusBarClient`。
- `DioxusMenu = muda::Menu`、`DioxusMenuIcon = muda::Icon`、`DioxusTrayMenu = tray_icon::menu::Menu`、`DioxusTrayIcon = tray_icon::Icon`、`DioxusTray = tray_icon::TrayIcon`；`init_menu_bar` 错误传播；`init_tray_icon` 使用参数；`default_tray_icon`/`use_tray_icon` OHOS 可用。
- 桌面同名 hooks 在 OHOS 可用；legacy `dioxus::mobile::menubar`/`trayicon` 兼容层与 runner autotest 能力保持（legacy `TrayIconEvent` 迁至 `trayicon::legacy`）。
- 示例改用桌面同名 API（仅最小启动 cfg）；Cargo path 依赖与 CI companion 检查、文档语义完整。

**Non-Goals:**

- 不修改 `deps-tauri3/{muda,tray-icon}`（p1 所有）与 `deps-tauri3/{tao,wry,openharmony-ability}`（p3/p1 所有）。
- 不修改 p3 文件 `app.rs`/`window_ops.rs`/`desktop_context.rs`/`deep_link.rs`/`deep_link_model.rs`/`ohos_boot.rs`/`ipc.rs`；不修改 `config.rs`/`webview.rs`/`notification.rs`/`shortcut.rs`/`url.rs`/`mobile.rs`。
- 不改根 `Cargo.toml`（不新增 `[patch.crates-io]`）；不改 `packages/dioxus`、`examples/ohos/**`、`patches/**`、notes。
- 不新增 tokio 运行时、不新增 panic 路径、不新增 `allow(dead_code)` 无依据豁免。
- 不重新实现 p1 的菜单/托盘转换逻辑（white/black、尺寸、菜单码重映射等由 fork 提供）。

## Decisions

### D1 — `lib.rs` 重导出与模块可见性

- **依赖改名根因（PM 裁决方案 A，Cargo 1.95.0 实测）**：同一依赖名在不同 target 段分别指向 path 与 crates.io 时 Cargo 拒绝解析 manifest：`failed to parse manifest ... Dependency 'muda' has different source paths depending on the build target. Each dependency must have a single canonical source path irrespective of build target.`（给 path 依赖补 `version` 或 `optional` 均无效；最小复现已验证）。因此 OHOS target 依赖改名为 `muda_ohos = { package = "muda", path = ... }` / `tray_icon_ohos = { package = "tray-icon", path = ... }`，根 `Cargo.toml` 保持无 `[patch.crates-io]`，桌面保持 crates.io `muda 0.17.0`/`tray-icon 0.21.0`。
- `lib.rs`：
  - 桌面/BSD：`#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))] pub use muda;`（crates.io 版 `muda`）。
  - OHOS：`#[cfg(target_env = "ohos")] pub use muda_ohos as muda;`（公开名 `dioxus_desktop::muda` 与桌面一致）。
  - 内部 OHOS 模块以 `use crate::muda;`（或 `crate::muda::` 路径）统一引用别名；host 仍走 extern prelude 的 `muda`。
- `mod menu_model;` 保持私有 `#[cfg(any(target_env = "ohos", test))]`，不改为 `pub mod`；legacy 类型仅经 `menubar`/`trayicon` 的兼容重导出可见。
- `menubar` OHOS 保持 `pub mod`，`trayicon` OHOS 保持 `pub mod`，`pub use hooks::*` 不变。
- 备选：让 `menu_model` 公开 → 否决，违背 Route A 收敛与 proposal 约束。

### D2 — Cargo 依赖策略

`packages/desktop/Cargo.toml`：

- `[target.'cfg(target_env = "ohos")'.dependencies]` 增加（改名以规避 Cargo 1.95 的同名跨 target 异源拒绝，见 D1）：
  - `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }`
  - `tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`
- 桌面 target 依赖保持 `muda = { workspace = true }`（0.17.0）与 `tray-icon = { workspace = true }`（0.21.0）不变；根 `Cargo.toml` 不新增 `[patch.crates-io]`（p1 已让 fork `tray-icon` 依赖同仓 path `../muda`）。
- `libc = "0.2.174"` 从 `[dependencies]` 移入 `[target.'cfg(target_os = "android")'.dependencies]`（唯一使用者 `mobile.rs` 的 `#[cfg(target_os = "android")]`）。
- `webbrowser = { workspace = true }` 从 `[dependencies]` 移入 `[target.'cfg(not(target_env = "ohos"))'.dependencies]`（`url.rs` 仅 `#[cfg(not(target_env = "ohos"))]` 使用）。
- 从 OHOS target 段移除 `crossbeam-channel = "0.5"`（重写后 `menubar.rs`/`trayicon.rs` 不再使用；`futures-channel` 通用依赖 + OHOS `futures` 负责 oneshot/BoxFuture/block_on）。
- 验证要求（实现任务内执行，Windows PowerShell，同一时刻一条 cargo 命令）：host `cargo check -p dioxus-desktop` 与 `cargo test -p dioxus-desktop --lib`；OHOS `cargo tree -p dioxus-desktop --target aarch64-unknown-linux-ohos -e normal` 必须出现 path 版 `muda`（0.19.1）与 `tray-icon`（0.24.0），不出现 crates.io 版 `muda 0.17.x`/`tray-icon 0.21.x`。
- 备选：根 `[patch.crates-io]` → 否决（PM 决策，会污染桌面解析）；桌面依赖改用 fork path → 否决（桌面非回归风险）；同键名跨 target 混用 path/registry → Cargo 直接拒绝（D1 根因）。

### D3 — `DioxusMenu` / `DioxusMenuIcon` 与 `default_menu_bar`

- `menubar.rs`：
  - `#[cfg(not(any(target_os = "ios", target_os = "android")))] pub type DioxusMenu = muda::Menu;`；`#[cfg(any(target_os = "ios", target_os = "android"))] pub type DioxusMenu = ();`
  - `#[cfg(not(any(target_os = "ios", target_os = "android")))] pub type DioxusMenuIcon = muda::Icon;`；ios/android 为 `()`。
  - 保留 `#[cfg(target_env = "ohos")] pub use crate::menu_model::{default_menu, AboutMetadata, CheckMenuItem, Menu, MenuCommandItem, MenuEntry, MenuError, MenuEvent, MenuItem, MenuItemData, PredefinedMenuItem, PredefinedType, Submenu};`（legacy 兼容层）。
  - 以编译期断言固定类型同一性（source guard 断言其存在）：
    `#[cfg(target_env = "ohos")] const _: Option<fn(muda::Menu) -> DioxusMenu> = Some(|menu| menu);`
    `#[cfg(target_env = "ohos")] const _: Option<fn(muda::Icon) -> DioxusMenuIcon> = Some(|icon| icon);`
- `default_menu_bar()` OHOS 分支调用 `ohos_platforms::default_menu_bar()` 返回 `muda::Menu`：构造 `Window` 子菜单（`fullscreen`、`separator`、`hide`、`hide_others`、`show_all`、`maximize`、`minimize`、`close_window`、`separator`、`quit`）与 `Edit` 子菜单（`undo`、`redo`、`separator`、`cut`、`copy`、`paste`、`separator`、`select_all`），debug 下追加 `Help` 子菜单含 `MenuItem::with_id("dioxus-toggle-dev-tools", "Toggle Developer Tools", true, None)` 与 `MenuItem::with_id("dioxus-float-top", "Float on Top (dev mode only)", true, None)`（与 p3 `handle_ohos_menu_event` 及桌面默认一致）；所有 `append_items` 用 `if let Err(err) = ... { tracing::warn!("failed to build the default OHOS menu bar: {err}"); }`，无 `.unwrap()`。不再调用 `crate::menu_model::default_menu`。
- 桌面 `desktop_platforms::default_menu_bar` 不变。

### D4 — `init_menu_bar` 错误传播（OHOS）

- 签名保持 `pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>`；OHOS 分支：
  1. `let key = window_key_for(window).map_err(crate::ohos_boot::menu_bar_window_error)?;`
  2. `menu.refresh_menubar(&key).map_err(map_muda_error).map_err(crate::ohos_boot::menu_bar_window_error)?;`
  3. `let snapshot = snapshot_muda_menu(menu).map_err(crate::ohos_boot::menu_bar_window_error)?;`
  4. 写入 `SNAPSHOT`（`Mutex<Option<HashMap<String, Vec<MenuItemData>>>>`）。
- `refresh_menubar` 同步校验 window key、编码图标（PNG）并派发到 p1 菜单 worker；校验/编码/派发失败立即返回 `Err`，`webview.rs:689` 的 `map_err(|err| format!("failed to initialize the menu bar: {err}"))?` 使窗口创建中止。异步 bridge 结果由 `muda::last_bridge_error()` 观测。
- 不派生 `dioxus-menu-init` 线程、不调用 `futures::executor::block_on`、不引用 `menu_bar_spawn_error`；文档删除 "non-blocking"/"cannot propagate"。
- `snapshot_muda_menu(menu: &muda::Menu) -> Result<Vec<MenuItemData>, MenuError>`：`menu.to_ohos_items().map_err(map_muda_error)?` → `snapshot_items_from_ohos` → `legacy_menu_items_from_snapshot`。
- 备选：保留 worker 线程 + log → 否决（PM 要求失败传播、消除线程）。

### D5 — `MenubarMenu` 适配 trait 与 legacy 兼容入口

OHOS `ohos_platforms`（导出 `pub trait MenubarMenu`）：

```rust
pub trait MenubarMenu {
    fn ohos_set_menubar(&self, window_key: &str) -> futures::future::BoxFuture<'static, Result<(), MenuError>>;
    fn ohos_popup(&self, window_key: &str, x: f64, y: f64) -> futures::future::BoxFuture<'static, Result<(), MenuError>>;
    fn ohos_snapshot(&self) -> Result<Vec<MenuItemData>, MenuError>;
}
```

- `impl MenubarMenu for muda::Menu`：`refresh_menubar(window_key)` / `popup(Some(x), Some(y), window_key)` 经 `map_muda_error` 立即得到 `Result` 再包成 ready future（不阻塞、不占 worker）；`ohos_snapshot` 用 `snapshot_muda_menu`。
- `impl MenubarMenu for Menu`（legacy `menu_model::Menu`）：把 `to_menu_item_data()` 经 `to_plugin_menu_item` 转为 `MenuSetMenubarRequest`/`MenuPopupRequest`，通过 `dispatch_menu_result` 派发到 p1 worker；`ohos_snapshot = Ok(self.to_menu_item_data())`。
- `dispatch_menu_result<F: FnOnce() -> Result<(), MenuError> + Send + 'static>(f: F) -> BoxFuture<'static, Result<(), MenuError>>`：`futures_channel::oneshot::channel`；`muda::dispatch_menu_bridge_call(move || { let _ = tx.send(f()); })`；`Err(err)` → `map_muda_error`；await 被取消 → `MenuError::BridgeUnavailable`。worker 闭包内 `muda::menu_client().map_err(map_muda_error)?` 后 `futures::executor::block_on(client.<op>(request))`，插件错误经 `map_plugin_error`（`classify_menu_error`）。**主线程不 block_on**。
- 导出：
  - `pub async fn set_menubar<M: MenubarMenu + ?Sized>(menu: &M, window: &Window) -> Result<(), MenuError>`：`window_key_for` → `menu.ohos_set_menubar(&key).await?` → `menu.ohos_snapshot()?` → 写入 `SNAPSHOT`。
  - `pub async fn popup_menu<M: MenubarMenu + ?Sized>(menu: &M, window: &Window, x: f64, y: f64) -> Result<(), MenuError>`：`validate_popup_position(x, y)?` → `window_key_for` → `menu.ohos_popup(&key, x, y).await`。
  - `popup_commands` / `popup_menubar`：保持签名；`validate_command_popup`/`validate_menubar_popup` 后经 `dispatch_menu_result` 调用 `client.popup_commands`/`client.popup_menubar`。
  - `pub async fn set_menubar_visible(visible: bool, window: &Window) -> Result<(), MenuError>`：`window_key_for` → `muda::set_menubar_visible(visible, &key).map_err(map_muda_error)`（p1 同步校验 + 派发）。
  - `pub fn menubar_visible(window: &Window) -> Result<bool, MenuError>`：`muda::menu_client().map_err(map_muda_error)?` → `client.is_menubar_visible(&key)`。
  - `pub async fn execute_predefined(kind: PredefinedType, window: &Window) -> Result<(), MenuError>`：`window_key_for` → `dispatch_menu_result` 调 `client.execute_predefined(MenuPredefinedRequest { action: kind.as_str().to_string(), window_id: Some(key) })`。
  - `pub use ohos_platforms::{execute_predefined, menubar_visible, popup_commands, popup_menu, popup_menubar, set_menubar, set_menubar_visible, MenubarMenu};`；删除 `register_menu_event_sender` 导出。
- 错误映射：`map_muda_error(err: muda::Error) -> MenuError`（`#[cfg(target_env = "ohos")]`，因 host `muda::Error` 无 `Ohos` 变体）：`Error::Ohos(ohos)` 按变体映射到中性 `MudaErrorKind` → `menu_error_from_muda(kind, ohos.to_string())`（`BridgeUnavailable`/`ChannelClosed` → `MenuError::BridgeUnavailable`，其余 → `MenuError::Plugin(display)`）；其它错误 → `MenuError::Plugin(err.to_string())`（`Error` 为 `#[non_exhaustive]`，需 `_` 分支）。
- 删除：`CLIENT` 静态槽、`MENU_CLICK_SENDER`、`WRITE_COORDINATOR`、`MENU_WRITE_LOCK`、`coordinator`、`menu_write_lock`、`reset_session`、`client`、`register_menu_event_sender`、`set_menubar_key`、`impl From<MenuCommandItem> for plugin::MenuCommandItem` 若无引用一并移除（`popup_commands` 直接用 `items.into_iter().map(Into::into)` 保留该 From 或改为显式构造——保留 `From` 以避免额外改动）。`MenuClient` 不再被导入。
- 文档：`set_menubar`/`popup_menu`/模块文档注明**快照语义**：`set_menubar`（及 `init_menu_bar`）刷新原生菜单栏并记录结果快照，修改 `muda::Menu`/legacy `Menu` 后必须重新调用 `set_menubar` 才会更新原生菜单栏与记录快照；`popup_menu`/`Menu::refresh_menubar`/`Menu::popup` 直接推送当前菜单树但不更新记录快照。

### D6 — 菜单事件路由与 autotest

`ohos_platforms` 新增 `static EVENT_PROXY: RefreshableSlot<EventLoopProxy<UserWindowEvent>> = RefreshableSlot::new();`、`static EVENT_THREAD_STARTED: AtomicBool = AtomicBool::new(false);`；保留 `SNAPSHOT`、`WINDOW_REGISTRY`。

- `pub(crate) fn init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>`：
  1. 清空 `SNAPSHOT` 与 `WINDOW_REGISTRY`；`EVENT_PROXY.replace(proxy)`。
  2. 安装 `muda::set_menu_open_handler(Some(move |event: muda::MenuOpenEvent| { if let Some(proxy) = EVENT_PROXY.get_cloned() { let _ = proxy.send_event(UserWindowEvent::OhosMenuEvent(menu_event_from_open(event.window_id))); } }))`。
  3. 若 `EVENT_THREAD_STARTED.swap(true, AcqRel)` 为 true 直接 `Ok(())`（进程内单线程；旧线程每次事件从 `EVENT_PROXY` 取最新 proxy，天然支持 Ability 重建）。
  4. 派生线程 `"dioxus-menu-events"`：`while let Ok(event) = muda::MenuEvent::receiver().recv() { let window_id = WINDOW_REGISTRY.lock().unwrap_or_else(|e| e.into_inner()).resolve().ok(); let Some(proxy) = EVENT_PROXY.get_cloned() else { continue; }; let _ = proxy.send_event(UserWindowEvent::OhosMenuEvent(menu_event_from_click(event.id.0, window_id))); }`；proxy 缺失或发送失败时 `continue`（不退出线程，后续 `init` 替换 proxy 后继续消费）；`receiver` 是进程级静态通道，关闭后不可重开，因此线程退出不重置 `EVENT_THREAD_STARTED`（避免 `init` 返回成功却无消费线程的竞争）。
  5. spawn 失败：`EVENT_THREAD_STARTED.store(false, Release)` 并返回 `Err(format!("failed to spawn the OHOS menu event thread: {err}"))`。
- **不得**在 OHOS 调用 `muda::MenuEvent::set_event_handler`（会把事件从 `receiver()` 通道截走；桌面 app.rs 的 `set_menubar_receiver` 仅桌面 cfg）。tray-icon 的托盘菜单点击经 p1 `muda::send_menu_event` 进入同一 `MenuEvent` 通道，因此 OHOS 托盘菜单点击同样经 `use_muda_event_handler` 交付（与桌面 OnceCell 首个 handler 生效的语义一致）。
- autotest（`#[cfg(all(feature = "autotest", target_env = "ohos"))]`）：
  - `simulate_menu_click(item_id: &str) -> Result<(), String>`：`WINDOW_REGISTRY.resolve()?`；`EVENT_PROXY.get_cloned()` 为 `None` → `Err(simulate_click_error(false, false).unwrap_or("menu event sender is not registered").to_string())`；`proxy.send_event(UserWindowEvent::OhosMenuEvent(menu_event_from_click(item_id.to_owned(), Some(window_key))))` 失败 → `Err(simulate_click_error(true, true).unwrap_or("menu event sender is disconnected").to_string())`。直接派发到 event loop，绕过 muda check 翻转逻辑。
  - `query_menu_items() -> Result<Vec<MenuItemData>, String>`：`muda::menu_client().map_err(|err| err.to_string())?`；`WINDOW_REGISTRY.resolve()?`；读取 `SNAPSHOT` 对应 key（缺省空 Vec）。
- `simulate_click_error` 仅在这两个 autotest 函数内引用（生产路径零引用，release 产物不含其字符串）。
- 说明：p1 `toggle_check_item` 翻转共享状态后无条件发送 `MenuEvent`（`deps-tauri3/muda/src/platform_impl/ohos/mod.rs` `toggle_check_item`），`emit_menu_click` 仅在非 check 项补发普通 `MenuEvent`；因此 OHOS 菜单 check 项点击同样经 `ItemClick` 触发 `handle_ohos_menu_event` 与 `use_muda_event_handler`（p1 契约，文档注明）。

### D7 — `trayicon` 类型对齐与 legacy 模块

- `trayicon.rs` 顶部（模块仅在桌面三平台 + OHOS 编译，ios/android 分支不可达，删除）：
  - 依赖别名（OHOS 依赖键为 `tray_icon_ohos`，见 D1/D2）：`#[cfg(target_env = "ohos")] pub(crate) use tray_icon_ohos as tray_icon;`，使 `trayicon.rs` 内 `pub use tray_icon::*;` 与 `tray_icon::...` 路径在 OHOS 解析到 fork，桌面解析到 extern crate；`hooks.rs`/`launch_ohos.rs` 可经 `use crate::trayicon::tray_icon;` 复用别名。
  - `use dioxus_core::{provide_context, try_consume_context, use_hook};` 无条件。
  - `pub use tray_icon::*;` 无条件（OHOS 带出 `TrayIcon`、`TrayIconBuilder`、`TrayIconEvent`、`TrayIconId`、`Icon`、`BadIcon`、`Error`、`TrayOhosError`、`StatusBarClient`、`Rect`、`MouseButton`、`MouseButtonState`、`menu`、`dpi` 等；host 0.21.3 无 OHOS-only 项，host 代码不得引用 `TrayOhosError`/`StatusBarClient`）。
  - `pub type DioxusTrayMenu = tray_icon::menu::Menu;`、`pub type DioxusTrayIcon = tray_icon::Icon;`、`pub type DioxusTray = tray_icon::TrayIcon;` 无条件。
- `#[cfg(any(test, target_env = "ohos"))] pub mod legacy { pub use super::ohos_model::{builtin_tray_click_action, TrayAddPayload, TrayClickAction, TrayError, TrayIconEvent, TrayIconImage, TrayItem, TrayMenuAction, TrayMenuEvent, TrayMenuItem, TrayMenuItemOptions, TrayQuickOperation, TraySubMenuItem, TrayUpdateIconPayload}; }`（带文档注释；legacy `TrayIconEvent` 仅在此路径）。
- 顶层 OHOS 兼容重导出（不覆盖 tray-icon 同名类型）：
  `#[cfg(target_env = "ohos")] pub use ohos_model::{builtin_tray_click_action, TrayAddPayload, TrayClickAction, TrayError, TrayIconImage, TrayItem, TrayMenuAction, TrayMenuEvent, TrayMenuItem, TrayMenuItemOptions, TrayQuickOperation, TraySubMenuItem, TrayUpdateIconPayload};`
  （**不含** `TrayIconEvent`；顶层 `TrayIconEvent` 即 `tray_icon::TrayIconEvent`。）
- 顶层 `#[cfg(target_env = "ohos")] pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;`（供 `hooks.rs` 等 crate 内模块使用；不进入公开 API）。
- `ohos_model` 保持 `#[cfg(any(test, target_env = "ohos"))] mod ohos_model`；内部 `TrayIconEvent`/`TrayClickAction`/`builtin_tray_click_action`/`TrayMenuEvent`/`TrayError` 等保留（供 `app.rs`/runner 经 `legacy` 使用）。

### D8 — `init_tray_icon` / `default_tray_icon` / `use_tray_icon`

- 拆分为两个同名 cfg 函数（返回类型不同）：
  - `#[cfg(target_env = "ohos")] pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray>`：
    `let icon = icon.map(Ok).unwrap_or_else(crate::default_icon);`
    `let builder = tray_icon::TrayIconBuilder::new().with_id("main").with_menu(Box::new(menu)).with_menu_on_left_click(false);`
    `Ok(icon)` → `.with_icon(icon)`；`Err(err)` → `tracing::trace!("No tray icon: {err:?}")`（不加 icon，p1 `TrayIcon::new` 无图标时行为由 fork 决定：构建失败或仅菜单，均不 panic）；
    `match builder.build() { Ok(tray) => { provide_context(tray.clone()); Some(tray) } Err(err) => { tracing::error!("failed to build the OHOS tray icon: {err}"); None } }`。
    `.with_id("main")` 使 `tray.id()` 与 hooks 重建事件的 `TrayIconId::new("main")` 一致。
  - `#[cfg(not(target_env = "ohos"))] pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> DioxusTray`：保留既有桌面实现（`tray.build().expect(...)`）不变。
- `default_tray_icon() -> DioxusTrayMenu`：OHOS 分支 `let menu = tray_icon::menu::Menu::new(); if let Err(err) = menu.append_items(&[&tray_icon::menu::PredefinedMenuItem::quit(None)]) { tracing::warn!("failed to build the default OHOS tray menu: {err}"); } menu`；桌面分支不变。
- `pub fn use_tray_icon() -> Option<tray_icon::TrayIcon>`：无条件 `use_hook(try_consume_context)`（删除桌面 cfg）。

### D9 — 托盘事件路由、纯映射与 legacy 操作

`ohos_model` 新增纯函数（host 可测）：

- `pub fn tray_icon_event_from_tray_event(event: &tray_icon::TrayIconEvent) -> Option<TrayIconEvent>`：`TrayIconEvent::Click { button, .. }` → `MouseButton::Right => Some(TrayIconEvent::RightClick)`、`Left => Some(LeftClick)`、`Middle => Some(Unknown("middleClick".to_string()))`；其余（`_`，枚举 `#[non_exhaustive]`）→ `None`。`MouseButton` 在 host 0.21.3 与 fork 0.24 均为三变体且非 `non_exhaustive`，button 匹配必须穷举（不写 `_`）。
- `pub fn ohos_tray_icon_event_from_legacy(legacy: &TrayIconEvent) -> tray_icon::TrayIconEvent`：`RightClick => MouseButton::Right`，`LeftClick | Unknown(_) => MouseButton::Left`；返回 `TrayIconEvent::Click { id: TrayIconId::new("main"), position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0), rect: tray_icon::Rect::default(), button, button_state: tray_icon::MouseButtonState::Up }`（与 p1 状态栏点击归一化一致）。
- `pub enum TrayErrorKind { NotSupported, InvalidIcon, InvalidArgument, BridgeUnavailable, BridgeCallFailed, ChannelClosed }` + `pub fn tray_error_from_kind(kind: TrayErrorKind, message: String) -> TrayError`：`NotSupported → TrayError::Unsupported(message)`；`InvalidIcon | InvalidArgument → TrayError::InvalidInput(message)`；`BridgeUnavailable → TrayError::BridgeUnavailable`；`BridgeCallFailed | ChannelClosed → TrayError::Plugin(message)`。
- 删除 `tray_icon_event_from_click_type`、`tray_menu_event_from_code` 及其单测（点击归一化改由 fork 完成，菜单码事件不再经 legacy 通道）。

`ohos_platforms`：

- 保留 `ITEM: Mutex<Option<TrayItem>>`；删除 `CLIENT`、`SHUTDOWN`、`reset_state`、`client()`；新增 `EVENT_PROXY: RefreshableSlot<EventLoopProxy<UserWindowEvent>>`、`EVENT_THREAD_STARTED: AtomicBool`。
- `pub(crate) fn init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>`：
  1. `*ITEM.lock().unwrap_or_else(|e| e.into_inner()) = None; EVENT_PROXY.replace(proxy);`
  2. 若 `EVENT_THREAD_STARTED.swap(true, AcqRel)` 为 true → `Ok(())`。
  3. 派生 `"dioxus-tray-events"` 线程：`while let Ok(event) = tray_icon::TrayIconEvent::receiver().recv() { let Some(legacy) = tray_icon_event_from_tray_event(&event) else { continue; }; let Some(proxy) = EVENT_PROXY.get_cloned() else { continue; }; let _ = proxy.send_event(UserWindowEvent::OhosTrayIconEvent(legacy)); }`；proxy 缺失或发送失败时 `continue`（不退出线程）；`receiver` 是进程级静态通道，关闭后不可重开，线程退出不重置 `EVENT_THREAD_STARTED`。
  4. spawn 失败：重置标志并 `Err(crate::ohos_boot::statusbar_thread_spawn_error(err))`。
- `map_tray_error(err: tray_icon::Error) -> TrayError`（`#[cfg(target_env = "ohos")]`）：`tray_icon::Error::Ohos(ohos)` 按 6 变体映射 `TrayErrorKind` → `tray_error_from_kind(kind, message)`；其它 → `TrayError::Plugin(err.to_string())`（`Error` 为 `#[non_exhaustive]`，跨 crate 匹配必须保留 `_` 分支）。
- legacy 操作 `add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined`：把 `client()?` 改为 `tray_icon::statusbar_client().map_err(map_tray_error)?`；插件调用错误继续 `map_plugin_error`（`classify_statusbar_error`）；`ITEM` 影子快照更新逻辑不变。
- `query_statusbar_items`（`#[cfg(all(feature = "autotest", target_env = "ohos"))]`）：`tray_icon::statusbar_client().map_err(|err| err.to_string())?;` 后读取 `ITEM` 快照。
- 导出保持：`pub(crate) use ohos_platforms::init;`、`pub use ohos_platforms::{add, execute_predefined, remove, update_icon, update_menu, update_tips};`、autotest `query_statusbar_items`。
- 文档：托盘点击归一化（rightClick→Right，其余→Left；position `(0.0,0.0)`、rect 默认、button_state Up、id `"main"`）；托盘菜单点击经 `use_muda_event_handler`；legacy 操作与 Route A `TrayIcon` 共用同一 `statusbar_client()`。

### D10 — `menu_model` 纯层清理与新增

- 删除 `MenuWriteToken`、`MenuWriteCoordinator` 及其单测 `ut_menu_write_coordinator_ordering`、`ut_menu_write_coordinator_clear_invalidates_old_session_tokens`。
- 删除 `MENU_WINDOW_NOT_INITIALIZED` 与 `MenuWindowRegistry::resolve` 上的 `#[cfg_attr(not(any(test, feature = "autotest")), allow(dead_code))]`（`resolve` 在 OHOS 菜单事件线程生产路径被调用，`MENU_WINDOW_NOT_INITIALIZED` 被 `resolve` 使用）。
- 新增（host 可测）：
  - `pub(crate) fn validate_popup_position(x: f64, y: f64) -> Result<(), MenuError>`：`!x.is_finite() || !y.is_finite()` → `Err(MenuError::InvalidPosition)`，否则 `Ok(())`。
  - `pub(crate) struct SnapshotItem { id, item_type, text, enabled, accelerator, accelerator_display_only, predefined_type, checked, icon, native_icon, submenu_items: Option<Vec<SnapshotItem>>, about_metadata: Option<AboutMetadata> }`（中性镜像，避免 host 测试依赖 `muda::OhosMenuItem`）。
  - `pub(crate) fn legacy_menu_items_from_snapshot(items: Vec<SnapshotItem>) -> Vec<MenuItemData>`：递归映射全部字段。
  - `#[cfg(target_env = "ohos")] pub(crate) fn snapshot_items_from_ohos(items: Vec<muda::OhosMenuItem>) -> Vec<SnapshotItem>`：递归映射 `OhosMenuItem`/`OhosAboutMetadata` → `SnapshotItem`/`AboutMetadata`（`predefined_type` 保留字符串）。
  - `pub(crate) enum MudaErrorKind { NotSupported, InvalidIcon, InvalidArgument, BridgeUnavailable, BridgeCallFailed, ChannelClosed }` + `pub(crate) fn menu_error_from_muda(kind: MudaErrorKind, display: String) -> MenuError`：`BridgeUnavailable | ChannelClosed → MenuError::BridgeUnavailable`；其余 → `MenuError::Plugin(display)`。
  - `pub(crate) fn muda_menu_event_from_id(menu_id: String) -> muda::MenuEvent { muda::MenuEvent { id: muda::MenuId::new(menu_id) } }`（`muda` 在 host 0.17.2 与 OHOS fork 均可用）。
- 保留：`Menu`/`MenuEntry`/`MenuItem`/`CheckMenuItem`/`Submenu`/`PredefinedMenuItem`/`PredefinedType`/`AboutMetadata`/`MenuItemData`/`MenuError`/`default_menu`/`MenuCommandItem`/`validate_command_popup`/`validate_menubar_popup`/`window_key`/`MenuWindowRegistry`/`classify_menu_error`/`MenuEvent`/`menu_event_from_click`/`menu_event_from_open`/`simulate_click_error`/`to_plugin_menu_item`/`to_plugin_about_metadata`。
- 新增 host 单测：`ut_validate_popup_position_rejects_non_finite`、`ut_legacy_menu_items_from_snapshot_maps_fields`、`ut_menu_error_from_muda_maps_kinds`、`ut_muda_menu_event_from_id_preserves_id`。

### D11 — `hooks` 统一为桌面同名

`hooks.rs` 中三个桌面 hooks 的 cfg 扩展为 `any(target_env = "ohos", all(any(target_os = "windows", target_os = "linux", target_os = "macos"), not(target_env = "ohos")))`，函数体按 `target_env = "ohos"` 分支（OHOS 下以 `use crate::muda;` 与 `use crate::trayicon::tray_icon;` 解析改名依赖别名）：

- `use_muda_event_handler(&muda::MenuEvent)`：桌面匹配 `UserWindowEvent::MudaMenuEvent(event)`；OHOS 匹配 `UserWindowEvent::OhosMenuEvent(crate::menubar::MenuEvent::ItemClick { menu_id, .. })` → `handler(&crate::menu_model::muda_menu_event_from_id(menu_id.clone()))`（`WillOpen` 不触发）。
- `use_tray_menu_event_handler(&tray_icon::menu::MenuEvent)`：桌面匹配 `TrayMenuEvent(event)`；OHOS 匹配 `OhosTrayMenuEvent(crate::trayicon::legacy::TrayMenuEvent { menu_code })` → `handler(&crate::menu_model::muda_menu_event_from_id(menu_code.clone()))`（注：OHOS 实际托盘菜单点击经 `use_muda_event_handler` 交付，此分支保留签名兼容）。
- `use_tray_icon_event_handler(&tray_icon::TrayIconEvent)`：桌面匹配 `TrayIconEvent(event)`；OHOS 匹配 `OhosTrayIconEvent(legacy)` → `handler(&crate::trayicon::ohos_tray_icon_event_from_legacy(legacy))`。
- 保留 OHOS legacy `use_menu_event_handler(&crate::menubar::MenuEvent)` 与 `use_deep_link_event_handler(&crate::deep_link::DeepLinkEvent)`；`use_window`/`use_wry_event_handler`/`use_asset_handler`/`use_global_shortcut` 不变。
- `docsrs` 的 `doc(cfg(...))` 同步更新。删除原先 OHOS 专用的同名 `use_tray_icon_event_handler`/`use_tray_menu_event_handler` 定义（改为统一函数内的 OHOS 分支）。

### D12 — `default_icon` 扩展到 OHOS

- `use crate::trayicon::DioxusTrayIcon;` 与 `impl DioxusIconTrait for DioxusTrayIcon` 的 cfg 从 `all(any(linux,macos,windows), not(ohos))` 改为 `any(target_os = "linux", target_os = "macos", target_os = "windows")`（OHOS 的 `target_os = "linux"`；BSD 上 `trayicon` 模块不编译，不能放宽到 BSD；不引入 `target_env = "ohos"` token）。
- `use crate::menubar::DioxusMenuIcon;` 与 `impl DioxusIconTrait for DioxusMenuIcon` 改为 `not(any(target_os = "ios", target_os = "android"))`（`muda` 在 BSD 存在）。
- `#[cfg(target_os = "windows")]` 的 `from_resource` 分支与 `tao::window::Icon` 实现不变；`FALLBACK_ICON_RGBA` 460×460 不变。
- OHOS 上 `DioxusTrayIcon = tray_icon::Icon`、`DioxusMenuIcon = muda::Icon`（两个不同 crate 的独立类型，无 coherence 冲突），`from_rgba` 均可用；`get_icon` 在 OHOS 直接回退内置图标。

### D13 — `launch_ohos.rs` 启动顺序

在 `setup_ohos_runtime` 中 `install_ohos_ffi_invoker(ohos_app.clone())` 之后、`menubar::init` 之前插入（`MenuBridgePlugin`/`StatusBarBridgePlugin`/`AppControlBridgePlugin` 等插件注册保持原顺序；文件顶部以 `use crate::muda;`、`use crate::trayicon::tray_icon;` 解析改名依赖别名）：

```rust
muda::set_ohos_app(ohos_app.clone())
    .map_err(crate::ohos_boot::menu_client_init_error)?;
tray_icon::set_ohos_app(ohos_app.clone())
    .map_err(crate::ohos_boot::statusbar_client_init_error)?;

let proxy = event_loop.create_proxy();
crate::menubar::init(proxy.clone())?;
crate::trayicon::init(proxy)?;
crate::notification::init(&ohos_app)?;
```

- 保留 `pub(crate) fn ohos_app()`、`OHOS_APP` 槽、`AppControlBridgePlugin` 注册（p3 只读接口）及后续 `desktop_config.event_loop = Some(event_loop)`。
- 不调用 `MenuClient::new`/`StatusBarClient::new`、不重复注册 plugin。
- 保留 p3 源断言依赖的 `launch_ohos.rs` 文本不变量：`*control_flow = app.control_flow`、`UserWindowEvent::OhosDeepLink(_) => {}` 及其前 `// Delivered` 注释（含 `app.tick`/`apply_event`）、无 `UserWindowEvent::Shutdown`、docs 含 `create_lifecycle_handle`/`returns unit`/`NAPI`、`load_debug_env_file` 结构与日志、三个 launch 函数签名无显式 `-> ()`/`-> !`。
- 源断言 `ut_ohos_launch_route_a_init_order_source` 放在 `menubar.rs` 的 `#[cfg(test)] mod tests`（`launch_ohos.rs` 仅 OHOS 编译，其内部测试 host 不运行）。

### D14 — 示例改为桌面同名 API

两示例统一使用平台别名：

```rust
#[cfg(target_env = "ohos")]
use dioxus::mobile as platform;
#[cfg(not(target_env = "ohos"))]
use dioxus::desktop as platform;
```

- `examples/08-apis/custom_menu.rs`：
  - `use platform::muda::*; use platform::use_muda_event_handler;`
  - 单一 `fn main()`：构造 `Menu`/`Submenu`/`PredefinedMenuItem`/`MenuItem::with_id("switch-text", "Switch text", true, None)`（保留现有 `.unwrap()`，示例代码）；`let config = platform::Config::new().with_menu(menu);`；OHOS 用 `dioxus::LaunchBuilder::mobile().with_cfg(config).launch(app)`，其它平台 `dioxus::LaunchBuilder::new().with_cfg(config).launch(app)`。
  - `app()` 仅 `use_muda_event_handler(move |muda_event| if muda_event.id() == "switch-text" { text.set("Switched to text".to_string()); })`，删除 OHOS legacy 分支。
- `examples/08-apis/multiwindow_with_tray_icon.rs`：
  - `use platform::trayicon::{default_tray_icon, init_tray_icon}; use platform::use_tray_icon_event_handler;`
  - `fn main()` 仅启动 cfg：OHOS `dioxus::LaunchBuilder::mobile().launch(app)`，其它 `dioxus::launch(app)`。
  - `use_hook(|| { platform::window().set_close_behavior(platform::WindowCloseBehaviour::WindowHides); let _ = init_tray_icon(default_tray_icon(), None); })`；新增 `use_tray_icon_event_handler(move |event| if let platform::trayicon::TrayIconEvent::Click { button, .. } = event { println!("tray icon clicked: {button:?}"); });`。
  - 新窗口按钮：`let window = platform::window();`；OHOS-only `Config::new().with_ohos_window_label(label)`，其它 `Default::default()`；`window.new_window(VirtualDom::new(popup), cfg)`；删除 legacy `TrayItem`/`TrayIconImage`/`TrayQuickOperation`/`add` 分支。
- 说明：08-apis 示例无 `required-features`，裸 `cargo check` 可能落到 desktop feature；OHOS 验证必须用 `--no-default-features --features mobile --target aarch64-unknown-linux-ohos --example custom_menu --example multiwindow_with_tray_icon`。

### D15 — CI companion 缺失检查

- `.github/workflows/ohos-host.yml`（bash 清单）与 `.github/workflows/ohos-release.yml`（bash 清单 + pwsh `foreach` 清单）在 `ws/deps-tauri3` 缺失检查中追加 `muda/Cargo.toml`、`tray-icon/Cargo.toml`；追加一行注释说明 companion 仓根目录需包含 `muda/` 与 `tray-icon/`（`ljy9812/dioxus-ohos-deps`）。
- 复用既有 `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/`OHOS_DEPS_ARCHIVE_URL`，不新增 env 变量、不改物化逻辑。
- 预期计数：`ohos-host.yml` 中 `muda/Cargo.toml` 1 次、`tray-icon/Cargo.toml` 1 次；`ohos-release.yml` 各 2 次（bash + pwsh）。

### D16 — 文档与注释语义

- `packages/desktop/src/readme.md` 追加 OHOS 章节（无 `rust` 代码块；用 `text` 或纯列表，避免 host doctest 编译 OHOS-only API），必须包含：`dioxus_desktop::muda`、`dioxus_desktop::trayicon` Route A 入口；快照语义（`set_menubar`/`init_menu_bar` 刷新并记录快照，修改菜单后重新 `set_menubar`；`popup_menu`/`refresh_menubar` 推送当前菜单树但不更新记录快照）；white/black 映射（模板模式 alpha 阈值 128 单色双图，非模板同图）；不按 24vp 固定缩放（`size = min(w, h, 256)` 最近邻，ArkTS 侧按密度缩放）；API 14+ 与 PC/2in1 平台边界；`dioxus::mobile::menubar`/`dioxus::mobile::trayicon` 兼容层与 `trayicon::legacy`；托盘点击归一化；托盘菜单点击经 `use_muda_event_handler`；check 项点击翻转状态并发 `MenuEvent`（同普通项经 `ItemClick` 交付）。
- 模块/函数文档：`menubar`（Route A、快照语义、单 client、init_menu_bar 错误传播、legacy 兼容）、`trayicon`（Route A、legacy 模块、点击归一化、共享 client）、`menu_model`/`ohos_model`（内部适配/测试）、`hooks`（OHOS 桌面同名语义）。
- 所有新增 `pub` 项必须有文档注释（`#![deny(missing_docs)]`）。

## Risks / Trade-offs

- **[p3 文件 `ipc.rs:40`、`app.rs:217-222` 引用旧 `crate::trayicon::TrayIconEvent`/`TrayClickAction`/`builtin_tray_click_action`]** → p2 将 legacy 类型迁到 `crate::trayicon::legacy` 后，p3 拥有的这两个文件在 OHOS 上无法编译。缓解：见 Handoff，PM 必须协调 p3 将 5 处引用改为 `crate::trayicon::legacy::*`；p2 的 host 测试不依赖该改动，OHOS `cargo check` 需在 p3 改动后执行。
- **[`ohos_boot.rs` 三个 helper 在 OHOS 变为未使用]**（`menu_event_sender_init_error`、`statusbar_subscribe_error`、`menu_bar_spawn_error`；p2 不再派生菜单初始化线程/注入 sender） → p3 拥有的 `ohos_boot.rs` 在 OHOS 上可能产生 `dead_code` 警告；p2 不改该文件，由 p3 删除或标注（见 Handoff）。
- **[Cargo 解析冲突]**（桌面 `muda 0.17`/`tray-icon 0.21` 与 OHOS path `0.19.1`/`0.24.0` 同 target 解析） → **已发生并由 PM 裁决方案 A**：Cargo 1.95.0 拒绝同一依赖名跨 target 混用 path 与 crates.io（`Dependency 'muda' has different source paths depending on the build target`）。OHOS target 依赖改名 `muda_ohos = { package = "muda", path = ... }` / `tray_icon_ohos = { package = "tray-icon", path = ... }`，`lib.rs` OHOS 段 `pub use muda_ohos as muda;`，`trayicon.rs` `pub(crate) use tray_icon_ohos as tray_icon;`；根 `Cargo.toml` 不加 patch、桌面版本不变。实现任务必须跑 `cargo tree --target aarch64-unknown-linux-ohos` 与 host `cargo check` 验证。
- **[p1 依赖未同步到 `deps-tauri3`]**（p1 仍在进行） → p2 实现/OHOS 验证前必须确认 p1 已完成 `deps-tauri3/{muda,tray-icon}` 同步且 `set_ohos_app -> Result<()>`/`statusbar_client` 签名如设计；若签名漂移，返回 PM。
- **[p1 check 项点击交付 MenuEvent]** → p1 `toggle_check_item` 翻转共享状态并发送 `MenuEvent`，`emit_menu_click` 仅对非 check 项补发；OHOS check 项点击与普通项一样经 `ItemClick` 触发 `handle_ohos_menu_event`/`use_muda_event_handler`，应用如需状态应查询 `CheckMenuItem::is_checked()` 或自行维护；文档注明，不在 p2 额外转换。
- **[托盘菜单点击经 `use_muda_event_handler`]** → 与桌面 OnceCell 首个 handler 生效行为一致；`use_tray_menu_event_handler` 在 OHOS 保留签名但实际不触发（与桌面现状一致）。
- **[事件 id 归一化 `"main"`]** → `init_tray_icon` OHOS 使用 `.with_id("main")` 保证 `tray.id()` 与 hooks 重建事件 id 一致；legacy `add` 路径无 tray id（legacy 事件无 id 字段）。
- **[`trayicon.rs` 生产段含内部 `#[cfg(test)]`]**（`ohos_model` 内嵌测试模块） → 源断言统一以 `"\n#[cfg(test)]\nmod tests {"` 切分生产段，避免误截断；切分后的切片仍含 `ohos_model` 内嵌测试（含 `.unwrap()`），函数级“无 `.unwrap()`/`.expect(`”断言必须限定到函数区域；`menubar.rs`/`hooks.rs`/`default_icon.rs` 不得在顶层测试模块前新增独立 `#[cfg(test)]`。
- **[`MenubarMenu` 公开 trait 暴露 `futures::future::BoxFuture`]**（`futures` 仅 OHOS target 依赖、未由 crate 重导出） → trait 为 `pub`（受 `pub fn set_menubar<M: MenubarMenu>` 约束），文档注明返回类型等价于 `Pin<Box<dyn Future<Output = Result<(), MenuError>> + Send + 'static>>`。
- **[roadmap 澄清决策 #3 提及 `[patch.crates-io]`]** → 与 PM 决策 1 及本设计 D2 冲突；设计按 PM 执行（根 `Cargo.toml` 无 patch），建议 PM 更新 roadmap 措辞。
- **[`launch_ohos.rs` 测试 host 不编译]** → 启动顺序源断言放 `menubar.rs::tests`。
- **[`readme.md` 作为 crate doc 参与 doctest]** → OHOS 章节不使用 `rust` 代码块。
- **[`init_menu_bar` 在主线程]** → 仅做 `muda::Menu` 的同步校验/编码与 worker 派发，不 `block_on` bridge；legacy 兼容路径的 `block_on` 只发生在 p1 worker 线程。
- **[check 项/托盘无坐标]** → 归一化字段（position `(0.0,0.0)`、rect default、state Up）文档写明；用户不可依赖真实坐标。

## Handoff（跨 phase 协调）

- **p2 → p3（必须由 PM 协调，p2 不改 p3 文件）**：
  1. `packages/desktop/src/ipc.rs:40`：`OhosTrayIconEvent(crate::trayicon::TrayIconEvent)` → `OhosTrayIconEvent(crate::trayicon::legacy::TrayIconEvent)`。
  2. `packages/desktop/src/app.rs:217`：`handle_ohos_tray_icon_event(&mut self, event: crate::trayicon::TrayIconEvent)` → `crate::trayicon::legacy::TrayIconEvent`。
  3. `app.rs:218`：`crate::trayicon::TrayIconEvent::Unknown(click_type)` → `crate::trayicon::legacy::TrayIconEvent::Unknown(click_type)`。
  4. `app.rs:221-222`：`crate::trayicon::TrayClickAction::ShowAll` → `crate::trayicon::legacy::TrayClickAction::ShowAll`；`crate::trayicon::builtin_tray_click_action(...)` → `crate::trayicon::legacy::builtin_tray_click_action(...)`（`app.rs:234` `handle_ohos_tray_menu_event` 的 `TrayMenuEvent` 仍在顶层兼容重导出中，无需改动）。
  5. `ohos_boot.rs`：`menu_event_sender_init_error`、`statusbar_subscribe_error`、`menu_bar_spawn_error` 在 OHOS 生产路径不再使用，由 p3 清理（同步删除/调整其 host 单测）。
  6. OHOS `app.rs` 不得调用 `muda::MenuEvent::set_event_handler`/`tray_icon::TrayIconEvent::set_event_handler`（会截走 p2 事件线程的 receiver 通道）。
  7. p2 保留 `launch_ohos.rs` 中 p3 源断言依赖的所有文本与 `pub(crate) fn ohos_app()`、`AppControlBridgePlugin` 注册、`*control_flow = app.control_flow`。
- **p2 → p5**：根 `Cargo.toml` 无 patch；`packages/desktop/Cargo.toml` OHOS path 依赖布局 `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }`、`tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`（改名原因见 D1）；companion 仓 `ljy9812/dioxus-ohos-deps` 根目录需含 `muda/`、`tray-icon/`，CI 缺失检查已更新。
- **p1 → p2 前提**：`deps-tauri3/{muda,tray-icon}` 已同步 p1 最终版本（`set_ohos_app -> Result<()>`、`statusbar_client()`、`TrayIconBuilder::with_id`、`MenuEvent::receiver`、`TrayIconEvent::receiver`、`Error::Ohos`）。

## Open Questions

无影响设计/规格/任务拆分的未决问题；跨 phase 协调项已列在 Handoff 与 Risks，需 PM 在实现/验证前确认。

## Test Design

### 测试策略

- **Host 单测（Windows，`cargo test -p dioxus-desktop --lib`）**：新增/更新的纯函数测试（`menu_model`、`trayicon::ohos_model`）+ 源断言测试（`include_str!` 读取生产段，固定结构/签名/cfg 不变量）。源断言切分规则：`menubar.rs`/`hooks.rs`/`default_icon.rs` 用 `split("#[cfg(test)]").next()`（生产段不得提前出现 `#[cfg(test)]`）；`trayicon.rs` 用 `split("\n#[cfg(test)]\nmod tests {").next()`（因 `ohos_model` 内含测试模块）。
- **编译/解析门控**：host `cargo check -p dioxus-desktop`、`cargo clippy -p dioxus-desktop --all-targets -- -D warnings`；OHOS（先 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 并设 `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`）`cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example custom_menu --example multiwindow_with_tray_icon`；`cargo tree -p dioxus-desktop --target aarch64-unknown-linux-ohos -e normal` 与 `cargo tree -p example-ohos-runner --features mobile --target aarch64-unknown-linux-ohos -e features`（无 `autotest`）。
- **覆盖率**：host 可插桩增量行 ≥80%（基线 `0ad02b914`）。
- **autotest 门控**：`simulate_menu_click`/`query_menu_items`/`query_statusbar_items` 保持 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`，生产路径不引用 `simulate_click_error`；release 钩子扫描（`scripts/ohos/scan-release-hooks.ps1`）不命中。

### Spec → Test 映射表

| Spec Scenario | Test（文件::函数） | 具体期望值（含来源） |
|---|---|---|
| OHOS 公开重导出 muda 且菜单类型与桌面一致 | `packages/desktop/src/menubar.rs::ut_ohos_menu_types_align_source` + OHOS 编译门控 | `lib.rs` 含 `#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]` + `pub use muda;` 与 `#[cfg(target_env = "ohos")] pub use muda_ohos as muda;`；`menubar.rs` 含 `pub type DioxusMenu = muda::Menu;`、`pub type DioxusMenuIcon = muda::Icon;` 及两条 `const _: Option<fn(muda::Menu) -> DioxusMenu>` 断言；OHOS check 通过（D1/D3） |
| legacy 菜单模型降为内部兼容层 | `menubar.rs::ut_ohos_menu_types_align_source` | `lib.rs` 含 `mod menu_model;` 且不含 `pub mod menu_model;`；`menubar.rs` 无 `pub type DioxusMenu = crate::menu_model::Menu;`；保留 `pub use crate::menu_model::{` 兼容重导出（D1/D3） |
| 默认菜单栏返回 muda::Menu 且 debug 含开发菜单项 | `menubar.rs::ut_ohos_default_menu_bar_source` | OHOS `default_menu_bar` 区域含 `muda::Menu::new()`、`"Window"`、`"Edit"`、`PredefinedMenuItem::fullscreen`、`PredefinedMenuItem::quit`、`"dioxus-toggle-dev-tools"`、`"dioxus-float-top"`、`tracing::warn!`，不含 `crate::menu_model::default_menu` 与 `.unwrap()`（D3） |
| 兼容层类型保留供移动端运行器使用 | `menubar.rs::ut_ohos_menubar_menu_trait_source` + `trayicon.rs::ut_ohos_tray_exports_source` | `menubar` OHOS `pub use crate::menu_model::{...}` 含 `Menu`/`MenuEvent`/`MenuItemData`/`PredefinedType` 等；`trayicon` 顶层 OHOS 重导出含 `TrayItem`/`TrayIconImage`/`TrayQuickOperation`/`TrayError`/`TrayMenuEvent`/`TrayMenuItem`/`TrayMenuItemOptions`/`TraySubMenuItem`/`TrayMenuAction`/`TrayAddPayload`/`TrayUpdateIconPayload`/`TrayClickAction`/`builtin_tray_click_action`（D3/D7） |
| init_menu_bar 成功刷新菜单并更新快照 | `menubar.rs::ut_init_menu_bar_result_and_propagation_source` + OHOS 示例编译门控 | OHOS `init_menu_bar` 区域含 `window_key_for`、`menu_bar_window_error`、`refresh_menubar`、`map_err`、`SNAPSHOT`；`webview.rs:689` 前缀 `failed to initialize the menu bar: {err}` 保持（D4） |
| init_menu_bar 失败返回错误字符串 | `menubar.rs::ut_init_menu_bar_result_and_propagation_source` | OHOS 函数签名 `pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>`；window key/refresh/快照错误均 `.map_err(crate::ohos_boot::menu_bar_window_error)`（D4） |
| init_menu_bar 不派生初始化线程且不使用 spawn 错误消息 | `menubar.rs::ut_init_menu_bar_result_and_propagation_source` | OHOS 区域不含 `spawn`、`dioxus-menu-init`、`menu_bar_spawn_error`、`non-blocking`、`cannot propagate`（D4） |
| muda::Menu 走 refresh_menubar 与 popup 路径 | `menubar.rs::ut_ohos_menubar_menu_trait_source` | `impl MenubarMenu for muda::Menu` 区域含 `refresh_menubar(window_key)`、`popup(Some(x), Some(y), window_key)`、`snapshot_muda_menu`（D5） |
| legacy Menu 走共享菜单 bridge client | `menubar.rs::ut_ohos_menubar_menu_trait_source` + `menubar.rs::ut_ohos_single_client_source` | `impl MenubarMenu for Menu` 区域含 `to_plugin_menu_item`、`dispatch_menu_result`、`MenuSetMenubarRequest`、`MenuPopupRequest`；`dispatch_menu_result` 含 `dispatch_menu_bridge_call`、`muda::menu_client()`、`futures_channel::oneshot`（D5） |
| set_menubar 成功后更新窗口快照 | `menubar.rs::ut_ohos_menubar_menu_trait_source` | `set_menubar<M: MenubarMenu + ?Sized>(menu: &M, window: &Window)` 区域含 `ohos_set_menubar(&key).await`、`ohos_snapshot()?`、`SNAPSHOT` 写入（D5） |
| popup_menu 拒绝非有限坐标 | `menu_model.rs::ut_validate_popup_position_rejects_non_finite` + `menubar.rs::ut_ohos_menubar_menu_trait_source` | `validate_popup_position(f64::NAN, 0.0)`、`(0.0, f64::INFINITY)`、`(f64::NEG_INFINITY, 0.0)` 均 `Err(MenuError::InvalidPosition)`，`(0.0, 10.0)` 为 `Ok(())`；`popup_menu` 区域先调用 `validate_popup_position(x, y)?`（D5/D10） |
| popup_commands 与 popup_menubar 保留校验与 bridge 派发 | `menubar.rs::ut_ohos_menubar_menu_trait_source` | `popup_commands` 区域含 `validate_command_popup`、`dispatch_menu_result`、`popup_commands(request)`；`popup_menubar` 区域含 `validate_menubar_popup`、`dispatch_menu_result`、`popup_menubar(request)`（D5） |
| set_menubar_visible、menubar_visible 与 execute_predefined 使用共享 client | `menubar.rs::ut_ohos_single_client_source` | 生产段含 `muda::set_menubar_visible(visible, &key)`、`muda::menu_client()`、`is_menubar_visible`、`execute_predefined`、`dispatch_menu_result`；不含 `MenuClient::new`、`register_menu_event_sender`、`MENU_CLICK_SENDER`、`MenuWriteCoordinator`、`reset_session`（D5） |
| 菜单点击经单一事件线程派发 | `menubar.rs::ut_ohos_menu_event_routing_source` | `init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>`；含 `EVENT_PROXY.replace(proxy)`、`"dioxus-menu-events"`、`muda::MenuEvent::receiver()`、`menu_event_from_click`、`UserWindowEvent::OhosMenuEvent`、`EVENT_THREAD_STARTED`；不含 `MenuEvent::set_event_handler`（D6） |
| 菜单打开事件映射为 WillOpen | `menubar.rs::ut_ohos_menu_event_routing_source` + `menubar.rs::ut_menu_sender_error_strings_and_event_conversion` | 生产段含 `muda::set_menu_open_handler(Some(` 与 `menu_event_from_open(event.window_id)`；`menu_event_from_open("main")` == `MenuEvent::WillOpen { window_id: "main" }`（D6） |
| OHOS use_muda_event_handler 接收菜单点击 | `hooks.rs::ut_ohos_hooks_signatures_source` | `use_muda_event_handler` cfg 含 `target_env = "ohos"`；签名 `&muda::MenuEvent`；OHOS 分支含 `OhosMenuEvent(crate::menubar::MenuEvent::ItemClick` 与 `crate::menu_model::muda_menu_event_from_id(menu_id.clone())`；桌面分支保留 `MudaMenuEvent`（D11） |
| OHOS use_tray_menu_event_handler 保留桌面同名签名 | `hooks.rs::ut_ohos_hooks_signatures_source` | 全文件 `pub fn use_tray_menu_event_handler` 计数为 1；签名 `&tray_icon::menu::MenuEvent`；OHOS 分支含 `OhosTrayMenuEvent`、`TrayMenuEvent { menu_code }`、`muda_menu_event_from_id`（D11） |
| 不创建第二套菜单 client | `menubar.rs::ut_ohos_single_client_source` + `menubar.rs::ut_ohos_launch_route_a_init_order_source` | `menubar.rs` 生产段无 `MenuClient::new`；`launch_ohos.rs` 无 `MenuClient::new` 且调用 `muda::set_ohos_app(ohos_app.clone())`（D5/D6/D13） |
| simulate_menu_click 与 query_menu_items 在 autotest 下工作 | `menubar.rs::ut_autotest_menu_hooks_gated_source` + `menubar.rs::ut_menu_sender_error_strings_and_event_conversion` | 两函数前均为 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`；`simulate_menu_click` 区域含 `simulate_click_error(false, false)`、`simulate_click_error(true, true)`、`EVENT_PROXY.get_cloned()`、`menu_event_from_click(item_id.to_owned(), Some(window_key))`；`query_menu_items` 区域含 `muda::menu_client()`、`WINDOW_REGISTRY`、`SNAPSHOT`（D6） |
| release 构建不包含 autotest 钩子字符串 | `menubar.rs::ut_autotest_menu_hooks_gated_source` + `trayicon.rs::ut_autotest_tray_hooks_gated_source` + 门控 `cargo tree ... -e features` | 生产段 `simulate_click_error` 仅出现在 `simulate_menu_click` 函数体内；`DIOXUS_AUTOTEST` 不出现；feature 树不含 `autotest`（D6/D9） |
| trayicon 重导出 tray-icon 类型与 menu/dpi 子模块 | `trayicon.rs::ut_ohos_tray_types_align_source` | 生产段含无条件 `pub use tray_icon::*;`（无 `target_env = "ohos"` 前缀排除），顶层 `TrayIconEvent` 即 `tray_icon::TrayIconEvent`（无 `ohos_model` 的 `TrayIconEvent` 顶层重导出）（D7） |
| DioxusTrayMenu/DioxusTrayIcon/DioxusTray 与桌面同类型 | `trayicon.rs::ut_ohos_tray_types_align_source` | 生产段含 `pub type DioxusTrayMenu = tray_icon::menu::Menu;`、`pub type DioxusTrayIcon = tray_icon::Icon;`、`pub type DioxusTray = tray_icon::TrayIcon;`，且不含 `= ();`（D7） |
| legacy 托盘类型保留在 trayicon::legacy 与兼容导出 | `trayicon.rs::ut_ohos_tray_exports_source` | `pub mod legacy { pub use super::ohos_model::{` 含 `TrayIconEvent` 及全部 legacy 名；顶层 `#[cfg(target_env = "ohos")] pub use ohos_model::{` 不含 `TrayIconEvent` 且含其余 13 项（D7） |
| init_tray_icon 使用传入菜单与图标构建托盘 | `trayicon.rs::ut_ohos_init_tray_icon_uses_params_source` | OHOS 函数签名 `pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray>`；区域含 `TrayIconBuilder::new()`、`.with_id("main")`、`.with_menu(Box::new(menu))`、`.with_menu_on_left_click(false)`、`.with_icon(icon)`、`provide_context(tray.clone())`；不含 `let _ = (menu, icon);`（D8） |
| init_tray_icon 缺省图标回退默认图标 | `trayicon.rs::ut_ohos_init_tray_icon_uses_params_source` + `default_icon.rs::ut_ohos_icon_impls_source` | 区域含 `icon.map(Ok).unwrap_or_else(crate::default_icon)`；`default_icon.rs` 对 `DioxusTrayIcon` 实现 `DioxusIconTrait`（D8/D12） |
| init_tray_icon 构建失败返回 None 并记录错误 | `trayicon.rs::ut_ohos_init_tray_icon_uses_params_source` | 区域含 `match builder.build()`、`tracing::error!("failed to build the OHOS tray icon: {err}")`、`None`，无 `expect(`（D8） |
| default_tray_icon 返回含 Quit 的菜单 | `trayicon.rs::ut_ohos_default_and_use_tray_icon_source` | OHOS 分支含 `tray_icon::menu::Menu::new()`、`PredefinedMenuItem::quit(None)`、`tracing::warn!`；OHOS 分支无 `.unwrap()`（D8） |
| use_tray_icon 读取上下文中的托盘句柄 | `trayicon.rs::ut_ohos_default_and_use_tray_icon_source` | 生产段含 `pub fn use_tray_icon() -> Option<tray_icon::TrayIcon>` 与 `use_hook(try_consume_context)`，其前无桌面 cfg 属性（D8） |
| 托盘点击经单一事件线程派发 | `trayicon.rs::ut_ohos_tray_event_routing_source` | `init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>`；含 `EVENT_PROXY.replace(proxy)`、`"dioxus-tray-events"`、`tray_icon::TrayIconEvent::receiver()`、`tray_icon_event_from_tray_event`、`UserWindowEvent::OhosTrayIconEvent`、`EVENT_THREAD_STARTED`、`statusbar_thread_spawn_error`；不含 `StatusBarClient::new`、`subscribe_events`、`reset_state`、`SHUTDOWN`、`dioxus-statusbar-events`（D9） |
| 托盘点击按钮归一化字段 | `trayicon.rs::ut_tray_icon_event_from_tray_event_maps_buttons` + `trayicon.rs::ut_ohos_tray_icon_event_from_legacy_click_fields` | `Click{button: Right}`→`Some(RightClick)`、`Left`→`Some(LeftClick)`、`Middle`→`Some(Unknown("middleClick"))`、`Enter{..}`→`None`；`RightClick`→`Click{id: TrayIconId::new("main"), position: (0.0,0.0), rect: Rect::default(), button: Right, button_state: Up}`，`LeftClick`/`Unknown(_)`→`Left`（D9） |
| OHOS use_tray_icon_event_handler 接收 tray-icon 事件 | `hooks.rs::ut_ohos_hooks_signatures_source` + `trayicon.rs::ut_ohos_tray_exports_source` | 全文件 `pub fn use_tray_icon_event_handler` 计数为 1；签名 `&tray_icon::TrayIconEvent`；OHOS 分支含 `OhosTrayIconEvent` 与 `crate::trayicon::ohos_tray_icon_event_from_legacy`；桌面分支保留 `TrayIconEvent(event)`；`trayicon.rs` 顶层含 `#[cfg(target_env = "ohos")] pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;`（D7/D11） |
| OHOS use_tray_menu_event_handler 保留桌面同名签名 | `hooks.rs::ut_ohos_hooks_signatures_source` | 同菜单规格行；另断言 `pub fn use_menu_event_handler`、`pub fn use_deep_link_event_handler` 保留（D11） |
| legacy 操作复用共享 statusbar client | `trayicon.rs::ut_ohos_tray_legacy_client_source` | `add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined` 区域均含 `tray_icon::statusbar_client()` 与 `map_tray_error`；生产段无 `static CLIENT: RefreshableSlot<Arc<StatusBarClient>>`；含 `fn map_tray_error(err: tray_icon::Error) -> TrayError`（D9） |
| tray-icon OHOS 错误映射为 TrayError | `trayicon.rs::ut_tray_error_from_kind_maps_variants` | `NotSupported("x")`→`TrayError::Unsupported("x")`；`InvalidIcon("x")`/`InvalidArgument("x")`→`InvalidInput("x")`；`BridgeUnavailable("x")`→`TrayError::BridgeUnavailable`；`BridgeCallFailed("x")`/`ChannelClosed("x")`→`TrayError::Plugin("x")`（D9） |
| query_statusbar_items 保持 autotest 门控 | `trayicon.rs::ut_autotest_tray_hooks_gated_source` | `query_statusbar_items` 前为 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`；函数体含 `tray_icon::statusbar_client()` 与 `ITEM`；生产段无 `simulate_click_error`、无 `DIOXUS_AUTOTEST`（D9） |
| OHOS 托盘图标与菜单图标实现 DioxusIconTrait | `default_icon.rs::ut_ohos_icon_impls_source` | 生产段含 `#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]` 修饰的 `impl DioxusIconTrait for DioxusTrayIcon` 与 `#[cfg(not(any(target_os = "ios", target_os = "android")))]` 修饰的 `impl DioxusIconTrait for DioxusMenuIcon`；生产段不含 `target_env = "ohos"`（D12） |
| 图标缩放与零尺寸拒绝保持 | `default_icon.rs::ut_resize_rgba_image_scales_to_requested_size` + `default_icon.rs::ut_resize_rgba_image_rejects_zero_dimension` | 4×4 红色图缩放 2×2 得 8 个红色字节；零宽/零高返回 Err（既有测试保持） |
| readme 与模块文档描述 OHOS 菜单托盘语义 | `trayicon.rs::ut_readme_documents_ohos_semantics_source` + `menubar.rs::ut_ohos_menu_snapshot_docs_source` | `readme.md` 含 `dioxus_desktop::muda`、`dioxus_desktop::trayicon`、`snapshot`、`white`、`black`、`256`、`API 14`、`PC/2in1`、`dioxus::mobile::menubar`、`dioxus::mobile::trayicon`，其 OHOS 章节切片不含 `"```rust\n"`（既有桌面 `rust, ignore` 块保留）；`menubar.rs` 文档含 `snapshot`、`set_menubar` 重应用说明、`dioxus_desktop::muda`、`dioxus::mobile::menubar`、check 项点击发 `MenuEvent` 说明（D16） |
| OHOS target 依赖同仓 muda 与 tray-icon 路径 | `menubar.rs::ut_cargo_manifest_shape_source` + `cargo tree -p dioxus-desktop --target aarch64-unknown-linux-ohos -e normal` | `packages/desktop/Cargo.toml` 的 `cfg(target_env = "ohos")` 段含 `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }` 与 `tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`；cargo tree 出现 `muda v0.19.1`、`tray-icon v0.24.0` 路径依赖（D2） |
| 桌面依赖与根清单保持不变 | `menubar.rs::ut_cargo_manifest_shape_source` | 根 `Cargo.toml` 不含 `[patch.crates-io]`，含 `muda = "0.17.0"` 与 `tray-icon = "0.21.0"`；desktop target 段保留 `muda = { workspace = true }`、`tray-icon = { workspace = true }`（D2） |
| libc 与 webbrowser 按平台 cfg 门控且移除未使用 crossbeam-channel | `trayicon.rs::ut_cargo_manifest_hygiene_source` | `libc = "0.2.174"` 仅在 `[target.'cfg(target_os = "android")'.dependencies]`；`webbrowser = { workspace = true }` 仅在 `[target.'cfg(not(target_env = "ohos"))'.dependencies]`；OHOS target 段不含 `crossbeam-channel`（D2） |
| custom_menu 示例 OHOS 编译且使用桌面同名 API | `menubar.rs::ut_examples_use_desktop_api_source` + OHOS 编译门控 | 示例含 `use dioxus::mobile as platform;`、`use dioxus::desktop as platform;`、`platform::muda::*`、`platform::use_muda_event_handler`、`platform::Config::new().with_menu(menu)`、`dioxus::LaunchBuilder::mobile().with_cfg(config)`；不含 `dioxus::mobile::menubar`；OHOS `cargo check ... --example custom_menu --example multiwindow_with_tray_icon` 通过（D14） |
| multiwindow_with_tray_icon 示例 OHOS 编译且使用桌面同名 API | `menubar.rs::ut_examples_use_desktop_api_source` + OHOS 编译门控 | 示例含 `platform::trayicon::{default_tray_icon, init_tray_icon}`、`platform::use_tray_icon_event_handler`、`platform::trayicon::TrayIconEvent::Click`、`platform::window()`、`with_ohos_window_label`、`dioxus::LaunchBuilder::mobile()`；不含 `TrayItem`、`TrayIconImage`、`TrayQuickOperation`、`trayicon::add(`（D14） |
| launch_ohos 先绑定共享 app 再初始化菜单与托盘 | `menubar.rs::ut_ohos_launch_route_a_init_order_source` | `launch_ohos.rs` 生产段索引顺序：`install_ohos_ffi_invoker` < `muda::set_ohos_app(ohos_app.clone())` < `tray_icon::set_ohos_app(ohos_app.clone())` < `crate::menubar::init(proxy.clone())?` < `crate::trayicon::init(proxy)?` < `crate::notification::init(&ohos_app)?`；含 `menu_client_init_error`、`statusbar_client_init_error`（D13） |
| launch_ohos 保留 AppControlBridgePlugin 与 ohos_app() | `menubar.rs::ut_ohos_launch_route_a_init_order_source` | 生产段含 `AppControlBridgePlugin` 注册与 `pub(crate) fn ohos_app()`（D13） |
| 启动路径不重复注册 plugin 且不创建第二套 client | `menubar.rs::ut_ohos_launch_route_a_init_order_source` + `menubar.rs::ut_ohos_single_client_source` + `trayicon.rs::ut_ohos_tray_legacy_client_source` | `launch_ohos.rs` 不含 `MenuClient::new`、`StatusBarClient::new`、`crate::menubar::init(&ohos_app`、`crate::trayicon::init(&ohos_app`；`MenuBridgePlugin`/`StatusBarBridgePlugin` 各注册一次（`ensure_bridge_plugin!` 计数 1）（D13） |
| ohos-host 工作流检查 muda 与 tray-icon 清单 | `menubar.rs::ut_ci_companion_missing_checks_source` | `.github/workflows/ohos-host.yml` 中 `muda/Cargo.toml` 计数 == 1、`tray-icon/Cargo.toml` 计数 == 1；文件含 `OHOS_DEPS_REPO`、`OHOS_DEPS_REF`、`OHOS_DEPS_ARCHIVE_URL`（D15） |
| ohos-release 工作流检查 muda 与 tray-icon 清单 | `menubar.rs::ut_ci_companion_missing_checks_source` | `.github/workflows/ohos-release.yml` 中 `muda/Cargo.toml` 计数 == 2、`tray-icon/Cargo.toml` 计数 == 2（bash + pwsh）；无新增 env 变量名（D15） |

### 测试基础设施

- Host 测试直接运行 `cargo test -p dioxus-desktop --lib`（Windows PowerShell；同一时刻只跑一条 cargo 命令）。源断言测试用 `include_str!` 读取同目录生产文件或相对路径 `../Cargo.toml`、`../../../Cargo.toml`、`../../../examples/08-apis/*.rs`、`../../../.github/workflows/ohos-*.yml`、`readme.md`。
- OHOS 编译门控前加载 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 并设置 `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；验证命令：`cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example custom_menu --example multiwindow_with_tray_icon`。
- 依赖解析检查：`cargo tree -p dioxus-desktop --target aarch64-unknown-linux-ohos -e normal`（path muda/tray-icon）与 `cargo tree -p example-ohos-runner --features mobile --target aarch64-unknown-linux-ohos -e features`（无 `autotest`）。
- 覆盖率基线 `0ad02b914`，host 可插桩增量行 ≥80%；OHOS-only 代码通过 OHOS 编译门控与源断言覆盖，不计入 host 行覆盖。
- autotest 钩子（`simulate_menu_click`、`query_menu_items`、`query_statusbar_items`）仅在 `--features mobile,autotest` 构建时参与产物，release 扫描 `scripts/ohos/scan-release-hooks.ps1` 不命中。

## Task Signals

tags: [ohos, async]

routed_skills: [rust-ohos, rust-async]
