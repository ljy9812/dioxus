# ohos-adaptation-fixes-r4-p2 — Tasks

实现约定：每组先写测试任务、再写实现任务；`anchor: <path>::<fn>` 为函数级锚点（新函数用规划名，新建文件用文件级锚点）。实现阶段串行执行，同一 agent 任何时刻只运行一条 cargo/dx 命令。

## 1. 快捷键键码唯一性与完整映射（#2, #27, #29）

- [x] 1.1 编写键码唯一性/映射测试：更新 `ut_accelerator_key_info_covers_every_key`、`ut_new_accelerator_keys_match_ohos_constants`；新增 `ut_clear_key_is_rejected_on_ohos`、`ut_clear_and_numpad5_do_not_share_hotkey_id` — anchor: packages/desktop/src/accelerator.rs::tests
- [x] 1.2 编写键映射测试：新增 `ut_key_from_dioxus_covers_numpad_and_modifier_keys`、`ut_subtract_is_not_minus` — anchor: packages/desktop/src/shortcut.rs::tests
- [x] 1.3 编写 `HotkeySpecData` 无键码测试：`ut_hotkey_spec_data_rejects_unmapped_key` — anchor: packages/desktop/src/accelerator.rs::tests
- [x] 1.4 `ACCELERATOR_KEY_INFO` 键码改为 `Option<i32>`（`Clear` 为 `None`，`Numpad5` 为 `Some(2108)`），新增 `Shift`/`Control`/`Alt`/`NumLock`/`ScrollLock`/`NumpadMultiply`/`NumpadAdd`/`NumpadDecimal`/`NumpadDivide`/`NumpadSubtract` 变体与键码 — anchor: packages/desktop/src/accelerator.rs::ACCELERATOR_KEY_INFO
- [x] 1.5 实现 `ohos_keycode(key) -> Option<i32>`、`Accelerator::try_hotkey_id() -> Option<u32>`，`hotkey_id()` 以 `match` 返回 0 哨兵；`HotKey::validate()` 拒绝不可映射键（含 `"Clear"` 与 `"2108"` 消息），`HotKey::id()` 返回 0 — anchor: packages/desktop/src/accelerator.rs::ohos_keycode,::try_hotkey_id; packages/desktop/src/shortcut.rs::validate,::id
- [x] 1.6 修正 `HotKey::key_from_dioxus` 的 10 个键映射并移除 `(Subtract, Minus)`；`HotkeySpecData::from_accelerator_with_repeat(&Accelerator, bool) -> Option<HotkeySpecData>` 与 `from_accelerator -> Option` 消除 `unwrap_or(0)` — anchor: packages/desktop/src/shortcut.rs::key_from_dioxus; packages/desktop/src/accelerator.rs::from_accelerator_with_repeat

## 2. 快捷键 repeat / Released / 错误与构造卫生（#28, #26, #62, #63）

- [x] 2.1 编写 repeat 与 Released 测试：`ut_hotkey_repeat_defaults_false_and_roundtrips`、`ut_hotkey_spec_repeat_passthrough`、`ut_released_event_dispatch_reaches_handler`、`ut_supports_key_release_is_false` — anchor: packages/desktop/src/shortcut.rs::tests
- [x] 2.2 编写错误与构造测试：`ut_from_str_invalid_carrier_keeps_parse_error`、`ut_global_hotkey_manager_new_is_infallible` — anchor: packages/desktop/src/shortcut.rs::tests
- [x] 2.3 OHOS `HotKey` 增加 `repeat: bool`（默认 false）、`with_repeat`、`repeat()`；`MonitorBackend::register` 使用 `from_accelerator_with_repeat` 并 `HotkeySpec::with_repeat` — anchor: packages/desktop/src/shortcut.rs::with_repeat,::register
- [x] 2.4 新增 `supports_key_release() -> bool`（返回 false）并更新 `HotKeyState` 文档说明 InputKit 不合成 Released — anchor: packages/desktop/src/shortcut.rs::supports_key_release
- [x] 2.5 `IntoAccelerator for &str` 保留解析错误消息（`HotKey::invalid(err.to_string())`），`validate()` 返回 `HotkeyError::HotKeyParseError`；`GlobalHotKeyManager::new() -> Self` 去除 `Result`，`ShortcutRegistry::new()` 去除 `unwrap()` — anchor: packages/desktop/src/shortcut.rs::into_accelerator,::new

