# Tasks

> 并发约束：任何 cargo/dx 构建前先确认 `Get-Process cargo,rustc,link` 无进程，且任意时刻只运行一条构建/测试命令。实现阶段的验证命令仅限本任务列表内的测试/检查。

## 1. 脚手架（`ohos_scaffold.rs`）

- [x] 1.1 在 `ohos_scaffold/tests.rs` 编写 inner attribute 位置与幂等测试（Created、Appended、前导空行/注释、旧 managed block 升级、compile_error 模板）并确认当前失败；`anchor: packages/cli/src/cli/ohos_scaffold/tests.rs::scaffold_inner_attr_created_template_at_top`
- [x] 1.2 拆分 `OHOS_LIB_INNER_ATTR` 与 `OHOS_LIB_APP_TEMPLATE`，实现行级归一化 `ensure_inner_attr_at_top`（删除所有属性整行后在顶部插入一次）并在 `write_ohos_lib_rs` 各路径接入；验证 `scaffold_inner_attr_*` 测试通过；`anchor: packages/cli/src/cli/ohos_scaffold.rs::ensure_inner_attr_at_top`
- [x] 1.3 在 `ohos_scaffold/tests.rs` 编写 `--dioxus-path` 源键清理测试（逐值覆盖 9 个源键、保留 features/default-features/package/optional/custom-key、字符串依赖转换、其它依赖 workspace 不变）；`anchor: packages/cli/src/cli/ohos_scaffold/tests.rs::dioxus_path_removes_conflicting_source_keys`
- [x] 1.4 实现 `DIOXUS_DEP_SOURCE_KEYS` 过滤与字符串依赖转换；验证 `dioxus_path_*` 测试通过；`anchor: packages/cli/src/cli/ohos_scaffold.rs::rewrite_dioxus_dependency`
- [x] 1.5 在 `ohos_scaffold/tests.rs` 编写 `ensure_public_app` 测试（属性/async/unsafe/私有、非 ASCII 注释前缀、pub(crate)/pub(super) 不变、受限可见性替换、嵌套/缺失/非法语法返回 parse_error、幂等）；`anchor: packages/cli/src/cli/ohos_scaffold/tests.rs::app_export_rewrites_attr_async_private`
- [x] 1.6 复用已存在的 `syn`/`proc-macro2` 直接依赖（`packages/cli/Cargo.toml:63-69`，不改 Cargo.toml），实现 `ensure_public_app`（含空集合返回 false、`Span::byte_range()` 回退字符列换算）并替换 `update_ohos_main_rs` 的正则逻辑；验证 `app_export_*` 测试通过；`anchor: packages/cli/src/cli/ohos_scaffold.rs::ensure_public_app`
- [x] 1.7 在 `ohos_scaffold/tests.rs` 编写 `is_ohos_project` 测试（注释/字符串不误判、表/inline 命中、非法 TOML 不命中）；`anchor: packages/cli/src/cli/ohos_scaffold/tests.rs::is_ohos_project_ignores_comments_and_strings`
- [x] 1.8 实现 `toml_edit` 顶层 `ohos` 键检测并保留其它既有标记；验证 `is_ohos_project_*` 测试通过；`anchor: packages/cli/src/cli/ohos_scaffold.rs::is_ohos_project`
- [x] 1.9 检查并仅在必要时更新 `cli/create.rs` 既有 scaffold 测试断言（仅测试代码，范围已声明），运行 `cargo test -p dioxus-cli --bin dx ohos_scaffold`（先检查构建空闲）；`anchor: packages/cli/src/cli/create.rs::scaffold_dioxus_path_rewrites_dependency_and_preserves_features`

## 2. OHOS 部署（`ohos_deploy.rs`）

