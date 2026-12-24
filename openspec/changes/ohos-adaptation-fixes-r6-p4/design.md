# Design — ohos-adaptation-fixes-r6-p4

## Context

本 phase 是 r6 的 Wave 1 并行 phase 之一，处理 `packages/desktop/src/**`（除 p2/p3 归属文件）、
`packages/{asset-resolver,dioxus,devtools,native,subsecond,manganis}`、`examples/08-apis/**`（除 p2 的
`custom_menu.rs`/`multiwindow_with_tray_icon.rs`）与 `examples/ohos/example-ohos-runner/**`。输入为
roadmap（`ohos-adaptation-fixes-r6-master/roadmap.md` Phase 4）、只读审计
（`notes/ohos-adaptation-code-audit-2026-12-23.md` §1–§3）、p3 设计（`ohos-adaptation-fixes-r6-p3/design.md`
D13）与 HEAD 源码核实结果。

关键事实（HEAD 核实）：

- `config.rs:104-110` `debug_always_on_top(target_ohos: bool, env_value: Option<bool>, debug: bool) ->
  Option<bool>` 被 `#[cfg(not(target_env = "ohos"))]` 门控；行为为 `if target_ohos || !debug { None }
  else { Some(env_value.unwrap_or(true)) }`；测试 `ut_debug_always_on_top_matrix`（479）无条件调用，
  在 OHOS target 测试编译失败。`config.rs:378-395` `with_menu` 的 `#[allow(unused)]` 覆盖
  iOS/Android 分支未用参数（OHOS 上 `target_os = "linux"`，`menu` 被使用）。
- `edits.rs`：`WryQueue`（80-143）有 `send_edits`/`poll_edits_flushed`/`poll_new_edits_location`/
  `edits_path`/`required_server_key`；`EditWebsocket`（193-434）有 `start()`/`accept_loop`/
  `handle_connection`/`create_queue`/`send_edits`（私有，428）。生产 panic 点：`WryQueue::edits_path`
  131、`WryQueue::required_server_key` 141、`start_server` 181-182、`accept_loop` 249、
  `handle_connection` 261/280/286/299/322/364/378/382、`EditWebsocket::send_edits` 429。调用方：
  `app.rs:92`（p3 文件）`EditWebsocket::start()`；`webview.rs:971` 测试 `EditWebsocket::start()`；
  `protocol.rs:177-206` `module_loader(root_id, headless, edit_state: &WebviewEdits)` 读取
  `edit_state.wry_queue.edits_path()`/`required_server_key()` 注入 `waitForRequest`；
  `webview.rs:748-752` 在 `poll_new_edits_location` 就绪时 `evaluate_script("window.interpreter.waitForRequest(...)")`。
- `window_ops.rs`（p3 只读）：`background_color_argb(transparent: bool, bg: Option<(u8, u8, u8, u8)>) ->
  Option<u32>`（215）、`argb_to_rgba(u32) -> (u8, u8, u8, u8)`（226，`pub(crate)`）、
  `ohos_child_background_rgba(&SubWindowConfig) -> Option<(u8, u8, u8, u8)>`（235）。`Config::background_color`
  为 `Option<(u8, u8, u8, u8)>`。`webview.rs:340` 子窗口 tao 用 `ohos_child_background_rgba`；
  `webview.rs:599-601` 根 wry 直接 `if let Some(color) = cfg.background_color { webview =
  webview.with_background_color(color) }`；根 tao 未设置背景色（`window = cfg.window.clone()`）；
  子窗口 wry 也走同一 599-601。
- `file_dialog.rs::accept_to_filters(accept: Option<&str>) -> Vec<FileDialogFilter>`（156）固定
  `name: Some("Files".to_string())`（避免 `|`/`,` 注入，注释已说明），MIME-only 表在 `mime_to_extensions`；
  `validate`（94）仅拒绝 SaveFile + `allow_many`；`file_uri_to_path`（199）拒绝 `media`（214）。
- `file_upload.rs::last_modified() -> u64`（645 `.ok()`）；`mime_to_extensions`（342）24 项；已有测试
  `ut_no_unjustified_allow_in_p2_scope_source`（1019）断言 `allow(dead_code)` 仅
  `cfg_attr(all(not(target_env = "ohos"), feature = "tokio_runtime"), allow(dead_code))`。
- `shortcut.rs:1093-1096` 非 OHOS `IntoAccelerator for &str` 为 `HotKey::from_str(self).unwrap()`；
  `ohos_model` 的 `HotKeyState` 文档（212-229）与 `supports_key_release() -> false`（227）已存在。
- `autostart.rs` 错误映射为 `anyhow::anyhow!(error.to_string())`；`napi_ohos::Error<Status>`（napi-ohos
  1.2.0 `src/error.rs`）实现 `unsafe impl Send/Sync` 与 `std::error::Error`，可 `anyhow::Error::new(error).context(...)`。
- `notification.rs`：`Notification::show`/`dismiss`/`dismiss_all`/`set_badge`/`parse_response`；
  `NotificationClient`（deps-tauri3 plugin-notification，p3 拥有）只暴露 `show`/`dismiss`/`dismiss_all`/
  `set_badge`/`parse_response`，**无** `requestEnableNotification`/`isNotificationEnabled` Rust API。
  p3 设计 D13 结论：OHOS 不支持静默自动订阅；`NotificationPlugin.ets` publish 路径显式请求授权并复检；
  p4 `notification.rs` 不得自动订阅，"应提供显式授权请求/状态查询，未授权时返回显式错误"。
- `devtools/src/lib.rs:24-26` 公共 API `apply_changes` 调用 `try_apply_changes(dom, msg).unwrap()`（保持
  公开契约）；`connect`（73）/`connect_subsecond`（88）/`connect_at`（101）静默返回。
- `asset-resolver/src/lib.rs`：`mod web;` 为 `#[cfg(feature = "web")]`（39），`read_asset_bytes` 的 web
  分支为 `#[cfg(feature = "web")]`（185-189）无 wasm32 门控；`asset_path`（114）已有
  `#[cfg(all(feature = "web", target_arch = "wasm32"))]`；两函数带 `#[allow(unused)]`（因
  feature 组合下参数可能未用）。`web.rs:25-28` `unreachable!`、35 `window().unwrap()`。
- `asset-resolver/src/native.rs::get_mime_from_ext`（284-306）现有表：js/mjs→`text/javascript;
  charset=utf-8`、css→`text/css; charset=utf-8`、json→`application/json; charset=utf-8`、
  svg→`image/svg+xml; charset=utf-8`、html→`text/html; charset=utf-8`、bin→`application/octet-stream`、
  csv→`text/csv`、ico→`image/vnd.microsoft.icon`、jsonld→`application/ld+json`、rtf→`application/rtf`、
  mp4→`video/mp4`、`Some(_)`→`text/html; charset=utf-8`、`None`→`application/octet-stream`。
  `get_mime_from_path`（266-275）：svg 特例→`infer::get_from_path` 非 `text/plain`→否则扩展名表。
  `read_ohos_debug_override`（392）用 `!override_path.exists()`；`to_ohos_load_asset_exists`（434-444）
  用 `.join(&normalized).is_file()`。
- `dioxus/src/launch.rs:25-34` 文档写 `liveview > server > native > desktop > mobile > web`，实现
  （169-184）为 `native > desktop > mobile > web > server > liveview`。
- `desktop/src/launch.rs:115-133` `launch_virtual_dom`：`#[cfg(feature = "tokio_runtime")]` 分支含
  `Handle::try_current` + `assert_ne!`、`Builder::build().unwrap()`、`unreachable!`；desktop 默认
  features 含 `tokio_runtime`。
- `native/src/lib.rs:224` 测试名 `hot_reload_cfg_excludes_ohos_target_env`；`subsecond` OHOS anchor
  （`OHOS_ANCHOR_SYMBOL` 485、`__dioxus_subsecond_anchor` 491、`runtime_main_address` 802
  `not(target_env = "ohos")`）；`manganis` FNV-1a（`ffi/ohos.rs::plugin_hash_for` 222）与错误文案
  （`manganis/src/ohos.rs::not_available_error`）已在 r5 修复。
- `examples/ohos/example-ohos-runner`：`harness/mod.rs:144-151` `BASE_PATH`/`DEVICE` 为 `OnceLock`；
  `harness/report.rs:35-38` `append` 序列化失败 `let Ok(line) = serde_json::to_string(result) else {
  return; };`；`tests/webview.rs:88` `let _ = std::fs::create_dir_all(parent);`；`tests/mod.rs:374`
  `ut_runner_has_34_unique_cases`。
- `examples/08-apis` 6 个可跨平台 UI 示例为 `fn app`（未 `pub`）：`file_upload.rs`、`logging.rs`、
  `on_visible.rs`、`read_size.rs`、`control_focus.rs`、`on_resize.rs`；`ssr.rs` 非 UI；8 个
  desktop-only 示例（`custom_html`、`window_event`、`window_focus`、`window_popup`、`window_zoom`、
  `overlay`、`video_stream`、`wgpu_child_window`）有 fallback。