## 3. 启动引导与设备侧 want args（#4, #12, #13, #15, #45, #59）

- [x] 3.1 新建 `ohos_boot.rs` 并编写解析/消息测试：`ut_register_failure_message_includes_plugin_label`、`ut_probe_failure_message_includes_plugin_label`、`ut_runtime_init_failure_message`、`ut_init_failure_messages_are_prefixed`、`ut_parse_env_file_unescapes_values`、`ut_parse_env_file_skips_comments_and_empty`、`ut_parse_env_file_rejects_missing_equals_and_bad_key`、`ut_parse_env_file_rejects_invalid_escape` — anchor: packages/desktop/src/ohos_boot.rs
- [x] 3.2 编写 want args 测试：`ut_decode_ohos_want_args_contract`、`ut_extract_want_args_missing_string_invalid` — anchor: packages/desktop/src/ohos_boot.rs
- [x] 3.3 实现 `ohos_boot.rs`：`register_failure_message`、`probe_failure_message`、`runtime_init_failure_message`、`parse_env_file`、`OHOS_WANT_ARGS_KEY`、`decode_ohos_want_args`、`extract_want_args`、init 错误消息 helper — anchor: packages/desktop/src/ohos_boot.rs
- [x] 3.4 `ensure_bridge_plugin!` 返回 `Result<(), String>` 带插件名；`setup_ohos_runtime -> Result<(), String>` 顺序注册并 `?`；`launch_virtual_dom_blocking` 失败记录 `runtime_init_failure_message(&err)` 后返回（不建根窗口，`return;` 位于 `App::new` 之前） — anchor: packages/desktop/src/launch_ohos.rs::setup_ohos_runtime,::ensure_bridge_plugin,::launch_virtual_dom_blocking
- [x] 3.5 `menubar::init -> Result<(), String>`、`trayicon::init -> Result<(), String>`、`notification::init -> Result<(), String>` 失败返回带前缀错误；`init_menu_bar` 保持错误日志 — anchor: packages/desktop/src/menubar.rs::init; packages/desktop/src/trayicon.rs::init; packages/desktop/src/notification.rs::init
- [x] 3.6 `load_debug_env_file` 使用 `parse_env_file`：NotFound 静默、其它读/解析失败 warn 并跳过；`launch_ohos` 在 `setup_ohos_runtime` 成功后、`App::new` 前调用 `deep_link::capture_startup_event()`，`Ok(Some(args))` 写入 `WANT_ARGS`，`Err(err)` warn `"ignoring invalid dioxus.args want parameter: {err}"`；`pub fn want_args() -> Vec<String>` — anchor: packages/desktop/src/launch_ohos.rs::load_debug_env_file,::want_args
- [x] 3.7 移除 OHOS `launch_virtual_dom_blocking`/`launch_virtual_dom`/`launch` 显式 `-> ()`，文档说明立即返回语义（#59）；编译检查无 `-> ()` 声明 — anchor: packages/desktop/src/launch_ohos.rs::launch

## 4. 窗口创建与可见性/新建窗口错误/窗口 ID/文件对话框失败区分（#3, #4 根窗口, #14, #31, #55）

