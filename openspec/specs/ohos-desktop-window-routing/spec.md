# ohos-desktop-window-routing Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p3. Update Purpose after archive.

## Requirements

### Requirement: window_ops 支持矩阵全 Supported
`window_ops::operation_support(kind, op)` SHALL 对 `WindowKind` 全部现有取值（`UiAbility`/`SubWindow`）与全部 7 个 `WindowOp`（共 14 组合）返回 `WindowOpSupport::Supported`（主窗 `Hide`/`Show` 经 app-control，`Close` 经 app-control/`ExitWithCode`）。`WindowOpSupport` 枚举保留以兼容未来限制。

#### Scenario: 矩阵全 Supported
- **WHEN** 对 `UiAbility`/`SubWindow` × 7 个 `WindowOp`（14 组合）调用 `operation_support`
- **THEN** 全部返回 `Supported`

### Requirement: WindowOpError 运行期错误变体
`WindowOpError` SHALL 新增 `Runtime { op: WindowOp, kind: WindowKind, reason: String }` 变体，其 `Display` SHALL 稳定包含操作名、窗口类型与原因；`WindowOpError` 不再实现 `Copy`（保留 `Clone`/`PartialEq`）。

#### Scenario: Runtime 错误 Display
- **WHEN** 构造 `WindowOpError::Runtime { op: Hide, kind: UiAbility, reason: "main-thread Env unavailable".into() }` 并 `to_string()`
- **THEN** 输出包含 `Hide`、`UiAbility` 与 `main-thread Env unavailable`

### Requirement: perform 路由对齐 app-control
`window_ops::perform` SHALL：`Show`/`Hide` 调 `window.set_visible_checked(true/false)` 并将错误映射为 `WindowOpError::Runtime`；主窗（`UiAbility` 且 id 0）`Close` 调 `window.request_close()`；子窗与独立 UIAbility 窗口（id > 0）`Close` 调 `window.close()` 返回 `Ok(())`。`feature_support` SHALL 保持 `AlwaysOnBottom`/`SetCursorPosition`/`StatePersistence` 为 `Unsupported`。`WindowState`/`RestoreAction` 语义 SHALL 在文档中说明（`WindowState` 只描述 minimized/maximized/fullscreen，可见性由 `Show`/`Hide` 表达）。

#### Scenario: perform 路由源断言
- **WHEN** 检查 `window_ops.rs` 的 `perform` 实现
- **THEN** `Show`/`Hide` 调用 `set_visible_checked`，主窗 `Close` 分支调用 `request_close`，子窗分支调用 `window.close()`

#### Scenario: feature_support 不变
- **WHEN** 查询 `feature_support` 对 `AlwaysOnBottom`、`SetCursorPosition`、`StatePersistence`
- **THEN** 均为 `Unsupported` 且文案与既有 UT 一致

#### Scenario: 可见性语义文档
- **WHEN** 检查 `window_ops.rs` 的 `WindowState`/`RestoreAction` 文档注释
- **THEN** 含可见性由 `Show`/`Hide` 表达的说明

### Requirement: 主窗 WindowHides 走 perform
`App::handle_close_requested` 的主窗 `WindowHides` SHALL 调用 `perform(tao_window, WindowOp::Hide)`，失败时以 error 级别记录（不再仅 warn"not supported"）。

#### Scenario: 主窗 hide 走 perform
- **WHEN** 检查 `app.rs` 主窗 `WindowHides` 分支
- **THEN** 调用 `perform(..., WindowOp::Hide)` 且错误日志为 error 级别

### Requirement: 主窗 WindowCloses 设置 ExitWithCode
主窗 `WindowCloses` SHALL 移除 webview 并设置 `self.control_flow = ControlFlow::ExitWithCode(0)`，MUST NOT 调用主窗 `window.close()`；子窗/独立窗口保持 `window.close()`；`exit_on_last_window_close && webviews.is_empty()` 时设置 `ExitWithCode(0)`。

#### Scenario: 主窗 close 不调 window.close
- **WHEN** 检查 `app.rs` 主窗 `WindowCloses` 分支
- **THEN** 设置 `ControlFlow::ExitWithCode(0)`，不调用主窗 `window.close()`

### Requirement: app.rs 错误不再静默丢弃
`resize_window` 的 `set_bounds` 失败与 `set_ohos_global_hotkey_handler` 的 `send_event` 失败 SHALL 记录 warn（不再 `_ =` 丢弃）；`handle_ohos_tray_icon_event` 的 `set_visible(true)` SHALL 使用 `set_visible_checked` 并记录失败。

#### Scenario: 错误不再吞
- **WHEN** 检查 `app.rs` 的 `resize_window` 与 `set_ohos_global_hotkey_handler`
- **THEN** 不含 `_ = webview...set_bounds` 或 `_ = proxy.send_event(...OhosHotKey)` 形式的丢弃，失败记录 warn

### Requirement: OHOS 状态持久化隔离与文档
`persist_window_state`/`resume_from_state` SHALL 保持非 OHOS/debug cfg 隔离，并在文档注释说明 OHOS 禁用状态持久化（与 `feature_support(StatePersistence)` 一致）。