- [x] 2.1 编写 `ohos_hdc_output_is_error` / `ensure_hdc_success` / `ohos_ps_output_is_error` 标记错误测试；`anchor: packages/cli/src/build/ohos_deploy.rs::tests::hdc_success_rejects_zero_exit_error_markers`
- [x] 2.2 扩展 fake hdc 脚本 `*_fail_marker` 模式并先编写 staging、sandbox、File exists 例外测试；`anchor: packages/cli/src/build/ohos_deploy.rs::tests::stage_helpers_reject_error_markers_on_zero_exit`
- [x] 2.3 实现统一错误判定并在 mkdir/send/ftpget/sandbox 调用点接入（`already_exists` 为 true 时接受）；通用化 staging 文案为 `Failed to stage OHOS file`；验证 2.1/2.2 测试通过；`anchor: packages/cli/src/build/ohos_deploy.rs::ensure_hdc_success`
- [x] 2.4 编写 bftpd 端口参数化测试与 Want 参数编码/解码、命令计划测试（空 args、非空追加、非法输入拒绝、往返）；`anchor: packages/cli/src/build/ohos_deploy.rs::tests::want_args_encoding_roundtrip_and_rejections`
- [x] 2.5 实现 `ohos_bftpd_process_running_for_port`（`ohos_bftpd_process_running` 使用 `OHOS_BFTPD_PORT`）；验证 bftpd 测试通过；`anchor: packages/cli/src/build/ohos_deploy.rs::ohos_bftpd_process_running_for_port`
- [x] 2.6 实现 `OHOS_WANT_ARGS_KEY`、`encode_ohos_want_args`、`decode_ohos_want_args`，给 `ohos_open_command_plan` 增加 `args: &[String]` 并更新既有测试调用为 `&[]`；验证 Want 参数/命令计划测试通过；`anchor: packages/cli/src/build/ohos_deploy.rs::ohos_open_command_plan`
- [x] 2.7 运行 `cargo test -p dioxus-cli --bin dx ohos_deploy` 确认全部通过；`anchor: packages/cli/src/build/ohos_deploy.rs::tests::open_plan_appends_want_args_to_aa_start`

## 3. Builder（热重载、lldb-server、args 透传）

- [x] 3.1 在 `builder.rs` 测试模块编写 `process_hotreloaded_asset` 与 `hotreload_push_target` 测试（成功/缺失/失败跳过/平台目标）；`anchor: packages/cli/src/build/builder.rs::tests::hotreload_push_target_skips_failed_assets`
- [x] 3.2 实现 `process_hotreloaded_asset` 与 `HotreloadPushTarget`/`hotreload_push_target`，在 `hotreload_bundled_assets` 循环中失败 `continue`；验证 3.1 测试通过；`anchor: packages/cli/src/build/builder.rs::process_hotreloaded_asset`
- [x] 3.3 编写 lldb-server 摘要与监视任务测试（退出 0、退出 3 + stderr、源码断言 `Stdio::null()`/`monitor_ohos_lldb_server(`）；`anchor: packages/cli/src/build/builder.rs::tests::monitor_lldb_server_reports_exit_and_stderr`
- [x] 3.4 实现 `LldbServerExit`、`lldb_server_exit_summary`、`monitor_ohos_lldb_server`，改造 `open_debugger` OHOS 分支保留 Child 并后台等待；验证 3.3 测试通过；`anchor: packages/cli/src/build/builder.rs::monitor_ohos_lldb_server`
- [x] 3.5 编写 `open` → `open_ohos` 透传 args 的 source 断言测试 `builder_open_wiring_forwards_args`（期望 `args.to_vec()` 与 `open_ohos(... args: Vec<String>)`）；`anchor: packages/cli/src/build/builder.rs::tests::builder_open_wiring_forwards_args`
- [x] 3.6 更新 `open` Ohos 分支与 `open_ohos` 签名透传 `args: Vec<String>`（owned move 进 `tokio::spawn`），验证 3.5 测试通过；`anchor: packages/cli/src/build/builder.rs::open_ohos`
- [x] 3.7 运行 `cargo test -p dioxus-cli --bin dx builder` 确认新增测试与既有测试通过；`anchor: packages/cli/src/build/builder.rs::tests::lldb_server_exit_summary_strings`

## 4. 构建配置与依赖（`request.rs`、`ohos_project.rs`）

- [x] 4.1 更新 `ohos_env_vars_with_merges_flags_and_tool_paths` 断言 `OHOS_NDK_HOME == Some("/sdk/12/native")`；编写版本常量测试 `ability_version_constants_match_table`；`anchor: packages/cli/src/build/request.rs::tests::ohos_env_vars_with_merges_flags_and_tool_paths`
- [x] 4.2 修改 `ohos_env_vars_with_lookup` 导出 `OHOS_NDK_HOME = paths.sdk_native`；定义 `OHOS_ABILITY_PACKAGE_RELEASE`/`OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE` 并让 `OHOS_ABILITY_PACKAGES` 引用；验证 4.1 测试与既有版本测试通过；`anchor: packages/cli/src/build/request.rs::ohos_env_vars_with_lookup`
- [x] 4.3 编写 workspace 依赖改写测试（`workspace:*`/`^`/`~`/版本、devDependencies、未知包错误、无条目字节不变、缺失 Ok、非法 JSON5、幂等）；`anchor: packages/cli/src/build/request.rs::tests::workspace_specs_rewritten_for_all_workspace_protocols`
- [x] 4.4 用 `serde_json5` 实现 `rewrite_ohos_workspace_spec` 结构化改写并替换既有两处 `.replace`；验证 4.3 测试通过；`anchor: packages/cli/src/build/request.rs::rewrite_ohos_workspace_spec`
- [x] 4.5 编写 `copy_ohos_package_dir` 清理/跳过测试与 `collect_ohos_dependency_manifests` vendor 跳过测试；扩展 `ohos_install_needed_and_clean_removes_state` 断言 vendor 保留；`anchor: packages/cli/src/build/request.rs::tests::copy_package_dir_cleans_stale_keeps_oh_modules`
- [x] 4.6 在 `ohos_project.rs` 定义 `OHOS_VENDOR_SKIP_DIRS`，让 `collect_vendor_manifests` 跳过四类目录；在 `copy_ohos_package_dir` 复制前清理目标（保留 `oh_modules`）并跳过四类目录；验证 4.5 测试通过；`anchor: packages/cli/src/build/request.rs::copy_ohos_package_dir`
- [x] 4.7 运行 `cargo test -p dioxus-cli --bin dx request ohos_project` 确认通过；`anchor: packages/cli/src/build/ohos_project.rs::collect_vendor_manifests`

