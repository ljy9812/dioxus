# Tasks — ohos-adaptation-fixes-r6-p4

> 约定：每组先写测试/源码守卫（红灯），再实现/修改（绿灯），最后运行对应宿主测试与检查。
> 路径相对 `D:\xuqiu\dioxus-ohos\dioxus`。环境：Windows PowerShell；OHOS target 命令前先
> `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 且
> `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；
> 主仓门控 `D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`；同一时刻只跑一条 cargo/dx 命令。
> 安全约束：不触碰 `D:\xuqiu\dioxus-ohos\signing\`；不提交 `.mcp.json`/`.cargo/config.toml`；
> 不 push；仅本地提交。
> 范围约束：只改 `packages/desktop/src/**`（除 p2/p3 文件）、`packages/{asset-resolver,dioxus,
> devtools,native,subsecond,manganis}/**`、`examples/08-apis/**`（除 `custom_menu.rs`/
> `multiwindow_with_tray_icon.rs`）、`examples/ohos/example-ohos-runner/**`；不改 p2/p3 文件、
> `packages/cli/**`、`packages/cli-config/**`、根 `Cargo.toml`、`patches/**`、`.github/**`、
> `deps-tauri3/**`、`deps-eulogize/**`、notes 文档。
> 源码守卫约定：`include_str!` 读取源码后先 `split("#[cfg(test)]").next()` 只取生产段；测试文件
> 自身或文档用拼装 needle。
> 真机/平台限制项如实标注「待真机验证」，不得伪造 PASS。
> 覆盖率口径：基线 `0ad02b914`，llvm-cov 增量统计 host 可插桩新增/修改生产行，目标 ≥80%。

## 1. config.rs 测试 cfg 与 OHOS no-op 文档（D1）

- [x] 1.1 在 `packages/desktop/src/config.rs` 先写 `ut_debug_always_on_top_source_guard`（生产段定位 `fn debug_always_on_top(` 回看 `/// Decides whether` header 含 `#[cfg(not(target_env = "ohos"))]`、不含 `allow(dead_code)`）、`ut_ohos_noop_method_docs`（`with_windows_browser_args`/`with_disable_dma_buf_on_wayland` 文档含 `OHOS` 与 `no-op`）、`ut_with_menu_allow_cfg`（`with_menu` 前为 `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`，无 `#[allow(unused)]`）；把 `ut_debug_always_on_top_matrix` 标为 `#[cfg(not(target_env = "ohos"))]` 并保持 9 组 HEAD 真值断言（`(false, None, true) → Some(true)` 等）；验证 `cargo test -p dioxus-desktop config::` 先红灯 — anchor: packages/desktop/src/config.rs::ut_debug_always_on_top_source_guard
- [x] 1.2 更新 `config.rs`：`with_windows_browser_args`/`with_disable_dma_buf_on_wayland` 补 OHOS no-op 文档；`with_menu` 的 `#[allow(unused)]` 改为 `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`；验证 1.1 全绿 — anchor: packages/desktop/src/config.rs::with_menu, packages/desktop/src/config.rs::with_disable_dma_buf_on_wayland
- [x] 1.3 执行 OHOS target 测试编译检查 `cargo check -p dioxus-desktop --tests --no-default-features --target aarch64-unknown-linux-ohos`；核实 `with_menu`/`DioxusMenu` 与 p2 类型别名兼容（只读消费，不改 p2 文件），不兼容则记录为 p2 交接项上报 PM — anchor: packages/desktop/src/config.rs::with_menu

## 2. edits.rs 无 panic 降级（D2）

- [x] 2.1 在 `packages/desktop/src/edits.rs` 先写：`ut_start_on_bind_failure_disables`（占用端口→`EditWebsocket::is_enabled() == false`、`create_queue().is_enabled() == false`、`edits_path() == ""`、`required_server_key() == ""`）、`ut_send_edits_disabled_resolves_immediately`（`WryQueue::send_edits()` 后 ≤1s `poll_edits_flushed` 为 `Ready`）、`ut_start_on_success_enables`（`ws://127.0.0.1:` 开头、端口 > 0、key 非空）、`ut_accept_restart_failure_disables`（占用的端口调用 `start_server_on` → `Err`；降级 port 0、`is_enabled() == false`、不 panic）、`ut_edits_source_no_panic`（生产段不含 `.expect(`/`.unwrap()`）、`ut_edits_script_disabled_returns_none`（禁用→`None`；启用→`Some` 含 `waitForRequest`/`edits_path`/`required_server_key`）；验证红灯 — anchor: packages/desktop/src/edits.rs::ut_start_on_bind_failure_disables
- [x] 2.2 实现 `start_server_on(addr: SocketAddr) -> io::Result<(ServerLocation, TcpListener)>`、`start_server() -> io::Result<...>`、`EditWebsocket::start_on(addr) -> Self`（bind 失败 `tracing::error!` 返回禁用态，`ServerLocation { port: 0, client_key: [0; KEY_SIZE], server_key: [0; KEY_SIZE] }` 且不启动线程）、`EditWebsocket::is_enabled()`、`WryQueue::is_enabled()`/`edits_script()`；`EditWebsocket::start() -> Self` 签名不变（`app.rs:92` 与 `webview.rs:971` 不改） — anchor: packages/desktop/src/edits.rs::start_server_on
- [x] 2.3 修改 `WryQueue::edits_path()`/`required_server_key()`（锁中毒容错、port 0 返回空串）、`WryQueue::send_edits()`（禁用时已完成 oneshot）、`accept_loop`（重启失败转 port 0、通知并退出线程）、`handle_connection`（261/280/286/299/322/364/378/382 去 panic：锁容错、不可失败响应构造、send/queue 失败 warn 跳过）、`EditWebsocket::send_edits`（429 锁容错）；验证 2.1 全绿 — anchor: packages/desktop/src/edits.rs::handle_connection
- [x] 2.4 在 `protocol.rs::module_loader` 与 `webview.rs:748-752` 接入 `wry_queue.edits_script()`：`Some(script)` 注入，`None` 跳过并 `tracing::debug!`；验证 `cargo test -p dioxus-desktop` 相关用例 — anchor: packages/desktop/src/protocol.rs::module_loader

## 3. webview.rs 背景色一致性与文档（D3）

- [x] 3.1 在 `packages/desktop/src/webview.rs` 先写 `ut_ohos_webview_background_rgba_matrix`（`(true,None)`→`Some((0,0,0,0))`、`(true,Some((1,2,3,4)))`→`Some((0,0,0,0))`、`(false,Some((10,20,30,40)))`→`Some((10,20,30,40))`、`(false,None)`→`None`）、`ut_root_and_child_background_use_same_helper`、`ut_no_stale_unused_allow`、`ut_devtools_and_protocol_docs`；验证红灯 — anchor: packages/desktop/src/webview.rs::ut_ohos_webview_background_rgba_matrix
- [x] 3.2 新增 `ohos_webview_background_rgba(transparent: bool, background_color: Option<(u8, u8, u8, u8)>) -> Option<(u8, u8, u8, u8)>`（只读复用 `window_ops::background_color_argb`/`argb_to_rgba`）；仅在 `#[cfg(target_env = "ohos")]` 下：根 tao（`cfg.window.window.transparent` + `cfg.background_color`）与根/子窗口 wry 使用该 helper，非 OHOS 保持 `cfg.background_color`；移除 `SynchronousEventResponse::new` 过期 `#[allow(unused)]`；补 devtools 远程调试无 UI 与 `tokio_runtime` 自定义协议说明；验证 3.1 全绿 — anchor: packages/desktop/src/webview.rs::try_new

## 4. file_dialog.rs MIME/目录多选/media（D4）

- [x] 4.1 在 `packages/desktop/src/file_dialog.rs` 扩展 `ut_accept_to_filters_maps_mime_and_skips_unknown` 精确向量（D4 全表逐项 + 未知 `application/x-unknown`→`vec![]` 且 warn 1 次；`name == Some("Files")`）、保留 `ut_open_folder_with_allow_many_validates`/`save_with_allow_many_is_rejected`、扩展 `media_and_non_file_uris_are_dropped`、新增 `ut_no_unjustified_dead_code_allow`；验证红灯 — anchor: packages/desktop/src/file_dialog.rs::accept_to_filters
- [x] 4.2 扩展 `accept_to_filters`/`mime_to_extensions` MIME-only 表（D4 列表：png/jpg;jpeg/gif/webp/bmp/avif/tif;tiff、mp3/wav/ogg/aac/flac/m4a、mp4/webm/mov/avi/mpeg;mpg、txt/html;htm/css/csv/xml/md/json/pdf/rtf、zip/gz/tar/7z/rar/wasm）；保持固定名 `Files`；补目录多选 API26+/API<26 边界注释与 media URI 平台限制文档；清理无依据 `allow(dead_code)` 为精确 cfg 并注释；验证 4.1 全绿 — anchor: packages/desktop/src/file_dialog.rs::validate

## 5. file_upload.rs MIME 与 metadata（D5）

- [x] 5.1 在 `packages/desktop/src/file_upload.rs` 扩展 `ut_mime_to_extensions_table`（D5 全表 + 未知 `application/x-unknown`→`[]`）与新增 `ut_desktop_file_data_last_modified_missing_returns_zero`（→`0u64`）、扩展 `ut_no_unjustified_allow_in_p2_scope_source`；验证红灯 — anchor: packages/desktop/src/file_upload.rs::mime_to_extensions
- [x] 5.2 扩展 `mime_to_extensions` 表；补 `last_modified` 缺失→0 文档；核实 allow 仅为 `cfg_attr(all(not(target_env = "ohos"), feature = "tokio_runtime"), allow(dead_code))`；验证 5.1 全绿 — anchor: packages/desktop/src/file_upload.rs::mime_to_extensions

## 6. shortcut / accelerator / autostart / notification / clipboard（D6–D9）

- [x] 6.1 `shortcut.rs` 先写非 OHOS `ut_invalid_hotkey_string_uses_unidentified`（`"NotAKey"`→`HotKey { id: None, key: Code::Unidentified }`、`"Ctrl+Shift+A"` 解析成功）、`ut_non_ohos_into_accelerator_no_unwrap`、`ut_ohos_shortcut_pressed_only_source_guard`；验证红灯 — anchor: packages/desktop/src/shortcut.rs::accelerator
- [x] 6.2 修改非 OHOS `IntoAccelerator for &str` 为 `match HotKey::from_str(self)` + `tracing::warn!` + `HotKey::new(None, Code::Unidentified)`；保留 OHOS 模型与 Pressed-only 文档；验证 6.1 全绿 — anchor: packages/desktop/src/shortcut.rs::accelerator
- [x] 6.3 `accelerator.rs` 核实 `ut_clear_key_is_rejected_on_ohos` 并补 `ut_clear_doc_source_guard`；`autostart.rs` 扩展 `ut_autostart_does_not_support_programmatic_toggle` 并新增 `ut_autostart_error_context_source_guard`，实现 `anyhow::Error::new(error).context(...)`（`client`/`enable`/`disable`/`is_enabled` 4 处）；验证通过 — anchor: packages/desktop/src/autostart.rs::client
- [x] 6.4 `notification.rs` 补文档引用 p3 D13（`onNewWant`、不支持自动订阅、显式授权由 bridge publish 处理、授权 API 为 PM 交接项）与 `ut_notification_no_auto_subscribe_doc`；`clipboard.rs` 补 HTML 读语义文档与 `ut_clipboard_html_read_doc`；验证通过 — anchor: packages/desktop/src/notification.rs::parse_response, packages/desktop/src/clipboard.rs::read_html

## 7. protocol.rs、desktop launch.rs 与死代码清理（D10）

- [x] 7.1 在 `protocol.rs` 先写 `ut_module_loader_skips_wait_for_request_when_disabled` 与生产段无过期 `#[allow(unused_variables)]` 守卫；在 `desktop/src/launch.rs` 写 `ut_launch_virtual_dom_no_panic`（`launch_virtual_dom` 块不含 `.unwrap()`/`unreachable!`/`assert_ne!`，含 `all(feature = "tokio_runtime", not(target_env = "ohos"))` 与 `launch_virtual_dom_blocking`）；验证红灯 — anchor: packages/desktop/src/protocol.rs::module_loader, packages/desktop/src/launch.rs::launch_virtual_dom
- [x] 7.2 修改 `protocol.rs`（禁用跳过注入、精确 cfg allow、错误路径 `tracing::warn!`）与 `launch.rs::launch_virtual_dom`（精确 cfg 门控、current-thread 改 error+blocking、`Builder::build()` match 失败 error+blocking、删 `unreachable!`）；验证 7.1 全绿 — anchor: packages/desktop/src/launch.rs::launch_virtual_dom
- [x] 7.3 清理 `ffi_ohos.rs`（删 `cfg_attr(not(test), allow(dead_code))`）、`mobile_shortcut.rs`（去 `#![allow(unused)]`，改 `#![cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]` + 注释）、`url.rs::spawn`（精确 `#[cfg(any(test, target_env = "ohos"))]` 或 `#[cfg(test)]`，按调用点 grep 固定）、`util.rs`（保留并确认 `OHOS` 注释）；各文件加源码守卫；验证通过 — anchor: packages/desktop/src/ffi_ohos.rs::build_ohos_ffi_invoker, packages/desktop/src/mobile_shortcut.rs::app, packages/desktop/src/url.rs::spawn

## 8. asset-resolver（D11）

- [x] 8.1 在 `packages/asset-resolver/src/lib.rs` 先写 `ut_read_asset_bytes_web_branch_requires_wasm32` 与 `ut_asset_path_web_branch_requires_wasm32`；`web.rs` 写 `ut_web_source_no_panic`；`native.rs` 写 `ut_get_mime_from_ext_ohos_table`（D11 全表 26 项 + 未知/None）、`ut_get_mime_from_path_matches_ext_table`（临时文件 fixture：`a.png`/`a.js`/`a.css`/`a.html`/`a.unknownext` + 无扩展名 `noext_png`/`noext_txt`）、`lib.rs::ut_asset_path_rawfile_doc` + `native.rs::ut_get_asset_root_doc`、更新 `ut_read_ohos_debug_override_*`（目录→warn 含 `not a file`、缺失静默、可读返回字节）；验证红灯 — anchor: packages/asset-resolver/src/lib.rs::read_asset_bytes
- [x] 8.2 修改 `lib.rs`（`mod web` 与 `read_asset_bytes` web 分支 `all(feature = "web", target_arch = "wasm32")`，保留 `#[allow(unused)]` 并注释）；`web.rs`（去 `unwrap()`/`unreachable!`）；`native.rs`（D11 扩展名表、`get_mime_from_path` 带扩展名走表/无扩展名走 `infer`、`read_ohos_debug_override` 用 `is_file()` + `not a file` warn、补 rawfile/`get_asset_root` 文档）；验证 8.1 与既有测试全绿 — anchor: packages/asset-resolver/src/native.rs::get_mime_from_ext, packages/asset-resolver/src/native.rs::get_mime_from_path, packages/asset-resolver/src/native.rs::read_ohos_debug_override, packages/asset-resolver/src/web.rs::resolve_web_asset

## 9. dioxus / devtools / native / subsecond / manganis（D12）

- [x] 9.1 `packages/dioxus/src/launch.rs` 先写 `ut_launch_priority_doc_matches_code`；`lib.rs` 写 `ut_mobile_feature_gating_doc`；`devtools/src/lib.rs` 扩展 `devtools_apply_patch_result_logged_no_panic`（分别提取 `connect`/`connect_subsecond`/`connect_at` 函数体断言含 `tracing::debug!` 且不含 `.unwrap()`；`apply_changes` 文档含 panic 说明）；验证红灯 — anchor: packages/dioxus/src/launch.rs::launch, packages/dioxus/src/lib.rs::mobile
- [x] 9.2 修正 `launch.rs` 优先级文档为 `native > desktop > mobile > web > server > liveview`；`lib.rs` 补 `dioxus::mobile` gating 与约定命令文档；`devtools` 在 `connect`/`connect_subsecond`/`connect_at` 补 `tracing::debug!`，`apply_changes` 文档注明 panic 条件，`HotReloadEvent` 文档说明 debug 条件；验证 9.1 全绿 — anchor: packages/dioxus/src/launch.rs::launch, packages/devtools/src/lib.rs::connect
- [x] 9.3 核实 `packages/native`（`hot_reload_cfg_excludes_ohos_target_env` 保留 + `Cargo.toml` 注释 + `ut_native_cargo_hot_reload_comment`）、`packages/subsecond`（新增 `ut_ohos_anchor_guard`、`ut_ohos_hot_patch_limit_doc`）、`packages/manganis`（新增 `ut_plugin_hash_source_guard`、`ut_not_available_error_source_guard`、`ut_generated_allow_and_path_doc`）；验证 `cargo test -p dioxus-native -p subsecond -p manganis-macro -p manganis` 全绿 — anchor: packages/subsecond/subsecond/src/lib.rs::runtime_main_address, packages/manganis/manganis-macro/src/ffi/ohos.rs::plugin_hash_for

## 10. 08-apis 示例与 runner 挂载（D13）

- [x] 10.1 在 `examples/ohos/example-ohos-runner/src/tests/mod.rs` 先写 `ut_p4_examples_are_adapted_and_mounted`（6 模块存在、`catalog` 含项、`pub fn app`）、`ut_p4_examples_have_platform_docs`（10 文件文档含 `OpenHarmony`/`OHOS`、`--no-default-features --features mobile`、`aarch64-unknown-linux-ohos`）；验证红灯 — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs::ut_p4_examples_are_adapted_and_mounted
- [x] 10.2 6 个示例（`file_upload.rs`、`logging.rs`、`on_visible.rs`、`read_size.rs`、`control_focus.rs`、`on_resize.rs`）改 `pub fn app`；runner `Cargo.toml` 加 `dioxus-html = { workspace = true }`；`examples/mod.rs`/`views/example.rs`/`catalog.rs` 挂载 6 示例（不新增 case，保持 34 例）；验证 10.1 与 `ut_runner_has_34_unique_cases` 全绿 — anchor: examples/08-apis/file_upload.rs::app, examples/ohos/example-ohos-runner/src/catalog.rs::EXAMPLES
- [x] 10.3 为 `shortcut.rs`、`multiwindow.rs`、`notification.rs`、`ssr.rs` 与 6 个挂载示例补平台支持文档与约定 OHOS 编译命令；在 runner 文档/注释记录 `ssr` 与 8 个 desktop-only 示例未挂载原因并加 `ut_unmounted_examples_have_reasons`；按约定命令对 6 示例执行 OHOS target `cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example <name>`；验证 10.1 全绿 — anchor: examples/08-apis/shortcut.rs::main, examples/08-apis/ssr.rs::main, examples/ohos/example-ohos-runner/src/catalog.rs::EXAMPLES

## 11. runner 修复（D14）

- [x] 11.1 在 `examples/ohos/example-ohos-runner/src/harness/mod.rs` 先写 `ut_base_path_and_device_refresh`；`harness/report.rs` 写 `ut_report_append_no_silent_drop`；`tests/webview.rs` 写 `ut_ensure_parent_dir_creates_missing`/`ut_ensure_parent_dir_file_path_errors`；`harness/mod.rs` 写 `ut_runner_allow_cleanup`；验证红灯 — anchor: examples/ohos/example-ohos-runner/src/harness/mod.rs::set_base_path
- [x] 11.2 `BASE_PATH`/`DEVICE` 改 `RwLock<Option<...>>` 替换语义（`set_base_path`/`init_ability_context`）；`report::append` 序列化失败告警（hilog/eprintln）；抽取 `ensure_parent_dir` helper 并让 `pdf_export` 目录创建失败返回 `Fail` 含路径与错误；清理 `DEFAULT_TIMEOUT`/`manual_panel_unavailable_message`/`tests/menu.rs`/`tests/tray.rs`/`examples/mod.rs`/`lib.rs` 的 allow 为精确 cfg 或删除并注释；验证 11.1 与既有 runner 测试全绿 — anchor: examples/ohos/example-ohos-runner/src/harness/report.rs::append, examples/ohos/example-ohos-runner/src/tests/webview.rs::pdf_export

## 12. 收尾：过时项记录与门控（D15）

- [x] 12.1 核实过时报告项（WindowResize、subsecond anchor、FFI hash/文案、session cache、目录多选、
  `resource_dir`/`pre_rendered`/`DesktopDataTransfer` 在 HEAD 无定义）并记录结论供 p5 汇总（不改已修复实现） — anchor: packages/desktop/src/file_dialog.rs::validate
- [x] 12.2 运行门控并记录结果：`scripts/host-check.ps1`；`cargo test -p dioxus-desktop`；`cargo test -p dioxus-asset-resolver --features native`；`cargo test -p dioxus -p dioxus-devtools -p dioxus-native -p subsecond -p manganis-macro -p manganis`；runner host 测试；6 示例 OHOS target check；`cargo clippy --all-targets -- -D warnings`（相关 crate）；llvm-cov 增量覆盖率报告（基线 `0ad02b914`，目标 ≥80%） — anchor: packages/desktop/src/edits.rs::start_on
- [x] 12.3 对抗性自审并补反例测试：bind 端口占用、无效快捷键、未知 MIME、非文件覆盖路径、PDF 父路径为文件、report 序列化失败、wasm32 cfg 组合、目录多选/过滤边界；记录「待真机验证」项（hot-patch dlopen、API<26 目录单选、media URI、notification 自动订阅/授权） — anchor: packages/asset-resolver/src/native.rs::get_mime_from_path
