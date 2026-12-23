## Why

`ohos-adaptation-fixes-r5-master` 的 Phase 2 承接 `D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 中归属 `packages/desktop/**` 与 `packages/dioxus/**` 的全部当前缺陷（第一节、第二节条目、desktop 死代码清单项与 `packages/dioxus` 条目），基线 `ohos-baseline-p11`（`9ab671110`）。不修复会导致：

- `packages/desktop/src/app.rs:412-420` 根窗口 `try_new` 失败时已 `take()` `unmounted_dom`/`cfg` 后仅记录日志并 `return`，`webviews` 为空而事件循环继续空转，启动失败不可观察也不退出。
- `window_ops.rs` 的 `operation_support` 声明 `(UiAbility, Close)` 为 `Supported`，但 `perform` 执行时以 `MainWindowCloseRequiresAppEvent` 拒绝，声明与执行口径不一致；主窗口 id `Some(0)` 在 `app.rs`、`window_ops.rs`、`menu_model.rs` 三处硬编码。
- `launch_ohos.rs` 的 `launch*` 返回 unit，文档引用失效的 "design D12"，与 `launch.rs` 的 `-> !` 差异缺少与 NAPI ability 初始化契约对齐的说明。
- `menubar.rs::init_menu_bar` 的窗口 key 解析失败与线程 spawn 失败仅记录日志，无法向调用方传播；`webview.rs::try_new` 忽略其返回值。
- 深链 `UserWindowEvent::OhosDeepLink` 注释声称 "startup or runtime event"，但运行期 `onNewWant` 不会推送事件；`UserWindowEvent::Shutdown` 在 OHOS 零消费却全目标编译并在 `launch_ohos` 留空匹配臂。
- 文件对话框失败/取消不可区分：`Canceled`、`Failed` 与 `Err` 都返回空 `Vec` 并响应 HTTP 200 空列表，失败被吞；解析失败日志硬编码 "OHOS"；选择条目全部不可读时语义未明确；`file_upload.rs` 保留仅测试使用的 `get_file_event_async` 兼容包装。
- `HotKey::id()`/`Accelerator::hotkey_id()` 以字面量 `0` 作无效哨兵，`HotkeyTable` 与 `ShortcutRegistry::add_shortcut` 在未校验前就使用 id，非法快捷键可能以 id `0` 参与查表/注册；`parse_or_invalid` 的延迟校验语义与可见性缺少文档。
- `DesktopFileData::size`/`last_modified` 同步读取 metadata 缺少降级说明；`load_debug_env_file` 失败日志不带文件路径；`packages/dioxus/src/launch.rs` fullstack server URL 自行拼 env，未复用 `dioxus_cli_config::devserver_raw_addr()`；`packages/dioxus/Cargo.toml` 的 `desktop` feature 注释与实际 feature/目标依赖守卫漂移。

## What Changes

仅修改 `packages/desktop/**` 与 `packages/dioxus/**`（`packages/dioxus/Cargo.toml` 仅注释）；不修改 `packages/cli/**`、`packages/cli-config/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`notes/**`、`signing/**`。`packages/cli-config` 只读消费，不假设 p1 交接接口之外的签名变化。

### 修改的文件

- `packages/desktop/src/app.rs`（+ 同文件 `#[cfg(test)] mod tests`）
  - `App` 新增 `#[cfg(target_env = "ohos")] root_window_failed: bool`；新增纯决策 `RootWindowInitAction::{Create, Ignore, Exit}`、`next_root_window_init_action(has_dom, has_cfg, root_window_failed)`、`apply_root_window_failure(&mut ControlFlow, &str) -> String`（`cfg(any(target_env = "ohos", test))`）。
  - `handle_start_cause_init` OHOS 分支按决策函数取 `unmounted_dom`/`cfg`（不再 `.expect`）；`try_new` 失败设置 `root_window_failed = true`、`control_flow = ControlFlow::Exit`、记录 `"failed to create the root window: {err}"` 并返回，不插入 `webviews`；后续 `Init` 重入返回 `Exit`。非 OHOS 路径保持 `WebviewInstance::new` 与既有行为。
  - 主窗口关闭判定改用 `crate::window_ops::is_main_window_id(window.window_id())`；删除死 helper `persist_window_state_enabled` 及其 UT，`handle_loop_destroyed` 直接调用 `persist_window_state()`；`handle_loop_destroyed` 文档去掉已删除 helper 的链接。
- `packages/desktop/src/window_ops.rs`（+ 测试）
  - 新增 `pub(crate) const MAIN_WINDOW_ID: i64 = 0` 与 `pub(crate) fn is_main_window_id(window_id: Option<i64>) -> bool`。
  - `operation_support` 将 `(UiAbility, Close)` 改为 `Unsupported("closing the main UIAbility window must go through the app close event path")`，保留 `(UiAbility, Hide)` 理由，其余 12 个组合 `Supported`。
  - `perform` 在 `operation_support` 拒绝后直接返回 `WindowOpError::Unsupported { op, kind, reason }`；`Close` 臂仅剩子窗口，直接 `window.close()`；删除 `WindowOpError::MainWindowCloseRequiresAppEvent` 及其 Display 文案与测试引用。
  - 删除 `window_ops.rs` 中 4 处无依据的 `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]`（模块本身仅 `cfg(any(target_env = "ohos", test))` 编译）。
- `packages/desktop/src/menu_model.rs`（+ 测试）
  - `window_key` 用 `Some(MAIN_WINDOW_ID)` 替代字面量 `Some(0)`；其余映射与错误不变。
- `packages/desktop/src/launch_ohos.rs`
  - 删除失效的 "see design D12" 引用；文档说明 NAPI `#[ability]` 初始化同步调用 ability 函数后创建生命周期句柄，因此 `launch*` 在注册 tao 回调后返回 unit，不伪造 `-> !`。
  - `load_debug_env_file` 使用 `ohos_boot::read_env_file` / `parse_env_file_error`：NotFound 静默；读取/解析失败 warn 含路径与原因（不记录值）；session 目录不可用记录 debug 日志；未配置 session 目录时同样跳过。
  - 移除 `UserWindowEvent::Shutdown => {}` 匹配臂；`UserWindowEvent::OhosDeepLink(_) => {}` 添加注释说明事件已由 `app.tick`/`apply_event` 交付给 `use_deep_link_event_handler`，该臂仅为穷尽匹配。
- `packages/desktop/src/ipc.rs`
  - `OhosDeepLink` 文档改为仅启动期事件（`capture_startup_event` 在根窗口创建前捕获一次；运行期 `onNewWant` 更新只能通过 `deep_link::latest_uri()` 轮询，仓外 `plugin-deep-link` 无推送订阅 API）。
  - `Shutdown` 变体加 `#[cfg(not(target_env = "ohos"))]` 并更新文档；`ut_shutdown_variant_exists` 加 `#[cfg(not(target_env = "ohos"))]`。
- `packages/desktop/src/deep_link.rs`
  - 模块文档说明启动期一次性状态（`STARTUP_DEEP_LINK`/`take_pending_event`）、`initial_uri`/`latest_uri` 语义，以及运行期无推送订阅的平台/上游限制。
- `packages/desktop/src/menubar.rs`
  - `pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>`；移除该函数上的 `#[allow(unused)]` 与桌面内部 `desktop_platforms::init_menu_bar` 的无依据 `#[allow(unused)]`。
  - OHOS `init_menu_bar`：`window_key_for` 失败返回 `Err(ohos_boot::menu_bar_window_error(err))`；线程 spawn 失败返回 `Err(ohos_boot::menu_bar_spawn_error(err))`；异步 `set_menubar_key` 失败保持 `tracing::error!("failed to set the OHOS menu bar: {err}")` 并在函数文档中说明非阻塞初始化无法传播异步失败。
  - 桌面 `desktop_platforms::init_menu_bar` 返回 `Result<(), String>`：Windows `init_for_hwnd(...).map_err(|err| format!("failed to initialize the Windows menu bar: {err}"))?`；macOS 返回 `Ok(())`；Linux `init_for_gtk_window(...).map_err(|err| format!("failed to initialize the GTK menu bar: {err}"))?`（消除 `.unwrap()` panic）；iOS/Android 用 `let _ = (menu, window); Ok(())`。
- `packages/desktop/src/webview.rs`
  - `try_new` 中 `crate::menubar::init_menu_bar(menu, &window).map_err(|err| format!("failed to initialize the menu bar: {err}"))?`，使菜单栏失败沿窗口创建错误传播（OHOS 根窗口失败进入退出路径；非 OHOS 根窗口 `new` 保持 fail-fast panic，子窗口向上传播）。
- `packages/desktop/src/ohos_boot.rs`（+ 测试）
  - 新增 `menu_bar_window_error(err)`、`menu_bar_spawn_error(err)`、`read_env_file(path) -> Result<Option<String>, String>`、`parse_env_file_error(path, err)`；文案见 design D4/D12。
- `packages/desktop/src/document.rs`
  - 核对 `set_title` 文档与实现：OHOS 走 `window_ops::set_title`，无装饰窗口被 `title_support` 拒绝并以 warn `"failed to set window title: {error}"` 记录，不 panic、不静默；保持 warn 语义（平台限制，不硬造标题显示）。
- `packages/desktop/src/trayicon.rs`
  - `init_tray_icon` 移除 `#[allow(unused)]`（OHOS 分支显式消费参数并返回 `()`），占位类型 `DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` 与 `menubar.rs::DioxusMenuIcon = ()` 文档统一说明占位用途与真实能力入口。
- `packages/desktop/src/file_upload.rs`（+ 测试）
  - 删除 OHOS `get_file_event_async` 兼容包装及其 `#[cfg_attr(not(test), allow(dead_code))]`；`spawn_blocking_io` 用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 取代 `allow(dead_code)`。
  - 新增 `map_ohos_file_selection(&[String]) -> Result<Vec<PathBuf>, String>`（`cfg(any(target_env = "ohos", test))`）：空输入 `Ok(vec![])`；部分不可映射 URI 记 warn 并跳过；非空且全部不可映射返回 `Err("OHOS file dialog failed: no selected file URI could be mapped to a path")`；`try_get_file_event_async` 改用该函数。
  - `DesktopFileData::size`/`last_modified` 文档明确同步 trait 方法在调用线程读 metadata 的显式降级（失败返回 `0`，size 记录 warn）；补齐现有文件 metadata 与缺失文件 `last_modified` 边界 UT。
- `packages/desktop/src/protocol.rs`（+ 测试）
  - 新增 `file_dialog_error_response(message: &str) -> Response<Vec<u8>>`：HTTP 500、`Content-Type: application/json`、body 为含 `event`/`target`/`bubbles`/`target_name`/`values: []`/`error` 字段的 JSON。
  - 解析失败日志改为跨平台文案 `"failed to parse the file dialog request: {err:?}"` 并响应错误响应（不再硬编码 OHOS，不再把解析失败伪装为取消）。
  - OHOS worker 按 `FileDialogOutcome` 分支：`Selected` → 正常 200 响应；`Canceled` → debug 日志 + 200 空列表；`Failed(err)` → error 日志 + 500 错误响应；线程 spawn 失败 → error 日志 + 500 错误响应。
  - `append_ohos_file_entries` 返回 `Result<(), String>`：空列表 `Ok(())`；部分不可读跳过并 warn 后 `Ok(())`；非空且全部不可读返回 `Err("failed to read any OHOS file selection entry: {first_error}")`；`respond_to_file_dialog` 在该错误、序列化失败或响应构建失败时先响应错误响应再返回 `Err`，保证 responder 总被消费。
- `packages/desktop/src/shortcut.rs`、`packages/desktop/src/accelerator.rs`（+ 测试）
  - `accelerator.rs` 新增 `pub const INVALID_HOTKEY_ID: u32 = 0`；`hotkey_id()` 使用 `.unwrap_or(INVALID_HOTKEY_ID)`。
  - `HotKey::try_id() -> Option<u32>`（仅 `validate()` 通过且 key 有键码时返回 `Some`）；`id()` 为 `try_id().unwrap_or(INVALID_HOTKEY_ID)`；`parse_or_invalid` 收窄为 `pub(crate)` 并文档说明延迟校验。
  - 新增 `validated_shortcut_id(&HotKey) -> Result<u32, HotkeyError>` 与 `unregister_all_hotkeys(&mut HotkeyTable<B>, &[HotKey]) -> Result<(), HotkeyError>`；`HotkeyTable::register`/`unregister_hotkey`、`GlobalHotKeyManager::unregister_all`、`ShortcutRegistry::add_shortcut`（OHOS 分支）先校验再取 id，非法快捷键不再以 id `0` 查表/注册；`unregister_all` 继续处理后续条目并返回输入顺序的首个错误。
- `packages/desktop/src/clipboard.rs`（+ 测试）
  - 保持 `read_error_degrades` 语义与文档，补边界 UT（空串、`2010`、`API 130 (201)`、`API 13` 无 `201`、大小写与 `authorization` 无剪贴板上下文等）。
- `packages/desktop/src/config.rs`
  - `debug_always_on_top` 改为 `#[cfg(not(target_env = "ohos"))]` 并删除 `#[cfg_attr(not(test), allow(dead_code))]`（仅非 OHOS 调用；host 测试仍编译）；文档与调用点一致。
- `packages/desktop/src/{desktop_context.rs,autostart.rs,query.rs}`
  - 仅注释/文档核对（平台限制项记录并保持，见 design 平台限制表），不改行为。
- `packages/dioxus/src/launch.rs`
  - 新增 `server_url_from_devserver(Option<SocketAddr>) -> String`、`server_url_from_env(Option<&str>, Option<&str>) -> String`、`resolve_devserver_url() -> String`（`#[cfg(any(feature = "fullstack", test))]`）；启用 `cli-config` feature 时使用 `dioxus_cli_config::devserver_raw_addr()`，否则保留 env 回退；fullstack 块使用 `resolve_devserver_url().leak()`。
  - `launch` 文档补充 OHOS 返回 unit 的回调返回模型；新增 `#[cfg(test)] mod tests` 覆盖地址与 env 组合。
- `packages/dioxus/Cargo.toml`
  - 仅修正 `desktop`/`mobile` feature 与目标依赖注释：`desktop` 仅非 OHOS 桌面使用且无 cfg 守卫；OHOS 应用使用 `mobile`；根默认 feature 含 `desktop`；dx 构建传 `--no-default-features` 并注入 `mobile`；目标依赖拆分避免移动/OHOS 目标引入 `tokio_runtime`。

### Capabilities

- `ohos-window-lifecycle`（修改）：根窗口失败退出与可测决策矩阵、主窗口持久化/置顶/标题口径、`operation_support`/`perform` 对齐与主窗口 id 收敛。
- `ohos-desktop-service`（修改）：移除全目标 `Shutdown` 变体要求，改为仅非 OHOS 编译。
- `ohos-desktop-hygiene`（修改）：p2 死代码/测试专用包装/无依据 `allow`/占位类型文档清理。
- `ohos-file-dialog-protocol`（修改）：解析失败与失败路径的错误响应、失败/取消区分、不可读条目部分跳过与全部失败报错。
- `ohos-file-upload`（修改）：metadata 同步降级文档与测试、模块卫生；新增 OHOS 选择 URI 映射区分取消/失败。
- `ohos-global-shortcut`（修改）：新增无效快捷键 id 哨兵与校验先于 id 查找的约束。
- `ohos-system-integration`（修改）：深链仅启动期事件推送与运行期限制；剪贴板启发式边界。
- `ohos-launch-bootstrap`（修改）：`.env` 失败可观测、`launch` 返回类型与 NAPI 契约文档；新增 `init_menu_bar` Result 传播。
- `ohos-dioxus-facade`（新增）：fullstack server URL 复用 `devserver_raw_addr()`、`packages/dioxus/Cargo.toml` 注释一致。

### Impact

- 调用方：`webview.rs::try_new` 传播菜单栏初始化错误；`dioxus-desktop` OHOS 启动路径根窗口失败会设置 `ControlFlow::Exit` 并停止；非 OHOS 启动/关闭路径不变。
- 公共 API：`menubar::init_menu_bar` 返回类型由 `()` 改为 `Result<(), String>`；`window_ops::WindowOpError::MainWindowCloseRequiresAppEvent` 移除（OHOS 专用模块）；`UserWindowEvent::Shutdown` 在 OHOS 目标不再编译；`HotKey::try_id` 新增；`INVALID_HOTKEY_ID` 为私有 `accelerator` 模块内常量，不扩大外部公共 API。
- 只读消费：`packages/cli-config` 的 `session_cache_dir()`、`devserver_raw_addr()` 签名与语义按 p1 交接接口使用，不修改该 crate。
- 平台限制项（`WindowHides` warn、持久化禁用、debug 置顶跳过、`feature_support` Unsupported、`Released` 不合成、自启动仅设置页、`try_drag`/`delete_cookie`/`focus_parent` 显式 Err、深链运行期无推送）保持并在 design 中记录，p3 汇总写入 `notes/manual-tests-ohos.md`；p2 不修改 notes/README。
