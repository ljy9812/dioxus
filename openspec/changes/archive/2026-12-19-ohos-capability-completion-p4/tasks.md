# Tasks — ohos-capability-completion-p4

## 1. CLI 三注册面

- [x] 1.1 Extend the OHOS package/factory/crate consistency tests — anchor: packages/cli/src/build/request.rs::every_vendored_package_is_imported_by_the_entry_ability,::every_bridge_factory_is_registered,::ohos_ability_package_names_are_unique,::every_bridge_crate_is_a_desktop_ohos_dependency
- [x] 1.2 Extend `OHOS_ABILITY_PACKAGES` with files/clipboard/url/deep-link/autostart/permission and add `OHOS_PLUGIN_FACTORIES` — anchor: packages/cli/src/build/request.rs
- [x] 1.3 Add six plugin imports and `LazyPlugin` factories to EntryAbility — anchor: packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs
- [x] 1.4 Add six plugin path dependencies and `futures` to the desktop OHOS target — anchor: packages/desktop/Cargo.toml
- [x] 1.5 Extend the prune test with `plugins/files-old` and `plugins/files` cases — anchor: packages/cli/src/build/request.rs::prune_drops_stale_vendor_packages_only

## 2. OHOS 权限与深链配置

- [x] 2.1 Write tests for permission/scheme resolution, dedup, valid/invalid names, and module.json5 rendering — anchor: packages/cli/src/build/ohos_manifest.rs::module_json_requests_internet_once_by_default,::valid_ohos_permission_names_pass,::ohos_permissions_are_deduplicated,::invalid_ohos_permission_name_fails,::module_json_declares_configured_url_schemes,::valid_ohos_url_schemes_pass,::ohos_url_schemes_are_deduplicated,::invalid_ohos_url_scheme_fails, packages/cli/src/config/manifest.rs::test_parse_ohos_permissions_and_schemes
- [x] 2.2 Add `OhosConfig` and wire it into `DioxusConfig`/`Default` — anchor: packages/cli/src/config/manifest.rs, packages/cli/src/config/dioxus_config.rs
- [x] 2.3 Implement `ohos_request_permissions` / `ohos_url_schemes` with validation and dedup — anchor: packages/cli/src/build/ohos_manifest.rs::ohos_request_permissions,::ohos_url_schemes
- [x] 2.4 Add `request_permissions` / `url_schemes` to the Handlebars data and render call — anchor: packages/cli/src/build/request.rs::build_ohos_app_dir
- [x] 2.5 Render the permission loop and deep-link skills in module.json5 — anchor: packages/cli/assets/ohos/gen/entry/src/main/module.json5.hbs
- [x] 2.6 Scan `plugins/` HARs for absent `requestPermissions` while excluding `native_ability` — anchor: packages/cli/src/build/ohos_manifest.rs::vendored_plugins_do_not_declare_request_permissions

## 3. 文件对话框

- [x] 3.1 Write tests for option validation (V1–V9), accept mapping, and URI conversion — anchor: packages/desktop/src/file_dialog.rs::folder_with_allow_many_is_rejected,::save_with_allow_many_is_rejected,::empty_filter_pattern_is_rejected,::blank_suggested_name_is_rejected,::filter_pattern_with_separators_is_rejected,::blank_filter_name_is_rejected,::blank_default_location_is_rejected,::suggested_name_outside_save_is_rejected,::negative_parent_window_is_rejected,::valid_save_options_pass_validation,::accept_maps_to_suffix_filter,::mime_only_accept_yields_no_filter,::docs_file_uri_converts_to_decoded_path,::media_and_non_file_uris_are_dropped,::empty_file_uri_is_dropped
- [x] 3.2 Implement `FileDialogOptions`, `validate`, `accept_to_filters`, and `file_uri_to_path` — anchor: packages/desktop/src/file_dialog.rs::FileDialogOptions::validate,::accept_to_filters,::file_uri_to_path
- [x] 3.3 Implement OHOS `show` over `plugin-files` and map the response — anchor: packages/desktop/src/file_dialog.rs::show
- [x] 3.4 Restructure the `file_upload.rs` cfg groups and implement the OHOS async selection path — anchor: packages/desktop/src/file_upload.rs::get_file_event_async, packages/desktop/src/file_upload.rs
- [x] 3.5 Dispatch the OHOS file dialog on a worker thread and add tolerant entry insertion — anchor: packages/desktop/src/protocol.rs::file_dialog_responder_sync,::append_ohos_file_entries
- [x] 3.6 Verify `RequestAsyncResponder` is movable into `std::thread::spawn` on OHOS before building the rest — anchor: packages/desktop/src/protocol.rs::file_dialog_responder_sync

## 4. 剪贴板