- [x] 4.1 编写可见性/图标测试：`ut_ohos_initial_visibility_propagates_hide_error`、`ut_ohos_initial_visibility_keeps_visible_windows`、`ut_apply_default_window_icon_skips_explicit_icon`、`ut_apply_default_window_icon_propagates_error`、`ut_ohos_window_id_requires_assigned_id` — anchor: packages/desktop/src/webview.rs::tests
- [x] 4.2 编写根窗口与 Pending 错误测试：`ut_root_window_error_message`（`app.rs::tests`）、`ut_pending_desktop_context_resolve_returns_err_when_canceled`、`ut_pending_desktop_context_resolve_returns_failed_with_message`、`ut_pending_window_error_display` — anchor: packages/desktop/src/app.rs::tests; packages/desktop/src/desktop_context.rs::tests
- [x] 4.3 编写文件对话框失败/取消测试：`ut_classify_file_dialog_result` — anchor: packages/desktop/src/file_upload.rs::tests
- [x] 4.4 实现 `ohos_initial_visibility`、`apply_default_window_icon`、`ohos_window_id`；`try_new` 子窗口隐藏失败返回 Err、默认图标失败 warn `"failed to load the default window icon: {err}"`、窗口 ID 使用 `.with_window_id(ohos_window_id(window.window_id())?)` 不再 `unwrap_or(0)` — anchor: packages/desktop/src/webview.rs::ohos_initial_visibility,::apply_default_window_icon,::ohos_window_id,::try_new
- [x] 4.5 `WebviewInstance::new` 仅 `#[cfg(not(target_env = "ohos"))]`；`app.rs::handle_start_cause_init` OHOS 用 `try_new`，失败记录 `root_window_error_message(&err)` 并返回 — anchor: packages/desktop/src/webview.rs::new; packages/desktop/src/app.rs::handle_start_cause_init,::root_window_error_message
- [x] 4.6 新增 `PendingWindowError { Canceled, Failed(String) }`（Display/Error）并导出；`PendingWebview`/`PendingDesktopContext` 通道改为 `Result<DesktopContext, String>`；`resolve`/`IntoFuture` 映射；`try_create_window` 失败发送 `Err(err.clone())`；更新 `new_window`/`Config` 文档 — anchor: packages/desktop/src/desktop_context.rs::PendingWindowError,::resolve,::try_create_window; packages/desktop/src/lib.rs::PendingWindowError
- [x] 4.7 实现 `FileDialogOutcome`、`classify_file_dialog_result`、`try_get_file_event_async`（校验错误 `"invalid OHOS file dialog options: ..."`、show 错误 `"OHOS file dialog failed: ..."`）；兼容 `get_file_event_async` 委托并 warn；协议 OHOS 路径调用 `try_get_file_event_async`，失败记录 error 并响应空列表，取消不记录 error — anchor: packages/desktop/src/file_upload.rs::FileDialogOutcome,::classify_file_dialog_result,::try_get_file_event_async; packages/desktop/src/protocol.rs::file_dialog_responder_sync

## 5. 窗口服务可观测性与显式拒绝（#18, #19, #20, #21, #22, #23, #24）

- [x] 5.1 编写真值表/拒绝/消息测试：`ut_operation_support_rejects_main_hide`、`ut_feature_support_messages`、`ut_persist_window_state_enabled_matrix`、`ut_debug_always_on_top_matrix`、`ut_title_support_and_error_display`、`ut_map_child_window_config_validation_order_and_messages`、`ut_window_op_error_display`、`ut_try_print_error_message`、`ut_query_eval_failure_message`、`ut_handle_eval_error_fails_pending_query`、`ut_new_query_fails_pending_query_on_eval_error` — anchor: packages/desktop/src/window_ops.rs::tests; packages/desktop/src/config.rs::tests; packages/desktop/src/desktop_context.rs::tests; packages/desktop/src/query.rs::tests
- [x] 5.2 实现 `persist_window_state_enabled`、`debug_always_on_top` 纯函数并在 `app.rs`/`config.rs` 使用/文档引用 — anchor: packages/desktop/src/app.rs::persist_window_state_enabled; packages/desktop/src/config.rs::debug_always_on_top
- [x] 5.3 实现 `try_print`/`try_set_zoom_level` 并让 `print`/`set_zoom_level` 复用并 warn；`query.rs` 新增 `query_eval_failure_message` 与 `QueryEngine::handle_eval_error`，`new_query` 在 `evaluate_script` 失败时调用 `self.handle_eval_error(request_id, err)` — anchor: packages/desktop/src/desktop_context.rs::try_print,::try_set_zoom_level; packages/desktop/src/query.rs::handle_eval_error,::query_eval_failure_message,::new_query
- [x] 5.4 保持 `window_ops` 现有显式拒绝逻辑并锁定文案；`document.rs::set_title` 保持 warn 并补充文档 — anchor: packages/desktop/src/window_ops.rs::operation_support,::feature_support,::map_child_window_config; packages/desktop/src/document.rs::set_title

## 6. 拖拽 / wry 能力 / Shutdown 变体（#16, #17, #25, #58）

