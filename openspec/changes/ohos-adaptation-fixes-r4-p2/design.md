# ohos-adaptation-fixes-r4-p2 — Design

## Context

- 基线：主仓 `acd0995a5`（tag `ohos-baseline-p10`）；`deps-tauri3` 已同步上游 `ohdev`（tao `f667d9d3`、wry `2abf093`、openharmony-ability `2a74f81d`），快照 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`。
- 审计报告：`D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md`，Phase 2 覆盖 #2–#7、#12–#44、#45（设备侧）、#53/#55–#67、#68（desktop 侧）。
- 上游新 API（以同步后源码签名为准，只读消费）：
  - plugin-deep-link：`DeepLinkClient::take_initial_uri(&self) -> Result<Option<String>>`、`take_want_parameters(&self) -> Result<Vec<WantParameterEntry>>`；`WantParameterEntry { key, string_value, number_value, boolean_value }`。
  - plugin-clipboard：`revision() -> Result<u32>`（需 `api-18` feature）、`read_mime(Vec<String>, bool) -> Result<ClipboardMimeSnapshot>`、`write_mime(Vec<ClipboardMimeContent>)`、`read_records() -> Result<Vec<ClipboardRecord>>`、`write_records(Vec<ClipboardRecord>)`、`write_uris(Vec<String>)`；`ClipboardRecord { text, metadata, encoded_image, uri }`。
  - plugin-menu：`popup_commands(MenuPopupCommandsRequest)`、`popup_menubar(MenuPopupMenubarRequest)`；`MenuCommandItem { id, text, enabled }`；校验均为单一错误文案：`"Invalid command menu window, items or position"`（window_id 空、x/y 非有限、x<0 或 y<0、restore_focus_id 去空白为空、items 空、items>128、item id/text 去空白为空、id 重复）与 `"Invalid application menu window, position or focus target"`（window_id 空、x/y 非有限、restore_focus_id 去空白为空）。
  - plugin-notification：`ShowNotificationRequest` 字段 `actions/silent/group/sender_name/image/avatar/slot`，校验文案 `"Notification supports at most 3 actions"`、`"Invalid notification tag, title, body or action"`、`"Notification image exceeds 16 MiB"`、`"Unsupported notification slot '{slot}'"`。
- p1 契约（只读）：`packages/cli/src/build/ohos_deploy.rs` 的 `encode_ohos_want_args` 输出重复 `"{len}:{hex}"`，键 `OHOS_WANT_ARGS_KEY = "dioxus.args"`；`.env` 值转义 `\`→`\\`、换行→`\n`、回车→`\r`。p1 D5：通知 scheme 由 CLI 模板配置注入 `EntryAbility.ets`，p2 `notification.rs` 只消费 plugin API、不硬编码 scheme。p2 不改 `packages/cli/**`。
- p3 契约（只读）：#16 tao `drag_window` 返回 `Err(ExternalError::NotSupported(_))`；#17 wry `delete_cookie`/`focus_parent` 返回 `Err`；#18 tao `set_window_icon` 记录错误；#25 tao `set_always_on_top` 子窗口记录错误。p2 主仓侧不依赖旧静默 `Ok(())`。
- 安全约束：不触碰 `signing/`、`.mcp.json`、`.cargo/config.toml`；仅本地提交不 push。OHOS 判定统一 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`；不新增 `unwrap()/expect()` panic 面。
- 核对结论：`packages/manganis/src/{ohos.rs,lib.rs}` 无 `manganis_core::ffi::Platform`/`PlatformIdentifiers` 消费方（grep 全仓仅 `manganis-core/src/ffi.rs` 自身测试），故 #64 采用移除方案，该两文件无需修改。

### §6 核实结论（写入本设计文档，不改 `notes/manual-tests-ohos.md`）

1. **#53 根窗口 `headless=true`：不修复，记录**。`webview.rs:373` 以 `!cfg.window.window.visible` 计算 `headless`，根窗口在 `app.rs:399-402` 先以 `with_visible(false)` 创建、`handle_start_cause_init` 在 WebView init 后用 `visibility_after_init`（= 用户请求的可见性）显示；`headless` 仅作为解释器初始化参数传入 `protocol::desktop_handler`，不改变窗口可见性语义。保持现状，不伪造真机结论。
2. **#54 drag-drop overlay：上游同步已解决**，p2 不修改（`webview.rs` 已有 `with_drag_drop_overlay(true)`），由 p3 在 notes 记录。
3. **#55 `window_id().unwrap_or(0)`**：tao 所有 OHOS 窗口创建路径均赋 `Some(id)`，回退不可达；主仓仍按卫生项移除静默 `0`（D15a），改为显式错误。
4. **#56 subsecond OHOS 沙箱 dlopen：无设备证据不改代码，仅记录验证计划**。现状：`subsecond/src/lib.rs:556-601` 在 `#[cfg(any(unix, windows))]` 块内非 Android 路径使用 `libloading::Library::new(&table.lib)`，OHOS 目标 `cfg(unix)` 成立、`target_env = "ohos"`，因此走该分支；`libloading` 依赖 `dlopen`，沙箱路径（应用 files 目录）是否允许 `dlopen` 需真机确认。**验证计划（状态：待真机验证）**：
   1. 构建 debug 版示例（含 `dioxus-desktop` 热重载），通过 `dx`/hdc 部署到 OHOS 真机；
   2. 记录 `PatchTable.lib` 实际路径与权限（`hdc shell ls -l <path>`）；
   3. 在设备上触发 hot-patch 应用，观察 `apply_patch` 返回：成功或 `PatchError::Dlopen { .. }`/`AnchorLookup { .. }`；
   4. 采集 hilog 中 `subsecond` / `dlopen` / `dlsym` 相关日志；
   5. 判定：`dlopen` 成功且 anchor 解析成功 → 记录 PASS 证据；失败 → 记录错误码与路径，后续轮次决定是否需要拷贝可加载目录或改用其他补丁机制。不得在无设备证据时改代码或伪造 PASS。
5. **#57 `/data/local/tmp/dx/`**：真机 `ls -ld` 为 `drwxrwx--x shell shell`（host 侧 hdc 可写，app 沙箱独立 uid 仅可遍历/读），由 D27 增加探测/环境变量可配置。

## Goals / Non-Goals

**Goals**

1. 修复 P0 缺陷 #2–#7，均有 host UT。
2. 初始化/窗口/文件对话框/`.env`/插件注册失败可观测并传播；资源路径拒绝 `..`；`#[manganis::ffi]` 同模块多块不再冲突。
3. 暴露上游新能力（通知、深链、剪贴板、菜单、want args 解码），补齐快捷键映射与 repeat/Released 语义。
4. 完成 P2 卫生项（cfg 漂移、tokio 门控、死代码、路径布局说明）。
5. 所有新增/修改的 host 可插桩生产行有测试，覆盖率目标 ≥80%。

**Non-Goals**

- 不修改 `packages/cli/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`。
- 不实现 p3 的 deps 行为（#16/#17/#18/#25），不依赖其旧静默语义。
- 不为 #56 编写未经验证的 dlopen 变通代码；不修改 `notes/manual-tests-ohos.md`。
- 不引入新的 panic 面；不把 OHOS 代码写进非 OHOS 平台分支。

## Decisions

### A. 快捷键 / Accelerator

**D1（#2 + #29）`Clear` 不再借用 `Numpad5` 键码，注册时显式拒绝；消除 `unwrap_or(0)`**

- `accelerator.rs`：`ACCELERATOR_KEY_INFO` 的 `keycode` 字段改为 `Option<i32>`；`Numpad5` 保持 `Some(2108)`，`Clear` 改为 `None`（注释说明 OHOS InputKit 无独立 Clear keycode，2108 为 Numpad5）。
- `pub(crate) fn ohos_keycode(key: AcceleratorKey) -> Option<i32>`：`.find(...).and_then(|info| info.keycode)`；不再 `.unwrap_or(0)`。
- `Accelerator::try_hotkey_id(&self) -> Option<u32>`：`let final_key = ohos_keycode(self.key)?; let bits = u32::try_from(final_key).ok()?; Some(bits | (self.modifiers.bits() << 16))`。保留 `pub fn hotkey_id(&self) -> u32` 作为兼容包装：`match self.try_hotkey_id() { Some(id) => id, None => 0 }`（0 表示无键码，注释明确）。
- `HotKey::validate()`（OHOS）：在 1–2 修饰键检查后，若 `self.accelerator().and_then(|a| a.try_hotkey_id()).is_none()` 返回 `HotkeyError::Unsupported("the Clear key is not supported on OpenHarmony: no distinct keycode is available (Numpad5 is 2108)".to_string())`；`HotKey::id()` 对无效或不可映射返回 0。
- `Accelerator::parse` 仍接受 `"clear"`（解析层不依赖平台），由注册校验拒绝；`HotkeySpecData::from_accelerator(&Accelerator) -> Option<HotkeySpecData>` 用 `try_hotkey_id()?`（D3）。
- 测试：`ut_accelerator_key_info_covers_every_key` 改为断言已映射 keycode 唯一、`Clear` 为 `None`、其余 >0 且 <65536；`ut_new_accelerator_keys_match_ohos_constants` 更新 `Clear → None`、`Numpad5 → Some(2108)`；新增 `ut_clear_key_is_rejected_on_ohos`、`ut_clear_and_numpad5_do_not_share_hotkey_id`。

**D2（#27）补齐键映射**

- `AcceleratorKey` 新增变体：`Shift`、`Control`、`Alt`、`NumLock`、`ScrollLock`、`NumpadMultiply`、`NumpadAdd`、`NumpadDecimal`、`NumpadDivide`、`NumpadSubtract`。
- 键码（来自 `keycode.d.ts`）：`Shift` 2047、`Control` 2072、`Alt` 2045、`NumLock` 2102、`ScrollLock` 2075、`NumpadMultiply` 2114、`NumpadAdd` 2116、`NumpadDecimal` 2117、`NumpadDivide` 2113、`NumpadSubtract` 2115。`ACCELERATOR_KEY_INFO` 补齐；wire name：`"shift"`、`"ctrl"`、`"alt"`、`"numlock"`、`"scrolllock"`、`"numpadmultiply"`、`"numpadadd"`、`"numpaddecimal"`、`"numpaddivide"`、`"numpadsubtract"`。
- `shortcut.rs::HotKey::key_from_dioxus`：删除 `(K::Subtract, AcceleratorKey::Minus)`，新增 `K::Subtract → NumpadSubtract`、`K::NumpadMultiply → NumpadMultiply`、`K::NumpadAdd → NumpadAdd`、`K::NumpadDecimal → NumpadDecimal`、`K::NumpadDivide → NumpadDivide`、`K::Shift → Shift`、`K::Control → Control`、`K::Alt → Alt`、`K::NumLock → NumLock`、`K::ScrollLock → ScrollLock`。
- 说明：`ctrl`/`shift`/`alt` 作为 chord 的修饰符 token 仍按修饰键解析；单独作为最终键时通过 `HotKey::new(Some(modifiers), KeyCode::Shift)` 等构造。
- 测试：`ut_key_from_dioxus_covers_numpad_and_modifier_keys`、`ut_subtract_is_not_minus`。

**D3（#29）`HotkeySpecData` 构造显式化**

- `HotkeySpecData::from_accelerator(&Accelerator) -> Option<HotkeySpecData>`（调用 `from_accelerator_with_repeat(acc, false)`）；`from_accelerator_with_repeat(&Accelerator, repeat: bool) -> Option<HotkeySpecData>`：`let final_key = ohos_keycode(acc.key)?;` 构造 `pre_keys`、`final_key`、`repeat`。无 `unwrap_or(0)`、无 panic。
- 调用方：`MonitorBackend::register` 在 `validate()` 后 `from_accelerator_with_repeat(&accelerator, hotkey.repeat())`，`None` 返回 `HotkeyError::Unsupported(...)`。
- 测试：`ut_hotkey_spec_data_rejects_unmapped_key`（Clear → `None`，Numpad5 → `Some` 且 `final_key == 2108`）。

**D4（#28）`repeat` 可配置并透传**

- OHOS `HotKey` 新增字段 `repeat: bool`（`new`/`from_parts`/`parse` 默认 `false`）；新增 `pub fn with_repeat(mut self, repeat: bool) -> Self`、`pub fn repeat(&self) -> bool`。
- `MonitorBackend::register` 使用 `HotkeySpecData::from_accelerator_with_repeat(&accelerator, hotkey.repeat())`，并 `HotkeySpec::new(data.pre_keys, data.final_key).with_repeat(data.repeat)`。
- 测试：`ut_hotkey_repeat_defaults_false_and_roundtrips`、`ut_hotkey_spec_repeat_passthrough`。

**D5（#26）`Released` 语义记录与派发验证**

- InputKit 插件仅提供触发回调（Pressed），无 release 事件；**不合成** `Released`。`HotKeyState` 文档保留并补充 `pub fn supports_key_release() -> bool { false }`（OHOS `shortcut::ohos_model`）。
- `GlobalHotKeyEvent::dispatch` 对 `Released` 原样投递；新增 host 测试 `ut_released_event_dispatch_reaches_handler`（`set_event_handler` 捕获 `HotKeyState::Released`，断言 `event.id` 与状态）与 `ut_supports_key_release_is_false`。

**D6（#62）`HotKey::from_str` 延迟校验保留错误消息**

- OHOS `IntoAccelerator for &str`：`HotKey::from_str(self).unwrap_or_else(|err| HotKey::invalid(err.to_string()))`（不再把原始输入当消息）。
- `HotKey::validate()` 对 invalid carrier 返回 `HotkeyError::HotKeyParseError(message)`；`id() == 0`；`ShortcutRegistry::add_shortcut` 在 OHOS 校验失败返回含原始解析错误的 `ShortcutRegistryError`。
- 测试：`ut_from_str_invalid_carrier_keeps_parse_error`（`"ctrl+notakey"` → validate 错误文本 `"unsupported key 'notakey'"`；`"ctrl+shift+alt+a"` → `"shortcut supports at most 2 modifiers"`；`id()==0`）。

**D7（#63）`GlobalHotKeyManager::new()` 不再 `unwrap`**

- OHOS `GlobalHotKeyManager::new() -> Self`（不可失败，移除 `Result`）；`ShortcutRegistry::new()` 直接 `manager: GlobalHotKeyManager::new()`；更新相关测试与调用。
- 测试：`ut_global_hotkey_manager_new_is_infallible`。

### B. 启动引导

**D8（#4）桥插件注册失败传播，带插件名**

- 新模块 `packages/desktop/src/ohos_boot.rs`（`#[cfg(any(target_env = "ohos", test))]`，`#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]`）：
  - `pub(crate) fn register_failure_message(label: &str, err: impl Display) -> String` → `"failed to register the OHOS {label} bridge plugin: {err}"`；
  - `pub(crate) fn probe_failure_message(label: &str, detail: &str) -> String` → `"failed to probe the OHOS {label} bridge plugin: {detail}"`；
  - `pub(crate) fn runtime_init_failure_message(err: impl Display) -> String` → `"failed to initialize the OHOS runtime: {err}"`。
- `launch_ohos.rs`：`ensure_bridge_plugin!` 展开为返回 `Result<(), String>` 的语句：`Registered => Ok(())`，`Unregistered => register_plugin(factory).map_err(|err| register_failure_message(label, err))`，`ProbeFailed(detail) => Err(probe_failure_message(label, detail))`；所有调用 `?`。
- `setup_ohos_runtime(&mut Config) -> Result<(), String>`：注册顺序不变（webview, window, app-control, resource, notification, files, clipboard, url, deep-link, autostart, permission, menu, status-bar, ffi），任一失败立即 `Err`；随后 `install_ohos_ffi_invoker`、`menubar::init`、`trayicon::init`、`notification::init`、资源 provider、`desktop_config.event_loop` 全部 `?`。
- `launch_virtual_dom_blocking`：`if let Err(err) = setup_ohos_runtime(&mut desktop_config) { tracing::error!("{}", runtime_init_failure_message(&err)); return; }`，在 `App::new`/根窗口创建前失败。
- 测试：`ut_register_failure_message_includes_plugin_label`、`ut_probe_failure_message_includes_plugin_label`、`ut_runtime_init_failure_message`。

**D9（#12/#13）菜单/托盘/通知客户端初始化返回 `Result`**

- `menubar::init` → `Result<(), String>`：`MenuClient::new` 失败 `"failed to create the OHOS menu client: {err}"`；`register_menu_event_sender` 失败 `"failed to register the OHOS menu event sender: {err}"`；`reset_session` 仍先执行。
- `trayicon::init` → `Result<(), String>`：`"failed to create the OHOS status bar client: {err}"`、`"failed to subscribe to OHOS status bar events: {err}"`、`"failed to spawn the OHOS status bar event thread: {err}"`（失败时 `reset_state()`）。
- `notification::init` → `Result<(), String>`：`NotificationClient::new` 失败 `"failed to create the OHOS notification client: {err}"`（不再写 `tracing::error!` 后返回）。
- `menubar::init_menu_bar`（#13）：`set_menubar_key` 失败仍记录 `tracing::error!("failed to set the OHOS menu bar: {err}")`（签名保持 `()`，不阻塞调用方；文档明确错误通过日志与 `set_menubar` 的 `Result` 暴露）；`window_key_for` 失败保持 warn。
- 测试：纯消息格式化 helper 位于 `ohos_boot.rs`（`menu_client_init_error` 等）或直接由 `format!` 断言；host 测试 `ut_init_failure_messages_are_prefixed` 覆盖三类消息前缀。

**D10（#15 + p1 D25）`.env` 解析反转义与可观测**

- `ohos_boot.rs`：`pub(crate) fn parse_env_file(content: &str) -> Result<Vec<(String, String)>, String>`：
  - 逐行（按 `\n`，去掉行尾 `\r`）`trim`；空行或 `#` 开头跳过；
  - `split_once('=')` 失败 → `Err("invalid .env line {line}: missing '='")`（`line` 为 1-based 行号）；
  - `key = key.trim()`；要求非空、首字符非数字且全部 `[A-Za-z0-9_]`，否则 `Err("invalid .env key '{key}' on line {line}")`；
  - 值反转义：`\\`→`\`、`\n`→LF、`\r`→CR；遇到 `\` 后无字符或其它字符 → `Err("invalid escape sequence in .env value for key '{key}'")`；其它字符原样保留。
- `load_debug_env_file()`：仅 `cfg(debug_assertions)`；`session_cache_dir()` 为 `None` 时返回；读 `.env`：`NotFound` 静默，其它错误 `tracing::warn!("failed to read the debug .env file: {err}")` 返回；解析错误 `tracing::warn!("failed to parse the debug .env file: {err}")` 返回（不应用半截结果）；成功后逐项 `unsafe { std::env::set_var(key, value) }`。
- 测试：`ut_parse_env_file_unescapes_values`（`A=a\\b\nc\rd` 等）、`ut_parse_env_file_skips_comments_and_empty`、`ut_parse_env_file_rejects_missing_equals_and_bad_key`、`ut_parse_env_file_rejects_invalid_escape`。

**D11（#45 设备侧）want args 解码与访问器**

- `ohos_boot.rs`：
  - `pub(crate) const OHOS_WANT_ARGS_KEY: &str = "dioxus.args";`
  - `pub(crate) fn decode_ohos_want_args(raw: &str) -> Result<Vec<String>, String>`：循环解析 `{len}:{hex}`；`raw` 为空 → `Ok(vec![])`；找不到 `:` → `Err("invalid OHOS want args encoding: missing length separator")`；长度段为空或含非数字（如 `-1`）→ `Err("bad argument length")`；`usize` 溢出 → `Err("argument length overflow")`；hex 长度不足/含非 hex（大小写均接受）→ `Err("bad hex digit")`；字节非 UTF-8 → `Err("invalid UTF-8")`；剩余字符不足时同样报 `"bad hex digit"`/`"bad argument length"`。契约示例（p1 D22）：`""`→`[]`、`"0:"`→`[""]`、`"1:61"`→`["a"]`、`"6:2d2d666c616711:68656c6c6f20776f726c64"`→`["--flag","hello world"]`、`"3:613a62"`→`["a:b"]`、`"6:e4bda0e5a5bd"`→`["你好"]`；拒绝 `"abc"`、`"1:"`、`"1:6g"`、`"2:61"`、`"1:ff"`、`"-1:61"`。
  - `pub(crate) fn extract_want_args(entries: &[crate::deep_link_model::WantParameter]) -> Result<Option<Vec<String>>, String>`：查找 `key == "dioxus.args"` 的第一项；无 → `Ok(None)`；有 `string_value` → `decode_ohos_want_args(raw).map(Some)`；无字符串值 → `Err("dioxus.args want parameter must be a string")`。
- `deep_link_model.rs`（`#[cfg(any(target_env = "ohos", test))]`）：`WantParameter { key: String, string_value: Option<String>, number_value: Option<f64>, boolean_value: Option<bool> }`；`impl From<openharmony_ability::WantParameterEntry>` 仅 `cfg(target_env = "ohos")`。
- `launch_ohos.rs`：`static WANT_ARGS: std::sync::Mutex<Vec<String>>`（`lock().unwrap_or_else(|e| e.into_inner())` 不 panic）；`pub fn want_args() -> Vec<String>`（返回副本，默认空）；启动时调用 `crate::deep_link::capture_startup_event()`（D33）得到 args 结果：`Ok(Some(args))` 写入 slot，`Err(err)` → `tracing::warn!("ignoring invalid dioxus.args want parameter: {err}")`。调用时机：`setup_ohos_runtime` 成功后、`App::new` 之前（release 也执行）。
- 测试：`ut_decode_ohos_want_args_contract`（全部 p1 示例与拒绝项）、`ut_extract_want_args_missing_string_invalid`。

**D12（#59）`launch` 返回类型对齐**

- `launch_ohos.rs` 移除 `launch_virtual_dom_blocking`、`launch_virtual_dom`、`launch` 显式 `-> ()`（等价 unit 返回），保留文档说明 OHOS `EventLoop::run` 立即返回、生命周期由 NAPI 回调驱动；非 OHOS `launch.rs` 保持 `-> !`。
- 测试：编译期校验（host `cargo test -p dioxus-desktop --lib` + OHOS `cargo check --target aarch64-unknown-linux-ohos` 若工具链可用，见测试基础设施）。

### C. 窗口生命周期与桌面服务

**D13（#3）子窗口创建时隐藏失败向上传播**

- `webview.rs`：新增纯 helper `fn ohos_initial_visibility(desired_visible: bool, hide_result: Result<(), String>) -> Result<bool, String>`：`desired_visible == true` 或 `hide_result == Ok(())` → `Ok(desired_visible)`；否则 `Err(format!("could not hide OHOS sub-window at creation: {err}"))`。
- `try_new` 中 OHOS 非根窗口：`let hide_result = if visibility_after_init { Ok(()) } else { crate::window_ops::perform(&window, WindowOp::Hide).map_err(|e| e.to_string()) }; visibility_after_init = ohos_initial_visibility(visibility_after_init, hide_result)?;`（原 `tracing::debug!` 删除；错误由 `try_create_window` 传播到 D15 的 `PendingWindowError::Failed`）。
- 测试：`ut_ohos_initial_visibility_propagates_hide_error`、`ut_ohos_initial_visibility_keeps_visible_windows`。

**D14（#4 根窗口）根窗口创建失败不 panic**

- `WebviewInstance::new` 改为仅 `#[cfg(not(target_env = "ohos"))]`（保留非 OHOS 现有行为，不新增 panic 面）；OHOS 路径统一使用 `try_new`（改为 `pub(crate)`）。
- `app.rs::handle_start_cause_init`（OHOS 分支）：`let mut webview = match WebviewInstance::try_new(cfg, virtual_dom, self.shared.clone(), true) { Ok(w) => w, Err(err) => { tracing::error!("{}", root_window_error_message(&err)); return; } };`；新增 `#[cfg(any(target_env = "ohos", test))] fn root_window_error_message(err: &str) -> String { format!("failed to create the root window: {err}") }`。
- 测试：`ut_root_window_error_message` 位于 `app.rs::tests`。

**D15（#14）`PendingDesktopContext` 区分取消与失败**

- `desktop_context.rs`：
  - 新增 `#[derive(Debug, Clone, PartialEq, Eq)] pub enum PendingWindowError { Canceled, Failed(String) }`；`Display`：`Canceled => "window creation was canceled"`、`Failed(message) => "window creation failed: {message}"`；`impl std::error::Error`。`lib.rs` 导出 `PendingWindowError`。
  - `PendingWebview.sender: futures_channel::oneshot::Sender<Result<DesktopContext, String>>`；`PendingDesktopContext.receiver: oneshot::Receiver<Result<DesktopContext, String>>`。
  - `PendingDesktopContext::resolve(self) -> Result<DesktopContext, PendingWindowError>`：`match self.receiver.await { Ok(Ok(ctx)) => Ok(ctx), Ok(Err(message)) => Err(PendingWindowError::Failed(message)), Err(_) => Err(PendingWindowError::Canceled) }`；`IntoFuture::Output` 同步更新。
  - `PendingWebview::try_create_window`（OHOS）：`match WebviewInstance::try_new(...) { Ok(v) => { let ctx = ...; self.sender.send(Ok(ctx.clone())).ok(); Ok(v) } Err(err) => { self.sender.send(Err(err.clone())).ok(); Err(err) } }`；`create_window`（非 OHOS）发送 `Ok(context)`。
  - `app.rs::handle_new_window` OHOS 失败分支保留 `tracing::error!("failed to create new window: {err}")`（不重复发送）。
  - 文档更新：`DesktopService::new_window`、`Config::with_ohos_window_label/kind` 说明配置/构建失败返回 `Err(Failed(message))`，事件通道关闭返回 `Err(Canceled)`。
- 测试：`ut_pending_desktop_context_resolve_returns_err_when_canceled`（更新）、`ut_pending_desktop_context_resolve_returns_failed_with_message`（`send(Err("boom"))` → `Failed("boom")`）、`ut_pending_window_error_display`。

**D15a（#55）窗口 ID 缺失显式失败，移除 `unwrap_or(0)`**

- `webview.rs` 新增 `fn ohos_window_id(window_id: Option<i64>) -> Result<i64, String>`：`window_id.ok_or_else(|| "OHOS window has no window id assigned".to_string())`。
- `try_new` 在 OHOS WebView builder 前 `let window_id = ohos_window_id(window.window_id())?;`，链式调用改为 `.with_window_id(window_id)`，不再 `window.window_id().unwrap_or(0)`。
- 测试：`ut_ohos_window_id_requires_assigned_id`（`Some(3)`→`Ok(3)`、`None`→`Err("OHOS window has no window id assigned")`）。

**D15b（#31）文件对话框失败与取消可区分**

- `file_upload.rs`（OHOS）新增：
  - `#[derive(Debug, PartialEq, Eq)] pub(crate) enum FileDialogOutcome { Selected(Vec<PathBuf>), Canceled, Failed(String) }`；
  - `pub(crate) fn classify_file_dialog_result(result: Result<Vec<PathBuf>, String>) -> FileDialogOutcome`：`Ok(paths) if paths.is_empty()` → `Canceled`；`Ok(paths)` → `Selected(paths)`；`Err(message)` → `Failed(message)`；
  - `pub(crate) async fn try_get_file_event_async(&self, parent_window_id: i32) -> Result<Vec<PathBuf>, String>`：选项校验失败 → `Err(format!("invalid OHOS file dialog options: {error}"))`；`show` 失败 → `Err(format!("OHOS file dialog failed: {error}"))`；成功时 `Ok(entries.filter_map(file_uri_to_path 并 warn).collect())`；
  - 兼容方法 `get_file_event_async(&self, parent_window_id: i32) -> Vec<PathBuf>` 调用 `try_get_file_event_async`，`Err(err)` 时 `tracing::warn!("{err}")` 并返回空（仅兼容旧调用方；协议路径改用 `try_get_file_event_async`）。
- `protocol.rs` 的 OHOS 文件对话框任务调用 `try_get_file_event_async(parent_window_id)`：`Err(err)` → `tracing::error!("{err}")` 后响应空文件列表；`Ok(paths)` → `classify_file_dialog_result(Ok(paths))`，`Selected` 使用 paths、`Canceled` 使用空列表，两者分别记录 debug 日志 `"OHOS file dialog canceled"` / 无错误日志。响应体与取消一致（`values: []`），但失败有 error 日志、取消无。
- 测试：`ut_classify_file_dialog_result`（`Ok(vec![])`→`Canceled`；`Ok(vec![PathBuf::from("/a")])`→`Selected(vec!["/a"])`；`Err("boom")`→`Failed("boom")`）。

**D16（#18）默认窗口图标显式降级**

- `webview.rs`：纯 helper `fn apply_default_window_icon(has_explicit_icon: bool, load: impl FnOnce() -> Result<(), String>) -> Result<(), String>`：`has_explicit_icon` → `Ok(())` 不调用 `load`；否则返回 `load()`。`try_new` 使用：
  `if let Err(err) = apply_default_window_icon(cfg.window.window.window_icon.is_none(), || crate::default_icon().map(|icon| { window = window.with_window_icon(Some(icon)); }).map_err(|e| e.to_string())) { tracing::warn!("failed to load the default window icon: {err}"); }`。
- 与 p3 #18 对齐：tao 若返回错误会记录/上报，主仓不再用 `.ok()` 静默吞错；图标加载失败只 warn 不阻止窗口创建。
- 测试：`ut_apply_default_window_icon_skips_explicit_icon`、`ut_apply_default_window_icon_propagates_error`。

**D17（#19/#20/#21）主窗口隐藏、状态持久化、debug 置顶文档与纯函数**

- #19：`app.rs::handle_close_requested` 中 OHOS `WindowHides` + `WindowKind::UiAbility` 保持 `tracing::warn!("WindowHides is not supported for the main UIAbility window")`；`WindowCloseBehaviour` 文档保持；测试 `ut_operation_support_rejects_main_hide`。
- #20：状态持久化仅 `cfg(all(debug_assertions, not(any(target_os = "android", target_os = "ios", target_env = "ohos"))))`；`app.rs` 新增纯函数 `fn persist_window_state_enabled(target_ohos: bool, debug: bool) -> bool { debug && !target_ohos }` 并在 cfg 注释/文档引用；测试 `ut_persist_window_state_enabled_matrix`。
- #21：`config.rs` 新增纯函数 `fn debug_always_on_top(target_ohos: bool, env_value: Option<bool>, debug: bool) -> Option<bool> { if target_ohos || !debug { None } else { Some(env_value.unwrap_or(true)) } }`；`Config::new` 非 OHOS 分支改用该函数；测试 `ut_debug_always_on_top_matrix`。

**D18（#22/#23）标题失败与 window_ops 显式拒绝锁定**

- #22：`document.rs::set_title` OHOS 分支保持 `tracing::warn!("failed to set window title: {error}")`；测试 `ut_title_support_and_error_display`（`title_support(false)` → `Unsupported("window title is not displayed when decorations are disabled")`；`WindowOpError::UnsupportedTitle` Display 含该原因）。
- #23：`window_ops.rs` 行为已显式（不改逻辑）；补齐测试锁定文案与拒绝顺序：
  - `ut_operation_support_rejects_main_hide`：UiAbility+Hide → `Unsupported("the main UIAbility window has no window-level hide API")`；其余窗口/操作 Supported；
  - `ut_feature_support_messages`：`"always_on_bottom is a no-op on OHOS"`、`"set_cursor_position is not supported on OHOS"`、`"window state persistence is disabled on OHOS"`；
  - `ut_map_child_window_config_validation_order_and_messages`：scale factor → window name → width/height 顺序与三条消息；
  - `ut_window_op_error_display`：`MainWindowCloseRequiresAppEvent` 文案；`state_from_flags`/`restore_action`/`background_color_argb`/`argb_to_rgba` 边界（透明 → `0x00000000`）。

**D19（#24）print / zoom / query 失败传播**

- `desktop_context.rs`：新增 `pub fn try_print(&self) -> Result<(), String>`、`pub fn try_set_zoom_level(&self, level: f64) -> Result<(), String>`：分别调用 `self.webview.print()`/`self.webview.zoom(level)`，错误格式 `format!("Open print modal failed: {e}")` / `format!("Set webview zoom failed: {e}")`；原 `print()`/`set_zoom_level()` 调用 `try_*` 并在 `Err` 时 `tracing::warn!("{err}")`。
- `query.rs`：新增纯函数 `fn query_eval_failure_message(err: &str) -> String { format!("Failed to evaluate query script: {err}") }`；`QueryEngine` 新增 `fn handle_eval_error(&self, id: usize, err: impl Display)`：`tracing::warn!("Query error: {err}"); self.fail(id, query_eval_failure_message(&err.to_string()));`；`new_query` 的 `evaluate_script` 失败分支调用 `self.handle_eval_error(request_id, err)`。
- 测试：`ut_try_print_error_message`（helper `fn print_error_message(err: impl Display) -> String` 测试 `"Open print modal failed: x"`）、`ut_query_eval_failure_message`、`ut_handle_eval_error_fails_pending_query`（同模块测试构造 `QueryEngine` 并插入带 oneshot 的 `QueryEntry`，调用 `handle_eval_error(0, "boom")`，receiver 收到 `Err("Failed to evaluate query script: boom")`）、`ut_new_query_fails_pending_query_on_eval_error`（源码/调用路径检查 `new_query` 调用 `handle_eval_error`）。

**D20（#16/#17/#25 主仓侧）拖拽与 wry 能力显式错误、文档对齐**

- `desktop_context.rs`：新增纯 helper `fn drag_outcome(fullscreen: bool, result: impl FnOnce() -> Result<(), String>) -> Result<(), String>`：`fullscreen` → `Ok(())`（不调用）；否则 `result().map_err(|e| format!("failed to drag window: {e}"))`。新增 `pub fn try_drag(&self) -> Result<(), String>` 使用 `drag_outcome(self.window.fullscreen().is_some(), || self.window.drag_window().map_err(|e| e.to_string()))`；`drag()` 调用 `try_drag()`，`Err` 时 `tracing::warn!("{err}")`（由 debug 提升为 warn）。删除 `handle_drag_result`（唯一调用点已改为 `drag()`，测试改为 `drag_outcome`）。
- #17：`DesktopService::webview` 字段文档更新为：OHOS 上 `WebView::delete_cookie`/`focus_parent` 由 wry 返回明确 `Err`（p3 #17），调用方通过公开 `webview` 字段直接处理 `Result`；不再描述为 no-op；不新增 cookie 依赖或额外 wrapper。
- #25：`DesktopService` 文档说明 OHOS 主窗口 `set_always_on_top` 失败由 tao 记录错误（p3 #25），主仓不假设成功；`app.rs` 菜单 `dioxus-float-top` 调用保持。
- 测试：`ut_drag_outcome_fullscreen_is_noop`、`ut_drag_outcome_propagates_error_with_prefix`；文档更新由静态检查 `grep -n "no-op" packages/desktop/src/desktop_context.rs` 无命中验证。

**D21（#58）`Shutdown` 变体 cfg 统一**

- `ipc.rs`：移除 `UserWindowEvent::Shutdown` 的 `#[cfg(not(target_env = "ohos"))]`；注释说明 OHOS 当前不发出该事件，但变体在所有目标存在以消除 cfg 漂移。
- `launch_ohos.rs`：`match` 增加 `UserWindowEvent::Shutdown => {}`（显式忽略）。
- 测试：将 `ut_non_ohos_shutdown_variant_exists` 改为无条件 `ut_shutdown_variant_exists`。

### D. 文件对话框 / 上传 / 资源

**D22（#5）文件对话框解析失败仍消费 responder**

- `protocol.rs`：
  - 抽出 `fn parse_file_dialog_request(request: &Request<Vec<u8>>) -> dioxus_core::Result<FileDialogRequest>`（header、base64、JSON 三步，错误上下文不变）。
  - `fn empty_file_dialog_response() -> Response<Vec<u8>>`：`200 OK`、`Content-Type: application/json`、body `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}`。
  - `file_dialog_responder_sync`：`match parse_file_dialog_request(&request) { Ok(file_dialog) => { 原 spawn/sync 逻辑 } Err(err) => { tracing::error!("failed to parse the OHOS file dialog request: {err:?}"); responder.respond(empty_file_dialog_response()); Err(err) } }`；保证 responder 总被消费。
- `desktop_handler` 保持 `if let Err(err) = ... { tracing::error!(...) }`（responder 已在函数内消费）。
- 测试：`ut_parse_file_dialog_request_missing_header_and_bad_json`、`ut_empty_file_dialog_response_is_ok_json`；`ut_file_dialog_parse_failure_consumes_responder` 因 `wry::RequestAsyncResponder` 无公开构造函数，host 测试以 `parse_file_dialog_request` 返回 Err + `empty_file_dialog_response()` 覆盖分支并在测试基础设施列明不可构造原因。

**D23（#30）父窗口 ID 透传**

- `webview.rs`：请求处理器闭包捕获 `let dialog_parent_window_id = crate::file_dialog::dialog_parent_window_id(window.window_id());`；`desktop_handler(..., headless, dialog_parent_window_id)`。
- `protocol.rs`：`desktop_handler`、`file_dialog_responder_sync` 增加 `parent_window_id: i32` 参数；OHOS 线程调用 `try_get_file_event_async(parent_window_id)`（D15b）。
- `file_upload.rs`：`try_get_file_event_async(&self, parent_window_id: i32)` 与 `get_file_event_async(&self, parent_window_id: i32)`；`FileDialogOptions { parent_window_id, .. }`。
- `file_dialog.rs`：新增 `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))] pub(crate) fn dialog_parent_window_id(window_id: Option<i64>) -> i32 { window_id.and_then(|id| i32::try_from(id).ok()).unwrap_or(0) }`（0 为 plugin 约定无父窗口哨兵，不新增 panic）。
- 测试：`ut_dialog_parent_window_id_maps_valid_and_invalid`（`Some(7)`→7、`Some(0)`→0、`None`→0、`Some(i64::MAX)`→0）。

**D24（#33）不可读条目容错语义保留并测试**

- `protocol.rs::append_ohos_file_entries` 保持逐条跳过 + `tracing::warn!("skipping an OHOS file selection entry: {err:?}")`；抽出纯插入 helper `fn insert_entries_at(values: &mut Vec<SerializedFormObject>, position: usize, entries: Vec<SerializedFormObject>)`。
- 测试：`ut_insert_entries_preserves_position_and_order`（空列表、中间位置、末尾）、`ut_append_ohos_file_entries_skips_unreadable_without_dropping_others`（构造两个不存在路径 + 一个临时文件，通过 `serialized_file_entry` 模拟：不可读条目跳过、可读条目保留）。

**D25（#32/#60）文件上传非阻塞 I/O、size 失败处理、模块卫生**

- `file_upload.rs` 删除第 1 行 `#![allow(unused)]` 与第 5–6 行死 `tokio` 导入；`tokio` 导入仅在 `cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))` 下按需引入（D40）。
- `NativeFileData` 实现（`DesktopFileData`）：
  - `size()`：`file_size_or_zero(&self.0)`：`std::fs::metadata` 失败时 `tracing::warn!("failed to read file metadata for {}: {e}", path.display())` 并返回 `0`；成功返回 `m.len()`。
  - `last_modified()`：失败返回 `0`（不 panic）。
  - 线程 helper：`fn spawn_blocking_io<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = Result<T, String>>`：创建 `futures_channel::oneshot`；`std::thread::Builder::new().name("dioxus-file-io".to_string()).spawn(move || { let _ = tx.send(work()); })`；spawn 失败返回立即 `Err(format!("failed to spawn file IO thread: {e}"))`；否则等待 `rx.await`：`Ok(value)` 或 `Err("file IO thread was canceled".to_string())`。
  - `read_bytes`：`cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))` 用 `tokio::fs::read(&self.0).await.map_err(CapturedError::from)`；其它目标 `spawn_blocking_io({ let path = self.0.clone(); move || std::fs::read(&path) }).await`，`Ok(Ok(bytes))` → `Ok(bytes)`，`Ok(Err(io))` → `Err(CapturedError::from(io))`，`Err(message)` → `Err(CapturedError::from(std::io::Error::new(std::io::ErrorKind::Other, message)))`。
  - `read_string` 同理（`std::fs::read_to_string`/`tokio::fs::read_to_string`）。
  - `byte_stream`：`futures_util::stream::once(self.read_bytes()).filter_map(|res| async move { match res { Ok(bytes) => Some(Ok(bytes)), Err(err) => Some(Err(err)) } })`（保持一次产出语义）。
- 测试：`ut_file_size_or_zero_missing_file_returns_zero`、`ut_desktop_file_data_reads_existing_file_async`（`futures::executor::block_on` 读取临时文件）、`ut_desktop_file_data_size_missing_returns_zero`、`ut_desktop_file_data_read_bytes_missing_returns_err`、`ut_spawn_blocking_io_returns_work_result`（`block_on(spawn_blocking_io(|| 42)) == Ok(42)`）、`ut_spawn_blocking_io_preserves_error_value`（work 返回 `Err::<(), String>("x")` → `Ok(Err("x"))`）。

**D26（#6）资源路径 `..` 穿越拒绝**

- `asset-resolver/src/native.rs::normalize_ohos_asset_path`：percent-decode、`\`→`/`、trim、去掉前导 `/assets/` 与 `/` 之后，按 `/` 分割；若任一组件 == `".."` → 返回 `None`（保留空/尾 `/` 拒绝）。`to_ohos_load_asset`/`to_ohos_load_asset_exists` 中 `normalized` 为 `None` 时记录 `tracing::warn!("rejecting invalid OHOS asset path: {filepath}")` 并走 rawfile 失败/None（不 join `..`）。
- 测试：`ut_normalize_ohos_asset_path_rejects_parent_traversal`：`"../secret"`、`"/assets/../secret"`、`"a/../b"`、`"..\\secret"`、`"%2e%2e/secret"`、`"/assets/%2E%2E/x"`、`"assets/../"` → `None`；合法 `"a/b.txt"`、`"/assets/a/b.txt"` → `Some("a/b.txt")`；更新 `ut_normalize_ohos_asset_path_variants`。

**D27（#57）`cli-config` OHOS 路径探测与环境变量可配置**

- `cli-config/src/lib.rs`：
  - 新增常量 `pub const OHOS_SESSION_CACHE_DIR_ENV: &str = "DIOXUS_OHOS_SESSION_CACHE_DIR";`、`pub const OHOS_ASSET_OVERRIDE_DIR_ENV: &str = "DIOXUS_OHOS_ASSET_OVERRIDE_DIR";`；保留 `OHOS_SESSION_CACHE_DIR = "/data/local/tmp/dx/"`、`OHOS_ASSET_OVERRIDE_DIR = "/data/storage/el2/base/files/dx/"`。
  - `pub fn resolve_ohos_session_cache_dir(env_value: Option<&str>, probe: impl Fn(&Path) -> bool) -> PathBuf`：`env_value` 去空白后非空 → `PathBuf::from(trimmed)`；否则 `probe(Path::new(OHOS_SESSION_CACHE_DIR))` 为 true → 默认常量；否则回退 `PathBuf::from(OHOS_ASSET_OVERRIDE_DIR)`。
  - `pub fn resolve_ohos_asset_override_dir(env_value: Option<&str>) -> PathBuf`：`env_value` 去空白非空 → 该路径；否则默认常量。
  - `fn probe_writable_dir(dir: &Path) -> bool`：`create_dir_all(dir)` 成功后在 `dir` 下写探针文件 `.dioxus_write_probe_<pid>` 并删除，全部成功 → true；否则 false（不 panic）。
  - `ohos_session_cache_dir()`：`resolve_ohos_session_cache_dir(std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref(), probe_writable_dir)`；`ohos_asset_override_dir()`：`resolve_ohos_asset_override_dir(std::env::var(OHOS_ASSET_OVERRIDE_DIR_ENV).ok().as_deref())`；`session_cache_dir()` OHOS 分支调用 `ohos_session_cache_dir()`；Android 路径不变。
- 测试：`ut_resolve_ohos_session_cache_dir_prefers_env`（`Some("/tmp/custom")` + probe false → `/tmp/custom`；空白 env 忽略）、`ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true`、`ut_resolve_ohos_session_cache_dir_falls_back_to_sandbox_when_probe_false`（→ `/data/storage/el2/base/files/dx/`）、`ut_resolve_ohos_asset_override_dir_env_override`、`ut_probe_writable_dir_temp_dir`；更新 `ohos_dirs_return_documented_constants`。

**D28（#66）`asset-resolver` 依赖 optional 门控**

- `packages/asset-resolver/Cargo.toml`：OHOS 目标依赖 `openharmony-ability-plugin-resource = { path = "../../../deps-tauri3/openharmony-ability/crates/plugin-resource", optional = true }`；`native = ["dep:http", "dep:percent-encoding", "dep:infer", "dep:dioxus-cli-config", "dep:openharmony-ability-plugin-resource"]`。`native.rs` 中 `openharmony_ability_plugin_resource` 仅在 `cfg(target_env = "ohos")` 引用（仍位于 `#[cfg(feature = "native")]` 模块），非 OHOS 目标不构建该路径依赖。
- 若实现时 Cargo 拒绝“feature 引用目标专属 optional dep”，回退方案：新增 `ohos = ["dep:openharmony-ability-plugin-resource"]` 并让 `native` 包含 `"ohos"`（不改变对外 feature 名 `native`）。
- 验证：`cargo check -p dioxus-asset-resolver`（默认）与 `cargo test -p dioxus-asset-resolver --features native` 通过；`cargo tree -p dioxus-asset-resolver --features native` 在 host 不出现 plugin-resource（目标专属）。

### E. manganis / subsecond

**D29（#7）`#[manganis::ffi]` 生成模块名按插件唯一化（OHOS/Android/iOS 家族）**

- `manganis-macro/src/ffi/ohos.rs`：
  - 抽出 `fn plugin_hash(parser: &FfiBridgeParser, plugin_name: &str) -> String`（`DefaultHasher` 对 `parser.source_path` + `plugin_name` 求 16 位小写 hex；`generate_metadata` 复用同一 helper）与 `fn module_ident(prefix: &str, parser: &FfiBridgeParser, plugin_name: &str) -> Ident`（`format!("{prefix}_{}", plugin_hash(parser, plugin_name))`）。
  - `generate_ohos` 用 `mod #module_ident { ... }` + `pub use #module_ident::*;`；前缀保持 `__ffi_ohos`，现有 `find("mod __ffi_ohos")` / `contains("__ffi_ohos")` 断言仍成立。
  - `manganis-macro/src/ffi.rs` 的 Android（`mod __ffi_android`）与 Darwin（`mod __ffi_darwin`）采用相同 hash 后缀规则（各自前缀），同一模块内两个不同插件/不同路径块不再 E0428；同一插件同路径重复声明仍冲突（语义上就是重复定义，保留）。
- 测试：`ohos_ffi_macro_only_ohos_cfg` 保持（cfg 计数 2）；`ohos_ffi_macro_no_host_code_tokens` 改为匹配 `mod __ffi_ohos_`；新增 `ohos_ffi_module_name_is_unique_per_plugin`、`ut_ffi_module_ident_uses_same_hash_as_metadata`（模块名后缀 == metadata hash）；更新 `arkts_abi_dispatches_to_ohos_generator` 的 `contains("__ffi_ohos")`。

**D30（#64）移除 `manganis-core` 零消费方 `Platform::Ohos`**

- `manganis-core/src/ffi.rs`：移除 `Platform::Ohos` 变体；`PlatformFlags::all()` 改为 `0b000111`（Android+iOS+macOS），`mobile()` 改为 `0b000011`（Android+iOS）；`PlatformIdentifiers` 移除 `ohos` 字段。`OhosPluginMetadata` 与 `SymbolData::OhosPlugin` 保留。
- 测试：更新为 `platform_flags_masks_match_platform_variants`（断言 `all().0 == 0b000111`、`mobile().0 == 0b000011`、`supports(Platform::Android)`、`!supports(Platform::Macos)`、`Platform::Ohos` 不存在）；`ohos_plugin_metadata_const_new_fields` 不变。

**D31（#67）subsecond wasm dead_code 治理**

- `subsecond/src/lib.rs`：移除 `#[cfg_attr(target_family = "wasm", allow(dead_code))]`；将 `aslr_reference_with`、`anchor_offset`、`resolve_anchor_with`、`anchor_symbol_for` 全部标注 `#[cfg(any(unix, windows))]`（`aslr_reference()` 的 wasm 分支返回 0 不引用它们；`OHOS_ANCHOR_SYMBOL` 与 `__dioxus_subsecond_anchor` 保持原 cfg）。
- 测试：host（unix/windows）现有 anchor 测试继续通过；新增 `ut_anchor_offset_rejects_zero_and_regressed_anchor`（`anchor_offset(0,0)`/`anchor_offset(1,2)` → `InvalidAnchor`；`anchor_offset(10, 4)` → `Ok(6)`）、`ut_resolve_anchor_with_maps_lookup_error`（lookup 返回 `Err("missing")` → `AnchorLookup { symbol, reason: "missing" }`）。
- #56：按 Context 核实计划执行，p2 不改 `apply_patch` 逻辑；不伪造 PASS。

### F. 系统集成与菜单托盘

**D32（#36）通知暴露上游字段**

- `notification.rs`：
  - 新增 `#[derive(Clone, Debug, PartialEq, Eq)] pub struct NotificationAction { pub id: String, pub label: String }`，`NotificationAction::new(id, label)`。
  - `Notification` 新增字段：`actions: Vec<NotificationAction>`、`silent: Option<bool>`、`group: Option<String>`、`sender_name: Option<String>`、`image: Option<Vec<u8>>`、`avatar: Option<Vec<u8>>`、`slot: Option<String>`；保留 `icon: Option<Vec<u8>>`（旧字段，映射到 `avatar`，新 `with_avatar` 优先）。
  - Builder：`with_actions(Vec<NotificationAction>)`、`with_silent(bool)`、`with_group(impl Into<String>)`、`with_sender_name(impl Into<String>)`、`with_image(Vec<u8>)`、`with_avatar(Vec<u8>)`、`with_slot(impl Into<String>)`、`with_social(bool)`（slot = `"social"` / `"default"`）。
  - `validate()` 顺序与文案对齐 plugin：`actions.len() > 3` → `"Notification supports at most 3 actions"`；tag/title/body 空白或任一 action `id`/`label` 空白 → `"Invalid notification tag, title, body or action"`；`image`/`avatar`/`icon` 任一 > 16 MiB → `"Notification image exceeds 16 MiB"`；`slot` 非 `"default"`/`"social"` → `format!("Unsupported notification slot '{slot}'")`。
  - OHOS `show`：构建 `ShowNotificationRequest::new(...)` 并应用 `actions`、`silent`、`group`、`sender_name`、`image`、`avatar`（`avatar.or(icon)`）、`slot`（`with_slot` 或 `with_social`）；不硬编码通知 scheme（p1 D5 由模板配置注入）。
- 测试：`ut_notification_valid_full_payload_passes`、`ut_notification_default_slot_passes`（`slot = Some("default")` 通过）、`ut_notification_rejects_more_than_three_actions`、`ut_notification_rejects_empty_action`、`ut_notification_rejects_oversized_image_and_avatar`、`ut_notification_rejects_unknown_slot`、`ut_notification_social_sets_slot`；更新 `valid_payload_passes`/`empty_text_fields_are_rejected`/`oversized_icon_is_rejected` 期望文案。

**D33（#37 + #45 启动侧）深链 `take_*` 封装与事件推送**

- 新模块 `packages/desktop/src/deep_link_model.rs`（`#[cfg(any(target_env = "ohos", test))]`，`#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]`）：
  - `pub struct WantParameter { pub key: String, pub string_value: Option<String>, pub number_value: Option<f64>, pub boolean_value: Option<bool> }`；
  - `#[derive(Clone, Debug, Default, PartialEq)] pub struct DeepLinkEvent { pub uri: Option<String>, pub parameters: Vec<WantParameter> }`；
  - `pub(crate) fn deep_link_event_from_startup(uri: Option<String>, entries: Vec<WantParameter>) -> (DeepLinkEvent, Result<Option<Vec<String>>, String>)`：`extract_want_args(&entries)` 取 `dioxus.args`；事件 `parameters` 过滤掉 `dioxus.args` 项（保留其它项），`uri` 原样。
- `deep_link.rs` 改为 `#[cfg(any(target_env = "ohos", test))]`（`lib.rs` 同步）；`pub use crate::deep_link_model::{DeepLinkEvent, WantParameter};`；plugin 导入与 `client()` 仅 `cfg(target_env = "ohos")`：
  - 保留 `initial_uri()`、`latest_uri()`；
  - 新增 `pub fn take_initial_uri() -> anyhow::Result<Option<String>>`；
  - 新增 `pub fn take_want_parameters() -> anyhow::Result<Vec<WantParameter>>`（转换 `WantParameterEntry`）；
  - `pub(crate) fn capture_startup_event() -> Result<Option<Vec<String>>, String>`：`take_initial_uri()` 失败 → `tracing::warn!("failed to read the initial OHOS deep link URI: {err}")` 并取 `None`；`take_want_parameters()` 失败 → `tracing::warn!("failed to read OHOS want parameters: {err}")` 并取空列表；`deep_link_event_from_startup(uri, entries)` 拆分；若 `event.uri.is_some() || !event.parameters.is_empty()` 则存入 `STARTUP_DEEP_LINK: Mutex<Option<DeepLinkEvent>>`（`lock().unwrap_or_else(|e| e.into_inner())` 不 panic）；返回 args 结果；
  - `pub(crate) fn take_pending_event() -> Option<DeepLinkEvent>`。
- `ipc.rs`：新增 `#[cfg(target_env = "ohos")] OhosDeepLink(crate::deep_link::DeepLinkEvent)`。
- `hooks.rs`：新增 `#[cfg(target_env = "ohos")] pub fn use_deep_link_event_handler(mut handler: impl FnMut(&crate::deep_link::DeepLinkEvent) + 'static) -> WryEventHandler`，监听 `UserWindowEvent::OhosDeepLink`。
- `app.rs`：新增 `#[cfg(target_env = "ohos")] pub fn handle_ohos_deep_link(&mut self, event: crate::deep_link::DeepLinkEvent)`：`if self.shared.proxy.send_event(UserWindowEvent::OhosDeepLink(event)).is_err() { tracing::warn!("failed to deliver OHOS deep link event"); }`；`handle_start_cause_init` 在根窗口插入 `self.webviews` 之后：`if let Some(event) = crate::deep_link::take_pending_event() { self.handle_ohos_deep_link(event); }`。事件经 event loop 代理投递为 `UserWindowEvent::OhosDeepLink`，`use_deep_link_event_handler` 可观察到启动事件。
- `launch_ohos.rs`：在 `setup_ohos_runtime` 成功后、`App::new` 之前调用 `crate::deep_link::capture_startup_event()`，按 D11 处理 args 结果。
- 测试：`ut_deep_link_event_from_startup_splits_args`、`ut_deep_link_event_from_startup_missing_args`、`ut_want_parameter_conversion`（host 构造 `WantParameter` 验证字段）、`ut_deep_link_event_is_send`（`fn assert_send<T: Send>() {}; assert_send::<DeepLinkEvent>()`）。

**D34（#38）自启动平台限制记录与显式能力查询**

- `autostart.rs` 改为 `#[cfg(any(target_env = "ohos", test))]`（`lib.rs` 同步），plugin 依赖与 `client()` 仅 `cfg(target_env = "ohos")`；模块文档明确：OHOS 普通应用无程序化开关，`enable`/`disable` 仅打开系统“应用启动管理”设置页，`is_enabled` 在 API < 21 恒返回 false。
- 新增 `pub fn supports_programmatic_toggle() -> bool { false }`；`enable()`/`disable()` 文档补充“打开设置页，不代表已修改状态”；返回类型保持 `anyhow::Result<()>`。
- 测试：`ut_autostart_does_not_support_programmatic_toggle`（`!supports_programmatic_toggle()`）。

**D35（#39）剪贴板错误启发式收紧**

- `clipboard.rs::read_error_degrades`：
  - 命中：`lower.contains("read_pasteboard")`；`lower.contains("permission denied")`；`lower.contains("authorization") && (lower.contains("clipboard") || lower.contains("pasteboard"))`；或（数字 token 中存在 `"201"` 且 `lower.contains("api 13") || lower.contains("api-13")`）。
  - 不再仅因出现 `"authorization"` 或孤立 `"201"` 降级。
- 测试：更新 `read_permission_error_degrades_to_none` 正例保持 4 条；负例新增 `"authorization failed"`、`"native clipboard requires OpenHarmony API 18 (201)"`、`"authorization token missing"`；新增 `ut_201_requires_api13_context`。

**D36（#40）剪贴板暴露上游新 API**

- `packages/desktop/Cargo.toml` OHOS 目标：`openharmony-ability-plugin-clipboard = { path = "...", features = ["api-18"] }`（`api-18` 隐含 `api-14`）。
- `clipboard.rs::imp`（OHOS）：重导出 `pub use openharmony_ability_plugin_clipboard::{ClipboardMimeContent, ClipboardMimeSnapshot, ClipboardRecord};`；新增：
  - `pub fn revision() -> anyhow::Result<u32>`（错误 `anyhow!(e.to_string())`；不降级为权限错误）；
  - `pub async fn read_mime(mimes: Vec<String>, list: bool) -> anyhow::Result<ClipboardMimeSnapshot>`（错误走 `degrade_or_err`）；
  - `pub async fn write_mime(contents: Vec<ClipboardMimeContent>) -> anyhow::Result<()>`；
  - `pub async fn read_records() -> anyhow::Result<Vec<ClipboardRecord>>`（错误走 `degrade_or_err`）；
  - `pub async fn write_records(records: Vec<ClipboardRecord>) -> anyhow::Result<()>`；
  - `pub async fn write_uris(uris: Vec<String>) -> anyhow::Result<()>`。
- 测试：`ut_clipboard_new_api_error_mapping`（`clipboard_read_error` 对 `read_mime`/`read_records` 权限消息返回 `Ok(None)` 降级）；OHOS 专属 wrapper 行为列入平台专属分支清单。

**D37（#41）菜单暴露 `popup_commands` / `popup_menubar`**

- `menu_model.rs`：新增 `#[derive(Debug, Clone, PartialEq, Eq)] pub struct MenuCommandItem { pub id: String, pub text: String, pub enabled: bool }`；校验 helper（与 plugin-menu 单一文案一致）：
  - `pub(crate) fn validate_command_popup(window_id: &str, items: &[MenuCommandItem], x: f64, y: f64, restore_focus_id: Option<&str>) -> Result<(), MenuError>`：任一条件（`window_id.is_empty()`、`!x.is_finite()`、`!y.is_finite()`、`x < 0.0`、`y < 0.0`、`restore_focus_id` 为 `Some` 且去空白为空、`items.is_empty()`、`items.len() > 128`、任一 item `id`/`text` 去空白为空、item `id` 重复）→ `Err(MenuError::Plugin("Invalid command menu window, items or position".to_string()))`；否则 `Ok(())`；
  - `pub(crate) fn validate_menubar_popup(window_id: &str, x: f64, y: f64, restore_focus_id: Option<&str>) -> Result<(), MenuError>`：任一条件（`window_id.is_empty()`、`!x.is_finite()`、`!y.is_finite()`、`restore_focus_id` 为 `Some` 且去空白为空）→ `Err(MenuError::Plugin("Invalid application menu window, position or focus target".to_string()))`；否则 `Ok(())`。
- `menubar.rs::ohos_platforms`：
  - `pub async fn popup_commands(window: &Window, items: Vec<MenuCommandItem>, x: f64, y: f64, restore_focus_id: Option<String>) -> Result<(), MenuError>`：`window_key_for(window)?`；`validate_command_popup(&key, &items, x, y, restore_focus_id.as_deref())?`；`client()?.popup_commands(MenuPopupCommandsRequest { window_id: key, items: items.into_iter().map(openharmony_ability_plugin_menu::MenuCommandItem::from).collect(), x, y, restore_focus_id }).await.map_err(|e| MenuError::Plugin(e.to_string()))`；提供 `impl From<MenuCommandItem> for openharmony_ability_plugin_menu::MenuCommandItem`。
  - `pub async fn popup_menubar(window: &Window, menu_name: Option<String>, x: f64, y: f64, restore_focus_id: Option<String>) -> Result<(), MenuError>`：校验后调用 `client()?.popup_menubar(MenuPopupMenubarRequest { window_id: key, menu_name, x, y, restore_focus_id })`。
  - 导出：`pub use` 增加 `popup_commands, popup_menubar`；OHOS re-export 增加 `MenuCommandItem`。
- 测试：`ut_validate_command_popup_accepts_valid_and_rejects_edges`、`ut_validate_menubar_popup_accepts_and_rejects`。

**D38（#42/#43/#44）菜单模型一致性与占位类型文档**

- #42：`menubar.rs::DioxusMenuIcon = ()`（OHOS/iOS/Android）补文档：OHOS 菜单图标经 `MenuItem::with_icon`/`with_native_icon` 的 `MenuItemData` 字节字段传递，不使用 muda `Icon` 占位类型；`default_icon.rs` 的 `DioxusIconTrait for DioxusMenuIcon` 保持 `not(any(ios, android, ohos))`。仅文档化，无 host 类型断言（host test 编译桌面分支，`DioxusMenuIcon` 为 muda 类型，列入平台专属分支）。
- #43：`MenuItem`、`CheckMenuItem` 新增字段 `pub accelerator_display_only: Option<bool>`（`with_id` 初始化为 `None`），新增 `pub fn with_accelerator_display_only(mut self, display_only: bool) -> Self`；`convert_entry` 使用 `item.accelerator_display_only`（Item/Check 传播；Submenu/Predefined 保持 `None`）。测试：`ut_accelerator_display_only_defaults_none_and_roundtrips`、更新 `ut_menu_item_data_maps_check_and_accelerator`。
- #44：补齐 muda 风格可变操作：
  - `MenuItem::set_text(&mut self, text: impl Into<String>)`、`set_enabled(&mut self, enabled: bool)`、`set_accelerator(&mut self, accelerator: Option<Accelerator>)`、`set_accelerator_display_only(&mut self, display_only: Option<bool>)`；
  - `CheckMenuItem::set_text`、`set_enabled`、`set_checked(bool)`、`set_accelerator`、`set_accelerator_display_only`；
  - `Submenu::set_text`、`set_enabled`；
  - 文档说明与 muda 的差异（OHOS 模型是快照，无原生句柄；变更后需重新 `set_menubar`/`popup_menu` 才生效；`MenuItem::new` 需要显式 id，使用 `with_id`）。
  - 测试：`ut_menu_item_setters_update_fields`、`ut_check_item_setters_update_fields`、`ut_submenu_setters_update_fields`。

**D39（#34/#35）托盘占位类型文档与未知点击类型**

- #34：`trayicon.rs` 的 `DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` = `()` 补文档：仅为与桌面 API 名称兼容的占位类型，OHOS 使用 `TrayItem`/`TrayIconImage` 与 `add/remove/update_*` 函数；`init_tray_icon`/`default_tray_icon` 仅桌面非 OHOS 编译。仅文档化（host test 编译桌面分支，类型为 `tray_icon` 类型，不写类型断言；列入平台专属分支）。
- #35：`TrayIconEvent` 新增 `Unknown(String)`；`tray_icon_event_from_click_type(click_type: &str) -> TrayIconEvent`：`"leftClick"` → LeftClick、`"rightClick"` → RightClick、其它 → `Unknown(click_type.to_string())`；`builtin_tray_click_action` 对 `Unknown` 返回 `None`；`ohos_platforms` 事件线程不再 `continue` 丢弃，改为 `UserWindowEvent::OhosTrayIconEvent(icon_event)`；`app.rs::handle_ohos_tray_icon_event` 对 Unknown 仅 debug 日志（`builtin_tray_click_action` 返回 None）。
- 测试：`ut_tray_icon_event_from_click_type_known_and_unknown`（`leftClick`→LeftClick、`rightClick`→RightClick、`middleClick`→`Unknown("middleClick")`、`""`→`Unknown("")`）、`ut_builtin_tray_click_action_ignores_unknown`。

### G. 卫生

**D40（#61）tokio 依赖门控与 `edits.rs` 去 tokio**

- `packages/desktop/Cargo.toml`：从 `[dependencies]` 移除 `tokio`；在 `[target.'cfg(not(target_env = "ohos"))'.dependencies]` 添加 `tokio = { workspace = true, optional = true, features = ["sync","rt-multi-thread","rt","time","macros","fs","io-util"] }`；feature `tokio_runtime = ["dep:tokio"]`（保留 `default = ["tokio_runtime", "transparent", "devtools"]`）。OHOS 由 `packages/dioxus/Cargo.toml` 以 `default-features = false` 引用，不启用 tokio；非 OHOS 桌面默认启用 `tokio_runtime`。
- 若 Cargo 拒绝 `dep:tokio` 引用目标专属 optional 依赖，回退方案：tokio 保持非目标专属 `optional = true` 且仅 `tokio_runtime` feature 启用（OHOS 不启用 feature 即不引入）。
- `edits.rs`：移除 `use tokio::sync::Notify;`；实现本地 `ServerLocationNotify`（`std::sync::Mutex<Vec<futures_channel::oneshot::Sender<()>>>`，`lock().unwrap_or_else(|e| e.into_inner())` 不 panic）：`new()`、`notified(&self) -> impl Future<Output = ()>`（创建 oneshot、push sender，等待 receiver；即使通知先于 poll 也完成）、`notify_waiters(&self)`（drain 并 send）；`owned_notify_future(notify: Arc<ServerLocationNotify>) -> Pin<Box<dyn Future<Output = ()>>>`：在构造时立即 `let fut = notify.notified(); Box::pin(async move { fut.await; })`（无需 `tokio::task::yield_now`）。
- `packages/dioxus/Cargo.toml`：保持现有目标分叉（OHOS/mobile `default-features = false`，非 mobile 桌面 `features = ["tokio_runtime"]`）；文档注明 desktop feature 仅用于桌面，OHOS 使用 mobile feature。
- 测试：`ut_server_location_notify_completes_when_notified_before_poll`、`ut_server_location_notify_wakes_multiple_waiters`、`ut_owned_notify_future_completes_after_notify`。

**D41（#65）OHOS 专用模块/类型 cfg 收敛**

- `lib.rs`：
  - `#[cfg(any(target_env = "ohos", test))] pub mod clipboard;`
  - `#[cfg(any(target_env = "ohos", test))] pub mod permission;`
  - `#[cfg(any(target_env = "ohos", test))] pub mod notification;`
  - `#[cfg(any(target_env = "ohos", test))] pub mod window_ops;` 且 `pub use window_ops::{...}` 同 cfg；
  - `#[cfg(any(target_env = "ohos", test))] pub mod autostart;`、`pub mod deep_link;`（D33/D34）；
  - `trayicon` 的 OHOS `pub use ohos_model::{...}` 保持 `#[cfg(target_env = "ohos")]`。
- 非 OHOS 非测试构建不再导出这些 OHOS 专属类型/函数；host `cargo test` 仍编译（`cfg(test)`）。
- 验证：`cargo check -p dioxus-desktop`（host，非 test）与 `cargo test -p dioxus-desktop --lib` 均通过；`cargo clippy -D warnings`。

**D42（#68）desktop `Cargo.toml` 路径依赖布局说明**

- `packages/desktop/Cargo.toml` OHOS 目标依赖块增加注释：`deps-tauri3/openharmony-ability/crates/*` 通过 `../../../deps-tauri3/openharmony-ability/crates/<crate>` 兄弟目录路径引用，仅本地工作区布局可用；CI/外部发布由 companion 仓 `ljy9812/dioxus-ohos-deps` 与 `patches/upstream/tao-wry-ability.md` pin 记录；examples 侧路径布局归 p3。无功能改动。

### 文件粒度规划

| 文件 | 变更性质 | 主要决策 | 预估生产/测试行 |
|------|----------|----------|-----------------|
| `packages/desktop/src/accelerator.rs` | 修改 | D1/D2/D3 | ~180 / ~150 |
| `packages/desktop/src/shortcut.rs` | 修改 | D1/D4/D5/D6/D7 | ~180 / ~180 |
| `packages/desktop/src/ohos_boot.rs`（新） | 新增 | D8/D10/D11 | ~220 / ~220 |
| `packages/desktop/src/launch_ohos.rs` | 修改 | D8/D9/D11/D12/D21/D33 | ~90 / ~20 |
| `packages/desktop/src/webview.rs` | 修改 | D13/D14/D15/D15a/D16/D23/D24 | ~140 / ~120 |
| `packages/desktop/src/protocol.rs` | 修改 | D22/D23/D24/D15b | ~90 / ~120 |
| `packages/desktop/src/file_upload.rs` | 修改 | D15b/D23/D25 | ~150 / ~130 |
| `packages/desktop/src/file_dialog.rs` | 修改 | D23 | ~20 / ~30 |
| `packages/desktop/src/desktop_context.rs` | 修改 | D15/D19/D20 | ~90 / ~90 |
| `packages/desktop/src/app.rs` | 修改 | D14/D15/D17/D33 | ~90 / ~90 |
| `packages/desktop/src/config.rs` | 修改 | D17/D21 | ~40 / ~40 |
| `packages/desktop/src/document.rs` | 修改 | D18 | ~10 / ~30 |
| `packages/desktop/src/window_ops.rs` | 修改 | D17/D18 | ~20 / ~150 |
| `packages/desktop/src/query.rs` | 修改 | D19 | ~30 / ~50 |
| `packages/desktop/src/menubar.rs` | 修改 | D9/D37/D38 | ~120 / ~40 |
| `packages/desktop/src/menu_model.rs` | 修改 | D37/D38 | ~140 / ~140 |
| `packages/desktop/src/trayicon.rs` | 修改 | D9/D39 | ~60 / ~60 |
| `packages/desktop/src/notification.rs` | 修改 | D32 | ~110 / ~110 |
| `packages/desktop/src/deep_link_model.rs`（新） | 新增 | D33 | ~90 / ~90 |
| `packages/desktop/src/deep_link.rs` | 修改 | D33 | ~110 / ~10 |
| `packages/desktop/src/autostart.rs` | 修改 | D34 | ~20 / ~15 |
| `packages/desktop/src/clipboard.rs` | 修改 | D35/D36 | ~100 / ~80 |
| `packages/desktop/src/permission.rs` | 修改 | D41 | ~5 / ~0 |
| `packages/desktop/src/ipc.rs` | 修改 | D21/D33 | ~15 / ~20 |
| `packages/desktop/src/hooks.rs` | 修改 | D33 | ~25 / ~0 |
| `packages/desktop/src/edits.rs` | 修改 | D40 | ~70 / ~70 |
| `packages/desktop/src/lib.rs` | 修改 | D15/D33/D34/D41 | ~30 / ~0 |
| `packages/desktop/src/default_icon.rs` | 修改 | D16/D38（文档） | ~10 / ~0 |
| `packages/desktop/Cargo.toml` | 修改 | D36/D40/D42 | ~25 / ~0 |
| `packages/dioxus/Cargo.toml` | 修改 | D40（注释/校验） | ~5 / ~0 |
| `packages/asset-resolver/src/native.rs` | 修改 | D26 | ~40 / ~70 |
| `packages/asset-resolver/Cargo.toml` | 修改 | D28 | ~5 / ~0 |
| `packages/manganis/manganis-macro/src/ffi/ohos.rs` | 修改 | D29 | ~35 / ~0 |
| `packages/manganis/manganis-macro/src/ffi.rs` | 修改 | D29 | ~40 / ~0 |
| `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs` | 修改 | D29 | ~0 / ~90 |
| `packages/manganis/manganis-core/src/ffi.rs` | 修改 | D30 | ~15 / ~30 |
| `packages/subsecond/subsecond/src/lib.rs` | 修改 | D31 | ~10 / ~50 |
| `packages/cli-config/src/lib.rs` | 修改 | D27 | ~80 / ~100 |

合计约 2100 生产 + 2300 测试（在 roadmap ≈3600 行估算区间内）。所有新增逻辑优先落入独立小模块/纯函数；既有超大文件（shortcut/trayicon/menu_model/accelerator）只做局部修改，新增 helper 函数 ≤150 行。

### Risks & Trade-offs

1. **公开 API 变更**：`PendingDesktopContext::resolve`/`IntoFuture` 错误类型由 `Canceled` 变为 `PendingWindowError`；`Accelerator::try_hotkey_id` 新增，`hotkey_id` 保留；`ohos_keycode` 由 `pub` 改为 `pub(crate)`（OHOS 模块内部辅助，非 `lib.rs` 导出）；`HotkeySpecData::from_accelerator` 返回 `Option`；`Notification::validate` 文案对齐 plugin；`manganis-core::Platform::Ohos` 移除；OHOS 专属模块在非 OHOS 非测试构建不再导出。均为报告要求的显式语义，需在变更说明中列出。
2. **#17/#18/#25 依赖 p3**：主仓测试不得断言旧静默 `Ok(())`；p2 只验证主仓传播/文档与纯函数，p3 保持签名兼容。
3. **manganis Android/iOS 宏模块名**：本 phase 只对 OHOS 生成器有完整 host UT；Android/iOS 用同一 hash helper 与编译检查，端到端在 p3 示例构建验证。
4. **Cargo 目标专属 optional 依赖**：若 `native` feature 不能引用目标专属 optional dep，使用 D28 fallback `ohos` feature；若 `dep:tokio` 不能引用目标专属 optional dep，使用 D40 fallback（tokio 非目标专属 optional）；需 `cargo check` 验证。
5. **#56 dlopen**：无真机证据不改代码，仅计划；存在设备侧 `dlopen` 失败风险，后续轮次处理。
6. **`file_upload` 线程封装**：OHOS 每次文件读取创建线程，开销可接受（文件上传低频）；保证不阻塞事件循环。
7. **覆盖率**：OHOS 目标专属 wrapper（plugin 调用）在 host 不可执行，列为平台专属分支；所有可提取的校验/转换/消息逻辑放入 host 可编译模块。

## Test Design

### 测试策略

- **Host 可编译的纯逻辑模块**：`accelerator.rs`、`ohos_boot.rs`、`deep_link_model.rs`、`menu_model.rs`、`window_ops.rs`、`trayicon::ohos_model`、`clipboard`/`notification`/`permission`/`file_dialog`/`file_upload`/`protocol`/`query`/`config` 的纯 helper、`asset-resolver::native` 规范化、`manganis-macro` 代码生成、`manganis-core` flags、`subsecond` anchor、`cli-config` 路径解析。模块编译条件统一 `#[cfg(any(target_env = "ohos", test))]`（或文件内 `#[cfg(test)]` 测试），确保 host `cargo test` 可执行。
- **测试先行**：每个决策对应测试任务先于实现任务（tasks.md 中每组先测试后实现）。
- **OHOS 专属分支**（plugin 调用、tao/wry 运行时路径、事件线程）在 host 不可执行：通过纯 helper/消息断言 + 编译检查（若 OHOS target 工具链可用）覆盖；在下方“不可达/平台专属分支”列明。
- **门控命令**（实现阶段，单条串行执行）：`scripts/host-check.ps1`；`cargo test -p dioxus-desktop --lib`、`cargo test -p dioxus-asset-resolver --features native`、`cargo test -p manganis-macro`、`cargo test -p manganis`、`cargo test -p manganis-core`、`cargo test -p subsecond`、`cargo test -p dioxus-cli-config`；`cargo clippy -p <crate> --all-targets -- -D warnings`；`cargo llvm-cov` 增量覆盖率（主仓基线 `acd0995a5`，目标 ≥80% host 可插桩生产行）。
- **wasm 检查**：`cargo check -p subsecond --target wasm32-unknown-unknown --no-default-features`（目标未安装时记录为未执行，不伪造通过）。
- **OHOS 编译检查**：`cargo check -p dioxus-desktop --target aarch64-unknown-linux-ohos`（工具链/环境就绪时；用于 D41/D28/D36 门控）。

### Spec→Test 映射

| Scenario | Test Function | Type | 期望值 |
|----------|---------------|------|--------|
| Clear 与 Numpad5 具有不同结果 | `ut_clear_and_numpad5_do_not_share_hotkey_id`、`ut_accelerator_key_info_covers_every_key` | host UT | Numpad5 `ohos_keycode == Some(2108)`、`hotkey_id == 2108`；Clear `None`、`try_hotkey_id == None`、`hotkey_id == 0` |
| 注册 Clear 快捷键被显式拒绝 | `ut_clear_key_is_rejected_on_ohos` | host UT | `validate()` 返回 `Unsupported`，消息含 `"Clear"` 与 `"2108"`；`id() == 0`；`Accelerator::parse("ctrl+clear")` 与 `HotKey::from_str("ctrl+clear")` 可解析 |
| 修饰键与数字键盘键映射 | `ut_key_from_dioxus_covers_numpad_and_modifier_keys`、`ut_subtract_is_not_minus` | host UT | Shift 2047、Control 2072、Alt 2045、NumLock 2102、ScrollLock 2075、Multiply 2114、Add 2116、Decimal 2117、Divide 2113、Subtract 2115；`key_from_dioxus(Subtract) == NumpadSubtract != Minus` |
| 默认与显式 repeat | `ut_hotkey_repeat_defaults_false_and_roundtrips`、`ut_hotkey_spec_repeat_passthrough` | host UT | 默认 `false`；`with_repeat(true)` 后 `repeat() == true`；`HotkeySpec.repeat == HotKey.repeat()` |
| 手动派发 Released | `ut_released_event_dispatch_reaches_handler`、`ut_supports_key_release_is_false` | host UT | handler 收到 `Released` 与派发 id；`supports_key_release() == false` |
| 非法字符串保留错误 | `ut_from_str_invalid_carrier_keeps_parse_error` | host UT | `"ctrl+notakey"` → `"unsupported key 'notakey'"`；`"ctrl+shift+alt+a"` → `"shortcut supports at most 2 modifiers"`；id 0 |
| Manager 不可失败构造 | `ut_global_hotkey_manager_new_is_infallible` | host UT | `new()` 返回 manager，无 panic |
| 插件注册失败带插件名 | `ut_register_failure_message_includes_plugin_label`、`ut_probe_failure_message_includes_plugin_label` | host UT | `"failed to register the OHOS menu bridge plugin: boom"`、`"failed to probe the OHOS ffi bridge plugin: detail"` |
| 初始化失败阻止根窗口创建 | `ut_runtime_init_failure_message` + 代码检查（`setup_ohos_runtime` 失败在 `App::new` 前 return） | host UT + 静态检查 | `"failed to initialize the OHOS runtime: boom"`；`launch_virtual_dom_blocking` 中 `return;` 位于 `App::new` 调用之前 |
| 客户端创建失败前缀 | `ut_init_failure_messages_are_prefixed` | host UT | `"failed to create the OHOS menu client: boom"`、`"failed to create the OHOS status bar client: boom"`、`"failed to create the OHOS notification client: boom"` |
| 反转义与跳过 | `ut_parse_env_file_unescapes_values`、`ut_parse_env_file_skips_comments_and_empty` | host UT | 输入 `"# c\nA=a\\\\b\\nc\\rd\n\nB=2"` → `[("A","a\\b\nc\rd"),("B","2")]` |
| 非法行与转义 | `ut_parse_env_file_rejects_missing_equals_and_bad_key`、`ut_parse_env_file_rejects_invalid_escape` | host UT | `"NO_EQUALS"` → 含 `"missing '='"`；`"1BAD=x"` → 含 `"invalid .env key"`；`"A=\\q"` → 含 `"invalid escape sequence"` |
| 合法编码契约 | `ut_decode_ohos_want_args_contract` | host UT | `""`→`[]`、`"0:"`→`[""]`、`"1:61"`→`["a"]`、`"6:2d2d666c616711:68656c6c6f20776f726c64"`→`["--flag","hello world"]`、`"3:613a62"`→`["a:b"]`、`"6:e4bda0e5a5bd"`→`["你好"]` |
| 非法编码被拒绝 | `ut_decode_ohos_want_args_contract` | host UT | `"abc"`、`"1:"`、`"1:6g"`、`"2:61"`、`"1:ff"`、`"-1:61"` 均返回 `Err`，不 panic |
| 非字符串 want 参数 | `ut_extract_want_args_missing_string_invalid` | host UT | 缺失→`Ok(None)`；字符串→`Ok(Some(vec))`；无字符串值→`Err("dioxus.args want parameter must be a string")` |
| 返回类型漂移消除 | 编译检查（`cargo test -p dioxus-desktop --lib` + OHOS `cargo check`） | 编译 | OHOS 三个 launch 函数无显式 `-> ()`，返回 unit；非 OHOS `launch`/`launch_virtual_dom` 为 `-> !` |
| 隐藏失败返回错误 | `ut_ohos_initial_visibility_propagates_hide_error`、`ut_ohos_initial_visibility_keeps_visible_windows` | host UT | `(false, Err("denied"))` → `Err("could not hide OHOS sub-window at creation: denied")`；`(false, Ok(()))` → `Ok(false)`；`(true, Err("ignored"))` → `Ok(true)` |
| 根窗口错误文案 | `ut_root_window_error_message`（`app.rs::tests`） | host UT | `"failed to create the root window: boom"`；`handle_start_cause_init` OHOS 分支不 panic |
| 取消与失败解析 | `ut_pending_desktop_context_resolve_returns_err_when_canceled`、`ut_pending_desktop_context_resolve_returns_failed_with_message`、`ut_pending_window_error_display` | host UT | drop sender → `Canceled` / `"window creation was canceled"`；`send(Err("boom"))` → `Failed("boom")` / `"window creation failed: boom"` |
| 显式图标跳过加载与错误传播 | `ut_apply_default_window_icon_skips_explicit_icon`、`ut_apply_default_window_icon_propagates_error` | host UT | `has_explicit=true` 不调用 loader 返回 `Ok(())`；`false` + `Err("x")` 返回 `Err("x")` |
| 持久化与置顶真值表 | `ut_persist_window_state_enabled_matrix`、`ut_debug_always_on_top_matrix` | host UT | `persist(false,true)=true`、`(true,true)=false`、`(false,false)=false`；`debug_always_on_top(true,Some(true),true)=None`、`(false,None,true)=Some(true)`、`(false,Some(false),true)=Some(false)`、`(false,Some(true),false)=None` |
| 主窗口隐藏与标题拒绝 | `ut_operation_support_rejects_main_hide`、`ut_title_support_and_error_display` | host UT | UiAbility+Hide → `"the main UIAbility window has no window-level hide API"`；`title_support(false)` → `"window title is not displayed when decorations are disabled"` |
| 特性与子窗口配置拒绝 | `ut_feature_support_messages`、`ut_map_child_window_config_validation_order_and_messages`、`ut_window_op_error_display` | host UT | 三条特性文案固定；scale→name→size 顺序与消息；`MainWindowCloseRequiresAppEvent` Display 文案固定；透明 ARGB `0x00000000` |
| 错误消息与查询失败 | `ut_try_print_error_message`、`ut_query_eval_failure_message`、`ut_handle_eval_error_fails_pending_query`、`ut_new_query_fails_pending_query_on_eval_error` | host UT | `"Open print modal failed: x"`；`"Failed to evaluate query script: x"`；pending query receiver 收到 `Err("Failed to evaluate query script: boom")` |
| 窗口 ID 显式校验 | `ut_ohos_window_id_requires_assigned_id` | host UT | `Some(3)`→`Ok(3)`；`None`→`Err("OHOS window has no window id assigned")`；源码无 `with_window_id(...unwrap_or(0))` |
| 拖拽结果分类 | `ut_drag_outcome_fullscreen_is_noop`、`ut_drag_outcome_propagates_error_with_prefix` | host UT | 全屏 `Ok(())` 不调用闭包；错误 `"failed to drag window: denied"` |
| 文档与调用路径 | `grep -n "no-op" packages/desktop/src/desktop_context.rs` | 静态检查 | 无命中；`DesktopService` 文档描述 delete_cookie/focus_parent 返回显式 `Err`；`webview` 字段公开 |
| 所有目标可匹配 Shutdown | `ut_shutdown_variant_exists` | host UT | `UserWindowEvent::Shutdown` 在所有目标存在且可匹配；OHOS match 臂为空操作 |
| 空响应结构 | `ut_empty_file_dialog_response_is_ok_json` | host UT | 状态 200、`Content-Type: application/json`、body 等于 `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}` |
| 解析失败 | `ut_parse_file_dialog_request_missing_header_and_bad_json`、`ut_file_dialog_parse_failure_consumes_responder` | host UT | 缺 header/坏 JSON 返回 `Err`；`file_dialog_responder_sync` 错误分支先 `responder.respond(empty_file_dialog_response())` 再返回 `Err`（responder 无公开构造函数，测试覆盖 parse Err + 响应构建分支） |
| 窗口 ID 映射 | `ut_dialog_parent_window_id_maps_valid_and_invalid` | host UT | `Some(7)→7`、`Some(0)→0`、`None→0`、`Some(i64::MAX)→0` |
| 跳过坏条目保留好条目 | `ut_insert_entries_preserves_position_and_order`、`ut_append_ohos_file_entries_skips_unreadable_without_dropping_others` | host UT | 空/中间/末尾插入保持顺序；2 个不存在路径跳过并 warn，1 个临时文件保留 |
| 失败与取消可区分 | `ut_classify_file_dialog_result` | host UT | `Ok(vec![])`→`Canceled`；`Ok(vec!["/a"])`→`Selected(vec!["/a"])`；`Err("boom")`→`Failed("boom")`；协议对 `Failed` 记录 `"OHOS file dialog failed: ..."` error 日志 |
| 读取现有文件 | `ut_desktop_file_data_reads_existing_file_async`、`ut_desktop_file_data_read_bytes_missing_returns_err` | host UT | 临时文件字节一致；缺失文件返回 `Err` 不 panic |
| 线程 IO helper | `ut_spawn_blocking_io_returns_work_result`、`ut_spawn_blocking_io_preserves_error_value` | host UT | `block_on(spawn_blocking_io(|| 42)) == Ok(42)`；work 返回 `Err::<(), String>("x")` → `Ok(Err("x"))` |
| 缺失文件元数据 | `ut_file_size_or_zero_missing_file_returns_zero`、`ut_desktop_file_data_size_missing_returns_zero` | host UT | 缺失路径 `size() == 0` |
| 无文件级 allow | `grep -n "#!\[allow(unused)\]" packages/desktop/src/file_upload.rs` 与未使用 tokio 导入检查 | 静态检查 | 无命中；`tokio` 导入仅在 `cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))` 下出现 |
| 含 `..` 的路径被拒绝 | `ut_normalize_ohos_asset_path_rejects_parent_traversal`、`ut_normalize_ohos_asset_path_variants` | host UT | `"../secret"`、`"/assets/../secret"`、`"a/../b"`、`"..\\secret"`、`"%2e%2e/secret"`、`"/assets/%2E%2E/x"`、`"assets/../"` → `None`；`"a/b.txt"`、`"/assets/a/b.txt"` → `Some("a/b.txt")` |
| 依赖门控 | `Cargo.toml` 检查 + `cargo test -p dioxus-asset-resolver --features native` | 门控命令 | `openharmony-ability-plugin-resource` 为 `optional = true` 且在 `native` feature；host `cargo tree` 不出现该依赖；测试 exit 0 |
| 会话缓存目录解析 | `ut_resolve_ohos_session_cache_dir_prefers_env`、`ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true`、`ut_resolve_ohos_session_cache_dir_falls_back_to_sandbox_when_probe_false` | host UT | `Some("/tmp/custom")`→`/tmp/custom`（空白 env 忽略）；probe true → `/data/local/tmp/dx/`；probe false → `/data/storage/el2/base/files/dx/` |
| 资源覆盖目录与探测 | `ut_resolve_ohos_asset_override_dir_env_override`、`ut_probe_writable_dir_temp_dir` | host UT | `Some("/tmp/assets")`→`/tmp/assets`；`None`→`/data/storage/el2/base/files/dx/`；临时目录 probe true |
| 不同插件生成不同模块名 | `ohos_ffi_module_name_is_unique_per_plugin`、`ut_ffi_module_ident_uses_same_hash_as_metadata` | host UT | 不同插件/路径模块名不同且以 `__ffi_ohos_` 开头；同输入确定性；后缀 == metadata hash |
| OHOS 生成器仍仅限 OHOS 目标 | `ohos_ffi_macro_only_ohos_cfg`、`ohos_ffi_macro_no_host_code_tokens` | host UT | `cfg (target_env = "ohos")` 计数 == 2；含 `mod __ffi_ohos_`；无 host 平台 token |
| 平台掩码与变体一致 | `platform_flags_masks_match_platform_variants` | host UT | `all().0 == 0b000111`、`mobile().0 == 0b000011`、`supports(Android)` true、`supports(Macos)` false、`Platform::Ohos` 不存在 |
| anchor 偏移与错误映射 | `ut_anchor_offset_rejects_zero_and_regressed_anchor`、`ut_resolve_anchor_with_maps_lookup_error` | host UT | `(10,4)→Ok(6)`；`(0,0)`/`(1,2)`→`InvalidAnchor`；lookup `Err("missing")`→`AnchorLookup { symbol, reason: "missing" }` |
| 设计文档记录验证计划 | 静态检查 `design.md` §6 项 4 | 文档检查 | 含 5 步计划与 `待真机验证` 字样；无 PASS 伪造 |
| 通知字段校验 | `ut_notification_valid_full_payload_passes`、`ut_notification_default_slot_passes`、`ut_notification_rejects_more_than_three_actions`、`ut_notification_rejects_empty_action`、`ut_notification_rejects_oversized_image_and_avatar`、`ut_notification_rejects_unknown_slot`、`ut_notification_social_sets_slot` | host UT | 4 条文案与 plugin 一致；`slot = Some("default")` 通过；`with_social(true)` 后 `slot == Some("social")` |
| 启动期拆分 | `ut_deep_link_event_from_startup_splits_args`、`ut_deep_link_event_from_startup_missing_args`、`ut_want_parameter_conversion`、`ut_deep_link_event_is_send` | host UT | args 分离；事件 parameters 不含 `dioxus.args`；缺失 args → `Ok(None)`；`DeepLinkEvent: Send`；启动事件经 `proxy.send_event(OhosDeepLink)` 投递 |
| 能力查询 | `ut_autostart_does_not_support_programmatic_toggle` | host UT | 返回 `false` |
| 启发式正负例 | `read_permission_error_degrades_to_none`、`ut_201_requires_api13_context`、`ut_clipboard_new_api_error_mapping` | host UT | 既有 4 正例 true；`"authorization failed"`、`"native clipboard requires OpenHarmony API 18 (201)"`、`"authorization token missing"` false；API 13+201 true |
| 命令菜单校验 | `ut_validate_command_popup_accepts_valid_and_rejects_edges` | host UT | 合法 `Ok(())`；空 items/129 项/重复 id/空 text/负坐标/NaN/空白 restore 均返回 `MenuError::Plugin("Invalid command menu window, items or position")` |
| 应用菜单校验 | `ut_validate_menubar_popup_accepts_and_rejects` | host UT | 合法 `Ok(())`；空 window_id/NaN/空白 restore 返回 `MenuError::Plugin("Invalid application menu window, position or focus target")` |
| accelerator_display_only 传播 | `ut_accelerator_display_only_defaults_none_and_roundtrips`、`ut_menu_item_data_maps_check_and_accelerator`、`ut_menu_item_setters_update_fields`、`ut_check_item_setters_update_fields`、`ut_submenu_setters_update_fields` | host UT | 默认 `None`；`Some(true)`/`Some(false)` 保留并传播；setter 更新字段 |
| 点击类型映射 | `ut_tray_icon_event_from_click_type_known_and_unknown`、`ut_builtin_tray_click_action_ignores_unknown` | host UT | `"leftClick"`→LeftClick、`"rightClick"`→RightClick、`"middleClick"`→`Unknown("middleClick")`、`""`→`Unknown("")`；builtin 返回 None |
| Notify 行为等价 | `ut_server_location_notify_completes_when_notified_before_poll`、`ut_server_location_notify_wakes_multiple_waiters`、`ut_owned_notify_future_completes_after_notify` | host UT | 先 notify 后 poll 立即完成；多个 waiter 全唤醒；`owned_notify_future` 在 notify 后完成 |
| host 检查与测试 | `cargo check -p dioxus-desktop` + `cargo test -p dioxus-desktop --lib` + `cargo clippy -p dioxus-desktop --all-targets -- -D warnings` | 门控命令 | 非 OHOS 非测试不导出 OHOS 模块；host 测试通过；clippy 0 warning |
| 布局注释存在 | `grep -n "deps-tauri3" packages/desktop/Cargo.toml` | 静态检查 | OHOS 依赖块含 sibling 路径布局与本地限定注释 |

### 不可达/平台专属分支（覆盖率口径列明）

- OHOS plugin 调用与事件线程：`clipboard::imp` 新 API wrapper、`deep_link` plugin 调用、`autostart` plugin 调用、`menubar::ohos_platforms`/`trayicon::ohos_platforms`/`notification::imp`、`launch_ohos::setup_ohos_runtime` 插件注册调用、`webview` 的 tao/wry 构建、`protocol` OHOS 线程 spawn。
- `#[cfg(target_env = "ohos")]` 专属 `From<WantParameterEntry>` 转换、`file_upload` OHOS picker 调用、`clipboard` `api-18` revision 运行期 API 检查。
- 平台条件：`config.rs` 非 OHOS always-on-top 分支、`app.rs` 非 OHOS 事件处理器、`menubar`/`trayicon` 桌面分支、`DioxusMenuIcon`/`DioxusTray*` 占位类型断言（host test 编译桌面分支，无法在 host 断言 `()`）。
- `wry::RequestAsyncResponder` 无公开构造函数：解析失败消费 responder 的行为以 `parse_file_dialog_request` + `empty_file_dialog_response` 分支覆盖。
- 以上分支通过纯 helper/消息断言或编译检查覆盖，不计入 host 行覆盖率目标，但必须通过 clippy `-D warnings`。

### 测试基础设施

- 测试位于各 crate `src` 的 `#[cfg(test)] mod tests`（与现有风格一致，无新增测试文件）；host 测试不依赖设备。
- 新增模块 `ohos_boot.rs`、`deep_link_model.rs` 以 `#[cfg(any(target_env = "ohos", test))]` 编译，非 OHOS host 测试可直接 `use crate::ohos_boot::*`。
- 需要临时文件/目录的测试使用 `std::env::temp_dir()` + pid/线程标识唯一名，结束清理；不触碰 `signing/`。
- 覆盖率工具：`cargo llvm-cov`（与现有流程一致）；口径排除 `#[cfg(test)]` 模块与测试文件，仅统计新增/修改生产行。
- 并发约束：实现/验证阶段同一 agent 任何时刻只运行一条 cargo/dx 命令。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