- `resource_dir`/`pre_rendered`/`DesktopDataTransfer` 在 `packages/desktop/src/**`（含 p3
  `desktop_context.rs`）均不存在（grep 0 命中），属过时报告项。

## Goals / Non-Goals

### Goals

1. 消除 p4 归属的 panic 面（`edits.rs`、`asset-resolver/web.rs`、`shortcut.rs` 非 OHOS、
   `desktop/src/launch.rs`）或转为受控降级 + 日志 + 测试。
2. 修复 `config.rs` 测试 cfg 泄漏、`webview.rs` 根/子窗口背景色口径、`asset-resolver` wasm32 cfg 与
   OHOS MIME 一致性、runner `BASE_PATH`/`DEVICE`/report/目录创建。
3. 补全文档/注释/平台限制记录：OHOS no-op、目录多选 API<26、media URI、devtools、clipboard HTML、
   notification 自动订阅（引用 p3 D13）、hot-patch 64-bit 与 dlopen 待真机、hot-reload 无 OHOS 后端。
4. 清理无依据 `allow(dead_code)`/过期 `#[allow(unused*)]`，保持注释与实现一致。
5. 示例与 runner 覆盖：挂载 6 个可跨平台示例、补平台支持说明与约定 OHOS 编译命令、记录未挂载
   原因、保持 34 个 runner 用例。
6. 过时报告项（WindowResize、subsecond anchor、FFI hash/文案、session cache、目录多选、
   `resource_dir`/`pre_rendered`/`DesktopDataTransfer`）不重复修复，只补最小回归守卫并在 D15 记录。

### Non-Goals

- 不修改 p2/p3 文件（含 `app.rs`、`window_ops.rs`、`launch_ohos.rs`、`menubar.rs`、`desktop_context.rs` 等）、
  `packages/cli/**`、`packages/cli-config/**`、根 `Cargo.toml`、`patches/**`、`.github/**`、
  `deps-tauri3/**`、`deps-eulogize/**`、notes 文档。
- 不实现 `notification.rs` 自动订阅，也不新增授权请求/状态查询 API（plugin-notification 未暴露该
  Rust API 且属 p3 文件；作为 PM 交接项声明，见 D8）。
- 不实现菜单/托盘行为（p2）；不实现 deep-link/StatePersistence/delete_cookie（p3）。
- 不引入 tokio 运行时依赖；不在 OHOS 上编译 tokio 协议/热重载路径。
- 不改 runner 的 34 个用例数量与既有 case id/期望形状；不实现真机验证（标注「待真机验证」）。
- 不新增 panic 面；测试专用代码只在 `#[cfg(test)]` 下。
- 性能：roadmap 标明本轮无性能关键路径、不设 benchmark（N/A），本设计不新增性能任务。

## Decisions

### D1. `config.rs`：测试 cfg 拆分 + OHOS no-op 文档 + 菜单类型 p2 交接

- `debug_always_on_top` 保持 `#[cfg(not(target_env = "ohos"))]` 与现有实现不变。测试拆成两个：
  1. `ut_debug_always_on_top_source_guard`（全目标编译）：`include_str!("config.rs")` 生产段
     `split("#[cfg(test)]").next()`，定位 `fn debug_always_on_top(` 并回看前一个 `/// Decides whether`
     起始的 header（cfg 与 fn 之间有文档注释），断言 header 含 `#[cfg(not(target_env = "ohos"))]`
     且不含 `allow(dead_code)`。
  2. `ut_debug_always_on_top_matrix`（`#[cfg(not(target_env = "ohos"))]`）：真值表固定为
     `(true, Some(true), true) → None`、`(true, None, true) → None`、`(true, Some(false), true) → None`、
     `(false, Some(true), true) → Some(true)`、`(false, None, true) → Some(true)`、
     `(false, Some(false), true) → Some(false)`、`(false, Some(true), false) → None`、
     `(false, None, false) → None`、`(false, Some(false), false) → None`（与 HEAD 实现及现有断言一致）。
- `with_windows_browser_args`（414）与 `with_disable_dma_buf_on_wayland`（408）补文档：OHOS 目标为
  no-op（参数被存储/忽略且不 panic，返回 `self`），说明对应平台能力（WebView2 参数 / Wayland
  DMA-BUF）在 OHOS 不存在。
- `with_menu`（385）：`#[allow(unused)]` 改为
  `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`（未使用参数的
  目标是 iOS/Android；OHOS 上 `target_os = "linux"` 且 `menu` 被 `menu.into()` 使用）。**p2 交接项**：
  若 p2 将 `DioxusMenu` 改为类型别名/重导出，p4 只读消费，不改 p2 文件；若签名不匹配由 PM 在 p2
  完成后协调最小适配。

### D2. `edits.rs`：无 panic 降级，保持 `EditWebsocket::start() -> Self`

- 禁用态表示：`ServerLocation { port: 0, client_key: [0; KEY_SIZE], server_key: [0; KEY_SIZE] }`，
  不启动 accept 线程。`ServerLocation`/`ServerLocationNotify` 定义保持；`port == 0` 即禁用。
- 新增/调整函数：
  - `start_server_on(addr: SocketAddr) -> std::io::Result<(ServerLocation, TcpListener)>`：替换
    `start_server()` 的 `.expect`/`.unwrap()`；`local_addr()` 失败也返回 `Err`。
  - `start_server() -> std::io::Result<(ServerLocation, TcpListener)>`：调用
    `start_server_on(SocketAddr::from(([127, 0, 0, 1], 0)))`。
  - `EditWebsocket::start_on(addr: SocketAddr) -> Self`：bind 成功→正常启动 accept 线程；失败→
    `tracing::error!(%err, "failed to bind edit socket; hot-patch edits disabled")`，返回禁用态
    （`current_location` 为 port 0，无线程）。
  - `EditWebsocket::start() -> Self` 签名不变（`app.rs:92` 与 `webview.rs:971` 不改），内部
    `Self::start_on(SocketAddr::from(([127, 0, 0, 1], 0)))`。
  - `EditWebsocket::is_enabled() -> bool`：`current_location` 锁（中毒容错）读 `port != 0`。
  - `WryQueue::is_enabled() -> bool`：`self.inner.borrow().location.server` 锁（中毒容错）读 `port != 0`。
  - `WryQueue::edits_path() -> String`（131）：锁中毒容错；`port == 0` 时返回 `String::new()`，否则保持
    `ws://127.0.0.1:{port}/{webview_id}/{key_hex}`。
  - `WryQueue::required_server_key() -> String`（141）：锁中毒容错；`port == 0` 时返回 `String::new()`。
  - `WryQueue::send_edits()`（90）：禁用时创建已完成的 oneshot（`let (tx, rx) = oneshot::channel();
    let _ = tx.send(()); myself.edits_in_progress = Some(rx);`）并返回，使 `poll_edits_flushed` 立即
    `Ready`；启用时保持现状。
  - `WryQueue::edits_script() -> Option<String>`：`is_enabled()` 为真时返回
    `Some(format!("window.interpreter.waitForRequest(\"{}\", \"{}\");", edits_path, required_server_key))`，
    禁用返回 `None`。`protocol.rs::module_loader` 与 `webview.rs:748-752` 消费该 helper：`None` 时
    跳过注入（protocol 不输出 `waitForRequest` 行；webview 不调用 `evaluate_script`）并 `tracing::debug!`
    记录一次。
- `accept_loop`（229）：`server.accept()` 错误后调用 `start_server_on`；`Ok((location, new_server))`
  时锁（中毒容错）写入并 `notify.notify_waiters()`；`Err(err)` 时 `tracing::error!`，将 location
  锁写为禁用态（port 0、零 key）、`notify.notify_waiters()`，然后 `break` 退出线程（不 panic）。
- `handle_connection`（254）：`server_location.lock()`（261）与 `connections.write()`（378/382/429）用
  `.unwrap_or_else(|e| e.into_inner())`；HTTP 错误响应改用不可失败构造（`Response::builder().status(...)
  .body(Some(msg)).unwrap_or_else(|_| Response::new(Some(msg)))` 或 `Response::new` 直接构造，按
  tungstenite 类型核实后固定写法，生产段无 `.unwrap()`）；`websocket.send(hex_encoded_server_key)`
  （322）失败 `tracing::warn!` 并 `return`；`queued_message.take()`（364）缺失时 `tracing::warn!`
  并 `continue`/`break`（不发送通知）；`msg.response.send(())` 保持记录错误。
- 保持 `EditWebsocket::send_edits`（428）锁中毒容错。
- 若实现中发现必须改变 `app.rs` 调用签名（预期不需要），按 roadmap 交接接口在交付说明中显式声明，
  不得直接改 p3 文件。

### D3. `webview.rs`：根/子窗口背景色 RGBA 同口径 + 过期 allow + 文档