- [x] 6.1 编写拖拽测试：`ut_drag_outcome_fullscreen_is_noop`、`ut_drag_outcome_propagates_error_with_prefix` — anchor: packages/desktop/src/desktop_context.rs::tests
- [x] 6.2 编写 Shutdown 测试：`ut_shutdown_variant_exists`（替换 `ut_non_ohos_shutdown_variant_exists`） — anchor: packages/desktop/src/ipc.rs::tests
- [x] 6.3 实现 `drag_outcome`、`try_drag`，删除 `handle_drag_result`；`drag()` 失败 warn；更新 `delete_cookie`/`focus_parent`/`set_always_on_top` 文档为显式错误语义（无 `"no-op"` 字样） — anchor: packages/desktop/src/desktop_context.rs::drag_outcome,::try_drag,::drag
- [x] 6.4 移除 `UserWindowEvent::Shutdown` 的 `#[cfg(not(target_env = "ohos"))]`；`launch_ohos` match 增加 `Shutdown => {}` — anchor: packages/desktop/src/ipc.rs::UserWindowEvent; packages/desktop/src/launch_ohos.rs::launch_virtual_dom_blocking

## 7. 文件对话框协议（#5, #30, #33）

- [x] 7.1 编写协议测试：`ut_parse_file_dialog_request_missing_header_and_bad_json`、`ut_empty_file_dialog_response_is_ok_json`、`ut_file_dialog_parse_failure_consumes_responder`、`ut_dialog_parent_window_id_maps_valid_and_invalid`、`ut_insert_entries_preserves_position_and_order`、`ut_append_ohos_file_entries_skips_unreadable_without_dropping_others` — anchor: packages/desktop/src/protocol.rs::tests; packages/desktop/src/file_dialog.rs::tests
- [x] 7.2 实现 `parse_file_dialog_request`、`empty_file_dialog_response`，解析失败时记录错误并响应空列表（responder 总被消费） — anchor: packages/desktop/src/protocol.rs::parse_file_dialog_request,::empty_file_dialog_response,::file_dialog_responder_sync
- [x] 7.3 实现 `dialog_parent_window_id`，`webview` 闭包捕获并透传 `parent_window_id` 到 `desktop_handler`/`file_dialog_responder_sync`/`try_get_file_event_async`/`FileDialogOptions` — anchor: packages/desktop/src/file_dialog.rs::dialog_parent_window_id; packages/desktop/src/protocol.rs::desktop_handler; packages/desktop/src/file_upload.rs::try_get_file_event_async
- [x] 7.4 抽出 `insert_entries_at` 保持不可读条目 warn+跳过语义 — anchor: packages/desktop/src/protocol.rs::append_ohos_file_entries,::insert_entries_at

## 8. 文件上传 I/O 与模块卫生（#32, #60）

- [x] 8.1 编写上传测试：`ut_file_size_or_zero_missing_file_returns_zero`、`ut_desktop_file_data_reads_existing_file_async`、`ut_desktop_file_data_size_missing_returns_zero`、`ut_desktop_file_data_read_bytes_missing_returns_err`、`ut_spawn_blocking_io_returns_work_result`、`ut_spawn_blocking_io_preserves_error_value` — anchor: packages/desktop/src/file_upload.rs::tests
- [x] 8.2 移除 `file_upload.rs` 的 `#![allow(unused)]` 与死 tokio 导入；实现 `spawn_blocking_io -> impl Future<Output = Result<T, String>>`（线程名 `"dioxus-file-io"`，spawn 失败 `"failed to spawn file IO thread: {e}"`，取消 `"file IO thread was canceled"`），`read_bytes`/`read_string`/`byte_stream` 按 cfg 使用 tokio::fs 或独立线程 + oneshot — anchor: packages/desktop/src/file_upload.rs::spawn_blocking_io,::read_bytes,::byte_stream
- [x] 8.3 `DesktopFileData::size`/`last_modified` 元数据失败记录 warn（size）并返回 0，新增 `file_size_or_zero` — anchor: packages/desktop/src/file_upload.rs::size,::last_modified,::file_size_or_zero

## 9. 资源路径穿越与 asset-resolver 依赖门控（#6, #66）

