# ohos-adaptation-fixes-r4-p1 设计

## Context

本 change 是 `ohos-adaptation-fixes-r4-master` 的 Phase 1，基线 tag `ohos-baseline-p10`（`acd0995a5`）。范围限定 `packages/cli/**` 与 `packages/cli/assets/**`（`scripts/**` 无改动）。现状（均已在基线源码核实）：

- 模板渲染：`packages/cli/src/build/ohos_project.rs` 的 `new_ohos_handlebars()` 注册 `handlebars::no_escape`；`request.rs:3175-3191` 对 description 用占位文案 `"Please describe the basic information."`，对 signing config name 预调用 `escape_json_string_content(&name)`；`OhosHandlebarsObjects` 含模板未引用的 `library_name`/`project_name`。模板 `oh-package.json5.hbs:3`、`entry/oh-package.json5.hbs:4,9`、`AppScope/.../string.json.hbs`、`entry/.../element/string.json.hbs`、`module.json5.hbs`、`build-profile.json5.hbs`、`EntryAbility.ets.hbs` 的 double-stache 均位于 JSON/JSON5/ArkTS 双引号字符串字面量内，唯 `{{version_code}}` 为数值、`{{signing_configs_json}}` 为裸 JSON。
- 模板占位：`module.json5.hbs` 所有权限共用 `"reason": "$string:permission_reason"`；`string.json.hbs` 的 `permission_reason` 值为 `"Required for application features"`；`EntryAbility.ets.hbs` 硬编码 `new NotificationPlugin({ scheme: "dioxus" })` 与 `setWindowLayoutFullScreen(true).catch(() => {})`；`entry/src/main/ets/pages/Index.ets.hbs` 与 `profile/main_pages.json`（`["pages/Index"]`）为 legacy 占位页；`module.json5.hbs` 声明 `"pages": "$profile:main_pages"`，而 `NativeAbility.loadWindowStageContent` 用 `windowStage.loadContentByName("NativeAbility", ...)` 加载 HAR 内命名路由页 `MainPage.ets`（`@Entry({ routeName: "NativeAbility" })`）。
- 配置：`config/manifest.rs::OhosConfig` 仅有 `permissions`、`url_schemes`、`identifier`、`compatible_sdk_version`、`runtime_os`；`config/manifest_mapper.rs::map_background_modes` 只生成 iOS/Android 字段；`ohos_manifest.rs::resolve_ohos_setting` 拒绝 `"`、`'`、控制字符但不拒绝 `\`。
- 请求规划：`request.rs::resolve_bundle_identifier`（575 行）对非法 OHOS identifier 仅 `tracing::error!` 后回退 `com.example.<exe>`；`host_ohos_triple`（415 行）解析失败回退 `Triple::host()`；`ohos_hap_path`（3090 行）兜底返回不存在的 signed 路径；`rewrite_ohos_workspace_spec`（4185 行）`let Ok(source) = read_to_string else { return Ok(()) }` 吞掉所有读取错误；`verify_ohos_tool_paths`（4277 行）仅校验 linker/hdc/hvigorw/ohpm；`ohos_version_code`（3497 行）无上限；`ensure_ohos_har_hvigorfile` doc 注释引用已不存在的 `plugins/webview-cookie at 396896d`；`platform_exe_name`（3108 行）OHOS 分支固定 `lib{exe 下划线}.so`，`ohos_module_name`（3488 行）固定 `exe 下划线`。`NativeModuleLoader.ets:33-53` 以 `lib${moduleName}.so` 加载且拒绝 `moduleName.startsWith("lib") || moduleName.endsWith(".so")`。
- 工具链/设备：`build/ohos.rs::deveco_home`（476 行）仅 env、Windows `%LOCALAPPDATA%`、mac；`first_device_serial`（294 行）不检查 `hdc list targets` 退出码；`cli/doctor.rs` 无 OHOS 段。
- 部署/调试：`ohos_deploy.rs` 的 `decode_ohos_want_args`/`hex_nibble` 为 `#[allow(dead_code)]` 仅测试辅助；`ohos_bftpd_process_running_for_port` 用 `line.contains("-p {port}")` 子串匹配；`write_ohos_env_file` 裸 `key=value` 连接；`parse_ohos_pidof_output` 多 PID 直接报错；`ohos_asset_push_outcome` 失败返回 `None` 并丢弃资源；`builder.rs::open_ohos`（1800 行）`tokio::task::spawn` 后立即 `Ok(())`；`soft_kill`（818 行）OHOS 失败仅 `tracing::warn!` 返回 `()`；`open_debugger`（2133 行）pidof 失败时把 stderr 当输出；`runner.rs::shutdown`（764 行）无 OHOS 端口转发清理；`hotpatch_target_supported` 的 `BundleFormat::Ohos => true` 在 triple 门控下不可达，`validate_hotpatch_support` 为死代码。
- 脚手架：`cli/ohos_scaffold.rs` `OHOS_ABILITY_REV = "d723ff89"`（需对齐同步后 commit `2a74f81d`）；`find_sibling_ability_crates` 仅扫 `ancestor/deps-tauri3/openharmony-ability/crates`。
- `test_harnesses.rs:158-162` 的 OHOS `device_triples` 缺 `i686-unknown-linux-ohos`。
- 跨 phase 约束（引用 roadmap，不复制）：p1 不改 `encode_ohos_want_args` 格式、不删 `OHOS_WANT_ARGS_KEY`、不改 `platform.rs` 注入策略、不改 `deps-tauri3`。

## Goals / Non-Goals

Goals:
- 逐条修复 Phase 1 目标列出的 #1、#10、#11、#45 CLI 侧、#46–#52、#69–#91 CLI 条目；每条有 host UT，且不新增 `unwrap()/expect()` 生产 panic 面。
- 模板输出对任意用户字符串（`"`、`\`、换行、控制字符、`&<>`）仍为合法 JSON5/JSON/ArkTS。
- 构建/部署/调试错误在 CLI 调用链上可被调用方感知并带上下文。
- 保持 p1↔p2 #45 编码契约、p1↔p3 #88 rev 对齐。

Non-Goals:
- 不扩大 OHOS 热补丁架构支持（仅 aarch64/x86_64，armv7/i686 保持显式 reject）。
- 不修改 `packages/desktop`（含 `launch_ohos.rs` 的 `.env` 读取与 want args 设备侧解码，归 p2）、`packages/cli-config`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`platform.rs`。
- 不实现 OHOS 设备侧/真机行为验证（本 phase 仅 host UT）。
- 不改变 `ohos_version_code` 数值公式（`major*1_000_000 + minor*1_000 + patch`），仅加边界校验。

## Decisions

### D1 模板转义：JSON 字符串 escape fn + 裸 JSON triple-stache（#1）
- `ohos_project.rs` 新增 `escape_ohos_json_string(value: &str) -> String` 并通过 `hbs.register_escape_fn(escape_ohos_json_string)` 注册，取代 `handlebars::no_escape`。逐字符规则：
  - `"` → `\"`；`\` → `\\`；`\n` → `\n`（反斜杠+n 两字符）；`\r` → `\r`；`\t` → `\t`；U+0008 → `\b`；U+000C → `\f`；
  - 其余 U+0000..=U+001F 控制字符 → `\u00xx`（小写十六进制，如 U+0001 → `\u0001`）；
  - 其余字符（含 `&`、`<`、`>`、`'`、非 ASCII UTF-8）原样输出。
  理由：所有 double-stache 位于 JSON/JSON5/ArkTS 双引号字符串字面量内；该规则是 JSON 字符串内容的标准转义，`&<>` 不再被 HTML 实体化。备选：仅对 `description` 预转义（`escape_json_string_content`）——漏掉其他变量且与模板渲染割裂，不选。
