# Design: ohos-adaptation-fixes-r5-p2

## Context

Phase 2 修复 `packages/desktop/**` 与 `packages/dioxus/**` 在 `ohos-adaptation-gap-audit.md` 中记录的缺陷与卫生问题，基线 `ohos-baseline-p11`（`9ab671110`）。当前状态：

- `app.rs::handle_start_cause_init` 在 OHOS 上用 `WebviewInstance::try_new` 创建根窗口，失败时 `take()` 了 `unmounted_dom`/`cfg` 后仅 `tracing::error!` + `return`，`webviews` 为空，事件循环继续处理事件并空转。
- `window_ops::operation_support` 只拒绝 `(UiAbility, Hide)`；`perform` 在 `Close` 臂里用 `window.window_id() == Some(0)` 二次拒绝并返回 `WindowOpError::MainWindowCloseRequiresAppEvent`；主窗口 id `0` 在 `app.rs:349`、`window_ops.rs:366`、`menu_model.rs:790` 三处硬编码。
- OHOS 启动链路：`#[ability]` 生成的 NAPI `init` 同步调用用户 ability 函数，随后调用 `create_lifecycle_handle`（`deps-tauri3/openharmony-ability/crates/derive/src/lib.rs:198-199`）；脚手架/示例/`LaunchBuilder` 都依赖 `launch` 返回。tao OHOS `EventLoop::run` 注册回调后立即返回。因此 `launch_ohos.rs` 的 `launch*` 返回 unit；但文档引用已不存在的 "design D12"，缺少与 NAPI 契约的说明。
- `menubar::init_menu_bar` 返回 `()`；OHOS 的窗口 key 失败、线程 spawn 失败只记日志；`webview.rs::try_new` 调用后忽略结果；Linux GTK 初始化 `.unwrap()` panic。
- `ipc.rs::OhosDeepLink` 文档声称 "startup or runtime event"，但 `capture_startup_event` 只在启动时捕获一次，运行期 `onNewWant` 没有推送路径；`UserWindowEvent::Shutdown` 全目标编译，OHOS 在 `launch_ohos` 留空臂且无任何发送方。
- 文件对话框：`try_get_file_event_async` 返回 `Result`，`classify_file_dialog_result` 能分 `Selected/Canceled/Failed`，但协议层对 `Failed`/`Err` 与 `Canceled` 都响应 200 空列表；解析失败日志硬编码 "OHOS"；`append_ohos_file_entries` 全部不可读时静默返回空列表；`file_upload.rs` 保留仅测试使用的 OHOS `get_file_event_async` 包装。
- `HotKey::id()` 与 `Accelerator::hotkey_id()` 以字面量 `0` 作无效哨兵；`HotkeyTable::register`/`unregister_hotkey`、`ShortcutRegistry::add_shortcut` 在校验前用 id 查表/插入；`parse_or_invalid` 公开且缺少延迟校验说明。
- `DesktopFileData::size`/`last_modified` 同步读 metadata 无降级文档；`load_debug_env_file` 失败日志无路径；`packages/dioxus/src/launch.rs` fullstack URL 自行读 env 未复用 `dioxus_cli_config::devserver_raw_addr()`；`packages/dioxus/Cargo.toml` 的 `desktop` feature 注释漂移。

## Goals / Non-Goals

### Goals

1. 根窗口创建失败不再空转：失败可观察、事件循环退出、不遗留空 `webviews`，纯决策逻辑可 host 测试。
2. `operation_support`/`perform` 对 `(UiAbility, Close)` 口径一致；主窗口 id 收敛为常量/helper。
3. 明确 `launch` 返回类型决策：保留 OHOS 回调返回模型，文档与 NAPI 契约一致；不伪造 `-> !`。
4. `init_menu_bar` 返回 `Result<(), String>` 并在窗口创建链路传播失败；Linux GTK 不再 `.unwrap()`。
5. 文件对话框失败/取消可区分：失败返回 HTTP 500 JSON 错误响应（仍含 `values: []` 兼容 JS），取消保持 200 空列表；解析失败日志跨平台化；不可读条目部分跳过、全部失败报错；删除测试专用包装。
6. 深链仅启动期事件推送与运行期限制注释准确；`UserWindowEvent::Shutdown` 仅非 OHOS 编译。
7. 快捷键无效 id 哨兵常量化、校验先于 id 查找、非法快捷键不以 id 0 注册/查表。
8. `DesktopFileData` metadata 同步降级文档与测试；`.env` 读取/解析失败带路径；剪贴板启发式按独立 token 收紧并有边界测试；`packages/dioxus` fullstack URL 复用 `devserver_raw_addr()`；Cargo.toml 仅注释修正。
9. 死代码、测试专用包装、无依据 `allow(dead_code)`/`allow(unused)`、占位类型文档、平台限制注释全部核对；每条修复配反例/边界测试与对抗性审查检查点。

### Non-Goals