- 在 `webview.rs` 新增 host 可测纯 helper（`pub(crate)`，带文档注释）：
  `pub(crate) fn ohos_webview_background_rgba(transparent: bool, background_color: Option<(u8, u8, u8, u8)>)
  -> Option<(u8, u8, u8, u8)>`，实现为
  `crate::window_ops::background_color_argb(transparent, background_color).map(crate::window_ops::argb_to_rgba)`。
  语义：`(true, None)` 与 `(true, Some((1,2,3,4)))` → `Some((0,0,0,0))`；`(false, Some((10,20,30,40)))`
  → `Some((10,20,30,40))`；`(false, None)` → `None`。
- 仅 `#[cfg(target_env = "ohos")]` 改变根/子窗口背景口径，非 OHOS 路径保持不变：
  - 根 tao：`try_new` 中 `let mut window = cfg.window.clone();` 之后、`window.build(...)` 之前，在
    `#[cfg(target_env = "ohos")]` 且 `is_root` 时：
    `if let Some(rgba) = ohos_webview_background_rgba(cfg.window.window.transparent, cfg.background_color)
    { window = window.with_background_color(rgba); }`（输入来源为根 `WindowAttributes.transparent`
    与 `Config::background_color`）。
  - 根 wry 与子窗口 wry（599-601）：`#[cfg(target_env = "ohos")]` 计算
    `let wry_bg = ohos_webview_background_rgba(cfg.window.window.transparent, cfg.background_color);`，
    `#[cfg(not(target_env = "ohos"))] let wry_bg = cfg.background_color;`，再
    `if let Some(color) = wry_bg { webview = webview.with_background_color(color); }`。
  - 子窗口 tao 保持 `normalize_ohos_child_config` 中 `ohos_child_background_rgba(&mapped)`（只读）。
- 移除 `SynchronousEventResponse::new` 上的过期 `#[allow(unused)]`（已用于 188/286）；`is_root` 的
  `#[cfg_attr(not(target_env = "ohos"), allow(unused_variables))]` 保留并注释（仅 OHOS 使用）。
- 文档：`with_devtools(true)`（642）处注明 OHOS 上 devtools 远程调试无 UI 面板（平台限制，见澄清表）；
  自定义协议 handler（603-623）注明 `tokio_runtime` 在 OHOS 关闭、`with_custom_protocol` 在 OHOS 走
  非 tokio 路径。

### D4. `file_dialog.rs`：MIME-only 表 + 目录多选结论 + media URI 文档

- `accept_to_filters(accept: Option<&str>) -> Vec<FileDialogFilter>` 签名与固定名称
  `name: Some("Files".to_string())` 保持不变（理由：避免把用户 MIME 文本中的 `|`/`,` 注入 ArkTS
  过滤语法；测试断言 `"Files"`）。
- `mime_to_extensions` 扩展 MIME-only 表（保持 HEAD 现有项，新增下列；后缀顺序与 `;` 拼接规则不变）：
  - 新增 image：`image/png`→`png`、`image/jpeg`→`jpg;jpeg`、`image/gif`→`gif`、`image/webp`→`webp`、
    `image/bmp`→`bmp`、`image/avif`→`avif`、`image/tiff`→`tif;tiff`；
  - 新增 audio：`audio/mpeg`→`mp3`、`audio/wav`/`audio/x-wav`→`wav`、`audio/ogg`→`ogg`、
    `audio/aac`→`aac`、`audio/flac`→`flac`、`audio/mp4`→`m4a`；
  - 新增 video：`video/mp4`→`mp4`、`video/webm`→`webm`、`video/quicktime`→`mov`、
    `video/x-msvideo`→`avi`、`video/mpeg`→`mpeg;mpg`；
  - 新增 text/doc：`text/plain`→`txt`、`text/html`→`html;htm`、`text/css`→`css`、`text/csv`→`csv`、
    `text/xml`/`application/xml`→`xml`、`text/markdown`→`md`、`application/json`→`json`、
    `application/pdf`→`pdf`、`application/rtf`→`rtf`；
  - 新增 archive/bin：`application/zip`→`zip`、`application/gzip`→`gz`、`application/x-tar`→`tar`、
    `application/x-7z-compressed`→`7z`、`application/vnd.rar`→`rar`、`application/wasm`→`wasm`；
  - 未知 MIME（如 `application/x-unknown`）：保持 warn（`"unsupported MIME type '{mime}' in accept
    filter; omitting"`）并跳过。
  精确向量测试逐项覆盖上表 + 未知 `application/x-unknown`。
- 目录多选结论：`validate`（94）保持不变——仅 `SaveFile` + `allow_many` 拒绝；OpenFolder +
  `allow_many` 允许。注释说明 plugin-files 在 API 26+ 支持目录多选、API<26 系统仅单选目录（平台
  限制，记录不模拟）。测试：`ut_open_folder_with_allow_many_validates` 保留（OpenFolder +
  `allow_many` → `Ok(())`）、`save_with_allow_many_is_rejected` 保留（`Err` 含拒绝文案）、负
  `parent_window_id` 拒绝用例保留。
- media URI：`file_uri_to_path` 拒绝 `media`（214）为平台限制（OHOS 媒体库 URI 不映射为文件路径），
  补文档注释与测试（`media://authority/1` → `None`/错误、`file:///data/a.txt` → `Some("/data/a.txt")`）。
- 清理 `FileDialogType::as_str`/`plugin_parent_window_id`/`dialog_parent_window_id` 的
  `cfg_attr(not(...), allow(dead_code))`：改为准确 `#[cfg(any(test, target_env = "ohos"))]` 门控或由
  真实调用覆盖；`FileDialogType::as_str` 在 OHOS 被使用，host 仅测试使用 → 改
  `#[cfg(any(test, target_env = "ohos"))]` 门控整个 `impl FileDialogType` 或保留精确 allow（固定为
  `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 并注释 host 测试用）。

### D5. `file_upload.rs`：MIME 表扩展 + metadata 降级测试 + allow 清理

- `mime_to_extensions`（342）在现有 24 项基础上补：`image/avif`→`avif`、`image/tiff`→`tif;tiff`、
  `audio/aac`→`aac`、`audio/flac`→`flac`、`audio/mp4`→`m4a`、`video/quicktime`→`mov`、
  `video/x-msvideo`→`avi`、`video/mpeg`→`mpeg;mpg`、`application/x-tar`→`tar`、
  `application/x-7z-compressed`→`7z`、`application/vnd.rar`→`rar`、`text/markdown`→`md`、
  `application/wasm`→`wasm`；未知→`&[]`（保持）。精确向量测试 `ut_mime_to_extensions_table` 扩展
  断言每条（含 `text/plain`→`txt` 等现有项）。
- `last_modified() -> u64`（645 `.ok()`）：补 `ut_desktop_file_data_last_modified_missing_returns_zero`
  （缺失文件/不可读路径→`0u64`）与文档（metadata 降级口径：size 0、last_modified 0）。
- `file_size_or_zero`（561）与 metadata 降级文档已存在（r5），保留；`allow(dead_code)` 卫生由既有
  `ut_no_unjustified_allow_in_p2_scope_source` 守卫，扩展断言允许集合固定为
  `cfg_attr(all(not(target_env = "ohos"), feature = "tokio_runtime"), allow(dead_code))` 且无裸
  `#[allow(dead_code)]`/`#[allow(unused)]`。

### D6. `shortcut.rs` / `accelerator.rs`：非 OHOS 去 unwrap + Clear 守卫

- 非 OHOS `impl IntoAccelerator for &str`（1093-1096，`#[cfg(not(target_env = "ohos"))]` 下始终编译）
  改为：
  `match HotKey::from_str(self) { Ok(h) => h, Err(err) => { tracing::warn!(hotkey = %self, %err,
  "invalid hotkey string; using Unidentified sentinel"); HotKey::new(None, Code::Unidentified) } }`
  （`Code` 从现有 `global_hotkey::hotkey::Code` 导入；无新增依赖）。
- 测试（`#[cfg(not(target_env = "ohos"))]`）：`ut_invalid_hotkey_string_uses_unidentified`（`"NotAKey"`
  → `HotKey::new(None, Code::Unidentified)`（`key == Code::Unidentified`，global-hotkey 0.7 的 `id` 为 `u32`）不 panic；`"Ctrl+Shift+A"` 解析成功）；源码守卫
  `ut_non_ohos_into_accelerator_no_unwrap`（生产段 `impl IntoAccelerator for &str` 块不含 `.unwrap()`）。
- `ohos_model` 与 `HotKeyState` 文档（212-229）、`supports_key_release() -> false`（227）保持；
  补 `ut_ohos_shortcut_pressed_only_source_guard`（生产段含 `supports_key_release` 返回 `false` 与
  `Pressed` 文档）。
- `accelerator.rs`：`Clear` 映射（297）与 `ohos_keycode`（571-576）保持；核实
  `ut_clear_key_is_rejected_on_ohos`（1139）存在则保留，补 `ut_clear_doc_source_guard`（生产段 Clear
  文档含无 keycode 说明）。