- `build-profile.json5.hbs` 的 `{{signing_configs_json}}` 改为 `{{{signing_configs_json}}}`（triple-stache 绕过 escape fn）；`request.rs` 删除对 signing config name 的 `escape_json_string_content` 预转义（`signing_config` 仍走 `{{signing_config}}` 双引号内 double-stache，由 escape fn 处理）；`ohos_project.rs` 删除 `escape_json_string_content`。`previous_ohos_signing_profile` 返回的 JSON 由 serde_json 生成，已合法。
- `version_code` 为数值 double-stache，escape fn 不影响纯数字输出。
- 更新 `ohos_project/tests.rs::ohos_handlebars_does_not_html_escape` 为断言：`A&B<C>"'\` → `A&B<C>\"'\\`；并新增模板渲染后用 `serde_json5::from_str`/`serde_json::from_str` 解析的往返 UT。

### D2 删除未消费模板字段（#69）
- `OhosHandlebarsObjects` 删除 `library_name`、`project_name`；`request.rs::build_ohos_app_dir` 不再赋值；测试 `hbs_data()` 同步删除。无模板引用，行为不变。

### D3 默认 description（#70）
- `request.rs::build_ohos_app_dir` 中 `package().description` 为 `None` 时默认值改为 `format!("{} (Dioxus OHOS app)", self.executable_name())`；`Some(desc)` 原样使用（经 D1 转义）。不再出现 `"Please describe the basic information."`。

### D4 按权限 reason 资源（#71）
- `OhosConfig` 新增 `#[serde(default)] pub permission_reasons: BTreeMap<String, String>`（TOML `[ohos.permission_reasons]`，键为权限名，值为 reason 文案）。
- `ohos_manifest.rs` 新增 `OhosPermissionEntry { name: String, reason_resource: String }` 与 `ohos_permission_entries(config) -> Result<Vec<OhosPermissionEntry>>`：
  - 权限名列表沿用 `ohos_request_permissions(config)?` 的顺序与去重（INTERNET → mapper → `[ohos] permissions`）。
  - `reason_resource` 生成规则：取权限名，ASCII 小写化，非 `[a-z0-9_]` 字符（即 `.` 等）替换为 `_`，前缀 `permission_reason_`；例：`ohos.permission.INTERNET` → `permission_reason_ohos_permission_internet`。
  - 文案：`permission_reasons` 中以该权限名为键（键先 trim）的配置值优先；否则默认 `format!("{} needs this permission to run", app_name)`（`app_name` 为 `bundled_app_name()`）。
  - 校验：配置键必须是 `validate_permission_name` 合法权限名，值 trim 后非空、不含控制字符（`char::is_control`），否则 `bail!` 指明键；配置中未出现在请求权限列表的键忽略。
  - 输出 `permission_reasons: Vec<{name, value}>` 供 `string.json.hbs` 渲染；`request_permissions` 改为 `Vec<OhosPermissionEntry>` 供 `module.json5.hbs` 渲染 `"name": "{{name}}"`、`"reason": "$string:{{reason_resource}}"`。
- `string.json.hbs` 删除固定 `permission_reason` 条目，改为 `{{#each permission_reasons}}` 输出 `{ "name": "{{name}}", "value": "{{value}}" }`。

### D5 通知 scheme 可配置（#72）
- `OhosConfig` 新增 `#[serde(default)] pub notification_scheme: Option<String>`；默认 `"dioxus"`。
- `ohos_manifest.rs::ohos_notification_scheme(config) -> Result<String>`：trim；校验 RFC 3986 scheme 简化集：非空，首字符 ASCII 字母，其余为 ASCII 字母/数字/`+`/`-`/`.`；否则 `bail!("invalid [ohos] notification_scheme: ...")`。
- `EntryAbility.ets.hbs` 改为 `new NotificationPlugin({ scheme: "{{notification_scheme}}" })`（经 D1 转义）。p2 的 `notification.rs` 消费方按配置自行对齐，p1 不改 desktop。

### D6 全屏 catch 记录日志（#73）
- `EntryAbility.ets.hbs`：`mainWindow.setWindowLayoutFullScreen(true).catch((err: Error) => { console.error("dioxus: setWindowLayoutFullScreen failed: " + String(err)) })`。保留不 await（PC 自由窗口模式原因注释保留）。

### D7 移除 legacy Index 页（#74）
- 删除 `packages/cli/assets/ohos/gen/entry/src/main/ets/pages/Index.ets.hbs` 与 `packages/cli/assets/ohos/gen/entry/src/main/resources/base/profile/main_pages.json`。
- `request.rs::build_ohos_app_dir`：移除 `create_dir_all(entry_ets.join("pages"))`、`Index.ets` 写入、`main_pages.json` 写入；`module.json5.hbs` 删除 `"pages": "$profile:main_pages",`。依据：`NativeAbility.loadWindowStageContent` 用 `loadContentByName("NativeAbility", ...)` 加载 HAR 内命名路由页，不依赖 entry 模块 `main_pages.json`。风险与设备验证见 Risks。

### D8 `[background]` 与 `background_modes` 映射（#49）
- `config/manifest_mapper.rs`：`ManifestMapper` 新增 `pub ohos_background_modes: Vec<String>`；`map_background_modes(background, android, ios)` 末尾填充 OHOS 统一映射（顺序固定，`true` 才加入）：
  - `background.location` → `"location"`
  - `background.audio` → `"audioPlayback"`
  - `background.fetch` → `"dataTransfer"`
  - `background.remote_notifications` → 不映射（OHOS 通知无需 backgroundMode）
  - `background.voip` → `"voip"`
  - `background.bluetooth` → `"bluetoothInteraction"`
  - `background.external_accessory` → 不映射（OHOS 无对应值）
  - `background.processing` → `"taskKeeping"`