## 5. 清单与配置（权限映射、DeepLink host）

- [x] 5.1 在 `ohos_manifest.rs` 编写 host 合法/非法与 skills 渲染测试；`anchor: packages/cli/src/build/ohos_manifest.rs::tests::deep_link_host_rejects_invalid`
- [x] 5.2 实现收紧的 `validate_deep_link_host`（label 边界/空标签/首尾点/大小写/字符集）并保留错误含原值；验证 5.1 测试通过；`anchor: packages/cli/src/build/ohos_manifest.rs::validate_deep_link_host`
- [x] 5.3 编写 `ManifestMapper` OHOS 映射测试（19 字段全覆盖）与 `ohos_request_permissions` 映射/去重/渲染测试；`anchor: packages/cli/src/config/manifest_mapper.rs::tests::mapper_ohos_permissions_covers_all_fields`
- [x] 5.4 在 `ManifestMapper` 增加 `ohos_permissions` 与 `map_ohos_permissions`，更新 `dioxus_config.rs` 注释提及 OHOS（不修改 `manifest.rs`）；验证映射测试通过；`anchor: packages/cli/src/config/manifest_mapper.rs::from_config`
- [x] 5.5 在 `ohos_request_permissions` 中按 INTERNET → 统一映射 → 显式 OHOS 权限顺序合并去重；验证 `module_template_renders_mapped_permissions_once` 与权限测试通过；`anchor: packages/cli/src/build/ohos_manifest.rs::ohos_request_permissions`
- [x] 5.6 运行 `cargo test -p dioxus-cli --bin dx ohos_manifest manifest_mapper` 确认通过；`anchor: packages/cli/src/build/ohos_manifest.rs::tests::ohos_permissions_default_internet_only`

## 6. Hot-patch 架构门控（`patch.rs`、`runner.rs`、`cli/hotpatch.rs`）

- [x] 6.1 在 `patch.rs` 测试模块编写锚点字节与 `ohos_hotpatch_triple_supported` 测试（aarch64/x86_64 支持，armv7/i686 不支持）；`anchor: packages/cli/src/build/patch.rs::tests::ohos_hotpatch_triple_supported_matches_anchors`
- [x] 6.2 实现 `ohos_hotpatch_triple_supported` 并复用 `anchor_instruction_bytes`；验证 6.1 测试通过；`anchor: packages/cli/src/build/patch.rs::ohos_hotpatch_triple_supported`
- [x] 6.3 在 `runner.rs` 测试模块编写 triple 门控测试（aarch64/x86_64 通过、armv7/i686 拒绝含 triple 与 `aarch64`、禁用/非 OHOS 不受影响、入口接线 source 断言）；`anchor: packages/cli/src/serve/runner.rs::tests::ohos_hotpatch_triple_gate_rejects_armv7_and_i686`
- [x] 6.4 实现 `hotpatch_target_supported_for_triple` 与 `validate_hotpatch_support_for_triple`，替换 runner.rs 两处调用点与 `cli/hotpatch.rs:53` 调用点；保持既有 bundle 级函数与测试；验证 6.3 测试通过；`anchor: packages/cli/src/serve/runner.rs::validate_hotpatch_support_for_triple`
- [x] 6.5 运行 `cargo test -p dioxus-cli --bin dx runner patch` 确认通过；`anchor: packages/cli/src/serve/runner.rs::tests::hotpatch_entry_points_use_triple_validator`

## 7. 脚本与本地配置生成