- 不修改 `packages/cli/**`、`packages/cli-config/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`notes/**`、`signing/**`。
- 不修改 `packages/cli-config` 任何代码；只读消费 `session_cache_dir()`、`ohos_session_cache_dir()`、`ohos_asset_override_dir()`、`devserver_raw_addr()`。
- 不修改 `notes/manual-tests-ohos.md` 等 notes 文档（p3 汇总）。
- 不修改 `file_dialog.rs`（只读复用其 `file_uri_to_path`/`show`/`accept_to_filters`/`FileDialogOptions`/`FileDialogType`；已含 URI 解析 UT）。
- 不硬造平台不支持的能力：`WindowHides`、窗口状态持久化、debug 置顶、`AlwaysOnBottom`/`SetCursorPosition`/`StatePersistence`、快捷键 `Released` 合成、自启动程序化开关、`try_drag`、`delete_cookie`/`focus_parent`、深链运行期推送保持记录并注释准确。
- 不改变非 OHOS 桌面/移动行为（除 Linux GTK 菜单初始化 `.unwrap()` 改为错误传播、菜单栏错误传播）。
- 不新增 crate 依赖，不引入 tokio 到 OHOS 路径。

## Decisions

### D1 根窗口失败可测抽象与退出路径（`app.rs`）

**状态**：`App` 新增 `#[cfg(target_env = "ohos")] pub(crate) root_window_failed: bool`（初始 `false`）。

**可测抽象**（`#[cfg(any(target_env = "ohos", test))]`）：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RootWindowInitAction { Create, Ignore, Exit }

pub(crate) fn next_root_window_init_action(
    has_dom: bool,
    has_cfg: bool,
    root_window_failed: bool,
) -> RootWindowInitAction {
    if root_window_failed { RootWindowInitAction::Exit }
    else if has_dom && has_cfg { RootWindowInitAction::Create }
    else { RootWindowInitAction::Ignore }
}

pub(crate) fn apply_root_window_failure(control_flow: &mut ControlFlow, err: &str) -> String {
    *control_flow = ControlFlow::Exit;
    root_window_error_message(err)
}
```

`root_window_error_message(err)` 保持 `"failed to create the root window: {err}"`。

**`handle_start_cause_init` 接线（先决策、后读 cfg）**：
- 开头改为 `let virtual_dom = self.unmounted_dom.take(); let cfg = self.cfg.take();`（OHOS 分支不得 `expect`；非 OHOS 分支在后续 `let (Some(virtual_dom), Some(cfg)) = (virtual_dom, cfg) else { panic!(...) }` 保持原 panic 信息，行为不变）。
- OHOS 分支：**先** `match next_root_window_init_action(virtual_dom.is_some(), cfg.is_some(), self.root_window_failed)`：
  - `Ignore` → `return;`（不访问 cfg）
  - `Exit` → `self.control_flow = ControlFlow::Exit; return;`（不访问 cfg；二次 `Init` 时 `cfg` 为 `None` 也不会 panic）
  - `Create` → `let (Some(virtual_dom), Some(mut cfg)) = (virtual_dom, cfg) else { return; };`，**仅在此绑定之后**执行原有 cfg 读取与预处理：`self.is_visible_before_start = cfg.window.window.visible;`、`#[cfg(any(not(target_os = "linux"), target_env = "ohos"))] { cfg.window = cfg.window.with_visible(false); }`、`let explicit_window_size = cfg.window.window.inner_size;`、`let explicit_window_position = cfg.window.window.position;`，随后 `WebviewInstance::try_new(cfg, virtual_dom, self.shared.clone(), true)`。
- 非 OHOS 分支：保留 `WebviewInstance::new` 与上述 cfg 读取（顺序与现状一致），`unwrap_or_else(panic)` 保持 fail-fast。
- `try_new` 失败：`self.root_window_failed = true; let message = apply_root_window_failure(&mut self.control_flow, &err); tracing::error!("{message}"); return;`，不执行 `webviews.insert`、不触发深链事件。
- `tick()` 每个事件开头重置 `control_flow = Wait`；OHOS 事件循环回调末尾 `*control_flow = app.control_flow`，因此 Init 失败设置的 `Exit` 在同一次回调交给 tao（tao 执行退出/`LoopDestroyed`/`app.terminate`）。若 `Init` 再次到达，`root_window_failed` 使决策仍为 `Exit` 且不触碰 cfg。

**期望值来源**：决策矩阵由需求约束逐值枚举；错误文案来自现有 `root_window_error_message`；退出传播来自 `launch_ohos.rs` 事件循环末尾 `*control_flow = app.control_flow` 与 tao OHOS `EventLoop::run` 行为。

### D2 `operation_support`/`perform` 对齐与主窗口 id 收敛（`window_ops.rs`/`app.rs`/`menu_model.rs`）

- 新增 `pub(crate) const MAIN_WINDOW_ID: i64 = 0;` 与 `pub(crate) fn is_main_window_id(window_id: Option<i64>) -> bool { window_id == Some(MAIN_WINDOW_ID) }`（`window_ops` 模块本身仅 `cfg(any(target_env = "ohos", test))` 编译）。
- `operation_support`：
  - `(WindowKind::UiAbility, WindowOp::Hide)` → `Unsupported("the main UIAbility window has no window-level hide API")`
  - `(WindowKind::UiAbility, WindowOp::Close)` → `Unsupported("closing the main UIAbility window must go through the app close event path")`
  - 其余 12 个 `(WindowKind, WindowOp)` 组合 → `Supported`。
- `perform`：先 `if let WindowOpSupport::Unsupported(reason) = operation_support(kind, op) { return Err(WindowOpError::Unsupported { op, kind, reason }); }`，随后 `match op` 的 `Close => window.close()`；删除 `WindowOpError::MainWindowCloseRequiresAppEvent` 变体及其 Display 分支；`Display` 保持 `"unsupported window operation {op:?} on {kind:?}: {reason}"`。
- `app.rs::handle_close_requested` 使用 `crate::window_ops::is_main_window_id(window.desktop_context.window.window_id())`。
- `menu_model::window_key` 使用 `Some(MAIN_WINDOW_ID) => Ok("main".to_string())`；其余 `Some(id) if id > 0` / `_ => Err(WindowUnavailable)` 不变。
- 删除 `window_ops.rs` 4 处 `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]`（`argb_to_rgba`、`ohos_child_background_rgba`、`map_child_window_config` 被 OHOS 生产或 host 测试使用）。

### D3 `launch` 返回类型决策：保留 OHOS 回调返回模型（不改为 `-> !`）

**决策**：`launch_ohos.rs` 的 `launch_virtual_dom_blocking`/`launch_virtual_dom`/`launch` 继续返回 unit（不显式写 `-> ()`），不改为 `-> !`。非 OHOS `launch.rs` 保持 `-> !`。

**依据**：
1. `deps-tauri3/openharmony-ability/crates/derive/src/lib.rs:198-199` 生成的 NAPI `init` 同步调用 `#fn_name((*APP).clone())` 后立即 `create_lifecycle_handle(env, (*APP).clone())?`；若 ability 函数调用的 `launch` 不返回，`create_lifecycle_handle` 永不执行，Ability 生命周期无法建立。
2. 脚手架 ability 函数（`LaunchBuilder::new().with_cfg(config).launch(main_app::App);`）、`examples/hello-ohos`、`example-ohos-runner`、`dioxus::launch`、`LaunchBuilder::launch` 均在调用后返回或继续执行；`-> !` 会造成 unreachable 后的类型/控制流连锁修改且与运行时契约矛盾。
3. tao OHOS `EventLoop::run` 注册回调后立即返回；OHOS 事件循环由 NAPI 回调驱动。
4. 既有 canonical spec `ohos-launch-bootstrap`「OHOS 启动入口采用回调返回模型」允许返回类型与桌面不同，要求文档显式说明；「launch 返回类型与非 OHOS 对齐」只要求无显式 `-> ()` 且保留立即返回文档。

**文档修正**：
- `launch_ohos.rs` 删除 "see design D12"；三个入口文档说明：注册 tao 回调后返回，NAPI `init` 随后创建生命周期句柄；不得阻塞或伪造永不返回。
- `packages/dioxus/src/launch.rs::launch` 文档补充 OHOS 回调返回模型说明。

**调用方/宏核对结论**（只读检查）：上述调用方均依赖返回；无需签名改动。此决策与 roadmap Success Criteria 2 字面"与 `launch.rs` 对齐"及关键风险"`launch` 返回 `-> !`"存在偏差，记录为 concern，并建议 PM 将 Success Criteria 2 措辞更新为"符合 canonical 回调返回模型（不伪造 `-> !`）"；本轮不修改 roadmap（由 PM 决定）。

### D4 `init_menu_bar` 返回 `Result` 与启动链路传播

- 签名：`pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>`。
- 分发：
  - 桌面（非 iOS/Android/OHOS）：`desktop_platforms::init_menu_bar(menu, window)` 返回 `Result<(), String>`。
  - OHOS：`ohos_platforms::init_menu_bar(menu, window)` 返回 `Result<(), String>`。
  - iOS/Android：`let _ = (menu, window); Ok(())`（`DioxusMenu = ()`）。
- 桌面实现：
  - Windows：`menu.init_for_hwnd(window.hwnd()).map_err(|err| format!("failed to initialize the Windows menu bar: {err}"))?; Ok(())`。
  - macOS：`menu.init_for_nsapp(); Ok(())`。
  - Linux：`menu.init_for_gtk_window(window.gtk_window(), window.default_vbox()).map_err(|err| format!("failed to initialize the GTK menu bar: {err}"))?; Ok(())`（消除 `.unwrap()` panic）。
- OHOS 实现：
  - `window_key_for(window)` 失败 → `Err(crate::ohos_boot::menu_bar_window_error(err))`。
  - 线程 spawn 失败 → `Err(crate::ohos_boot::menu_bar_spawn_error(err))`。
  - 成功 → 线程内 `block_on(set_menubar_key(...))` 失败仍 `tracing::error!("failed to set the OHOS menu bar: {err}")`；函数文档说明非阻塞初始化无法把异步失败传播给调用方（平台/线程模型限制）。
- `ohos_boot` 新增：
  - `menu_bar_window_error(err: impl Display) -> String` = `format!("failed to initialize the OHOS menu bar: {err}")`
  - `menu_bar_spawn_error(err: impl Display) -> String` = `format!("failed to spawn the OHOS menu init thread: {err}")`
- `webview.rs::try_new`：`crate::menubar::init_menu_bar(menu, &window).map_err(|err| format!("failed to initialize the menu bar: {err}"))?;`。OHOS 根窗口失败进入 D1 退出路径；非 OHOS 根窗口 `new` 的 `unwrap_or_else(panic)` 保持 fail-fast 契约（panic 信息含原因）；子窗口创建向上传播错误。
- 移除 `init_menu_bar`、`desktop_platforms::init_menu_bar`、`default_menu_bar` 上的 `#[allow(unused)]`：`init_menu_bar` 由 `webview.rs` 调用，`default_menu_bar` 由 `config.rs::From<MenuBuilderState>`（`Unset` 分支）调用，均为实际生产使用。

### D5 未装饰窗口标题口径（`document.rs`）

- 行为保持：OHOS `set_title` 走 `window_ops::set_title`，`title_support(false)` 返回 `Unsupported("window title is not displayed when decorations are disabled")`，`document.rs` 记录 warn `"failed to set window title: {error}"`，不 panic、不静默。
- 注释核对：`set_title` 文档明确"无装饰窗口被 `title_support` 拒绝并记录 warn，属于平台限制（不显示标题），调用方无需处理返回值"。
- 测试：`title_support` 正反例已有；新增源码断言确认 warn 文案与文档描述一致。

### D6 深链仅启动期推送与运行期限制（`ipc.rs`/`deep_link.rs`/`launch_ohos.rs`）

- `ipc.rs::OhosDeepLink` 文档：`"An OHOS deep-link startup event, delivered once from the startup want before the root window exists."` 并说明运行期 `onNewWant` 更新只能通过 `deep_link::latest_uri()` 轮询，仓外 `plugin-deep-link` 无运行期推送订阅 API。
- `deep_link.rs` 模块文档补充：`initial_uri` 冷启动 URI；`latest_uri` 最近一次 want URI（含运行期 onNewWant，可轮询）；`take_initial_uri`/`take_want_parameters` 一次性消费；`capture_startup_event`/`take_pending_event` 仅在启动期捕获；运行期事件推送不可用（上游限制）。
- `launch_ohos.rs::UserWindowEvent::OhosDeepLink(_) => {}` 注释：事件已由 `app.tick` 的 `apply_event` 分发给 `use_deep_link_event_handler`；此臂仅为穷尽匹配，不重复派发。
- 不新增运行期推送功能（不硬造上游不存在的能力）。

### D7 `UserWindowEvent::Shutdown` 处置：仅非 OHOS 编译（`ipc.rs`/`launch_ohos.rs`）

- `ipc.rs`：`#[cfg(not(target_env = "ohos"))] Shutdown,`，文档改为仅在非 OHOS 目标编译、OHOS 无发送方（无 signal-hook）。
- `launch_ohos.rs`：删除 `UserWindowEvent::Shutdown => {}` 匹配臂。
- 非 OHOS：`ipc.rs` 变体、`launch.rs` 匹配臂、Unix signal handler 发送路径保持不变。
- 测试：`ut_shutdown_variant_exists` 加 `#[cfg(not(target_env = "ohos"))]`；新增源码断言；OHOS 目标 `host-check.ps1` 编译验证。
- 与 `ohos-desktop-event-wiring`「Shutdown 事件仅在非 OHOS 编译」一致；与 `ohos-desktop-service` 旧要求矛盾，通过 delta REMOVED + ADDED 解决。

### D8 文件对话框失败/取消区分与错误响应（`file_upload.rs`/`protocol.rs`）

**分类与映射（`file_upload.rs`）**：
- `classify_file_dialog_result` 保持 `Ok([]) -> Canceled`、`Ok(paths) -> Selected`、`Err(msg) -> Failed(msg)`。
- 新增 `map_ohos_file_selection(uris: &[String]) -> Result<Vec<PathBuf>, String>`（`cfg(any(target_env = "ohos", test))`）：
  - `uris.is_empty()` → `Ok(vec![])`（取消）。
  - 遍历 `file_uri_to_path`；失败记 `tracing::warn!("dropping OHOS file selection '{uri}': {error}")` 并跳过。
  - 若原始 `uris` 非空且映射结果为空 → `Err("OHOS file dialog failed: no selected file URI could be mapped to a path")`。
  - 否则 `Ok(paths)`（保持选择顺序）。
- `try_get_file_event_async`：选项校验失败 `Err("invalid OHOS file dialog options: {error}")`；`show` 失败 `Err("OHOS file dialog failed: {error}")`；成功 `map_ohos_file_selection(&selection.files)`。
- 删除 OHOS `get_file_event_async` 兼容包装及其 `allow(dead_code)`。
- `spawn_blocking_io` 用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 取代 `#[cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]`。

**协议响应（`protocol.rs`）**：
- `empty_file_dialog_response()` 保留为 `#[cfg(test)]` 测试 helper，固化 200 与精确 body `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}`；OHOS 取消路径经 `respond_to_file_dialog(file_dialog, Vec::new(), responder)` 序列化同一请求对象，不新增所选文件条目（保留其余表单条目，通常 `values` 为空列表）。
- 新增 `file_dialog_error_response(message: &str) -> Response<Vec<u8>>`：
  - 状态 `500 INTERNAL_SERVER_ERROR`，`Content-Type: application/json`。
  - body 为 JSON 对象：`event: ""`、`target: 0`、`bubbles: false`、`target_name: ""`、`values: []`、`error: message`（`serde_json` 转义；`values: []` 保证前端 `resp.values` 不触发 TypeError；不 panic，序列化失败回退固定 JSON）。
- 解析失败：`let message = format!("failed to parse the file dialog request: {err:?}"); tracing::error!("{message}"); responder.respond(file_dialog_error_response(&message)); return Err(err);`（移除 "OHOS" 硬编码；仍消费 responder）。
- OHOS worker：
  - `let outcome = classify_file_dialog_result(futures::executor::block_on(file_dialog.try_get_file_event_async(parent_window_id)));`
  - `Selected(paths)` → `respond_to_file_dialog(file_dialog, paths, responder)`，失败记 warn。
  - `Canceled` → `tracing::debug!("OHOS file dialog canceled");` + `respond_to_file_dialog(file_dialog, Vec::new(), responder)`（200 空列表）。
  - `Failed(err)` → `tracing::error!("{err}"); responder.respond(file_dialog_error_response(&err));`（500 错误响应，不写取消日志）。
- spawn 失败：`tracing::error!("failed to spawn the OHOS file dialog thread: {err}");` + `responder.respond(file_dialog_error_response(&format!("failed to spawn the OHOS file dialog thread: {err}")))`（若 responder 仍可取）。
- `respond_to_file_dialog`：
  - `append_ohos_file_entries` 返回 `Err(err)` → `responder.respond(file_dialog_error_response(&err)); return Err(...)`。
  - JSON 序列化或响应构建失败 → 先 `responder.respond(file_dialog_error_response(&message))` 再返回 `Err`。
  - 非 OHOS 路径行为保持（除错误响应兜底：`serialized_file_entry` 失败时先返回 500 错误响应再返回 `Err`，避免 responder 未消费）。
- 非 OHOS tokio/sync 分支不变。

### D9 不可读条目语义（`protocol.rs::append_ohos_file_entries`）

- 返回 `Result<(), String>`：
  - 空 `file_list` → `Ok(())`（不改 `values`）。
  - 逐条 `serialized_file_entry`；失败记 `tracing::warn!("skipping an OHOS file selection entry: {err:?}")` 并记录首个错误；成功条目保留顺序。
  - 有成功条目 → `insert_entries_at(values, position_of_entry, entries)` 并 `Ok(())`。
  - 非空且全部失败 → `Err(format!("failed to read any OHOS file selection entry: {first_error}"))`，不修改 `values`。
- 函数文档说明：`file://docs` URI 授权不等于 fs 可读；部分不可读跳过，全部不可读视为对话框失败（区别于用户取消）。

### D10 跨平台日志文案

- `protocol.rs` 解析失败日志改为 `"failed to parse the file dialog request: {err:?}"`，不再含 "OHOS"。
- 其余 OHOS 专属日志保留 "OHOS" 前缀（仅 OHOS 编译/路径）。

### D11 `DesktopFileData` metadata 同步降级（`file_upload.rs`）

- `NativeFileData::size`/`last_modified` 是同步 trait 方法；实现直接在调用线程读取 metadata（单次 stat），失败返回 `0`（`size` 经 `file_size_or_zero` 记录 warn），不 panic。
- 在 `DesktopFileData` 与 `impl NativeFileData` 文档明确该显式降级：文件内容读取（`read_bytes`/`read_string`/`byte_stream`）保持异步/独立线程；metadata 为同步调用线程读取，不在异步线程上执行阻塞读。
- 测试：现有临时文件 `size()` 等于内容长度；`last_modified()` 等于 `metadata.modified().duration_since(UNIX_EPOCH).as_secs()`；缺失文件两者均为 `0`；源码断言文档包含同步/调用线程/返回 0 说明。

### D12 `load_debug_env_file` 可观测性（`ohos_boot.rs`/`launch_ohos.rs`）

- `ohos_boot` 新增（`pub(crate)`）：
  - `read_env_file(path: &Path) -> Result<Option<String>, String>`：`NotFound` → `Ok(None)`；其他读错误 → `Err(format!("failed to read the debug .env file '{}': {err}", path.display()))`；成功 → `Ok(Some(contents))`。
  - `parse_env_file_error(path: &Path, err: impl Display) -> String` = `format!("failed to parse the debug .env file '{}': {err}", path.display())`。
- `launch_ohos::load_debug_env_file`（仅 `debug_assertions`）：
  - `session_cache_dir()` 为 `None` → `tracing::debug!("debug .env skipped: session cache directory is unavailable"); return;`。
  - `read_env_file(&env_file)`：`Ok(None)` 静默；`Err(err)` → `tracing::warn!("{err}")`；`Ok(Some(contents))` 继续。
  - `parse_env_file` 失败 → `tracing::warn!("{}", parse_env_file_error(&env_file, &err))`。
  - 日志只含路径与错误原因，不记录 `.env` 值。
- 测试用 `tempfile::TempDir`（desktop dev 依赖检查：若无则用 `std::env::temp_dir()` + 唯一文件名并清理；优先 `tempfile` 若已有）。测试用例见 Test Design。

### D13 快捷键 id 哨兵与校验先于 id（`accelerator.rs`/`shortcut.rs`）

- `accelerator.rs`：`pub const INVALID_HOTKEY_ID: u32 = 0;`；`Accelerator::hotkey_id()` = `self.try_hotkey_id().unwrap_or(INVALID_HOTKEY_ID)`；文档说明 0 为无键码（`Clear`）哨兵。
- `shortcut.rs::ohos_model`：
  - `HotKey::try_id() -> Option<u32>`：`self.validate().ok()?; self.accelerator().and_then(|a| a.try_hotkey_id())`。
  - `HotKey::id() -> u32` = `self.try_id().unwrap_or(INVALID_HOTKEY_ID)`；文档说明非法/无键码返回 0 哨兵。
  - `pub(crate) fn parse_or_invalid(input: &str) -> HotKey`：延迟校验载体；文档说明解析失败保留错误消息，调用 `validate()` 返回 `HotKeyParseError`。
  - `pub(crate) fn validated_shortcut_id(hotkey: &HotKey) -> Result<u32, HotkeyError>`：`hotkey.validate()?; hotkey.try_id().ok_or_else(|| HotkeyError::Invalid("hotkey has no valid OHOS id".to_string()))`。
  - `HotkeyTable::register`：先 `let id = validated_shortcut_id(&hotkey)?;` 再做重复检查与 backend 注册。
  - `HotkeyTable::unregister_hotkey`：先 `let id = validated_shortcut_id(hotkey)?;` 再 `self.unregister(id)`（非法输入不再得到 `NotRegistered(0)`）。
  - `pub(crate) fn unregister_all_hotkeys<B: HotkeyBackend>(table: &mut HotkeyTable<B>, hotkeys: &[HotKey]) -> Result<(), HotkeyError>`：逐条 `validated_shortcut_id` → `table.unregister(id)`；记录首个错误、继续处理后续；返回首错或 `Ok(())`。
  - `GlobalHotKeyManager::unregister_all` 调用 `unregister_all_hotkeys(&mut table, hotkeys)`，不再 `map(HotKey::id)`。
  - `ShortcutRegistry::add_shortcut`：OHOS 分支在借用/查找 `shortcuts` 之前调用 `validated_shortcut_id(&hotkey).map_err(|e| ShortcutRegistryError::InvalidShortcut(e.to_string()))?` 得到 `accelerator_id`；非 OHOS 保持 `hotkey.id()`；删除原先靠后的 OHOS `validate` 调用。
- 公开 API：`HotKey::try_id` 新增；`parse_or_invalid` 由 `pub` 收窄 `pub(crate)`（`shortcut` 模块在 `lib.rs` 为私有 `mod shortcut`，非外部 API；仅 `IntoAccelerator` 内部使用）。
- 常量 `INVALID_HOTKEY_ID` 为 0；`HotKey::id()` 对合法快捷键返回非零（keycode 非零 + 修饰位）。零修饰 `Accelerator { modifiers: AcceleratorModifiers::default(), key: AcceleratorKey::Numpad5 }` 的 `try_hotkey_id()` 为 `Some(2108)`；`Accelerator::parse("ctrl+numpad5")` 为 `Some(2108 | (1 << 16))`（与既有 `ut_clear_and_numpad5_do_not_share_hotkey_id` 一致）。

### D14 剪贴板启发式边界与 API 13 独立 token 收紧（`clipboard.rs`）

**行为变更（非仅注释）**：现有 `read_error_degrades` 用 `lower.contains("api 13") || lower.contains("api-13")`，会误命中 `"OpenHarmony API 130 (201)"`。收紧为独立 token 判定：

```rust
let tokens: Vec<&str> = lower
    .split(|c: char| !c.is_ascii_alphanumeric())
    .filter(|t| !t.is_empty())
    .collect();
let has_201 = lower
    .split(|c: char| !c.is_ascii_digit())
    .any(|token| token == "201");
let has_api_13_context = tokens.windows(2).any(|w| w == ["api", "13"])
    || tokens.iter().any(|t| *t == "api13");
has_201 && has_api_13_context
```

- 判定结果：`"OpenHarmony API 13 or later (201)"` → tokens 含 `api`,`13` 且含 `201` → `true`；`"OpenHarmony API-13 required (201)"` → `true`；`"OpenHarmony API 130 (201)"` → tokens 为 `api`,`130` 不相邻 `13` → `false`；`"API 13 without token"` 无 `201` → `false`；`"API 130 (201)"` → `false`；`"api13 (201)"` → `true`。
- 权限正负例保持不变：`read_pasteboard`、`permission denied`、带 `clipboard`/`pasteboard` 的 `authorization` 返回 `true`；空串、`"2010"`、裸 `authorization`、`"authorization failed"`、`"authorization token missing"` 返回 `false`。
- 函数文档同步为独立 token 口径（`api` 与 `13` 相邻或单 token `api13`；`API 130` 不匹配）。

### D15 死代码、测试专用包装、占位类型与 `allow` 清理

- 删除 `file_upload.rs` OHOS `get_file_event_async` 包装（仅测试使用）。
- 删除 `app.rs::persist_window_state_enabled` 及 `ut_persist_window_state_enabled_matrix`；`handle_loop_destroyed` 直接 `self.persist_window_state()`（cfg 已保证非 OHOS debug）。
- `config.rs::debug_always_on_top` 改 `#[cfg(not(target_env = "ohos"))]`，移除 `allow(dead_code)`。
- `window_ops.rs` 移除 4 处无依据 `allow(dead_code)`（模块仅 OHOS/test 编译）。
- `trayicon.rs::init_tray_icon` 移除 `#[allow(unused)]`，OHOS 分支 `let _ = (menu, icon);` 返回 `()`；桌面分支保持。
- `menubar.rs`：`init_menu_bar`、`desktop_platforms::init_menu_bar`、`default_menu_bar` 移除 `#[allow(unused)]`（均被生产代码调用，见 D4）。
- `file_upload.rs`：删除 `impl FileDialogRequest` 上的 `#[allow(unused)]`（OHOS 目标该 impl 为空；桌面/iOS/Android 各方法由协议路径按 cfg 使用）；若门控发现某目标组合单方法未使用，仅对该方法标注 `#[cfg_attr(<该目标组合>, allow(dead_code))]` 并注释该组合依据。
- `shortcut.rs`：删除 `ShortcutInner.shortcut` 上的 `#[allow(unused)]`（字段在 `remove_shortcut_entry`/`collect`/`drain` 路径被读取）；保留 `ohos_model` 模块上带注释的 `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 作为唯一设计性 allow（host 测试编译 OHOS 模型，runtime-only helper 仅 OHOS 生产路径调用）。
- `file_upload.rs::spawn_blocking_io` 用 cfg 替代 allow（见 D8）。
- 占位类型文档：`trayicon.rs` 的 `DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` 为 `()`，文档说明仅为 API 名称兼容，OHOS 托盘通过状态栏插件事件/`default_tray_icon` 提供；`menubar.rs::DioxusMenuIcon = ()` 文档说明菜单图标经 `MenuItemData` 字节字段，不经 muda `Icon`。
- `Some(0)` 收敛见 D2。
- `packages/dioxus/src/launch.rs` 文件级 `#![allow(unused)]`：实现时尝试移除或收窄为具体项；若因 feature 组合必须保留，改为最小范围并注释原因（不得保留无依据全局 allow）。

### D16 平台限制项记录并保持（不硬造）

| 项 | 现状/行为 | 注释与测试 |
|----|-----------|-----------|
| 主 UIAbility `WindowHides` | `operation_support(UiAbility, Hide)` Unsupported；`app.rs` 记录 warn `"WindowHides is not supported for the main UIAbility window"` | 保持 warn 与文案；`ut_operation_support_matrix` 覆盖 |
| 窗口状态持久化 | 仅非 OHOS debug 编译 `handle_loop_destroyed`/`persist_window_state`；OHOS 不编译，helper 已删 | 文档去掉失效链接；源码断言 + OHOS 目标编译 |
| debug 置顶 | `debug_always_on_top` OHOS 恒 `None`（不调用） | 文档与调用 cfg 一致；真值表测试 |
| `feature_support` | `AlwaysOnBottom`/`SetCursorPosition`/`StatePersistence` 显式 Unsupported | 文案测试保持 |
| `HotKeyState::Released` | OHOS 不合成释放；`supports_key_release() == false`；手动 `dispatch` 仍可投递 | 既有测试保持；文档准确 |
| 自启动 | 仅打开系统设置页；`supports_programmatic_toggle() == false`；API<21 `is_enabled == false` | 文档准确；既有测试 |
| `try_drag` | OHOS `drag_window` 返回 NotSupported；`try_drag` 返回 `Err("failed to drag window: ...")`，全屏 `Ok(())` | 文档准确；既有测试 |
| `delete_cookie`/`focus_parent` | wry 返回显式 `Err`；`DesktopService::webview` 公开 | 文档准确（无 "no-op"）；既有 spec 测试 |
| 深链运行期推送 | 仅启动期事件；`latest_uri()` 可轮询；无推送订阅 API | 文档准确（D6）；源码断言 |
| 未装饰标题 | `title_support(false)` Unsupported；`document.rs` warn | 文档准确（D5）；文案测试 |
| 托盘/菜单占位类型 | `DioxusTray* = ()`、`DioxusMenuIcon = ()` | 文档准确（D15）；源码断言 |
| 菜单栏异步设置失败 | 线程内 `set_menubar_key` 失败仅 error 日志 | 函数文档说明；源码断言 |

### D17 `packages/dioxus` fullstack server URL 复用 `devserver_raw_addr()`

- `packages/dioxus/src/launch.rs` 新增（`#[cfg(any(feature = "fullstack", test))]`）：
  - `fn server_url_from_devserver(addr: Option<SocketAddr>) -> String`：`Some(addr) => format!("http://{addr}")`，`None => "http://127.0.0.1:8080".to_string()`。
  - `fn server_url_from_env(ip: Option<&str>, port: Option<&str>) -> String`：`format!("http://{}:{}", ip.unwrap_or("127.0.0.1"), port.unwrap_or("8080"))`。
  - `fn resolve_devserver_url() -> String`：`#[cfg(feature = "cli-config")]` 走 `server_url_from_devserver(dioxus_cli_config::devserver_raw_addr())`；`#[cfg(not(feature = "cli-config"))]` 走 `server_url_from_env(std::env::var("DIOXUS_DEVSERVER_IP").ok().as_deref(), std::env::var("DIOXUS_DEVSERVER_PORT").ok().as_deref())`。
- fullstack native 块：`if get_server_url().is_empty() { set_server_url(resolve_devserver_url().leak()); }`（保留 `#[cfg(any(feature = "desktop", feature = "mobile", feature = "native"))]`）。
- 只读消费 `dioxus_cli_config::devserver_raw_addr()`，不修改 `packages/cli-config`。
- 行为：OHOS/Android 由 `devserver_raw_addr()` 固定 `127.0.0.1:<port|8080>`；桌面需要 IP+PORT 同时设置，否则回退 `127.0.0.1:8080`；非回环 IP 原样保留；IPv6 `SocketAddr` 显示为 `[addr]:port`。

### D18 `packages/dioxus/Cargo.toml` 仅注释

- 修正 `desktop`/`mobile` feature 上方注释，说明：
  - `desktop` 仅用于非 OHOS 桌面目标；无 cfg 守卫；OHOS 应用使用 `mobile`（拉 `dioxus-desktop` 且不启用 `tokio_runtime`）。
  - 根 `Cargo.toml` 默认 feature 含 `desktop`；`dx` 构建传 `--no-default-features` 并注入 `dioxus/mobile`。
  - 目标依赖拆分：移动/OHOS 目标 `dioxus-desktop` 无 `tokio_runtime`；非移动桌面保留 `tokio_runtime`。
- 不修改任何 feature 列表、依赖或版本。

### D19 依赖与范围约束

- 不新增 crate 依赖；host 测试沿用 `tempfile`/`futures`/`tokio` 既有 dev 依赖（若 `desktop` 无 `tempfile`，使用 `std::env::temp_dir()` 唯一文件名并清理，不改 Cargo.toml）。
- `packages/cli-config` 只读；`file_dialog.rs` 只读复用（不修改）；不修改 `notes/**`、`examples/**`、`deps-tauri3/**`、根 `Cargo.toml`、`signing/**`。
- 同一时刻只跑一条 cargo/dx 命令；OHOS 目标检查前 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 并设置 `$env:DIOXUS_OHOS_ABILITY_SRC`。

### 注释一致性核对清单（实现时逐条核对）

1. `app.rs`：`handle_start_cause_init` 注释说明 OHOS 先决策后读 cfg、失败置 `ControlFlow::Exit` 且不插入 `webviews`；`handle_loop_destroyed` 不再引用已删 helper；`root_window_error_message`/决策函数文档与实现一致；`App::tick` 重置 `Wait` 与失败后重入 `Exit` 的关系有注释。
2. `window_ops.rs`：`operation_support`/`perform`/`WindowOpError` 文档与 14 组合矩阵一致；`MAIN_WINDOW_ID`/`is_main_window_id` 文档说明主 UIAbility 窗口 id 0；无 `MainWindowCloseRequiresAppEvent` 残留引用。
3. `launch_ohos.rs`：无 "design D12"；三个入口文档说明 NAPI 同步 init + 返回 unit；`OhosDeepLink` 空臂注释准确；无 `Shutdown` 臂；`.env` 日志与 D12 一致。
4. `ipc.rs`：`OhosDeepLink` 仅启动期；`Shutdown` 仅非 OHOS 文档准确；测试注释同步。
5. `deep_link.rs`：模块文档说明启动期一次性与运行期轮询限制；`latest_uri` 文档说明运行期更新可见。
6. `menubar.rs`：`init_menu_bar` 返回 `Result` 文档说明同步失败可传播、异步失败仅日志；Linux GTK 错误文案与实现一致；`DioxusMenuIcon = ()` 文档准确；`default_menu_bar` 无 `#[allow(unused)]` 且有调用方依据。
7. `webview.rs`：`try_new` 菜单栏错误传播注释说明根窗口/子窗口差异。
8. `ohos_boot.rs`：新增 helper 文档与精确文案一致。
9. `document.rs`：`set_title` 文档说明 `title_support` 拒绝与 warn 平台限制。
10. `trayicon.rs`：占位类型与 `init_tray_icon` 文档说明 OHOS 无桌面托盘 API；参数消费方式与实现一致。
11. `file_upload.rs`：`map_ohos_file_selection`、`try_get_file_event_async`、`DesktopFileData` metadata 同步降级、`spawn_blocking_io` cfg 注释准确；无 `get_file_event_async` OHOS 包装；`impl FileDialogRequest` 无 impl 级 `#[allow(unused)]`。
12. `protocol.rs`：`empty_file_dialog_response`/`file_dialog_error_response`/`append_ohos_file_entries` 文档与响应状态/JSON 一致；解析失败日志无 "OHOS"。
13. `shortcut.rs`/`accelerator.rs`：`INVALID_HOTKEY_ID`、`try_id`、`parse_or_invalid`、`validated_shortcut_id`、`unregister_all_hotkeys` 文档说明哨兵与校验顺序；`ShortcutInner` 无 `#[allow(unused)]`；`ohos_model` 的 cfg allow 注释准确。
14. `clipboard.rs`：`read_error_degrades` 文档与独立 token 收紧实现（`API 130` 不匹配）一致；边界测试覆盖。
15. `config.rs`：`debug_always_on_top` 文档与 `#[cfg(not(target_env = "ohos"))]` 一致。
16. `desktop_context.rs`/`autostart.rs`/`query.rs`：平台限制/错误语义注释准确，无 "no-op" 失实描述。
17. `packages/dioxus/src/launch.rs`：fullstack URL 文档说明复用 `devserver_raw_addr()` 与回退；`launch` 文档说明 OHOS 返回模型；`#![allow(unused)]` 清理/收窄依据注释。
18. `packages/dioxus/Cargo.toml`：注释与 feature 列表、目标依赖拆分、根默认 feature、dx 调用方式逐条一致。

### 对抗性审查检查点（每条修复至少一项）

1. 根窗口失败：`(has_dom, has_cfg, failed)` 全 8 组合；失败后再次 `Init` 仍 `Exit`；`apply_root_window_failure` 对 `Wait`/`Exit` 幂等；源码断言 `Ignore`/`Exit` 路径在 cfg 读取之前返回、`is_visible_before_start`/`with_visible(false)`/`explicit_window_size`/`explicit_window_position` 仅在 `let (Some(virtual_dom), Some(mut cfg))` 之后；错误分支无 `webviews.insert`；正常 `Create` 路径仍创建并插入；非 OHOS `new` 不变。
2. `operation_support`/`perform`：2×7 全矩阵；`(UiAbility, Close)` `perform` 返回 `Unsupported` 且不调用 `window.close()`（源码断言）；子窗口 `Close` 直接调用；无 `MainWindowCloseRequiresAppEvent`；`is_main_window_id` 边界（`Some(0)`、`Some(1)`、`Some(-1)`、`Some(i64::MAX)`、`Some(i64::MIN)`、`None`）。
3. launch：无 `-> !`/`-> ()`；文档含 NAPI 契约；非 OHOS 保持 `-> !`；OHOS 目标编译通过；调用方核对清单。
4. `init_menu_bar`：窗口 key 失败、spawn 失败、Windows `init_for_hwnd` 失败、Linux GTK 失败均返回 `Err` 精确文案；iOS/Android 返回 `Ok(())`；webview `?` 传播；异步失败日志保留；无 `.unwrap()`。
5. 未装饰标题：`title_support(true/false)` 正反；warn 文案；文档一致。
6. 深链：启动事件仍投递；文档不含 "runtime event"；`latest_uri` 轮询说明；无运行期推送发送点；空臂注释。
7. `Shutdown`：非 OHOS 构造/匹配；OHOS 源码无变体与匹配臂；OHOS 目标编译。
8. 文件对话框：空选择取消 200；部分坏 URI 保留好路径；全部坏 URI 失败 500；选项/picker 错误前缀；解析失败 500 且 responder 消费；错误 JSON 转义（引号/Unicode）；`values: []` 保留；spawn 失败 500；取消无 error 日志。
9. 不可读条目：空列表 `Ok`；部分可读 `Ok` 且顺序；全部不可读 `Err` 精确文案且 `values` 不变。
10. metadata：现有文件 size/last_modified 对照 `std::fs::metadata`；缺失文件均 0；文档含同步降级说明。
11. `.env`：缺失静默；不可读/非法 UTF-8 错误含路径；解析错误含路径；日志不含值；会话目录 None debug 日志；合法文件仍设置 env。
12. 快捷键：`try_id` 对合法/非法/`Clear`/0 修饰/3 修饰；`id()==0` 仅非法；`hotkey_id()` `Clear` 0 与 `INVALID_HOTKEY_ID`；零修饰 `Numpad5` → `Some(2108)`，`parse("ctrl+numpad5")` → `Some(2108 | (1 << 16))` 与既有测试共存；`validated_shortcut_id` 正反；`HotkeyTable` 非法不调用 backend、不插入 id 0；`unregister_all_hotkeys` 跳过无效继续并返回首错；`add_shortcut` 校验先于查找（源码）；`parse_or_invalid` 延迟校验。
13. 剪贴板：空串/`2010`/`API 130 (201)`（false）/`API 13 (201)`（true）/`API-13 required (201)`（true）/`API 13 without token`（false）/大小写/authorization 有/无剪贴板上下文；既有 `read_permission_error_degrades_to_none` 正负例保持。
14. dioxus URL：`Some(addr)`、`None`、IPv4 非回环、IPv6 `[::1]:port`、env 4 组合、cli-config 路径 `devserver_raw_addr()` 行为（host 需 IP+PORT）。
15. 注释/卫生：逐文件源码断言无死包装、无无依据 `allow(dead_code)`/`#[allow(unused)]`（含 `impl FileDialogRequest`、`ShortcutInner`、`default_menu_bar`）、无 `Some(0)` 主窗口硬编码、占位类型文档存在；Cargo.toml 注释含全部要点。

### 文件粒度规划

| 文件 | 变更类型 | 规模控制 |
|------|---------|---------|
| `packages/desktop/src/app.rs` | 根窗口失败、id 收敛、死 helper 删除、测试 | 新增 helper ≤60 行；单函数 ≤80 行；测试模块追加 |
| `packages/desktop/src/window_ops.rs` | 支持矩阵、Close 对齐、常量/helper、测试 | 纯函数 ≤30 行；删除变体与 allow |
| `packages/desktop/src/menu_model.rs` | `Some(0)` → `MAIN_WINDOW_ID` | 1 行 + 测试断言 |
| `packages/desktop/src/launch_ohos.rs` | 文档、`.env` 加载、Shutdown/DeepLink 臂 | 不拆分文件；文档为主 |
| `packages/desktop/src/ipc.rs` | DeepLink/Shutdown cfg 与文档、测试 | 小改 |
| `packages/desktop/src/deep_link.rs` | 模块文档 | 仅文档 |
| `packages/desktop/src/menubar.rs` | `init_menu_bar` Result、GTK 错误、文档、测试 | 单函数 ≤50 行 |
| `packages/desktop/src/webview.rs` | 菜单栏错误传播 | 1 处调用 |
| `packages/desktop/src/ohos_boot.rs` | 4 个新 helper + 测试 | 纯函数 ≤20 行 |
| `packages/desktop/src/document.rs` | 文档核对 | 仅文档/必要时注释 |
| `packages/desktop/src/trayicon.rs` | 移除 allow、占位文档 | 小改 |
| `packages/desktop/src/file_upload.rs` | 映射函数、metadata 文档/测试、删包装、cfg | 新函数 ≤40 行 |
| `packages/desktop/src/protocol.rs` | 错误响应、分支、append Result、测试 | 新函数 ≤30 行；respond 拆分 helper 保持 ≤120 行 |
| `packages/desktop/src/shortcut.rs` | try_id、validated id、table/manager/registry、测试 | 新 helper ≤20 行；测试模块追加 |
| `packages/desktop/src/accelerator.rs` | 常量与哨兵 | 小改 |
| `packages/desktop/src/clipboard.rs` | API 13 独立 token 收紧 + 边界测试 | 函数 ≤15 行；测试模块追加 |
| `packages/desktop/src/config.rs` | cfg 替代 allow | 小改 |
| `packages/desktop/src/{desktop_context.rs,autostart.rs,query.rs}` | 注释核对 | 仅必要时注释 |
| `packages/desktop/src/file_dialog.rs` | 只读复用 `file_uri_to_path`/`show`/`accept_to_filters`（不修改） | 无改动 |
| `packages/dioxus/src/launch.rs` | URL helper、文档、测试 | 新函数 ≤25 行 |
| `packages/dioxus/Cargo.toml` | 注释 | 仅注释 |

不新建模块文件，不机械拆分；不修改 `lib.rs` 导出集合（除实现时如需 re-export `INVALID_HOTKEY_ID`/`MAIN_WINDOW_ID` 仅 `pub(crate)`，不扩大公共 API）。

### Risks & Trade-offs

- **根窗口退出路径**：`ControlFlow::Exit` 在 OHOS 依赖 tao 将退出传播到 Ability `terminate`；host 无法执行真实 OHOS 事件循环，因此用纯决策矩阵 + 源码断言 + OHOS 目标编译覆盖，设备行为由 p3 手动测试清单记录。风险：tao 在 `Exit` 后仍派发事件时 `tick` 重置 `Wait`；由 `root_window_failed` 在每次 `Init` 重新置 `Exit` 缓解，且 tao `Exit` 在当次回调即生效。
- **`launch` 不改为 `-> !`**：与 roadmap Success Criteria 2 字面措辞及关键风险"`launch` 返回 `-> !`"存在偏差，但符合 NAPI 同步初始化契约与 canonical spec 的回调返回模型；如强行 `-> !` 会破坏 Ability 生命周期创建。已记录为 concern，建议 PM 更新 roadmap 措辞。
- **`init_menu_bar` 签名变化**：公共 API 返回 `Result`，`webview.rs` 已更新；其他 crate（examples 未直接调用）需实现时 `cargo check --workspace` 验证。异步 `set_menubar_key` 失败仍无法同步传播（线程模型限制），文档说明。
- **错误响应 500 与前端兼容**：`packages/interpreter/src/ts/native.ts` 不检查 `response.ok`，仅 `response.json()` 后读 `resp.values`；错误 JSON 保留 `values: []` 避免 TypeError，`error` 字段供诊断。不修改 interpreter（超出范围）。
- **`Shutdown` 从 OHOS 编译移除**：若未来 OHOS 需要关闭事件，需重新引入并定义发送源；当前零消费、无发送方，移除避免 cfg 漂移。
- **快捷键 `parse_or_invalid` 收窄**：`shortcut` 模块为私有，仓内无外部调用（仅 `IntoAccelerator`），不构成外部 API 破坏；风险低。
- **`HotKey::id()` 对 0/3 修饰键返回 0**：比旧实现更严格（旧实现仅按 key 计算 id）；`validate()` 本已拒绝这些输入，注册路径先校验，不影响合法快捷键。现有测试若构造无修饰 `HotKey::new(None, ...)` 并期望非零 id，需核对并更新为 0（规范要求非法 id 为 0）。
- **剪贴板 `API 130` 行为变更**：`read_error_degrades` 由 `contains("api 13")` 收紧为独立 token，`"OpenHarmony API 130 (201)"` 由 `true` 变为 `false`；这是误命中修正，现有正例（`API 13 or later (201)`、`API-13 required (201)`）不受影响。
- **host 测试覆盖限制**：OHOS cfg 专属代码（`perform`、`try_get_file_event_async`、`launch_ohos` 事件循环、`menubar` OHOS 实现、`devserver_raw_addr` OHOS 分支）不能 host 执行，采用纯 helper 抽取 + 源码断言 + `host-check.ps1` OHOS 目标编译；覆盖率报告需列明平台专属行。
- **Linux GTK 菜单初始化**：由 `.unwrap()` panic 改为 `Err` 传播；非 OHOS 根窗口 `new` 仍 fail-fast panic（信息含错误），行为兼容但 panic 位置变化。
- **环境约束**：Windows 下 OHOS 目标检查需先加载 `env.ps1` 并设置 `DIOXUS_OHOS_ABILITY_SRC`；同一时刻只跑一条 cargo/dx 命令；不触碰 `signing/`。

## Test Design

### 测试策略

- 单元测试：全部新增/修改逻辑放在各自 `#[cfg(test)] mod tests`（`app.rs`、`window_ops.rs`、`menu_model.rs`、`ohos_boot.rs`、`menubar.rs`、`protocol.rs`、`file_upload.rs`、`shortcut.rs`、`accelerator.rs`、`clipboard.rs`、`config.rs`、`packages/dioxus/src/launch.rs`）。
- 源码断言测试：无法在 host 执行的 OHOS/平台专属分支（根窗口失败接线与 cfg 读取顺序、`perform` 顺序、`launch_ohos` 事件臂、`init_menu_bar` 平台分支、深链文档、`Shutdown` cfg、`try_get_file_event_async` 错误前缀、`add_shortcut` 校验顺序、Cargo 注释、占位文档、allow 清理）使用 `include_str!` + `split("#[cfg(test)]").next()` 断言关键调用/文案/禁止字符串。
- 对抗性测试：每条修复覆盖反例/边界（8 组合决策矩阵、14 组合操作矩阵、`is_main_window_id` 边界、错误 JSON 转义/Unicode、空/部分/全部坏 URI、全部不可读、metadata 缺失、`.env` 非法 UTF-8/解析错误、快捷键非法载体/0 修饰/3 修饰/Clear、剪贴板 token 边界含 `API 130`、env 组合）。
- 异步测试：`#[tokio::test]` 用于 `DesktopFileData` 异步读（现有）；其余新增为同步纯函数测试，不新增 crate 依赖。
- 平台检查：`scripts/host-check.ps1` 覆盖 runner default/mobile/desktop/autotest、`dioxus --features desktop`、OHOS 目标 `aarch64-unknown-linux-ohos --features "mobile autotest"`；`cargo test -p dioxus-desktop`；`cargo test -p dioxus --features desktop`；`cargo clippy -p dioxus-desktop -p dioxus --all-targets -- -D warnings`。
- 覆盖率：host 可插桩新增/修改生产行目标 ≥80%（基线 `9ab671110`）；host 单测不可执行分支列明：OHOS cfg 专属字段（`perform`/`try_get_file_event_async`/`launch_ohos` 事件循环/`menubar` OHOS 实现/`devserver_raw_addr` OHOS 分支）、真实 tao 窗口/WebView 创建与事件循环回调（`app.rs` 的 `Init` 与 `LoopDestroyed`、`webview.rs` 菜单初始化）、原生菜单初始化（Windows/macOS/Linux GTK）、阻塞式 desktop launch 入口。
- 并发约束：实现阶段同一时刻只运行一条 cargo/dx 命令；门控顺序执行。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---------------|---------------|------|--------|
| window-lifecycle / 根窗口错误文案 | `ut_root_window_error_message` | unit | `root_window_error_message("boom") == "failed to create the root window: boom"`；源码断言 OHOS 不编译 `WebviewInstance::new`（`#[cfg(not(target_env = "ohos"))]`） |
| window-lifecycle / 根窗口初始化动作矩阵 | `ut_next_root_window_init_action_matrix` | unit | `(false,false,false)→Ignore`、`(false,true,false)→Ignore`、`(true,false,false)→Ignore`、`(true,true,false)→Create`、`(false,false,true)→Exit`、`(false,true,true)→Exit`、`(true,false,true)→Exit`、`(true,true,true)→Exit` |
| window-lifecycle / 根窗口失败设置退出且幂等 | `ut_apply_root_window_failure_sets_exit_and_message` | unit | `ControlFlow::Wait` → `Exit` 且返回 `"failed to create the root window: boom"`；对 `Exit` 再调用仍 `Exit` 同文案 |
| window-lifecycle / 根窗口失败路径不插入 webviews | `ut_root_window_failure_path_source` | source | `handle_start_cause_init` OHOS 分支 `next_root_window_init_action` 调用位于 `is_visible_before_start`/`with_visible(false)`/`explicit_window_size`/`explicit_window_position` 之前，且这些 cfg 读取位于 `let (Some(virtual_dom), Some(mut cfg))` 之后；失败分支含 `root_window_failed = true`、`apply_root_window_failure`、`tracing::error!`，错误分支到 `return` 之间无 `webviews.insert`；正常路径仍有 `self.webviews.insert`；`launch_ohos` 末尾含 `*control_flow = app.control_flow`；非 OHOS 仍含 `WebviewInstance::new` |
| window-lifecycle / 持久化与置顶真值表 | `ut_persist_window_state_helper_removed_source`、`ut_debug_always_on_top_matrix` + `host-check.ps1` | source + unit + cfg check | `app.rs` 生产段不含 `persist_window_state_enabled`；`handle_loop_destroyed` 含 `self.persist_window_state()`；`#[cfg(all(debug_assertions, not(target_env = "ohos")))]` 保留；OHOS 目标编译通过；9 组合：`(true,Some(true),true)→None`、`(true,None,true)→None`、`(true,Some(false),true)→None`、`(false,Some(true),true)→Some(true)`、`(false,None,true)→Some(true)`、`(false,Some(false),true)→Some(false)`、`(false,Some(true),false)→None`、`(false,None,false)→None`、`(false,Some(false),false)→None`；源码 `debug_always_on_top` 带 `#[cfg(not(target_env = "ohos"))]` 且无 `allow(dead_code)` |
| window-lifecycle / 主窗口隐藏与标题拒绝 | `ut_operation_support_matrix`、`ut_title_support_and_error_display` | unit | `operation_support(UiAbility, Hide) == Unsupported("the main UIAbility window has no window-level hide API")`；`operation_support(SubWindow, Hide) == Supported`；`title_support(false) == Unsupported("window title is not displayed when decorations are disabled")`；`title_support(true) == Supported` |
| window-lifecycle / 未装饰标题仅 warn 且文档一致 | `ut_document_set_title_warn_doc_matches_impl` | source | `document.rs` 生产段含 `crate::window_ops::set_title`、`tracing::warn!("failed to set window title: {error}")`；文档注释含 `title_support` 与 `undecorated`/无装饰拒绝说明；无 panic/`unwrap` |
| window-lifecycle / 操作支持完整矩阵 | `ut_operation_support_matrix` | unit | 2×7：`(UiAbility, Hide)` → `Unsupported("the main UIAbility window has no window-level hide API")`；`(UiAbility, Close)` → `Unsupported("closing the main UIAbility window must go through the app close event path")`；其余 12 组合（UiAbility 的 Minimize/Maximize/Restore/Show/ToggleMaximized 与 SubWindow 的 Minimize/Maximize/Restore/Show/Hide/ToggleMaximized/Close）→ `Supported` |
| window-lifecycle / 主窗口 id 判定 | `ut_is_main_window_id_matrix`、`ut_main_window_id_references_centralized_source`、`ut_window_key_mapping_is_exact` | unit + source | `is_main_window_id(Some(0))==true`；`Some(1)`、`Some(-1)`、`Some(i64::MAX)`、`Some(i64::MIN)`、`None` 为 `false`；`window_key(Some(0))==Ok("main")`、`Some(1)==Ok("1")`、`Some(-1)`/`None` → `Err(WindowUnavailable)`；`app.rs` 生产段含 `is_main_window_id(` 且不含 `window_id() == Some(0)`；`menu_model.rs` 含 `Some(MAIN_WINDOW_ID)` 且不含 `Some(0)` |
| window-lifecycle / 特性与子窗口配置拒绝 | `ut_feature_support_messages`、`ut_map_child_window_config_validation_order_and_messages` | unit | 三条消息精确为 `"always_on_bottom is a no-op on OHOS"`、`"set_cursor_position is not supported on OHOS"`、`"window state persistence is disabled on OHOS"`；子窗口配置依次 scale → name → size 校验消息（现有断言保持） |
| window-lifecycle / Close 执行口径与变体移除 | `ut_window_op_error_display`、`ut_window_ops_close_support_consistency_source` | unit + source | `WindowOpError::Unsupported { op: Close, kind: UiAbility, reason }` Display 为 `"unsupported window operation Close on UiAbility: closing the main UIAbility window must go through the app close event path"`；源码无 `MainWindowCloseRequiresAppEvent`、无 `"main window close must be routed"`；`perform` 先调用 `operation_support(kind, op)` 再 `match op`，`WindowOp::Close => window.close()` 不含 id 判断 |
| desktop-service / 非 OHOS 保留 Shutdown 与信号处理 | `ut_shutdown_variant_exists` | unit | `UserWindowEvent::Shutdown` 在 host 存在且可匹配；`launch.rs` 含 `UserWindowEvent::Shutdown => app.control_flow = ControlFlow::Exit`；Unix signal handler 发送分支保留 |
| desktop-service / OHOS 不编译 Shutdown 与事件循环分支 | `ut_shutdown_variant_is_non_ohos_only_source` + `host-check.ps1` | source + cfg check | `ipc.rs` 生产段 `Shutdown` 前紧邻 `#[cfg(not(target_env = "ohos"))]`；`launch_ohos.rs` 生产段不含 `UserWindowEvent::Shutdown`；OHOS 目标编译通过 |
| desktop-hygiene / 兼容包装与死 helper 移除 | `ut_dead_wrapper_and_helper_removed_source` | source | `file_upload.rs` 生产段不含 `fn get_file_event_async(&self, parent_window_id: i32)`；`app.rs` 生产段不含 `fn persist_window_state_enabled`；`file_upload.rs` 生产段含 `map_ohos_file_selection` |
| desktop-hygiene / 无依据 allow 清理 | `ut_no_unjustified_allow_in_p2_scope_source` | source | `window_ops.rs` 无 `allow(dead_code)`；`menubar.rs` 的 `init_menu_bar`/`default_menu_bar`/`desktop_platforms::init_menu_bar` 无 `#[allow(unused)]`；`trayicon.rs::init_tray_icon` 无 `#[allow(unused)]`；`file_upload.rs::spawn_blocking_io` 使用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]`；`file_upload.rs` 生产段不含 `impl FileDialogRequest` 上的 `#[allow(unused)]`；`shortcut.rs` 生产段不含 `ShortcutInner` 的 `#[allow(unused)]`；`config.rs::debug_always_on_top` 无 `allow(dead_code)` |
| desktop-hygiene / 占位类型与占位 API 文档准确 | `ut_placeholder_types_documented_source` | source | `trayicon.rs` 的 `DioxusTrayMenu`/`DioxusTrayIcon`/`DioxusTray` OHOS 定义为 `()` 且文档含 `placeholder`/`API` 说明；`menubar.rs` 的 `DioxusMenuIcon = ()` 文档说明经 `MenuItemData` 字节字段而非 muda `Icon`；`init_tray_icon` OHOS 分支消费参数 |
| file-dialog-protocol / 空响应结构 | `ut_empty_file_dialog_response_is_ok_json` | unit | 状态 `200`；`Content-Type == "application/json"`；body 精确等于 `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}` |
| file-dialog-protocol / 解析失败 | `ut_file_dialog_parse_failure_consumes_responder` | unit + source | 缺失 header/坏 JSON 解析返回 `Err`；源码解析失败分支含 `failed to parse the file dialog request`、`responder.respond(file_dialog_error_response`、`return Err`；不含 `"failed to parse the OHOS file dialog request"`；响应为 500 错误响应 |
| file-dialog-protocol / 错误响应结构 | `ut_file_dialog_error_response_is_500_json` | unit | `file_dialog_error_response("OHOS file dialog failed: boom")` 状态 `500`；`Content-Type == "application/json"`；JSON 字段 `event==""`、`target==0`、`bubbles==false`、`target_name==""`、`values==[]`、`error=="OHOS file dialog failed: boom"`；含 `"` 与 `你好` 的消息经序列化可原样解析回 |
| file-dialog-protocol / 失败与取消可区分 | `ut_classify_file_dialog_result` | unit | `Ok(vec![])→Canceled`、`Ok(vec!["/a"])→Selected(["/a"])`、`Err("boom")→Failed("boom")`；`try_get_file_event_async` 选项错误 `"invalid OHOS file dialog options: ..."`、picker 错误 `"OHOS file dialog failed: ..."`（源码断言） |
| file-dialog-protocol / 协议按结果分支响应 | `ut_file_dialog_protocol_branching_source` | source | OHOS worker 含 `classify_file_dialog_result`；`Selected` 调 `respond_to_file_dialog(file_dialog, paths, responder)`；`Canceled` 含 `tracing::debug!("OHOS file dialog canceled")` 并 `respond_to_file_dialog(file_dialog, Vec::new(), responder)`；`Failed` 含 `tracing::error!("{err}")` 并 `responder.respond(file_dialog_error_response(&err))`；`respond_to_file_dialog` 在 `append_ohos_file_entries`/序列化/构建失败时调用 `file_dialog_error_response` |
| file-dialog-protocol / 线程 spawn 失败响应错误 | `ut_file_dialog_protocol_branching_source` | source | spawn 失败分支含 `tracing::error!("failed to spawn the OHOS file dialog thread: {err}")` 且 `responder.respond(file_dialog_error_response`（不再 `empty_file_dialog_response`） |
| file-dialog-protocol / 跳过坏条目保留好条目 | `ut_append_ohos_file_entries_skips_unreadable_without_dropping_others` | unit | 返回 `Ok(())`；`values` 含 2 项：`upload` 指向可读临时文件、`keep` 保留；不可读路径被跳过并 warn |
| file-dialog-protocol / 空选择保持空列表 | `ut_append_ohos_file_entries_empty_is_ok` | unit | `append_ohos_file_entries(&mut values, "upload", 0, vec![]) == Ok(())`；`values` 不变 |
| file-dialog-protocol / 全部不可读返回错误响应 | `ut_append_ohos_file_entries_all_unreadable_errors` | unit | 两个不存在路径 → `Err` 以 `"failed to read any OHOS file selection entry: "` 开头；`values` 不变；源码断言 `respond_to_file_dialog` 收到 `Err` 时 `responder.respond(file_dialog_error_response(&err))` 后返回 `Err` |
| file-upload / 缺失文件元数据 | `ut_file_size_or_zero_missing_file_returns_zero`、`ut_desktop_file_data_size_missing_returns_zero` | unit | 缺失路径 `file_size_or_zero == 0`；`DesktopFileData::size() == 0`；`last_modified() == 0` |
| file-upload / 现有文件元数据与同步降级 | `ut_desktop_file_data_metadata_matches_existing_file`、`ut_desktop_file_data_metadata_degradation_documented_source` | unit + source | 临时文件 `b"hello"`：`size()==5`；`last_modified()==metadata.modified().duration_since(UNIX_EPOCH).unwrap().as_secs()`；源码文档含 `synchronous`/`caller thread`/`0` 与 `spawn_blocking_io` 说明 |
| file-upload / 无文件级 allow | `ut_file_upload_module_hygiene_source` | source | `file_upload.rs` 生产段不含 `#![allow(unused)]`；不含 `tokio::{fs::File, io::AsyncReadExt}`；`spawn_blocking_io` 使用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 且无 `allow(dead_code)`；`impl FileDialogRequest` 无 `#[allow(unused)]` |
| file-upload / 兼容包装移除与 cfg 替代 allow | `ut_file_upload_module_hygiene_source`、`ut_dead_wrapper_and_helper_removed_source` | source | `file_upload.rs` 生产段不含 OHOS `fn get_file_event_async(&self, parent_window_id: i32) -> Vec<PathBuf>` 及 `#[cfg_attr(not(test), allow(dead_code))]` 包装注释 |
| file-upload / 空选择为取消 | `ut_map_ohos_file_selection_matrix` | unit | `map_ohos_file_selection(&[]) == Ok(vec![])` |
| file-upload / 部分坏 URI 保留好路径 | `ut_map_ohos_file_selection_matrix` | unit | `["file://docs/a/b.txt", "file://media/x", "file://docs/c d.txt"]` → `Ok([PathBuf::from("/a/b.txt"), PathBuf::from("/c d.txt")])`，顺序保持，坏 URI warn |
| file-upload / 全部坏 URI 报错 | `ut_map_ohos_file_selection_matrix` | unit | `["file://media/x", "http://x"]` → `Err("OHOS file dialog failed: no selected file URI could be mapped to a path")` |
| file-upload / 选项与 picker 错误前缀 | `ut_try_get_file_event_error_prefixes_source` | source | `try_get_file_event_async` 含 `"invalid OHOS file dialog options: {error}"`、`"OHOS file dialog failed: {error}"`、`map_ohos_file_selection(&selection.files)`；不含内联 `filter_map` 丢弃逻辑 |
| global-shortcut / try_id 与 id 哨兵矩阵 | `ut_hotkey_try_id_and_sentinel` | unit | `"ctrl+a"`：`try_id()` 为 `Some(id)` 且 `id != 0`、`id() == id`；`Clear`：`try_id()==None`、`id()==0`；`parse_or_invalid("ctrl+notakey")`：`try_id()==None`、`id()==0`、`validate()` 为 `Err(HotKeyParseError("unsupported key 'notakey'"))`；0 修饰 `HotKey::new(None, Code::KeyA)`：`try_id()==None`、`id()==0`、`validate()` 为 `Err` 含 `"shortcut requires at least 1 modifier"`；3 修饰 `from_parts`：`try_id()==None`、`id()==0`、`validate()` 为 `Err` 含 `"shortcut supports at most 2 modifiers"` |
| global-shortcut / 加速键 hotkey_id 哨兵常量 | `ut_accelerator_hotkey_id_sentinel` | unit | `INVALID_HOTKEY_ID == 0`；`Clear` 的 `try_hotkey_id()==None`、`hotkey_id()==0`；零修饰 `Accelerator { modifiers: AcceleratorModifiers::default(), key: AcceleratorKey::Numpad5 }` 的 `try_hotkey_id()==Some(2108)`、`hotkey_id()==2108`；`Accelerator::parse("ctrl+numpad5")` 的 `try_hotkey_id()==Some(2108 | (1 << 16))`、`hotkey_id()==2108 | (1 << 16)`（与既有 `ut_clear_and_numpad5_do_not_share_hotkey_id` 共存） |
| global-shortcut / 无效快捷键注册/注销被拒绝 | `ut_validated_shortcut_id_rejects_invalid`、`ut_hotkey_table_register_rejects_invalid_without_backend_call`、`ut_hotkey_table_unregister_hotkey_rejects_invalid` | unit | `validated_shortcut_id("ctrl+shift+a")` 为 `Ok(id)` 且 `id != 0`；`Clear` → `Err(Unsupported)` 含 `"Clear"`/`"2108"`；非法载体 → `Err(HotKeyParseError)`；`HotkeyTable::register(Clear)` 返回 `Err(Unsupported)`、mock backend `register` 调用 0 次、`contains(0)==false`；`unregister_hotkey(&Clear)` 返回 `Err(Unsupported)`、backend `release` 0 次 |
| global-shortcut / unregister_all 跳过无效项继续并返回首个错误 | `ut_unregister_all_hotkeys_continues_past_invalid`、`ut_unregister_all_hotkeys_returns_first_error_in_input_order` | unit | 注册 `ctrl+a`、`ctrl+b` 后以 `[ctrl+a, Clear, ctrl+b]` 调用：返回 `Err(Unsupported)` 含 `Clear`，两合法项均被 release 且移除（release 调用 2 次）；`[未注册合法快捷键, Clear]` 返回首个错误 `NotRegistered(id)`；`[Clear, 非法载体]` 返回首个错误 `Unsupported` 含 `Clear` |
| global-shortcut / add_shortcut 校验先于 id 查找 | `ut_shortcut_registry_validates_before_id_lookup_source` | source | `add_shortcut` OHOS 分支在 `shortcuts.get_mut` 之前调用 `validated_shortcut_id(&hotkey)`；`GlobalHotKeyManager::unregister_all` 调用 `unregister_all_hotkeys` 且不再 `map(HotKey::id)` |
| global-shortcut / parse_or_invalid 延迟校验与可见性 | `ut_parse_or_invalid_defers_validation` | unit + source | `parse_or_invalid("ctrl+notakey")` 返回可构造的 `HotKey`，`validate()` 为 `Err` 含 `"unsupported key 'notakey'"`，`try_id()==None`，`id()==0`；`parse_or_invalid("ctrl+a")` `validate()==Ok(())`；源码 `fn parse_or_invalid` 为 `pub(crate)` |
| system-integration / 启动期拆分 | `ut_deep_link_event_from_startup_splits_args`、`ut_deep_link_event_from_startup_missing_args`、`ut_want_parameter_conversion`、`ut_deep_link_event_is_send` | unit | 既有断言保持：`DeepLinkEvent.parameters` 不含 `dioxus.args`；缺失时 args `Ok(None)`；`DeepLinkEvent: Send`；启动事件经 `handle_ohos_deep_link` → `proxy.send_event(UserWindowEvent::OhosDeepLink(event))` 投递 |
| system-integration / 运行期无推送订阅限制 | `ut_deep_link_startup_only_docs_source` | source | `ipc.rs` 的 `OhosDeepLink` 文档含 `startup` 且不含 `runtime event`；`deep_link.rs` 文档含 `latest_uri` 与 `no runtime push subscription`/`plugin-deep-link` 限制说明；`launch_ohos.rs` 的 `OhosDeepLink(_)` 臂带注释说明已由 `app.tick`/`apply_event` 分发；`deep_link.rs` 生产段无 `send_event(UserWindowEvent::OhosDeepLink` |
| system-integration / 启发式正负例 | `read_permission_error_degrades_to_none`、`ut_clipboard_read_error_downcast_positive_and_negative`、`ut_201_requires_api13_context` | unit | 既有断言保持：`"native clipboard requires OpenHarmony API 13 or later (201)"→true`；`"authorization failed"`/`"native clipboard requires OpenHarmony API 18 (201)"`/`"authorization token missing"`→false；4 条权限正例 true |
| system-integration / 启发式边界 token 与大小写 | `ut_clipboard_read_error_degrades_boundary_tokens` | unit | 独立 token 口径（`api`+`13` 相邻或 `api13`）：`""`→false；`"2010"`→false；`"OpenHarmony API 130 (201)"`→false；`"OpenHarmony API 13 (201)"`→true；`"API-13 required (201)"`→true；`"API 13 without token"`→false；`"READ_PASTEBOARD"`→true；`"Permission Denied"`→true；`"authorization clipboard"`→true；`"authorization"`→false |
| launch-bootstrap / 反转义与跳过 | `ut_parse_env_file_unescapes_values`、`ut_parse_env_file_skips_comments_and_empty` | unit | 既有断言保持：`"# c\nA=a\\\\b\\nc\\rd\n\nB=2"` → `[("A","a\\b\nc\rd"),("B","2")]`；注释/空行/CRLF 跳过 |
| launch-bootstrap / 非法行与转义 | `ut_parse_env_file_rejects_missing_equals_and_bad_key`、`ut_parse_env_file_rejects_invalid_escape` | unit | 既有断言保持：`"NO_EQUALS"` 含 `"missing '='"`；`"1BAD=x"`/`"=x"` 含 `"invalid .env key"`；`"A=\\q"`/`"A=tail\\"` 含 `"invalid escape sequence"`；调用方 warn 并跳过 |
| launch-bootstrap / 读取与解析失败带路径且不记录值 | `ut_read_env_file_error_includes_path`、`ut_parse_env_file_error_includes_path`、`ut_load_debug_env_file_uses_helpers_source` | unit + source | 不可读/非法 UTF-8 临时文件：`read_env_file` 返回 `Err` 含 `failed to read the debug .env file '` 与完整路径；`parse_env_file_error(Path::new("/tmp/.env"), "bad") == "failed to parse the debug .env file '/tmp/.env': bad"`；`load_debug_env_file` 源码使用 `read_env_file`/`parse_env_file_error` 且不含值日志 |
| launch-bootstrap / 文件缺失与会话目录不可用静默降级 | `ut_read_env_file_missing_and_content`、`ut_load_debug_env_file_uses_helpers_source` | unit + source | 不存在路径 `read_env_file == Ok(None)`；合法临时文件返回 `Ok(Some(content))`；`load_debug_env_file` 源码：`Ok(None)` 分支无 `tracing::warn!`，session `None` 分支含 `tracing::debug!`，`Err(err)` 分支 `tracing::warn!("{err}")` |
| launch-bootstrap / 返回类型漂移消除 | `ut_launch_signatures_no_explicit_unit_and_non_ohos_bang_source` + `host-check.ps1` | source + cfg check | `launch_ohos.rs` 三个入口声明无 `-> ()` 且无 `-> !`；`launch.rs` 的 `launch_virtual_dom_blocking`/`launch_virtual_dom`/`launch` 声明为 `-> !`；OHOS 与 host 编译通过 |
| launch-bootstrap / NAPI 回调返回契约文档 | `ut_launch_ohos_docs_document_napi_contract_source` | source | `launch_ohos.rs` 生产段不含 `design D12`；文档含 `create_lifecycle_handle`（或 NAPI init 同步调用）与 `returns`/`return unit`；`packages/dioxus/src/launch.rs` 的 `launch` 文档含 OHOS 返回模型说明 |
| launch-bootstrap / OHOS 菜单栏初始化失败返回 Err | `ut_menu_bar_error_messages`、`ut_init_menu_bar_result_and_propagation_source` | unit + source | `menu_bar_window_error("boom") == "failed to initialize the OHOS menu bar: boom"`；`menu_bar_spawn_error("boom") == "failed to spawn the OHOS menu init thread: boom"`；OHOS `init_menu_bar` 返回 `Result<(), String>` 并对 window_key/spawn 失败返回对应 `Err`；异步失败仍 `tracing::error!("failed to set the OHOS menu bar: {err}")` |
| launch-bootstrap / 桌面 Windows/Linux 初始化失败返回 Err 不 panic | `ut_init_menu_bar_desktop_error_mapping_source` | source | `desktop_platforms::init_menu_bar` 返回 `Result<(), String>`；Windows 分支含 `init_for_hwnd` + `map_err` + `"failed to initialize the Windows menu bar: {err}"`，Linux 分支含 `init_for_gtk_window` + `map_err` + `"failed to initialize the GTK menu bar: {err}"`，不含 `.unwrap()`；macOS 返回 `Ok(())` |
| launch-bootstrap / 窗口创建传播菜单栏错误 | `ut_init_menu_bar_result_and_propagation_source` | source | `webview.rs` 生产段含 `init_menu_bar(menu, &window)` 且以 `map_err`/`?` 传播（含 `"failed to initialize the menu bar: {err}"`）；不再有忽略返回值的裸调用 |
| launch-bootstrap / 异步设置菜单栏失败仍记录日志 | `ut_init_menu_bar_result_and_propagation_source` | source | OHOS `init_menu_bar` 线程闭包含 `tracing::error!("failed to set the OHOS menu bar: {err}")`；函数文档说明非阻塞初始化无法传播异步失败 |
| dioxus-facade / 解析地址存在时格式化 | `ut_server_url_from_devserver_matrix` | unit | `Some("192.168.1.5:9123".parse())` → `"http://192.168.1.5:9123"`；`Some("[::1]:8080".parse())` → `"http://[::1]:8080"`；`Some("127.0.0.1:8080".parse())` → `"http://127.0.0.1:8080"` |
| dioxus-facade / 地址缺失时回退 | `ut_server_url_from_devserver_matrix` | unit | `None` → `"http://127.0.0.1:8080"` |
| dioxus-facade / 未启用 cli-config 的 env 回退组合 | `ut_server_url_from_env_matrix` | unit | `(Some("10.0.0.2"), Some("9000"))` → `"http://10.0.0.2:9000"`；`(Some("10.0.0.2"), None)` → `"http://10.0.0.2:8080"`；`(None, Some("9000"))` → `"http://127.0.0.1:9000"`；`(None, None)` → `"http://127.0.0.1:8080"` |
| dioxus-facade / 非回环地址保留 | `ut_resolve_devserver_url_env_combinations` | unit + env | 串行互斥锁保护并恢复 env：`DIOXUS_DEVSERVER_IP=0.0.0.0`、`DIOXUS_DEVSERVER_PORT=9123` → `resolve_devserver_url()=="http://0.0.0.0:9123"`（cli-config 启用时走 `devserver_raw_addr()`）；仅 IP 或仅 PORT → `"http://127.0.0.1:8080"`；均未设 → `"http://127.0.0.1:8080"` |
| dioxus-facade / Cargo.toml 注释准确 | `ut_dioxus_cargo_desktop_feature_comment_source` | source | `packages/dioxus/Cargo.toml` 注释含 `non-OHOS`、`no cfg guard`/`without a cfg guard`、`mobile`、`default`、`--no-default-features`、`tokio_runtime`；`desktop`/`mobile` feature 列表与目标依赖拆分未变 |

### 测试基础设施

- 使用各文件既有 `#[cfg(test)] mod tests`；不新增 crate 依赖。若 `dioxus-desktop` 已有 `tempfile` dev 依赖则复用，否则用 `std::env::temp_dir().join(format!("dioxus-ohos-{name}-{pid}-{counter}"))` 并在测试结束清理（helper 放测试模块内）。
- 源码断言统一用 `include_str!("...")` + `split("#[cfg(test)]").next()` 取生产段，断言关键调用/常量/文案/禁止字符串；对 `packages/dioxus/Cargo.toml` 用 `include_str!("../Cargo.toml")`。
- 环境变量测试（`resolve_devserver_url`）使用静态 `Mutex` 串行化，保存并恢复 `DIOXUS_DEVSERVER_IP`/`DIOXUS_DEVSERVER_PORT`（含 `remove_var` 恢复未设置状态），避免并行测试污染；edition 2021 下 `std::env::set_var`/`remove_var` 为安全函数，集中在 `DevserverEnvGuard`（`set`/`Drop`，Drop 在持有 `ENV_LOCK` 期间执行）并注释调用方需持有 `ENV_LOCK`。
- `append_ohos_file_entries` 测试用 `std::env::temp_dir()` 临时文件（可读）与不存在的唯一路径（不可读），测试后删除临时文件。
- `DesktopFileData` metadata 测试用临时文件内容 `b"hello"` 与 `std::fs::metadata` 对照；缺失路径用唯一不存在路径。
- OHOS cfg 代码由 `scripts/host-check.ps1` 的 `runner ohos target` 检查编译；执行前加载 `env.ps1` 并设置 `DIOXUS_OHOS_ABILITY_SRC`；同一时刻仅运行一条 cargo/dx 命令。
- 覆盖率使用 llvm-cov 增量报告（基线 `9ab671110`），排除 `#[cfg(test)]` 模块与 host 单测不可执行分支（OHOS cfg 字段、真实窗口/WebView 事件循环路径、原生菜单初始化、阻塞式 launch 入口，清单见上）。

## Task Signals
tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