- `OhosConfig` 新增 `#[serde(default)] pub background_modes: Vec<String>`。
- `ohos_manifest.rs::ohos_background_modes(config) -> Result<Vec<String>>`：取 `ManifestMapper::from_config(...).ohos_background_modes` 作为初始列表；对 `config.ohos.background_modes` 逐项 trim 并校验属于允许集合 `["dataTransfer", "audioPlayback", "audioRecording", "location", "bluetoothInteraction", "multiDeviceConnection", "wifiInteraction", "voip", "taskKeeping"]`（大小写敏感、整值相等；不合法 `bail!` 列出非法值与允许集合）；按首次出现去重追加。
- `ohos_request_permissions(config)`：在 `INTERNET` 之后、mapper 权限之前，当 `ohos_background_modes(config)?` 非空时插入 `"ohos.permission.KEEP_BACKGROUND_RUNNING"`（去重）。
- `OhosHandlebarsObjects` 新增 `ohos_background_modes: Vec<String>`；`module.json5.hbs` 在 `"type": "entry",` 后按 `{{#if ohos_background_modes}}` 条件输出 `"backgroundModes": [{{#each ohos_background_modes}}"{{this}}"{{#unless @last}},{{/unless}}{{/each}}],`；空列表不输出该键。

### D9 设置项拒绝反斜杠（#86）
- `ohos_manifest.rs::resolve_ohos_setting` 校验条件增加 `value.contains('\\')`，错误文案更新为 `... contain no quotes, backslashes or control characters`。适用 `compatible_sdk_version` 与 `runtime_os`。

### D10 OHOS 库名可配置（#50）
- `OhosConfig` 新增 `#[serde(default)] pub lib_name: Option<String>`。
- `ohos_manifest.rs::resolve_ohos_lib_name(configured: Option<&str>, executable_name: &str) -> Result<String>`：`configured` 为 `Some` 时 trim 后使用，否则默认 `executable_name.replace('-', "_")`；校验 `validate_ohos_lib_name(name) -> Result<()>`：
  - 非空；首字符为 ASCII 字母；全部字符为 ASCII 字母/数字/`_`；
  - 不得以 `lib` 开头（忽略大小写，`name.to_ascii_lowercase().starts_with("lib")` 拒绝，对应 `NativeModuleLoader.resolveModuleNames` 的 `startsWith("lib")`）；
  - 不得以 `.so` 结尾（忽略大小写；`.` 已被字符集拒绝，双保险）。
  不合法 `bail!` 提示设置 `[ohos] lib_name`。
- `request.rs`：新增 `ohos_lib_name(&self) -> Result<String>` 调用 `resolve_ohos_lib_name(self.config.ohos.lib_name.as_deref(), self.executable_name())`。`platform_exe_name(&self) -> Result<String>`：OHOS 分支 `Ok(format!("lib{}.so", self.ohos_lib_name()?))`；`ohos_module_name(&self) -> Result<String>` 返回 `self.ohos_lib_name()`；更新调用点（`request.rs:1456,1498-1503,3198-3199,3524`、`apple.rs:231,265` 加 `?`，闭包内提前绑定）。
- 生成的 `entry/libs/<abi>/lib<lib_name>.so` 与 `EntryAbility.ets`/`Index` 的 `MODULE_NAME` 同步使用 `lib_name`。

### D11 identifier 显式失败（#11）
- `resolve_bundle_identifier(override_id, bundle, executable_name) -> Result<String>`：OHOS 且 override 不满足 `valid_ohos_bundle_name` 时 `bail!("Invalid OpenHarmony bundle identifier {identifier:?}; expected at least two dot-separated segments starting with an ASCII letter and containing only ASCII letters, digits or '_'")`；非 OHOS 保持既有行为（非法日志后回退默认）；`None` 返回默认值 `Ok(...)`。
- 规划期显式校验：`request.rs` 的 `Platform::Ohos` 分支（~979 行）在确定 triple 前调用 `resolve_bundle_identifier(self.config.resolved_identifier(BundlePlatform::Ohos), BundleFormat::Ohos, self.executable_name())?`，使 `dx build`/`dx serve` 规划期即失败。
- `bundle_identifier(&self) -> String` 保留签名（避免 22 个调用点签名扩散）；内部调用 `resolve_bundle_identifier(...)`，`Err(err)` 时 `tracing::error!("{err}")` 并回退 `com.example.<lower>`（仅当绕过规划直接调用时发生；规划路径已保证不会到达）。测试改为断言 `resolve_bundle_identifier` 对非法 OHOS override 返回 `Err`，以及规划入口返回 `Err`。

### D12 host triple 不再回退宿主（#76）
- `request.rs::host_ohos_triple(arch: Architecture) -> Result<Triple>`：映射 `Aarch64(_)` → `aarch64-unknown-linux-ohos`；`X86_64` → `x86_64-unknown-linux-ohos`；`Arm(_)` → `armv7-unknown-linux-ohos`；`X86_32(_)` → `i686-unknown-linux-ohos`；其他架构 `bail!("Unsupported OpenHarmony host architecture: {arch:?}")`。实现用常量字符串 `parse()` 并以 `Context` 返回错误，不再 `unwrap`/回退 `Triple::host()`。调用点 `choose_ohos_triple(triple, probed, || host_ohos_triple(...))` 改为 `choose_ohos_triple` 的 host 闭包返回 `Result<Triple>` 或先 `let host_triple = || host_ohos_triple(Triple::host().architecture);` 仅在 `explicit.or(probed)` 为 `None` 时求值并 `?`。

### D13 HAP 路径存在性（#81）
- `ohos_hap_path(&self) -> Result<PathBuf>`：signed 存在返回 signed；否则 unsigned 存在返回 unsigned；均不存在 `bail!("OpenHarmony HAP not found; checked {} and {}", signed.display(), unsigned.display())`。
- 更新 `builder.rs::open_ohos` 与 `cli/bundle.rs:119` 为 `?`。

### D14 workspace spec 读取错误（#75）
- `rewrite_ohos_workspace_spec`：`std::fs::read_to_string(&manifest)` 匹配 `Ok(source)` 继续；`Err(err) if err.kind() == ErrorKind::NotFound` 返回 `Ok(())`（保留 `missing manifest succeeds` 语义）；其他 `Err(err)` 返回 `Err(err).with_context(|| format!("failed to read {}", manifest.display()))`。解析/序列化/写错误保持 `?` 传播。

### D15 工具链完整性校验（#80）
- `verify_ohos_tooling_with` 增加解析 `cc = tools.ohos_cc(triple)?`、`cxx = tools.ohos_cxx(triple)?`、`ar = tools.ar_path()`、`ranlib = tools.ranlib()`、`sysroot = tools.sysroot(triple)?`（`sysroot(triple)` 返回 `Result<PathBuf>`，不存在则 `Err` 时回退 `tools.sysroot_target` 期望路径以便报错）。
- `verify_ohos_tool_paths` 签名扩展为 `(linker, cc, cxx, ar, ranlib, sysroot, hdc, hvigorw, ohpm, is_executable)`：前 6 个路径用 `is_executable` 检查（sysroot 为目录，用 `is_executable` 检查存在即可，测试桩按存在性返回 true），hdc/hvigorw/ohpm 同前；首个缺失项报错文案保持 `OpenHarmony tool {name} is missing or not executable at {path}; ensure OHOS_SDK_NATIVE, ...`，检查顺序：linker, cc, cxx, ar, ranlib, sysroot, hdc, hvigorw, ohpm。

