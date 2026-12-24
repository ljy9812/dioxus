# ohos-tao-runtime-fixes Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p3. Update Purpose after archive.

## Requirements

### Requirement: 空或非法 NewWant URI 不派发 Event::Opened
`ohos_pure::newwant_uris` SHALL 对空字符串、仅空白字符串与无法解析的 URI 返回 `None`，对合法 URI 返回 `Some(vec![规范化 URL])`。`handle_new_want` 在结果为 `None` 时 SHALL 记录 warn 且 MUST NOT 派发 `Event::Opened`。`event_loop.rs` 中"空 urls 也派发 Opened"的旧注释 MUST 被移除，并说明暖启动无 URI 时 want 参数仍由 ability 存储。

#### Scenario: 空 URI 不派发
- **WHEN** 调用 `newwant_uris("")` 或 `newwant_uris("   ")`
- **THEN** 返回 `None`（不再是 `Some(vec![])`），`handle_new_want` 记录 warn 且不派发 `Opened`

#### Scenario: 非法 URI 不派发
- **WHEN** 调用 `newwant_uris("::bad")` 或 `newwant_uris("not a url")`
- **THEN** 返回 `None`

#### Scenario: 合法 URI 规范化
- **WHEN** 调用 `newwant_uris("https://a.example")`
- **THEN** 返回 `Some(vec!["https://a.example/".to_string()])`

### Requirement: ControlFlow 退出码映射为 Option<i32>
tao OHOS SHALL 新增纯函数 `exit_code_from_control_flow(&ControlFlow) -> Option<i32>`：`Exit` 返回 `Some(0)`、`ExitWithCode(code)` 返回 `Some(code)`、`Wait`/`Poll` 返回 `None`。

#### Scenario: 退出码映射
- **WHEN** 分别调用 `exit_code_from_control_flow(&ControlFlow::Exit)`、`(&ControlFlow::ExitWithCode(7))`、`(&ControlFlow::Wait)`、`(&ControlFlow::Poll)`
- **THEN** 依次返回 `Some(0)`、`Some(7)`、`None`、`None`

### Requirement: 退出检查使用存储的退出码调用 terminate
`EventLoopWindowTarget` SHALL 保存退出码，退出检查 SHALL 以该退出码调用 `AppControlExt::terminate(&env, code)`（不再硬编码 0）；无 Env 时 MUST 记录 error 并受控标记 terminated（不 panic）。`run` MUST 检查 `run_return` 的注册结果，初始化失败（返回 1）时记录 error。

#### Scenario: terminate 使用存储的退出码
- **WHEN** 事件闭包设置 `ControlFlow::ExitWithCode(7)` 并在下一个 `MainEvent` 触发退出检查
- **THEN** 调用 `app.terminate(&env, 7)`

#### Scenario: run 检查 run_return
- **WHEN** 检查 `event_loop.rs` 的 `run` 与 `run_return` 生产段源码
- **THEN** `run` 不包含 `let _ = self.run_return(event_handler);`，且非 0 返回时记录 error

### Requirement: tao 新增 fallible 窗口方法
tao OHOS SHALL 在 `platform_impl::ohos::Window` 新增 `pub(crate)` 的 `set_visible_checked(&self, visible: bool) -> Result<(), String>` 与 `request_close(&self) -> Result<(), String>`，并在公开 `tao::window::Window` 上以 `#[cfg(target_env = "ohos")]` 固有方法（同既有 `bridge_runtime` 先例）委托它们；`WindowExtOpenHarmony` trait MUST NOT 为这两个方法提供默认实现。既有 `set_visible(bool)` 与 `close()` SHALL 委托并记录 error 日志。

#### Scenario: 方法存在且无 panic
- **WHEN** 检查 `tao/src/window.rs`、`platform_impl/ohos/window.rs` 与 `platform/ohos.rs` 生产段源码
- **THEN** 公开 `Window` 固有方法与内部方法均存在且返回 `Result<(), String>`，`WindowExtOpenHarmony` 无默认实现，`set_visible` 与 `close` 委托调用并含 `log::error!`

