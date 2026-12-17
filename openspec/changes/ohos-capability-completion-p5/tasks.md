# Tasks — ohos-capability-completion-p5

> 状态约定：`[ ]` 未完成，`[x]` 完成。
> 锚点约定：函数级 `anchor: <path>::<fn>`；非函数级/跨文件任务 `anchor: <path>`。
> 所有 OHOS 专属实现 MUST 位于 `#[cfg(target_env = "ohos")]`（模块级文件除外，需在 `lib.rs` 条件编译）；不得引入 tokio；不得引用已删除的 `plugin-global-shortcut`。
> 门禁提醒：本 phase 新增 `accelerator.rs`/`menu_model.rs`/CLI/notes/runner 面及 SC3 的 `ohos-multi-modal-input-binding` 重新决策需由 PM 在 phase 门禁确认并同步 roadmap。

## 1. 纯逻辑测试先行（accelerator / menu_model）

- [ ] 测试：加速键解析别名/规范顺序/非法 token 固定错误文案
  anchor: packages/desktop/src/accelerator.rs::parse
- [ ] 测试：OHOS keycode 全表（含 `Backspace→2055`、`Del→2071`）、pre_keys 顺序、HotkeySpecData、`HotKey::id` 公式
  anchor: packages/desktop/src/accelerator.rs::ohos_keycode
- [ ] 测试：InputKit 错误码 801/4200002/4200003/401/其他/`CommonError` 原始消息转译与单次前缀
  anchor: packages/desktop/src/accelerator.rs::classify_input_error_code
- [ ] 测试：菜单树→MenuItemData（嵌套子菜单、preorder 合成 id、check/icon/accelerator、预定义 22 值、AboutMetadata 仅 About 项）
  anchor: packages/desktop/src/menu_model.rs::MenuItemData
- [ ] 测试：window_key、default_menu（含 debug Help id）、MenuError Display/分类、事件类型 trait
  anchor: packages/desktop/src/menu_model.rs::default_menu

## 2. 加速键与快捷键纯逻辑

- [ ] 实现 `AcceleratorModifiers`/`AcceleratorKey`/`Accelerator`/`AcceleratorError` 及 `parse`/`Display`/规范化、`pub type Code = AcceleratorKey`
  anchor: packages/desktop/src/accelerator.rs::Accelerator
- [ ] 实现 `ohos_keycode`（`Del→FORWARD_DEL 2071`、`Backspace→DEL 2055`）、`modifiers_to_pre_keys`、`HotkeySpecData::from_accelerator`、HotKey id 公式
  anchor: packages/desktop/src/accelerator.rs::ohos_keycode
- [ ] 实现 `classify_input_error_code`/`classify_common_input_error`/`failure_from_input_error`（`CommonError(msg)` 取原始 msg，不重复前缀）
  anchor: packages/desktop/src/accelerator.rs::failure_from_input_error
- [ ] `lib.rs` 按 `#[cfg(any(target_env = "ohos", test))]` 声明 `accelerator`/`menu_model`（补 public 文档）
  anchor: packages/desktop/src/lib.rs

## 3. 菜单模型（menu_model）

- [ ] 测试：`menu_model` 映射与错误的补充边界 UT（preorder ordinal、About 仅 About 项、round-trip、Display）
  anchor: packages/desktop/src/menu_model.rs::window_key
- [ ] 实现 `Menu`/`MenuEntry`/`MenuItem`/`CheckMenuItem`/`Submenu`/`PredefinedMenuItem`/`PredefinedType`/`AboutMetadata` 与 builder/From
  anchor: packages/desktop/src/menu_model.rs::Menu
- [ ] 实现 `MenuItemData`、`to_menu_item_data`、`to_plugin_menu_item`（OHOS cfg）
  anchor: packages/desktop/src/menu_model.rs::to_menu_item_data
- [ ] 实现 `default_menu`、`window_key`、`classify_menu_error`、`MenuError` Display、`MenuEvent`
  anchor: packages/desktop/src/menu_model.rs::classify_menu_error

