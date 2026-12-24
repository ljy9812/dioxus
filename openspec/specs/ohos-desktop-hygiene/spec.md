# ohos-desktop-hygiene Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: tokio 依赖按目标与 feature 门控
`dioxus-desktop` 的 `tokio` 依赖 SHALL 从通用 `[dependencies]` 移出，仅作为非 OHOS 目标的可选依赖并由 `tokio_runtime` feature 启用；`edits.rs` SHALL 不再使用 `tokio::sync::Notify` 或 `tokio::task::yield_now`，改用本地 `ServerLocationNotify`。

#### Scenario: Notify 行为等价
- **WHEN** 通知在等待 future 被 poll 之前调用
- **THEN** 等待 future 立即完成
- **AND** 多个等待者均被唤醒
- **AND** `owned_notify_future` 在 `notify_waiters()` 后完成

### Requirement: OHOS 专用模块 cfg 收敛
`lib.rs` SHALL 以 `#[cfg(any(target_env = "ohos", test))]` 门控 `clipboard`、`permission`、`notification`、`window_ops` 及其 re-export，以及 `autostart`、`deep_link`；非 OHOS 非测试构建 SHALL 不导出这些 OHOS 专用类型与函数。

#### Scenario: host 检查与测试
- **WHEN** 运行 `cargo check -p dioxus-desktop` 与 `cargo test -p dioxus-desktop --lib`
- **THEN** 非 OHOS 非测试构建无 OHOS 模块导出
- **AND** host 测试仍可编译并访问 OHOS 纯逻辑模块
- **AND** `cargo clippy -p dioxus-desktop --all-targets -- -D warnings` 通过

### Requirement: Cargo 路径依赖布局说明
`packages/desktop/Cargo.toml` SHALL 以注释说明 `../../../deps-tauri3/openharmony-ability/crates/*` 兄弟目录路径依赖布局及本地工作区限定；examples 侧说明归 p3。

#### Scenario: 布局注释存在
- **WHEN** 查阅 `packages/desktop/Cargo.toml` OHOS 目标依赖块
- **THEN** 包含 sibling 路径布局与本地限定说明注释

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

### Requirement: config 测试 cfg 与 OHOS no-op 文档一致
`debug_always_on_top` SHALL 仅在 `not(target_env = "ohos")` 下编译并保持现有真值表；测试 SHALL 拆分为
全目标编译的源码守卫与 `#[cfg(not(target_env = "ohos"))]` 真值表，使 OHOS target 测试编译通过。
`with_windows_browser_args` 与 `with_disable_dma_buf_on_wayland` SHALL 在文档中说明 OHOS 上为 no-op；
`with_menu` 的 `allow(unused_variables)` SHALL 仅门控 iOS/Android 目标。

#### Scenario: OHOS target 测试编译
- **WHEN** 检查 `config.rs` 生产段与测试属性并执行 `cargo check -p dioxus-desktop --tests --no-default-features --target aarch64-unknown-linux-ohos`（环境按约定）
- **THEN** `ut_debug_always_on_top_matrix` 带 `#[cfg(not(target_env = "ohos"))]`，`ut_debug_always_on_top_source_guard` 无 cfg 限制；生产段 `fn debug_always_on_top(` 前 header 含 `#[cfg(not(target_env = "ohos"))]` 且不含 `allow(dead_code)`；check 退出码 0

#### Scenario: 非 OHOS 真值表保持
- **WHEN** 在 host 调用 `debug_always_on_top`
- **THEN** `(true, Some(true), true)`、`(true, None, true)`、`(true, Some(false), true)`、`(false, Some(true), false)`、`(false, None, false)`、`(false, Some(false), false)` 均返回 `None`；`(false, Some(true), true)` 与 `(false, None, true)` 返回 `Some(true)`；`(false, Some(false), true)` 返回 `Some(false)`

#### Scenario: OHOS no-op 文档
- **WHEN** 检查 `config.rs` 中 `with_windows_browser_args` 与 `with_disable_dma_buf_on_wayland` 的文档注释
- **THEN** 两处文档均含 `OHOS` 与 `no-op` 说明