- [x] 7.1 在 `scripts/ohos/build-multiarch.ps1::Invoke-SelfTest` 增加四变量归一化与优先级、三架构 flags（armv7 `--target=arm-linux-ohos` 且无 `armv7-linux-ohos`）与 `Find-MultiarchHap` 探测断言（标准/替代布局、profile、未签名优先、最新、null）；`anchor: scripts/ohos/build-multiarch.ps1::Invoke-SelfTest`
- [x] 7.2 实现 `Resolve-OhosNativeRoot` 四变量归一化、`Set-ArchCompilerEnv` 使用 sysroot 目标、`Find-MultiarchHap` 的 `-Root`/递归/未签名优先/最新选择；验证 `pwsh -File scripts/ohos/build-multiarch.ps1 -SelfTest` 退出 0；`anchor: scripts/ohos/build-multiarch.ps1::Find-MultiarchHap`
- [x] 7.3 新建 `scripts/ohos/gen-cargo-config.ps1`（`-NativeRoot`/`-OutFile`/`-SelfTest`），生成三段配置、归一化与无根失败、SelfTest 含 gitignore 与“仅引用传入 native root/不含工作区路径”断言；验证 `pwsh -File scripts/ohos/gen-cargo-config.ps1 -SelfTest` 退出 0；`anchor: scripts/ohos/gen-cargo-config.ps1::Invoke-SelfTest`
- [x] 7.4 在本地运行 `pwsh -File scripts/ohos/gen-cargo-config.ps1` 重建未跟踪的 `.cargo/config.toml`（确认 armv7 `--target=arm-linux-ohos`、无 `armv7-linux-ohos`，且 `git status --short .cargo/config.toml` 无输出）；不提交该文件；`anchor: scripts/ohos/gen-cargo-config.ps1`
- [x] 7.5 更新 `../notes/ohos-setup.md` 与 `../notes/ohos-native-build-guide.md` 记录生成器用法、`OHOS_NDK_HOME` 语义与 `.cargo/config.toml` 不入库治理；验证文档中的命令与脚本参数一致；`anchor: ../notes/ohos-setup.md`

## 8. 示例与记录项

- [x] 8.1 将 `examples/ohos/hello-ohos/Cargo.toml` 的 `default` 设为 `["mobile"]`；新增 `examples/ohos/hello-ohos/.gitignore`（`/assets/large-8mb.bin`、`/build-ohos.log`）；删除工作树中这两个未跟踪生成文件；验证 `cargo metadata --manifest-path examples/ohos/hello-ohos/Cargo.toml --no-deps` 的 default 含 mobile、两文件不存在且 `git check-ignore` 命中；`anchor: examples/ohos/hello-ohos/Cargo.toml`
- [x] 8.2 在 `../notes/ohos-setup.md` 记录 §8 CLI release 环境变量读取核实结论（debug 运行时 vs release `option_env!`；`is_cli_enabled`/`build_id` 运行时）且不修改 `packages/cli-config`；`anchor: ../notes/ohos-setup.md`
- [x] 8.3 在 `../notes/manual-tests-ohos.md` 新增 p1 真机/手动验证章节（`dioxus.args` 透传、统一权限映射与 ACL、`.cargo/config.toml` 生成后的 armv7 构建），状态标注「待真机验证」；`anchor: ../notes/manual-tests-ohos.md`

## 9. 集成验证

- [x] 9.1 确认构建空闲后运行 `cargo test -p dioxus-cli --bin dx` 全绿；`anchor: packages/cli/src/build/request.rs::tests::ability_version_constants_match_table`
- [x] 9.2 确认构建空闲后运行 `cargo clippy -p dioxus-cli --all-targets -- -D warnings` 全绿；`anchor: packages/cli/src/cli/ohos_scaffold.rs::ensure_public_app`
- [x] 9.3 运行 `pwsh -File scripts/ohos/build-multiarch.ps1 -SelfTest` 与 `pwsh -File scripts/ohos/gen-cargo-config.ps1 -SelfTest` 均退出 0；`anchor: scripts/ohos/gen-cargo-config.ps1::Invoke-SelfTest`
- [x] 9.4 运行 host llvm-cov 增量覆盖率报告，确认新增/修改可插桩生产行覆盖率 ≥80%，不可达分支与豁免项按 design.md Test Design 记录；`anchor: packages/cli/src/build/ohos_deploy.rs::ohos_hdc_output_is_error`
- [x] 9.5 检查 `git status` 确认未提交 `.cargo/config.toml`、未触碰 `signing/`、未修改 p2/p3 文件（`packages/cli/assets/ohos/ffi/**`、`packages/cli/src/build/ohos_ffi.rs`、`deps-tauri3/**`）；`anchor: packages/cli/src/cli/hotpatch.rs`

## Workflow follow-up

- PM 在 Designer 返回后更新 roadmap p1 状态为 `✓ 设计完成`（Designer 不写 roadmap）。
- 全部 phase 完成后由 PM 执行 `scripts/ohos/generate-patches.ps1` 与 `scripts/ohos/validate-patches.ps1`。