### D7. `autostart.rs`：错误原因透传

- `napi_ohos::Error<Status>` 已核实实现 `std::error::Error` 与 `unsafe impl Send/Sync`（napi-ohos
  1.2.0 `src/error.rs`），统一改为
  `anyhow::Error::new(error).context("...")`：
  - `client()` 的 `app.autostart()`：`.map_err(|error| anyhow::Error::new(error).context("failed to create OHOS autostart client"))`；
  - `enable`：`.map_err(|error| anyhow::Error::new(error).context("failed to open OHOS autostart settings to enable autostart"))`；
  - `disable`：`.map_err(|error| anyhow::Error::new(error).context("failed to open OHOS autostart settings to disable autostart"))`；
  - `is_enabled`：`.map_err(|error| anyhow::Error::new(error).context("failed to query OHOS autostart state"))`。
- 测试：`ut_autostart_does_not_support_programmatic_toggle` 保留；`ut_autostart_error_context_source_guard`
  断言生产段含 `anyhow::Error::new(error).context(`（计数 ≥4）且不含 `anyhow!(error.to_string())`；
  文档保持 API<21 返回 `false` 与不可程序化开关说明。

### D8. `notification.rs`：引用 p3 D13 结论 + 自动订阅禁用 + PM 交接项

- p3 D13 结论（原文）：OHOS 不支持静默自动订阅；`NotificationPlugin.ets` publish 路径显式请求授权并
  复检；p4 `notification.rs` 不得自动订阅，应提供显式授权请求/状态查询，未授权时返回显式错误。
- 现状：deps-tauri3 `plugin-notification`（p3 拥有）的 `NotificationClient` 仅暴露
  `show`/`dismiss`/`dismiss_all`/`set_badge`/`parse_response`，无 `requestEnableNotification`/
  `isNotificationEnabled` Rust API。p4 不修改 deps-tauri3。
- p4 决策：`notification.rs` 不实现自动订阅，也不新增授权请求/状态查询 API（无底层插件 API 可调）；
  在模块文档与 `parse_response`（291）文档写明：响应 URI 经 `onNewWant` 交付；自动订阅不支持（p3
  D13）；显式授权由 bridge publish 路径按 p3 D9 处理，未授权时 `show` 返回错误；显式授权请求/状态
  查询 API 需 p3 在 `plugin-notification` 暴露后由后续 phase 实现。
- **PM 交接/开放项**：p3 D13 的"显式授权请求/状态查询"在 p4 无法落地（底层 API 缺失且属 p3 文件），
  需 PM 决定由 p3 增补 plugin-notification API 或排入 p5/后续 phase。
- 源码守卫 `ut_notification_no_auto_subscribe_doc`：生产段不含 `requestEnableNotification`/
  `isNotificationEnabled`/`auto_subscribe` 调用；文档含 `onNewWant`、`p3` 与 `auto-subscribe`/`自动订阅`。
  `init` 中 `debug_assert` 图像/头像保留。

### D9. `clipboard.rs`：HTML 读语义与 revision 文档

- 模块文档补充：`read_html` 通过 `text/html` MIME 读取，系统剪贴板可能仅返回纯文本或省略 HTML
  片段（平台限制），调用方应处理 `None`/纯文本降级；UTF-8 解码失败返回错误。`revision()` 文档保持
  （API 18+、非订阅、非全局单调）。
- 补源码守卫 `ut_clipboard_html_read_doc`：生产段含 `text/html`、纯文本/HTML 降级说明与 `API 18`
  （或 `API level 18`）revision 说明。

### D10. `protocol.rs`、`launch.rs` 与死代码/过时项

- `module_loader`（177）：使用 `edit_state.wry_queue.edits_script()`；`Some(script)` 时输出
  `window.interpreter.waitForRequest("{edits_path}", "{expected_key}");`（或 `script` 内容），`None`
  时省略该行并 `tracing::debug!("edits disabled; skipping waitForRequest injection")`。`parent_window_id`
  的 `#[allow(unused_variables)]`（258）核实使用点（OHOS 用于 file dialog 请求头）改为精确
  `#[cfg_attr(not(target_env = "ohos"), allow(unused_variables))]` 或删除；`serialized_file_entry`
  MIME 推断失败路径补 `tracing::warn!`（保持默认值）。
- `desktop/src/launch.rs::launch_virtual_dom`（115-133）：tokio 分支改为
  `#[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]`，非该组合分支为
  `#[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]` 调用
  `launch_virtual_dom_blocking`；tokio 分支内：current-thread 用 `if handle.runtime_flavor() ==
  CurrentThread { tracing::error!(...); launch_virtual_dom_blocking(virtual_dom, desktop_config) } else
  { launch_virtual_dom_blocking(...) }` 替代 `assert_ne!`；`Builder::new_multi_thread().enable_all().build()`
  用 `match`：`Ok(rt) => rt.block_on(async move { launch_virtual_dom_blocking(virtual_dom, desktop_config) })`，
  `Err(err) => { tracing::error!(%err, "failed to build tokio runtime; falling back to blocking desktop
  launch"); launch_virtual_dom_blocking(virtual_dom, desktop_config) }`；删除 `unreachable!` 与
  `.unwrap()`。源码守卫断言生产段无 `.unwrap()`/`unreachable!`/`assert_ne!`（在 `launch_virtual_dom` 块内）。
- 死代码清理（按审计清单，逐文件固定动作）：
  - `ffi_ohos.rs`：删除 `build_ohos_ffi_invoker`/`install_ffi_invoker_with` 的
    `#[cfg_attr(not(test), allow(dead_code))]`（OHOS 上由 `mod imp` 使用，host 非 test 因
    `cfg(any(target_env = "ohos", test))` 不编译）；守卫断言生产段不含 `allow(dead_code)`。
  - `mobile_shortcut.rs`：删除模块级 `#![allow(unused)]`；按现有 ios/android stub 实现改为
    `#![cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]` 并注释（仅
    移动端目标使用）。
  - `url.rs::spawn`（172）：若 OHOS 生产调用点存在则 `#[cfg(any(test, target_env = "ohos"))]`，否则
    `#[cfg(test)]`（实现时按调用点 grep 固定，守卫断言生产段不含 `#[allow(dead_code)]`）。
  - `util.rs` 模块级 `#![cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]` 保留并确认
    注释理由。
  - 其余 `query.rs`/`document.rs`/`element.rs`/`events.rs`/`event_handlers.rs`/`permission.rs`/
    `waker.rs`/`mobile.rs`/`hot_reload.rs`/`assets.rs`/`ts/**`：核实无 panic 面/无过期 allow，有则按
    上述模式处理并在交付说明记录。

### D11. `asset-resolver`：wasm32 门控、web.rs 无 panic、MIME 一致性、debug 覆盖

- `lib.rs`：`mod web;` 改为 `#[cfg(all(feature = "web", target_arch = "wasm32"))]`；`read_asset_bytes`
  web 分支改为 `#[cfg(all(feature = "web", target_arch = "wasm32"))]`，native 分支保持
  `#[cfg(feature = "native")]`（当 web+wasm32 与 native 同时启用时 web 分支先返回，保持现有优先级）。
  `asset_path`/`read_asset_bytes` 的 `#[allow(unused)]` 保留（无 feature 组合下参数未用），在注释
  说明。补 `ut_read_asset_bytes_web_branch_requires_wasm32`（生产段 web 分支 cfg 含
  `target_arch = "wasm32"` 且 `mod web` cfg 含 wasm32）与 `ut_asset_path_web_branch_requires_wasm32`
  （`asset_path` 生产段含 `all(feature = "web", target_arch = "wasm32")`）。
- `web.rs`：`from_js_value` 的 `unreachable!` 改为 `WebAssetResolveError::from(js_sys::Error::new(
  &format!("Expected a js_sys::Error, got: {:?}", value)))`（不 panic）；`web_sys::window().unwrap()`
  改为 `let Some(window) = web_sys::window() else { return Err(WebAssetResolveError::from(
  js_sys::Error::new("window is not available"))); };`。源码守卫 `ut_web_source_no_panic` 断言生产段
  不含 `unwrap()`/`unreachable!`。