### Requirement: 主窗 hide 经 app-control hide_ability
主 UIAbility 窗口（`window_id == Some(0)`）的 `set_visible_checked(false)` SHALL 从 `ohos_main_thread_env()` 取 `&Env` 并调用 `AppControlExt::hide_ability(&env)`；成功置可见性镜像为 `false`；镜像已为 `false` 时幂等返回 `Ok(())`；Env 缺失或调用失败 MUST 返回显式 `Err`（不 panic、不修改镜像、不伪造成功）。

#### Scenario: 主窗 hide 成功与幂等
- **WHEN** 主窗镜像 `visible=true` 且存在主线程 Env，调用 `set_visible_checked(false)` 两次
- **THEN** 第一次调用 `hide_ability(&env)` 并置镜像 `false`，返回 `Ok(())`；第二次不调用插件，直接返回 `Ok(())`

#### Scenario: 主窗 hide 无 Env 显式失败
- **WHEN** `ohos_main_thread_env()` 返回 `None` 时调用主窗 `set_visible_checked(false)`
- **THEN** 返回 `Err`（含 `main-thread Env unavailable`），镜像保持 `true`，无 panic

### Requirement: 主窗 show 经 app-control show_ability
主 UIAbility 窗口的 `set_visible_checked(true)` SHALL 在镜像为 `true` 时幂等返回 `Ok(())`（不调用 `show_ability`，避免启动期 root init 触发循环启动）；镜像为 `false` 时 SHALL 调用 `AppControlExt::show_ability(&env)`，成功置镜像 `true`，Env 缺失或失败返回显式 `Err`。

#### Scenario: 启动期 show 为 no-op
- **WHEN** 主窗新建（镜像默认 `visible=true`）后调用 `set_visible_checked(true)`
- **THEN** 不调用 `show_ability`，返回 `Ok(())`

#### Scenario: 主窗 hide 后 show 往返
- **WHEN** 主窗先 `set_visible_checked(false)` 成功，再调用 `set_visible_checked(true)`
- **THEN** 第二次调用 `show_ability(&env)` 并将镜像置回 `true`

### Requirement: 子窗可见性路径不回归
SubWindow 的 `set_visible_checked` MUST 保持现有 window 插件路径（`minimize_window`/restore 与镜像回滚），MUST NOT 调用 `hide_ability`/`show_ability`。

#### Scenario: 子窗可见性不回归
- **WHEN** 子窗调用 `set_visible_checked(false)` 与 `set_visible_checked(true)`
- **THEN** 走既有子窗 minimize/restore 路径（window 插件），不调用 `hide_ability`/`show_ability`

### Requirement: 独立 UIAbility 窗口 hide/show 显式拒绝
独立 UIAbility 窗口（`UiAbility` 且 `window_id > 0`）的 `set_visible_checked` MUST 返回显式 `Err`（消息含 `hide/show is not supported for non-main UIAbility windows`）并记录 error 日志，MUST NOT 调用 `hide_ability`/`show_ability`，MUST NOT 伪造成功。

#### Scenario: 独立 UIAbility 窗口 hide/show 显式 Err
- **WHEN** 独立 UIAbility 窗口（id > 0）调用 `set_visible_checked(false)` 或 `set_visible_checked(true)`
- **THEN** 返回 `Err`（含 `hide/show is not supported for non-main UIAbility windows`），不调用 `hide_ability`/`show_ability`

### Requirement: 主窗 close 经 app-control terminate
主 UIAbility 窗口的 `Window::request_close()` SHALL 取 `ohos_main_thread_env()` 并调用 `AppControlExt::terminate(&env, 0)`；成功返回 `Ok(())`；Env 缺失或调用失败返回显式 `Err`；MUST NOT 调用 `destroy_window(0)`。

