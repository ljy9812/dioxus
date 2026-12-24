# ohos-adaptation-fixes-r6-p2 — dioxus-desktop Route A 接入 + 示例 + 依赖/CI

## Why

r6 Route A 的主线是让 `dioxus-desktop` 在 OHOS 上直接消费 p1 改写后的 `muda` 0.19.1 / `tray-icon` 0.24.0 OHOS fork（结构化 `plugin-menu`/`plugin-statusbar` API），从而让应用与示例使用与桌面同名的菜单/托盘 API，而不是 OHOS 专属的 legacy `menu_model`/`ohos_model` 适配层。

p1 完成后，fork 公开了 `muda::{set_ohos_app, menu_client, set_menu_open_handler, MenuOpenEvent, send_menu_event, dispatch_menu_bridge_call, set_menubar_visible, set_on_menu_change, last_bridge_error, register_check_items, toggle_check_item, Menu::popup, Menu::refresh_menubar, Menu::to_menu_items, Menu::to_ohos_items, ContextMenu::ohos_menu_items, OhosError, ...}` 与 `tray_icon::{set_ohos_app, statusbar_client, last_bridge_error, TrayIconBuilder, TrayIcon, TrayIconEvent, MouseButton, MouseButtonState, Rect, Icon, BadIcon, QuickOperationConfig, TrayOhosError, menu, dpi}`。但 `packages/desktop` 目前仍处于 legacy 状态：

- `lib.rs` 仅在非 OHOS 重导出 `pub use muda`，OHOS 上 `dioxus_desktop::muda::*` 不可解析。
- `menubar.rs`：`DioxusMenu` 在 OHOS 是 legacy `menu_model::Menu`（桌面是 `muda::Menu`），`DioxusMenuIcon = ()`；`init_menu_bar` 在 OHOS 派生线程 `block_on(set_menubar_key)` 且失败只 `tracing::error!` 不传播；`set_menubar`/`popup_menu`/`set_menubar_visible` 走 `MenuClient::new` 自建的第二套 client 路径（与 p1 `muda::set_ohos_app` 冲突，形成双 client）。
- `trayicon.rs`：OHOS 上 `DioxusTrayMenu/DioxusTrayIcon/DioxusTray = ()` 占位，`init_tray_icon` 忽略参数（`let _ = (menu, icon);`），`default_tray_icon`/`use_tray_icon` 仅桌面编译；OHOS 专属 `ohos_model` 状态栏 API 公开导出并与 tray-icon 重导出类型命名冲突。
- `hooks.rs`：桌面 hooks `use_muda_event_handler`/`use_tray_icon_event_handler`/`use_tray_menu_event_handler` 在 OHOS 不编译，只有 legacy `use_menu_event_handler`。
- `default_icon.rs`：OHOS 上 `DioxusTrayIcon`/`DioxusMenuIcon` 无 `DioxusIconTrait` 实现。
- `launch_ohos.rs`：`menubar::init`/`trayicon::init` 自建 `MenuClient`/`StatusBarClient`，未调用 p1 的 `muda::set_ohos_app`/`tray_icon::set_ohos_app`。
- `packages/desktop/Cargo.toml`：OHOS target 无 `muda`/`tray-icon` 依赖，反而带未使用的 `libc`/`webbrowser`（OHOS 上应 cfg 门控掉）。
- `examples/08-apis/custom_menu.rs`、`multiwindow_with_tray_icon.rs` 使用 OHOS 专属 legacy API 分支，而非桌面同名 API。
- CI companion 物化缺失检查清单未包含 `muda/Cargo.toml`、`tray-icon/Cargo.toml`。

p2 负责把 `packages/desktop` 的菜单/托盘/hooks/默认图标/启动接入切到 Route A（消费 p1 契约，不修改 fork 源码），保留 `dioxus::mobile::menubar`/`trayicon` 兼容层与 runner/autotest 所需能力，并完成示例、Cargo、CI 与文档。