- `native.rs::get_mime_from_ext` 完整 before → after 表（公开函数行为变更）：

  | 扩展名 | HEAD | 变更后 |
  |---|---|---|
  | `js`/`mjs` | `text/javascript; charset=utf-8` | 保持 |
  | `css` | `text/css; charset=utf-8` | 保持 |
  | `json` | `application/json; charset=utf-8` | 保持 |
  | `svg` | `image/svg+xml; charset=utf-8` | 保持 |
  | `html` | `text/html; charset=utf-8` | 保持 |
  | `htm` | `text/html; charset=utf-8`（经 `Some(_)`） | `text/html; charset=utf-8`（显式项） |
  | `bin` | `application/octet-stream` | 保持 |
  | `csv` | `text/csv` | 保持 |
  | `ico` | `image/vnd.microsoft.icon` | 保持 |
  | `jsonld` | `application/ld+json` | 保持 |
  | `rtf` | `application/rtf` | 保持 |
  | `mp4` | `video/mp4` | 保持 |
  | `png` | `text/html; charset=utf-8`（经 `Some(_)`） | `image/png` |
  | `jpg`/`jpeg` | `text/html; charset=utf-8` | `image/jpeg` |
  | `gif` | `text/html; charset=utf-8` | `image/gif` |
  | `webp` | `text/html; charset=utf-8` | `image/webp` |
  | `bmp` | `text/html; charset=utf-8` | `image/bmp` |
  | `avif` | `text/html; charset=utf-8` | `image/avif` |
  | `txt` | `text/html; charset=utf-8` | `text/plain; charset=utf-8` |
  | `xml` | `text/html; charset=utf-8` | `application/xml` |
  | `pdf` | `text/html; charset=utf-8` | `application/pdf` |
  | `mp3` | `text/html; charset=utf-8` | `audio/mpeg` |
  | `wav` | `text/html; charset=utf-8` | `audio/wav` |
  | `webm` | `text/html; charset=utf-8` | `video/webm` |
  | `wasm` | `text/html; charset=utf-8` | `application/wasm` |
  | 其他 `Some(_)` | `text/html; charset=utf-8` | `application/octet-stream` |
  | `None` | `application/octet-stream` | 保持 |

  说明：文本类保留 HEAD 的 charset；`ico` 保留 HEAD 值；未知扩展/TLD 兜底由 HTML 改为
  `application/octet-stream`（roadmap 要求），影响 OHOS rawfile 与 Android 路径对未知扩展的 MIME，
  属公开行为变更（见 Risks）。
- `get_mime_from_path`（266-275）规则：若 `asset.extension()` 存在（含 `svg`）→ 直接返回
  `get_mime_from_ext(ext)`；无扩展名时用 `infer::get_from_path(asset)?`，结果 `Some(m)` 且
  `m != "text/plain"` → 返回 `m`，否则 `get_mime_from_ext(None)`（`application/octet-stream`）。由此
  有扩展名的路径与 `get_mime_from_ext` 一致；无扩展名文件按内容嗅探。
- `read_ohos_debug_override`（392）：`!override_path.exists()` 改为 `!override_path.is_file()`；存在
  但非文件（目录）→ `tracing::warn!(path = %override_path.display(), "OHOS asset override path exists
  but is not a file; falling back to rawfile")` 并返回 `None`；可读→`Some(bytes)`；读取失败保持告警
  回落。`to_ohos_load_asset_exists`（434-444）保持 `is_file()`，文档说明与 debug override 判定一致。
- 文档：`asset_path` rawfile 不可表示路径说明（`AssetPathError::CannotRepresentAsPath`）、
  `get_asset_root` 返回值语义（OHOS 上返回应用 rawfile 根，不可作为文件系统路径）。
- 无 `allow(dead_code)` 守卫 `ut_asset_resolver_has_no_dead_code_allow` 保持。

### D12. `dioxus` / `devtools` / `native` / `subsecond` / `manganis`

- `packages/dioxus/src/launch.rs`：文档 25-34 改为 `native > desktop > mobile > web > server > liveview`
  并说明各分支条件 feature；`ut_launch_fullstack_url_and_docs_source` 增加断言（生产段文档含该顺序
  且不含旧顺序 `liveview > server > native`）。
- `packages/dioxus/src/lib.rs`（107-113）：补 `dioxus::mobile` 仅在 `mobile` feature 下可用、OHOS
  需 `--no-default-features --features mobile` 的文档；`Cargo.toml` 注释（93-105、126-133）核实保持
  不改。
- `packages/devtools/src/lib.rs`：`connect`（73）缺 endpoint 时 `tracing::debug!("devtools: no
  endpoint configured; skipping connect")`；`connect_subsecond`（88）同样；`connect_at`（101）连接
  失败 `tracing::debug!(%err, "devtools: failed to connect; continuing without devtools")`；
  `apply_changes`（24-26）为公开 API 保持 `.unwrap()` 契约并在文档注明 panic 条件（使用
  `try_apply_changes` 可避免）。测试扩展 `devtools_apply_patch_result_logged_no_panic`：分别提取
  `connect`/`connect_subsecond`/`connect_at` 函数体断言含 `tracing::debug!` 且不含 `.unwrap()`；
  `HotReloadEvent` 文档说明 debug 构建条件。
- `packages/native`：核实 lib.rs 115、dioxus_application.rs 21/69/115 的 `not(target_env = "ohos")`
  保持；`Cargo.toml` 增加注释 hot-reload 默认 feature 在 OHOS 不生效（无 native 后端）；已有测试
  `hot_reload_cfg_excludes_ohos_target_env`（224）保留。
- `packages/subsecond`：新增 `ut_ohos_anchor_guard`（生产段含 `OHOS_ANCHOR_SYMBOL`、
  `__dioxus_subsecond_anchor`，`runtime_main_address` 的 cfg 含 `not(target_env = "ohos")`）；文档
  记录 `dx serve --hot-patch` triple 门控（仅 aarch64/x86_64）与 OHOS 设备 `dlopen` 待真机验证
  （平台限制）。
- `packages/manganis`：既有 FNV-1a 固定向量测试与 `not_available_error` 文案测试保留；新增
  `ut_plugin_hash_source_guard`（`ffi/ohos.rs` 生产段含 FNV-1a offset/prime 常量且不含
  `DefaultHasher`）与 `ut_not_available_error_source_guard`（生产段含 `set_invoker` 文案）；记录
  生成模块 `#![allow(unused_imports, dead_code, non_snake_case)]` 与 `concat!(env!("CARGO_MANIFEST_DIR"),
  "/", ...)` 双斜杠为已论证卫生项（不改行为，注释说明）。

### D13. 08-apis 示例与约定 OHOS 编译命令

- 6 个可跨平台 UI 示例改 `fn app` → `pub fn app`：`file_upload.rs`、`logging.rs`、`on_visible.rs`、
  `read_size.rs`、`control_focus.rs`、`on_resize.rs`。runner `Cargo.toml` 增加
  `dioxus-html = { workspace = true }`（`file_upload.rs` 使用 `dioxus_html::FileData`；
  `on_resize.rs` 的 `dioxus_elements::geometry::euclid::Size2D` 经 `dioxus::prelude` 别名可用）。
- 挂载 6 示例到 runner：`src/examples/mod.rs` 增加 `#[path = "../../../../08-apis/<name>.rs"] pub mod
  <name>;`，`src/views/example.rs` 与 `src/catalog.rs` 注册对应视图（非 OHOS host 按现有跳过机制）；
  不新增 runner 测试 case（保持 34 例）。
- 文档：`shortcut.rs`、`multiwindow.rs`、`notification.rs`、`ssr.rs` 与 6 个新挂载示例的 `//!`
  平台支持说明（desktop/OHOS/mobile 分支、`dioxus::mobile` 与 desktop feature 差异），并写明约定
  OHOS 编译验证命令：
  `cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example <name>`
  （先 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 且
  `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`）。
- 记录未挂载原因：`ssr.rs`（非 UI、stdout 输出）、8 个 desktop-only（`custom_html`、`window_event`、
  `window_focus`、`window_popup`、`window_zoom`、`overlay`、`video_stream`、`wgpu_child_window`）在
  runner 文档/注释中逐项记录原因；根 `Cargo.toml` 的 `required-features` 漂移不由 p4 处理（p2 拥有，
  由 p5 文档收口）。

### D14. runner：可刷新全局状态、report 告警、PDF 目录错误、allow 清理

- `harness/mod.rs`：`BASE_PATH`/`DEVICE` 由 `OnceLock` 改为 `RwLock<Option<...>>`；`set_base_path(path)`
  替换语义（后写覆盖先写）；`base_path()`/`device()` 读锁返回；`init_ability_context` 替换语义；文档
  更新。现有子进程隔离测试保留，新增同进程替换测试（设 A 后设 B，读回 B）。
- `harness/report.rs::append`（35）：序列化失败时 `hilog::warn!`（OHOS）或 `eprintln!`（host）记录
  错误并返回，不 panic；源码守卫断言生产段不含 `let Ok(line) = serde_json::to_string` 后直接
  `return`。`finish`/`ensure_dir`/`clear_ndjson` 保留 warn。
- `tests/webview.rs`：抽取 host 可测 helper `ensure_parent_dir(path: &std::path::Path) ->
  std::io::Result<()>`（父目录存在→`Ok(())`，否则 `std::fs::create_dir_all`）；`pdf_export` 中
  失败返回 `Fail` 结果含路径与错误；新增 UT：父目录不存在→创建成功；父路径为已存在文件→返回
  `Err` 且结果 `Fail` 含路径。