#### Scenario: with_menu allow 门控
- **WHEN** 检查 `config.rs` 生产段 `with_menu`
- **THEN** 其属性为 `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`，生产段不含 `#[allow(unused)]`

### Requirement: edits 服务无 panic 面并受控降级
`edits.rs` 生产路径 MUST NOT 使用 `.expect(` 或 `.unwrap()`；监听绑定失败、accept 重启失败、
websocket 发送失败与队列缺失 SHALL 记录日志并受控降级或结束连接，不得 panic。
`EditWebsocket::start()` SHALL 保持 `-> Self` 签名（`app.rs:92` 与 `webview.rs:971` 不改）；禁用态以
`ServerLocation.port == 0` 表示，`EditWebsocket::is_enabled()` 与 `WryQueue::is_enabled()` 返回
`false`，`WryQueue::edits_path()`/`required_server_key()` 返回空串，`WryQueue::send_edits()` 后
`poll_edits_flushed` 立即 `Ready`。

#### Scenario: bind 失败进入禁用态
- **WHEN** 先占用本地端口再以该端口调用 `EditWebsocket::start_on(addr)`
- **THEN** `EditWebsocket::is_enabled()` 与 `create_queue().is_enabled()` 均为 `false`，`edits_path()` 与 `required_server_key()` 均为 `""`，未启动 accept 线程，日志含错误

#### Scenario: 禁用态发送立即就绪
- **WHEN** 对禁用态队列调用 `WryQueue::send_edits()` 并轮询 `poll_edits_flushed`
- **THEN** 1 秒内返回 `Ready` 且不 panic

#### Scenario: 正常 bind 启用
- **WHEN** 以 `127.0.0.1:0` 调用 `EditWebsocket::start_on`
- **THEN** `is_enabled()` 为 `true`，`WryQueue::edits_path()` 以 `ws://127.0.0.1:` 开头且端口 > 0，`required_server_key()` 非空

#### Scenario: accept 重启失败降级
- **WHEN** 以已占用端口调用 `start_server_on` 模拟 accept 重启失败路径
- **THEN** 返回 `Err`；降级后 location 为 port 0、`is_enabled() == false`，等待者被通知，进程不 panic

#### Scenario: 生产段无 panic 调用
- **WHEN** 检查 `edits.rs` 的 `#[cfg(test)]` 之前生产段
- **THEN** 不含 `.expect(` 与 `.unwrap()`（覆盖 WryQueue 131/141、start_server 181-182、accept_loop 249、handle_connection 261/280/286/299/322/364/378/382、EditWebsocket::send_edits 429）

#### Scenario: 协议注入跳过禁用 edits
- **WHEN** 以禁用态 `WryQueue` 调用 `edits_script()` 与 `module_loader`
- **THEN** `edits_script()` 返回 `None`；`module_loader` 输出不含 `waitForRequest`；启用态 `edits_script()` 返回含 `waitForRequest`、`edits_path` 与 `required_server_key` 的脚本

### Requirement: 根窗口与子窗口背景色 RGBA 同口径
`webview.rs` SHALL 提供 `ohos_webview_background_rgba(transparent: bool, background_color:
Option<(u8, u8, u8, u8)>) -> Option<(u8, u8, u8, u8)>`，实现为只读复用 `window_ops::
background_color_argb(...).map(argb_to_rgba)`；仅在 `#[cfg(target_env = "ohos")]` 下，根 tao（输入
`cfg.window.window.transparent` + `cfg.background_color`）、根 wry 与子窗口 wry（同输入）SHALL 使用
该 helper，非 OHOS 路径保持不变。

#### Scenario: 转换矩阵
- **WHEN** 调用 `ohos_webview_background_rgba`
- **THEN** `(true, None)` 与 `(true, Some((1,2,3,4)))` 返回 `Some((0,0,0,0))`；`(false, Some((10,20,30,40)))` 返回 `Some((10,20,30,40))`；`(false, None)` 返回 `None`