### D16 versionCode 上限（#85）
- `ohos_version_code(&self) -> Result<u64>`：取 `package().version` 的 major/minor/patch；任一 > 999 时 `bail!("version {major}.{minor}.{patch} cannot be encoded as OpenHarmony versionCode; major, minor and patch must be <= 999")`；否则返回 `Ok(major*1_000_000 + minor*1_000 + patch)`。调用点 `build_ohos_app_dir` 加 `?`。

### D17 过期注释（#87）
- `ensure_ohos_har_hvigorfile` doc 注释改为：“Some upstream plugin packages omit `hvigorfile.ts`, so the vendored copy gets the standard HAR task file when the source lacks one.”，删除 `plugins/webview-cookie at 396896d`。

### D18 Linux deveco_home 与 first_device_serial（#47、#77）
- `ohos.rs` 提取 `deveco_home_with(env: impl Fn(&str) -> Option<PathBuf>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf>`，`deveco_home()` 调用它（env 用 `var_or_debug`，exists 用 `Path::exists`）。候选顺序：
  1. `DEVECO_HOME`
  2. `DEVECO_STUDIO_HOME`
  3. `%LOCALAPPDATA%/Programs/DevEco Studio`（仅 `LOCALAPPDATA` 存在时）
  4. `/Applications/DevEco-Studio.app/Contents`
  5. `$HOME/deveco-studio`
  6. `/opt/deveco-studio`
  7. `/usr/local/deveco-studio`
  3–7 经 `exists` 过滤；`$HOME` 来自 `HOME` 或 `USERPROFILE`。
- `ohos.rs` 新增 `parse_ohos_hdc_targets(output: &str) -> Option<String>`：逐行 trim；跳过空行、`[empty]`（ASCII 忽略大小写）、包含空白字符的行（hdc 错误信息）；返回首个合法行。`first_device_serial(&self) -> Option<String>` 检查 `targets.status.success()`，失败时 `tracing::warn!` 并返回 `None`；成功则 `parse_ohos_hdc_targets(&stdout)`。签名不变。

### D19 dx doctor OHOS 段（#48）
- `doctor.rs` 新增可测辅助 `ohos_doctor_report(rustlib: &Path, tools: Option<&OhosTools>) -> OhosDoctorReport`，字段：`native_root: String`（`not found` 或路径）、`hdc/ohpm/hvigorw: String`（`not found` 或路径，分别用 `tools.hdc()`、`expected_deveco_tool_path(&["tools","ohpm","bin"], ...)`、`expected_deveco_tool_path(&["tools","hvigor","bin"], ...)`）、`targets: Vec<(String, bool)>`，target 顺序固定：`aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`、`i686-unknown-linux-ohos`，bool = `rustlib.join(target).exists()`。
- 输出新增段落：
  ```
  OHOS
   sdk native: <native_root 或 "not found (install DevEco Studio or set OHOS_SDK_NATIVE/OHOS_NDK_HOME/DEVECO_HOME)">
   hdc: ...
   ohpm: ...
   hvigorw: ...
  ```
  并在 Toolchains 段追加 4 行 OHOS target（`✅`/`❌` + target 名 + `(OHOS)`）。`tools` 为 `None` 时仍输出段与 `not found` 提示，doctor 返回 `StructuredOutput::Success`（不误报失败）。

### D20 脚手架 rev 与 sibling 布局（#88）
- `OHOS_ABILITY_REV = "2a74f81d"`（与同步后 `deps-tauri3/openharmony-ability` commit 对齐）。
- `find_sibling_ability_crates(dioxus_path) -> Option<AbilityCrates>` 候选顺序（首个同时存在 `crates/ability/Cargo.toml` 与 `crates/derive/Cargo.toml` 的目录）：
  1. 环境变量 `DIOXUS_OHOS_ABILITY_SRC`（指向 openharmony-ability 仓根，检查 `<src>/crates/{ability,derive}`）；
  2. 对 `dioxus_path.ancestors()` 每个 ancestor：`<ancestor>/deps-tauri3/openharmony-ability/crates`；
  3. 对每个 ancestor：`<ancestor>/openharmony-ability/crates`。
  新增纯函数 `ability_crates_in(crates_dir: &Path) -> Option<AbilityCrates>` 与 `ability_crates_candidates(dioxus_path, env_src) -> Vec<PathBuf>` 便于测试。无候选命中时沿用 git+rev 依赖。

### D21 open_ohos 同步错误回传（#10）
- `builder.rs::open_ohos` 删除 `tokio::task::spawn`，在 `open_ohos` 内直接 `await` 执行命令计划（hdc 命令均为一次性命令）；任一命令失败通过 `ensure_hdc_success`/`with_context` 返回 `Err`，外层 `open()`/`open_all()` 用 `?` 传播，`serve/mod.rs` 已有 `Failed to open app` 记录；成功时 `tracing::info!(ohos_launched_log)` 并返回 `Ok(())`，不设置 `spawn_handle`。失败日志同时输出 `ohos_launch_failed_log(&application_id, &err.to_string())` 后返回 `Err`。
- 更新源码断言测试 `builder_open_wiring_forwards_args`：`open_ohos` 体内含 `ohos_open_command_plan(` 与 `&args`，且不含 `tokio::task::spawn`。

### D22 want args 编码契约与死代码治理（#45）
- `encode_ohos_want_args` 与 `OHOS_WANT_ARGS_KEY` 不变，补充文档注释定义 wire format：`args` 为空返回 `None`；否则每个参数编码为 `decimal_byte_len ':' lowercase_hex_bytes`（UTF-8 字节长度与逐字节两位小写十六进制），依次拼接；空字符串参数编码为 `0:`。
- `hex_nibble` 与 `decode_ohos_want_args` 移入 `#[cfg(test)]` 模块（去掉 `#[allow(dead_code)]` 生产声明），仅用于契约往返测试；补充测试：`["a:b"] -> "3:613a62"`、`["你好"] -> "6:e4bda0e5a5bd"`、`["--flag","hello world"] -> "6:2d2d666c616711:68656c6c6f20776f726c64"`。p2 设备侧解码按同一格式实现，p1 不提供生产解码器。

### D23 soft_kill 错误传播（#51）
- `builder.rs::soft_kill(&mut self) -> Result<()>`：OHOS 分支在 tools 解析失败、hdc 定位失败、命令 spawn 失败、退出码非成功（`ensure_hdc_success`）时返回带 bundle id 上下文的 `Err`（`anyhow::Error`）；成功返回 `Ok(())`；先 abort `spawn_handle` 再执行 force-stop。非 OHOS 分支返回 `Ok(())`。
- 调用点：`runner.rs::shutdown` 对 client/server 的 `soft_kill` 收集错误并继续后续清理，最后返回首个错误；`open_all` 对 `soft_kill` 失败 `tracing::warn!` 后继续启动。