#### Scenario: 主窗 close 不调用 destroy_window(0)
- **WHEN** 检查主窗 `request_close`/`close` 实现源码
- **THEN** 含 `terminate(&env, 0)`，主窗路径不含 `destroy_window(0)` 或 `destroy_window(window_id)`

### Requirement: 非主窗 close 保持 window 插件路径
子窗与独立 UIAbility 窗口（`window_id > 0`）的 `close()` MUST 继续调用 window 插件 `destroy_window(window_id)` 并保留异步失败记账。ArkTS `WindowPlugin.ets` 对 `windowId === 0` 的 `destroy-window` 拒绝文案 SHALL 指向 app-control terminate。

#### Scenario: 非主窗 close 保持 window 插件路径
- **WHEN** 子窗或独立 UIAbility 窗口（id > 0）调用 `close()`
- **THEN** 调用 `destroy_window(window_id)`，失败进入既有 enqueue_destroy_failure/确认通道

#### Scenario: ArkTS 主窗 destroy 拒绝文案对齐
- **WHEN** 检查 `WindowPlugin.ets` 的 `destroy-window` 分支
- **THEN** `windowId === 0` 时仍抛出错误，文案包含 `app-control terminate`

### Requirement: 旧 bridge_runtime 已移除且 try_bridge_runtime 无 panic
旧 `WindowExtOpenHarmony::bridge_runtime`（panic 版）SHALL 已移除（trait 方法、impl 与公开 `tao::window::Window` 固有方法及对应 `expect` 均不存在）；仅保留 `WindowExtOpenHarmony::try_bridge_runtime(&self) -> openharmony_ability::napi_ohos::Result<BridgeRuntime>` 与公开 `Window` 固有 `try_bridge_runtime` 返回 `Result`；`try_bridge_runtime` 实现 MUST NOT 包含 `.expect("BridgeRuntime`。p4 `packages/desktop/src/webview.rs:606` 已使用 `try_bridge_runtime`。

#### Scenario: try_bridge_runtime 无 expect 源断言
- **WHEN** 检查 `tao/src/platform/ohos.rs` 与 `tao/src/window.rs` 生产段源码
- **THEN** 不含 `fn bridge_runtime(` 与 `expect("BridgeRuntime`；`try_bridge_runtime` 返回 `Result<BridgeRuntime>` 且不含 `expect`

### Requirement: IME Hide 不合成 Enter
`ohos_pure::ime_mapping(ImeEventKind::ImeHide)` SHALL 返回 `ImeMapping::LogOnly("ime-hide")`（与 `ImeShow` 一致），MUST NOT 返回合成 Enter。

#### Scenario: IME Hide 映射
- **WHEN** 调用 `ime_mapping(ImeEventKind::ImeHide)` 与 `ime_mapping(ImeEventKind::ImeShow)`
- **THEN** 分别返回 `LogOnly("ime-hide")` 与 `LogOnly("ime-show")`

### Requirement: 创建期背景色保留 alpha
`ohos_pure::CreationInput.background_color` 与 `CreationPlan.background_color` SHALL 使用 `Option<u32>`（`0xAARRGGBB`）；创建路径 SHALL 使用 `rgba_to_ohos_color(transparent, background_color)` 结果，不再丢弃 alpha 生成 `#RRGGBB` 字符串；`set_background_color` 保持同一 ARGB 编码。

#### Scenario: 半透明背景色
- **WHEN** 对 `(0x80, 0xFF, 0x00, 0x00)` 与 `transparent=false` 生成创建计划
- **THEN** `background_color` 为 `Some(0x80FF0000)`；`transparent=true` 时为 `Some(0x00000000)`；`None` 时为 `None`

### Requirement: topmost 与 drag_resize 平台版本边界
tao OHOS SHALL 新增纯函数 `topmost_plan(kind, api_version, window_id)` 与 `drag_resize_plan(api_version)`。子窗 topmost → `SkipSubWindow`；API < 14 → `SkipLowApi`（warn、不改镜像）；`window_id == None` → `SkipNoWindowId`；否则 Dispatch 且异步失败回滚镜像并记录 error。`drag_resize_window` 在 API < 20 时 MUST 记录 warn 并跳过；API ≥ 20 时派发并记录 direction 未映射的 debug 日志。