#### Scenario: 根窗口使用同口径 helper
- **WHEN** 检查 `webview.rs` 生产段
- **THEN** 含 `ohos_webview_background_rgba(` 调用（根 tao/wry 位于 `#[cfg(target_env = "ohos")]` 下）与 `ohos_child_background_rgba(`；非 OHOS wry 分支仍为 `cfg.background_color`

#### Scenario: 过期 allow 清理
- **WHEN** 检查 `webview.rs` 生产段
- **THEN** 不含 `#[allow(unused)]`；文档含 devtools 远程调试无 UI 与 `tokio_runtime` 说明

### Requirement: file_upload metadata 降级与 MIME 表
`DesktopFileData::last_modified() -> u64` 在文件缺失/读取失败时 SHALL 返回 `0u64` 且不 panic；
`mime_to_extensions` SHALL 在现有 24 项基础上补 `image/avif`、`image/tiff`、`audio/aac`、`audio/flac`、
`audio/mp4`、`video/quicktime`、`video/x-msvideo`、`video/mpeg`、`application/x-tar`、
`application/x-7z-compressed`、`application/vnd.rar`、`text/markdown`、`application/wasm`，未知 MIME
返回空切片。`file_upload.rs` 生产段 MUST NOT 残留无依据 `allow(dead_code)`/`allow(unused)`。

#### Scenario: last_modified 缺失返回 0
- **WHEN** 对不存在路径构造 `DesktopFileData` 读取 `last_modified()`
- **THEN** 返回 `0u64`

#### Scenario: MIME 表精确向量
- **WHEN** 调用 `mime_to_extensions`
- **THEN** `image/avif`→`["avif"]`、`image/tiff`→`["tif","tiff"]`、`audio/aac`→`["aac"]`、`audio/flac`→`["flac"]`、`audio/mp4`→`["m4a"]`、`video/quicktime`→`["mov"]`、`video/x-msvideo`→`["avi"]`、`video/mpeg`→`["mpeg","mpg"]`、`application/x-tar`→`["tar"]`、`application/x-7z-compressed`→`["7z"]`、`application/vnd.rar`→`["rar"]`、`text/markdown`→`["md"]`、`application/wasm`→`["wasm"]`、`application/x-unknown`→`[]`

### Requirement: protocol 可观测、launch 无 panic 与死代码清理
`module_loader` SHALL 在 edits 禁用时省略 `waitForRequest` 注入；`protocol.rs` 生产段 MUST NOT
残留过期 `#[allow(unused_variables)]`。`desktop/src/launch.rs::launch_virtual_dom` 生产段 MUST NOT
使用 `.unwrap()`/`unreachable!`/`assert_ne!`，tokio 分支 SHALL 门控为
`all(feature = "tokio_runtime", not(target_env = "ohos"))`。`ffi_ohos.rs`、`mobile_shortcut.rs`、
`url.rs`、`util.rs` 的 `allow(dead_code)` SHALL 为精确 cfg 门控或删除。

#### Scenario: 禁用 edits 不注入
- **WHEN** 以禁用态 `WebviewEdits` 调用 `module_loader`
- **THEN** 输出不含 `waitForRequest`；启用态含 `waitForRequest`

#### Scenario: launch_virtual_dom 无 panic
- **WHEN** 检查 `desktop/src/launch.rs` 生产段 `launch_virtual_dom`
- **THEN** 不含 `.unwrap()`/`unreachable!`/`assert_ne!`；含 `all(feature = "tokio_runtime", not(target_env = "ohos"))` 与 `launch_virtual_dom_blocking`

#### Scenario: 无过期 allow
- **WHEN** 检查 `protocol.rs`、`ffi_ohos.rs`、`mobile_shortcut.rs`、`url.rs`、`util.rs` 生产段
- **THEN** `ffi_ohos.rs`/`url.rs` 不含 `allow(dead_code)`；`mobile_shortcut.rs` 仅 `#![cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]`；`util.rs` 仅 `#![cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]` 且注释含 `OHOS`

#### Scenario: 过时符号不新增文档
- **WHEN** 检查 `packages/desktop/src/**` 生产段
- **THEN** 不含 `resource_dir`/`pre_rendered`/`DesktopDataTransfer`（过时报告项，在 D15 交付说明记录）
