# Spec Delta: ohos-desktop-hygiene

## ADDED Requirements

### Requirement: 桌面测试专用包装与死代码清理
Phase 2 范围内 SHALL 删除仅测试使用的 OHOS `get_file_event_async(parent_window_id)` 兼容包装与死 helper `persist_window_state_enabled`；无依据的 `allow(dead_code)`/`#[allow(unused)]` MUST 移除或以准确的 `#[cfg(...)]` 替代；`debug_always_on_top` SHALL 以 `#[cfg(not(target_env = "ohos"))]` 限定；`file_upload.rs` 的 `impl FileDialogRequest`、`shortcut.rs` 的 `ShortcutInner.shortcut`、`menubar.rs` 的 `default_menu_bar` 与 `init_menu_bar`、`trayicon.rs` 的 `init_tray_icon` SHALL NOT 保留 `#[allow(unused)]`。

#### Scenario: 兼容包装与死 helper 移除
- **WHEN** 检查 `file_upload.rs` 与 `app.rs` 生产源码
- **THEN** `file_upload.rs` 生产段不存在 `fn get_file_event_async(&self, parent_window_id: i32)`；`app.rs` 生产段不存在 `fn persist_window_state_enabled`
- **AND** `file_upload.rs` 生产段存在 `map_ohos_file_selection`

#### Scenario: 无依据 allow 清理
- **WHEN** 检查 `window_ops.rs`、`menubar.rs`、`trayicon.rs`、`file_upload.rs`、`shortcut.rs`、`config.rs` 生产源码
- **THEN** `window_ops.rs` 无 `allow(dead_code)`；`menubar.rs` 的 `init_menu_bar`、`default_menu_bar` 与 `desktop_platforms::init_menu_bar` 无 `#[allow(unused)]`；`trayicon.rs` 的 `init_tray_icon` 无 `#[allow(unused)]`
- **AND** `file_upload.rs` 的 `spawn_blocking_io` 使用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 且无 `allow(dead_code)`；`impl FileDialogRequest` 无 impl 级 `#[allow(unused)]`
- **AND** `shortcut.rs` 的 `ShortcutInner` 无 `#[allow(unused)]`
- **AND** `config.rs` 的 `debug_always_on_top` 带 `#[cfg(not(target_env = "ohos"))]` 且无 `allow(dead_code)`

### Requirement: 占位类型与占位 API 文档准确
OHOS 桌面占位类型（`DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray`/`DioxusMenuIcon`）SHALL 以文档说明其仅用于 API 名称兼容及真实能力入口；`init_tray_icon` 的 OHOS 分支 SHALL 显式消费参数并返回 `()`，不得依赖 `#[allow(unused)]`。

#### Scenario: 占位类型与占位 API 文档准确
- **WHEN** 检查 `trayicon.rs` 与 `menubar.rs` 生产源码
- **THEN** `DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` 为 `()` 且文档含占位/API 兼容说明
- **AND** `DioxusMenuIcon = ()` 文档说明菜单图标经 `MenuItemData` 字节字段而非 muda `Icon`
- **AND** `init_tray_icon` OHOS 分支显式消费 `menu`/`icon` 参数并返回 `()`
