# Tasks — Phase 2: 主仓桌面/资源/FFI/示例修复

设计依据：`design.md`（决策 D1–D17）与 `specs/`。每组任务先写测试、后写实现；测试命令在构建前检查 `Get-Process cargo,rustc,link` 空闲且单并发运行。`anchor: <path>::<fn>` 指向函数级锚点。

约束提醒（实现时）：
- 不修改 `deps-tauri3/**`、`packages/cli/src/build/{builder.rs,request.rs,ohos_deploy.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、`packages/cli/src/cli/ohos_scaffold.rs`、`packages/cli/src/serve/runner.rs`、`scripts/**`、`examples/ohos/hello-ohos/**`；对 tao `WindowBuilder::with_background_color` 与 wry JS 桥仅只读依赖。
- 不修改 `D:\xuqiu\dioxus-ohos\signing\**`；不提交 `.cargo/config.toml`、`.mcp.json`；仅本地提交，不 push。
- 不解除 runner menu/tray 的 `cfg(all(target_env = "ohos", feature = "autotest"))` 门控（release hook 扫描禁止相关符号）；`menu.visible` 真实实现保持 `#[cfg(target_env = "ohos")]`。
- 禁止新增 `unwrap()/expect()` panic 面；每组完成后运行该组测试并记录增量覆盖率（目标：host 可插桩新增/修改生产行 ≥80%，manganis 用 `--lib --tests`）。
- `cargo test` 只接受一个 TESTNAME filter；同组多 filter 命令逐条运行。
- 单元测试命令默认 `cargo test -p dioxus-desktop --lib <filter>`（其他 crate 相应替换 `-p`）。

## 1. QueryResult 反序列化失败回错

- [x] 1.1 先写测试：`query::tests::ut_parse_query_result_and_id_extraction`、`query::tests::ut_fail_delivers_error_to_pending_query`、`query::tests::ut_handle_query_result_invalid_with_and_without_id`、`query::tests::ut_handle_query_result_valid_sends_result`（非法样例 `{"id":7,"method":"bogus"}`；缺 id 样例 `{"method":"bogus"}`；合法样例 `{"id":7,"data":{"method":"return","data":1}}`）。`anchor: packages/desktop/src/query.rs::tests`
- [x] 1.2 在 `query.rs` 新增 `parse_query_result`、`query_result_id`、`QueryEngine::fail` 与 `handle_query_result`；`app.rs::handle_query_msg` 委托 `crate::query::handle_query_result(&view.desktop_context.query, msg.params())`，无 id 记录 `tracing::warn!`，无 pending 记录 `tracing::debug!`，不 panic。`anchor: packages/desktop/src/query.rs::parse_query_result`、`anchor: packages/desktop/src/query.rs::query_result_id`、`anchor: packages/desktop/src/query.rs::fail`、`anchor: packages/desktop/src/query.rs::handle_query_result`、`anchor: packages/desktop/src/app.rs::handle_query_msg`
- [x] 1.3 运行 `cargo test -p dioxus-desktop --lib query::tests`；记录本组增量覆盖率目标 ≥90%。

## 2. 快捷键注销失败回滚

- [x] 2.1 在 `shortcut.rs` 的 `ohos_model` 测试模块先写：`ut_release_entry_with_rollback_success`、`ut_release_entry_rollback_restores_monitor`、`ut_release_entry_rollback_failure_keeps_retryable_none`、`ut_release_entry_none_monitor_restores_and_releases`、`ut_release_entry_none_monitor_restore_failure`、`ut_release_entry_unknown_id_not_registered`（fake monitor/spec/闭包）。`anchor: packages/desktop/src/shortcut.rs::tests`
- [x] 2.2 在 `ohos_model` 新增 `PendingMonitor<M, S>` 与 `release_entry_with_rollback`（按 D2 算法，含 `None` 条目恢复与回滚失败保留 `None`+原 spec、`tracing::error!`）；`ohos_runtime::MonitorBackend` 改用 `PendingMonitor<HotkeyMonitor, HotkeySpec>` 并委托 helper。`anchor: packages/desktop/src/shortcut.rs::release_entry_with_rollback`、`anchor: packages/desktop/src/shortcut.rs::MonitorBackend`
- [x] 2.3 运行 `cargo test -p dioxus-desktop --lib shortcut`；记录本组增量覆盖率目标 ≥90%。

## 3. 图标按请求尺寸缩放

- [x] 3.1 在 `default_icon.rs` 先写：`ut_resize_rgba_image_scales_to_requested_size`、`ut_resize_rgba_image_preserves_size_when_none`、`ut_resize_rgba_image_rejects_zero_dimension`、`ut_load_image_from_path_scales_png`（临时 PNG 文件 4×4→2×2，测试后清理）。`anchor: packages/desktop/src/default_icon.rs::tests`
- [x] 3.2 实现 `resize_rgba_image`（`anyhow::Result`，零尺寸 `anyhow::bail!("icon size must be non-zero")`，`Lanczos3`）；`load_image_from_path(path, size)` 解码 RGBA8 后缩放；三处 `path` 改为调用缩放后的加载函数。`anchor: packages/desktop/src/default_icon.rs::resize_rgba_image`、`anchor: packages/desktop/src/default_icon.rs::load_image_from_path`
- [x] 3.3 运行 `cargo test -p dioxus-desktop --lib default_icon`；记录本组增量覆盖率目标 ≥90%。

## 4. 事件转换器 downcast 去 unwrap

- [x] 4.1 在 `events.rs` 先写：`ut_all_converters_fallback_on_mismatched_event`（21 个方法逐一以不匹配 `PlatformEventData` 调用，断言 D4 默认值与无 panic）、`ut_converters_preserve_matching_serialized_data`（匹配的 `SerializedMouseData::new` / `SerializedKeyboardData::new` / `DesktopFileDragEvent` / `DesktopFormData::new` 等保留）。`anchor: packages/desktop/src/events.rs::tests`
- [x] 4.2 新增私有 `mod fallback` 的 `FallbackEventData` 及 D4 列明的全部 `Has*Data`/交互 trait 实现；21 个 `convert_*` 改为 `match downcast { Some(d) => d.into(), None => { tracing::warn!(...); <fallback> } }`（Mounted 用 `MountedData::new(())`，Form 用 `DesktopFormData::new(Vec::new())`，Drag 与其余 18 个用 `FallbackEventData`）。`anchor: packages/desktop/src/events.rs::SerializedHtmlEventConverter`
- [x] 4.3 运行 `cargo test -p dioxus-desktop --lib events`；记录本组增量覆盖率目标 ≥90%（21 个 fallback 分支均命中）。

## 5. 文件对话框：目录多选、MIME 映射、父窗口单次映射

- [x] 5.1 先写测试：`file_upload.rs` 的 `ut_mime_to_extensions_table`（D5 表 24 项逐值 + `application/x-unknown` 负例）、`ut_mime_to_extensions_normalizes_case_and_parameters`、`ut_mime_to_extensions_unknown_is_empty`；`file_dialog.rs` 的 `ut_open_folder_with_allow_many_validates`（替代 `folder_with_allow_many_is_rejected`）、`mime_only_accept_maps_to_extensions`（替代 `mime_only_accept_yields_no_filter`）、`ut_accept_to_filters_maps_mime_and_skips_unknown`、`ut_plugin_parent_window_id_maps_ids`（替代 `ut_plugin_parent_window_id_maps_non_negative_and_negative`，断言 `0→0`/`42→42`/`-1→-1`），更新 `accept_maps_to_suffix_filter` 保持。`anchor: packages/desktop/src/file_upload.rs::tests`、`anchor: packages/desktop/src/file_dialog.rs::tests`
- [x] 5.2 在 `file_upload.rs` 实现 `mime_to_extensions` 并让 `Filters::as_extensions` 的 `Mime` 分支调用它；在 `file_dialog.rs` 的 `accept_to_filters` 对未知 MIME `tracing::warn!` 跳过；`FileDialogOptions::validate` 删除 `OpenFolder && allow_many` 拒绝；`plugin_parent_window_id` 改为返回 `i64` 直接映射；`imp::show` 删除 `ok_or_else` 复检；更新 `allow_many` 与 `get_file_event_async` 文档注释。`anchor: packages/desktop/src/file_upload.rs::mime_to_extensions`、`anchor: packages/desktop/src/file_upload.rs::as_extensions`、`anchor: packages/desktop/src/file_dialog.rs::accept_to_filters`、`anchor: packages/desktop/src/file_dialog.rs::validate`、`anchor: packages/desktop/src/file_dialog.rs::plugin_parent_window_id`、`anchor: packages/desktop/src/file_dialog.rs::show`
- [x] 5.3 依次运行 `cargo test -p dioxus-desktop --lib file_dialog` 与 `cargo test -p dioxus-desktop --lib file_upload`；记录本组增量覆盖率目标 ≥90%。

## 6. URL 单次校验与 DetachedUrlTask

- [x] 6.1 在 `url.rs` 先写/更新：`ut_open_url_detached_rejects_invalid_url_before_dispatch`（非法列表含 `" https://x"`，返回 `Result<DetachedUrlTask, String>`）、`ut_detached_url_task_completed_ok_and_err`、`ut_detached_url_task_spawn_reports_result`（`spawn_with_handle` + join）、`ut_detached_url_task_canceled_is_err`。`anchor: packages/desktop/src/url.rs::tests`
- [x] 6.2 实现 `DetachedUrlTask`（`Future` / `wait` / `completed` / `spawn_with_handle` / `spawn`）与 `open_url_detached -> Result<DetachedUrlTask, String>`；OHOS 分支走 `spawn` + `futures::executor::block_on(imp::open_validated_url(url))`；`imp::open_validated_url` 删除内部 `validate_url` 与 import；`app.rs` / `webview.rs` 调用方保持 `if let Err(err)` 兼容。`anchor: packages/desktop/src/url.rs::open_url_detached`、`anchor: packages/desktop/src/url.rs::DetachedUrlTask`、`anchor: packages/desktop/src/url.rs::spawn_with_handle`、`anchor: packages/desktop/src/url.rs::open_validated_url`
- [x] 6.3 运行 `cargo test -p dioxus-desktop --lib url`；记录本组增量覆盖率目标 ≥85%（`spawn_with_handle` 线程创建失败防御分支列明不计）。

## 7. 启动入口不泄漏 App、Shutdown 门控与 signal-hook 收窄

- [x] 7.1 先加 host 可编译断言测试 `ipc::tests::ut_non_ohos_shutdown_variant_exists`（host cfg 构造 `UserWindowEvent::Shutdown`）。`anchor: packages/desktop/src/ipc.rs::tests`
- [x] 7.2 `ipc.rs` 的 `UserWindowEvent::Shutdown` 加 `#[cfg(not(target_env = "ohos"))]` 并同步各 match arm；`launch_ohos.rs` 改为 `let (event_loop, mut app) = App::new(...)`，move `app` 进 `EventLoop::run` 闭包并删除 `Box::leak` 与 `Shutdown` arm；`launch.rs` 保留 `Shutdown` arm；`Cargo.toml` 将 `signal-hook` 目标 cfg 改为 `all(unix, not(target_env = "ohos"))`。`anchor: packages/desktop/src/ipc.rs::UserWindowEvent`、`anchor: packages/desktop/src/launch_ohos.rs::launch_virtual_dom_blocking`、`anchor: packages/desktop/src/launch.rs::launch_virtual_dom_blocking`
- [x] 7.3 依次运行 `cargo test -p dioxus-desktop --lib ipc` 与 `cargo check -p dioxus-desktop`（host）；记录本组增量覆盖率目标 ≥80%（OHOS-only `launch_ohos` 不可插桩，以静态检查+编译验证）。

## 8. 桌面 panic 面卫生：webview / document / element / protocol

- [x] 8.1 先写测试：`webview::tests::ut_event_response_from_ok_and_err`、`webview::tests::ut_handle_html_event_dropped_context_returns_default`；`document::tests::ut_eval_failed_evaluator_returns_err`；`element::tests::ut_closed_context_queries_return_err`、`element::tests::ut_serialize_error_maps_to_operation_failed`；`protocol::tests::ut_inject_before_tag_found_and_missing`、`protocol::tests::ut_error_response_sets_status`。`anchor: packages/desktop/src/webview.rs::tests`、`anchor: packages/desktop/src/document.rs::tests`、`anchor: packages/desktop/src/element.rs::tests`、`anchor: packages/desktop/src/protocol.rs::tests`
- [x] 8.2 实现 `webview.rs` 的 `event_response_from`（500 空响应体）、`resolve_webview_context`、`handle_event` 与 `handle_html_event`（升级失败返回 `SynchronousEventResponse::default()`）；`document.rs` 的 `failed_evaluators`、`EvaluatorState`、`DesktopEvaluator::failed` / `failed_boxed` 与 `eval` 失败路径；`element.rs` 的 `DesktopQueryError::{Closed, Serialize}`、`ready_query_error` 与各方法升级/序列化失败返回；`protocol.rs` 的 `error_response(u16, Vec<u8>)` 与 `inject_before_tag` 并替换 `expect`/`unwrap`。`anchor: packages/desktop/src/webview.rs::event_response_from`、`anchor: packages/desktop/src/webview.rs::resolve_webview_context`、`anchor: packages/desktop/src/webview.rs::handle_event`、`anchor: packages/desktop/src/webview.rs::handle_html_event`、`anchor: packages/desktop/src/document.rs::eval`、`anchor: packages/desktop/src/document.rs::failed_boxed`、`anchor: packages/desktop/src/element.rs::DesktopQueryError`、`anchor: packages/desktop/src/element.rs::ready_query_error`、`anchor: packages/desktop/src/protocol.rs::error_response`、`anchor: packages/desktop/src/protocol.rs::inject_before_tag`
- [x] 8.3 依次运行 `cargo test -p dioxus-desktop --lib webview`、`cargo test -p dioxus-desktop --lib document`、`cargo test -p dioxus-desktop --lib element`、`cargo test -p dioxus-desktop --lib protocol`；记录本组增量覆盖率目标 ≥85%。

## 9. 窗口事件发送结果与子窗口背景色

- [x] 9.1 先写测试：`desktop_context::tests::ut_report_send_event_ok_and_err`、`desktop_context::tests::ut_dispatch_new_window_success_and_failure`、`desktop_context::tests::ut_new_window_send_failure_cancels_pending`；`window_ops::tests::ut_argb_to_rgba_components`、`window_ops::tests::ut_ohos_child_background_rgba_variants`。`anchor: packages/desktop/src/desktop_context.rs::tests`、`anchor: packages/desktop/src/window_ops.rs::tests`
- [x] 9.2 `desktop_context.rs` 新增 `report_send_event` 与 `dispatch_new_window`，`new_window` 发送失败时 drop window 使 pending 解析 `Err(Canceled)`，`close`/`close_window` 使用 helper 记录错误；`window_ops.rs` 新增 `argb_to_rgba`、`ohos_child_background_rgba`；`webview.rs::normalize_ohos_child_config` 对 `Some(rgba)` 调用 `builder.with_background_color(rgba)`（只读依赖 tao 签名）。`anchor: packages/desktop/src/desktop_context.rs::report_send_event`、`anchor: packages/desktop/src/desktop_context.rs::dispatch_new_window`、`anchor: packages/desktop/src/desktop_context.rs::new_window`、`anchor: packages/desktop/src/desktop_context.rs::close_window`、`anchor: packages/desktop/src/window_ops.rs::argb_to_rgba`、`anchor: packages/desktop/src/window_ops.rs::ohos_child_background_rgba`、`anchor: packages/desktop/src/webview.rs::normalize_ohos_child_config`
- [x] 9.3 依次运行 `cargo test -p dioxus-desktop --lib desktop_context` 与 `cargo test -p dioxus-desktop --lib window_ops`；记录本组增量覆盖率目标 ≥90%（`normalize_ohos_child_config` OHOS-only 不可插桩，静态检查调用接线）。

## 10. 零消费方清理（BREAKING）

- [x] 10.1 删除 `config.rs` 的 `pre_rendered`/`resource_dir` 字段与 `with_resource_directory`/`with_prerendered` 方法；删除 `file_upload.rs` 的 `DesktopDataTransfer`（`lib.rs` 无导出，不改 `lib.rs`）；运行 `rg "pre_rendered|resource_dir|with_resource_directory|with_prerendered|DesktopDataTransfer" packages examples` 确认无残留引用。`anchor: packages/desktop/src/config.rs::Config`、`anchor: packages/desktop/src/file_upload.rs::DesktopDataTransfer`
- [x] 10.2 依次运行 `cargo test -p dioxus-desktop --lib config` 与 `cargo clippy -p dioxus-desktop --lib -- -D warnings`（host）；记录本组增量覆盖率目标 ≥80%。

## 11. asset-resolver 存在性检查不读整文件

- [x] 11.1 在 `native.rs` 先写：`ut_normalize_ohos_asset_path_variants`、`ut_find_rawfile_candidate_selection`。`anchor: packages/asset-resolver/src/native.rs::tests`
- [x] 11.2 抽取 `normalize_ohos_asset_path`、`find_rawfile_candidate`；`ohos_resource` 新增 `rawfile_exists`（`raw_dir.files.contains_key`，不调用 `open_file64`/`file_size`/`read`）与 `read_rawfile` 复用候选选择；新增 `to_ohos_load_asset_exists`（debug override 用 `.is_file()`）并让 `resolve_native_asset_path` 改用它；`to_ohos_load_asset` 复用归一化且 debug override 用 `.is_file()`。静态检查 `rawfile_exists` 函数体无 `open_file64`/`file_size`/`read`。`anchor: packages/asset-resolver/src/native.rs::normalize_ohos_asset_path`、`anchor: packages/asset-resolver/src/native.rs::find_rawfile_candidate`、`anchor: packages/asset-resolver/src/native.rs::rawfile_exists`、`anchor: packages/asset-resolver/src/native.rs::to_ohos_load_asset_exists`、`anchor: packages/asset-resolver/src/native.rs::resolve_native_asset_path`
- [x] 11.3 运行 `cargo test -p dioxus-asset-resolver --lib native`；记录本组增量覆盖率目标 ≥90%。

## 12. subsecond OHOS 锚点惰性选择

- [x] 12.1 更新 `subsecond_aslr_reference_selection` 为惰性 panic 闭包断言（OHOS 不调用 main、非 OHOS 不调用 anchor），保留符号名与 `anchor_offset` 测试并补充 `anchor_offset(0x1000, 0x2000)` 与 `anchor_offset(0x1000, 0)` 均 `InvalidAnchor`。`anchor: packages/subsecond/subsecond/src/lib.rs::tests`
- [x] 12.2 新增 `aslr_reference_with`、`runtime_anchor_address`、`runtime_main_address`；`aslr_reference` 改用惰性选择；删除 `aslr_reference_for` 与 `runtime_anchor_and_main_addresses`；`current_process_symbol_address` cfg 改为 `all(not(target_env = "ohos"), not(target_family = "wasm"))`。`anchor: packages/subsecond/subsecond/src/lib.rs::aslr_reference_with`、`anchor: packages/subsecond/subsecond/src/lib.rs::runtime_anchor_address`、`anchor: packages/subsecond/subsecond/src/lib.rs::runtime_main_address`、`anchor: packages/subsecond/subsecond/src/lib.rs::aslr_reference`
- [x] 12.3 运行 `cargo test -p subsecond --lib`；记录本组增量覆盖率目标 ≥90%。

## 13. manganis OHOS FFI 运行时编码/解码

- [x] 13.1 在 `manganis/src/ohos/tests.rs` 先写：`ut_ohos_ffi_encode_scalars`、`ut_ohos_ffi_decode_scalars`、`ut_ohos_ffi_option_string_json_roundtrip`、`ut_ohos_ffi_option_scalars`、`ut_ohos_ffi_json_unescape`、`ut_ohos_ffi_decode_errors`；保留 `invoke_plugin_method` 既有测试。`anchor: packages/manganis/manganis/src/ohos/tests.rs::tests`
- [x] 13.2 在 `manganis/src/ohos.rs` 实现 `OhosFfiEncode`、`OhosFfiOptionEncode`、`OhosFfiDecode`、`OhosFfiOptionDecode`（bool/整数/浮点/String/&str/Option/()）与 `json_unescape`（`\" \\ \/ \b \f \n \r \t \uXXXX`，含代理对组合，非法转义/孤立代理返回 Err）。`anchor: packages/manganis/manganis/src/ohos.rs::OhosFfiEncode`、`anchor: packages/manganis/manganis/src/ohos.rs::OhosFfiOptionEncode`、`anchor: packages/manganis/manganis/src/ohos.rs::OhosFfiDecode`、`anchor: packages/manganis/manganis/src/ohos.rs::OhosFfiOptionDecode`、`anchor: packages/manganis/manganis/src/ohos.rs::json_unescape`
- [x] 13.3 运行 `cargo test -p manganis --lib --tests ohos`；记录本组增量覆盖率目标 ≥90%（不运行 README doctest）。

## 14. manganis-macro ArkTS 类型扩展与 FFI 模板契约

- [x] 14.1 在 `manganis-macro/src/ffi/ohos/tests.rs` 先写/更新：`ut_ohos_ffi_supports_scalar_and_option_args`、`ut_ohos_ffi_supports_scalar_option_and_result_returns`、`ut_ohos_ffi_rejects_invalid_types_and_names`（更新为参数 `Vec<u8>`/`Option<&str>`、返回 `&str`/`Result<i32, i64>`，保留 receiver `Unknown`、`_Echo`、`Café` 断言）、`ut_ohos_ffi_rejects_nested_and_unsupported_types`（`Option<Option<i32>>`、`Result<Result<i32, String>, String>`），保留 `ohos_ffi_generates_async_methods`、`ohos_ffi_generates_unit_return_method`。`anchor: packages/manganis/manganis-macro/src/ffi/ohos/tests.rs::tests`
- [x] 14.2 更新 `ffi/ohos.rs` 的校验 helper、`validate_function`、`argument_type_tokens`（`ty.to_rust_type()`）、`return_type_tokens`（`Unit→()`、`Result(ok,_)→ok`）、`generate_function`（`OhosFfiEncode` 编码、`OhosFfiDecode` 解码、`Result<T, String>` 错误传播、单元/字符串兼容）。`anchor: packages/manganis/manganis-macro/src/ffi/ohos.rs::validate_function`、`anchor: packages/manganis/manganis-macro/src/ffi/ohos.rs::argument_type_tokens`、`anchor: packages/manganis/manganis-macro/src/ffi/ohos.rs::return_type_tokens`、`anchor: packages/manganis/manganis-macro/src/ffi/ohos.rs::generate_function`
- [x] 14.3 在 `ffi_registry.ets` 与 `ManganisFfiPlugin.ets` 文件头补充线协议注释（保持 `std.string`/JSON 字符串数组/action 与现有逻辑不变）；`plugins.ets` 不修改；在 `packages/cli/src/build/ohos_ffi.rs` 补模块文档注释；在 `packages/cli/src/build/ohos_ffi/tests.rs` 新增 `ut_ffi_templates_contract`（断言 D12 关键片段）并运行。`anchor: packages/cli/assets/ohos/ffi/ManganisFfiPlugin.ets`、`anchor: packages/cli/assets/ohos/ffi/ffi_registry.ets`、`anchor: packages/cli/src/build/ohos_ffi.rs::OHOS_FFI_BRIDGE_PLUGIN_ETS`、`anchor: packages/cli/src/build/ohos_ffi/tests.rs::ut_ffi_templates_contract`
- [x] 14.4 依次运行 `cargo test -p manganis-macro --lib --tests` 与 `cargo test -p dioxus-cli --bin dx build::ohos_ffi`；记录本组增量覆盖率目标 ≥85%。

## 15. Runner 文案、Manual/通知示例与多窗口示例

- [x] 15.1 先写测试：runner `tests/mod.rs` 的 `#[cfg(test)] mod skip_reason_checks`：`ut_menu_tray_skip_reasons`、`ut_manual_panel_unavailable_message`；`examples/08-apis/notification.rs::tests::ut_notification_unavailable_message`。`anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs::skip_reason_checks`、`anchor: examples/08-apis/notification.rs::tests`
- [x] 15.2 在 `tests/menu.rs`/`tests/tray.rs` 添加 `menu_simulate_click_skip_reason`、`menu_visible_skip_reason`、`tray_add_skip_reason` 并让 fallback 调用（`menu.visible` fallback 仅非 OHOS）；`views/manual.rs` 添加 `manual_panel_unavailable_message` 并修正顶部文案/fallback；`examples/08-apis/notification.rs` 添加 `notification_unavailable_message` 并修正 fallback；保持 autotest 门控与 `menu.visible` 真实实现 cfg。`anchor: examples/ohos/example-ohos-runner/src/tests/menu.rs::menu_simulate_click_skip_reason`、`anchor: examples/ohos/example-ohos-runner/src/tests/menu.rs::menu_visible_skip_reason`、`anchor: examples/ohos/example-ohos-runner/src/tests/tray.rs::tray_add_skip_reason`、`anchor: examples/ohos/example-ohos-runner/src/views/manual.rs::manual_panel_unavailable_message`、`anchor: examples/08-apis/notification.rs::notification_unavailable_message`
- [x] 15.3 `examples/08-apis/multiwindow.rs` 改为 `let pending = window.new_window(...); spawn(async move { if let Err(err) = pending.resolve().await { dioxus::logger::tracing::warn!("failed to create popup window: {err}"); } });`；静态检查无裸丢弃。`anchor: examples/08-apis/multiwindow.rs::app`
- [x] 15.4 依次运行 `cargo test -p example-ohos-runner --lib`、`cargo check -p dioxus-examples --example multiwindow --example notification`、`cargo test -p dioxus-examples --example notification`；记录本组增量覆盖率目标 ≥85%。

## 16. 文档引用与仓外路径依赖说明

- [x] 16.1 修改 `packages/cli-config/src/lib.rs` `ohos_session_cache_dir` 文档注释（含字面量 `outside this workspace` 与 `notes/manual-tests-ohos.md`，无个人绝对路径）；在 `README.md` 增加 `deps-tauri3` 仓外 sibling 路径依赖与 `[patch]`/path override 说明（无个人绝对路径、不引用 `signing/`）。`anchor: packages/cli-config/src/lib.rs::ohos_session_cache_dir`、`anchor: README.md`
- [x] 16.2 静态检查：`rg "notes/manual-tests-ohos.md" packages/cli-config/src/lib.rs` 命中且上下文含 `outside this workspace`；`rg "deps-tauri3" README.md` 命中；`rg "D:\\\\|C:\\\\Users|/home/" README.md packages/cli-config/src/lib.rs` 无命中；`rg "signing/" README.md` 无命中。`anchor: packages/cli-config/src/lib.rs::ohos_session_cache_dir`
- [x] 16.3 运行 `cargo test -p dioxus-cli-config --lib`；记录本组增量覆盖率目标 ≥80%（注释无生产行，由静态检查验证）。

## 17. 集成验证与记录

- [x] 17.1 依次运行 host 全量门控（单并发，先检查进程空闲）：`cargo test -p dioxus-desktop --lib --tests`、`cargo test -p dioxus-asset-resolver --lib --tests`、`cargo test -p subsecond --lib`、`cargo test -p manganis --lib --tests`、`cargo test -p manganis-macro --lib --tests`、`cargo test -p dioxus-cli-config --lib`、`cargo test -p dioxus-cli --bin dx build::ohos_ffi`、`cargo test -p example-ohos-runner --lib`、`cargo test -p dioxus-examples --example notification`；运行对应 crate `cargo clippy ... -- -D warnings`。`anchor: packages/desktop/src/lib.rs`
- [x] 17.2 生成 llvm-cov 增量覆盖率报告（排除 `#[cfg(test)]` 与测试文件），核对 host 可插桩新增/修改生产行 ≥80%，不可达/OHOS-only 分支与 design.md 清单一致；若有不足补充 UT。`anchor: packages/desktop/src/lib.rs`
- [x] 17.3 复核 §8 record-only 两项未修改：`app.rs` hot-patch 同步锁仅 `target_os = "android"`、`examples/08-apis/custom_menu.rs` eprintln 未改动；复核 `rg "Box::leak|pre_rendered|resource_dir|DesktopDataTransfer|plugin_parent_window_id" packages/desktop/src` 无残留（预期 `plugin_parent_window_id` 仅保留 `i64` 映射定义与测试）。`anchor: packages/desktop/src/app.rs::connect_preserve_window_state_handler`
