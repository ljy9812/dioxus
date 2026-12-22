## 1. OHOS 模板转义与模板数据

- [x] 1.1 Write tests for template escaping, template data fields, default description, permission reasons, notification scheme, fullscreen logging, legacy Index removal and setting backslash rejection — anchor: packages/cli/src/build/ohos_project/tests.rs::ohos_template_escapes_json_string_fields,::ohos_signing_configs_json_is_not_escaped,::ohos_escape_escapes_control_characters,::ohos_handlebars_data_omits_unused_fields,::ohos_default_description_is_not_placeholder,::ohos_entry_ability_logs_fullscreen_failure,::ohos_project_omits_legacy_index_page, packages/cli/src/build/ohos_manifest.rs::ohos_permission_reasons_generate_unique_resources,::ohos_permission_reasons_rejects_invalid,::ohos_notification_scheme_defaults_and_validates,::ohos_setting_rejects_backslash
- [x] 1.2 Implement JSON string escape fn and remove unused fields/pre-escape — anchor: packages/cli/src/build/ohos_project.rs::escape_ohos_json_string,::new_ohos_handlebars,::render_ohos_template
- [x] 1.3 Add `[ohos]` permission_reasons / notification_scheme config fields and resolver validation — anchor: packages/cli/src/config/manifest.rs::OhosConfig, packages/cli/src/build/ohos_manifest.rs::ohos_permission_entries,::ohos_notification_scheme,::resolve_ohos_setting
- [x] 1.4 Update OHOS template data assembly (description default, permission entries, notification scheme, remove unused fields, remove Index/main_pages writes) — anchor: packages/cli/src/build/request.rs::build_ohos_app_dir,::ohos_default_description
- [x] 1.5 Update templates: build-profile triple-stache, module.json5 permission reasons + remove pages, string.json per-permission reasons, EntryAbility scheme + fullscreen log; delete Index.ets.hbs and main_pages.json — anchor: packages/cli/assets/ohos/gen/build-profile.json5.hbs, packages/cli/assets/ohos/gen/entry/src/main/module.json5.hbs, packages/cli/assets/ohos/gen/entry/src/main/resources/base/element/string.json.hbs, packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs

## 2. OHOS 背景模式映射

- [x] 2.1 Write tests for unified `[background]` mapping, background_modes allow-list, and backgroundModes/permission output — anchor: packages/cli/src/config/manifest_mapper.rs::mapper_maps_background_to_ohos_modes, packages/cli/src/build/ohos_manifest.rs::ohos_background_modes_validates_enum_values,::ohos_background_modes_adds_permission_and_template
- [x] 2.2 Add `OhosConfig::background_modes` and `ManifestMapper::ohos_background_modes` unified mapping — anchor: packages/cli/src/config/manifest.rs::OhosConfig, packages/cli/src/config/manifest_mapper.rs::map_background_modes
- [x] 2.3 Implement `ohos_background_modes` resolution, KEEP_BACKGROUND_RUNNING injection, template field and module.json5 rendering — anchor: packages/cli/src/build/ohos_manifest.rs::ohos_background_modes,::ohos_request_permissions, packages/cli/src/build/request.rs::build_ohos_app_dir, packages/cli/assets/ohos/gen/entry/src/main/module.json5.hbs

## 3. 请求规划校验与错误传播

- [x] 3.1 Write tests for identifier failure, lib_name config, workspace spec read errors, host triple mapping, tooling completeness, HAP path existence and versionCode bounds — anchor: packages/cli/src/build/request.rs::ohos_identifier_invalid_override_fails,::ohos_lib_name_defaults_overrides_and_validates,::rewrite_ohos_workspace_spec_propagates_read_errors,::host_ohos_triple_maps_architectures_without_host_fallback,::verify_ohos_tool_paths_checks_cc_cxx_ar_ranlib_sysroot,::ohos_hap_path_requires_existing_file,::ohos_version_code_rejects_components_over_999
- [x] 3.2 Make invalid OHOS bundle identifier fail during request planning — anchor: packages/cli/src/build/request.rs::resolve_bundle_identifier,::bundle_identifier
- [x] 3.3 Implement configurable OHOS lib_name resolution and propagate Result through `platform_exe_name`/`ohos_module_name` callers — anchor: packages/cli/src/build/request.rs::ohos_lib_name,::platform_exe_name,::ohos_module_name, packages/cli/src/build/ohos_manifest.rs::resolve_ohos_lib_name,::validate_ohos_lib_name, packages/cli/src/build/apple.rs::build_bundle
- [x] 3.4 Propagate workspace spec read errors, remove host triple fallback, extend tooling verification, require existing HAP path and bound versionCode — anchor: packages/cli/src/build/request.rs::rewrite_ohos_workspace_spec,::host_ohos_triple,::verify_ohos_tooling_with,::verify_ohos_tool_paths,::ohos_hap_path,::ohos_version_code, packages/cli/src/build/ohos.rs::choose_ohos_triple, packages/cli/src/cli/bundle.rs::bundle
- [x] 3.5 Update stale `ensure_ohos_har_hvigorfile` doc comment — anchor: packages/cli/src/build/request.rs::ensure_ohos_har_hvigorfile