- [x] 4.1 Write tests for RGBA validation, permission-error degradation, and the `201` token boundary — anchor: packages/desktop/src/clipboard.rs::invalid_rgba_dimensions_are_rejected,::read_permission_error_degrades_to_none
- [x] 4.2 Implement pure validators — anchor: packages/desktop/src/clipboard.rs::validate_rgba,::read_error_degrades
- [x] 4.3 Implement the OHOS clipboard API (text/html/image/clear) with degradation — anchor: packages/desktop/src/clipboard.rs

## 5. 系统集成

- [x] 5.1 Write tests for URL/path and permission validation — anchor: packages/desktop/src/url.rs::absolute_urls_pass_validation,::url_without_scheme_is_rejected,::url_with_whitespace_is_rejected,::empty_reveal_path_is_rejected, packages/desktop/src/permission.rs::permission_request_rejects_empty_list
- [x] 5.2 Implement URL/reveal validation and OHOS bridge calls — anchor: packages/desktop/src/url.rs::validate_url,::validate_reveal_path,::open_url,::reveal_in_dir
- [x] 5.3 Implement permission validation and request API — anchor: packages/desktop/src/permission.rs::validate_permissions,::request_permissions
- [x] 5.4 Implement autostart enable/disable/is_enabled — anchor: packages/desktop/src/autostart.rs::enable,::disable,::is_enabled
- [x] 5.5 Implement deep-link initial/latest URI queries — anchor: packages/desktop/src/deep_link.rs::initial_uri,::latest_uri

## 6. 运行时接线

- [x] 6.1 Add the shared `OpenHarmonyApp` handle and idempotent registration of six plugins — anchor: packages/desktop/src/launch_ohos.rs::setup_ohos_runtime,::ohos_app
- [x] 6.2 Declare the six public modules with docs — anchor: packages/desktop/src/lib.rs

## 7. example-ohos-runner

- [x] 7.1 Register and implement the four auto/side-effect cases: `files.options_validation`, `url.open_url_validation`, `deep_link.initial_none`, `clipboard.write_read_text` — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs, examples/ohos/example-ohos-runner/src/tests/files.rs, examples/ohos/example-ohos-runner/src/tests/clipboard.rs, examples/ohos/example-ohos-runner/src/tests/system.rs
- [x] 7.2 Register the four manual cases with reasons: `files.dialog_manual`, `clipboard.cross_app_paste`, `deep_link.launch_manual`, `system.autostart_permission_manual` — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 7.3 Add the manual operation panel and navigation entry — anchor: examples/ohos/example-ohos-runner/src/views/manual.rs, examples/ohos/example-ohos-runner/src/views/mod.rs, examples/ohos/example-ohos-runner/src/views/home.rs
- [x] 7.4 Add runner `Dioxus.toml` with `READ_PASTEBOARD` and a deep-link scheme — anchor: examples/ohos/example-ohos-runner/Dioxus.toml

## 8. 手动归档与文档

- [x] 8.1 Append the Files/Clipboard and System sections, renumber the statistics/execution sections, and update the stats table — anchor: ../notes/manual-tests-ohos.md
- [x] 8.2 Confirm no `examples/08-apis/` diffs were introduced — anchor: ../notes/ohos-example-patches.md

## 9. 验证

- [x] 9.1 Run host unit tests and the host check matrix (default/mobile/desktop/autotest/OHOS target) — anchor: packages/desktop/src/file_dialog.rs
- [x] 9.2 Build and run the device runner, then record manual execution results in the archive — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs

## 10. 权威源对照（`DIOXUS_OHOS_ABILITY_SRC`）

- [x] 10.1 Verify package names, module names, and factory names against each plugin manifest — anchor: packages/cli/src/build/request.rs
- [x] 10.2 Verify validation rules and error messages against `plugin-files`, `plugin-url`, `plugin-clipboard`, `plugin-permission` — anchor: packages/desktop/src/file_dialog.rs, packages/desktop/src/url.rs, packages/desktop/src/clipboard.rs, packages/desktop/src/permission.rs
- [x] 10.3 Verify deep-link and autostart semantics against the plugin clients — anchor: packages/desktop/src/deep_link.rs, packages/desktop/src/autostart.rs

## 9.2 Device-run exemption note

Final `Dioxus.toml` keeps `READ_PASTEBOARD` per 7.4. The fixed debug signing
profile (`signing/example-ohos-runner/*.p7b`) has `allowed-acls: []`, so device
install rejects `ohos.permission.READ_PASTEBOARD` with `9568289 grant request
permissions failed`; signing material is immutable under phase constraints.
Device run recorded in `notes/manual-tests-ohos.md` §八 used a temporary config
without the `permissions` declaration (scheme retained): total=18 passed=10
failed=0 skipped=8, including the new files/url/deep-link cases and the
clipboard read-degradation Skip path.