- [x] 9.1 编写路径测试：`ut_normalize_ohos_asset_path_rejects_parent_traversal`，更新 `ut_normalize_ohos_asset_path_variants` — anchor: packages/asset-resolver/src/native.rs::tests
- [x] 9.2 实现 `normalize_ohos_asset_path` 拒绝任何 `..` 组件（含 percent-decode/反斜杠规范化后），`to_ohos_load_asset*` 对 None 记录 warn 并失败 — anchor: packages/asset-resolver/src/native.rs::normalize_ohos_asset_path,::to_ohos_load_asset
- [x] 9.3 `packages/asset-resolver/Cargo.toml` 将 `openharmony-ability-plugin-resource` 改为 `optional = true` 并纳入 `native` feature（若 Cargo 不支持则用 `ohos` fallback feature）；`native.rs` 的 OHOS 插件引用按 `cfg(target_env = "ohos")` 门控；运行 `cargo test -p dioxus-asset-resolver --features native` 与 `cargo tree` 验证 host 不引入 plugin-resource — anchor: packages/asset-resolver/Cargo.toml

## 10. cli-config OHOS 路径探测与可配置（#57）

- [x] 10.1 编写路径测试：`ut_resolve_ohos_session_cache_dir_prefers_env`、`ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true`、`ut_resolve_ohos_session_cache_dir_falls_back_to_sandbox_when_probe_false`、`ut_resolve_ohos_asset_override_dir_env_override`、`ut_probe_writable_dir_temp_dir`；更新 `ohos_dirs_return_documented_constants` — anchor: packages/cli-config/src/lib.rs::tests
- [x] 10.2 实现 `OHOS_SESSION_CACHE_DIR_ENV`、`OHOS_ASSET_OVERRIDE_DIR_ENV`、`resolve_ohos_session_cache_dir`、`resolve_ohos_asset_override_dir`、`probe_writable_dir`；`ohos_session_cache_dir`/`ohos_asset_override_dir`/`session_cache_dir` 接入 — anchor: packages/cli-config/src/lib.rs::resolve_ohos_session_cache_dir,::resolve_ohos_asset_override_dir,::probe_writable_dir,::ohos_session_cache_dir

## 11. manganis FFI 模块名唯一化与 Platform::Ohos（#7, #64）

- [x] 11.1 更新/编写宏测试：`ohos_ffi_macro_no_host_code_tokens`、`ohos_ffi_module_name_is_unique_per_plugin`、`ut_ffi_module_ident_uses_same_hash_as_metadata`、`arkts_abi_dispatches_to_ohos_generator`；保持 `ohos_ffi_macro_only_ohos_cfg` — anchor: packages/manganis/manganis-macro/src/ffi/ohos/tests.rs
- [x] 11.2 实现 `plugin_hash` 与 `module_ident(prefix, parser, plugin_name)`；OHOS/Android/Darwin 生成器使用唯一模块名（前缀保留） — anchor: packages/manganis/manganis-macro/src/ffi/ohos.rs::module_ident,::plugin_hash; packages/manganis/manganis-macro/src/ffi.rs::generate_android,::generate_ios
- [x] 11.3 更新 manganis-core 测试 `platform_flags_masks_match_platform_variants`；移除 `Platform::Ohos`，更新 `PlatformFlags::all/mobile` 与 `PlatformIdentifiers` — anchor: packages/manganis/manganis-core/src/ffi.rs::Platform,::PlatformFlags

## 12. subsecond wasm dead_code 与 #56 记录（#67, #56）

- [x] 12.1 编写 anchor 测试：`ut_anchor_offset_rejects_zero_and_regressed_anchor`、`ut_resolve_anchor_with_maps_lookup_error` — anchor: packages/subsecond/subsecond/src/lib.rs::tests
- [x] 12.2 移除 `#[cfg_attr(target_family = "wasm", allow(dead_code))]`，对 `aslr_reference_with`/`anchor_offset`/`resolve_anchor_with`/`anchor_symbol_for` 标注 `#[cfg(any(unix, windows))]`；不改 `apply_patch` 逻辑（#56 按 design.md 验证计划执行） — anchor: packages/subsecond/subsecond/src/lib.rs::anchor_offset,::resolve_anchor_with,::anchor_symbol_for

## 13. 系统集成：通知 / 深链 / 自启动 / 剪贴板（#36, #37, #38, #39, #40）