## 4. 工具链探测与 dx doctor

- [x] 4.1 Write tests for Linux deveco_home candidates, doctor OHOS report and hdc targets parsing — anchor: packages/cli/src/build/ohos.rs::deveco_home_falls_back_to_linux_paths,::first_device_serial_parses_targets_output, packages/cli/src/cli/doctor.rs::doctor_ohos_report_lists_tools_and_targets
- [x] 4.2 Implement Linux deveco_home candidates and exit-status-aware first_device_serial — anchor: packages/cli/src/build/ohos.rs::deveco_home_with,::deveco_home,::parse_ohos_hdc_targets,::first_device_serial
- [x] 4.3 Add OHOS doctor report helper, OHOS section output and four OHOS rustlib target lines — anchor: packages/cli/src/cli/doctor.rs::ohos_doctor_report,::Doctor::doctor

## 5. 启动、部署与调试链路

- [x] 5.1 Write tests for open_ohos error propagation, want args wire format, soft_kill failure, hotreload asset push failure, bftpd port matching, port forward cleanup plan, env escaping, pidof parsing and debugger pidof handling — anchor: packages/cli/src/build/builder.rs::open_ohos_propagates_hdc_failure,::soft_kill_returns_error_on_force_stop_failure,::hotreload_asset_push_failure_is_propagated,::open_debugger_checks_pidof_status_and_stdout, packages/cli/src/build/ohos_deploy.rs::want_args_encoding_roundtrip_and_rejections,::bftpd_process_matches_parameterized_port,::ohos_port_forward_cleanup_plan_removes_rport_and_fport,::write_ohos_env_file_escapes_special_values,::pidof_multiple_values_takes_first
- [x] 5.2 Make open_ohos execute command plan synchronously with error propagation; update source-wiring test — anchor: packages/cli/src/build/builder.rs::open_ohos
- [x] 5.3 Return Result from soft_kill and propagate/log at runner call sites — anchor: packages/cli/src/build/builder.rs::soft_kill, packages/cli/src/serve/runner.rs::open_all,::shutdown
- [x] 5.4 Propagate hotreload asset push failures through `ohos_asset_push_outcome` and `hotreload_bundled_assets` — anchor: packages/cli/src/build/ohos_deploy.rs::ohos_asset_push_outcome, packages/cli/src/build/builder.rs::hotreload_bundled_assets, packages/cli/src/serve/runner.rs::handle_file_change
- [x] 5.5 Move want args decoder into `#[cfg(test)]`, document wire format and add contract tests — anchor: packages/cli/src/build/ohos_deploy.rs::encode_ohos_want_args,::decode_ohos_want_args
- [x] 5.6 Implement exact bftpd port matching, OHOS port forward cleanup plan and shutdown cleanup — anchor: packages/cli/src/build/ohos_deploy.rs::ohos_bftpd_process_running_for_port,::ohos_port_forward_cleanup_plan, packages/cli/src/serve/runner.rs::shutdown
- [x] 5.7 Escape `.env` values, validate keys, take first pidof PID and check pidof status/stdout in open_debugger — anchor: packages/cli/src/build/ohos_deploy.rs::write_ohos_env_file,::escape_ohos_env_value,::parse_ohos_pidof_output, packages/cli/src/build/builder.rs::open_debugger

## 6. 脚手架 rev 与布局

- [x] 6.1 Write tests for synced ability rev and sibling layout candidates — anchor: packages/cli/src/cli/ohos_scaffold/tests.rs::scaffold_uses_synced_ability_rev_and_layout_candidates
- [x] 6.2 Update `OHOS_ABILITY_REV` to `2a74f81d` and make sibling discovery env/ancestor configurable — anchor: packages/cli/src/cli/ohos_scaffold.rs::OHOS_ABILITY_REV,::find_sibling_ability_crates,::ability_crates_candidates

## 7. 热补丁门控与 harness 卫生

- [x] 7.1 Write tests for hotpatch target semantics, dead-code removal and harness i686 target — anchor: packages/cli/src/serve/runner.rs::hotpatch_target_supported_requires_triple_for_ohos, packages/cli/src/test_harnesses.rs::harness_fullstack_multi_target_includes_ohos_i686
- [x] 7.2 Document architecture gate rationale and remove dead `validate_hotpatch_support` / OHOS bundle-level true arm — anchor: packages/cli/src/serve/runner.rs::hotpatch_target_supported,::hotpatch_target_supported_for_triple, packages/cli/src/build/patch.rs::anchor_instruction_bytes
- [x] 7.3 Add `i686-unknown-linux-ohos` to harness OHOS device triples — anchor: packages/cli/src/test_harnesses.rs::harness_fullstack_multi_target

## 8. 门控验证

- [x] 8.1 Run `scripts/host-check.ps1`, `cargo test -p dioxus-cli --bin dx`, `cargo clippy -p dioxus-cli --all-targets -- -D warnings` and llvm-cov incremental coverage — anchor: scripts/host-check.ps1
