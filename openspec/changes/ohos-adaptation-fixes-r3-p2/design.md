# Design: ohos-adaptation-fixes-r3-p2

## Context

本 phase 是 roadmap `ohos-adaptation-fixes-r3-master` 的 Phase 2（主仓桌面/资源/FFI/示例修复）。基线为 tag `ohos-baseline-p9`（`f4419d25a`）。上游依据为 `review-report/ohos-adaptation-gap-audit-round3.md` 的 §3（桌面 API）、§4（资源/FFI/subsecond）、§2 中 desktop/examples 项、§7 零消费方，以及 §8 中归属 p2 的两项无法判定项（仅核实记录，见 D16）。

基线源码现状与关键锚点（均已在基线源码核对）：

- `packages/desktop/src/query.rs`：`QueryEntry { channel_sender, return_sender: Option<oneshot::Sender<Result<Value, String>>>, owner: Option<Owner> }`；`QueryResultData` serde tag `method`（`return` / `return_error` / `send` / `drop`）；`QueryEngine::send(&self, QueryResult)`。`app.rs::handle_query_msg`（约 476-486 行）在 `serde_json::from_value::<QueryResult>(msg.params())` 失败时直接 `return`，等待方永久挂起。
- `packages/desktop/src/shortcut.rs`：`ohos_model`（`#[cfg(any(test, target_env = "ohos"))]`）含纯逻辑；`ohos_runtime::MonitorBackend` 的 `monitors: HashMap<u32, MonitorEntry>`，`release` 先 `monitors.remove(&id)` 再 `monitor.unregister()`；失败时 `register_monitor` 回滚，回滚失败只记 `tracing::error!` 且表项已丢失。`HotkeyError::Backend { code: Option<u32>, message: String }`。
- `packages/desktop/src/default_icon.rs`：`load_image_from_memory` / `load_image_from_path` 返回 `(Vec<u8>, u32, u32)`；三处 `path(path, size)`（托盘图标/菜单图标/`Icon`）忽略 `size`。
- `packages/desktop/src/events.rs`：`SerializedHtmlEventConverter` 的 21 个方法均为 `event.downcast::<T>().cloned().unwrap().into()`；Drag/Form/Mounted 使用 Desktop 类型（`DesktopFileDragEvent` / `DesktopFormData` / `MountedData`），其余 18 个使用 `Serialized*Data`。
- `packages/desktop/src/file_dialog.rs`：`validate` 按序拒绝 `parent_window_id < 0`、`OpenFolder && allow_many`、`SaveFile && allow_many`、非 SaveFile 的 `suggested_name`、空白 `suggested_name`、空白 filter pattern、含分隔符 pattern、空白 filter name、空白 `default_location`；`plugin_parent_window_id(options) -> Option<i64>`（`(id >= 0).then_some(id)`）；`accept_to_filters` 位于本文件（`Filters::from_str` + `as_extensions`）；`imp::show` 在 `options.validate()` 后调 `super::plugin_parent_window_id(&options).ok_or_else(...)`。`file_upload.rs` 的 `Filters::{Extension(String), Mime(String), Audio, Video, Image}`，`as_extensions` 对 `Mime(_)` 返回 `vec![]`。
- `packages/desktop/src/url.rs`：`validate_url` 校验 scheme 字母开头 + 字母数字与 `+ - .`、remainder 非空、无空白；`open_url` 校验后 OHOS `imp::open_validated_url` 内部再次 `validate_url`；`open_url_detached(url) -> Result<(), String>` 在 OHOS spawn 线程名 `dioxus-open-url` 运行 `futures::executor::block_on(open_url(url))`（重复校验）并仅日志；非 OHOS `webbrowser::open`。调用方 `app.rs`（约 428 行）与 `webview.rs`（约 473 行）均 `if let Err(err) = open_url_detached(...)`。
- `packages/desktop/src/launch_ohos.rs`：`launch_virtual_dom_blocking` 约 246 行 `let app = Box::leak(Box::new(app));`，约 271 行有 `UserWindowEvent::Shutdown => ...` arm。`ipc.rs` 的 `UserWindowEvent::Shutdown` 无条件编译。`launch.rs` 保留 `Shutdown` arm。`Cargo.toml` 的 `signal-hook` 位于 `[target.'cfg(unix)'.dependencies]`。
- `packages/desktop/src/{webview.rs,document.rs,element.rs,protocol.rs,desktop_context.rs}`：`handle_event` 使用 `try_handle_event(request).expect("Writing bodies to succeed")`；`handle_html_event` 使用 `desktop_context.upgrade().unwrap()`；`document.rs::eval` 使用 `upgrade().expect(...)`，`DesktopEvaluator { query: Query<Value> }`；`element.rs` 的 `scripted_getter!` / `scroll_to` / `scroll` / `set_focus` 使用 `upgrade().expect(...)` 与 `serde_json::to_string(...).expect(...)`，`DesktopQueryError` 为私有枚举（仅 `FailedToQuery`）；`protocol.rs` 使用 `Response::builder().body(...).unwrap()` 与 `index.find("</head>").expect` / `find("</body>").expect`；`desktop_context.rs::new_window` 使用 `send_event(NewWindow).unwrap()`，`close` / `close_window` 使用 `let _ = send_event(...)`。
- `packages/desktop/src/window_ops.rs`：`SubWindowConfig.background_color: Option<u32>` 已由 `background_color_argb` 产出 ARGB；`webview.rs::normalize_ohos_child_config`（cfg OHOS）构建 `WindowBuilder` 时未调用 `with_background_color`。tao 的 `RGBA = (u8, u8, u8, u8)`，`WindowBuilder::with_background_color` 位于 `deps-tauri3/tao/src/window.rs:661`（只读）。
- 零消费方：`config.rs` 的 `Config::pre_rendered`（约 70 行）与 `resource_dir`（约 72 行）字段、`with_resource_directory`（约 205 行）与 `with_prerendered`（约 239 行）；`file_upload.rs:557` 的 `pub struct DesktopDataTransfer {}`（`lib.rs` 无导出）；`UserWindowEvent::Shutdown` 在 OHOS 无构造方。
- `packages/asset-resolver/src/native.rs`：`resolve_native_asset_path` 用 `to_ohos_load_asset(path).is_some()` 做存在性判断，从而 `ohos_resource::read_rawfile` 打开并读取整个 rawfile；`to_ohos_load_asset` 内联了 percent decode + 路径归一化 + debug override（`.exists()`）+ `read_rawfile`。
- `packages/subsecond/subsecond/src/lib.rs`：`aslr_reference` 调 `runtime_anchor_and_main_addresses()`；OHOS 版本仍调用 `current_process_symbol_address(anchor_symbol_for(false))` 查询不存在的 `main`；`anchor_offset` 对 `link_time == 0 || runtime < link_time` 返回 `InvalidAnchor`。
- `packages/manganis/manganis-macro/src/ffi.rs` 已有 `ForeignType`（`Bool`、`I8..I64`、`U8..U64`、`F32`、`F64`、`String`、`StrRef`、`Option(Box)`、`Result(Box, Box)`、`OpaqueRef(Ident)`、`Unit`）与 `from_type` / `to_rust_type`；`ffi/ohos.rs` 的 `validate_function` 仅接受 `String`/`&str` 参数与 `String`/`()` 返回，`argument_type_tokens` 仅 `String`/`StrRef` 否则 `()`，`return_type_tokens` 仅 `String`/`Unit`。`manganis/src/ohos.rs` 提供 `FfiInvoker`、`json_escape`、`json_string_array`、`invoke_plugin_method`。`packages/cli/assets/ohos/ffi/ffi_registry.ets` 含 `export interface FfiPluginProvider { invoke(method: string, args: string[]): string; }`、`registerFfiProvider`、`invokeFfiProvider`；`ManganisFfiPlugin.ets` 固定 `std.string` 请求/响应、`JSON.parse`、`Array.isArray`、`typeof arg !== "string"`；`plugins.ets` 为 `// Generated by dx. Do not edit.\nexport {};\n`。`examples/ohos/ohos-ffi-demo/src/ohos/Index.ets` 的 `echo` 返回 `` `echo:${args[0]}` ``，依赖 `String` 参数保持原始文本。
- 示例/测试载体：`examples/ohos/example-ohos-runner/src/tests/menu.rs` 的 `simulate_click` fallback 在 OHOS 缺 `autotest` 时返回 `"menu.simulate_click requires the autotest feature"`、非 OHOS 返回 `"menu simulate click requires OHOS"`；`visible` 真实实现为 `#[cfg(target_env = "ohos")]`（无 autotest 门控），fallback 仅 `#[cfg(not(target_env = "ohos"))]` 返回 `"ohos only"`；`tray.rs` 的 `add` fallback 在 OHOS 返回 `"tray.add requires the autotest feature"`、非 OHOS 返回 `"ohos only"`。`views/manual.rs` 顶部文案含 `notes/manual-tests-ohos.md`，fallback 为 `p { "非 OHOS 构建：手动面板在设备上可用。" }`，真实面板 cfg 为 `all(target_env = "ohos", any(feature = "mobile", feature = "desktop"))`。`examples/08-apis/notification.rs` fallback（cfg `not(all(target_env = "ohos", any(mobile, desktop)))`）显示 `"System notifications are only available on OpenHarmony."`。`examples/08-apis/multiwindow.rs:33` 为 `window.new_window(VirtualDom::new(popup), cfg);` 丢弃返回值。`scripts/ohos/scan-release-hooks.ps1` 禁止 release 产物含 `simulate_menu_click` / `query_menu_items` / `query_statusbar_items` / `DIOXUS_AUTOTEST` 等符号与 `autotest` feature，因此 menu/tray hooks 的 `cfg(all(target_env = "ohos", feature = "autotest"))` 门控不得解除。
- 文档：`packages/cli-config/src/lib.rs:325-330` 的 `ohos_session_cache_dir` 注释裸引用 `notes/manual-tests-ohos.md`（该文件位于工作区外 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`）；`README.md` 无仓外 `deps-tauri3` 路径依赖说明，多个 `Cargo.toml` 使用 `../deps-tauri3/...` 路径依赖。

文件归属与交接约束：

- p2 只修改 roadmap Phase 2 列出的文件：`packages/desktop/**`、`packages/asset-resolver/src/native.rs`、`packages/subsecond/subsecond/src/lib.rs`、`packages/manganis/manganis-macro/src/{ffi.rs,ffi/ohos.rs}`、`packages/manganis/manganis/src/{ohos.rs,lib.rs}`、`examples/ohos/example-ohos-runner/**`、`examples/08-apis/{multiwindow.rs,notification.rs}`、`packages/cli-config/src/lib.rs`（注释引用）、`packages/cli/assets/ohos/ffi/{ffi_registry.ets,ManganisFfiPlugin.ets,plugins.ets}`、`packages/cli/src/build/ohos_ffi.rs`（仅 FFI 类型校验与模板契约联动）、`README.md`。
- 不修改 p1 拥有的 `packages/cli/src/build/{builder.rs,request.rs,ohos_deploy.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、`packages/cli/src/cli/ohos_scaffold.rs`、`packages/cli/src/serve/runner.rs`、`scripts/**`、`examples/ohos/hello-ohos/**`；不修改 `deps-tauri3/**`（p3）。
- p2 对 `deps-tauri3/tao` 的 `WindowBuilder::with_background_color` 与 wry JS 桥只读依赖；p3 必须保持这些公开接口/行为兼容（roadmap 交接接口 2/3）。
- 本设计阶段不运行任何 cargo/dx 构建命令；实现阶段的测试命令须先检查 `Get-Process cargo,rustc,link` 空闲且任何时刻只运行一条。

## Goals / Non-Goals

### Goals

1. 桌面 API 错误路径可观测且不静默吞错：`QueryResult` 反序列化失败按 id 回错；`MonitorBackend::release` 失败回滚且状态一致；`url::open_url_detached` 错误可等待返回；关闭/新建窗口事件发送结果被处理。
2. 消除报告点名的 panic 面：`events.rs` 21 处 downcast `unwrap`、`webview.rs` / `document.rs` / `element.rs` / `protocol.rs` 的 `expect` / `unwrap`。
3. 补齐缺失行为：托盘/菜单/窗口图标按请求尺寸缩放；`OpenFolder` + `allow_many` 与 MIME 过滤器映射；子窗口背景色透传到 `WindowBuilder`；ArkTS FFI 类型扩展。
4. 清理零消费方与死代码：`Config::pre_rendered` / `resource_dir`、`DesktopDataTransfer`、OHOS `Shutdown` 分支、`launch_ohos` 的 `Box::leak`、`signal-hook` cfg 收窄。
5. 性能/平台正确性：asset-resolver 存在性检查不读整文件；subsecond OHOS 不查询 `main`。
6. 示例/测试载体/文档一致：runner skip 原因与 manual/notification 文案准确；多窗口示例消费上下文；悬空 notes 引用与仓外路径依赖文档化。
7. 每个新行为有 host UT，host 可插桩新增/修改生产行 llvm-cov 增量覆盖率 ≥80%。

### Non-Goals

- 不修改 `deps-tauri3/**`（wry/tao/ability 修复归 p3）；不修改 p1 的 CLI 构建链文件。
- 不解除 runner menu/tray 的 `autotest` release 安全门控（release hook 扫描禁止相关符号）。
- 不修改 §8 无法判定项：`app.rs` hot-patch 同步锁、`examples/08-apis/custom_menu.rs` eprintln（仅在本文件记录核实结论）。
- 不实现 FFI 任意自定义类型/结构体/枚举、`&str` 返回、嵌套 `Option<Option<T>>` / `Result<Result<..>>` 或 ArkTS 侧类型自动生成。
- 不修复 `manganis` README doctest 既有欠债（测试命令使用 `--lib --tests`）。
- 不改 `packages/html` 的事件数据结构；不在 p2 新增全局 panic hook。

## Decisions

### D1: `QueryResult` 解析失败按 id 向等待方返回错误

- `packages/desktop/src/query.rs`：
  - 新增 `pub(crate) fn parse_query_result(value: serde_json::Value) -> Result<QueryResult, String>`：`serde_json::from_value::<QueryResult>(value).map_err(|err| err.to_string())`。
  - 新增 `pub(crate) fn query_result_id(value: &serde_json::Value) -> Option<usize>`：`value.get("id")?.as_u64().and_then(|id| usize::try_from(id).ok())`。
  - 新增 `pub(crate) fn fail(&self, id: usize, error: String)`（`QueryEngine` 方法）：若存在该 id 的 `QueryEntry` 且 `return_sender.take()` 为 `Some(sender)`，发送 `Err(error)`；若不存在或 sender 已无则 `tracing::debug!("no pending query {id} to fail")`，不 panic。
  - 新增 `pub(crate) fn handle_query_result(engine: &QueryEngine, value: serde_json::Value)`：先 `let id = query_result_id(&value);` 再 `parse_query_result(value)`；`Ok(result)` → `engine.send(result)`；`Err(err)` → 若 `id` 为 `Some(id)` 则 `engine.fail(id, format!("Invalid query result: {err}"))`，否则 `tracing::warn!("invalid query result without id: {err}")`。先取 id 使 `value` 可被 `parse_query_result` 按值消费。
- `packages/desktop/src/app.rs::handle_query_msg`：保留窗口查找 `let Some(view) = self.webviews.get(&id) else { return; };`，将解析与派发改为 `crate::query::handle_query_result(&view.desktop_context.query, msg.params());`。
- 备选：解析失败直接回固定错误响应给 webview——拒绝，等待方是 Rust `QueryEngine`，且 IPC 是单向 `IpcMessage`，必须按 id 唤醒等待方。

### D2: `MonitorBackend::release` 失败回滚与状态一致

- `packages/desktop/src/shortcut.rs` 的 `ohos_model`（host 可编译）新增泛型纯逻辑：
  - `pub(crate) struct PendingMonitor<M, S> { pub monitor: Option<M>, pub spec: S }`
  - `pub(crate) fn release_entry_with_rollback<M, S, E, RE, F, G, H>(entries: &mut HashMap<u32, PendingMonitor<M, S>>, id: u32, unregister: F, restore: G, map_error: H) -> Result<(), HotkeyError>`，约束 `F: FnOnce(M) -> Result<(), E>`、`G: FnMut(u32, &S) -> Result<M, RE>`、`H: FnOnce(E) -> HotkeyError`、`RE: fmt::Display`。
  - 语义：
    1. `entries.remove(&id)` 为 `None` → `Err(HotkeyError::NotRegistered(id))`。
    2. 取出 `PendingMonitor { monitor, spec }`；若 `monitor` 为 `None`（上次回滚失败残留），先 `restore(id, &spec)`：`Ok(monitor)` 继续注销；`Err(err)` → 回插 `PendingMonitor { monitor: None, spec }`，返回 `HotkeyError::Backend { code: None, message: format!("failed to restore OHOS hotkey monitor {id}: {err}") }`。
    3. 调用 `unregister(monitor)`：`Ok(())` → `Ok(())`（条目已移除）；`Err(err)` → `let mapped = map_error(err)`，再 `restore(id, &spec)`：
       - `Ok(monitor)` → 回插 `PendingMonitor { monitor: Some(monitor), spec }`，返回 `Err(mapped)`；
       - `Err(restore_err)` → `tracing::error!("failed to restore OHOS hotkey monitor {id} after release failure: {restore_err}")`，回插 `PendingMonitor { monitor: None, spec }`（保留可重试条目），返回 `Err(mapped)`。
- `ohos_runtime::MonitorBackend` 的 `monitors` 改为 `HashMap<u32, PendingMonitor<HotkeyMonitor, HotkeySpec>>`，`register` 插入 `PendingMonitor { monitor: Some(monitor), spec }`；`release` 委托 `release_entry_with_rollback(&mut self.monitors, id, HotkeyMonitor::unregister, |id, spec| register_monitor(id, spec), |err| hotkey_error_from_failure(failure_from_input_error(err)))`。`HotkeyMonitor::unregister(self)` 消费 self，符合 `FnOnce(M)`。
- 备选：仅日志不保留条目——拒绝，会重现表/monitor 失配；在 `ohos_runtime` 内直接测试——拒绝，OHOS-only 代码 host 不可插桩。

### D3: 图标按请求尺寸缩放

- `packages/desktop/src/default_icon.rs` 新增纯 helper：
  ```rust
  fn resize_rgba_image(
      image: image::RgbaImage,
      size: Option<(u32, u32)>,
  ) -> anyhow::Result<(Vec<u8>, u32, u32)>
  ```
  - `None` → 返回 `(image.into_raw(), image.width(), image.height())`（原尺寸）。
  - `Some((w, h))`：`w == 0 || h == 0` → `anyhow::bail!("icon size must be non-zero")`；否则 `let resized = image::imageops::resize(&image, w, h, image::imageops::FilterType::Lanczos3); Ok((resized.into_raw(), w, h))`。
- `load_image_from_path(path, size)` 改为读取文件 → `image::load_from_memory(&bytes)?.to_rgba8()` → `resize_rgba_image(img, size)`；`load_image_from_memory` 无 `size` 参数保持原样。三处 `path<P>(path, size)`（托盘图标、菜单图标、`Icon`）改为调用 `load_image_from_path(path, size)`。
- 备选：用 `image::DynamicImage::resize` 返回 `ImageResult` 再映射错误——可用，但 `resize_rgba_image` 显式处理零尺寸避免 `image` 内部 panic/空图。

### D4: `events.rs` downcast 去 `unwrap` 的本地默认事件

- `packages/desktop/src/events.rs` 新增私有 `mod fallback`（同文件内，不拆文件）：
  - `struct FallbackEventData;` 实现 `SerializedHtmlEventConverter` 21 个方法所需的全部公开 trait（以 `packages/html` 当前定义为准，不新增 trait）：
    - `InteractionLocation`：`client_coordinates()`、`screen_coordinates()`、`page_coordinates()` 均返回 `Point2D::new(0.0, 0.0)`（`ClientPoint` / `ScreenPoint` / `PagePoint` 分别为 `Point2D<f64, *Space>`）。
    - `InteractionElementOffset`：`element_coordinates() -> Point2D::new(0.0, 0.0)`（`ElementPoint`）。
    - `ModifiersInteraction`：`modifiers() -> Modifiers::default()`。
    - `PointerInteraction`：`trigger_button() -> None`、`held_buttons() -> MouseButtonSet::empty()`（`EnumSet<MouseButton>`）。
    - `HasPointerData`：`pointer_id() -> 0`、`width()/height() -> 0.0`、`pressure()/tangential_pressure() -> 0.0`、`tilt_x()/tilt_y()/twist() -> 0`、`pointer_type() -> String::new()`、`is_primary() -> false`、`as_any() -> &dyn Any` 返回 `self`。
    - `HasMouseData`：`as_any()`。
    - `HasFileData`：`files() -> Vec<FileData>::new()`。
    - `HasDataTransferData`：`data_transfer() -> DataTransfer::new(SerializedDataTransfer { items: vec![], files: vec![], effect_allowed: "all".into(), drop_effect: "none".into() })`。
    - `HasDragData`：`as_any()`（继承 `HasMouseData + HasFileData + HasDataTransferData` 的方法）。
    - `HasWheelData`：`delta() -> WheelDelta::Pixels(PixelsVector3D::new(0.0, 0.0, 0.0))`、`as_any()`。
    - `HasKeyboardData`：`key() -> Key::Unidentified`、`code() -> Code::Unidentified`、`location() -> Location::Standard`、`is_auto_repeating() -> false`、`is_composing() -> false`、`as_any()`。
    - `HasTouchData`：`touches()/touches_changed()/target_touches() -> Vec<TouchPoint>::new()`、`as_any()`。
    - `HasScrollData`：`as_any()`、`scroll_top()/scroll_left() -> 0.0`、`scroll_width()/scroll_height()/client_width()/client_height() -> 0`。
    - `HasAnimationData`：`animation_name()/pseudo_element() -> String::new()`、`elapsed_time() -> 0.0`、`as_any()`。
    - `HasTransitionData`：`property_name()/pseudo_element() -> String::new()`、`elapsed_time() -> 0.0`、`as_any()`。
    - `HasCompositionData`：`data() -> String::new()`、`as_any()`。
    - `HasImageData`：`load_error() -> false`、`as_any()`。
    - `HasFormData`：`value() -> String::new()`、`valid() -> false`、`values() -> Vec::new()`、`as_any()`（继承 `HasFileData` 的 `files()`）。
    - `HasResizeData`：`as_any()`（使用 trait 默认 `get_border_box_size()` / `get_content_box_size()`）。
    - `HasVisibleData`：`as_any()`（使用 trait 默认 `get_bounding_client_rect()` 等）。
    - `HasCancelData` / `HasClipboardData` / `HasFocusData` / `HasMediaData` / `HasSelectionData` / `HasToggleData`：仅 `as_any()`。
  - 21 个 `convert_*` 统一改为：
    ```rust
    match event.downcast::<T>().cloned() {
        Some(data) => data.into(),
        None => {
            tracing::warn!("failed to downcast event data; using default event");
            <fallback>
        }
    }
    ```
    其中 `T` 与 `<fallback>` 按方法：
    - 18 个使用 `Serialized*Data` 的方法：`T` 为对应 `Serialized*Data`，`<fallback>` 为 `FallbackEventData.into()`。
    - `Drag`：`T = DesktopFileDragEvent`，`<fallback> = FallbackEventData.into()`。
    - `Form`：`T = DesktopFormData`，`<fallback> = DesktopFormData::new(Vec::new()).into()`（`valid() == true`、`value() == ""`、`values() == []`）。
    - `Mounted`：`T = MountedData`，`<fallback> = MountedData::new(()).into()`。
- 备选：尝试 `serde_json::from_value` 解析参数为默认 Serialized 数据——拒绝，失败时无法无 panic 构造且多数字段私有；改 `packages/html`——不在 p2 文件归属。

### D5: 文件对话框允许目录多选、MIME 映射与父窗口单次映射

- `packages/desktop/src/file_upload.rs`：
  - 新增 `pub(crate) fn mime_to_extensions(mime: &str) -> &'static [&'static str]`：`let mime = mime.trim(); let mime = mime.split(';').next().unwrap_or(mime).trim().to_ascii_lowercase();` 然后查表；表（完整常量集合，逐值测试）：

    | MIME（小写、无参数） | 扩展名 |
    |---|---|
    | `text/plain` | `["txt"]` |
    | `text/html` | `["html", "htm"]` |
    | `text/css` | `["css"]` |
    | `text/csv` | `["csv"]` |
    | `text/xml` | `["xml"]` |
    | `application/xml` | `["xml"]` |
    | `application/json` | `["json"]` |
    | `application/pdf` | `["pdf"]` |
    | `application/zip` | `["zip"]` |
    | `application/gzip` | `["gz"]` |
    | `application/rtf` | `["rtf"]` |
    | `image/png` | `["png"]` |
    | `image/jpeg` | `["jpg", "jpeg"]` |
    | `image/gif` | `["gif"]` |
    | `image/webp` | `["webp"]` |
    | `image/svg+xml` | `["svg"]` |
    | `image/bmp` | `["bmp"]` |
    | `image/x-icon` | `["ico"]` |
    | `audio/mpeg` | `["mp3"]` |
    | `audio/wav` | `["wav"]` |
    | `audio/x-wav` | `["wav"]` |
    | `audio/ogg` | `["ogg"]` |
    | `video/mp4` | `["mp4"]` |
    | `video/webm` | `["webm"]` |
    | 其他 | `&[]` |

  - `Filters::as_extensions`：`Mime(mime)` 返回 `mime_to_extensions(mime).to_vec()`；`Extension(ext)` 仍 `[ext]`；`Audio` 仍 `["mp3", "wav", "ogg"]`；`Video` 仍 `["mp4", "webm"]`；`Image` 仍 `["png", "jpg", "jpeg", "gif", "webp"]`。
- `packages/desktop/src/file_dialog.rs`：
  - `accept_to_filters`：对每个 `part`，`Filters::from_str(part)` 后若为 `Filters::Mime(mime)` 且 `mime_to_extensions(mime).is_empty()`，执行 `tracing::warn!("unsupported MIME type '{mime}' in accept filter; omitting"); continue;`；其余沿用 `filter.as_extensions()` 去重与 `Files` 名称构造（已知 MIME 经 `as_extensions` 得到扩展名）。
  - `FileDialogOptions::validate` 删除 `OpenFolder && allow_many` 拒绝分支；保留 `SaveFile && allow_many` → `Err("save-file dialogs do not support allow_many")`；`parent_window_id < 0` → `Err("parent_window_id must not be negative")` 保持不变。
  - `plugin_parent_window_id(options: &FileDialogOptions) -> i64 { i64::from(options.parent_window_id) }`（保留 `#[cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]`），不再做 `Option` 包装与负值判断。
  - `imp::show`：`options.validate().map_err(anyhow::Error::msg)?;` 后 `let parent_window_id = super::plugin_parent_window_id(&options);`，删除 `ok_or_else(...)` 复检。
  - 文档注释：`FileDialogOptions::allow_many` 改为「not valid for save dialogs」；`get_file_event_async` 删除「invalid folder/multi combinations are rejected」表述（改为「open-folder with allow_many is forwarded; save-file with allow_many is rejected」）。
- 测试更新/新增：
  - `file_upload.rs`：`ut_mime_to_extensions_table`（24 项逐值正例 + `"application/x-unknown"` 空切片负例）、`ut_mime_to_extensions_normalizes_case_and_parameters`（`"Image/PNG; charset=utf-8"` → `["png"]`）、`ut_mime_to_extensions_unknown_is_empty`（`"application/x-unknown"` → `&[]`）。
  - `file_dialog.rs`：`folder_with_allow_many_is_rejected` 改为 `ut_open_folder_with_allow_many_validates`（`OpenFolder` + `allow_many=true` → `Ok(())`；`SaveFile` + `allow_many=true` → `Err("save-file dialogs do not support allow_many")`）；`mime_only_accept_yields_no_filter` 改为 `mime_only_accept_maps_to_extensions`（`"image/png,text/plain"` → `[FileDialogFilter { name: Some("Files"), pattern: "png;txt" }]`；`None` / `Some("")` → 空）；`accept_maps_to_suffix_filter` 保持（`.png,image/*` → `png;jpg;jpeg;gif;webp`；`.txt,text/plain` → `txt`）；新增 `ut_accept_to_filters_maps_mime_and_skips_unknown`（`.txt,application/x-unknown` → `txt`；`application/x-unknown` → 空）；`ut_plugin_parent_window_id_maps_non_negative_and_negative` 更新为 `ut_plugin_parent_window_id_maps_ids`（`0` → `0`、`42` → `42`、`-1` → `-1`）；`negative_parent_window_is_rejected` 保留（`-1` → `Err("parent_window_id must not be negative")`）。

### D6: URL 单次校验与 `DetachedUrlTask`

- `packages/desktop/src/url.rs`：
  - `imp::open_validated_url` 删除内部 `validate_url(&url)` 与 import；doc 注明「调用方 MUST 已校验」。
  - 新增 `pub struct DetachedUrlTask { receiver: futures_channel::oneshot::Receiver<Result<(), String>> }`：
    - `impl Future for DetachedUrlTask { type Output = Result<(), String>; }`：`Pin::new(&mut self.receiver).poll(cx)`；`Poll::Ready(Ok(result))` → `Poll::Ready(result)`；`Poll::Ready(Err(_))` → `Poll::Ready(Err("URL open task was canceled".into()))`；`Poll::Pending` → `Poll::Pending`。
    - `pub async fn wait(self) -> Result<(), String> { self.await }`。
    - `pub(crate) fn completed(result: Result<(), String>) -> Self`：创建 `futures_channel::oneshot::channel()`，`let _ = tx.send(result);`，返回 receiver 包装。
    - `pub(crate) fn spawn_with_handle<F>(f: F) -> Result<(Self, std::thread::JoinHandle<()>), String> where F: FnOnce() -> Result<(), String> + Send + 'static`：创建 channel；`std::thread::Builder::new().name("dioxus-open-url".into()).spawn(move || { let result = f(); if let Err(err) = &result { tracing::error!("failed to open URL: {err}"); } let _ = tx.send(result); })`；spawn `Err(err)` → `Err(format!("failed to spawn URL thread: {err}"))`；成功 → `Ok((Self { receiver: rx }, handle))`。
    - `pub(crate) fn spawn<F>(f: F) -> Self where F: FnOnce() -> Result<(), String> + Send + 'static`：`match Self::spawn_with_handle(f) { Ok((task, _handle)) => task, Err(err) => Self::completed(Err(err)) }`；加 `#[cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]`。
  - `pub fn open_url_detached(url: impl Into<String>) -> Result<DetachedUrlTask, String>`：
    - `let url = url.into(); validate_url(&url)?;`
    - OHOS：`Ok(DetachedUrlTask::spawn(move || futures::executor::block_on(imp::open_validated_url(url)).map_err(|err| err.to_string())))`。
    - 非 OHOS：`Ok(DetachedUrlTask::completed(webbrowser::open(&url).map(|_| ()).map_err(|err| err.to_string())))`。
  - `DetachedUrlTask` 不加 `#[must_use]`；调用方 `app.rs` / `webview.rs` 保持 `if let Err(err) = open_url_detached(...)`（同步校验错误仍日志；返回的 task 未等待时 drop 不影响已启动线程）。
- 测试：`ut_open_url_detached_rejects_invalid_url_before_dispatch`（非法列表 `["", "example.com", "https:", "https://exa mple.com", " https://x"]` 均同步 `Err`）；`ut_detached_url_task_completed_ok_and_err`（`completed(Ok(()))` → `Ok(())`；`completed(Err("boom"))` → `Err("boom")`）；`ut_detached_url_task_spawn_reports_result`（`spawn_with_handle(|| Ok(()))` join 后 poll → `Ok(())`；`spawn_with_handle(|| Err("boom".into()))` join 后 poll → `Err("boom")`；线程名为 `dioxus-open-url`）；`ut_detached_url_task_canceled_is_err`（手动 channel drop sender 后 poll → `Err` 含 `canceled`）。`spawn` 线程创建失败分支为防御性不可达（见不可达分支清单）。
- 备选：`open_url_detached` 返回 `JoinHandle`——无法承载 OHOS 线程内错误且非 OHOS 同步结果不统一；保留 `()` 并加日志——不满足「错误可返回」。

### D7: `launch_ohos` 不泄漏 `App`、OHOS 不编译 `Shutdown`、`signal-hook` 收窄

- `packages/desktop/src/launch_ohos.rs::launch_virtual_dom_blocking`：
  - `let (event_loop, mut app) = App::new(...);` 删除 `let app = Box::leak(Box::new(app));`。
  - `event_loop.run(move |event, event_loop_target, control_flow| { ... app.tick(...); ... })`：闭包直接拥有 `app`；删除 `UserWindowEvent::Shutdown => ...` arm；`App` 随闭包在事件循环结束时 drop。
- `packages/desktop/src/ipc.rs`：`UserWindowEvent::Shutdown` 变体加 `#[cfg(not(target_env = "ohos"))]`；所有 `match` 的 `Shutdown` arm 同步加 `#[cfg(not(target_env = "ohos"))]`（`launch.rs:45` 保留，`launch_ohos.rs:271` 删除）。`app.rs:805` 的 `Shutdown` 构造位于 cfg 非 OHOS 的 `connect_preserve_window_state_handler` 内。
- `packages/desktop/Cargo.toml`：`[target.'cfg(unix)'.dependencies] signal-hook` 改为 `[target.'cfg(all(unix, not(target_env = "ohos")))'.dependencies]`。
- 测试：`ipc::tests::ut_non_ohos_shutdown_variant_exists`（host cfg 下构造 `UserWindowEvent::Shutdown`）；静态检查 `launch_ohos.rs` 无 `Box::leak` 且无 `Shutdown` arm、`Cargo.toml` cfg 行匹配。
- 备选：保留 `Shutdown` 变体仅删除 OHOS arm——拒绝，变体仍为死代码且枚举匹配需 `_ =>` 掩盖；`launch_ohos` 用 `Arc<Mutex<App>>`——不必要且引入锁。

### D8: 桌面 panic 面卫生（webview / document / element / protocol / desktop_context / window_ops）

- `packages/desktop/src/webview.rs`：
  - 新增 `fn event_response_from(result: Result<Vec<u8>, serde_json::Error>) -> wry::http::Response<Vec<u8>>`：`Ok(body)` → `wry::http::Response::new(body)`；`Err(err)` → `tracing::error!("failed to handle webview event: {err}"); let mut response = wry::http::Response::new(Vec::new()); *response.status_mut() = wry::http::StatusCode::INTERNAL_SERVER_ERROR; response`。
  - `handle_event`：`let response = event_response_from(self.try_handle_event(request)); responder.respond(response);`。
  - 新增 `fn resolve_webview_context(desktop_context: Option<&std::rc::Weak<DesktopContext>>) -> Option<DesktopContext>`：`let weak = desktop_context?; weak.upgrade()`（`desktop_context` 字段为 `Rc<OnceCell<WeakDesktopContext>>`，调用处传 `self.desktop_context.get()`）。
  - `handle_html_event`：`let Some(desktop_context) = resolve_webview_context(self.desktop_context.get()) else { tracing::warn!("webview context dropped before handling HTML event"); return Default::default(); };`（返回 `SynchronousEventResponse::default()`，`preventDefault = false`；`HtmlEvent` 无 `Default`）。
  - `normalize_ohos_child_config`（cfg OHOS）：构建 `WindowBuilder` 后，若 `let Some(rgba) = crate::window_ops::ohos_child_background_rgba(&mapped)` 则 `builder = builder.with_background_color(rgba);`（tao `RGBA = (u8, u8, u8, u8)`，只读依赖）。
- `packages/desktop/src/document.rs`：
  - `DesktopDocument` 新增 `failed_evaluators: Rc<RefCell<Vec<Owner>>>`（`new` 初始化为空）。
  - `DesktopDocument::eval`：`let Some(desktop_context) = self.desktop_ctx.upgrade() else { tracing::warn!("document context dropped before eval"); let (evaluator, owner) = DesktopEvaluator::failed_boxed("window closed"); self.failed_evaluators.borrow_mut().push(owner); return Eval::new(evaluator); };`；正常路径保持 `DesktopEvaluator::create(...)`。
  - `DesktopEvaluator` 状态改为 `enum EvaluatorState { Live(Query<Value>), Failed(String) }`；新增 `fn failed(reason: impl Into<String>) -> Self`（构造 `EvaluatorState::Failed`）与 `fn failed_boxed(reason: impl Into<String>) -> (GenerationalBox<Box<dyn Evaluator>>, Owner)`（`UnsyncStorage::owner()` + `insert(Box::new(Self::failed(reason)) as Box<dyn Evaluator>)`，返回 `(boxed, owner)`）；`Failed(reason)` 时 `poll_join` / `poll_recv` 返回 `Poll::Ready(Err(EvalError::Communication(reason.clone())))`，`send` 返回 `Err(EvalError::Communication(reason.clone()))`。
- `packages/desktop/src/element.rs`：
  - `DesktopQueryError` 新增 `Closed`（Display `"Window is no longer available"`）与 `Serialize(String)`（Display `"Failed to serialize query result: {0}"`），保留 `FailedToQuery`（`"Failed to query the element"`）。
  - 新增 `fn ready_query_error<T: 'static>(err: DesktopQueryError) -> Pin<Box<dyn futures_util::Future<Output = MountedResult<T>>>>`：`Box::pin(std::future::ready(Err(MountedError::OperationFailed(Box::new(err)))))`。
  - `scripted_getter!` 生成方法：`let Some(webview) = self.webview.upgrade() else { return ready_query_error(DesktopQueryError::Closed); };`；`scroll_to` / `scroll` / `set_focus` 同样处理 upgrade 失败，并在 `serde_json::to_string(...)` 失败时返回 `ready_query_error(DesktopQueryError::Serialize(err.to_string()))`。
- `packages/desktop/src/protocol.rs`：
  - 新增 `fn error_response(status: u16, body: Vec<u8>) -> Response<Vec<u8>>`：`let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR); let mut response = Response::new(body); *response.status_mut() = status; response`。
  - 新增 `fn inject_before_tag(index: &mut String, tag: &str, insertion: &str) -> bool`：`if let Some(pos) = index.find(tag) { index.insert_str(pos, insertion); true } else { tracing::warn!("custom index missing {tag}; skipping injection"); false }`。
  - asset 失败响应改为 `error_response(500, String::from("Failed to serve asset").into_bytes())`；`index_request` 的两处 `find(...).expect(...)` 改为 `inject_before_tag(&mut index, "</head>", ...)` 与 `inject_before_tag(&mut index, "</body>", ...)`（返回 false 继续返回 index 响应），index 响应改为 `let mut response = Response::new(index.into_bytes()); response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8")); Some(response)`。
- `packages/desktop/src/desktop_context.rs`：
  - 新增 `pub(crate) fn report_send_event(result: Result<(), impl fmt::Display>, action: &str) -> bool`：`Ok(()) => true`；`Err(err) => { tracing::error!("failed to {action}: {err}"); false }`。
  - 新增 `fn dispatch_new_window<W>(send_result: Result<(), impl fmt::Display>, window: W, push: impl FnOnce(W)) -> bool`：`let sent = report_send_event(send_result, "create window"); if sent { push(window); } sent`（失败时 `window` 被 drop，`PendingDesktopContext` 的 sender 丢弃 → `resolve()` 得 `Err(Canceled)`）。
  - `new_window`：`let (window, context) = PendingWebview::new(dom, cfg); let send_result = self.shared.proxy.send_event(UserWindowEvent::NewWindow).map_err(|err| format!("{err:?}")); dispatch_new_window(send_result, window, |window| self.shared.pending_webviews.borrow_mut().push(window)); context`。
  - `close` / `close_window`：`let _ = report_send_event(self.shared.proxy.send_event(UserWindowEvent::CloseWindow { window_id }).map_err(|err| format!("{err:?}")), "close window");`。
- `packages/desktop/src/window_ops.rs`：
  - 新增 `pub(crate) fn argb_to_rgba(argb: u32) -> (u8, u8, u8, u8)`：`a = (argb >> 24) as u8; r = ((argb >> 16) & 0xFF) as u8; g = ((argb >> 8) & 0xFF) as u8; b = (argb & 0xFF) as u8; (r, g, b, a)`。
  - 新增 `pub(crate) fn ohos_child_background_rgba(cfg: &SubWindowConfig) -> Option<(u8, u8, u8, u8)> { cfg.background_color.map(argb_to_rgba) }`。
- 测试：
  - `webview::tests::ut_event_response_from_ok_and_err`（`Ok(b"ok".to_vec())` → 200 + body `"ok"`；`serde_json::from_str::<i32>("x").unwrap_err()` → 500 + 空 body）；`webview::tests::ut_handle_html_event_dropped_context_returns_default`（`VirtualDom::new(|| None).runtime()` + `EditWebsocket::start().create_queue()` 构造 `WebviewEdits::new`，`set_desktop_context(Rc::new(OnceCell::from(std::rc::Weak::new())))`，调用 `handle_html_event(&HtmlEvent { element: ElementId(0), name: "click".into(), bubbles: false, data: EventData::Mounted })`，`serde_json::to_value(response)["preventDefault"] == false`）。
  - `document::tests::ut_eval_failed_evaluator_returns_err`（`DesktopEvaluator::failed("window closed")` 的 `poll_join` / `send` / `poll_recv` 均 `Err(EvalError::Communication)` 含 `"window closed"`；`DesktopDocument { desktop_ctx: Weak::new(), failed_evaluators: Default::default() }.eval("1".into()).join::<serde_json::Value>().now_or_never()` → `Some(Err(EvalError::Communication))` 含 `"window closed"`）。
  - `element::tests::ut_closed_context_queries_return_err`（`DesktopElement { id: ElementId(0), webview: Weak::new(), query: QueryEngine::default() }` 对 `get_scroll_offset()` / `get_scroll_size()` / `get_client_rect()` / `scroll_to(ScrollToOptions::default())` / `scroll(PixelsVector2D::new(0.0, 0.0), ScrollBehavior::Smooth)` / `set_focus(true)` 经 `now_or_never()` 得 `Some(Err(MountedError::OperationFailed(_)))`，Display 含 `"no longer available"`）；`element::tests::ut_serialize_error_maps_to_operation_failed`（`DesktopQueryError::Serialize("x".into()).to_string()` 含 `"Failed to serialize"`）。
  - `protocol::tests::ut_inject_before_tag_found_and_missing`（`"<head></head>"` 注入 `"<script></script>"` → true 且 `"<head><script></script></head>"`；`"<body></body>"` 注入 head 内容 → false 且不变）；`protocol::tests::ut_error_response_sets_status`（`error_response(500, b"err".to_vec())` → 500 + `b"err"`；`error_response(99, b"x".to_vec())` → 500 + `b"x"`（http crate 合法范围 100..=999，99 触发回退）。
  - `desktop_context::tests::ut_report_send_event_ok_and_err`（`report_send_event(Ok(()), "x") == true`；`report_send_event(Err("boom"), "x") == false`）；`ut_dispatch_new_window_success_and_failure`（成功 push 一次且返回 true；失败未 push 且 Drop 计数为 1）；`ut_new_window_send_failure_cancels_pending`（`PendingWebview::new(VirtualDom::new(|| None), Config::default())` + `dispatch_new_window(Err("boom"), window, |_| panic!("must not push"))` + `poll_once(pending.resolve())` → `Err(Canceled)`）。
  - `window_ops::tests::ut_argb_to_rgba_components`（`0xC8FF8000` → `(255, 128, 0, 200)`；`0` → `(0, 0, 0, 0)`；`0xFF112233` → `(17, 34, 51, 255)`）；`ut_ohos_child_background_rgba_variants`（`transparent = true` 映射 `background_color = Some(0)` → `Some((0, 0, 0, 0))`；未设背景色 → `None`）。

### D9: 零消费方清理（BREAKING）

- `packages/desktop/src/config.rs`：删除 `Config::pre_rendered`、`Config::resource_dir` 字段、初始化与 `with_resource_directory`、`with_prerendered` 方法。
- `packages/desktop/src/file_upload.rs`：删除 `pub struct DesktopDataTransfer {}`（`lib.rs` 无导出，不改 `lib.rs`）。
- 静态验证：`rg "pre_rendered|resource_dir|with_resource_directory|with_prerendered|DesktopDataTransfer" packages examples` 无命中；`cargo check` / `clippy -D warnings` 无 dead_code。

### D10: asset-resolver 存在性检查不读整文件

- `packages/asset-resolver/src/native.rs`：
  - 新增非 cfg 纯 helper：
    - `pub(crate) fn normalize_ohos_asset_path(filepath: &str) -> Option<String>`：`percent_encoding::percent_decode_str(filepath).decode_utf8().ok()?.replace('\\', "/")` → `trim()` → `trim_start_matches("/assets/")` → `trim_start_matches('/')` → 空或 `ends_with('/')` 返回 `None`，否则 `Some(String)`（与原 `to_ohos_load_asset` 逻辑逐行等价）。
    - `pub(crate) fn find_rawfile_candidate(normalized: &str, contains: impl Fn(&str) -> bool) -> Option<String>`：按顺序检查 `[normalized.to_string(), format!("assets/{normalized}")]`，返回首个 `contains(c)` 为真的候选。
  - `ohos_resource` 新增 `pub fn rawfile_exists(normalized: &str) -> bool`：取 provider manager（`PROVIDER` + `READ_LOCK`）；`let Ok(raw_dir) = manager.open_dir("", true) else { return false; };` `find_rawfile_candidate(normalized, |candidate| raw_dir.files.contains_key(candidate)).is_some()`（不调用 `open_file64` / `file_size` / `read`）。`read_rawfile` 改用 `find_rawfile_candidate` 选择候选后保持原读取流程。
  - 新增 `#[cfg(target_env = "ohos")] fn to_ohos_load_asset_exists(filepath: &str) -> bool`：`let Some(normalized) = normalize_ohos_asset_path(filepath) else { return false; };`；`#[cfg(debug_assertions)]` 下若 `dioxus_cli_config::ohos_asset_override_dir().join(&normalized).is_file()` 返回 true；否则 `ohos_resource::rawfile_exists(&normalized)`。
  - `to_ohos_load_asset` 复用 `normalize_ohos_asset_path`，debug override 改用 `.is_file()` 后读取，否则 `read_rawfile`。
  - `resolve_native_asset_path` 的 OHOS 分支改调 `to_ohos_load_asset_exists(path)`；`resolve_native_asset` / `resolve_asset` 的读取仍用 `to_ohos_load_asset(path)`。
- 测试：`ut_normalize_ohos_asset_path_variants`（`"/assets/img/logo.png"`、`"\\assets\\img\\logo.png"`、`"/img/logo.png"`、`"img/logo.png"` 均 `Some("img/logo.png")`；`" "`、`"/"`、`"dir/"`、`"%FF"` 均 `None`）；`ut_find_rawfile_candidate_selection`（contains `{"assets/img.png"}` → `Some("assets/img.png")`；`{"img.png"}` → `Some("img.png")`；空 → `None`）；静态检查 `rawfile_exists` 函数体不含 `open_file64` / `file_size` / `read`。
- 备选：给 `ResourceManager` 增加 `exists` API——在 `deps-tauri3`（p3），p2 不修改；`open_dir` 已提供 `files` 元数据。

### D11: subsecond OHOS 锚点惰性选择

- `packages/subsecond/subsecond/src/lib.rs`：
  - 新增 `pub(crate) fn aslr_reference_with<A, M>(is_ohos: bool, anchor: A, main: M) -> usize where A: FnOnce() -> usize, M: FnOnce() -> usize`：`if is_ohos { anchor() } else { main() }`（惰性，未选闭包不调用）；加 `#[cfg_attr(target_family = "wasm", allow(dead_code))]`。
  - 新增 `#[cfg(all(not(target_family = "wasm"), target_env = "ohos"))] fn runtime_anchor_address() -> usize { __dioxus_subsecond_anchor as usize }` 与 `#[cfg(all(not(target_family = "wasm"), not(target_env = "ohos")))] fn runtime_anchor_address() -> usize { unreachable!("anchor address is only queried on OHOS") }`。
  - 新增 `#[cfg(all(not(target_family = "wasm"), target_env = "ohos"))] fn runtime_main_address() -> usize { unreachable!("main address is only queried on non-OHOS") }` 与 `#[cfg(all(not(target_family = "wasm"), not(target_env = "ohos")))] fn runtime_main_address() -> usize { current_process_symbol_address(anchor_symbol_for(false)) }`。
  - `aslr_reference()`（非 wasm）：`aslr_reference_with(cfg!(target_env = "ohos"), runtime_anchor_address, runtime_main_address)`；wasm 保持 `return 0`。
  - 删除 `aslr_reference_for` 与 `runtime_anchor_and_main_addresses`；`current_process_symbol_address` cfg 改为 `all(not(target_env = "ohos"), not(target_family = "wasm"))`；`anchor_symbol_for` 与 `OHOS_ANCHOR_SYMBOL` 保留（测试/CLI 使用）。
- 测试：`subsecond_aslr_reference_selection` 更新为惰性 panic 闭包断言：`aslr_reference_with(true, || 0x2000, || panic!("main must not be queried on OHOS")) == 0x2000`；`aslr_reference_with(false, || panic!("anchor must not be queried on non-OHOS"), || 0x1000) == 0x1000`；保留 `subsecond_anchor_symbol_and_offset`（`anchor_symbol_for(true) == b"__dioxus_subsecond_anchor"`、`false == b"main"`、`anchor_offset(0x2000, 0x1000) == Ok(0x1000)`）与 `subsecond_anchor_offset_invalid`（含 `anchor_offset(0x1000, 0x2000)` 与 `anchor_offset(0x1000, 0)` 均 `InvalidAnchor`）。

### D12: ArkTS FFI 类型扩展（运行时 + 宏 + 模板契约）

- 支持类型集合（宏校验逐值判定）：
  - 参数：`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、`u64`、`f32`、`f64`、`String`、`&str`、`Option<T>`（`T` ∈ `bool`/整数/浮点/`String`；不含 `&str`）。
  - 返回：`()`、`bool`、`i8..i64`、`u8..u64`、`f32`、`f64`、`String`、`Option<T>`（`T` ∈ `bool`/整数/浮点/`String`）、`Result<T, String>`（`T` ∈ 上述非 `Result` 返回类型，含 `Option<..>`；不嵌套 `Result`）。
  - 其他类型（`Vec<u8>` 参数、`Option<&str>` 参数、`&str` 返回、`Result<i32, i64>`、`Result<Result<i32, String>, String>`、`Option<Option<i32>>`）在宏校验阶段报错 `Unsupported ArkTS argument type: {ty}` / `Unsupported ArkTS return type: {ty}`。
- 线协议（每个参数/返回值均为 `string[]` 中一个字符串；`String`/`&str` 参数保持原始文本，不 JSON 加引号，以兼容 `echo:${args[0]}`）：
  - 参数编码（`OhosFfiEncode`）：
    - `bool` → `"true"` / `"false"`；
    - 整数 → 十进制（含负号）；
    - 浮点 → Rust `to_string()`；非有限值定义为 `"NaN"`、`"inf"`、`"-inf"`；
    - `String` / `&str` → 原样；
    - `Option<T>`：`None` → `"null"`；`Some(v)` → 若 `T` 为 `String` 则 `format!("\"{}\"", json_escape(v))`（JSON 字符串字面量，与 `None` 的 `"null"` 及标量文本无歧义）；若 `T` 为标量则与 `T` 的标量文本相同。
  - 返回值解码（`OhosFfiDecode`）：
    - `()` → 忽略返回文本，`Ok(())`；
    - `bool` → 仅接受 `"true"` / `"false"`，否则 `Err("invalid bool: {raw}")`；
    - 整数 → `raw.parse::<T>()`，错误 `Err("invalid {type}: {err}")`；
    - 浮点 → `"NaN"` / `"inf"` / `"-inf"` 映射非有限值，否则 `raw.parse::<T>()`，错误 `Err("invalid {type}: {err}")`；
    - `String` → 原样返回 `Ok(raw.to_string())`（不去引号，保持现有 `String` 返回兼容）；
    - `Option<T>` → `"null"` → `Ok(None)`；否则 `Ok(Some(T::decode_ohos_ffi_option(raw)?))`：`T == String` 要求首尾 `"` 并 `json_unescape` 内部（非法 → `Err("invalid JSON string: {err}")`）；`T` 为标量则按标量文本解码；
    - `Result<T, String>`：Rust 侧 `invoke_plugin_method` 的 `Err(msg)` → 直接 `Err(msg)`；`Ok(raw)` → 解码 `T` 得到 `Ok(v)`（ArkTS provider 以 throw 表达错误）。
  - 运行时 trait（`packages/manganis/manganis/src/ohos.rs`，公开并文档化）：
    ```rust
    pub trait OhosFfiEncode { fn encode_ohos_ffi(&self) -> String; }
    pub trait OhosFfiOptionEncode { fn encode_ohos_ffi_option(&self) -> String; }
    pub trait OhosFfiDecode: Sized { fn decode_ohos_ffi(raw: &str) -> Result<Self, String>; }
    pub trait OhosFfiOptionDecode: Sized { fn decode_ohos_ffi_option(raw: &str) -> Result<Self, String>; }
    ```
    - 标量 `bool` / `i8` / `i16` / `i32` / `i64` / `u8` / `u16` / `u32` / `u64` / `f32` / `f64`：四个 trait 均实现；浮点 `encode_ohos_ffi` 与 `encode_ohos_ffi_option` 对 `is_nan()` → `"NaN"`、`is_infinite()` 且正 → `"inf"`、负 → `"-inf"`，否则 `to_string()`；`decode_ohos_ffi` 与 `decode_ohos_ffi_option` 同样映射后 `parse`。
    - `String`：四个 trait 均实现；`encode_ohos_ffi` 原样；`encode_ohos_ffi_option` 为 `format!("\"{}\"", json_escape(v))`；`decode_ohos_ffi` 原样 `Ok(raw.to_string())`；`decode_ohos_ffi_option` 要求 `raw` 首尾 `"` 且长度 ≥ 2，去引号后 `json_unescape`。
    - `str`：仅 `OhosFfiEncode`（unsized）；`encode_ohos_ffi` 原样 `self.to_string()`。
    - `Option<T>`：`impl<T: OhosFfiOptionEncode> OhosFfiEncode for Option<T>`（`None` → `"null"`，`Some(v)` → `v.encode_ohos_ffi_option()`）；`impl<T: OhosFfiOptionDecode> OhosFfiDecode for Option<T>`（`"null"` → `Ok(None)`，否则 `Ok(Some(T::decode_ohos_ffi_option(raw)?))`）。
    - `()`：`impl OhosFfiDecode for () { fn decode_ohos_ffi(_raw: &str) -> Result<(), String> { Ok(()) } }`。
  - `pub fn json_unescape(input: &str) -> Result<String, String>`（输入不含外层引号）：处理 `\"`、`\\`、`\/`、`\b`、`\f`、`\n`、`\r`、`\t`、`\uXXXX`（支持代理对组合为单个 char；孤立代理返回 `Err`；非法 hex / 未知转义 / 尾随反斜杠 / 未转义 `"` 返回 `Err`）。
- `packages/manganis/manganis-macro/src/ffi/ohos.rs`：
  - 新增校验 helper：`is_scalar(ty)`（`Bool`/`I8..I64`/`U8..U64`/`F32`/`F64`）、`is_option_inner(ty)`（`Bool`/整数/浮点/`String`）、`is_supported_argument(ty)`（标量/`String`/`StrRef`/`Option(inner)` 且 `is_option_inner`）、`is_supported_return_value(ty)`（`Unit`/标量/`String`/`Option(inner)` 且 `is_option_inner`）、`is_supported_return(ty)`（`Result(ok, err)` 且 `err == String` 且 `is_supported_return_value(ok)`，否则 `is_supported_return_value(ty)`）。
  - `validate_function`：参数按 `ForeignType::from_type` 解析，不满足 `is_supported_argument` → `Unsupported ArkTS argument type: {ty}`；返回不满足 `is_supported_return` → `Unsupported ArkTS return type: {ty}`；receiver 与插件名校验保持（`Unknown receiver type: Unknown`、`Invalid ArkTS plugin name`）。
  - `argument_type_tokens`：直接返回 `ty.to_rust_type()`（含 `bool`、`i32`、`&str`、`String`、`Option<String>` 等）。
  - `return_type_tokens`：`Unit` → `()`；`Result(ok, _)` → `ok.to_rust_type()`；其余 → `ty.to_rust_type()`。
  - `generate_function`：参数编码 `#arg_name` 为 `StrRef` 时用 `manganis::ohos::OhosFfiEncode::encode_ohos_ffi(#arg_name)`，其余用 `manganis::ohos::OhosFfiEncode::encode_ohos_ffi(&#arg_name)`；`let args: Vec<String> = vec![#(#arg_exprs),*];`；Unit 返回体保持 `invoke_plugin_method(#plugin_lit, #method_lit, &args).await?; Ok(())`；非 Unit 返回体改为 `let raw = invoke_plugin_method(#plugin_lit, #method_lit, &args).await?; manganis::ohos::OhosFfiDecode::decode_ohos_ffi(&raw)`（`?` 已把 bridge `Err(String)` 传播为 `Result<T, String>`）。
- 模板/契约：
  - `packages/cli/assets/ohos/ffi/ffi_registry.ets` 与 `ManganisFfiPlugin.ets`：保持 `std.string`、`args: string[]`、action `<plugin>.<method>` 与现有逻辑不变，仅在文件头注释写明线协议（标量文本、`String` 原样、`Option<String>` JSON 字符串、`null`、provider 以 throw 表达错误）。`plugins.ets` 不改（既有测试 `ohos_ffi_write_plugins_empty_default` 精确断言其内容）。
  - `packages/cli/src/build/ohos_ffi.rs`：仅补模块文档注释说明模板契约，不改生成逻辑。
  - `packages/cli/src/build/ohos_ffi/tests.rs`：新增 `ut_ffi_templates_contract` 断言 `ManganisFfiPlugin.ets` 含 `"std.string"`、`JSON.parse`、`Array.isArray`、`invokeFfiProvider`；`ffi_registry.ets` 含 `interface FfiPluginProvider` 与 `invoke(method: string, args: string[]): string`；`plugins.ets` 含 `export {};`。
- 测试：
  - `manganis/src/ohos/tests.rs`：`ut_ohos_ffi_encode_scalars`（`true` → `"true"`、`-42i32` → `"-42"`、`255u8` → `"255"`、`1.5f64` → `"1.5"`、`f64::NAN` → `"NaN"`、`f64::INFINITY` → `"inf"`、`f64::NEG_INFINITY` → `"-inf"`）；`ut_ohos_ffi_decode_scalars`（`"42"` → `42i32`、`"true"` → `true`、`"-42"` → `-42i32`、`"NaN"` → `f64::is_nan()`、`"inf"` → `f64::INFINITY`、`"-inf"` → `f64::NEG_INFINITY`）；`ut_ohos_ffi_option_string_json_roundtrip`（`Some("a\"b\n")` → `"\"a\\\"b\\n\""`、`None` → `"null"`、decode `"\"hi\""` → `Some("hi")`、`"null"` → `None`）；`ut_ohos_ffi_option_scalars`（`Some(7i32)` → `"7"`、`None` → `"null"`、decode `"7"` → `Some(7)`、`"true"` → `Some(true)`）；`ut_ohos_ffi_json_unescape`（`"a\\\"b\\n"` → `a"b\n`、`"\\u4f60\\u597d"` → `"你好"`）；`ut_ohos_ffi_decode_errors`（`"abc"` 为整数、`"true "` 为 bool、未闭合引号 `"\"hi"` 为 `Option<String>`、`"\\uD800"` 孤立代理、`"\\x"` 未知转义、尾随 `"\\"` 均 `Err`，不 panic）。
  - `manganis-macro/src/ffi/ohos/tests.rs`：`ohos_ffi_supports_scalar_and_option_args`、`ohos_ffi_supports_scalar_option_and_result_returns`、`ohos_ffi_rejects_invalid_types_and_names`（更新：参数 `Vec<u8>` / `Option<&str>`、返回 `&str` / `Result<i32, i64>`；保留 receiver `Unknown`、`_Echo`、`Café` 断言）、`ohos_ffi_rejects_nested_and_unsupported_types`（`Option<Option<i32>>`、`Result<Result<i32, String>, String>`）；既有 `ohos_ffi_generates_async_methods` 断言 `invoke_plugin_method ("echo" , "echo" , & args) . await` 仍为子串（新 token 为 `... . await ? ;`）；`ohos_ffi_generates_unit_return_method` 保持。

### D13: runner menu/tray skip 原因与 manual/notification 文案

- `examples/ohos/example-ohos-runner/src/tests/menu.rs` / `tray.rs`：
  - 保留真实实现 `#[cfg(all(target_env = "ohos", feature = "autotest"))]`（`menu.visible` 的真实实现为 `#[cfg(target_env = "ohos")]`，不改）与 fallback 分支；不解除 autotest gate（release hook 扫描禁止相关符号/feature）。
  - 新增始终编译的纯 helper（`tests/mod.rs` 中 `#[cfg(test)] mod skip_reason_checks` 可访问，放 `tests/menu.rs` / `tests/tray.rs` 顶层）：
    - `pub(crate) fn menu_simulate_click_skip_reason(is_ohos: bool, autotest: bool) -> &'static str`：`!is_ohos` → `"menu.simulate_click requires OHOS"`；`!autotest` → `"menu.simulate_click requires the autotest feature"`；否则 `""`。
    - `pub(crate) fn menu_visible_skip_reason(is_ohos: bool) -> &'static str`：`!is_ohos` → `"menu.visible requires OHOS"`；否则 `""`（真实实现无 autotest 门控）。
    - `pub(crate) fn tray_add_skip_reason(is_ohos: bool, autotest: bool) -> &'static str`：`!is_ohos` → `"tray.add requires OHOS"`；`!autotest` → `"tray.add requires the autotest feature"`；否则 `""`。
  - fallback 实现调用 helper：`menu.simulate_click` / `tray.add` 的 fallback cfg 为 `not(all(target_env = "ohos", feature = "autotest"))`，返回 `TestResult::Skip(menu_simulate_click_skip_reason(cfg!(target_env = "ohos"), cfg!(feature = "autotest")).to_string())`（`tray.add` 同理）；`menu.visible` 的 fallback cfg 保持 `not(target_env = "ohos")`，返回 `TestResult::Skip(menu_visible_skip_reason(cfg!(target_env = "ohos")).to_string())`。
- `examples/ohos/example-ohos-runner/src/views/manual.rs`：
  - 新增 `pub(crate) fn manual_panel_unavailable_message(is_ohos: bool, platform_feature: bool) -> &'static str`：`!is_ohos` → `"Manual panel is only available on OHOS device builds."`；`is_ohos && !platform_feature` → `"Manual panel is unavailable in this OHOS build; enable the `mobile` or `desktop` platform feature."`；否则 `""`。
  - fallback 调用 helper；顶部文案写明 `notes/manual-tests-ohos.md` 位于工作区外、不随仓库分发（不含个人绝对路径）。
- `examples/08-apis/notification.rs`：
  - 新增 `pub(crate) fn notification_unavailable_message(is_ohos: bool) -> &'static str`：`false` → `"System notifications are only available on OpenHarmony."`；`true` → `"System notifications are unavailable in this OHOS build; enable the `mobile` or `desktop` platform feature."`。
  - fallback（cfg `not(all(target_env = "ohos", any(feature = "mobile", feature = "desktop")))`）调用 `notification_unavailable_message(cfg!(target_env = "ohos"))`。
- 测试：
  - `tests/mod.rs` 的 `#[cfg(test)] mod skip_reason_checks`：`ut_menu_tray_skip_reasons`（`menu_simulate_click_skip_reason(false, false) == "menu.simulate_click requires OHOS"`、`(true, false) == "menu.simulate_click requires the autotest feature"`、`(true, true) == ""`；`menu_visible_skip_reason(false) == "menu.visible requires OHOS"`、`(true) == ""`；`tray_add_skip_reason` 三组合对应文案）；`ut_manual_panel_unavailable_message`（`(false, false)` / `(false, true)` 均为 `"Manual panel is only available on OHOS device builds."`；`(true, false)` 含 `mobile` 与 `desktop` 且不含 `非 OHOS`；`(true, true) == ""`）。
  - `examples/08-apis/notification.rs` 的 `#[cfg(test)] mod tests`：`ut_notification_unavailable_message`（`false` → 原文案；`true` 含 `unavailable`、`mobile`、`desktop`）。
- 备选：直接解除 autotest gate——被 release hook 扫描禁止（`simulate_menu_click` / `DIOXUS_AUTOTEST` / `autotest` feature），拒绝。

### D14: 多窗口示例消费 `PendingDesktopContext`

- `examples/08-apis/multiwindow.rs`：
  - `let pending = window.new_window(VirtualDom::new(popup), cfg);`
  - `spawn(async move { if let Err(err) = pending.resolve().await { dioxus::logger::tracing::warn!("failed to create popup window: {err}"); } });`（`spawn` 来自 dioxus prelude；`dioxus::logger::tracing::warn!` 在 `dioxus` 默认 `logger` feature 下可用）。

### D15: 文档引用与仓外路径依赖说明

- `packages/cli-config/src/lib.rs`（`ohos_session_cache_dir` 文档注释）：将裸引用改为「the manual verification notes live outside this workspace (`notes/manual-tests-ohos.md`, relative to the workspace root; not distributed with the repository)」；不含个人绝对路径（`D:\`、`C:\Users`、`/home/` 等）。
- `README.md`：新增小节说明 `dioxus-desktop`、`dioxus-asset-resolver` 等 crate 使用主仓外同级 checkout 的 `deps-tauri3` 路径依赖（`../deps-tauri3/...`），并给出可选覆盖方式（同级目录 checkout 或 Cargo `[patch]` / path override）；不复制个人绝对路径、不引用 `signing/`。
- 静态检查：`rg "notes/manual-tests-ohos.md" packages/cli-config/src/lib.rs` 命中且上下文含 `outside this workspace`；`rg "deps-tauri3" README.md` 命中且含 `../deps-tauri3`、sibling checkout、`[patch]`；`rg "D:\\\\|C:\\\\Users|/home/" README.md packages/cli-config/src/lib.rs` 无命中。

### D16: 记录的决策与非代码项（§8 record-only）

- **hot-patch 同步锁**（`packages/desktop/src/app.rs` 约 506-507 行）：现状仅在 `#[cfg(target_os = "android")]` 调用 `android_runtime_lock()`；OHOS 走 ArkWeb，热重载/Devtools 线程与 UI 线程的同步需求无法从仓内代码/文档判定（wry/ability 侧线程模型归 p3 且无证据要求主仓加锁）。核实结论：**保持不加锁，不修改**；如后续真机热重载出现竞态，由 p3/单独任务基于真机证据处理。记录于本 design.md。
- **custom_menu eprintln**（`examples/08-apis/custom_menu.rs` 约 88-92 行 `eprintln!("failed to install custom menu: {error}");`）：该文件不在 p2 文件范围（p2 仅 `multiwindow.rs` / `notification.rs`），且 OHOS 设备上 stderr 是否可见/应改用 hilog 无法从仓内判定。核实结论：**不修改**；如需要统一日志，由后续示例维护任务处理。记录于本 design.md。

### D17: 文件粒度与模块边界

- 不新增 crate；新增少量 `pub(crate)` helper 供 host UT。改动文件清单（生产 + 测试，不拆分既有文件以避免范围膨胀）：
  - desktop：`query.rs`、`app.rs`、`shortcut.rs`、`default_icon.rs`、`events.rs`、`file_upload.rs`、`file_dialog.rs`、`url.rs`、`launch_ohos.rs`、`ipc.rs`、`Cargo.toml`、`webview.rs`、`document.rs`、`element.rs`、`protocol.rs`、`desktop_context.rs`、`window_ops.rs`、`config.rs`。
  - asset-resolver：`native.rs`。
  - subsecond：`subsecond/src/lib.rs`。
  - manganis：`manganis/src/ohos.rs`、`manganis/src/ohos/tests.rs`；`manganis-macro/src/ffi/ohos.rs`、`manganis-macro/src/ffi/ohos/tests.rs`。
  - cli：`packages/cli/assets/ohos/ffi/ffi_registry.ets`、`packages/cli/assets/ohos/ffi/ManganisFfiPlugin.ets`、`packages/cli/src/build/ohos_ffi.rs`（仅文档注释）、`packages/cli/src/build/ohos_ffi/tests.rs`。
  - examples：`examples/ohos/example-ohos-runner/src/tests/menu.rs`、`tests/tray.rs`、`tests/mod.rs`、`views/manual.rs`、`examples/08-apis/notification.rs`、`examples/08-apis/multiwindow.rs`。
  - 文档：`packages/cli-config/src/lib.rs`（仅注释）、`README.md`。
  - 不修改：`packages/desktop/src/lib.rs`、`launch.rs`、`packages/manganis/manganis-macro/src/ffi.rs`、`packages/manganis/manganis/src/lib.rs`、`packages/cli/assets/ohos/ffi/plugins.ets`、`deps-tauri3/**`、p1 文件（见 Context）。
- 单函数 ≤150 行：fallback trait impl 按 trait 拆小函数；`release_entry_with_rollback` 约 45 行；`mime_to_extensions` 约 35 行；FFI trait impl 按类型小函数。

## Risks / Trade-offs

- **FFI 编码协议兼容性**：`String` 参数保持原始文本，而 `Option<String>` 使用 JSON 字符串字面量；ArkTS provider 若混用可能歧义，由类型签名在宏侧固定，模板注释与契约测试约束。第三方 ArkTS 插件需按新协议解析非 String 类型；`std.string` 传输与现有 demo 不受影响。
- **FFI 解码错误文本**：非法返回文本返回 `Err("invalid ...")`；ArkTS 侧若返回带引号的普通 String（如 `"abc"`）会被原样保留（String 返回不去引号）——与现有行为一致，但 `Option<String>` 的 Some 需要引号；由类型契约文档说明。
- **`events.rs` fallback**：依赖 `dioxus-html` 公开 trait 的当前方法集（D4 已逐 trait 列明）；实现时以只读 `packages/html` 编译验证，不得修改其接口。fallback 默认值使事件处理器收到零值事件而非跳过；warn 日志保证可观测。
- **`DetachedUrlTask` 签名 BREAKING**：`open_url_detached` 返回 `Result<DetachedUrlTask, String>`；仓库内调用方保持 `if let Err` 兼容；外部调用方需适配（roadmap 已列 BREAKING）。
- **`new_window` 顺序**：先构造 `PendingWebview`，再 `dispatch_new_window`（发送成功才 push）；`NewWindow` 事件不携带 id，靠共享队列顺序消费，失败时 drop window 使 `PendingDesktopContext` resolve `Err(Canceled)`。
- **`open_validated_url` 去除内部校验**：`rg "open_validated_url"` 确认仅 `open_url` / `open_url_detached` 调用，两者均先 `validate_url`。
- **runner 默认构建仍 Skip**：不解除 autotest gate，仅文案准确；SC4「不再恒 Skip（或明确说明并修复文案）」按后者满足，release 安全约束在 design 与 notes 说明。
- **覆盖率**：OHOS-only 代码（`launch_ohos.rs`、`ipc.rs` OHOS 分支、`imp::open_validated_url`、`normalize_ohos_child_config`、`ohos_resource::rawfile_exists`、`to_ohos_load_asset*`、`ohos_runtime::MonitorBackend` 适配、`ManganisFfiPlugin.ets` 运行路径）host 不可插桩；逻辑抽到非 cfg helper 覆盖可插桩行。不可达/防御分支见 Test Design 清单。

## Test Design

### 测试策略

- 所有 host 可编译的新逻辑抽为纯 helper 或 `#[cfg(any(test, target_env = "ohos"))]` 模型（沿用 `ohos_model` 模式）；OHOS-only 胶水仅做类型检查/静态检查。
- 异步测试沿用 `futures_util::task::noop_waker_ref` + 单次 poll（见 `desktop_context.rs` tests）；需要线程结果的先 join 再 poll。
- 测试命名 `ut_<behavior>`，文档注释 `# Brief` 说明期望来源（spec scenario）。
- 覆盖率统计：llvm-cov 仅统计 host 可插桩新增/修改生产行（排除 `#[cfg(test)]` 模块与测试文件）；目标 ≥80%。manganis 用 `--lib --tests`。
- 常量集合（MIME 表、FFI 支持类型、skip 文案）逐值正例 + 集合外负例。
- 测试命令单 filter（`cargo test` 只接受一个 TESTNAME）；包名：`dioxus-desktop`、`dioxus-asset-resolver`、`subsecond`、`manganis`、`manganis-macro`、`dioxus-cli-config`、`dioxus-cli`（bin `dx`）、`example-ohos-runner`、`dioxus-examples`。

### Spec Scenario → Test 映射

| # | Spec / Scenario | Test（文件::函数） | 期望值（来源） |
|---|---|---|---|
| 1 | `ohos-desktop-runtime-fixes` 非法 QueryResult 回错给等待方 | `packages/desktop/src/query.rs::ut_parse_query_result_and_id_extraction`、`ut_handle_query_result_invalid_with_and_without_id` | `{"id":7,"method":"bogus"}` → `parse_query_result` `Err`；`query_result_id == Some(7)`；挂起 id 7 经 `handle_query_result` 收到 `Err` 含 `Invalid query result`；`{"id":7,"data":{"method":"return","data":1}}` 为合法样例不触发失败 |
| 2 | `ohos-desktop-runtime-fixes` 无法提取 id 时记录告警不 panic | `packages/desktop/src/query.rs::ut_handle_query_result_invalid_with_and_without_id` | `{"method":"bogus"}` → `query_result_id == None`，`handle_query_result` 不 panic；其他 id 的挂起查询仍可收到结果 |
| 3 | `ohos-desktop-runtime-fixes` 注销成功移除条目 | `packages/desktop/src/shortcut.rs::ut_release_entry_with_rollback_success` | fake monitor/spec：unregister 返回 `Ok(())` → `Ok(())`，表中无该 id |
| 4 | `ohos-desktop-runtime-fixes` 注销失败且回滚成功恢复条目 | `packages/desktop/src/shortcut.rs::ut_release_entry_rollback_restores_monitor` | unregister `Err`、restore `Ok(m)` → 返回 mapped `Err`，表中为 `PendingMonitor { monitor: Some(m), spec }` |
| 5 | `ohos-desktop-runtime-fixes` 注销失败且回滚失败保留可重试条目 | `packages/desktop/src/shortcut.rs::ut_release_entry_rollback_failure_keeps_retryable_none` | unregister `Err`、restore `Err` → 返回 mapped `Err`，表中 `monitor: None` + 原 spec，不 panic |
| 6 | `ohos-desktop-runtime-fixes` 无 monitor 条目重试注销 | `packages/desktop/src/shortcut.rs::ut_release_entry_none_monitor_restores_and_releases`、`ut_release_entry_none_monitor_restore_failure` | `None` 条目 + restore `Ok(m)` + unregister `Ok` → `Ok(())` 表空；restore `Err` → 返回 `HotkeyError::Backend { code: None, message }` 含 `failed to restore`，表中保留 `None` + 原 spec |
| 7 | `ohos-desktop-runtime-fixes` 未知 id 返回 NotRegistered | `packages/desktop/src/shortcut.rs::ut_release_entry_unknown_id_not_registered` | 不存在的 id → `Err(HotkeyError::NotRegistered(id))` |
| 8 | `ohos-desktop-runtime-fixes` 指定尺寸缩放 | `packages/desktop/src/default_icon.rs::ut_resize_rgba_image_scales_to_requested_size` | 4×4 纯红 `RgbaImage::from_pixel(4, 4, Rgba([255, 0, 0, 255]))` + `Some((2, 2))` → 8 字节全 `[255,0,0,255]`，w=2、h=2 |
| 9 | `ohos-desktop-runtime-fixes` 未指定尺寸保留原图 | `packages/desktop/src/default_icon.rs::ut_resize_rgba_image_preserves_size_when_none` | 4×4 图像 + `None` → 16 字节原像素，w=4、h=4 |
| 10 | `ohos-desktop-runtime-fixes` 零尺寸被拒绝 | `packages/desktop/src/default_icon.rs::ut_resize_rgba_image_rejects_zero_dimension` | `Some((0, 2))` → `Err`，文本含 `icon size must be non-zero` |
| 11 | `ohos-desktop-runtime-fixes` 错误事件数据返回默认事件 | `packages/desktop/src/events.rs::ut_all_converters_fallback_on_mismatched_event` | 不匹配 `PlatformEventData` 调全部 21 个方法：无 panic；坐标 `Point2D::new(0.0,0.0)`、按钮集空、`Modifiers::default()`、`Key::Unidentified`、`Code::Unidentified`、`load_error false`、files/values 空、`value() == ""`、`valid() == false`（`FormData::valid()` 以 value 非空判定）、Mounted 默认 |
| 12 | `ohos-desktop-runtime-fixes` 正确数据正常转换 | `packages/desktop/src/events.rs::ut_converters_preserve_matching_serialized_data` | 匹配的 `SerializedMouseData::new` / `SerializedKeyboardData::new` / `DesktopFileDragEvent` / `DesktopFormData::new` 等经对应方法转换后坐标、按钮、文本、files 保留 |
| 13 | `ohos-desktop-runtime-fixes` 事件处理失败返回 500 | `packages/desktop/src/webview.rs::ut_event_response_from_ok_and_err` | `event_response_from(Ok(b"ok".to_vec()))` → 200 且 body `b"ok"`；`event_response_from(serde_json::from_str::<i32>("x").unwrap_err())` → 500 且空 body，不 panic |
| 14 | `ohos-desktop-runtime-fixes` 上下文关闭后返回默认事件 | `packages/desktop/src/webview.rs::ut_handle_html_event_dropped_context_returns_default` | `Weak::new()` 升级失败 → 返回 `SynchronousEventResponse::default()`，`serde_json::to_value` 中 `preventDefault == false`，不 panic |
| 15 | `ohos-desktop-runtime-fixes` 文档关闭后 eval 返回错误 | `packages/desktop/src/document.rs::ut_eval_failed_evaluator_returns_err` | `DesktopEvaluator::failed("window closed")` 的 `poll_join` / `send` / `poll_recv` 均 `Err(EvalError::Communication)` 含 `window closed`；`DesktopDocument` 关闭上下文 `eval(...).join().now_or_never()` → `Some(Err(EvalError::Communication))` 含 `window closed` |
| 16 | `ohos-desktop-runtime-fixes` 元素上下文关闭返回错误 | `packages/desktop/src/element.rs::ut_closed_context_queries_return_err` | `Weak::new()` 调 `get_scroll_offset` / `get_scroll_size` / `get_client_rect` / `scroll_to(ScrollToOptions::default())` / `scroll(PixelsVector2D::new(0.0, 0.0), ScrollBehavior::Smooth)` / `set_focus(true)` → `Some(Err(MountedError::OperationFailed(_)))`，Display 含 `no longer available` |
| 17 | `ohos-desktop-runtime-fixes` 序列化错误映射 | `packages/desktop/src/element.rs::ut_serialize_error_maps_to_operation_failed` | `DesktopQueryError::Serialize("x".into()).to_string()` 含 `Failed to serialize` |
| 18 | `ohos-desktop-runtime-fixes` 标签存在与缺失 | `packages/desktop/src/protocol.rs::ut_inject_before_tag_found_and_missing` | `"<head></head>"` + `"<script></script>"` → `true` 且 `"<head><script></script></head>"`；`"<body></body>"` + head 内容 → `false` 且字符串不变 |
| 19 | `ohos-desktop-runtime-fixes` 错误响应设置状态码 | `packages/desktop/src/protocol.rs::ut_error_response_sets_status` | `error_response(500, b"err".to_vec())` → status 500、body `b"err"`；`error_response(999, b"x".to_vec())` → status 500、body `b"x"` |
| 20 | `ohos-desktop-runtime-fixes` 事件发送结果报告 | `packages/desktop/src/desktop_context.rs::ut_report_send_event_ok_and_err` | `report_send_event(Ok(()), "x") == true`；`report_send_event(Err("boom"), "x") == false`，不 panic |
| 21 | `ohos-desktop-runtime-fixes` 新建窗口发送失败取消 pending | `packages/desktop/src/desktop_context.rs::ut_new_window_send_failure_cancels_pending`、`ut_dispatch_new_window_success_and_failure` | `dispatch_new_window(Err("boom"), window, push)` 不调用 push 且 drop window；`PendingWebview::new(VirtualDom::new(\|\| None), Config::default())` 的 pending `resolve()` 经 `poll_once` → `Err(Canceled)`；成功路径 push 一次且返回 true |
| 22 | `ohos-desktop-runtime-fixes` 符号与导出不存在 | 静态检查（`rg` 无 `pre_rendered`/`resource_dir`/`with_resource_directory`/`with_prerendered`/`DesktopDataTransfer`）+ `cargo test -p dioxus-desktop --lib config` / `clippy -D warnings` | 符号无命中；`Config::default()` 与既有 config 测试通过 |
| 23 | `ohos-file-dialog` 目录与多选互斥 | `packages/desktop/src/file_dialog.rs::ut_open_folder_with_allow_many_validates`、`ut_save_with_allow_many_is_rejected` | `OpenFolder` + `allow_many=true` → `validate() == Ok(())`；`SaveFile` + `allow_many=true` → `Err("save-file dialogs do not support allow_many")` |
| 24 | `ohos-file-dialog` 保存与多选互斥 | `packages/desktop/src/file_dialog.rs::save_with_allow_many_is_rejected`（既有） | `SaveFile` + `allow_many=true` → `Err("save-file dialogs do not support allow_many")` |
| 25 | `ohos-file-dialog` 空过滤器模式被拒绝 | `packages/desktop/src/file_dialog.rs::empty_filter_pattern_is_rejected`（既有） | pattern `""` 或 `"   "` → `Err("file dialog filter pattern must not be empty")` |
| 26 | `ohos-file-dialog` 空白建议文件名被拒绝 | `packages/desktop/src/file_dialog.rs::blank_suggested_name_is_rejected`（既有） | `SaveFile` + `suggested_name = Some("  ")` → `Err("suggested_name must not be empty")` |
| 27 | `ohos-file-dialog` 过滤器模式含分隔符被拒绝 | `packages/desktop/src/file_dialog.rs::filter_pattern_with_separators_is_rejected`（既有） | pattern 含 `\|`、`,` 或空白 → `Err("file dialog filter pattern must not contain '|', ',' or whitespace")` |
| 28 | `ohos-file-dialog` 空白过滤器名被拒绝 | `packages/desktop/src/file_dialog.rs::blank_filter_name_is_rejected`（既有） | `name = Some("  ")` → `Err("file dialog filter name must not be empty")` |
| 29 | `ohos-file-dialog` 空白默认位置被拒绝 | `packages/desktop/src/file_dialog.rs::blank_default_location_is_rejected`（既有） | `default_location = Some(" ")` → `Err("default_location must not be empty")` |
| 30 | `ohos-file-dialog` 打开对话框不接受建议文件名 | `packages/desktop/src/file_dialog.rs::suggested_name_outside_save_is_rejected`（既有） | `OpenFile` + `suggested_name` → `Err("suggested_name requires a save-file dialog")` |
| 31 | `ohos-file-dialog` 负父窗口被拒绝 | `packages/desktop/src/file_dialog.rs::negative_parent_window_is_rejected`（既有） | `parent_window_id = -1` → `Err("parent_window_id must not be negative")` |
| 32 | `ohos-file-dialog` 合法保存选项通过 | `packages/desktop/src/file_dialog.rs::valid_save_options_pass_validation`（既有） | `SaveFile` + 非空 `suggested_name` + 非空 pattern → `validate() == Ok(())` |
| 33 | `ohos-file-dialog` accept 映射为后缀过滤器 | `packages/desktop/src/file_dialog.rs::accept_maps_to_suffix_filter`（既有更新） | `.png,image/*` → `[FileDialogFilter { name: Some("Files"), pattern: "png;jpg;jpeg;gif;webp" }]`；`.txt,text/plain` → `[FileDialogFilter { name: Some("Files"), pattern: "txt" }]` |
| 34 | `ohos-file-dialog` 仅 MIME accept 映射为扩展名过滤器 | `packages/desktop/src/file_dialog.rs::mime_only_accept_maps_to_extensions` | `"image/png,text/plain"` → `[FileDialogFilter { name: Some("Files"), pattern: "png;txt" }]`；`None` / `Some("")` → 空 |
| 35 | `ohos-file-dialog` 无后缀 accept 不产生过滤器 | `packages/desktop/src/file_dialog.rs::ut_accept_to_filters_maps_mime_and_skips_unknown` | `"application/x-unknown"` → 空；`".txt,application/x-unknown"` → `[FileDialogFilter { name: Some("Files"), pattern: "txt" }]` |
| 36 | `ohos-file-dialog` 映射表逐值覆盖 | `packages/desktop/src/file_upload.rs::ut_mime_to_extensions_table` | 24 项逐值：`text/plain→["txt"]`、`text/html→["html","htm"]`、`text/css→["css"]`、`text/csv→["csv"]`、`text/xml→["xml"]`、`application/xml→["xml"]`、`application/json→["json"]`、`application/pdf→["pdf"]`、`application/zip→["zip"]`、`application/gzip→["gz"]`、`application/rtf→["rtf"]`、`image/png→["png"]`、`image/jpeg→["jpg","jpeg"]`、`image/gif→["gif"]`、`image/webp→["webp"]`、`image/svg+xml→["svg"]`、`image/bmp→["bmp"]`、`image/x-icon→["ico"]`、`audio/mpeg→["mp3"]`、`audio/wav→["wav"]`、`audio/x-wav→["wav"]`、`audio/ogg→["ogg"]`、`video/mp4→["mp4"]`、`video/webm→["webm"]`；`application/x-unknown→&[]` |
| 37 | `ohos-file-dialog` 大小写与参数归一化 | `packages/desktop/src/file_upload.rs::ut_mime_to_extensions_normalizes_case_and_parameters` | `"Image/PNG; charset=utf-8"` → `["png"]`；`"  text/plain ; q=0.5"` → `["txt"]` |
| 38 | `ohos-file-dialog` 未知 MIME 返回空 | `packages/desktop/src/file_upload.rs::ut_mime_to_extensions_unknown_is_empty` | `"application/x-unknown"` → `&[]`；`""` → `&[]` |
| 39 | `ohos-file-dialog` 父窗口 ID 校验与映射 | `packages/desktop/src/file_dialog.rs::ut_plugin_parent_window_id_maps_ids`、`negative_parent_window_is_rejected` | `plugin_parent_window_id`：`0→0`、`42→42`、`-1→-1`；`validate` 对 `-1` 返回 `Err` 含 `parent_window_id must not be negative`，`0`/`42` 通过 |
| 40 | `ohos-multi-window` ARGB 转 RGBA 分量 | `packages/desktop/src/window_ops.rs::ut_argb_to_rgba_components` | `0xC8FF8000` → `(255, 128, 0, 200)`；`0x00000000` → `(0, 0, 0, 0)`；`0xFF112233` → `(17, 34, 51, 255)` |
| 41 | `ohos-multi-window` 透明与未设置背景色 | `packages/desktop/src/window_ops.rs::ut_ohos_child_background_rgba_variants` | `transparent = true` 映射 `background_color = Some(0)` → `Some((0, 0, 0, 0))`；未设背景色 `None` → `None`；`normalize_ohos_child_config` 仅在 `Some(rgba)` 调用 `with_background_color`（静态检查接线） |
| 42 | `ohos-multi-window` 新建窗口事件发送失败 | `packages/desktop/src/desktop_context.rs::ut_new_window_send_failure_cancels_pending` | 发送 `NewWindow` 失败 → `PendingDesktopContext::resolve()` 为 `Err(Canceled)`，不 panic |
| 43 | `ohos-multi-window` 关闭事件发送失败 | `packages/desktop/src/desktop_context.rs::ut_report_send_event_ok_and_err`、`ut_dispatch_new_window_success_and_failure` | `report_send_event(Err("boom"), "close window") == false` 且不 panic；`close` / `close_window` 使用该 helper（静态检查） |
| 44 | `ohos-multi-window` 示例等待窗口创建结果 | 静态检查 `examples/08-apis/multiwindow.rs`（含 `pending.resolve().await` 与 `warn!`）+ `cargo check -p dioxus-examples --example multiwindow` | 源码无裸 `window.new_window(...);` 丢弃；失败分支调用 `dioxus::logger::tracing::warn!`；host check 通过 |
| 45 | `ohos-desktop-event-wiring` 非 OHOS 保留 Shutdown 与信号处理 | `packages/desktop/src/ipc.rs::ut_non_ohos_shutdown_variant_exists` | host cfg 构造 `UserWindowEvent::Shutdown` 可编译；`launch.rs` `Shutdown` arm 保留 |
| 46 | `ohos-desktop-event-wiring` OHOS 不含 Shutdown 分支与 signal-hook | 静态检查 `ipc.rs`（`#[cfg(not(target_env = "ohos"))]` 位于 `Shutdown` 变体）、`launch_ohos.rs`（无 `Shutdown` arm）、`packages/desktop/Cargo.toml`（`[target.'cfg(all(unix, not(target_env = "ohos")))'.dependencies]`） | 三处断言均命中 |
| 47 | `ohos-launch-bootstrap` OHOS 启动不泄漏 App | 静态检查 `launch_ohos.rs`（无 `Box::leak`；`let (event_loop, mut app) = App::new(...)`；闭包 move 拥有 `app`） | 无 `Box::leak`；`app` 以可变绑定 move 进 `EventLoop::run` 闭包并调用 `tick` |
| 48 | `ohos-launch-bootstrap` 非 OHOS 启动路径不变 | `cargo test -p dioxus-desktop --lib launch` + `cargo check -p dioxus-desktop` | `launch.rs` 仍返回 `!`、`Shutdown` 分支保留、既有测试通过 |
| 49 | `ohos-system-integration` 非法 URL 同步拒绝 | `packages/desktop/src/url.rs::ut_open_url_detached_rejects_invalid_url_before_dispatch` | `["", "example.com", "https:", "https://exa mple.com", " https://x"]` 均立即返回 `Err` |
| 50 | `ohos-system-integration` detached 任务返回完成结果 | `packages/desktop/src/url.rs::ut_detached_url_task_completed_ok_and_err` | `completed(Ok(()))` → `Ok(())`；`completed(Err("boom"))` → `Err("boom")` |
| 51 | `ohos-system-integration` 后台线程任务回传结果 | `packages/desktop/src/url.rs::ut_detached_url_task_spawn_reports_result` | `spawn_with_handle(\|\| Ok(()))` join 后 poll → `Ok(())`；`spawn_with_handle(\|\| Err("boom".into()))` join 后 poll → `Err("boom")`；线程名 `dioxus-open-url`；错误被日志记录且不 panic |
| 52 | `ohos-system-integration` 任务取消返回错误 | `packages/desktop/src/url.rs::ut_detached_url_task_canceled_is_err` | drop sender 后 poll → `Err` 文本含 `canceled` |
| 53 | `ohos-system-integration` OHOS 桥接层不重复校验 | 静态检查 `url.rs`：`imp::open_validated_url` 函数体不含 `validate_url`；`open_url` 与 `open_url_detached` 各含一次 `validate_url` | 断言命中 |
| 54 | `ohos-asset-resolution` 路径归一化 | `packages/asset-resolver/src/native.rs::ut_normalize_ohos_asset_path_variants` | `"/assets/img/logo.png"` / `"\\assets\\img\\logo.png"` / `"/img/logo.png"` / `"img/logo.png"` → `Some("img/logo.png")`；`" "` / `"/"` / `"dir/"` / `"%FF"` → `None` |
| 55 | `ohos-asset-resolution` rawfile 候选选择 | `packages/asset-resolver/src/native.rs::ut_find_rawfile_candidate_selection` | contains `{"assets/img.png"}` → `Some("assets/img.png")`；`{"img.png"}` → `Some("img.png")`；`{"img.png", "assets/img.png"}` → `Some("img.png")`；空 → `None` |
| 56 | `ohos-asset-resolution` 存在性检查不读取内容 | 静态检查 `native.rs`：`rawfile_exists` 函数体不含 `open_file64` / `file_size` / `read`；含 `raw_dir.files.contains_key`；`to_ohos_load_asset_exists` debug override 用 `.is_file()` | 断言命中 |
| 57 | `ohos-subsecond-anchor` OHOS 仅调用锚点提供方 | `packages/subsecond/subsecond/src/lib.rs::subsecond_aslr_reference_selection` | `aslr_reference_with(true, \|\| 0x2000, \|\| panic!("main must not be queried on OHOS")) == 0x2000` |
| 58 | `ohos-subsecond-anchor` 非 OHOS 仅调用 main 提供方 | `packages/subsecond/subsecond/src/lib.rs::subsecond_aslr_reference_selection` | `aslr_reference_with(false, \|\| panic!("anchor must not be queried on non-OHOS"), \|\| 0x1000) == 0x1000` |
| 59 | `ohos-subsecond-anchor` 锚点符号名与偏移 | `packages/subsecond/subsecond/src/lib.rs::subsecond_anchor_symbol_and_offset`、`subsecond_anchor_offset_invalid` | `anchor_symbol_for(true) == b"__dioxus_subsecond_anchor"`；`anchor_symbol_for(false) == b"main"`；`anchor_offset(0x2000, 0x1000) == Ok(0x1000)`；`anchor_offset(0x1000, 0x2000)` 与 `anchor_offset(0x1000, 0)` 均 `Err(InvalidAnchor)` |
| 60 | `ohos-manganis-ffi` 非法类型、receiver 与插件名 | `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs::ohos_ffi_rejects_invalid_types_and_names`、`ohos_ffi_rejects_nested_and_unsupported_types` | 参数 `Vec<u8>` / `Option<&str>` → `Unsupported ArkTS argument type`；返回 `&str` / `Result<i32, i64>` → `Unsupported ArkTS return type`；`Option<Option<i32>>` / `Result<Result<i32, String>, String>` 报对应错误；`this: &Unknown` → `Unknown receiver type: Unknown`；`_Echo` / `Café` → `Invalid ArkTS plugin name` |
| 61 | `ohos-manganis-ffi` 标量编码与解码 | `packages/manganis/manganis/src/ohos/tests.rs::ut_ohos_ffi_encode_scalars`、`ut_ohos_ffi_decode_scalars` | 编码 `true`→`"true"`、`-42i32`→`"-42"`、`255u8`→`"255"`、`1.5f64`→`"1.5"`、`f64::NAN`→`"NaN"`、`f64::INFINITY`→`"inf"`、`f64::NEG_INFINITY`→`"-inf"`；解码 `"42"`→`42i32`、`"true"`→`true`、`"NaN"`/`"inf"`/`"-inf"`→对应非有限值 |
| 62 | `ohos-manganis-ffi` Option 字符串与标量 | `packages/manganis/manganis/src/ohos/tests.rs::ut_ohos_ffi_option_string_json_roundtrip`、`ut_ohos_ffi_option_scalars` | 编码 `Some("a\"b\n")`→`"\"a\\\"b\\n\""`、`None`→`"null"`、`Some(7i32)`→`"7"`；解码 `"null"`→`None`、`"\"hi\""`→`Some("hi")`、`"7"`→`Some(7)` |
| 63 | `ohos-manganis-ffi` 非法文本返回错误 | `packages/manganis/manganis/src/ohos/tests.rs::ut_ohos_ffi_decode_errors`、`ut_ohos_ffi_json_unescape` | 解码 `"abc"` 为整数、`"true "` 为 bool、`"\"hi"` 未闭合引号为 `Option<String>`、`"\\uD800"` 孤立代理、`"\\x"` 未知转义、尾随 `"\\"` 均 `Err` 不 panic；`json_unescape("a\\\"b\\n") == "a\"b\n"`、`json_unescape("\\u4f60\\u597d") == "你好"` |
| 64 | `ohos-manganis-ffi` 扩展参数与返回生成 | `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs::ohos_ffi_supports_scalar_and_option_args`、`ohos_ffi_supports_scalar_option_and_result_returns` | 生成签名含真实 `bool`/`i32`/`u64`/`f64`/`String`/`&str`/`Option<i32>`/`Option<String>`；返回 `Result<i32, String>`、`Result<Option<String>, String>`、`Result<bool, String>`；方法体含 `OhosFfiEncode::encode_ohos_ffi` 与 `OhosFfiDecode::decode_ohos_ffi`；`String`/`&str` 参数调用为 `encode_ohos_ffi(&arg)` / `encode_ohos_ffi(arg)` 保持原样 |
| 65 | `ohos-manganis-ffi` 单元返回与字符串返回兼容 | `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs::ohos_ffi_generates_unit_return_method`、`ohos_ffi_generates_async_methods` | `reset` 仍为 `invoke_plugin_method(...).await?; Ok(())`；`echo(&self, message: &str) -> Result<String, String>` 生成体含 `invoke_plugin_method ("echo" , "echo" , & args) . await` 且 `decode_ohos_ffi(&raw)` |
| 66 | `ohos-manganis-ffi` 模板契约片段 | `packages/cli/src/build/ohos_ffi/tests.rs::ut_ffi_templates_contract` | `ManganisFfiPlugin.ets` 含 `"std.string"`、`JSON.parse`、`Array.isArray`、`invokeFfiProvider`；`ffi_registry.ets` 含 `interface FfiPluginProvider` 与 `invoke(method: string, args: string[]): string`；`plugins.ets` 含 `export {};`；既有 `ohos_ffi_write_plugins_empty_default` 保持通过 |
| 67 | `ohos-menu-tray-shortcut-verification` menu/tray skip 原因区分平台与 feature | `examples/ohos/example-ohos-runner/src/tests/mod.rs::ut_menu_tray_skip_reasons` | `menu_simulate_click_skip_reason(false, false) == "menu.simulate_click requires OHOS"`、`(true, false) == "menu.simulate_click requires the autotest feature"`、`(true, true) == ""`；`menu_visible_skip_reason(false) == "menu.visible requires OHOS"`、`(true) == ""`；`tray_add_skip_reason` 三组合同构；release 门控保留（静态检查 cfg `all(target_env = "ohos", feature = "autotest")`） |
| 68 | `ohos-menu-tray-shortcut-verification` Manual 面板不可用文案 | `examples/ohos/example-ohos-runner/src/tests/mod.rs::ut_manual_panel_unavailable_message` | `manual_panel_unavailable_message(false, false)` / `(false, true)` == `"Manual panel is only available on OHOS device builds."`；`(true, false)` 含 `mobile` 与 `desktop` 且不含 `非 OHOS`；`(true, true) == ""` |
| 69 | `ohos-menu-tray-shortcut-verification` 通知示例不可用文案 | `examples/08-apis/notification.rs::ut_notification_unavailable_message` | `notification_unavailable_message(false) == "System notifications are only available on OpenHarmony."`；`(true)` 含 `unavailable`、`mobile`、`desktop` |
| 70 | `ohos-workspace-docs` notes 引用带工作区外说明 | 静态检查 `packages/cli-config/src/lib.rs` `ohos_session_cache_dir` 注释 | 含 `notes/manual-tests-ohos.md` 且上下文含字面量 `outside this workspace`；不含 `D:\`、`C:\Users`、`/home/` |
| 71 | `ohos-workspace-docs` README 包含仓外依赖与覆盖方式 | 静态检查 `README.md` | 含 `deps-tauri3`、`../deps-tauri3`、sibling checkout 与 `[patch]`/path override 说明；不含 `D:\`、`C:\Users`、`/home/`；不含 `signing/` |

### 不可达 / host 不可插桩分支（覆盖率说明）

- OHOS-only 代码不进入 host 插桩统计：`launch_ohos.rs`、`ipc.rs` 的 OHOS cfg 分支、`imp::open_validated_url`、`normalize_ohos_child_config`、`ohos_resource::rawfile_exists`、`to_ohos_load_asset*`、`ohos_runtime::MonitorBackend` 适配、`ManganisFfiPlugin.ets` 运行路径。其逻辑已抽到 host helper 覆盖。
- 防御性不可达（已列明，不计入 80% 分母）：`DetachedUrlTask::spawn_with_handle` 的线程创建失败分支（OS 资源耗尽才会触发）；`query_result_id` 的 `usize::try_from` 溢出分支（64 位 host 上 u64 值均可表示，32 位目标不可达）；`current_process_symbol_address` 的 windows 加载失败分支（既有，非 p2 新增）；`#[cfg(debug_assertions)]` override 分支在 release 构建不编译。
- `events.rs` fallback 的 trait 方法集以 `dioxus-html` 当前公开 API 编译验证，不修改其接口。

## Task Signals

tags: [ohos, c-ffi, async]
routed_skills: [rust-ohos, rust-ffi, rust-async]