- [x] 13.1 编写通知测试：`ut_notification_valid_full_payload_passes`、`ut_notification_default_slot_passes`、`ut_notification_rejects_more_than_three_actions`、`ut_notification_rejects_empty_action`、`ut_notification_rejects_oversized_image_and_avatar`、`ut_notification_rejects_unknown_slot`、`ut_notification_social_sets_slot`；更新既有文案断言 — anchor: packages/desktop/src/notification.rs::tests
- [x] 13.2 实现 `NotificationAction`、`Notification` 新字段与 builder、对齐 plugin 的 `validate` 文案；OHOS `show` 映射全部字段（`avatar.or(icon)`） — anchor: packages/desktop/src/notification.rs::Notification,::validate,::show
- [x] 13.3 新建 `deep_link_model.rs` 并编写测试：`ut_deep_link_event_from_startup_splits_args`、`ut_deep_link_event_from_startup_missing_args`、`ut_want_parameter_conversion`、`ut_deep_link_event_is_send` — anchor: packages/desktop/src/deep_link_model.rs
- [x] 13.4 实现 `deep_link.rs` 的 `take_initial_uri`/`take_want_parameters`/`capture_startup_event`/`take_pending_event`；`ipc.rs` 新增 `OhosDeepLink`；`hooks.rs` 新增 `use_deep_link_event_handler`；`app.rs` 新增 `handle_ohos_deep_link`（经 `proxy.send_event` 投递，失败 warn）并在 `handle_start_cause_init` 根窗口插入后派发 — anchor: packages/desktop/src/deep_link.rs::take_initial_uri,::take_want_parameters,::capture_startup_event; packages/desktop/src/ipc.rs::UserWindowEvent; packages/desktop/src/hooks.rs::use_deep_link_event_handler; packages/desktop/src/app.rs::handle_ohos_deep_link
- [x] 13.5 编写自启动测试：`ut_autostart_does_not_support_programmatic_toggle` — anchor: packages/desktop/src/autostart.rs::tests
- [x] 13.6 实现 `supports_programmatic_toggle` 与平台限制文档；模块 cfg 改为 `any(target_env = "ohos", test)` — anchor: packages/desktop/src/autostart.rs::supports_programmatic_toggle
- [x] 13.7 编写剪贴板测试：更新 `read_permission_error_degrades_to_none`，新增 `ut_201_requires_api13_context`、`ut_clipboard_new_api_error_mapping` — anchor: packages/desktop/src/clipboard.rs::tests
- [x] 13.8 收紧 `read_error_degrades`；启用 plugin `api-18` feature；OHOS `imp` 新增 `revision`/`read_mime`/`write_mime`/`read_records`/`write_records`/`write_uris` 并重导出插件类型 — anchor: packages/desktop/src/clipboard.rs::read_error_degrades,::revision,::read_mime,::write_mime,::read_records,::write_records,::write_uris; packages/desktop/Cargo.toml

## 14. 菜单与托盘（#41, #42, #43, #44, #34, #35）

- [x] 14.1 编写菜单测试：`ut_validate_command_popup_accepts_valid_and_rejects_edges`、`ut_validate_menubar_popup_accepts_and_rejects`、`ut_accelerator_display_only_defaults_none_and_roundtrips`、`ut_menu_item_setters_update_fields`、`ut_check_item_setters_update_fields`、`ut_submenu_setters_update_fields`；更新 `ut_menu_item_data_maps_check_and_accelerator` — anchor: packages/desktop/src/menu_model.rs::tests
- [x] 14.2 实现 `MenuCommandItem`、`validate_command_popup`、`validate_menubar_popup`（全部非法输入返回与 plugin 一致的单一 `MenuError::Plugin` 文案）；`menubar.rs` 新增 `popup_commands`/`popup_menubar` 并导出 — anchor: packages/desktop/src/menu_model.rs::MenuCommandItem,::validate_command_popup,::validate_menubar_popup; packages/desktop/src/menubar.rs::popup_commands,::popup_menubar
- [x] 14.3 实现 `MenuItem`/`CheckMenuItem` 的 `accelerator_display_only` 字段与 builder、setter；`Submenu`/`CheckMenuItem` setter；`convert_entry` 使用字段 — anchor: packages/desktop/src/menu_model.rs::with_accelerator_display_only,::set_text,::set_enabled,::set_accelerator,::set_checked,::convert_entry
- [x] 14.4 文档化 `DioxusMenuIcon = ()` 与 `DioxusTray`/`DioxusTrayIcon`/`DioxusTrayMenu` 占位类型（仅文档，无 host 类型断言） — anchor: packages/desktop/src/menubar.rs::DioxusMenuIcon; packages/desktop/src/trayicon.rs::DioxusTray
- [x] 14.5 编写托盘测试：`ut_tray_icon_event_from_click_type_known_and_unknown`、`ut_builtin_tray_click_action_ignores_unknown` — anchor: packages/desktop/src/trayicon.rs::tests
- [x] 14.6 实现 `TrayIconEvent::Unknown(String)`、`tray_icon_event_from_click_type -> TrayIconEvent`、事件线程转发未知类型、`builtin_tray_click_action` 返回 None、`app.rs` 处理分支 — anchor: packages/desktop/src/trayicon.rs::TrayIconEvent,::tray_icon_event_from_click_type,::builtin_tray_click_action; packages/desktop/src/app.rs::handle_ohos_tray_icon_event