## What Changes

- **`packages/desktop/src/lib.rs`**：OHOS 上开放 `pub use muda`（与 `tao`/`wry` 重导出风格一致，`cfg(not(any(ios, android)))`）；`menubar`/`trayicon` 在 OHOS 继续公开；`menu_model` 保持私有内部适配/测试模块（`#[cfg(any(ohos, test))]`），不公开导出；`hooks::*` 统一重导出。
- **`packages/desktop/src/menubar.rs`**：
  - OHOS `DioxusMenu = muda::Menu`、`DioxusMenuIcon = muda::Icon`（与桌面一致）；`DioxusMenu = ()` 仅保留 ios/android。
  - `default_menu_bar()` 在 OHOS 构造 `muda::Menu`（默认菜单项 Window/Edit/Help 等用 `muda::{Menu, MenuItem, PredefinedMenuItem, Submenu}` 构建，debug 下含 `dioxus-toggle-dev-tools`/`dioxus-float-top`），不再返回 legacy `menu_model::Menu`。
  - `init_menu_bar(&DioxusMenu, &Window) -> Result<(), String>` 在 OHOS 解析 window key 后同步调用 `muda::Menu::refresh_menubar(&key)`，把校验/派发错误映射为 `String` 返回调用方（与桌面签名一致），不再派生线程、不再只 log；异步 bridge 结果通过 `muda::last_bridge_error()` 可观测。
  - 新增通用 `MenubarMenu` trait（OHOS）及 `set_menubar<M: MenubarMenu + ?Sized>(menu: &M, window: &Window)`、`popup_menu<M: MenubarMenu + ?Sized>(menu: &M, window: &Window, x: f64, y: f64)`，同时支持 `muda::Menu`（走 p1 `refresh_menubar`/`popup`）与 legacy `menu_model::Menu`（走 `muda::dispatch_menu_bridge_call` + `muda::menu_client()`），保留 `popup_commands`/`popup_menubar`/`set_menubar_visible`/`menubar_visible`/`execute_predefined` 兼容入口；文档注明快照语义（修改后需重新 `set_menubar`/`popup_menu`）。
  - OHOS 菜单点击/打开事件经单一线程读取 `muda::MenuEvent::receiver()`（p1 全局通道），通过 `EVENT_PROXY` 槽发送 `UserWindowEvent::OhosMenuEvent(crate::menubar::MenuEvent::ItemClick { menu_id, window_id })`；打开事件经 `muda::set_menu_open_handler` 发送 `WillOpen { window_id }`。`crate::menubar::MenuEvent` 保留为 OHOS 事件类型（`ItemClick`/`WillOpen`，供 p3 `app.rs`/`ipc.rs` 使用），不再依赖 `MenuClient::new` 自建 client。
  - `simulate_menu_click`/`query_menu_items` 保持 `#[cfg(all(feature = "autotest", target_env = "ohos"))]`，改用 `WINDOW_REGISTRY` + `EVENT_PROXY` 派发事件与 `muda::Menu::to_menu_items()` 查询快照；`query_menu_items` 仍从 legacy `SNAPSHOT`（由 `set_menubar` 成功后更新）返回 `Vec<MenuItemData>`，无 `simulate_click_error`/release 钩子扫描命中。