## 4. 菜单运行时（menubar OHOS）

- [ ] 测试：菜单事件发送器注册/转发/断开退出、`simulate_menu_click` 未注册错误（逻辑层）
  anchor: packages/desktop/src/menubar.rs::register_menu_event_sender
- [ ] 实现 `init`、`register_menu_event_sender`（click/open sender + `crossbeam_channel::select!` 线程 + proxy）、事件转发
  anchor: packages/desktop/src/menubar.rs::register_menu_event_sender
- [ ] 实现 `set_menubar`/`set_menubar_key`/snapshot、`popup_menu`（坐标 finite 校验）、`set_menubar_visible`、`menubar_visible`、`execute_predefined`
  anchor: packages/desktop/src/menubar.rs::set_menubar
- [ ] 实现 OHOS `DioxusMenu`/`default_menu_bar`/`init_menu_bar`（worker thread + futures executor，无 tokio）
  anchor: packages/desktop/src/menubar.rs::init_menu_bar
- [ ] 实现测试钩子 `simulate_menu_click`/`query_menu_items`（`cfg(all(feature="autotest", target_env="ohos"))`）
  anchor: packages/desktop/src/menubar.rs::simulate_menu_click
- [ ] `lib.rs` 将 OHOS `menubar` 设为 public（`pub use crate::menu_model::*`）、OHOS 额外 re-export `Code`（源自 accelerator）与 shortcut/tray 类型；`config.rs`/`webview.rs` 启用 OHOS 菜单分支
  anchor: packages/desktop/src/webview.rs

## 5. 托盘模型与校验

- [ ] 测试：图标校验 3 类错误、hover tips 128/129/空、默认快捷操作（`loading_status: Option<bool>`）、菜单图标选项校验、`selected: Option<bool>` 与字段映射、TrayError Display、事件 trait
  anchor: packages/desktop/src/trayicon.rs::TrayIconImage
- [ ] 实现 `TrayIconImage`/`TrayQuickOperation`/`TrayMenuAction`/`TrayMenuItemOptions`/`TraySubMenuItem`/`TrayMenuItem`/`TrayItem`/`TrayAddPayload`/`TrayIconEvent`/`TrayMenuEvent`/`TrayError`（字段类型与 plugin-statusbar 一致）
  anchor: packages/desktop/src/trayicon.rs::TrayItem
- [ ] 实现 `validate`/`to_add_payload`、逐字段映射（`submenu→sub_menu`、`action→menu_action`、`selected` 等）与 `classify_statusbar_error`（含 API level 解析）
  anchor: packages/desktop/src/trayicon.rs::classify_statusbar_error
- [ ] `trayicon.rs` 保持桌面 `cfg(all(any(windows,linux,macos), not(target_env="ohos")))` 与 OHOS `cfg(target_env="ohos")` 双分支；`lib.rs` 仅 OHOS 公开新 trayicon
  anchor: packages/desktop/src/lib.rs

## 6. 托盘运行时（trayicon OHOS）

- [ ] 测试：状态栏事件订阅映射逻辑、更新载荷字段映射、左键行为
  anchor: packages/desktop/src/trayicon.rs::init
- [ ] 实现 `init`（`StatusBarClient::new` + `subscribe_events` + 事件线程转发、失败不 panic）
  anchor: packages/desktop/src/trayicon.rs::init
- [ ] 实现 `add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined`（先校验、错误分类、shadow item 更新：menu 仅更新已存在项）
  anchor: packages/desktop/src/trayicon.rs::add
- [ ] 实现测试钩子 `query_statusbar_items`（`cfg(all(feature="autotest", target_env="ohos"))`）
  anchor: packages/desktop/src/trayicon.rs::query_statusbar_items

## 7. 快捷键运行时（shortcut OHOS）

- [ ] 测试：HotKey 修饰键数量、重复/未注册错误、错误 Display、非法字符串不 panic、InputError→HotkeyError 映射（含 401→Invalid、CommonError 单前缀）
  anchor: packages/desktop/src/shortcut.rs::ShortcutRegistryError