### D24 热重载资源推送失败语义（#52）
- `ohos_deploy.rs::ohos_asset_push_outcome(bundled_name, result) -> Result<()>`：`Ok(_)` → `Ok(())`；`Err(err)` → `Err(err).with_context(|| format!("failed to push hotreload asset {} to OpenHarmony device", bundled_name.display()))`（不在此处 `tracing::error!`，由调用方记录）。
- `builder.rs::hotreload_bundled_assets(...) -> Result<Option<Vec<PathBuf>>>`：OHOS 分支 `ohos_asset_push_outcome(...)?`，失败时整体返回 `Err`（不再静默丢弃单个资源）；Android/Local 行为不变；`runner.rs::handle_file_change` 调用处 `match`：`Err(err)` 时 `tracing::error!("{err:#}")` 并继续处理其余文件（不加入该资源名），`Ok(Some(names))` 同前，`Ok(None)` 跳过。

### D25 bftpd 端口精确匹配、端口转发清理、.env 转义、pidof 与调试器（#78、#79、#82、#83、#84）
- `#78` `ohos_bftpd_process_running_for_port(ps_output, port)`：逐行 `split(['\n','\r'])`；对该行 `split_whitespace()` 得到的 token 序列，要求存在 token 其 basename（按 `/` 或 `\` 最后一段）等于 `"bftpd"`，且存在相邻 token `["-p", "<port>"]`（`tokens[i] == "-p"` 且 `tokens.get(i+1) == Some(&port.to_string())`）。`-p 90210` 不匹配 9021。
- `#79` 新增 `ohos_port_forward_cleanup_plan(device: Option<&str>, devserver_port: u16, debugger_host_port: u16) -> Vec<Vec<String>>`：返回两条命令（均带 `ohos_hdc_target_args(device)` 前缀）：
  1. `["rport", "rm", "tcp:{devserver_port}", "tcp:{devserver_port}"]`
  2. `["fport", "rm", "tcp:{debugger_host_port}", "tcp:{debugger_host_port}"]`
  `runner.rs::shutdown` 在 `BundleFormat::Ohos` 分支逐条执行（best-effort：spawn 失败或 `ensure_hdc_success` 失败 `tracing::error!` 不中断后续清理），`debugger_host_port` 使用现有 `10086` 常量（与 `open_debugger` 一致）。
- `#82` `write_ohos_env_file`：新增 `escape_ohos_env_value(value: &str) -> String`：`\` → `\\`、`\n` → `\n`、`\r` → `\r`；其余字符原样（含 `=`、`:`、引号，消费者按首个 `=` 切分）。`write_ohos_env_file` 逐条校验键：非空、不含 `=`、不含 `\r`/`\n`，否则 `bail!` 指明键；写出 `format!("{key}={}", escape_ohos_env_value(value))`，行间 `\n`。现有 `KEY=VALUE\nB=2` 结果不变。交接 p2：`load_debug_env_file` 需按 `\\`/`\n`/`\r` 反转义。
- `#83` `parse_ohos_pidof_output(output) -> Result<u32>`：trim 后为空 → `Err`；`split_whitespace()` 全部 token 必须可 `parse::<u32>()`（否则 `Err` 指明首个非数字 token）；返回首个 token 的 PID（`"1 2"` → `Ok(1)`）。
- `#84` `builder.rs::open_debugger` OHOS 分支：调用 `ensure_hdc_success("hdc shell pidof <bundle>", pidof.status.success(), &stdout, &stderr)?` 后，仅用 `parse_ohos_pidof_output(&stdout)?`；不再将 stderr 当作 PID 输出。

### D26 热补丁门控治理（#46、#89、#90、#91）
- `#46`：在 `build/patch.rs::anchor_instruction_bytes` 与 `serve/runner.rs::ohos_hotpatch_triple_supported` 增加 doc 注释说明：OHOS 补丁锚点指令仅定义于 AArch64（`[0xC0,0x03,0x5F,0xD6]`）与 X86_64（`[0xC3]`），armv7/i686 无可靠锚点故显式拒绝（错误含 triple 与 `aarch64`/`x86_64` 提示）；不扩大架构支持。
- `#89`：删除 `runner.rs::validate_hotpatch_support`（死代码）及引用它的测试；`hotpatch_target_supported_for_triple` 保持 `Ohos => ohos_hotpatch_triple_supported(triple)`、其他 `=> hotpatch_target_supported(bundle)`。
- `#90`：`hotpatch_target_supported(bundle)` 中 `BundleFormat::Ohos => false`（OHOS 必须经 triple 门控，无 triple 的 bundle 级判断不得宣称支持），其余 7 个格式 `true`；`validate_hotpatch_support_for_triple` 非 OHOS 分支逻辑不变。更新测试：`hotpatch_target_supported(Ohos)` 为 `false`，`hotpatch_target_supported_for_triple(Ohos, aarch64/x86_64)` 为 `true`，`validate_hotpatch_support_for_triple(Ohos, aarch64, true)` 为 `Ok`。
- `#91`：`test_harnesses.rs` 的 OHOS `device_triples` 追加 `"i686-unknown-linux-ohos"`。

### D27 模板权限/设置解析的宿主可测性
- `ohos_manifest.rs` 新增函数均纯函数（输入 `&DioxusConfig`），`app_name` 由调用方传入（`ohos_permission_entries(config, app_name)`），便于 UT 不依赖 `BuildRequest`。
- 模板渲染 UT 直接调用 `render_ohos_template(include_str!(...), &data)` 并解析输出，不写磁盘。

### 文件粒度规划

| 文件 | 预计新增/修改行（含 UT） | 说明 |
|------|--------------------------|------|
| `packages/cli/src/build/ohos_project.rs` | ~120 | 新增 escape fn；删除 2 字段与 `escape_json_string_content`；所有新函数 ≤60 行 |
| `packages/cli/src/build/ohos_project/tests.rs` | ~140 | 转义/往返/字段 UT |
| `packages/cli/src/build/ohos_manifest.rs` | ~260（含 UT ~120） | 新增 4 个解析函数；每个 ≤80 行；单函数不超过 150 行 |
| `packages/cli/src/config/manifest.rs` | ~60 | 4 个新字段 + UT |
| `packages/cli/src/config/manifest_mapper.rs` | ~70 | `ohos_background_modes` 字段与映射 + UT |
| `packages/cli/src/build/request.rs` | ~220（含 UT ~110） | 修改既有函数；新增 `ohos_lib_name`/`resolve_ohos_lib_name` 调用；不在单函数内堆积分支 |
| `packages/cli/src/build/ohos.rs` | ~120（含 UT ~70） | `deveco_home_with`、`parse_ohos_hdc_targets` |
| `packages/cli/src/build/builder.rs` | ~160（含 UT ~60） | `open_ohos`、`soft_kill`、`hotreload_bundled_assets`、`open_debugger` |
| `packages/cli/src/build/ohos_deploy.rs` | ~230（含 UT ~120） | 清理计划、env 转义、pidof、bftpd、dead-code cfg(test) |
| `packages/cli/src/serve/runner.rs` | ~130（含 UT ~60） | shutdown 清理、hotreload 错误处理、hotpatch 门控 |
| `packages/cli/src/cli/ohos_scaffold.rs` | ~100（含 UT ~50） | rev 常量、候选 helper |
| `packages/cli/src/cli/doctor.rs` | ~120（含 UT ~50） | `ohos_doctor_report` 与打印 |
| `packages/cli/src/cli/bundle.rs`、`packages/cli/src/build/apple.rs` | ~20 | 签名跟随 `?` |
| `packages/cli/src/test_harnesses.rs` | ~2 | 追加 i686 |
| `packages/cli/assets/ohos/gen/**` | ~90 | 模板修改/删除 |