## 15. 卫生：tokio 门控 / cfg 收敛 / Cargo 布局（#61, #65, #68）

- [x] 15.1 编写 Notify 测试：`ut_server_location_notify_completes_when_notified_before_poll`、`ut_server_location_notify_wakes_multiple_waiters`、`ut_owned_notify_future_completes_after_notify` — anchor: packages/desktop/src/edits.rs::tests
- [x] 15.2 实现 `ServerLocationNotify` 并移除 `edits.rs` 的 tokio 用法；`packages/desktop/Cargo.toml` 将 tokio 移入非 OHOS 目标可选依赖，`tokio_runtime = ["dep:tokio"]`（不支持则用非目标专属 optional fallback）；核对 `packages/dioxus/Cargo.toml` 目标分叉 — anchor: packages/desktop/src/edits.rs::ServerLocationNotify,::notified,::notify_waiters,::owned_notify_future; packages/desktop/Cargo.toml
- [x] 15.3 `lib.rs` 以 `#[cfg(any(target_env = "ohos", test))]` 门控 `clipboard`/`permission`/`notification`/`window_ops`（含 re-export）及 `autostart`/`deep_link`；更新模块文档；运行 `cargo check -p dioxus-desktop` 与 `cargo test -p dioxus-desktop --lib` 验证 — anchor: packages/desktop/src/lib.rs::mod
- [x] 15.4 `packages/desktop/Cargo.toml` 添加 sibling 路径布局说明注释（#68） — anchor: packages/desktop/Cargo.toml

## 16. 验证门控

- [x] 16.1 运行 `scripts/host-check.ps1` 并修复问题 — anchor: scripts/host-check.ps1
- [x] 16.2 运行 host 测试：`cargo test -p dioxus-desktop --lib`、`-p dioxus-asset-resolver --features native`、`-p manganis-macro`、`-p manganis`、`-p manganis-core`、`-p subsecond`、`-p dioxus-cli-config`、`-p dioxus`（逐条串行） — anchor: packages/desktop/Cargo.toml
- [x] 16.3 运行 clippy：各受影响 crate `cargo clippy --all-targets -- -D warnings`（逐条串行） — anchor: packages/desktop/Cargo.toml
- [x] 16.4 增量覆盖率：`cargo llvm-cov`（基线 `acd0995a5`，排除测试模块，目标 ≥80% host 可插桩生产行；不可达/平台专属分支按 design.md 列明） — anchor: packages/desktop/Cargo.toml
- [x] 16.5 核实 #53/#54/#56 结论与 #56 真机验证计划已写入 `design.md`（不修改 `notes/manual-tests-ohos.md`），不伪造 PASS；静态检查 `grep -n "no-op" packages/desktop/src/desktop_context.rs` 无命中、`grep -n "#!\[allow(unused)\]" packages/desktop/src/file_upload.rs` 无命中、`grep -n "deps-tauri3" packages/desktop/Cargo.toml` 有注释命中 — anchor: openspec/changes/ohos-adaptation-fixes-r4-p2/design.md