- **`packages/desktop/src/trayicon.rs`**：
  - 移除 OHOS `DioxusTrayMenu/DioxusTrayIcon/DioxusTray = ()` 占位；OHOS 定义 `DioxusTrayMenu = tray_icon::menu::Menu`、`DioxusTrayIcon = tray_icon::Icon`、`DioxusTray = tray_icon::TrayIcon`（与桌面同名同类型）。
  - `init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray>`（OHOS；桌面保持 `-> DioxusTray`）：使用传入的 `menu`/`icon` 通过 `tray_icon::TrayIconBuilder::new().with_menu(Box::new(menu)).with_icon(...)` 构建；`build()` 失败记录 `tracing::error!` 并返回 `None`（不 panic）；成功后 `provide_context(tray)` 并返回 `Some(tray)`。
  - `default_tray_icon()` 在 OHOS 可用：构造默认 `tray_icon::menu::Menu`（含 Quit 预定义项）并返回；`use_tray_icon()` 在 OHOS 可用：`use_hook(|| try_consume_context::<tray_icon::TrayIcon>())`。
  - 顶层 `pub use tray_icon::{...}` 与 OHOS 事件/错误类型对齐：`trayicon` 模块公开 `tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent, TrayIconId, Icon, BadIcon, TrayOhosError, Error, ...}` 与 `menu`/`dpi` 子模块（桌面同名）；legacy `ohos_model` 类型（`TrayIconImage`, `TrayItem`, `TrayQuickOperation`, `TrayError`, `TrayMenuEvent`, `TrayIconEvent` legacy 等）保留为 `pub mod legacy` / 内部适配（`#[cfg(any(test, target_env = "ohos"))]`），仅 `TrayError`/`TrayItem`/`TrayIconImage`/`TrayQuickOperation`/`TrayMenuEvent`/`TrayMenuAction`/`TrayMenuItem`/`TrayMenuItemOptions`/`TraySubMenuItem` 等兼容名保留在 `trayicon::legacy` 并可按需重导出（不覆盖 tray-icon 同名类型）；legacy `TrayIconEvent` 移入 `trayicon::legacy::TrayIconEvent` 以避免与 `tray_icon::TrayIconEvent` 冲突。
  - legacy 状态栏操作（`add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined`）改用 `tray_icon::statusbar_client()`（无自建 `StatusBarClient`），错误分类保持 `TrayError` 映射；`query_statusbar_items` 保持 autotest 门控。
  - OHOS `init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>` 只设置 `EVENT_PROXY` 并启动单一线程读取 `tray_icon::TrayIconEvent::receiver()`，`Click { button, .. }` 转为 legacy `TrayIconEvent::{RightClick, LeftClick}` 发 `UserWindowEvent::OhosTrayIconEvent`；不再创建 `StatusBarClient`；`trayicon::init` 的调用方（`launch_ohos.rs`）改为 `set_ohos_app` 先行。
- **`packages/desktop/src/hooks.rs`**：OHOS 上提供桌面同名 hooks：
  - `use_muda_event_handler(&muda::MenuEvent)`：匹配 `OhosMenuEvent(MenuEvent::ItemClick { menu_id, .. })`，构造 `muda::MenuEvent { id: MenuId::new(menu_id) }` 回调；
  - `use_tray_icon_event_handler(&tray_icon::TrayIconEvent)`：匹配 `OhosTrayIconEvent(legacy)`，构造 `tray_icon::TrayIconEvent::Click { id: TrayIconId::new(...), position: PhysicalPosition::new(0.0, 0.0), rect: Rect::default(), button: Right/Left, button_state: MouseButtonState::Up }`；
  - `use_tray_menu_event_handler(&tray_icon::menu::MenuEvent)`：匹配 `OhosTrayMenuEvent(TrayMenuEvent { menu_code })`，构造 `tray_icon::menu::MenuEvent { id: MenuId::new(menu_code) }`；
  - legacy `use_menu_event_handler(&crate::menubar::MenuEvent)`、`use_deep_link_event_handler` 保留；`use_wry_event_handler`/`use_window`/`use_asset_handler`/`use_global_shortcut` 不变。