#### Scenario: OHOS 状态持久化隔离
- **WHEN** 检查 `app.rs` 与 `window_ops.rs` 源码
- **THEN** `persist_window_state` 非 OHOS cfg 隔离，`StatePersistence` 文案不变，文档含评估结论

### Requirement: 深链运行期事件构造
`deep_link_model` SHALL 新增 `DeepLinkEvent::from_runtime_urls<U: AsRef<str>>(urls: &[U], parameters: Vec<WantParameter>) -> Option<DeepLinkEvent>`：空 urls 返回 `None`；非空取首个 URL 字符串并透传参数。泛型 `AsRef<str>` 直接接受 tao `Event::Opened` 的 `url::Url`（`Url: AsRef<str>`），避免在 `packages/desktop/Cargo.toml`（p3 范围外）新增 `url` 直接依赖。

#### Scenario: 空 urls 不派发
- **WHEN** 调用 `DeepLinkEvent::from_runtime_urls(&[], vec![])`
- **THEN** 返回 `None`

#### Scenario: 非空取首个 URL
- **WHEN** 调用 `from_runtime_urls(&[url1, url2], params)`
- **THEN** 返回 `Some(DeepLinkEvent { uri: Some(url1), parameters: params })`

### Requirement: 深链运行期与启动期去重
`deep_link::note_runtime_opened(&DeepLinkEvent) -> bool` SHALL 在互斥锁内调用纯函数 `deep_link_model::dedupe_runtime_event(pending, runtime) -> (Option<DeepLinkEvent>, bool)`：若 `uri` 与 `parameters` 完全相同则清空 pending 并返回 `false`（运行期不派发）；否则返回 `true`。`dedupe_runtime_event` 为唯一去重实现并有 UT。

#### Scenario: 运行期与启动期相同去重
- **WHEN** pending 与 runtime 事件的 `uri` 与 `parameters` 相同
- **THEN** `dedupe_runtime_event` 返回 `(None, false)`，pending 被清空，不派发运行期事件

#### Scenario: 运行期与启动期不同均派发
- **WHEN** pending 与 runtime 事件不同
- **THEN** 返回 `(Some(pending), true)`，运行期事件经 `handle_ohos_deep_link` 派发

### Requirement: App::tick 处理 tao Event::Opened
`App::tick` SHALL 在 OHOS 分支处理 `tao::event::Event::Opened { urls }`：空 urls 忽略；非空构造 `DeepLinkEvent`（参数取 `deep_link::take_want_parameters()`，不可用则空 `Vec`），经 `note_runtime_opened` 判断后调用 `handle_ohos_deep_link`（`send_event` 失败记录 warn）。

#### Scenario: tick 处理 Event::Opened 源断言
- **WHEN** 检查 `app.rs` 的 `App::tick` 生产段
- **THEN** 含 `Event::Opened { urls }` 分支并调用 `handle_ohos_deep_link`

### Requirement: 深链文档更新为 startup + runtime
`deep_link.rs` 与 `ipc.rs` 的 `OhosDeepLink` 文档 SHALL 更新为 "startup (initial want via `take_pending_event`) + runtime (tao `Event::Opened` via `App::tick`)"；`latest_uri()` 轮询保持兼容并注释。

#### Scenario: 文档更新与测试同步
- **WHEN** 运行 `ipc.rs` 文档源断言测试
- **THEN** `OhosDeepLink` 文档含 `startup` 与 `runtime`/`Opened`，`deep_link.rs` 文档含 `latest_uri` 兼容说明，原 `ut_deep_link_startup_only_docs_source` 已按新契约更新并通过

### Requirement: set_fullscreen 无 monitor 回退
`desktop_context::set_fullscreen(fullscreen)` SHALL 在 `current_monitor()` 为 `None` 时回退 `WryFullscreen::Borderless(None)`（全屏 true 时）而非静默 no-op；`fullscreen == false` 时传 `None` 退出全屏；纯函数 `fullscreen_target(fullscreen, monitor)` SHALL 有 UT。

#### Scenario: 无 monitor 进入全屏
- **WHEN** 调用 `fullscreen_target(true, None)`
- **THEN** 返回 `Some(Borderless(None))`

#### Scenario: 有 monitor 与退出
- **WHEN** 调用 `fullscreen_target(true, Some(monitor))` 与 `fullscreen_target(false, Some(monitor))`
- **THEN** 分别返回 `Some(Borderless(Some(monitor)))` 与 `None`

### Requirement: notification 自动订阅结论交接 p4
notification 自动订阅结论 SHALL 记录：OHOS 不支持静默自动订阅；p3 在 `plugin-notification`（Rust client + ArkTS）新增显式授权请求与状态查询 bridge 方法 `NotificationClient::{is_enabled, request_enable} -> Result<bool>`（见 `ohos-ability-lifecycle-fixes`）；p3 MUST NOT 修改 `packages/desktop/src/notification.rs`，交接 p4 薄封装调用上述方法并在未授权时返回显式错误、MUST NOT 自动订阅。

#### Scenario: notification.rs 未修改
- **WHEN** 检查 p3 变更文件列表
- **THEN** 不包含 `packages/desktop/src/notification.rs`，交接说明包含 `is_enabled`/`request_enable` 签名与"不得自动订阅/未授权显式错误"
