# ohos-window-lifecycle Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 子窗口创建时隐藏失败向上传播
OHOS 非根子窗口创建时若初始不可见且隐藏失败，SHALL 返回错误而不是仅记录 debug 日志；可见窗口 SHALL 不执行隐藏。

#### Scenario: 隐藏失败返回错误
- **WHEN** `ohos_initial_visibility(false, Err("denied"))`
- **THEN** 返回 `Err("could not hide OHOS sub-window at creation: denied")`
- **AND** `ohos_initial_visibility(false, Ok(()))` 返回 `Ok(false)`
- **AND** `ohos_initial_visibility(true, Err("ignored"))` 返回 `Ok(true)` 且不调用隐藏

### Requirement: 根窗口创建失败不 panic
OHOS 根窗口创建失败 SHALL 记录 `"failed to create the root window: {err}"` 并返回，不再 panic；OHOS 路径 SHALL 使用 `try_new` 而非 panic 包装的 `WebviewInstance::new`。

#### Scenario: 根窗口错误文案
- **WHEN** 根窗口 `try_new` 返回错误 `"boom"`
- **THEN** 日志消息为 `"failed to create the root window: boom"`
- **AND** `WebviewInstance::new` 在 OHOS 目标不编译

### Requirement: 窗口 ID 缺失显式失败
OHOS WebView 创建 SHALL 在窗口缺少已分配 id 时返回错误 `"OHOS window has no window id assigned"`，不得以 `unwrap_or(0)` 静默回退到 id `0`。

#### Scenario: 窗口 ID 显式校验
- **WHEN** `ohos_window_id(Some(3))` 与 `ohos_window_id(None)` 被调用
- **THEN** 分别返回 `Ok(3)` 与 `Err("OHOS window has no window id assigned")`
- **AND** 源码中不存在 `with_window_id(...unwrap_or(0))`

### Requirement: 新建窗口区分取消与创建失败
`PendingDesktopContext` SHALL 以 `PendingWindowError::{Canceled, Failed(String)}` 区分事件通道关闭与窗口创建失败；OHOS 创建失败 SHALL 将错误消息发送给等待方；文档 SHALL 描述该语义。

#### Scenario: 取消与失败解析
- **WHEN** 等待方在发送端丢弃后 `resolve().await`
- **THEN** 返回 `Err(PendingWindowError::Canceled)`，Display 为 `"window creation was canceled"`
- **AND** 发送端发送 `Err("boom")` 后返回 `Err(PendingWindowError::Failed("boom"))`，Display 为 `"window creation failed: boom"`

### Requirement: 默认窗口图标显式处理
OHOS 窗口创建 SHALL 仅在未显式指定图标时尝试加载默认图标；加载失败 SHALL 记录 warn `"failed to load the default window icon: {err}"` 且不阻止创建。

#### Scenario: 显式图标跳过加载与错误传播
- **WHEN** `apply_default_window_icon(true, loader)` 被调用
- **THEN** 返回 `Ok(())` 且不调用 loader
- **AND** `apply_default_window_icon(false, || Err("x"))` 返回 `Err("x")` 并由调用方记录 warn

### Requirement: 主窗口隐藏/持久化/置顶行为可观测且文档化
OHOS 主 UIAbility 窗口 `WindowHides` SHALL 保持 warn `"WindowHides is not supported for the main UIAbility window"`；窗口状态持久化 SHALL 仅对非 OHOS debug 构建启用；debug 置顶 SHALL 仅在非 OHOS debug 构建应用；标题设置失败 SHALL 保持 warn `"failed to set window title: {error}"`。

#### Scenario: 持久化与置顶真值表
- **WHEN** 计算 `persist_window_state_enabled(target_ohos, debug)`
- **THEN** `(false, true)` 为 `true`，`(true, true)` 为 `false`，`(false, false)` 为 `false`
- **AND** `debug_always_on_top(true, Some(true), true)` 为 `None`
- **AND** `debug_always_on_top(false, None, true)` 为 `Some(true)`

#### Scenario: 主窗口隐藏与标题拒绝
- **WHEN** 查询 `operation_support(WindowKind::UiAbility, WindowOp::Hide)`
- **THEN** 返回 `Unsupported("the main UIAbility window has no window-level hide API")`
- **AND** `title_support(false)` 返回 `Unsupported("window title is not displayed when decorations are disabled")`

### Requirement: window_ops 显式拒绝保持清晰
OHOS `window_ops` SHALL 保持对 `AlwaysOnBottom`、`SetCursorPosition`、`StatePersistence`、无装饰标题、主窗口 Close 的显式拒绝，并锁定文案与子窗口配置校验顺序（scale → name → size）。

#### Scenario: 特性与子窗口配置拒绝
- **WHEN** 查询 `feature_support`
- **THEN** 分别返回 `"always_on_bottom is a no-op on OHOS"`、`"set_cursor_position is not supported on OHOS"`、`"window state persistence is disabled on OHOS"`
- **AND** 子窗口配置非法时依次返回 scale factor、window name、width/height 三条校验消息

### Requirement: print/zoom/query 失败传播
`DesktopService` SHALL 提供 `try_print` 与 `try_set_zoom_level` 返回 `Result<(), String>`；`print`/`set_zoom_level` 在失败时记录 warn 并保留原消息；`new_query` 在 `evaluate_script` 失败时 SHALL 使 pending query 以 `"Failed to evaluate query script: {err}"` 失败。

#### Scenario: 错误消息与查询失败
- **WHEN** `try_print` 失败于 `"x"`
- **THEN** 返回 `Err("Open print modal failed: x")`
- **AND** `query_eval_failure_message("x")` 返回 `"Failed to evaluate query script: x"` 并传给 `fail(request_id, ...)`
- **AND** `handle_eval_error` 使 pending query 收到 `Err("Failed to evaluate query script: boom")`