- `allow(dead_code)` 清理：`harness/mod.rs::DEFAULT_TIMEOUT` 改为 `#[cfg(test)]` 或使用点；
  `views/manual.rs::manual_panel_unavailable_message` 的 cfg_attr allow 改为准确 cfg（用于
  `tests/mod.rs` 与 661）；`tests/menu.rs`、`tests/tray.rs` 的 allow 移除（函数已使用）；
  `examples/mod.rs` 的 `#[allow(dead_code)]` 改为 `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]`
  并注释 host 原因；`lib.rs` 模块级 allow 保留并注释理由。
- 新增 `ut_p4_examples_are_adapted_and_mounted`（`tests/mod.rs`）：断言 6 个示例模块存在、`catalog`
  含对应项、`ut_runner_has_34_unique_cases` 保持 34；`ut_manual_cases_have_reasons` 保持 14。

### D15. 过时报告项核实与记录（不重复修复）

- 已在 HEAD 修复/满足：WindowResize（tao §3，属 p3/外部）、subsecond anchor、FFI FNV-1a 与错误
  文案、session cache（`cli-config`，p5）、目录多选（`validate` 已允许 + 测试存在）。
- 过时符号：`resource_dir`/`pre_rendered`/`DesktopDataTransfer` 在 `packages/desktop/src/**` 不存在
  （grep 0 命中），记录为「过时报告项，HEAD 无定义/无需文档」，不新增注释或测试。
- p4 只补 D6/D11/D12 的源码守卫回归测试与注释，不重写实现；在交付说明中列出供 p5 汇总。

## Risks / Trade-offs

- **edits 禁用态影响 hot-patch 流程**（高）：bind 失败后 `edits_path()` 为空且跳过注入，webview 不再
  等待 edits；这是有意降级（原为 panic）。缓解：D2 的 `WryQueue`/`EditWebsocket` 禁用态测试、
  `edits_script()` helper 测试与 `poll_edits_flushed` 立即就绪测试；不改 `app.rs` 调用签名。
- **`asset-resolver` MIME 公开行为变更**（高）：`get_mime_from_ext` 为 `pub fn`；未知扩展/TLD 由
  `text/html; charset=utf-8` 改为 `application/octet-stream`，新增 png/jpg/gif/webp/bmp/avif/txt/xml/
  pdf/mp3/wav/webm/wasm 映射，文本类 charset 保持。缓解：D11 完整 before/after 表 + 精确向量 UT；
  迁移说明：依赖未知扩展自动按 HTML 加载的调用方需显式使用 `.html`/`.htm` 扩展。
- **wasm32 cfg 组合**（中）：`mod web` 与 `read_asset_bytes` web 分支同步门控为
  `all(feature = "web", target_arch = "wasm32")`；需 `cargo check -p dioxus-asset-resolver --features
  native` 与 `--features web --target wasm32-unknown-unknown`（若工具链可用，否则记录）验证。
- **shortcut 哨兵**（中）：`Code::Unidentified` 在部分平台注册会失败（不 panic）；迁移说明：非法
  快捷键字符串由 panic 改为告警+不可触发哨兵，调用方应使用合法字符串。
- **runner 6 示例挂载**（中）：`logging`/`control_focus` 等依赖 runner 已有 dev-deps（`async-std`、
  `dioxus-html`），需 OHOS target 与 host 双 check；不新增 case 以免破坏 34 例断言。
- **p2/p3 并行**（中）：`config.rs` 菜单别名、`notification.rs` 授权 API（p3 D13 要求 vs 插件无 API）、
  `edits.rs` `app.rs` 调用签名均为交接项；若 p2/p3 交付后签名/结论变化，需 PM 协调最小适配，p4 不
  直接改其文件。
- **真机项**（低）：`dlopen` hot-patch、API<26 目录单选、media URI、notification 自动订阅/授权只能
  标注「待真机验证」，不得伪造 PASS。
- **性能**：N/A（roadmap 明确本轮无性能关键路径，不设 benchmark）。

## Test Design

### 测试策略

- host 单元测试优先：纯逻辑/helper/源码守卫（`include_str!` 生产段 `split("#[cfg(test)]").next()`）
  在 host 运行；OHOS 专属分支（`#[cfg(target_env = "ohos")]`）通过 OHOS target check 编译验证与源码
  守卫覆盖。
- 对抗性验证：边界/反例（bind 占用端口、无效快捷键、未知 MIME、非文件覆盖路径、PDF 父路径为文件、
  report 序列化失败注入、wasm32 cfg 组合）。
- 不新增 tokio 依赖；测试中不使用 `tokio::time`/`tokio::spawn`；需要等待用轮询+超时（`futures-timer`
  或 `std::thread::sleep`）。
- 覆盖率：基线 `0ad02b914`，llvm-cov 增量统计 host 可插桩新增/修改生产行，目标 ≥80%；OHOS 专属
  分支列明不插桩。

### Spec → Test 映射表