单文件变更后均远低于 1000 行上限；新增/修改函数均 ≤150 行（`open_ohos` 保持 ~60 行）。

## Risks & Trade-offs

- [模板转义修改影响既有渲染 UT 与 `no_escape` 语义] → 更新 `ohos_handlebars_does_not_html_escape` 为 JSON 转义断言；新增渲染后 `serde_json5`/`serde_json` 解析往返测试；`signing_configs_json` 使用 triple-stache 并删除预转义避免双重转义。
- [`{{{signing_configs_json}}}` 若数据含 `}}` 会提前结束模板变量] → signing configs 由 serde_json 序列化且 name 已在 JSON 字符串内转义，模板变量名固定；UT 覆盖 name 含 `}}`/引号。
- [移除 `pages/Index.ets` 与 `module.json5` 的 `pages` 字段在真机上可能影响 ArkUI 页面发现] → `NativeAbility.loadWindowStageContent` 使用 `loadContentByName("NativeAbility")` 加载 HAR 内 `@Entry({routeName})` 页；p1 host UT 断言生成项目无 Index.ets/main_pages；真机 HAP 构建/启动验证记入 p3 `notes/manual-tests-ohos.md`（标注待真机验证）。
- [`[background]` 到 OHOS `backgroundModes` 是语义近似映射（fetch→dataTransfer、processing→taskKeeping；remote_notifications/external_accessory 无对应）] → 映射表在 D8 与 spec 中逐值枚举并测试；配置了 `KEEP_BACKGROUND_RUNNING` 却无 backgroundModes 时不会自动加权限；文档说明近似关系。
- [`.env` 值转义后 p2 未反转义会导致含 `\`/换行的值语义变化] → p1 仅对 `\`、`\n`、`\r` 转义（简单值不变），在 proposal Impact 与 design 中明确交接 p2 的 `load_debug_env_file` 反转义；若 p2 未实现，简单值仍正确。
- [linux `deveco_home` 候选路径因发行方式不同可能不完整] → 同时保留 `DEVECO_HOME`/`DEVECO_STUDIO_HOME` 显式覆盖与 3 个常见 Linux 路径，错误提示包含环境变量提示。
- [`resolve_bundle_identifier` 改 Result 但 `bundle_identifier()` 保留 String 可能掩盖绕过规划路径的非法值] → 规划期 `Platform::Ohos` 分支显式 `?`；`bundle_identifier` 的 `Err` 分支仅作为防御并 `tracing::error!`；UT 覆盖规划入口报错。
- [`platform_exe_name` 改 Result 波及 apple.rs/request.rs 调用点] → 仅 5 处调用，均为 Result 上下文或可提前绑定；`cargo clippy -D warnings` 验证。
- [`dx doctor` 无 SDK 环境] → `ohos_doctor_report` 接受 `Option<&OhosTools>`，None 时打印 `not found` 提示且 doctor 仍返回 Success；UT 覆盖 None 与 TempDir 伪造路径。
- [热补丁 `hotpatch_target_supported(Ohos)` 语义改为 false 可能影响未走 triple 门控的旧调用] → 全仓仅 `hotpatch_target_supported_for_triple` 非 OHOS 分支调用；测试断言 `validate_hotpatch_support_for_triple` 行为不变。
- [want args 编码契约变更风险] → 编码实现与常量不改，只把解码辅助收进 `#[cfg(test)]` 并补契约测试，p2 按同一格式解码。

## Test Design

### 测试策略
- 单元测试：全部新增/修改逻辑的 `#[cfg(test)] mod tests`（`ohos_manifest.rs`、`ohos_project.rs`、`request.rs`、`ohos.rs`、`ohos_deploy.rs`、`builder.rs`、`runner.rs`、`ohos_scaffold.rs`、`doctor.rs`、`manifest.rs`、`manifest_mapper.rs`）。
- 集成测试：无新增 `tests/` 目录；模板渲染用 `include_str!` 直接渲染 + `serde_json5`/`serde_json` 解析作为集成级校验。
- 源码断言测试：`builder_open_wiring_forwards_args`、`hotpatch_entry_points_use_triple_validator` 随实现更新（不新增同类断言）。
- 覆盖率：host 可插桩新增/修改生产行目标 ≥80%；不可达/平台专属分支（如 Windows 专属 `deveco_home` 候选仅通过 `exists` 闭包测试）在实现任务中列明。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---------------|---------------|------|--------|
| template-rendering / description 引号反斜杠换行转义 | `ohos_template_escapes_json_string_fields` | unit | `description = "A&B<C>\"'\\\n\u{1}"` 渲染 `{{description}}` 得 `A&B<C>\"'\\\n\u0001`，包入 `"..."` 后可被 `serde_json5::from_str` 解析为原字符串；`&<>` 不被 HTML 实体化 [源码:ohos_project.rs `no_escape`] |
| template-rendering / 裸 JSON 不转义 | `ohos_signing_configs_json_is_not_escaped` | unit | `build-profile.json5.hbs` 渲染 `signing_configs_json = [{"name":"a\"b"}]` 输出含原始 `"signingConfigs": [{"name":"a\"b"}]`，解析后 `signingConfigs[0].name == "a\"b"`；`signing_config` name 经 double-stache 转义为 `"a\"b"` 且不双重转义 |
| template-rendering / 控制字符转义 | `ohos_escape_escapes_control_characters` | unit | `\u{0}`→`\u0000`、`\u{1f}`→`\u001f`、`\t`→`\t`、`\r`→`\r`、U+0008→`\b`、U+000C→`\f`；`'`/`&`/`<`/`>`/`你好` 原样 |
| template-rendering / 未消费字段移除 | `ohos_handlebars_data_omits_unused_fields` | unit | `serde_json::to_value(hbs_data)` 的 object 不含 `library_name` 与 `project_name`；全部 `gen/**/*.hbs` 渲染成功 |
| template-rendering / 默认 description | `ohos_default_description_is_not_placeholder` | unit | package description None + exe `my-app` → `"my-app (Dioxus OHOS app)"`；Some(`"Custom"`) → `"Custom"`；输出不含 `"Please describe the basic information."` |
| template-rendering / 按权限 reason 资源 | `ohos_permission_reasons_generate_unique_resources` | unit | 权限 `["ohos.permission.INTERNET","ohos.permission.CAMERA"]` 且 `permission_reasons={"ohos.permission.CAMERA":"Camera needed"}` → entries 依次 `permission_reason_ohos_permission_internet`/`permission_reason_ohos_permission_camera`；CAMERA value `"Camera needed"`，INTERNET value `"<app_name> needs this permission to run"`；`string.json` 解析含两条 name/value；`module.json5` 每权限 `reason` 指向各自 `$string:` |
| template-rendering / permission_reasons 校验 | `ohos_permission_reasons_rejects_invalid` | unit | 空值、`"line\nbreak"` 值、`"bad-name"` 键 → `Err` 含对应键/字段名；未请求权限的键被忽略（entries 不含其资源） |
| template-rendering / 通知 scheme 默认与覆盖 | `ohos_notification_scheme_defaults_and_validates` | unit | 未配置→`"dioxus"`；`Some("my-app")`→`"my-app"`；`Some("1bad")`、`Some("")`、`Some("a b")`、`Some("a/b")` → `Err` 含 `notification_scheme`；`EntryAbility.ets` 渲染含 `new NotificationPlugin({ scheme: "my-app" })` |
| template-rendering / 全屏 catch 日志 | `ohos_entry_ability_logs_fullscreen_failure` | unit | 渲染 `EntryAbility.ets.hbs` 不含 `.catch(() => {})`，含 `console.error` 与 `setWindowLayoutFullScreen` |
| template-rendering / 移除 legacy Index | `ohos_project_omits_legacy_index_page` | unit | 渲染/生成路径不再写 `pages/Index.ets` 与 `main_pages.json`；`module.json5` 不含 `main_pages`/`"pages"` 键；`assets/ohos/gen` 下无 `Index.ets.hbs` 与 `main_pages.json` |
| template-rendering / 设置项反斜杠拒绝 | `ohos_setting_rejects_backslash` | unit | `compatible_sdk_version = "5.0.0(12)\\x"` 与 `runtime_os = "Harmony\\OS"` → `Err` 含字段名与 `backslash`；合法值仍 `Ok` |
| background-modes / 统一 [background] 映射 | `mapper_maps_background_to_ohos_modes` | unit | 全 true 的 `BackgroundConfig` → `["location","audioPlayback","dataTransfer","voip","bluetoothInteraction","taskKeeping"]`；仅 `remote_notifications`/`external_accessory` true → 空；逐字段单独 true 验证每个映射值 [源码:manifest_mapper.rs `map_background_modes`] |
| background-modes / background_modes 允许集合 | `ohos_background_modes_validates_enum_values` | unit | 9 个允许值 `dataTransfer`、`audioPlayback`、`audioRecording`、`location`、`bluetoothInteraction`、`multiDeviceConnection`、`wifiInteraction`、`voip`、`taskKeeping` 各自 `Ok`；`"Location"`、`"audio"`、`"task-keeping"`、`""` → `Err` 含非法值 |
| background-modes / 权限与模板输出 | `ohos_background_modes_adds_permission_and_template` | unit | 任一 mode 生效时 `request_permissions` 顺序 `INTERNET`、`KEEP_BACKGROUND_RUNNING`、mapper 权限、`[ohos] permissions` 且不重复；`module.json5` 含 `"backgroundModes": ["location"]`；空列表时不含 `backgroundModes` 且无 `KEEP_BACKGROUND_RUNNING` |
| request-planning / 非法 OHOS identifier | `ohos_identifier_invalid_override_fails` | unit | `resolve_bundle_identifier(Some("com.bad-name.app"), Ohos, "MyApp")` → `Err` 含 `com.bad-name.app`；`Some("com.1app")`、`Some("com")` → `Err`；`Some("com.acme_app.app")` → `Ok`；None → `Ok("com.example.myapp")`；Linux 非法 override 仍回退 `com.example.MyApp` |
| request-planning / OHOS 库名默认与覆盖 | `ohos_lib_name_defaults_overrides_and_validates` | unit | 默认 exe `my-app` → `my_app`；`lib_name = "custom_app"` → `custom_app`；`platform_exe_name` 输出 `libcustom_app.so`、`ohos_module_name` 输出 `custom_app`；非法 `""`、`"libfoo"`、`"Libfoo"`、`"foo.so"`、`"1app"`、`"a-b"`、`"应用"` → `Err` 含 `lib_name` |
| request-planning / workspace spec 读取失败 | `rewrite_ohos_workspace_spec_propagates_read_errors` | unit | 目录缺失（NotFound）→ `Ok(())`；`oh-package.json5` 为目录/不可读（非 NotFound）→ `Err` 含路径；非法 JSON5 → `Err` 含 `failed to parse`；合法含 `workspace:*` 仍被重写 |
| request-planning / host triple 映射与拒绝 | `host_ohos_triple_maps_architectures_without_host_fallback` | unit | Aarch64→`aarch64-unknown-linux-ohos`；X86_64→`x86_64-unknown-linux-ohos`；Arm→`armv7-unknown-linux-ohos`；X86_32→`i686-unknown-linux-ohos`；Riscv64/Wasm32 → `Err` 含 `Unsupported OpenHarmony host architecture`（不返回宿主 triple） |
| request-planning / 工具链完整性 | `verify_ohos_tool_paths_checks_cc_cxx_ar_ranlib_sysroot` | unit | 每个工具（linker、cc、cxx、ar、ranlib、sysroot、hdc、hvigorw、ohpm）单独缺失时 `Err` 含对应 name 与路径；全部存在 → `Ok(())` |
| request-planning / HAP 路径存在性 | `ohos_hap_path_requires_existing_file` | unit | 仅 signed 存在→signed 路径；仅 unsigned 存在→unsigned 路径；都不存在→`Err` 含两个候选路径与 `not found` |
| request-planning / versionCode 上限 | `ohos_version_code_rejects_components_over_999` | unit | 1.2.3→1_002_003；0.999.999→999_999；1.1000.0、0.0.1000 → `Err` 含版本号与 `999` |
| launch-deploy / open_ohos 失败回传 | `open_ohos_propagates_hdc_failure` | unit | 命令计划中 hdc 命令退出非 0 时 `open_ohos` 返回 `Err` 含命令 label 与输出；全部成功返回 `Ok(())` 并记录 `ohos_launched_log`；`builder_open_wiring_forwards_args` 断言 `open_ohos` 含 `&args` 且不含 `tokio::task::spawn` |
| launch-deploy / want args 编码契约 | `want_args_encoding_roundtrip_and_rejections` | unit | `[]`→None；`[""]`→`"0:"`；`["a"]`→`"1:61"`；`["--flag","hello world"]`→`"6:2d2d666c616711:68656c6c6f20776f726c64"`；`["a:b"]`→`"3:613a62"`；`["你好"]`→`"6:e4bda0e5a5bd"`；解码拒绝 `"abc"`、`"1:"`、`"1:6g"`、`"2:61"`、`"1:ff"`、`"-1:61"`；`OHOS_WANT_ARGS_KEY == "dioxus.args"` |
| launch-deploy / soft_kill 失败 | `soft_kill_returns_error_on_force_stop_failure` | unit | OHOS force-stop 退出码非 0 或 tools/hdc 解析失败 → `Err` 含 bundle id；成功 → `Ok(())`；非 OHOS 路径仍 `Ok(())` |
| launch-deploy / 资源推送失败传播 | `hotreload_asset_push_failure_is_propagated` | unit | `ohos_asset_push_outcome("a.js", Err(...))` → `Err` 含 `a.js` 与原因；`Ok(path)` → `Ok(())`；`hotreload_bundled_assets` OHOS 推送失败返回 `Err` 而非丢弃资源 |
| launch-deploy / bftpd 端口精确匹配 | `bftpd_process_matches_parameterized_port` | unit | `"/system/bin/bftpd -D -p 9021 -S"` 对 9021 true、对 90210 false；`"bftpd -p 90210"` 对 9021 false；多行含 `bftpd -p 9021` 与 `bftpd -p 90210` 对 9021 true；无 `-p` 或非 bftpd 行 false |
| launch-deploy / 端口转发清理计划 | `ohos_port_forward_cleanup_plan_removes_rport_and_fport` | unit | 带 device `SERIAL`、port 8080 → 两条命令：`["-t","SERIAL","rport","rm","tcp:8080","tcp:8080"]` 与 `["-t","SERIAL","fport","rm","tcp:10086","tcp:10086"]`；无 device 时无 `-t` 前缀 |
| launch-deploy / .env 转义 | `write_ohos_env_file_escapes_special_values` | unit | `[("KEY","VALUE"),("B","2"),("MULTI","a\nb"),("SLASH","c\\d"),("CR","e\rf"),("EQ","x=y")]` → 行 `KEY=VALUE`、`B=2`、`MULTI=a\nb`（字面反斜杠 n）、`SLASH=c\\d`、`CR=e\rf`、`EQ=x=y`；键含 `=`/`\n` → `Err` 含键名；简单两键输出仍为 `"KEY=VALUE\nB=2"` |
| launch-deploy / pidof 多值 | `pidof_multiple_values_takes_first` | unit | `"1 2"` → `Ok(1)`；`"4321"` → `Ok(4321)`；`""`、`"abc"`、`"12 abc"` → `Err` |
| launch-deploy / open_debugger pidof 失败处理 | `open_debugger_checks_pidof_status_and_stdout` | unit | pidof 非成功且 stderr 有文本 → `Err` 含 stderr，不尝试解析 stderr 为 PID；stdout 空且成功 → `Err` 含 `pidof output is empty`；stdout `"4321"` → 生成 attach plan |
| tooling / Linux deveco_home 候选 | `deveco_home_falls_back_to_linux_paths` | unit | 无 env 时，仅 `/opt/deveco-studio` exists → 返回 `/opt/deveco-studio`；仅 `$HOME/deveco-studio` exists → 返回该路径；`/usr/local/deveco-studio` 同理；`DEVECO_HOME` 设置时优先于所有候选 |
| tooling / doctor OHOS 段 | `doctor_ohos_report_lists_tools_and_targets` | unit | `tools=None` → native_root/hdc/ohpm/hvigorw 均 `"not found"`，4 个 target 均 false；伪造 TempDir 中仅 `aarch64-unknown-linux-ohos` 存在 → targets 顺序为 4 个固定 target 且仅 aarch64 为 true；报告字符串含 `OHOS`、`sdk native`、`hdc`、`ohpm`、`hvigorw`、4 个 target 名 |
| tooling / first_device_serial 解析 | `first_device_serial_parses_targets_output` | unit | `"[empty]\n"`→None；`"ERR: something\n"`（含空白）→None；`"SERIAL1\nSERIAL2\n"`→`Some("SERIAL1")`；`"[empty]\nSERIAL1\n"`→`Some("SERIAL1")`；命令退出非 0 → None |
| scaffold / rev 与 sibling 布局 | `scaffold_uses_synced_ability_rev_and_layout_candidates` | unit | 无 sibling 时生成 Cargo.toml 含 `rev = "2a74f81d"` 与 git repo；`DIOXUS_OHOS_ABILITY_SRC` 指向含 `crates/{ability,derive}/Cargo.toml` 的临时目录时优先使用 path；祖先 `deps-tauri3/openharmony-ability/crates` 仍命中；祖先 `openharmony-ability/crates` 命中；`ability_crates_candidates` 顺序 = env → deps-tauri3 → sibling |
| hotpatch-gate / 架构门控与文档 | `ohos_hotpatch_triple_gate_accepts_aarch64_and_x86_64` / `ohos_hotpatch_triple_gate_rejects_armv7_and_i686` | unit | 保持现有断言：aarch64/x86_64 `Ok` 且 `hotpatch_target_supported_for_triple` true；armv7/i686 `Err` 含 triple、`aarch64`、`x86_64`；anchor bytes Aarch64 `[C0,03,5F,D6]`、X86_64 `[C3]`、Arm/I386 `None` |
| hotpatch-gate / 死代码移除与 OHOS bundle 级语义 | `hotpatch_target_supported_requires_triple_for_ohos` | unit | `validate_hotpatch_support` 不存在于 `runner.rs` 源码；`hotpatch_target_supported(Ohos)` 为 false，其余 7 格式为 true；`validate_hotpatch_support_for_triple(Ohos, aarch64, true)` `Ok`；`validate_hotpatch_support_for_triple(Ohos, armv7, true)` `Err`；`validate_hotpatch_support_for_triple(Ohos, armv7, false)` `Ok`；`hotpatch_entry_points_use_triple_validator` 仍通过 |
| hotpatch-gate / harness i686 | `harness_fullstack_multi_target_includes_ohos_i686` | unit | `test_harnesses.rs` 中 OHOS `device_triples` 含 `i686-unknown-linux-ohos` 与 aarch64/armv7/x86_64 四项（源码/常量断言） |

### 测试基础设施
- Fixtures：沿用 `tempfile::TempDir`、`ohos_manifest.rs` 现有 `DioxusConfig` 构造 helper、`ohos_project/tests.rs` 的 `hbs_data()`（更新后）、`ohos_deploy/tests.rs` 的 fake hdc 脚本（仅 `#[cfg(unix)]`/Windows `.cmd`）。
- 新增 helper：`OhosConfig` 构造测试辅助（`Default` + 字段赋值）；`ohos_manifest` 的 `permission_entries_for_test` 无需额外 mock（纯函数）。
- 外部依赖：既有 `serde_json`、`serde_json5`、`toml`、`tempfile`、`target-lexicon`、`anyhow`；不新增 crate 依赖。

## Task Signals
tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