#### Scenario: topmost API 边界
- **WHEN** 调用 `topmost_plan(SubWindow, 14, Some(1))`、`topmost_plan(UiAbility, 13, Some(0))`、`topmost_plan(UiAbility, 14, Some(0))`
- **THEN** 依次返回 `SkipSubWindow`、`SkipLowApi`、`Dispatch`

#### Scenario: drag_resize API 边界
- **WHEN** 调用 `drag_resize_plan(19)` 与 `drag_resize_plan(20)`
- **THEN** 依次返回 `SkipLowApi` 与 `Dispatch`

#### Scenario: ArkTS topmost API<14 抛错
- **WHEN** 检查 `WindowManager.ets` 的 `setWindowTopmostForWindow`
- **THEN** API < 14 时 `throw new Error(...)`（不再 warn+no-op），异步失败 catch 记录后 rethrow

### Requirement: 几何按 window_id 隔离且 WindowResize 回归
窗口几何 getter SHALL 按 `window_id` 调用 ability `geometry` 的 per-window 查询；`ability/src/app/geometry.rs` 的 `window_rect_for`/`inner_rect_for`/`outer_rect_for` 对两个窗口 SHALL 返回各自 rect；`window.rs` 中"mirrored rects track main window"失实注释 MUST 被修正；`MainEvent::WindowResize` SHALL 经 `handle_window_resize` 派发 `Resized`。

#### Scenario: 两窗口 rect 独立
- **WHEN** 为 window 0 与 window 1 分别写入不同 outer/drawable rect 后查询
- **THEN** 两窗口查询结果分别等于各自写入值

#### Scenario: WindowResize 接线源断言
- **WHEN** 检查 `event_loop.rs` 生产段源码
- **THEN** 含 `MainEvent::WindowResize` 分支并调用 `handle_window_resize`

### Requirement: 未消费 MainEvent 显式处理与 SubWindowClosed 消费
tao OHOS 的 `MainEvent` 匹配 SHALL 显式处理 `SubWindowClosed(window_id)`（新增 `handle_window_closed`：清理窗口状态并派发 `Event::WindowEvent::Destroyed`，不重复派发 `CloseRequested`）；`SaveState` SHALL 调用 `handle_save_state`；`LowMemory`/`AvoidAreaChange` 等 SHALL 记录日志；剩余未消费变体 MUST 在注释中列出。

#### Scenario: SubWindowClosed 分支
- **WHEN** 检查 `event_loop.rs` 生产段源码
- **THEN** 含 `MainEvent::SubWindowClosed` 分支并调用 `handle_window_closed`，函数体含 `Event::WindowEvent::Destroyed`

#### Scenario: SaveState 分支
- **WHEN** 检查 `event_loop.rs` 生产段源码
- **THEN** 含 `MainEvent::SaveState` 分支并调用 `handle_save_state`

### Requirement: bridge 未就绪 setter 排队而非静默丢弃
`bridge_client(op)` 为 `None` 时，窗口 setter（`set_title`/`set_inner_size`/`set_outer_position`/`set_focus`/`set_decorations`/`set_resizable` 等）SHALL 改为通过 `spawn_or_queue_deferred` 排队（重放时重新解析 client）并记录失败日志，MUST NOT 以 `let Some(client) = self.bridge_client(...) else { return; }` 静默丢弃。

#### Scenario: bridge 未就绪 setter 排队
- **WHEN** 检查 `window.rs` 中 `set_title`/`set_inner_size`/`set_focus` 等 setter
- **THEN** 不包含 `let Some(client) = self.bridge_client(...) else { return; }` 形式的静默丢弃，改为 `spawn_or_queue_deferred` 并含失败 warn/error 日志