| 测试 ID | 规格场景 | 类型 | 位置 / 命令 | 预期值（可追溯） |
|---|---|---|---|---|
| T-CFG-1 | config debug_always_on_top 源码守卫 | 源码守卫 | `packages/desktop/src/config.rs::ut_debug_always_on_top_source_guard` | 生产段 `fn debug_always_on_top(` 前 header（自 `/// Decides whether` 起）含 `#[cfg(not(target_env = "ohos"))]` 且不含 `allow(dead_code)` |
| T-CFG-2 | config 真值表（非 OHOS） | UT | `config.rs::ut_debug_always_on_top_matrix`（`#[cfg(not(target_env = "ohos"))]`） | `(true,Some(true),true)`→`None`；`(true,None,true)`→`None`；`(true,Some(false),true)`→`None`；`(false,Some(true),true)`→`Some(true)`；`(false,None,true)`→`Some(true)`；`(false,Some(false),true)`→`Some(false)`；`(false,Some(true),false)`→`None`；`(false,None,false)`→`None`；`(false,Some(false),false)`→`None`（HEAD config.rs:103-110） |
| T-CFG-1b | OHOS target 测试编译 | 命令 | `cargo check -p dioxus-desktop --tests --no-default-features --target aarch64-unknown-linux-ohos`（环境按约定） | 退出码 0；`ut_debug_always_on_top_matrix` 带 `#[cfg(not(target_env = "ohos"))]`，`ut_debug_always_on_top_source_guard` 无 cfg 限制 |
| T-CFG-3 | OHOS no-op 文档 | 源码守卫 | `config.rs::ut_ohos_noop_method_docs` | 生产段 `with_windows_browser_args`/`with_disable_dma_buf_on_wayland` 文档含 `OHOS` 与 `no-op` |
| T-CFG-4 | with_menu allow 门控 | 源码守卫 | `config.rs::ut_with_menu_allow_cfg` | 生产段 `with_menu` 前含 `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`，不含 `#[allow(unused)]` |
| T-EDT-1 | bind 失败进入禁用态 | UT | `edits.rs::ut_start_on_bind_failure_disables`（先 `TcpListener::bind` 占用端口再 `EditWebsocket::start_on(addr)`） | `EditWebsocket::is_enabled() == false`；`create_queue().is_enabled() == false`；`edits_path() == ""`；`required_server_key() == ""`；无 accept 线程启动 |
| T-EDT-2 | 禁用态 send_edits 立即就绪 | UT | `edits.rs::ut_send_edits_disabled_resolves_immediately` | `WryQueue::send_edits()` 后 1s 内 `poll_edits_flushed` 返回 `Ready`，不 panic |
| T-EDT-3 | 正常 bind 启用 | UT | `edits.rs::ut_start_on_success_enables` | `EditWebsocket::is_enabled() == true`；`WryQueue::edits_path()` 以 `ws://127.0.0.1:` 开头且端口 > 0；`required_server_key()` 非空 |
| T-EDT-4 | accept 重启失败降级 | UT | `edits.rs::ut_accept_restart_failure_disables`（以占用的端口调用 `start_server_on` 模拟重启失败路径） | 返回 `Err`；降级后 location 为 port 0；`is_enabled() == false`；不 panic |
| T-EDT-5 | 生产段无 panic | 源码守卫 | `edits.rs::ut_edits_source_no_panic` | 生产段不含 `.expect(` 与 `.unwrap()`（覆盖 WryQueue 131/141、start_server 181-182、accept_loop 249、handle_connection 261/280/286/299/322/364/378/382、EditWebsocket::send_edits 429） |
| T-EDT-6 | edits 注入 helper | UT | `edits.rs::ut_edits_script_disabled_returns_none` | 禁用→`None`；启用→`Some(s)` 且 `s` 含 `waitForRequest`、`edits_path` 与 `required_server_key` |
| T-WEB-1 | 背景色 RGBA 转换 | UT | `webview.rs::ut_ohos_webview_background_rgba_matrix` | `(true,None)`→`Some((0,0,0,0))`；`(true,Some((1,2,3,4)))`→`Some((0,0,0,0))`；`(false,Some((10,20,30,40)))`→`Some((10,20,30,40))`；`(false,None)`→`None` |
| T-WEB-2 | 根/子窗口同口径源码守卫 | 源码守卫 | `webview.rs::ut_root_and_child_background_use_same_helper` | 生产段含 `ohos_webview_background_rgba(` 调用（根 tao/wry 在 `#[cfg(target_env = "ohos")]` 下）与 `ohos_child_background_rgba(`；非 OHOS wry 分支仍为 `cfg.background_color` |
| T-WEB-3 | 过期 allow 清理 | 源码守卫 | `webview.rs::ut_no_stale_unused_allow` | 生产段不含 `#[allow(unused)]` |
| T-WEB-4 | 文档 | 源码守卫 | `webview.rs::ut_devtools_and_protocol_docs` | 生产段含 devtools 远程调试无 UI 与 `tokio_runtime` 说明 |
| T-FD-1 | MIME-only 表 | UT | `file_dialog.rs::ut_accept_to_filters_maps_mime_and_skips_unknown` | D4 全表逐项（如 `image/png`→`"Files"`/`"png"`、`image/jpeg`→`"jpg;jpeg"`、`image/svg+xml`→`"svg"`、`audio/mpeg`→`"mp3"`、`video/mp4`→`"mp4"`、`text/plain`→`"txt"`、`text/html`→`"html;htm"`、`application/pdf`→`"pdf"`、`application/zip`→`"zip"`、`image/avif`→`"avif"`、`image/tiff`→`"tif;tiff"`、`audio/flac`→`"flac"`、`video/quicktime`→`"mov"`、`application/wasm`→`"wasm"`、`text/markdown`→`"md"`）；未知 `application/x-unknown`→`vec![]` 且 warn 1 次消息含 `unsupported MIME type 'application/x-unknown' in accept filter; omitting`；`name == Some("Files")` |
| T-FD-2 | 目录多选 | UT | `file_dialog.rs::ut_open_folder_with_allow_many_validates` / `save_with_allow_many_is_rejected` | OpenFolder+`allow_many`→`Ok(())`；SaveFile+`allow_many`→`Err` 含拒绝文案；负 parent id→`Err` |
| T-FD-3 | media URI 平台限制 | UT | `file_dialog.rs::media_and_non_file_uris_are_dropped` | `media://authority/1`→`None`（或 `Err`，按 HEAD 返回类型）；`file:///data/a.txt`→`Some("/data/a.txt")` |
| T-FD-4 | 无无依据 allow | 源码守卫 | `file_dialog.rs::ut_no_unjustified_dead_code_allow` | 生产段每个 `allow(dead_code)` 均位于 `cfg_attr(not(target_env = "ohos"), ...)` 或 `cfg_attr(not(any(test, target_env = "ohos")), ...)` 且相邻注释说明 host 测试用途 |
| T-FU-1 | MIME 表 | UT | `file_upload.rs::ut_mime_to_extensions_table` | 现有 24 项 + `image/avif`→`["avif"]`、`image/tiff`→`["tif","tiff"]`、`audio/aac`→`["aac"]`、`audio/flac`→`["flac"]`、`audio/mp4`→`["m4a"]`、`video/quicktime`→`["mov"]`、`video/x-msvideo`→`["avi"]`、`video/mpeg`→`["mpeg","mpg"]`、`application/x-tar`→`["tar"]`、`application/x-7z-compressed`→`["7z"]`、`application/vnd.rar`→`["rar"]`、`text/markdown`→`["md"]`、`application/wasm`→`["wasm"]`；未知 `application/x-unknown`→`[]` |
| T-FU-2 | last_modified 缺失 | UT | `file_upload.rs::ut_desktop_file_data_last_modified_missing_returns_zero` | 缺失路径→`0u64`（`last_modified() -> u64`，file_upload.rs:645）不 panic |
| T-FU-3 | 无无依据 allow | 源码守卫 | `file_upload.rs::ut_no_unjustified_allow_in_p2_scope_source`（扩展） | 生产段不含 `#[allow(unused)]`/`#[allow(dead_code)]`；所有 `allow(dead_code)` 位于 `cfg_attr(all(not(target_env = "ohos"), feature = "tokio_runtime"), allow(dead_code))` |
| T-SC-1 | 非法快捷键不 panic | UT（非 OHOS） | `shortcut.rs::ut_invalid_hotkey_string_uses_unidentified` | `"NotAKey"`→`HotKey { id: None, key: Code::Unidentified }`；`"Ctrl+Shift+A"` 解析成功且 `id == Some(1)`（按现有测试值） |
| T-SC-2 | 非 OHOS 无 unwrap | 源码守卫 | `shortcut.rs::ut_non_ohos_into_accelerator_no_unwrap` | 生产段 `impl IntoAccelerator for &str` 块不含 `.unwrap()` |
| T-SC-3 | Pressed-only 文档 | 源码守卫 | `shortcut.rs::ut_ohos_shortcut_pressed_only_source_guard` | 生产段含 `supports_key_release` 返回 `false` 与 `Pressed` 文档 |
| T-AC-1 | Clear 拒绝 | UT/守卫 | `accelerator.rs::ut_clear_key_is_rejected_on_ohos`（保留）+ `ut_clear_doc_source_guard` | Clear 无 keycode；文档含 `Clear` 与拒绝说明 |
| T-AS-1 | autostart 错误原因 | UT/守卫 | `autostart.rs::ut_autostart_does_not_support_programmatic_toggle`（保留）+ `ut_autostart_error_context_source_guard` | `false`；生产段含 `anyhow::Error::new(error).context(` ≥4 次且不含 `anyhow!(error.to_string())`；文档含 `API 21` |
| T-NT-1 | notification 占位 | 源码守卫 | `notification.rs::ut_notification_no_auto_subscribe_doc` | 生产段不含 `requestEnableNotification`/`isNotificationEnabled`/`auto_subscribe`；文档含 `onNewWant`、`p3` 与 `auto-subscribe`/`自动订阅` |
| T-CB-1 | clipboard 文档 | 源码守卫 | `clipboard.rs::ut_clipboard_html_read_doc` | 生产段含 `text/html`、纯文本/HTML 降级说明与 `API 18` |
| T-PR-1 | protocol edits 注入与可观测 | UT/守卫 | `protocol.rs::ut_module_loader_skips_wait_for_request_when_disabled` | 禁用 `WebviewEdits`→返回串不含 `waitForRequest`；启用→含 `waitForRequest`；生产段无过期 `#[allow(unused_variables)]`（精确 cfg 或删除） |
| T-HY-1 | 死代码/allow 清理 | 源码守卫 | `ffi_ohos.rs::ut_no_unjustified_allow`、`mobile_shortcut.rs::ut_no_unjustified_allow`、`url.rs::ut_no_unjustified_allow`、`util.rs::ut_util_allow_reason` | `ffi_ohos.rs`/`url.rs` 生产段不含 `allow(dead_code)`；`mobile_shortcut.rs` 仅 `#![cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]` 且注释含 `ios`/`android`；`util.rs` 仅 `#![cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]` 且注释含 `OHOS` |
| T-HY-2 | 过时符号记录 | 记录 | D15 交付说明：`grep -rn "resource_dir\|pre_rendered\|DesktopDataTransfer" packages/desktop/src` | 0 命中（HEAD 无定义）；不新增注释/测试，结论供 p5 汇总 |
| T-LN-1 | launch_virtual_dom 无 panic | 源码守卫 | `packages/desktop/src/launch.rs::ut_launch_virtual_dom_no_panic` | `launch_virtual_dom` 块不含 `.unwrap()`/`unreachable!`/`assert_ne!`；含 `all(feature = "tokio_runtime", not(target_env = "ohos"))` 与 `launch_virtual_dom_blocking` |
| T-AR-1 | wasm32 门控 | 源码守卫 | `packages/asset-resolver/src/lib.rs::ut_read_asset_bytes_web_branch_requires_wasm32` + `ut_asset_path_web_branch_requires_wasm32` | 生产段 `mod web` 与 `read_asset_bytes` web 分支 cfg 含 `target_arch = "wasm32"`；`asset_path` cfg 含 `all(feature = "web", target_arch = "wasm32")` |
| T-AR-2 | read_asset_bytes 既有 | UT | `asset-resolver/src/lib.rs::ut_read_asset_bytes_reads_temp_file_without_tokio_runtime` / `ut_read_asset_bytes_missing_returns_io_not_found` | 读临时文件成功；缺失→`ErrorKind::NotFound` |
| T-AR-3 | web.rs 无 panic | 源码守卫 | `asset-resolver/src/web.rs::ut_web_source_no_panic` | 生产段不含 `unwrap()`/`unreachable!`；`from_js_value` 返回 `WebAssetResolveError`；`window()` 为 `None` 返回错误 |
| T-AR-4 | OHOS MIME 表 | UT | `asset-resolver/src/native.rs::ut_get_mime_from_ext_ohos_table` | D11 表逐项：`js`/`mjs`→`text/javascript; charset=utf-8`、`css`→`text/css; charset=utf-8`、`json`→`application/json; charset=utf-8`、`svg`→`image/svg+xml; charset=utf-8`、`html`/`htm`→`text/html; charset=utf-8`、`bin`→`application/octet-stream`、`csv`→`text/csv`、`ico`→`image/vnd.microsoft.icon`、`jsonld`→`application/ld+json`、`rtf`→`application/rtf`、`mp4`→`video/mp4`、`png`→`image/png`、`jpg`/`jpeg`→`image/jpeg`、`gif`→`image/gif`、`webp`→`image/webp`、`bmp`→`image/bmp`、`avif`→`image/avif`、`txt`→`text/plain; charset=utf-8`、`xml`→`application/xml`、`pdf`→`application/pdf`、`mp3`→`audio/mpeg`、`wav`→`audio/wav`、`webm`→`video/webm`、`wasm`→`application/wasm`、`unknownext`→`application/octet-stream`、`None`→`application/octet-stream` |
| T-AR-5 | 路径/扩展一致 | UT（临时文件 fixture） | `native.rs::ut_get_mime_from_path_matches_ext_table` | 在临时目录创建 `a.png`、`a.js`、`a.css`、`a.html`、`a.unknownext`（任意字节）与无扩展名 `noext_png`（PNG 魔数）与 `noext_txt`（`b"hello"`）：`get_mime_from_path(a.png)`==`get_mime_from_ext(Some("png"))` 等逐项相等；`noext_png`→`image/png`；`noext_txt`→`application/octet-stream` |
| T-AR-6 | debug 覆盖判定 | UT | `native.rs::ut_read_ohos_debug_override_*` | 缺失→`None` 无 warn；目录→`None` + warn 1 次含 `not a file`；可读→`Some(b"hi")`；读取失败→warn 回落 |
| T-AR-7 | 无 dead_code allow | 源码守卫 | `native.rs::ut_asset_resolver_has_no_dead_code_allow`（保留） | `lib.rs`/`web.rs`/`native.rs`/`util.rs` 生产段不含 `allow(dead_code)` |
| T-AR-8 | rawfile/`get_asset_root` 文档 | 源码守卫 | `lib.rs::ut_asset_path_rawfile_doc` + `native.rs::ut_get_asset_root_doc` | `lib.rs` 生产段 `asset_path` 文档含 `CannotRepresentAsPath`；`native.rs` 生产段 `get_asset_root` 文档含 `rawfile` |
| T-DX-1 | launch 优先级文档 | 源码守卫 | `packages/dioxus/src/launch.rs::ut_launch_priority_doc_matches_code` | 生产段含 `native > desktop > mobile > web > server > liveview` 且不含 `liveview > server > native` |
| T-DX-2 | mobile gating 文档 | 源码守卫 | `packages/dioxus/src/lib.rs::ut_mobile_feature_gating_doc` | 文档含 `--no-default-features --features mobile` 与 `mobile` feature |
| T-DT-1 | devtools 可观测 | UT/守卫 | `packages/devtools/src/lib.rs::devtools_apply_patch_result_logged_no_panic`（扩展） | 分别提取 `connect`/`connect_subsecond`/`connect_at` 函数体：含 `tracing::debug!` 且不含 `.unwrap()`；`apply_changes` 文档含 panic 说明；`HotReloadEvent` 文档含 `debug` |
| T-NA-1 | native hot-reload 守卫 | 源码守卫 | `packages/native/src/lib.rs::hot_reload_cfg_excludes_ohos_target_env`（保留） | 4 处 hot-reload cfg 含 `not(target_env = "ohos")` |
| T-NA-2 | native Cargo 注释 | 源码守卫 | `packages/native/Cargo.toml` 注释 + `packages/native/src/lib.rs::ut_native_cargo_hot_reload_comment` | `Cargo.toml` 注释含 `OHOS` 与 `hot-reload`/`hot_reload` |
| T-SS-1 | subsecond anchor 守卫 | 源码守卫 | `packages/subsecond/subsecond/src/lib.rs::ut_ohos_anchor_guard` | 生产段含 `OHOS_ANCHOR_SYMBOL`/`__dioxus_subsecond_anchor`；`runtime_main_address` 的 cfg 含 `not(target_env = "ohos")` |
| T-SS-2 | 平台限制记录 | 源码守卫 | `packages/subsecond/subsecond/src/lib.rs::ut_ohos_hot_patch_limit_doc` | 生产段文档含 `hot-patch`、`aarch64` 与 `待真机验证`（或 `pending device`） |
| T-MG-1 | manganis 守卫 | 源码守卫 | `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs`（既有向量）+ `ut_plugin_hash_source_guard` | 生产段含 FNV-1a offset/prime 常量且不含 `DefaultHasher`；`not_available_error` 生产段含 `set_invoker`（`ut_not_available_error_source_guard`） |
| T-MG-2 | 卫生项记录 | 源码守卫 | `packages/manganis/manganis-macro/src/ffi/ohos.rs::ut_generated_allow_and_path_doc` | 生产段注释含 `allow(unused_imports, dead_code, non_snake_case)` 理由与 `CARGO_MANIFEST_DIR` 双斜杠说明 |
| T-EX-1 | 示例 pub app 与挂载 | 源码守卫/UT | `examples/ohos/example-ohos-runner/src/tests/mod.rs::ut_p4_examples_are_adapted_and_mounted` | 6 模块存在、`catalog` 含对应项、`examples/08-apis/<name>.rs` 生产段含 `pub fn app` |
| T-EX-2 | 示例平台文档 | 源码守卫 | `tests/mod.rs::ut_p4_examples_have_platform_docs` | 10 个文件（`shortcut.rs`、`multiwindow.rs`、`notification.rs`、`ssr.rs` + 6 挂载示例）的 `//!` 文档均含 `OpenHarmony`（或 `OHOS`）、`--no-default-features --features mobile` 与 `aarch64-unknown-linux-ohos` |
| T-EX-3 | 34 例保持 | UT | `tests/mod.rs::ut_runner_has_34_unique_cases` / `ut_manual_cases_have_reasons` | 34 个唯一 case id；14 个 manual 原因 |
| T-EX-4 | 未挂载原因记录 | 源码守卫 | `examples/ohos/example-ohos-runner/src/catalog.rs::ut_unmounted_examples_have_reasons` | runner 文档/注释含 `ssr` 与 8 个 desktop-only 示例名（`custom_html`、`window_event`、`window_focus`、`window_popup`、`window_zoom`、`overlay`、`video_stream`、`wgpu_child_window`）及 `non-UI`/`desktop-only` 原因 |
| T-EX-5 | OHOS 示例检查 | 命令 | 对 6 示例逐条执行 `cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example <name>` | 6 条命令退出码 0 |
| T-RN-1 | BASE_PATH/DEVICE 可刷新 | UT | `harness/mod.rs::ut_base_path_and_device_refresh` | 设 A 后设 B，`base_path()` 读回 B；`device()` 替换后返回新值 |
| T-RN-2 | report 序列化失败告警 | 源码守卫 | `harness/report.rs::ut_report_append_no_silent_drop` | 生产段不含 `let Ok(line) = serde_json::to_string` 后直接 `return`；含 `hilog::warn!` 或 `eprintln!` |
| T-RN-3 | PDF 目录创建错误 | UT | `tests/webview.rs::ut_ensure_parent_dir_creates_missing` / `ut_ensure_parent_dir_file_path_errors` | 不存在父目录→`Ok(())` 且目录存在；父路径为已存在文件→`Err`，`pdf_export` 返回 `Fail` 含路径 |
| T-RN-4 | allow 清理 | 源码守卫 | `harness/mod.rs::ut_runner_allow_cleanup` | 生产段无裸 `#[allow(dead_code)]`/`#[allow(unused)]`；仅保留带注释的 `cfg_attr(not(target_env = "ohos"), allow(dead_code))`（`examples/mod.rs`/`lib.rs`） |

### 测试基础设施与命令

- 环境（PowerShell）：`. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；
  `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；
  同一时刻只跑一条 cargo 命令。
- host 门控：`powershell -NoProfile -ExecutionPolicy Bypass -File D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`。
- 单元测试：`cargo test -p dioxus-desktop`（host；OHOS 专属以源码守卫 + OHOS check 覆盖）、
  `cargo test -p dioxus-asset-resolver --features native`、`cargo test -p dioxus`、
  `cargo test -p dioxus-devtools`、`cargo test -p manganis-macro -p manganis`、
  `cargo test -p subsecond`、`cargo test -p dioxus-native`、runner host 测试
  `cargo test --manifest-path examples/ohos/example-ohos-runner/Cargo.toml`。
- OHOS 示例检查（约定命令）：
  `cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example <name>`
  覆盖 `shortcut`、`multiwindow`、`notification`、`file_upload`、`logging`、`on_visible`、`read_size`、
  `control_focus`、`on_resize`。
- clippy：`cargo clippy --all-targets -- -D warnings`（相关 crate）。
- 覆盖率：llvm-cov 增量，基线 `0ad02b914`，目标 ≥80% host 可插桩增量行。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
