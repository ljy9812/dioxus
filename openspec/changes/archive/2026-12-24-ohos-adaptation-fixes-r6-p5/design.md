# Design — ohos-adaptation-fixes-r6-p5

## Context

本 phase 是 `ohos-adaptation-fixes-r6` 的最后一个 phase（Wave W3，依赖 p1/p2/p3/p4）。输入：
`openspec/changes/ohos-adaptation-fixes-r6-master/roadmap.md`（Phase 5 details、澄清决策 7 分类表、跨
phase 约束）、`notes/ohos-adaptation-code-audit-2026-12-23.md` §4（CLI 审计 A–M）、p1/p2/p3/p4 已归档
change 产物（`ohos-adaptation-fixes-r6-p1..p4`）。

本 phase 仅触碰 p5 归属范围：`packages/cli/**`、`packages/cli-config/**`（仅文档/测试核实）、
`packages/cli-harnesses/README.md`、`patches/**`、`D:\xuqiu\dioxus-ohos\notes\**`、仓库
`README.md`/`AGENTS.md`（仅 OHOS 相关段落）。不改 `packages/desktop/**`、`packages/dioxus/**`、
`packages/asset-resolver/**`、`packages/manganis/**`、`packages/native/**`、`packages/subsecond/**`、
`packages/devtools/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`deps-eulogize/**`、
`.github/workflows/**`；跨边界缺陷作为 PM 交接项上报。

关键现状（行号以设计时工作区为准）：

- `packages/cli/src/build/ohos.rs`：`OhosTools { sdk_root, native_root }`（L18）；
  `resolve_ohos_native_root_with(env: impl Fn(&str) -> Option<PathBuf>, autodetect: impl FnOnce() ->
  Option<PathBuf>)`（L25）；`MEAT_SDK_DIR = ".meat"`（L43）；`llvm_bin()`（L241）、`sysroot()`（L245）；
  `ohos_harness_skip_reason_with(env, autodetect, is_dir)`（L220，仅检查 `llvm/bin`）；
  `ohos_harness_skip_reason()`（L234）；`ohos_cc(&self, &Triple)`（L249）/`ohos_cxx(&self, &Triple)`
  （L260）/`ohos_linker(&self, &Triple)`（L274，Windows `clang.exe`/`clang++.exe` + `.cmd` shim，
  Unix `{triple}-clang`/`{triple}-clang++`）；`hdc()`（L303，SDK `sdk_root/toolchains/{hdc,hdc.exe}`
  后 `which::which("hdc")`）；`hvigorw()`（L333，`deveco_tool(&["tools","hvigor","bin"], &["hvigorw.bat",
  "hvigorw"]).or_else(which)`）；`ohpm()`（L348，`tools/ohpm/bin`）；`expected_deveco_tool_path`（L363）；
  `autodetect_device_triple_for`（L373）/`autodetect_device_triple_for_with(device, run)`（L385）；
  `first_device_serial`（L400）；`ar_path`（L416）；`ranlib`（L426）；`sysroot_target(&Triple) ->
  Result<&'static str>`（L436）；`lldb_server_candidates(&Triple)`（L451）/`lldb_server(&Triple)`
  （L461）；`resolve_ohos_native_root`（L469）；`autodetect_ohos_native_root`（L488，只读 `HOME` +
  `LOCALAPPDATA`）；`ohos_autodetect_candidate_roots(home, local_appdata, list_versions, list_entries)`
  （L501，顺序：macOS DevEco、Windows `OpenHarmony/Sdk/<ver>/native`、linux `$HOME/OpenHarmony/Sdk`、
  `/opt/OpenHarmony/Sdk`、`/opt/Huawei/Sdk`、`home/.meat/sdk/<entry>/default/openharmony/native`）；
  `first_existing_native_root`（L569）；`deveco_home`（L619）/`deveco_home_with`（L625，`DEVECO_HOME`、
  `DEVECO_STUDIO_HOME`、`%LOCALAPPDATA%/Programs/DevEco Studio`、macOS、`HOME.or(USERPROFILE)/deveco-studio`、
  `/opt/deveco-studio`、`/usr/local/deveco-studio`）；`deveco_tool_candidate`（L654，无 PATH）；
  `deveco_tool`（L681）。
- 本机实测 SDK：`%LOCALAPPDATA%\Programs\DevEco Studio\sdk\default\openharmony\native` 含
  `llvm/bin/{clang.exe,clang++.exe,aarch64-unknown-linux-ohos-clang(#!/bin/sh),...}`、`sysroot`、
  `build`、`build-tools`；`%LOCALAPPDATA%\Programs\DevEco Studio\tools\{ohpm,hvigor}`；
  `%LOCALAPPDATA%\Programs\DevEco Studio\sdk\default\openharmony\toolchains\hdc.exe`；
  `%LOCALAPPDATA%\OpenHarmony\Sdk\{20,26.0.0}\native\llvm\bin`。
- `packages/cli/src/build/ohos/tests.rs`：L86/93/115/131 为 skip 相关测试；其余为候选路径/工具解析 UT。
- `packages/cli/src/cli/doctor.rs`：`OHOS_RUST_TARGETS`（L9）；`OhosDoctorReport`（L17）；
  `render()`（L28，`cfg(test)`）；`display_existing`（L43）；`display_hdc(result: Result<PathBuf>) -> String`
  （L50，`Err(_) => "not found"`）；`OhosDoctorSection`（L57）；`ohos_doctor_section`（L67）；
  `ohos_toolchain_lines`；`ohos_doctor_report(rustlib, tools: Option<&OhosTools>)`（L92–95，`ohpm`/`hvigorw`
  用 `display_existing(Some(expected_deveco_tool_path))` 无 PATH 回退）；Setup println（~L331–339，无 OHOS
  行）；输出块（~L360+）；测试 L406+。
- `packages/cli/src/platform.rs`：`Platform` 枚举；`from_identifier("desktop")`（L66–78，`cfg!(target_os)`
  链 + `unix` → Linux；`arg!(--ohos ...)` 别名存在于 L102）；`BundleFormat::host()`（L291–301，
  `cfg!(target_os = "linux")` → Linux，fallback `BundleFormat::Web`）；`Display for BundleFormat`
  （L377–390）。
- `packages/cli/src/config/manifest.rs`：`pub struct OhosConfig`（L1569，字段 `permissions`,
  `url_schemes`, `identifier`, `compatible_sdk_version`, `runtime_os`, `background_modes`, `lib_name`,
  `permission_reasons`, `notification_scheme`）；测试 `test_parse_ohos_permissions_and_schemes`（~L1630）。
- `packages/cli/src/config/{dioxus_config.rs,app.rs,bundle.rs}`：`DioxusConfig.application.name`、
  `bundle.version`、`bundle.icon: Option<Vec<String>>`。
- `packages/cli/src/build/ohos_manifest.rs`：`INTERNET_PERMISSION`（L48）、
  `KEEP_BACKGROUND_RUNNING_PERMISSION`（L51）、`OHOS_BACKGROUND_MODES`、
  `DEFAULT_OHOS_COMPATIBLE_SDK_VERSION = "5.0.0(12)"`、`DEFAULT_OHOS_RUNTIME_OS = "HarmonyOS"`；
  `ohos_request_permissions(config)`（L123）；`permission_reason_value`（L225–234，默认
  `format!("{app_name} needs this permission to run")`）；`validate_permission_name`（L457）；测试
  L671/698/709/713/719/819。
- `packages/cli/src/build/request.rs`：`is_ohos_target_for(bundle, triple)`（L399）；
  `effective_platform(platform, bundle)`（L409，仅 `(Unknown, Some(Ohos)) => Ohos`）；
  `host_ohos_triple(arch)`（L431）；`OhosManifestFields`（L672）/`resolve_ohos_manifest_fields(...)`
  （L681）；`BuildRequest::new` 中 `let platform = effective_platform(args.platform, args.bundle);`
  （L715）、`let mut triple = args.target.clone();`（L874）；`Platform::Ohos` 分支（~L1046–1075，含
  `get_ohos_tools().and_then(|tools| tools.autodetect_device_triple_for(device.as_deref()))`）；
  `status_running_ohpm()`（L2676）/`hvigorw`（L2684）/`ohpm install`（L2707）/
  `hvigorw assembleApp`（L2732）；`build_ohos_app_dir`（L3204）；`bundled_app_name`（L3537）；
  `ohos_version_code`（L3558）；`crate_version`（L3564）；`bundle_identifier`（L3575）；
  `OHOS_ABILITY_PACKAGE_RELEASE = "1.0.0-beta.11"`（L4060）、`OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE =
  "1.0.0-beta.12"`（L4062）；测试 `effective_platform_derives_ohos_from_bundle_only_when_platform_unknown`
  （L5167–5193）、`build_request_new_binds_effective_platform_before_platform_reads`（L5212–5234）、
  `ohos_manifest_fields_resolve_config_and_metadata`（~L5605）。
- `packages/cli/src/build/ohos_project.rs`：`OhosHandlebarsObjects`（L15，17 字段：`app_name`,
  `bundle_name`, `description`, `module_name`, `version`, `version_code`, `ability_deps`,
  `ability_modules`, `request_permissions`, `permission_reasons`, `ohos_background_modes`,
  `notification_scheme`, `deep_link_skills`, `signing_configs_json`, `signing_config`,
  `compatible_sdk_version`, `runtime_os`）；`escape_ohos_json_string`（L32）；`PLACEHOLDER_PNG`（L265）；
  `write_ohos_placeholder_png(path)`（L282，`if existing != PLACEHOLDER_PNG { return Ok(()); }` 保留 0
  字节空文件）；测试 `placeholder_icon_*`、`ohos_handlebars_data_omits_unused_fields`、
  `ohos_templates_drop_unused_cpp_and_ohos_test`（~L673）。
- `packages/cli/src/cli/ohos_scaffold.rs`：`OHOS_ABILITY_REV = "2a74f81d"`（L16）、
  `OHOS_NAPI_VERSION = "=1.2.0"`（L21）、`OHOS_ABILITY_REPO`、`OHOS_ABILITY_DEPS_TAURI_DIR =
  "deps-tauri3"`、`OHOS_ABILITY_CRATES_DIR = "openharmony-ability"`、
  `OHOS_ABILITY_CRATES_SUBDIR = "crates"`、`OHOS_ABILITY_MEMBER = "ability"`、
  `OHOS_ABILITY_DERIVE_MEMBER = "derive"`；`update_ohos_cargo_toml_with_env`（L246）；
  `upsert_string_dep`（L770，仅缺失时插入）；`upsert_inline_dep`（L776，已存在直接返回）；
  测试 `scaffold_pins_ability_rev_and_exact_napi_version`、`scaffold_path_dependency_omits_ability_rev` 等。
- `packages/cli/src/build/ohos_deploy.rs`：`OHOS_BFTPD_PORT = 9021`（L16）、
  `OHOS_DEBUGGER_HOST_PORT = 10086`（L28）、`OHOS_BFTPD_TIMEOUT_ENV =
  "DIOXUS_OHOS_BFTPD_TIMEOUT_MS"`；`ohos_bftpd_process_running_for_port(ps_output, port)`（L164）；
  `ohos_port_forward_cleanup_plan(device, devserver_port, debugger_host_port)`（L180）；
  `ohos_bftpd_process_running(ps_output)`（L210，用 `OHOS_BFTPD_PORT`）；
  `ohos_open_command_plan(device, application_id, port /* devserver */, hap_path, env_file,
  remote_env_dirs, args)`（L309，不消费 bftpd 端口）；`ohos_debugger_attach_plan(url_scheme, device,
  pid, lldb_server)`（L408，`let port = OHOS_DEBUGGER_HOST_PORT;` L420）；
  `copy_ohos_staged_file_to_sandbox(hdc, device, application_id, staged_source, sandbox_target)`
  （L547，`ensure_ohos_bftpd` L552、`ensure_ohos_sandbox_dir` L558、`ftpget -p OHOS_BFTPD_PORT` L563–565）；
  `stage_ohos_file_to_sandbox`（L596，调用 `copy_ohos_staged_file_to_sandbox` L610）；
  `OhosBftpdPollConfig`（L621）/`Default`（L630）/`from_env(get)`（L647，只读超时）；
  `ensure_ohos_bftpd_with(hdc, device, application_id, config)`（L672：`ps` 检查用
  `ohos_bftpd_process_running` L694/L732，启动命令 `aa process -p "/system/bin/bftpd -D -p
  {OHOS_BFTPD_PORT}"` L708，无 `fport`）；`ensure_ohos_sandbox_dir(hdc, device, dir)`（L760，`ftpget -p
  OHOS_BFTPD_PORT` L767）；测试 L1018–1028、1559、1629–1666、1926+、2076+。
- `packages/cli/src/build/builder.rs`：`open_ohos` 调用 `ohos_open_command_plan(device, app_id, port,
  ...)`（L1973，`port` 为 devserver 端口）；`builder/tests.rs:520` 源码守卫 `find("ohos_open_command_plan(")`。
- `packages/cli/src/serve/runner.rs`：`cleanup_ohos_port_forwards`（L824–849）调用
  `ohos_port_forward_cleanup_plan(..., OHOS_DEBUGGER_HOST_PORT)`（L835）；源码守卫测试
  `runner_shutdown_uses_debugger_port_constant`（~L1831–1850，断言含 `OHOS_DEBUGGER_HOST_PORT`）。
- `packages/cli/src/serve/output.rs`：`build_stage_tui_line(stage)`（L39–45，`RunningOhpm =>
  Some("Running ohpm install")`）；测试 `build_stage_tui_line_uses_ohpm_wording`。
- `packages/cli/src/cli/run.rs`：`build_stage_log_line(stage)`（L10–24）；测试
  `build_stage_log_line_uses_ohpm_wording`、`build_stage_log_line_covers_every_progress_stage`。
- `packages/cli/src/test_harnesses.rs`：`skip_ohos_harness_if_unavailable(case)`（L16）；
  `OHOS_DEVICE_TRIPLES: [&str; 4]`（L24）；case `harness-mobile-cdylib`（L68–80，使用 `dx build --ohos`
  别名）、`harness-fullstack-multi-target`（L128–176，使用 `dx build --platform ohos`）；
  `TestHarnessBuilder::{new,deps,fetr,lib_cdylib,asrt,build,run}`、`host_ohos_triple()`；测试
  `harness_fullstack_multi_target_includes_ohos_i686`；`packages/cli-harnesses/README.md` 平台列表无 OHOS。
- 模板 `packages/cli/assets/ohos/gen/**`：`entry/src/main/module.json5.hbs`（`requestPermissions` 项
  `{ "name": "{{name}}", "reason": "$string:{{reason_resource}}", "usedScene": { "abilities":
  ["EntryAbility"], "when": "inuse" } }`）；`AppScope/app.json5.hbs`（`bundleName`、`versionCode
  {{version_code}}`、`versionName "{{version}}"`、`icon`、`label "$string:app_name"`）；
  `AppScope/resources/base/element/string.json.hbs`（`app_name {{app_name}}`）；
  `entry/src/main/resources/base/element/string.json.hbs`（permission_reasons）；
  `entry/oh-package.json5.hbs`（`"version": "{{version}}"`）。
- `packages/cli-config/src/{lib.rs,tests.rs}`：文档声明 `DIOXUS_SESSION_CACHE_DIR` 在 Android/OHOS 忽略，
  `DIOXUS_OHOS_SESSION_CACHE_DIR`；测试 `ohos_dirs_return_documented_constants`、
  `ut_resolve_ohos_session_cache_dir_*`、`ut_ohos_session_cache_dir_host_uses_planned_value`、
  `ohos_planned_helpers_do_not_touch_host_fs`、`ut_session_cache_dir_matches_platform_precedence`。
- `patches/manifest.json`：schemaVersion 1、branch `ours/ohos/v0.7.11`、upstream tag `v0.7.11` commit
  `0527dab1d1a1da1a34a8eee08499d05ba737cd3b`、sourceCommit `7d10ba4b41cf8d77fecf83d61c9e4fd2d14746d9`、
  includedPaths `["Cargo.toml","Cargo.lock",".gitignore","packages","examples"]`、seriesDir
  `patches/v0.7.11`、143 个补丁、unsupportedFeatures `["rwh_04","rwh_05"]`、upstreamDocs
  `["patches/upstream/tao-wry-ability.md","patches/upstream/rwh-04-05.md"]`。
- `D:\xuqiu\dioxus-ohos\notes\dioxus-ohos-adaptation-status-report.md`：§3.5.4–§3.5.9（Route A 计划）、
  §4 概览（L390 仍为 103 patches）、§5.4 覆盖率、§5.5、§6.1/6.2/6.3。
- `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`（§20 r5-p3 止于 ~L906，章节用中文序号
  `## 二十、...`）、`D:\xuqiu\dioxus-ohos\notes\ohos-setup.md`、仓库 `README.md` L238–260、
  `AGENTS.md` L84–88。

## Goals / Non-Goals

### Goals

- 让 OHOS SDK/工具自动探测在本机 Windows（DevEco 内置 SDK、`USERPROFILE`）与 Linux/macOS 上都可用，
  且不隐式依赖 `~/.meat`。
- 让 `dx doctor` 的 OHOS 段完整、可操作（工具链全项 + 设备 + 修复提示 + 保留错误原因 + Setup 行）。
- 让平台判定统一且严格：`--platform ohos --bundle <non-ohos>`、`--target *-ohos` 冲突显式报错，
  `--target *-ohos` 可推导 OHOS；`platform.rs` 在 OHOS 宿主上不再误判 Linux。
- 让应用元数据（`app_name`/`version_name`/`icon`）可配置、优先级明确、无占位图标/空文件误保留缺陷，
  默认权限覆盖 `PRINT`/`WINDOW_TOPMOST` 且 `usedScene.when` 有审核记录。
- 让 scaffold 更新过时依赖版本、harness skip 条件完整、ABI 探测失败告警、端口可配置（贯通 ftpget 与
  bftpd 启动/匹配）、阶段文案准确、OHOS harness 覆盖 + README 说明、`cli-config` 文档/测试核实。
- 在 p1–p4 完成后重生成补丁栈并更新上游矩阵/upstream 文档/companion 同步清单，`validate-patches.ps1`
  通过；完成 r6 文档收口与最终回归，真机项如实标注待验。

### Non-Goals

- 不修改 p1–p4 归属 crate 的运行时行为（`packages/desktop/**`、`packages/dioxus/**`、
  `packages/asset-resolver/**`、`packages/manganis/**`、`packages/native/**`、`packages/subsecond/**`、
  `packages/devtools/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`deps-eulogize/**`、
  `.github/workflows/**`）；发现缺陷上报 PM。
- 不在 p5 执行 companion 仓 clone/copy/commit/push；只产出清单与本地验证，PM 执行同步。
- 不改 `BuildStage` 枚举/协议、不改模板字段集合、不改 `usedScene.when` 取值、不改 `versionCode`
  公式、不新增依赖（`tracing`/`which`/`serde` 已在 `dioxus-cli` 中使用）。
- 不触碰 `D:\xuqiu\dioxus-ohos\signing\`、不提交 `.mcp.json`/`.cargo/config.toml`、不 `git push`。
- 不伪造真机 PASS；无设备时标注「待真机验证」。

## Decisions

### D1. SDK 自动探测：DevEco 内置 SDK、Windows `USERPROFILE`、`.meat` 显式 opt-in

- 在 `ohos.rs` 新增常量 `DIOXUS_OHOS_MEAT_SDK_DIR = "DIOXUS_OHOS_MEAT_SDK_DIR"`（值指向 `.meat/sdk`
  目录，例如 `~/.meat/sdk`），**删除** `MEAT_SDK_DIR = ".meat"` 常量（不再参与候选生成；注释说明原因：
  `~/.meat` 是历史非标准布局，隐式探测会把用户无关目录当作 SDK）。
- 新增纯 helper `ohos_home_dir_with(get: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf>`：
  依次读 `HOME`、`USERPROFILE`，去空白、非空才返回；无则 `None`。
- `autodetect_ohos_native_root` 改为：`let home = ohos_home_dir_with(&|k| env::var_os(k));`，其余参数
  不变；`deveco_home()` 与 `meat_sdk = env::var_os(DIOXUS_OHOS_MEAT_SDK_DIR).map(PathBuf::from)`。
- 修改 `ohos_autodetect_candidate_roots` 签名为
  `ohos_autodetect_candidate_roots(home: Option<&Path>, local_appdata: Option<&Path>, deveco_home:
  Option<&Path>, meat_sdk: Option<&Path>, list_versions: &mut dyn FnMut(&Path) -> Vec<String>,
  list_entries: &mut dyn FnMut(&Path) -> Vec<String>) -> Vec<PathBuf>`，候选顺序：
  1. `deveco_home/sdk/default/openharmony/native`（DevEco 内置 SDK；本机
     `%LOCALAPPDATA%\Programs\DevEco Studio\sdk\default\openharmony\native` 实测存在）。
  2. macOS：`/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native`，
     `/Applications/DevEco*.app` 由既有逻辑保留。
  3. Windows：`local_appdata/OpenHarmony/Sdk/<ver>/native`（`list_versions` 枚举子目录，保持既有）。
  4. Linux：`home/OpenHarmony/Sdk`（`list_versions` 枚举）、`/opt/OpenHarmony/Sdk`、`/opt/Huawei/Sdk`。
  5. `meat_sdk`（仅 `Some` 时）：`meat_sdk/<entry>/default/openharmony/native`（`list_entries` 枚举）。
  去重保留首次出现；`first_existing_native_root` 不变。
- `ohos_autodetect_candidate_roots` 的既有调用方（`autodetect_ohos_native_root`、测试）同步更新。
- `deveco_home_with` 保持既有候选（`DEVECO_HOME`、`DEVECO_STUDIO_HOME`、`%LOCALAPPDATA%/Programs/DevEco Studio`、
  macOS、`HOME.or(USERPROFILE)/deveco-studio`、`/opt/deveco-studio`、`/usr/local/deveco-studio`），
  其中 `HOME.or(USERPROFILE)` 改用 `ohos_home_dir_with` 以统一 Windows 语义（行为等价）。
- 测试（`ohos/tests.rs`）：更新既有候选测试签名；新增
  `autodetect_candidates_include_deveco_builtin_sdk`（`deveco_home` 给定 → 首项为
  `<deveco>/sdk/default/openharmony/native`）、`autodetect_candidates_include_windows_sdk_versions`
  （`local_appdata` 枚举 `<ver>/native`）、`autodetect_candidates_include_linux_sdk_roots`、
  `meat_sdk_candidates_only_when_env_set`（`meat_sdk=None` 不产生 `.meat` 候选；`Some` 时枚举
  `<entry>/default/openharmony/native`）、`ohos_home_dir_prefers_home_then_userprofile`（HOME 空/缺失
  回退 USERPROFILE；两者皆无 `None`）、`autodetect_ohos_native_root_uses_userprofile_on_windows_layout`、
  `autodetect_prefers_env_over_candidates`（`OHOS_SDK_NATIVE` 指向有效目录时优先于任何候选）；既有
  `autodetect_candidates_*`/`autodetect_finds_each_candidate_kind` 改为传 `meat_sdk: None`。

### D2. 测试 harness skip 条件完整

- 在 `ohos.rs` 新增注入式探针结构（`pub(crate)`，仅测试/harness 内部使用）：

  ```rust
  pub(crate) struct OhosHarnessProbe<'a> {
      pub env: &'a dyn Fn(&str) -> Option<PathBuf>, // 供 resolve_ohos_native_root_with
      pub autodetect: Option<PathBuf>,
      pub deveco_home: Option<&'a Path>,
      pub is_dir: &'a dyn Fn(&Path) -> bool,
      pub is_file: &'a dyn Fn(&Path) -> bool,
      pub which: &'a dyn Fn(&str) -> Option<PathBuf>,
      pub rustlib: Option<&'a Path>, // rustc sysroot/lib/rustlib
      pub target: Option<&'a str>,   // 宿主映射的 OHOS target
  }
  ```

- 抽出 `deveco_tool_in(deveco_home: Option<&Path>, relative_dir: &[&str], names: &[&str], is_file:
  &dyn Fn(&Path) -> bool, which: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf>`：先在
  `deveco_home/relative_dir` 按 `names` 查 `is_file`（`relative_dir` 沿用既有 `DIR`：
  `["tools","hvigor","bin"]` + `["hvigorw.bat","hvigorw"]`；`["tools","ohpm","bin"]` +
  `["ohpm.bat","ohpm"]`），否则 `which(names 首个非 .bat 名)`（`hvigorw`/`ohpm`）。`deveco_tool` 改为
  调用此 helper（真实 `deveco_home()`、`Path::is_file`、`which::which`），doctor 与 skip 复用。
- `ohos_harness_skip_reason_with(probe: &OhosHarnessProbe) -> Option<String>`（取代 3 参签名）按顺序
  返回首个失败原因：
  1. native root 不可解析：`resolve_ohos_native_root_with(|k| (probe.env)(k), || probe.autodetect.clone())`
     为 `None` → `"OHOS SDK native root not found (set DEVECO_HOME or OHOS_SDK_NATIVE)"`。
  2. `native/llvm/bin` 非目录（`(probe.is_dir)(&native.join("llvm/bin"))` 为 false）→ `"OHOS SDK
     llvm/bin missing"`。
  3. `native/sysroot` 非目录 → `"OHOS SDK sysroot missing"`。
  4. `hvigorw` 未找到（`deveco_tool_in(probe.deveco_home, ["tools","hvigor","bin"], ["hvigorw.bat",
     "hvigorw"], probe.is_file, probe.which)` 为 `None`）→ `"hvigorw not found (DevEco tools or PATH)"`。
  5. `ohpm` 未找到（`["tools","ohpm","bin"]` + `["ohpm.bat","ohpm"]`）→ `"ohpm not found (DevEco tools
     or PATH)"`。
  6. `hdc` 未找到（`sdk_root/toolchains/{hdc,hdc.exe}` 经 `probe.is_file` 或 `(probe.which)("hdc")`）→
     `"hdc not found (SDK toolchains or PATH)"`。
  7. `probe.target` 为 `None` → `"unsupported host architecture for OpenHarmony"`。
  8. `probe.rustlib` 为 `None` 或 `!(probe.is_dir)(&rustlib.join(target))` → `format!("OHOS Rust target
     {target} not installed (rustup target add {target})")`。
- 宿主 target 映射放在 `ohos.rs`：`pub(crate) fn ohos_host_target(arch: Architecture) -> Option<&'static
  str>` 表驱动（`Aarch64` → `aarch64-unknown-linux-ohos`、`Arm` → `armv7-unknown-linux-ohos`、`X86_64`
  → `x86_64-unknown-linux-ohos`、`X86_32` → `i686-unknown-linux-ohos`，其它 `None`）；
  `request::host_ohos_triple` 改为基于该表（`Triple::new` + 错误消息保持）并加一致性测试
  `host_ohos_triple_matches_ohos_host_target`。
- `ohos_harness_skip_reason() -> Option<String>` 构造真实探针：`env` = `|k| env::var_os(k).map(PathBuf::from)`，
  `autodetect` = `autodetect_ohos_native_root()`，`deveco_home` = `deveco_home()`，`is_dir`/`is_file`
  标准库，`which` = `which::which`，`rustlib` = 运行 `rustc --print sysroot` 得
  `sysroot/lib/rustlib`（失败为 `None`，不 panic），`target` = `ohos_host_target(Triple::host()
  .architecture)`。
- 测试：改写 4 个既有 skip 测试（missing SDK、env 检测、autodetect 路径、incomplete SDK 补 `sysroot`
  缺失断言）；新增 `ohos_harness_skip_reason_missing_llvm_bin`、`_missing_sysroot`、`_missing_hvigorw`、
  `_missing_ohpm`、`_missing_hdc`、`_missing_rust_target`、`_missing_host_target`、
  `_complete_toolchain_returns_none`（全项满足返回 `None`）、`_tool_fallback_to_path`（DevEco 目录缺失
  但 `which` 命中不跳过）、`deveco_tool_in_prefers_deveco_dir`、`deveco_tool_in_falls_back_to_which`、
  `host_ohos_triple_matches_ohos_host_target`。

### D3. 设备 ABI 探测失败告警

- `ohos.rs` 新增 `autodetect_device_triple_for_with_warn(device: Option<&str>, run: &dyn Fn(&str, &[&str])
  -> Result<String, String>, warn: &mut dyn FnMut(&str)) -> Option<String>`（既有
  `autodetect_device_triple_for_with(device, run)` 委托为 `with_warn` 传 no-op，保留给既有测试）。
  失败分支告警：
  - `device.is_none()` 且 `first_device_serial` 为空 → `"no OHOS device detected; falling back to host
    architecture for target triple"`。
  - 显式 `device` 或首个设备执行 hdc 失败 → `"hdc probe failed for device <d>: <err>; falling back to
    host architecture"`。
  - 输出无法解析出 ABI/triple → `"unable to parse device ABI from hdc output; falling back to host
    architecture"`。
  - 成功 → 不告警。
- `autodetect_device_triple_for` 传 `|m| tracing::warn!("{m}")`。
- `request.rs` `Platform::Ohos` 分支：仅当 `triple.is_none()` 时调用探测（显式 `--target` 跳过探测与
  告警）：
  `let probed = if triple.is_none() { get_ohos_tools().and_then(|tools|
  tools.autodetect_device_triple_for(device.as_deref())) } else { None };`。
- 测试（`ohos/tests.rs`）：`autodetect_device_triple_warns_when_no_device`、
  `autodetect_device_triple_warns_on_hdc_failure`、`autodetect_device_triple_warns_on_unparseable_output`、
  `autodetect_device_triple_does_not_warn_on_success`（收集 `Vec<String>` 断言文案前缀）；
  源码守卫 `autodetect_device_triple_for_uses_tracing_warn`（`include_str!("ohos.rs")` 生产段中
  `autodetect_device_triple_for` 函数体含 `tracing::warn!`）。

### D4. Unix 包装器完整 triple 约定注释与 UT

- 保留现有行为：Unix `ohos_cc`/`ohos_cxx`/`ohos_linker` 使用完整 Rust triple
  `{triple}-clang`/`{triple}-clang++`；Windows 使用 `clang.exe`/`clang++.exe` 并写 `.cmd` shim
  （`--target=<sysroot_target> --sysroot="<sysroot>"`）。
- 在 `ohos_cc`/`ohos_cxx`/`ohos_linker` 文档注释说明：DevEco/OpenHarmony SDK `llvm/bin` 在 Unix 上
  提供以**完整 Rust target triple** 命名的 POSIX shell 包装器（本机实测
  `aarch64-unknown-linux-ohos-clang` 为 `#!/bin/sh`，内部调用 `clang -target aarch64-linux-ohos
  --sysroot=$SOURCE/../../sysroot -D__MUSL__`）；Windows 上 SDK 只提供 `clang.exe`/`clang++.exe`，
  故用 `.cmd` shim 显式传 `--target`/`--sysroot`。注释引用 `sysroot_target` 映射。
- 测试：`#[cfg(not(windows))] ohos_cc_cxx_linker_use_full_triple_wrappers`（对 `aarch64`/`armv7`/
  `x86_64`/`i686` 断言返回路径文件名 `{triple}-clang`/`{triple}-clang++`）；`#[cfg(windows)]`
  `ohos_windows_tool_uses_clang_exe_and_shim`；源码守卫 `ohos_tool_docs_mention_full_triple_wrappers`
  （三个函数文档/附近注释含 `full` 与 `aarch64-unknown-linux-ohos-clang` 说明）。
- 不改查找逻辑。

### D5. `dx doctor` OHOS 段扩展、PATH 回退、错误原因保留、Setup OHOS 行

- `display_hdc(result: Result<PathBuf>) -> String`（保持既有 `anyhow::Result` 参数类型）：`Ok(p)` →
  `display_existing(Some(&p))`；`Err(e)` → `format!("not found ({e})")`（保留原因）。
- `ohos_doctor_report` 的 `ohpm`/`hvigorw` 改为经 `deveco_tool_in(deveco_home().as_deref(),
  ["tools","ohpm","bin"], ["ohpm.bat","ohpm"], ...)` / `deveco_tool_in(deveco_home().as_deref(),
  ["tools","hvigor","bin"], ["hvigorw.bat","hvigorw"], ...)` 得 `Option<PathBuf>`，再
  `display_existing(...)`——与 `OhosTools::ohpm()/hvigorw()` 的 PATH 回退一致。
- `OhosDoctorReport` 增加字段（均为 `String`，展示用；`pub(crate)`）：`cc`, `cxx`, `linker`, `ar`,
  `ranlib`, `sysroot`, `lldb_server`, `devices`, `hints: Vec<String>`。填充规则（有 `tools` 时）：
  `triple = host_ohos_triple(Triple::host().architecture)`；`cc` = `display_existing(Some(&tools.ohos_cc(
  &triple)))`、`cxx` 同 `ohos_cxx(&triple)`、`linker` = `tools.ohos_linker(&triple).ok()` 经
  `display_existing`、`ar`/`ranlib` = `tools.ar_path()`/`tools.ranlib()`、`sysroot` =
  `display_existing(Some(&tools.sysroot()))`、`lldb_server` = `tools.lldb_server(&triple).ok()` 经
  `display_existing`；`triple` 解析失败时 `cc`/`cxx`/`linker`/`lldb_server` 显示
  `"unsupported host architecture"`；无 `tools` 时上述均为 `"not found"`。
- `hints` 由缺失项生成（稳定顺序）：缺 native root → `"set DEVECO_HOME to your DevEco Studio
  installation or OHOS_SDK_NATIVE to the SDK native root"`；缺 `ohpm`/`hvigorw`/`hdc` → `"install
  DevEco Studio tools or add ohpm/hvigorw/hdc to PATH"`；缺任意 Rust target →
  `"rustup target add <missing targets>"`（缺失 target 以空格连接）；缺 `cc`/`cxx`/`linker`/`sysroot`
  → `"OHOS SDK native root looks incomplete; reinstall SDK Native components"`。无缺失 → `hints` 为空。
- `ohos_doctor_report_with(rustlib: &Path, tools: Option<&OhosTools>, deveco_home: Option<&Path>,
  which: &dyn Fn(&str) -> Option<PathBuf>, devices: &str) -> OhosDoctorReport` 供测试注入；
  `ohos_doctor_report(rustlib, tools: Option<&OhosTools>)` 真实包装（`deveco_home().as_deref()`、
  `which::which`、`devices = tools.and_then(|t| t.first_device_serial()).unwrap_or_else(|| "none".into())`）。
- `render()`、`ohos_doctor_section`、`ohos_toolchain_lines` 与输出块扩展：保持既有 `OHOS` 标题与
  `sdk native`/`hdc`/`ohpm`/`hvigorw` 行；新增 `cc`/`cxx`/`linker`/`ar`/`ranlib`/`sysroot`/
  `lldb-server`/`devices` 行与 `hint:` 行（逐条）。`OHOS_RUST_TARGETS` 列表不变。
- Setup 文案（`cli/doctor.rs` Setup println 区域）新增 OHOS 行：
  `"  OHOS: install DevEco Studio (SDK auto-detected; or set DEVECO_HOME / OHOS_SDK_NATIVE),
  companion deps via DIOXUS_OHOS_ABILITY_SRC, and run `dx doctor` to verify"`。既有行不变。
- 测试：更新 `doctor_ohos_report_lists_tools_and_targets`（含无 tools 场景 + 新字段/提示）、
  `doctor_display_helpers_handle_missing_paths`（`display_hdc` 错误保留）；新增
  `doctor_ohos_tool_paths_use_path_fallback`（`tools = Some`、`deveco_home = None`、`which` 命中 →
  显示 PATH 路径）、`doctor_ohos_missing_tool_gives_hint`（缺失 cc/rust target → hints 含对应文案）、
  `doctor_display_hdc_preserves_error_reason`、`doctor_setup_prints_ohos_line`（源码守卫
  `doctor.rs` 含 `OHOS: install DevEco Studio`）。

### D6. 平台判定：`resolve_build_platform`（参数冲突拒绝与 `--target *-ohos` 推导）

- `request.rs` 删除 `effective_platform`，新增：

  ```rust
  pub(crate) fn resolve_build_platform(
      platform: Platform,
      bundle: Option<BundleFormat>,
      target: Option<&Triple>,
  ) -> Result<Platform>
  ```

  记 `t = target.map(|t| t.to_string())`，`target_ohos = t.as_deref().is_some_and(|s|
  s.ends_with("-ohos"))`，`target_other = t.is_some() && !target_ohos`。规则按序：
  1. `platform == Platform::Ohos` 且 `bundle == Some(b)` 且 `b != BundleFormat::Ohos` → `Err`：
     `"--platform ohos conflicts with --bundle {b}; use --bundle ohos or omit --bundle"`。
  2. `platform == Platform::Ohos` 且 `target_other` → `Err`：
     `"--platform ohos conflicts with --target {t}; use a *-ohos target"`。
  3. `platform != Platform::Unknown && platform != Platform::Ohos` 且 `target_ohos` → `Err`：
     `"--target {t} is an OpenHarmony target; use --platform ohos or omit --platform"`。
  4. `bundle == Some(BundleFormat::Ohos)` 且 `target_other` → `Err`：
     `"--bundle ohos conflicts with --target {t}; use a *-ohos target or omit --bundle"`。
  5. `platform == Platform::Unknown` 且 `bundle == Some(b)` 且 `b != BundleFormat::Ohos` 且 `target_ohos`
     → `Err`：`"--bundle {b} conflicts with --target {t}; use --bundle ohos or omit --bundle"`。
  6. `platform == Platform::Unknown` 且 (`bundle == Some(BundleFormat::Ohos)` 或 (`bundle` 为 `None` 且
     `target_ohos`)) → `Ok(Platform::Ohos)`。
  7. 其余 → `Ok(platform)`（保持既有：显式平台优先于 `--bundle ohos`，如 `(Web, Some(Ohos)) =>
     Web`、`(Android, Some(Ohos)) => Android`、`(Unknown, Some(Android), None) => Unknown`）。
- `BuildRequest::new` L715 改为先克隆目标再解析，避免移动/多次读取 `args.target`：
  `let target_arg = args.target.clone();`
  `let platform = resolve_build_platform(args.platform, args.bundle, target_arg.as_ref())?;`
  原 L874 `let mut triple = args.target.clone();` 改为 `let mut triple = target_arg;`。
- 测试：将 `effective_platform_derives_ohos_from_bundle_only_when_platform_unknown` 改为
  `resolve_build_platform_matrix`：保留 `(Unknown, Some(Ohos), None) => Ok(Ohos)`、
  `(Web, Some(Ohos), None) => Ok(Web)`、`(Android, Some(Ohos), None) => Ok(Android)`、
  `(Unknown, Some(Android), None) => Ok(Unknown)`、`(Unknown, None, None) => Ok(Unknown)`、
  `(Ohos, None, None) => Ok(Ohos)`、`(Ohos, Some(Ohos), None) => Ok(Ohos)`、`(MacOS/Windows/Linux/Ios/
  Server/Liveview, Some(Ohos), None) => Ok(原平台)`；新增 `(Unknown, None, Some(aarch64-unknown-linux-ohos))
  => Ok(Ohos)`、`(Ohos, Some(Ohos), Some(aarch64-unknown-linux-ohos)) => Ok(Ohos)`、
  `(Unknown, Some(Web), Some(aarch64-unknown-linux-ohos)) => Err`（含 `--bundle web conflicts with
  --target`）、`(Unknown, Some(Ohos), Some(x86_64-unknown-linux-gnu)) => Err`（含 `--bundle ohos
  conflicts with --target`）、`(Ohos, Some(Web), None) => Err`（含 `--platform ohos conflicts with
  --bundle web`）、`(Ohos, None, Some(x86_64-unknown-linux-gnu)) => Err`（含 `--platform ohos conflicts
  with --target`）、`(Web, None, Some(aarch64-unknown-linux-ohos)) => Err`（含 `is an OpenHarmony
  target`）；更新源码守卫为 `build_request_new_resolves_platform_before_reads`（`args.platform` 出现
  1 次、`resolve_build_platform` 调用先于 `platform` 首次读取、`args.target` 不再直接 `.clone()` 两次）。

### D7. `OhosConfig` 新增 `icon`/`app_name`/`version_name` 与解析优先级

- `config/manifest.rs` `OhosConfig` 增加：
  `icon: Option<String>`、`app_name: Option<String>`、`version_name: Option<String>`（`#[serde(default)]`，
  与现有字段风格一致；测试 `test_parse_ohos_app_metadata_fields` 覆盖三字段与缺省）。
- `ohos_manifest.rs` 新增解析 helper（纯函数，便于单测）：
  - `ohos_app_name(config: &DioxusConfig, bundled_app_name: &str) -> Result<String>`：`[ohos] app_name`
    （trim 非空、无控制字符）→ `[application] name`（同上校验，若配置了）→ `bundled_app_name`。空串/纯
    空白/含控制字符 → `Err`（消息含字段名 `ohos.app_name` / `application.name`）。
  - `ohos_version_name(config: &DioxusConfig, crate_version: &str) -> Result<String>`：`[ohos] version_name`
    → `[bundle] version` → `crate_version`；校验同上（消息含字段名）。
  - `ohos_icon_source(config: &DioxusConfig, crate_dir: &Path) -> Result<Option<PathBuf>>`：`[ohos] icon`
    → `[bundle] icon` 首项；trim 非空（显式空串报错）；相对路径相对 `crate_dir`；绝对路径保持；PNG
    校验在写入阶段（D8）。
- `request.rs` 的 `OhosManifestFields`（L672）增加 `app_name: String`, `version_name: String`,
  `icon: Option<PathBuf>`；`resolve_ohos_manifest_fields(config, package_description, executable_name,
  bundled_app_name, crate_dir) -> Result<OhosManifestFields>`（L681）扩展；`version_code` 仍由
  `self.ohos_version_code()?` 计算（公式不变；`version_name`/`[bundle] version` 只影响 `versionName`）。
- `build_ohos_app_dir`：`OhosHandlebarsObjects.app_name` 用解析后的 `app_name`，`version` 用解析后的
  `version_name`；`version_code` 不变；字段集合不变（`ohos_handlebars_data_omits_unused_fields` 保持
  通过）。`app.json5.hbs` 的 `versionName "{{version}}"` 与 `oh-package.json5.hbs` 的 `"version":
  "{{version}}"` 均取 `version_name`（两者同源，文档注明）。
- 测试（`ohos_manifest.rs`/`request.rs` 测试模块）：`ohos_app_name_precedence`（三档）、
  `ohos_version_name_precedence`（三档）、`ohos_icon_prefers_ohos_then_bundle_first`、
  `ohos_app_metadata_rejects_blank_and_control_chars`、`ohos_manifest_fields_resolve_config_and_metadata`
  更新（新增字段断言）。

### D8. 应用图标：配置优先、缺失/无效告警回退、空文件修复

- `ohos_project.rs` 新增：

  ```rust
  pub(crate) fn write_ohos_app_icons_with(
      root: &Path,
      icon: Option<&Path>,
      warn: &mut dyn FnMut(&str),
  ) -> Result<()>
  ```

  目标 5 处：`AppScope/resources/base/media/background.png`、
  `AppScope/resources/base/media/foreground.png`、
  `entry/src/main/resources/base/media/background.png`、
  `entry/src/main/resources/base/media/foreground.png`、
  `entry/src/main/resources/base/media/startIcon.png`（与 `build_ohos_app_dir` L3329–3417 现有 5 次调用
  一一对应）。
  行为：
  - `icon = Some(path)`：读取文件；文件不存在/不可读 → `warn("OHOS app icon <path> not found/unreadable;
    falling back to placeholder")` 并回退占位；0 字节或非 PNG 签名（`\x89PNG\r\n\x1a\n`）→
    `warn("OHOS app icon <path> is not a valid PNG; falling back to placeholder")` 并回退占位；有效
    PNG → 写 5 个目标（覆盖已有内容，包括自定义与占位）。**配置了但无效时回退占位同样覆盖生成目录中
    既有自定义 PNG（有意行为，文档注明）**。
  - `icon = None`：对每个目标调用 `write_ohos_placeholder_png`：缺失 → 写占位；内容等于
    `PLACEHOLDER_PNG` → 不重写；0 字节空文件 → 视为缺失写占位；其它非空内容 → 保留（自定义）。
- `write_ohos_placeholder_png` 改为：
  `match fs::read(path) { Err(e) if e.kind() == ErrorKind::NotFound => write_placeholder(path),
  Err(e) => Err(e).with_context(...), Ok(bytes) if bytes.is_empty() || bytes == PLACEHOLDER_PNG =>
  write_placeholder(path), Ok(_) => Ok(()) }`（`Err(other)` 传播 IO 错误，不静默忽略）；文档注释同步
  （"empty file is treated as missing"）。`PLACEHOLDER_PNG` 常量不变。
- `build_ohos_app_dir` 用 `write_ohos_app_icons_with(&app_dir, fields.icon.as_deref(), &mut |m|
  tracing::warn!("{m}"))` 替换 5 处 `write_ohos_placeholder_png` 调用；源码守卫
  `build_ohos_app_dir_uses_write_ohos_app_icons`（`request.rs` 生产段不再出现
  `write_ohos_placeholder_png` 调用）。
- 测试（`ohos_project/tests.rs`）：`app_icons_missing_writes_placeholder_to_all_targets`、
  `app_icons_valid_png_copied_to_all_targets`（5 目标字节等于源）、
  `app_icons_missing_path_warns_and_falls_back`、`app_icons_empty_file_warns_and_falls_back`、
  `app_icons_invalid_png_warns_and_falls_back`、`app_icons_without_config_preserves_custom_content`、
  `app_icons_without_config_overwrites_empty_file`（替代/改写既有
  `placeholder_icon_preserves_empty_custom_file`，该测试改为断言覆盖）、
  `placeholder_icon_writes_when_missing` 保持。

### D9. `RunningOhpm` 阶段文案

- `serve/output.rs::build_stage_tui_line(RunningOhpm)` 与 `cli/run.rs::build_stage_log_line(RunningOhpm)`
  均返回 `"Running ohpm install and hvigorw assembleApp"`。`BuildStage` 枚举与 `status_running_ohpm()`
  不变；文档注明该阶段执行 `ohpm install`（按需）+ `hvigorw assembleApp`。
- 测试：更新 `build_stage_tui_line_uses_ohpm_wording`、`build_stage_log_line_uses_ohpm_wording`、
  `build_stage_log_line_covers_every_progress_stage`；新增 `build_stage_lines_mention_hvigorw_assemble`
  （TUI 与 log 两处均含 `hvigorw assembleApp`）。

### D10. Scaffold 依赖版本 upsert 与 pin 一致性

- `ohos_scaffold.rs`：
  - 新增 `upsert_pinned_string_dep(table, key, version)`：无论 key 是否存在，覆盖为字符串
    `version`（若原值是 inline table/其它类型也替换为字符串）；用于 `napi-ohos`/`napi-derive-ohos`/
    `napi-build-ohos`（`OHOS_NAPI_VERSION`）。`upsert_string_dep` 保留仅缺失插入语义，文档注明用于
    `log`（不覆盖用户版本）。
  - `upsert_inline_dep(table, key, entries)` 改为更新语义：若已有 inline table（或可转的 table），设置
    `entries` 的键；删除冲突源键——当 `entries` 含 `git` 时移除 `path`/`branch`/`tag`/`version`/`registry`
    （保留 `git`/`rev` 及 `features`/`default-features`/`package`/`optional`）；当 `entries` 含 `path` 时
    移除 `git`/`rev`/`branch`/`tag`/`version`/`registry`（保留 `features` 等）；若原值为字符串/其它，
    替换为 inline table。`update_ohos_cargo_toml_with_env` 中 `openharmony-ability` 与
    `openharmony-ability-derive` 使用 path 模式 `[("path", ...)]` 或 git 模式 `[("git",
    OHOS_ABILITY_REPO), ("rev", OHOS_ABILITY_REV)]`（现有调用不变，语义变为覆盖）。
  - `OHOS_ABILITY_REV` 注释注明来源（`deps-tauri3` 内 `openharmony-ability` 的 pin；同步 companion 时
    一并更新）与格式（短 git rev）；`OHOS_NAPI_VERSION` 注释注明与工作区 `Cargo.lock` 一致。
- 测试（`ohos_scaffold/tests.rs`）：`scaffold_updates_stale_napi_pins`（已有 `napi-ohos = "1.1"` →
  变为 `"=1.2.0"`）、`scaffold_updates_stale_ability_rev`（旧 rev → 新 rev，旧 branch/tag 被移除）、
  `scaffold_switches_ability_git_to_path_and_back`（git→path 移除 git/rev；path→git 移除 path）、
  `scaffold_preserves_extra_dep_keys`（`features`/`default-features`/`package`/`optional` 保留）、
  `scaffold_preserves_user_log_version`（`log = "0.4.99"` 不被覆盖）、
  `scaffold_napi_pin_matches_cargo_lock`（解析 `../Cargo.lock` 中 `napi-ohos`/`napi-derive-ohos`/
  `napi-build-ohos` 的 version 等于 `OHOS_NAPI_VERSION.trim_start_matches('=')`）、
  `ohos_ability_rev_is_short_git_rev`（8 位十六进制）。既有
  `scaffold_pins_ability_rev_and_exact_napi_version`、`scaffold_path_dependency_omits_ability_rev` 保持。

### D11. `platform.rs` OHOS 宿主判定

- 抽出纯函数（便于测试，不依赖编译期 cfg）：
  - `fn desktop_alias_platform(is_macos: bool, is_windows: bool, is_unix: bool, is_ohos: bool) ->
    Option<Platform>`：`is_ohos` 优先 → `Some(Platform::Ohos)`；否则 `is_macos` → `Some(MacOS)`，
    `is_windows` → `Some(Windows)`，`is_unix` → `Some(Linux)`，否则 `None`。
  - `fn host_bundle_format(is_macos: bool, is_windows: bool, is_linux: bool, is_ohos: bool) ->
    BundleFormat`：`is_ohos` → `Ohos`；`is_macos` → `MacOs`（与现有 `BundleFormat::host()` 分支一致）；
    `is_windows` → `Windows`；`is_linux` → `Linux`；否则 `BundleFormat::Web`（现有 fallback）。
- `Platform::from_identifier("desktop")` 调 `desktop_alias_platform(cfg!(target_os = "macos"),
  cfg!(target_os = "windows"), cfg!(unix), cfg!(target_env = "ohos"))`（返回 `None` 时保持既有 clap
  非法值报错路径）；`BundleFormat::host()` 调 `host_bundle_format(cfg!(target_os = "macos"),
  cfg!(target_os = "windows"), cfg!(target_os = "linux"), cfg!(target_env = "ohos"))`。`cfg!(unix)` 在
  OHOS 仍为 true，但 `is_ohos` 先判定。
- 测试（`platform.rs` 测试模块或 `cli/tests.rs`）：`desktop_alias_platform_matrix`（OHOS+unix → Ohos；
  macos → MacOS；windows → Windows；unix → Linux；none → None）、`host_bundle_format_matrix`
  （OHOS+linux → Ohos；linux → Linux；windows → Windows；macos → MacOs；全 false → Web）；源码守卫
  `platform_host_detection_checks_target_env_ohos`（`platform.rs` 生产段含 `target_env = "ohos"`）。

### D12. OHOS harness 用例与 `cli-harnesses/README.md`

- 已核实 CLI 仍保留 `--ohos` 别名（`platform.rs:102` `arg!(--ohos ...)`），既有
  `harness-mobile-cdylib` 的 `dx build --ohos` 与 `harness-fullstack-multi-target` 的 `dx build
  --platform ohos` 均与 D6 规则兼容（无 `--bundle`/`--target` 混用），保持既有断言。
- `test_harnesses.rs` 新增 case `harness-ohos-bundle`（紧随 `harness-mobile-cdylib`）：
  - fixture：`deps = r#"dioxus = { workspace = true, features = ["mobile"] }"#`，
    `TestHarnessBuilder::new("harness-ohos-bundle")`，`.lib_cdylib()`。
  - 步骤 1（无需 SDK）：`dx build --platform ohos --bundle web` 期望失败，输出含
    `--platform ohos conflicts with --bundle web`（D6 规则 1），断言非零退出。
  - 步骤 2（需 SDK/Rust target）：若 `skip_ohos_harness_if_unavailable("harness-ohos-bundle")` 返回
    `Some(reason)` → 打印 skip 并仅保留步骤 1 结论；否则 `dx build --target
    aarch64-unknown-linux-ohos`（不加 `--platform`）断言成功、产物平台 `BundleFormat::Ohos`、triple
    为 `aarch64-unknown-linux-ohos`、产物为 CDyLib。
  - `skip_ohos_harness_if_unavailable` 保持不变（打印 `SKIP {case}: {reason}`）。
- `packages/cli-harnesses/README.md`：平台解析列表新增 OHOS 条目（`--platform ohos` / `--bundle ohos` /
  `--target *-ohos` 推导；D6 冲突规则），说明 `harness-ohos-bundle` 覆盖内容、
  `skip_ohos_harness_if_unavailable` 的 skip 条件（D2）、生成目录每次运行被清理/重建。
- 测试：`harness_ohos_bundle_conflict_is_covered`（源码/结构断言 case 存在并含冲突参数）+
  `harness_fullstack_multi_target_includes_ohos_i686` 保持。

### D13. 部署端口可配置（bftpd / debugger host port，贯通 ftpget 与 bftpd 启动/匹配）

- `ohos_deploy.rs` 新增常量 `DIOXUS_OHOS_BFTPD_PORT = "DIOXUS_OHOS_BFTPD_PORT"`、
  `DIOXUS_OHOS_DEBUGGER_HOST_PORT = "DIOXUS_OHOS_DEBUGGER_HOST_PORT"`；保留
  `OHOS_BFTPD_PORT = 9021`、`OHOS_DEBUGGER_HOST_PORT = 10086` 为默认值。
- 新增纯 helper `resolve_ohos_port_with(default: u16, env_name: &str, get: &dyn Fn(&str) -> Option<String>,
  warn: &mut dyn FnMut(&str)) -> u16`：`None` 或 trim 后为空 → `default`；解析为 `u16` 且 `!= 0` →
  该值；否则 `warn("invalid {env_name}={raw}; using default {default}")` 并返回 `default`。
  `ohos_bftpd_port_with(get, warn)`/`ohos_debugger_host_port_with(get, warn)` 及真实包装
  `ohos_bftpd_port()`/`ohos_debugger_host_port()`（`env::var`，`tracing::warn!`）。
- bftpd 端口消费点全部贯通解析值：
  - `OhosBftpdPollConfig` 增加 `bftpd_port: u16`（`Default` 为 `OHOS_BFTPD_PORT`）；`from_env_with(get,
    warn)` 读取超时（既有逻辑）与 `bftpd_port`；`from_env()` 委托并传 `|m| tracing::warn!("{m}")`。
  - `ensure_ohos_bftpd_with` 用 `config.bftpd_port` 做 `ps` 匹配（`ohos_bftpd_process_running_for_port
    (&last_output, config.bftpd_port)`）与启动命令（`aa process ... -p "/system/bin/bftpd -D -p
    {port}"`）；该函数无 `fport` 逻辑（端口转发属 runner/devserver 路径）。
  - `ohos_bftpd_process_running(ps_output)` 使用 `ohos_bftpd_port()`（`_for_port` 保持参数化）。
  - 新增 `copy_ohos_staged_file_to_sandbox_with_port(hdc, device, application_id, staged_source,
    sandbox_target, bftpd_port: u16)`：内部调用 `ensure_ohos_bftpd_with(hdc, device, application_id,
    OhosBftpdPollConfig { bftpd_port, ..OhosBftpdPollConfig::from_env(|k| env::var(k).ok()) })`、
    `ensure_ohos_sandbox_dir_with_port(hdc, device, parent, bftpd_port)` 与 `ftpget -p <bftpd_port>`；
    既有 `copy_ohos_staged_file_to_sandbox` 委托 `ohos_bftpd_port()`。
  - 新增 `ensure_ohos_sandbox_dir_with_port(hdc, device, dir, bftpd_port: u16)`（`ftpget -p <bftpd_port>
    ... -M <dir>`）；既有 `ensure_ohos_sandbox_dir` 委托 `ohos_bftpd_port()`。
  - `ohos_open_command_plan` 不消费 bftpd 端口（其 `port` 参数为 devserver 端口），**保持签名与调用点
    不变**（`builder.rs:1973` 与 `builder/tests.rs:520` 守卫不受影响）；不新增 `ohos_open_command_plan_with_port`。
- debugger 端口消费点：
  - `ohos_debugger_attach_plan_with_port(url_scheme, device, pid, lldb_server, host_port: u16)`，既有
    `ohos_debugger_attach_plan` 委托 `ohos_debugger_host_port()`（移除函数体内 `let port =
    OHOS_DEBUGGER_HOST_PORT;`）；`ohos_debugger_attach_plan_or_err` 沿用包装。
  - `ohos_port_forward_cleanup_plan(device, devserver_port, debugger_host_port)` 保持纯函数（调用方传
    解析后的端口）。
  - `serve/runner.rs` 新增 `cleanup_ohos_port_forwards_with(&self, debugger_host_port: u16)`（构建清理
    计划并执行），`cleanup_ohos_port_forwards(&self)` 委托 `cleanup_ohos_port_forwards_with(
    ohos_debugger_host_port())`；移除 `OHOS_DEBUGGER_HOST_PORT` 导入。
- 测试：`resolve_ohos_port_with_defaults_on_none_and_empty`、`..._accepts_valid_port`、
  `..._rejects_zero_and_non_numeric_with_warning`、`ohos_bftpd_poll_config_reads_port_env`、
  `ohos_bftpd_process_running_for_port_matrix`（`-p 9022` 与端口 9022 → true、端口 9021 → false）、
  `ohos_debugger_attach_plan_uses_resolved_host_port`、`cleanup_plan_uses_resolved_debugger_port`、
  `cleanup_ohos_port_forwards_with_uses_given_port`（`runner.rs` 注入 10087 → 计划含 `tcp:10087`）；
  源码守卫：`ohos_deploy_ftpget_uses_port_param`（`ohos_deploy.rs` 生产段 `copy_ohos_staged_file_to_sandbox_with_port`
  与 `ensure_ohos_sandbox_dir_with_port` 使用 `bftpd_port` 而非 `OHOS_BFTPD_PORT` 字面量）、
  `ohos_debugger_plan_uses_single_host_port_constant`（无字面量 `"10086"`，经 `ohos_debugger_host_port()`）、
  `runner_shutdown_uses_debugger_port_constant`（`runner.rs` 含 `ohos_debugger_host_port(` 且无
  `OHOS_DEBUGGER_HOST_PORT` 直接导入）。

### D14. 默认权限 `PRINT` 与 `WINDOW_TOPMOST`

- `ohos_manifest.rs` 新增常量 `PRINT_PERMISSION = "ohos.permission.PRINT"`、
  `WINDOW_TOPMOST_PERMISSION = "ohos.permission.WINDOW_TOPMOST"`；`ohos_request_permissions(config)`
  顺序：`INTERNET` → `PRINT` → `WINDOW_TOPMOST` →（`[ohos] background_modes` 非空时）
  `KEEP_BACKGROUND_RUNNING` → 统一映射（既有 `OHOS_UNIFIED_PERMISSIONS` 逻辑不变）→ 显式
  `[ohos] permissions`（trim/校验/去重）；全部 `push_unique` 去重。
- 默认 reason 沿用 `permission_reason_value` 既有默认格式：`format!("{app_name} needs this permission
  to run")`（与 `INTERNET` 等一致）；`[ohos.permission_reasons]` 同名覆盖优先（既有逻辑）。
- 设计说明：两者按 OpenHarmony 权限定义通常为 normal 级别（系统自动授予、无用户弹窗）；默认声明避免
  `print` 与 `always_on_top` 在真机上静默失败/权限拒绝；不引入其他权限（避免权限膨胀）。**权限级别
  证据待核实**：本地 SDK 与仓库无 `permission_definitions.json`，`normal` 级与无需 ACL 的断言记为
  审核待验项，与 `usedScene.when` 一并写入状态报告与手动测试章节；若真机/构建发现需 `system_basic`
  或 ACL，按 PM 交接项上报，不扩大默认权限。
- `module.json5.hbs` 的 `usedScene.when = "inuse"` 不变，新增模板 UT
  `module_json_permission_used_scene_is_inuse`。
- 更新 `OhosConfig.permissions` 文档注释（默认权限列表与覆盖/追加语义）。
- 测试更新：`ohos_default_permissions_include_print_and_topmost`（默认 `[INTERNET, PRINT, WINDOW_TOPMOST]`）；
  `ohos_permissions_are_deduplicated`（显式重复 `PRINT` 不重复）；`ohos_permission_reason_overrides_print_and_topmost`
  （默认 `"<app_name> needs this permission to run"`；覆盖为 `"Keep on top"`）；
  `ohos_manifest_fields_resolve_config_and_metadata`、`ohos_permission_entries_requires_no_app_name`、
  L819 附近断言同步（含 `PRINT`/`WINDOW_TOPMOST`）。

### D15. 补丁栈重生成、上游矩阵与 companion 同步清单

- 前置：p1–p4 已提交；`git status --porcelain -- Cargo.toml Cargo.lock .gitignore packages examples`
  为空（测试产生的 `packages/cli-harnesses/*/Cargo.toml` 空行噪声先还原）；本 phase 全部代码/文档提交
  后执行（生成补丁需包含 p5 变更，因此在 p5 实现完成、回归通过、提交后作为最后一步；tasks.md 中列为
  独立末尾组并注明"提交后执行"）。
- 命令：`pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/ohos/generate-patches.ps1 -UpstreamTag
  v0.7.11 -SourceRef HEAD`；校验：`pwsh -NoProfile -ExecutionPolicy Bypass -File
  scripts/ohos/validate-patches.ps1`（及 `-CheckOnly` 适用处）。
- 重生成后核对 `patches/manifest.json`：`schemaVersion == 1`、`branch == "ours/ohos/v0.7.11"`、
  `upstream.tag == "v0.7.11"`、`upstream.commit == "0527dab1d1a1da1a34a8eee08499d05ba737cd3b"`、
  `sourceCommit` 为新 HEAD、`includedPaths == ["Cargo.toml","Cargo.lock",".gitignore","packages",
  "examples"]`、`seriesDir == "patches/v0.7.11"`、补丁数量等于 `patches/v0.7.11/*.patch` 文件数、
  `upstreamMatrix` 含 v0.7.11 支持与 v0.7.10/v0.8.x 不支持、`unsupportedFeatures == ["rwh_04","rwh_05"]`、
  `upstreamDocs` 路径存在；`patches/v0.7.11` 中不出现 `deps-tauri3/**`、`deps-eulogize/**`、
  `notes/**`、`.github/**`、`.mcp.json`、`.cargo/config.toml`、`signing/**` 的路径（排除项验证）。
- `patches/UPSTREAM_MATRIX.md` 更新：版本矩阵（v0.7.11 支持；v0.7.10、v0.8.x 不支持）；依赖契约表
  ——muda `0.19.1` → companion `muda/`（65 文件，sha256 `235744ebd8c67cc59980adc9b56259ca9772f3d92d95335911d12de5bc1d9f6f`）、
  tray-icon `0.24.0` → companion `tray-icon/`（37 文件，sha256
  `b8a6f9757c81651d84caff71a3769190b312b8a46baa053006f60d8a8e73b0c1`），合计 102 文件 sha256
  `4f5efeeaead975a60d000f998e8e2bbc795d7713441e8bcd197fd8fc29165081`（引用 p1 design Pin 表）；
  companion 仓 `ljy9812/dioxus-ohos-deps` 布局 `muda/`、`tray-icon/`、`tao/`、`wry/`、`openharmony-ability/`；
  `dioxus-desktop` 侧改名 path 依赖 `muda_ohos`/`tray_icon_ohos`（`default-features = false`）、根
  `Cargo.toml` 无 `[patch.crates-io]`（引用 p2 D15）；`rwh_04`/`rwh_05` 列入 `unsupportedFeatures`
  （`rwh_06` 支持，引用 `patches/upstream/rwh-04-05.md`）；r6 p1–p4 摘要与 tao/wry/ability companion
  同步（引用 p3 D15 文件清单与 commit 回填）；companion commit "同步后回填"。
- `patches/README.md`：更新过时的 `ohos-adaptation-fixes-p1` companion 注记 → 指向 r6 当前状态、
  实测补丁数量与 companion 同步清单；保留 0.8 重放步骤（fetch tags → 新分支 → `git am --3way` →
  验证 → `generate-patches` → `validate-patches` → 更新 pin/矩阵）；不写"已同步/push 完成"。
- `patches/upstream/tao-wry-ability.md` 与 `patches/upstream/rwh-04-05.md`：按需更新（p3/p4 实现后的
  companion 版本引用与 rwh 说明）；如无变化保持。
- Companion 同步清单（写入 `patches/UPSTREAM_MATRIX.md` 或 `notes/ohos-setup.md` 并引用 p1/p3）：
  1. `git clone <companion repo>` 到 `deps-tauri3` 布局对应目录（或 PM 既有工作副本）。
  2. 复制 p1 Pin 表 `deps-tauri3/muda`、`deps-tauri3/tray-icon`（102 文件，校验 sha256）。
  3. 复制 p3 D15 列出的 `tao/`、`wry/`、`openharmony-ability/` 文件（`tao/src/ohos_pure.rs`、
     `tao/src/platform/ohos.rs`、`tao/src/window.rs`、`tao/src/platform_impl/ohos/{event_loop.rs,window.rs}`；
     `wry/src/ohos_pure.rs`、`wry/src/custom_protocol_workaround.rs`、`wry/src/ohos/mod.rs`、
     `wry/src/lib.rs`；`openharmony-ability/crates/ability/src/{app/mod.rs,app/geometry.rs,lifecycle.rs,event.rs}`、
     `crates/plugin-webview/src/protocol.rs`、`plugin-resource/src/lib.rs`、`plugin-autostart/src/lib.rs`、
     `plugin-clipboard/src/mime.rs`、`plugin-accessibility/src/lib.rs`、`plugin-notification/src/lib.rs`、
     `native_ability/src/main/ets/ability/NativeWindowAbility.ets`、
     `native_ability/src/main/ets/window/{WindowManager.ets,WindowEventObserver.ets}`、
     `native_ability/src/test/LocalUnit.test.ets`、`plugins/{app-control,window,resource,autostart,accessibility,notification,clipboard}/src/main/ets/*.ets`；
     不触碰 `deps-tauri3/{muda,tray-icon}`；无 `tao/src/platform_impl/ohos/mod.rs`）。
  4. 在 companion 仓 commit 并 push（**由 PM 执行**）；回填 companion commit 到 p1 Pin 表与
     `patches/UPSTREAM_MATRIX.md`。
- 门控：`validate-patches.ps1` 通过（输出记录到 handoff）。

### D16. 文档收口

- `D:\xuqiu\dioxus-ohos\notes\dioxus-ohos-adaptation-status-report.md`：
  - 按 roadmap 澄清决策 7 分类表更新能力分类（支持/降级/平台限制），逐行标注对应 phase；不夸大、
    不把平台限制写成支持。
  - 新增 r6 章节：p1–p4 结果摘要（引用各 phase handoff）、p5 结果（CLI 修复、补丁栈、文档）、只读审计
    （`notes/ohos-adaptation-code-audit-2026-12-23.md`）发现处理状态摘要与链接。
  - §3.5.9 Route A 标注完成（muda 0.19.1 / tray-icon 0.24.0 fork pin、companion 仓布局、改名 path 依赖）。
  - §4 概览与 §5.4 覆盖率：补丁数按实测（重生成后 manifest/文件数）、测试计数（`cargo test` 实测
    数量）、覆盖率（llvm-cov 实测增量/基线 `0ad02b914`）回填；不保留 103 等过时数字。
  - §5.5：openspec change 链接（r6 p1–p5）、审计发现链接、`validate-patches.ps1` 结果。
  - §6.1/6.2/6.3：平台限制与待真机项与分类表一致；`usedScene.when = "inuse"` 与 `PRINT`/`WINDOW_TOPMOST`
    权限级别审核待验记录；真机未验证项明确标注「待真机验证」，不伪造 PASS。
- `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`：沿用中文序号追加 `## 二十一、r6 真机手动测试`
  （沿用 §20 表格式）：主窗口 hide/close/show（p3/p4）、print 权限（D14）、always_on_top 权限（D14）、
  运行期深链接、Route A 菜单/托盘图标与状态栏（p1/p2）、目录多选、MIME 过滤、通知授权（p3）、应用
  图标（D8）、`usedScene.when` 与权限级别审核（D14）、SDK 自动探测（D1）、doctor 输出（D5）、
  `--target *-ohos` 推导（D6）、端口环境变量（D13）等；每项「结果」列填「待真机验证」或实测结果（仅当
  本机设备可用时）。
- `D:\xuqiu\dioxus-ohos\notes\ohos-setup.md`：新增 DevEco 内置 SDK 自动探测（`<DEVECO_HOME>/sdk/default/
  openharmony/native`）、Windows `USERPROFILE` 回退、`.meat` 显式 opt-in `DIOXUS_OHOS_MEAT_SDK_DIR`、
  companion `muda/`/`tray-icon/` 与 `DIOXUS_OHOS_ABILITY_SRC`、环境变量表（`OHOS_SDK_NATIVE`、
  `DEVECO_HOME`、`DEVECO_STUDIO_HOME`、`DIOXUS_OHOS_MEAT_SDK_DIR`、`DIOXUS_OHOS_ABILITY_SRC`、
  `DIOXUS_OHOS_BFTPD_PORT`、`DIOXUS_OHOS_DEBUGGER_HOST_PORT`、`DIOXUS_OHOS_BFTPD_TIMEOUT_MS`）、
  `dx doctor` 验证步骤。
- 仓库 `README.md`（L238–260 OHOS workspace dependencies 段）与 `AGENTS.md`（L84–88 OHOS 段）：仅
  更新与 OHOS 相关条目（companion 仓 `ljy9812/dioxus-ohos-deps`、muda/tray-icon fork pin、环境变量、
  补丁栈/validate 命令、scope 说明）；不添加无关内容。
- 不创建新文档（除上述更新外）；不触碰 `signing/`。

### D17. 最终回归与覆盖率

- 环境（PowerShell）：`. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；
  `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；同一时间仅
  运行一条 cargo 命令；测试后还原 `packages/cli-harnesses/*/Cargo.toml` 空行噪声。
- 门控（按顺序，全部通过并记录实测输出到 handoff）：
  1. `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/host-check.ps1`（含 runner ohos target
     check）。
  2. `cargo test -p dioxus-cli --bin dx`（测试数量与结果回填文档）。
  3. `cargo test -p dioxus-cli-config`。
  4. `cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`。
  5. 跨平台非回归：`cargo check -p dioxus-cli -p dioxus-cli-config --all-targets`（host）、
     `cargo test -p dioxus-desktop --lib`（若 p5 不触碰 desktop，仅确认未回归；耗时过长时记录为
     host-check 覆盖项并说明）。
  6. OHOS target check：`cargo check -p example-ohos-runner --target aarch64-unknown-linux-ohos
     --features "mobile autotest"`（host-check 已含则记录复用）。
  7. `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/ohos/validate-patches.ps1`。
  8. llvm-cov 增量覆盖率：基线 `0ad02b914`，目标 ≥80% host 可插桩增量行（`cargo llvm-cov` 命令与
     既有 phase 一致）；结果回填状态报告 §5.4。
  9. 设备可用时：`example-ohos-runner` 真机回归 + `notes/manual-tests-ohos.md` §二十一 结果更新；不可用时
     如实标注「待真机验证」，不阻塞 host 门控。
- 提交：p5 实现完成后由实现者按仓库约定提交（不 push）；p5 设计阶段只写设计产物。

## Risks / Trade-offs

- **DevEco 内置 SDK 候选顺序**：`deveco_home()/sdk/default/openharmony/native` 优先于
  `%LOCALAPPDATA%/OpenHarmony/Sdk` 可能改变既有用户选中的 SDK 版本（若两者都存在）。缓解：只在本机
  DevEco 内置 SDK 存在时命中；`OHOS_SDK_NATIVE` 等显式环境变量仍最高优先级
  （`resolve_ohos_native_root_with` 先读显式环境变量）；文档注明顺序。
- **`.meat` 改为显式 opt-in**：依赖 `~/.meat/sdk` 隐式探测的旧用户需设置 `DIOXUS_OHOS_MEAT_SDK_DIR`。
  缓解：告警/文档（D5 hints、`ohos-setup.md`）说明；测试明确无隐式 `.meat`。
- **`resolve_build_platform` 新增冲突错误**：既有脚本若混用 `--platform ohos --bundle web`、
  `--platform linux --target aarch64-unknown-linux-ohos`、`--bundle web --target aarch64-unknown-linux-ohos`
  或 `--bundle ohos --target x86_64-unknown-linux-gnu` 会由成功变失败。缓解：错误消息给出修复建议；
  `test_harnesses.rs` 既有 OHOS case 核对（`--ohos` 别名存在，`--platform ohos` 不混用 bundle）；
  roadmap 明确要求冲突校验。
- **默认权限 `PRINT`/`WINDOW_TOPMOST`**：可能被视为权限膨胀；权限级别（normal 级、无弹窗、无需 ACL）
  缺仓内/SDK 定义证据。缓解：直接支撑 `print`/`always_on_top` 真机可用；`[ohos] permissions` 显式
  列出仍去重；权限级别与 `usedScene.when` 一并记为审核待验项，真机/构建若要求更高权限按 PM 交接项
  上报，不扩大默认集合。
- **图标覆盖语义**：配置图标（有效）会覆盖生成目录中既有自定义 PNG；配置了但无效时回退占位同样覆盖
  既有自定义 PNG（与无配置保留语义不同，有意）；无配置时保留非空自定义内容，仅覆盖空文件/占位。
  缓解：测试覆盖 7 种组合；spec 与文档明确说明优先级。
- **`write_ohos_placeholder_png` 空文件修复**：之前保留空文件的用户会看到占位图标；IO 错误（非
  NotFound）传播为构建错误。缓解：空文件本就是坏图标；告警/文档注明。
- **scaffold 覆盖已有 napi 版本/ability 源键**：可能覆盖用户有意固定的版本。缓解：仅覆盖 OHOS 管理
  的三个 napi 依赖与 ability 两个依赖的源键，保留 `features`/`package` 等与用户 `log` 版本；文档与
  测试固化。
- **端口环境变量**：非法值告警回退默认；bftpd 端口贯通 ps 匹配、bftpd 启动命令、`ftpget`（拷贝与
  建目录）三处，避免监听端口与客户端端口不一致；多设备并发仍需用户显式设置不同端口。
- **补丁重生成依赖工作区干净**：`generate-patches.ps1` 拒绝 dirty includedPaths；p5 任务排在提交后，
  若期间其他改动出现需重新运行；生成产物大小/数量变化需 `validate-patches.ps1` 验证。
- **文档实测数字**：测试计数/覆盖率/补丁数依赖实际运行；实现者必须用实测值回填，不得沿用旧数字；
  无设备时真机项保持「待真机验证」。
- **跨边界缺陷**：若 p1–p4 代码有需修复项，p5 不改其 crate，作为 handoff 项上报 PM。

## Test Design

### 测试策略

- 全部行为变更以 host 可运行 UT 为主（`packages/cli`、`packages/cli-config`），纯函数 + 注入式探针
  （`OhosHarnessProbe`、`ohos_doctor_report_with`、`autodetect_device_triple_for_with_warn`、
  `resolve_ohos_port_with`、`resolve_build_platform`、`deveco_tool_in`、`desktop_alias_platform`/
  `host_bundle_format`、`cleanup_ohos_port_forwards_with`）避免依赖真实 SDK/设备/环境变量。
- 源码守卫测试用 `include_str!` + `split("#[cfg(test)]").next()` 固定"生产段"断言（无字面量 `"10086"`、
  无直接 `write_ohos_placeholder_png` 调用、`resolve_build_platform` 先于平台读取、`target_env = "ohos"`
  存在、`tracing::warn!` 存在、Setup OHOS 行存在、`ftpget` 使用端口参数）。
- 模板渲染测试用既有 handlebars 渲染辅助断言 `module.json5`（`usedScene.when == "inuse"`、
  默认权限含 `PRINT`/`WINDOW_TOPMOST`）、`app.json5`（`versionName` 来自解析值）、`string.json`
  （reason 资源默认与覆盖）。
- 补丁栈以 `validate-patches.ps1` 与 manifest 字段/排除项检查为测试；companion 同步清单为文档断言。
- 文档收口以内容核对清单 + 实测命令输出回填验证（无 UT，验证在实现者回归记录中）。
- 真机项无设备时保持「待真机验证」，不得标记 PASS。

### Spec → Test 映射表

| 测试 ID | 规格场景 | 类型 | 位置/命令 | 预期值（可追溯） |
|---------|---------|------|-----------|-----------------|
| T-D1-1 | `ohos-cli-build-config`: DevEco 内置 SDK 自动探测 | UT | `packages/cli/src/build/ohos/tests.rs::autodetect_candidates_include_deveco_builtin_sdk` | 候选首项为 `<deveco>/sdk/default/openharmony/native` |
| T-D1-2 | `ohos-cli-build-config`: Windows `USERPROFILE` 回退 | UT | `ohos/tests.rs::ohos_home_dir_prefers_home_then_userprofile` | HOME 空/缺失 → USERPROFILE；皆无 → None |
| T-D1-3 | `ohos-cli-build-config`: Windows OpenHarmony SDK 版本枚举 | UT | `ohos/tests.rs::autodetect_candidates_include_windows_sdk_versions` | `local_appdata/OpenHarmony/Sdk/<ver>/native` 出现在候选 |
| T-D1-4 | `ohos-cli-build-config`: Linux SDK 根候选 | UT | `ohos/tests.rs::autodetect_candidates_include_linux_sdk_roots` | `$HOME/OpenHarmony/Sdk`、`/opt/OpenHarmony/Sdk`、`/opt/Huawei/Sdk` 在候选 |
| T-D1-5 | `ohos-cli-build-config`: `.meat` 仅显式 opt-in | UT | `ohos/tests.rs::meat_sdk_candidates_only_when_env_set` | `meat_sdk=None` 无 `.meat` 候选；`Some` 枚举 `<entry>/default/openharmony/native` |
| T-D1-6 | `ohos-cli-build-config`: 显式 env 最高优先级 | UT | `ohos/tests.rs::autodetect_prefers_env_over_candidates`（新增） | `OHOS_SDK_NATIVE` 有效时解析结果 == 该路径，不取候选 |
| T-D1-7 | `ohos-cli-build-config`: Windows USERPROFILE 布局自动探测 | UT | `ohos/tests.rs::autodetect_ohos_native_root_uses_userprofile_on_windows_layout` | `$HOME` 取 `USERPROFILE` 并命中候选 |
| T-D2-1 | `ohos-cli-tooling`: harness skip 全条件矩阵 | UT | `ohos/tests.rs::ohos_harness_skip_reason_*`（missing sdk/llvm_bin/sysroot/hvigorw/ohpm/hdc/rust_target/host_target/complete/fallback_to_path） | 各缺失返回含对应工具名的原因；全满足 `None`；PATH 命中不跳过 |
| T-D2-2 | `ohos-cli-tooling`: `deveco_tool_in` 注入 | UT | `ohos/tests.rs::deveco_tool_in_prefers_deveco_dir`、`deveco_tool_in_falls_back_to_which` | DevEco 目录命中优先；缺失回退 `which` |
| T-D2-3 | `ohos-cli-request-planning`: host OHOS triple 映射一致 | UT | `build/request.rs::host_ohos_triple_matches_ohos_host_target` | 4 架构映射与 `ohos_host_target` 一致 |
| T-D3-1 | `ohos-cli-tooling`: ABI 探测失败告警 | UT | `ohos/tests.rs::autodetect_device_triple_warns_*`（4 个） | 无设备/hdc 失败/不可解析 → 告警文案含 `falling back to host architecture`；成功无告警 |
| T-D3-2 | `ohos-cli-tooling`: 告警接入 tracing | 源码守卫 | `ohos/tests.rs::autodetect_device_triple_for_uses_tracing_warn` | `autodetect_device_triple_for` 生产段含 `tracing::warn!` |
| T-D4-1 | `ohos-cli-tooling`: Unix 完整 triple 包装器 | UT（`#[cfg(not(windows))]`） | `ohos/tests.rs::ohos_cc_cxx_linker_use_full_triple_wrappers` | `{triple}-clang`/`{triple}-clang++`（4 个 triple） |
| T-D4-2 | `ohos-cli-tooling`: Windows `.cmd` shim | UT（`#[cfg(windows)]`） | `ohos/tests.rs::ohos_windows_tool_uses_clang_exe_and_shim` | `clang.exe`/`clang++.exe` + `--target`/`--sysroot` shim |
| T-D4-3 | `ohos-cli-tooling`: 约定注释 | 源码守卫 | `ohos/tests.rs::ohos_tool_docs_mention_full_triple_wrappers` | 三函数注释含 `aarch64-unknown-linux-ohos-clang` 说明 |
| T-D5-1 | `ohos-cli-tooling`: doctor 工具 PATH 回退 | UT | `cli/doctor.rs::doctor_ohos_tool_paths_use_path_fallback` | `tools=Some`、`deveco_home=None`、`which` 命中 → 显示 PATH 路径 |
| T-D5-2 | `ohos-cli-tooling`: doctor 检查项扩展与 hints | UT | `cli/doctor.rs::doctor_ohos_report_lists_tools_and_targets`（含 `tools=None`）、`doctor_ohos_missing_tool_gives_hint` | 无 tools 全部 `not found`；输出含 cc/cxx/linker/ar/ranlib/sysroot/lldb-server/devices/hint；缺失 cc/target → 对应 hint 文案 |
| T-D5-3 | `ohos-cli-tooling`: hdc 错误原因保留 | UT | `cli/doctor.rs::doctor_display_hdc_preserves_error_reason` | `Err("x")` → `not found (x)` |
| T-D5-4 | `ohos-cli-tooling`: Setup OHOS 行 | 源码守卫 | `cli/doctor.rs::doctor_setup_prints_ohos_line` | 含 `OHOS: install DevEco Studio` |
| T-D6-1 | `ohos-cli-request-planning`: `--platform ohos --bundle web` 冲突 | UT | `build/request.rs::resolve_build_platform_matrix` | `Err` 含 `--platform ohos conflicts with --bundle web` |
| T-D6-2 | `ohos-cli-request-planning`: `--target *-ohos` 推导 | UT | 同上 | `(Unknown, None, Some(aarch64-unknown-linux-ohos)) → Ok(Ohos)` |
| T-D6-3 | `ohos-cli-request-planning`: 显式平台优先保持 | UT | 同上 | `(Web/Android/MacOS/Windows/Linux/Ios/Server/Liveview, Some(Ohos), None)` 各返回原平台；`(Unknown, Some(Android), None) → Ok(Unknown)` |
| T-D6-4 | `ohos-cli-request-planning`: target 冲突矩阵 | UT | 同上 | `(Unknown, Some(Web), Some(ohos)) → Err` 含 `--bundle web conflicts with --target`；`(Ohos, None, Some(x86_64-unknown-linux-gnu)) → Err` 含 `--platform ohos conflicts with --target`；`(Web, None, Some(ohos)) → Err` 含 `is an OpenHarmony target`；`(Unknown, Some(Ohos), Some(x86_64-unknown-linux-gnu)) → Err` 含 `--bundle ohos conflicts with --target` |
| T-D6-5 | `ohos-cli-request-planning`: 绑定先于平台读取 | 源码守卫 | `build/request.rs::build_request_new_resolves_platform_before_reads` | `args.platform` 出现 1 次；`resolve_build_platform` 调用先于 `platform` 读取；`args.target` 只 clone 1 次 |
| T-D6-6 | `ohos-cli-request-planning`: OHOS 宿主判定 | UT | `platform.rs::desktop_alias_platform_matrix`、`host_bundle_format_matrix` | OHOS+unix → `Ohos`/`Ohos`；macos → `MacOS`/`MacOs`；windows → `Windows`/`Windows`；linux → `Linux`/`Linux`；none → `None`/`Web` |
| T-D6-7 | `ohos-cli-request-planning`: OHOS 宿主 cfg | 源码守卫 | `platform.rs::platform_host_detection_checks_target_env_ohos` | 生产段含 `target_env = "ohos"` |
| T-D7-1 | `ohos-cli-request-planning`: `OhosConfig` 新字段解析 | UT | `config/manifest.rs::test_parse_ohos_app_metadata_fields` | `icon=Some("assets/a.png")`、`app_name=Some("My App")`、`version_name=Some("2.3.0")` 解析为对应值；缺省均为 `None` |
| T-D7-2 | `ohos-cli-template-rendering`: app_name/version_name 优先级 | UT | `build/ohos_manifest.rs::ohos_app_name_precedence`、`ohos_version_name_precedence` | `[ohos]` > `[application] name`/`[bundle] version` > 回退；空串/换行 `Err` 含 `ohos.app_name`/`ohos.version_name` |
| T-D7-3 | `ohos-cli-template-rendering`: icon 来源优先级 | UT | `build/ohos_manifest.rs::ohos_icon_prefers_ohos_then_bundle_first` | `[ohos] icon` → `[bundle] icon` 首项 → `None`；相对路径相对 crate_dir |
| T-D7-4 | `ohos-cli-template-rendering`: 模板渲染取解析值 | UT | `build/request.rs::ohos_manifest_fields_resolve_config_and_metadata` | `app_name="My OHOS App"`、`version_name="2.3.0"`、`icon=Some(...)` |
| T-D8-1 | `ohos-cli-build-config`: 无图标 → 5 目标占位 | UT | `build/ohos_project/tests.rs::app_icons_missing_writes_placeholder_to_all_targets` | 5 文件均等于 `PLACEHOLDER_PNG` |
| T-D8-2 | `ohos-cli-build-config`: 有效配置图标覆盖 5 目标 | UT | `...::app_icons_valid_png_copied_to_all_targets` | 5 文件字节等于源 PNG |
| T-D8-3 | `ohos-cli-build-config`: 配置图标缺失/空/非 PNG 告警回退 | UT | `...::app_icons_missing_path_warns_and_falls_back`、`..._empty_file_warns_and_falls_back`、`..._invalid_png_warns_and_falls_back` | 告警含 `OHOS app icon` + 5 目标占位（覆盖既有内容） |
| T-D8-4 | `ohos-cli-build-config`: 无配置保留自定义、覆盖空文件 | UT | `...::app_icons_without_config_preserves_custom_content`、`..._overwrites_empty_file` | 非空自定义保留；0 字节 → 占位 |
| T-D8-5 | `ohos-cli-build-config`: 生成流程改用新 helper | 源码守卫 | `build/request.rs::build_ohos_app_dir_uses_write_ohos_app_icons` | 生产段无 `write_ohos_placeholder_png` 直接调用 |
| T-D8-6 | `ohos-cli-build-config`: 生成工程不含无用模板（既有） | UT（既有） | `build/ohos_project/tests.rs::ohos_templates_drop_unused_cpp_and_ohos_test` | 通过（无 cpp/ohosTest/float.json） |
| T-D9-1 | `ohos-cli-build-config`: RunningOhpm 文案 | UT | `serve/output.rs::build_stage_tui_line_uses_ohpm_wording`、`cli/run.rs::build_stage_log_line_uses_ohpm_wording`、`build_stage_lines_mention_hvigorw_assemble` | 均为 `Running ohpm install and hvigorw assembleApp` |
| T-D10-1 | `ohos-cli-scaffold`: napi/ability 版本更新 | UT | `cli/ohos_scaffold/tests.rs::scaffold_updates_stale_napi_pins`、`scaffold_updates_stale_ability_rev` | `napi-ohos "1.1"` → `"=1.2.0"`；旧 rev/branch 被覆盖/移除 |
| T-D10-2 | `ohos-cli-scaffold`: git/path 切换与保留键 | UT | `...::scaffold_switches_ability_git_to_path_and_back`、`..._preserves_extra_dep_keys`、`..._preserves_user_log_version` | 源键互斥清理；`features` 保留；`log = "0.4.99"` 保留 |
| T-D10-3 | `ohos-cli-scaffold`: pin 一致性 | UT | `...::scaffold_napi_pin_matches_cargo_lock`、`ohos_ability_rev_is_short_git_rev` | napi 版本 == Cargo.lock；rev 为 8 位 hex |
| T-D10-4 | `ohos-cli-scaffold`: 路径依赖模式不受影响（既有） | UT（既有） | `cli/ohos_scaffold/tests.rs::scaffold_path_dependency_omits_ability_rev` | ability 依赖为 path，无 `rev` 键 |
| T-D11-1 | `ohos-cli-session-dirs`: cli-config 文档/测试核实 | UT + 文档核对 | `cargo test -p dioxus-cli-config`；`packages/cli-config/src/lib.rs` 文档 | `ohos_dirs_return_documented_constants` 等全通过；文档含 `DIOXUS_OHOS_SESSION_CACHE_DIR` 与 Android/OHOS 忽略说明 |
| T-D13-1 | `ohos-cli-device-deploy`: 端口解析与校验 | UT | `build/ohos_deploy.rs::resolve_ohos_port_with_*`、`ohos_bftpd_poll_config_reads_port_env` | `None`/空 → 9021/10086；`"9123"` → 9123；`"0"`/`"abc"`/`"70000"` → 告警含 `DIOXUS_OHOS_BFTPD_PORT` 与 `9021` 并回退 |
| T-D13-2 | `ohos-cli-device-deploy`: 按端口参数化的 bftpd 进程匹配 | UT | `ohos_deploy.rs::ohos_bftpd_process_running_for_port_matrix`、`ohos_bftpd_process_running` 既有 | `-p 9022` + 端口 9022 → true，端口 9021 → false；默认 `-p 9021` → true |
| T-D13-3 | `ohos-cli-device-deploy`: 计划与 ftpget 使用解析端口 | UT + 源码守卫 | `ohos_deploy.rs::ohos_debugger_attach_plan_uses_resolved_host_port`、`cleanup_plan_uses_resolved_debugger_port`、`ohos_deploy_ftpget_uses_port_param` | attach 计划端口 == 解析值；`copy_ohos_staged_file_to_sandbox_with_port`/`ensure_ohos_sandbox_dir_with_port` 用 `bftpd_port` 参数，无 `OHOS_BFTPD_PORT` 字面量 |
| T-D13-4 | `ohos-cli-launch-deploy`: 清理使用解析调试端口 | UT + 源码守卫 | `serve/runner.rs::cleanup_ohos_port_forwards_with_uses_given_port`、`runner_shutdown_uses_debugger_port_constant`、`ohos_deploy.rs::ohos_debugger_plan_uses_single_host_port_constant` | 注入 10087 → 计划含 `tcp:10087`；`runner.rs` 含 `ohos_debugger_host_port(`；无字面量 `"10086"` |
| T-D14-1 | `ohos-cli-template-rendering`: 默认权限含 PRINT/TOPMOST | UT | `build/ohos_manifest.rs::ohos_default_permissions_include_print_and_topmost`、`ohos_permissions_are_deduplicated` | 默认 `[INTERNET, PRINT, WINDOW_TOPMOST]`；显式重复 `PRINT` 仅出现一次 |
| T-D14-2 | `ohos-cli-template-rendering`: reason 默认与覆盖 | UT | `ohos_permission_reason_overrides_print_and_topmost` | 默认 `"MyApp needs this permission to run"`；覆盖 `"Keep on top"` |
| T-D14-3 | `ohos-cli-template-rendering`: `usedScene.when` 统一 | 模板 UT | `build/ohos_manifest.rs::module_json_permission_used_scene_is_inuse` | 渲染后 `module.json5` 每项 `usedScene.when == "inuse"` |
| T-D14-4 | `ohos-cli-template-rendering`: 审核待验记录 | 文档核对 | `notes/dioxus-ohos-adaptation-status-report.md`、`notes/manual-tests-ohos.md` §二十一 | 含 `usedScene`/`when` 与 `PRINT`/`WINDOW_TOPMOST` 权限级别审核待验条目，未标 PASS |
| T-D12-1 | `ohos-cli-hotpatch-gate`: OHOS harness case | 源码/结构 UT | `test_harnesses.rs::harness_ohos_bundle_conflict_is_covered`、`harness_fullstack_multi_target_includes_ohos_i686` | case 存在且含 `--platform ohos --bundle web` 冲突断言 |
| T-D12-2 | `ohos-cli-hotpatch-gate`: README 记录 OHOS harness | 文档核对 | `packages/cli-harnesses/README.md` | 含 `OHOS`、`--target *-ohos`、`harness-ohos-bundle`、`SKIP` 说明 |
| T-D15-1 | `ohos-patch-stack`: 补丁重生成与校验 | 脚本 | `scripts/ohos/generate-patches.ps1` → `scripts/ohos/validate-patches.ps1` | 通过；manifest 字段与补丁数一致；排除项不在补丁内 |
| T-D15-2 | `ohos-patch-stack`: 上游矩阵、README 与 companion 清单 | 文档核对 | `patches/UPSTREAM_MATRIX.md`、`patches/README.md`、`patches/upstream/*.md` | 含 muda/tray-icon pin、sha256、companion 布局、`muda_ohos`/`tray_icon_ohos`、`rwh_04`/`rwh_05`、v0.7.10/v0.8.x 不支持、0.8 重放步骤（`fetch`/`git am --3way`）、PM 同步步骤 |
| T-D16-1 | `ohos-workspace-docs`: 状态报告分类与实测回填 | 文档核对 | `notes/dioxus-ohos-adaptation-status-report.md` | 分类表一致；Route A 完成；补丁数/测试数/覆盖率与实测一致；待真机标注 |
| T-D16-2 | `ohos-workspace-docs`: manual-tests §二十一 | 文档核对 | `notes/manual-tests-ohos.md` | 存在 `## 二十一、` 章节，覆盖 r6 真机项并标注结果/待真机验证 |
| T-D16-3 | `ohos-workspace-docs`: setup 与 README/AGENTS | 文档核对 | `notes/ohos-setup.md`、`README.md`、`AGENTS.md` | 含 SDK 自动探测、USERPROFILE、`.meat` env、companion、环境变量、`validate-patches.ps1` |
| T-D17-1 | 最终回归（全规格） | 命令门控 | `scripts/host-check.ps1`；`cargo test -p dioxus-cli --bin dx`；`cargo test -p dioxus-cli-config`；`cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`；`validate-patches.ps1`；llvm-cov 增量 | 全通过；覆盖率 ≥80%（基线 `0ad02b914`）；结果回填文档 |

### 测试基础设施与命令

- 环境（PowerShell，每个新 shell）：
  `. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；
  `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`。
- 单元测试：`cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-cli-config`。
- 静态检查：`cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`。
- 质量门：`pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/host-check.ps1`。
- OHOS target check：`cargo check -p example-ohos-runner --target aarch64-unknown-linux-ohos --features "mobile autotest"`。
- 补丁栈：`pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/ohos/generate-patches.ps1 -UpstreamTag v0.7.11 -SourceRef HEAD`；
  `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/ohos/validate-patches.ps1`。
- 覆盖率：llvm-cov 增量（基线 `0ad02b914`，目标 ≥80% host 可插桩增量行）。
- 注意：同一时间仅运行一条 cargo 命令；`cargo test -p dioxus-cli --bin dx` 可能给
  `packages/cli-harnesses/*/Cargo.toml` 引入空行噪声，提交前还原；`D:\xuqiu\dioxus-ohos\signing\`
  禁止触碰/提交；`.mcp.json`、`.cargo/config.toml` 不得提交。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