- **`packages/desktop/src/menu_model.rs`**：保留 legacy `Menu` 及其构建 API、`MenuError`、`MenuItemData`、`MenuWindowRegistry`、`window_key`、`classify_menu_error`、`to_plugin_menu_item`/`to_plugin_about_metadata`、`validate_command_popup`/`validate_menubar_popup`、`simulate_click_error`；新增 `legacy_menu_items_from_plugin(Vec<plugin MenuItemData>) -> Vec<MenuItemData>` 用于从 `muda::Menu::to_menu_items()` 生成快照；删除 `MenuWriteCoordinator`/`MenuWriteToken` 与无依据 `allow(dead_code)`；保持 `#[cfg(any(test, target_env = "ohos"))]` 内部模块。
- **`packages/desktop/src/default_icon.rs`**：为 OHOS 的 `DioxusTrayIcon = tray_icon::Icon` 与 `DioxusMenuIcon = muda::Icon` 实现 `DioxusIconTrait`（`from_rgba` + 现有 `load_image_from_memory`/`load_image_from_path`/`resize_rgba_image`），移除 OHOS 占位；窗口图标 `tao::window::Icon` 实现不变。
- **`packages/desktop/src/launch_ohos.rs`**：在 plugin 注册（含 `MenuBridgePlugin`/`StatusBarBridgePlugin`/`AppControlBridgePlugin`）与 `install_ohos_ffi_invoker` 之后、`menubar::init`/`trayicon::init`/`notification::init` 之前，调用 `muda::set_ohos_app(ohos_app.clone()).map_err(crate::ohos_boot::menu_client_init_error)?` 与 `tray_icon::set_ohos_app(ohos_app.clone()).map_err(crate::ohos_boot::statusbar_client_init_error)?`；随后 `let proxy = event_loop.create_proxy(); crate::menubar::init(proxy.clone())?; crate::trayicon::init(proxy)?; crate::notification::init(&ohos_app)?;`。`AppControlBridgePlugin` 注册与 `ohos_app()` 保持（p3 只读接口）；不重复注册 plugin、不创建第二套 client。
- **`packages/desktop/Cargo.toml`**：OHOS target 依赖新增改名键 `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }`、`tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`（Cargo 1.95 拒绝同名跨 target 异源：`Dependency 'muda' has different source paths depending on the build target`；`lib.rs` OHOS 段 `pub use muda_ohos as muda;`，`trayicon.rs` `pub(crate) use tray_icon_ohos as tray_icon;`）；桌面 target `muda`/`tray-icon` workspace 版本不变；`libc` 移入 android target 依赖、`webbrowser` 移入 `[target.'cfg(not(target_env = "ohos"))'.dependencies]`；移除 OHOS target 中未使用的 `crossbeam-channel`（若重写后无引用）；根 `Cargo.toml` 不新增 `[patch.crates-io]`（p1 已让 fork `tray-icon` 依赖同仓 path `../muda`）。
- **示例**：`examples/08-apis/custom_menu.rs`、`examples/08-apis/multiwindow_with_tray_icon.rs` 改为桌面同名 API（`use dioxus::desktop::muda::*`/`trayicon::{default_tray_icon, init_tray_icon}`、`Config::new().with_menu(...)`、`use_muda_event_handler`、`use_tray_icon_event_handler`），OHOS 仅保留平台别名 `use dioxus::mobile as platform` 与 `LaunchBuilder::mobile()` 最小启动 cfg。
- **CI**：`.github/workflows/ohos-host.yml`、`.github/workflows/ohos-release.yml`（bash + pwsh 两份清单）的 `ws/deps-tauri3` 缺失检查补充 `muda/Cargo.toml`、`tray-icon/Cargo.toml`；不新增 env 变量（复用既有 `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/`OHOS_DEPS_ARCHIVE_URL`）。
- **文档**：`packages/desktop/src/readme.md` 与模块注释更新 OHOS 菜单/托盘语义（快照语义、white/black 映射、不缩放降级、API14+ PC/2in1 平台边界、`dioxus::mobile::menubar`/`trayicon` 兼容层、`muda`/`tray-icon` Route A 入口）。
- **不修改**：`packages/desktop/src/{app.rs,window_ops.rs,desktop_context.rs,deep_link.rs,deep_link_model.rs,ohos_boot.rs,ipc.rs}`、`packages/desktop/src` 其余文件、`packages/dioxus/**`、`packages/cli/**`、`packages/cli-config/**`、`packages/asset-resolver/**`、`packages/manganis/**`、`packages/native/**`、`packages/subsecond/**`、`packages/devtools/**`、`examples/**` 其余文件、`examples/ohos/**`、`patches/**`、`deps-tauri3/{tao,wry,openharmony-ability}`、`deps-tauri3/{muda,tray-icon}`、notes 文档。

## Capabilities

### New Capabilities

- `ohos-desktop-menu`：`dioxus-desktop` OHOS 菜单 Route A 接入（`muda` 重导出、`DioxusMenu`/`DioxusMenuIcon` 对齐、`default_menu_bar`/`init_menu_bar` 错误传播、`MenubarMenu` 适配与 legacy 兼容层、菜单事件路由与 hooks、autotest 查询与 release 钩子门控）。
- `ohos-desktop-tray`：`dioxus-desktop` OHOS 托盘 Route A 接入（`trayicon` 重导出与 legacy 兼容层、`init_tray_icon`/`default_tray_icon`/`use_tray_icon`、托盘事件路由与 hooks、默认图标 trait、白/黑/不缩放语义文档）。
- `ohos-desktop-packaging`：`packages/desktop` OHOS path 依赖与桌面非回归、示例编译、CI companion 缺失检查、启动顺序与无重复 client。

## Impact

- 影响 `packages/desktop`（`lib.rs`、`menubar.rs`、`trayicon.rs`、`hooks.rs`、`menu_model.rs`、`launch_ohos.rs`、`default_icon.rs`、`Cargo.toml`、`readme.md`）、`examples/08-apis/{custom_menu.rs,multiwindow_with_tray_icon.rs}`、`.github/workflows/{ohos-host.yml,ohos-release.yml}`；根 `Cargo.toml` 原则上不变。
- 消费 p1 契约：`muda::set_ohos_app`/`menu_client`/`set_menu_open_handler`/`Menu::refresh_menubar`/`Menu::popup`/`Menu::to_menu_items`/`dispatch_menu_bridge_call`/`last_bridge_error`/`MenuEvent`/`MenuOpenEvent`/`OhosError`；`tray_icon::set_ohos_app`/`statusbar_client`/`TrayIconBuilder`/`TrayIcon`/`TrayIconEvent`/`TrayOhosError`/`Error`/`Icon`/`menu`/`dpi`。
- p2 → p3 交接：`launch_ohos.rs` 保持 `pub(crate) fn ohos_app()` 与 `AppControlBridgePlugin` 注册、启动顺序（register plugins → `set_ohos_app` → `menubar::init`/`trayicon::init`/`notification::init`）；`crate::menubar::MenuEvent` 保持 `ItemClick { menu_id, window_id: Option<String> }`/`WillOpen { window_id }`；legacy `trayicon::TrayIconEvent` 移动到 `crate::trayicon::legacy::TrayIconEvent`，p3 拥有的 `app.rs`/`ipc.rs` 中 `crate::trayicon::TrayIconEvent` 引用需改为 `crate::trayicon::legacy::TrayIconEvent`（见 open question）。
- p2 → p5 交接：根 `Cargo.toml` 无 patch；`packages/desktop/Cargo.toml` OHOS path 依赖；companion 仓 `ljy9812/dioxus-ohos-deps` 子路径 `muda/`、`tray-icon/` 及 CI 缺失检查布局；`patches/**` 留给 p5。
- 08-apis 示例无 `required-features`：裸 `cargo check` 可能落到 desktop feature；OHOS 验证必须使用 `cargo check --no-default-features --features mobile --example custom_menu --example multiwindow_with_tray_icon --target aarch64-unknown-linux-ohos`（先 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 并设置 `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`）。