- [ ] 实现 OHOS `HotKey`/`Code`（`pub use crate::accelerator::Code`）/`HotKeyState`/`HotkeyError::{HotKeyParseError,Unsupported,Conflict,Invalid,AlreadyRegistered,NotRegistered,Backend}`、`IntoAccelerator for &str`（invalid carrier，不 panic）及 keycode-based impl
  anchor: packages/desktop/src/shortcut.rs::HotKey
- [ ] 实现 `GlobalHotKeyManager::{new,register,unregister,unregister_all}`（与桌面同签名：`register(&self, HotKey) -> Result<(), HotkeyError>`、`unregister(&self, HotKey)`、`unregister_all(&self, &[HotKey])`；`HotkeyMonitor` 保存与注销、静态 handler 仅 Pressed）
  anchor: packages/desktop/src/shortcut.rs::GlobalHotKeyManager
- [ ] 实现 `GlobalHotKeyEvent` 与静态 `set_event_handler`；扩展 `ShortcutRegistry::call_handlers` 到 OHOS；`add_shortcut` 错误映射（含 `Invalid→InvalidShortcut`）；`ShortcutRegistryError::{Unsupported,Conflict}` Display/Error
  anchor: packages/desktop/src/shortcut.rs::call_handlers
- [ ] 移除 `mobile_shortcut.rs` OHOS 分支（仅 ios/android）；`lib.rs` 按 cfg 导出 OHOS 类型
  anchor: packages/desktop/src/mobile_shortcut.rs

## 8. 事件接线（ipc / app / launch_ohos / hooks）

- [ ] 测试：OHOS 事件分发、插件注册顺序/幂等、hooks 过滤逻辑、cfg 隔离
  anchor: packages/desktop/src/launch_ohos.rs::setup_ohos_runtime
- [ ] `ipc.rs` `UserWindowEvent` 增加 4 个 OHOS 变体（`OhosMenuEvent`/`OhosTrayIconEvent`/`OhosTrayMenuEvent`/`OhosHotKey`）
  anchor: packages/desktop/src/ipc.rs::UserWindowEvent
- [ ] `launch_ohos.rs` 分发 OHOS 变体到 app handler；`setup_ohos_runtime` 用 `registered_plugin::<T>()` + `register_plugin` 注册 `MenuBridgePlugin`→`StatusBarBridgePlugin` 并初始化 `menubar::init`/`trayicon::init`（幂等，错误仅 log）
  anchor: packages/desktop/src/launch_ohos.rs::setup_ohos_runtime
- [ ] `app.rs` 实现 `handle_ohos_menu_event`（内置 float-top/devtools）、`handle_ohos_tray_icon_event`（左键显示/聚焦）、`handle_ohos_tray_menu_event`、`handle_ohos_hotkey`，并在 `App::new` OHOS 注册全局快捷键 handler
  anchor: packages/desktop/src/app.rs::handle_ohos_menu_event
- [ ] `hooks.rs` 实现 OHOS `use_menu_event_handler`（桌面保持 `use_muda_event_handler`）/`use_tray_icon_event_handler`/`use_tray_menu_event_handler`（cfg 与桌面互斥）
  anchor: packages/desktop/src/hooks.rs::use_menu_event_handler

## 9. CLI / Cargo 三注册面

- [ ] 测试：`OHOS_ABILITY_PACKAGES`/工厂唯一性与覆盖、vendored 权限计数 13、desktop 依赖守卫（两插件 + multi-modal 0.1.3/api-14 + crossbeam）、menu 与 statusbar workspace 重写、vendor prune 保留
  anchor: packages/cli/src/build/request.rs::rewrite_ohos_workspace_spec
- [ ] `request.rs` 增加 menu/statusbar 包条目（beta.10）与工厂
  anchor: packages/cli/src/build/request.rs::OHOS_ABILITY_PACKAGES
- [ ] `EntryAbility.ets.hbs` 导入并注册 `MenuPlugin`、`StatusbarPlugin`（menu 先于 statusbar）
  anchor: packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs
- [ ] `rewrite_ohos_workspace_spec` 重写 `@ohos-rs/ability`→`file:../../native_ability`（menu 与 statusbar 均含）及 `@ohos-rs/ability-plugin-menu`→`file:../menu`（statusbar）；`ohos_manifest.rs` 测试计数更新为 13
  anchor: packages/cli/src/build/request.rs::rewrite_ohos_workspace_spec
- [ ] `packages/desktop/Cargo.toml` OHOS target 添加 `openharmony-ability-plugin-menu`/`openharmony-ability-plugin-statusbar`（`../../../deps-tauri3/openharmony-ability/crates/plugin-*`）、`ohos-multi-modal-input-binding`（`0.1.3`, `api-14`）、`crossbeam-channel = "0.15"`
  anchor: packages/desktop/Cargo.toml

## 10. Runner 用例与 Manual 面板

- [ ] 测试/注册检查：runner 用例总数 34、新增 4 Auto/SideEffect + `shortcut.manual`、Skip 条件与 Manual 标记
  anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs::all
- [ ] 新增 `tests/menu.rs`：`menu.simulate_click`（Auto，使用 `window().create_wry_event_handler` 捕获）与 `menu.visible`（SideEffect）
  anchor: examples/ohos/example-ohos-runner/src/tests/menu.rs
- [ ] 新增 `tests/shortcut.rs`：`shortcut.register`（Auto，Unsupported/Conflict Skip）与 Manual `shortcut.manual`
  anchor: examples/ohos/example-ohos-runner/src/tests/shortcut.rs
- [ ] 新增 `tests/tray.rs`：`tray.add`（SideEffect，Unsupported/ApiTooLow Skip）
  anchor: examples/ohos/example-ohos-runner/src/tests/tray.rs
- [ ] `tests/mod.rs` 注册新模块与用例（保留/更新 `menu.runtime`、`tray.statusbar`）
  anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs::all
- [ ] `views/manual.rs` 增加 OHOS 菜单/托盘/快捷键控件与日志
  anchor: examples/ohos/example-ohos-runner/src/views/manual.rs

## 11. 08-apis 示例适配与挂载

- [ ] 适配 `custom_menu.rs`（`pub fn app`、OHOS 分支 `dioxus::mobile::menubar::*`、`LaunchBuilder::mobile` main）
  anchor: examples/08-apis/custom_menu.rs::app
- [ ] 适配 `shortcut.rs`（`pub fn app`、OHOS 分支 `use_global_shortcut("ctrl+s")`）
  anchor: examples/08-apis/shortcut.rs::app
- [ ] 适配 `multiwindow_with_tray_icon.rs`（`pub fn app`、OHOS 分支 close behavior + `trayicon::add` fixture）
  anchor: examples/08-apis/multiwindow_with_tray_icon.rs::app
- [ ] 挂载三示例：`examples/mod.rs` `example_view!`、`views/example.rs` match、`catalog.rs` EXAMPLES
  anchor: examples/ohos/example-ohos-runner/src/views/example.rs

## 12. 文档与验证归档

- [ ] 更新 `notes/manual-tests-ohos.md`：Menu/Tray 行、新增八 Shortcut、统计九（Shortcut 1 行，合计 15/15/30）、执行记录十、§1.4
  anchor: notes/manual-tests-ohos.md
- [ ] 更新 `notes/ohos-example-patches.md`（三示例条目）与 `notes/ohos-setup.md`（p5 插件/快捷键/workspace 事实）
  anchor: notes/ohos-example-patches.md
- [ ] 运行非 OHOS 桌面测试、CLI OHOS 测试与 OHOS 目标编译/runner 自动用例（设备执行结果记入 manual notes）
  anchor: packages/desktop/Cargo.toml
- [ ] 范围门控自查：无 `plugin-global-shortcut` 引用、无 tokio、release 无测试钩子、无未授权文件改动，并提请 PM 确认 roadmap 范围/SC3 更新
  anchor: packages/desktop/src/lib.rs
