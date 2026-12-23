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
OHOS 根窗口创建失败 SHALL 记录 `"failed to create the root window: {err}"`、设置事件循环退出（`ControlFlow::Exit`）并返回，不再 panic；后续根窗口 `Init` 重入 SHALL 继续返回退出动作且不插入 `webviews`；OHOS 分支 SHALL 先按 `(has_dom, has_cfg, root_window_failed)` 决策，仅在 `Create` 动作且 `virtual_dom`/`cfg` 均存在时才读取 cfg 窗口字段并调用 `try_new`，`Ignore`/`Exit` 路径 MUST NOT 访问 cfg；OHOS 路径 SHALL 使用 `try_new` 而非 panic 包装的 `WebviewInstance::new`。

#### Scenario: 根窗口错误文案
- **WHEN** 根窗口 `try_new` 返回错误 `"boom"`
- **THEN** 日志消息为 `"failed to create the root window: boom"`
- **AND** `WebviewInstance::new` 在 OHOS 目标不编译

#### Scenario: 根窗口初始化动作矩阵
- **WHEN** 以 `(has_dom, has_cfg, root_window_failed)` 的 8 种组合调用 `next_root_window_init_action`
- **THEN** `(false,false,false)`、`(false,true,false)`、`(true,false,false)` 返回 `Ignore`；`(true,true,false)` 返回 `Create`；其余含 `root_window_failed=true` 的 4 种组合均返回 `Exit`

#### Scenario: 根窗口失败设置退出且幂等
- **WHEN** 以 `ControlFlow::Wait` 调用 `apply_root_window_failure(&mut flow, "boom")`
- **THEN** `flow` 变为 `ControlFlow::Exit` 且返回 `"failed to create the root window: boom"`
- **AND** 对已为 `ControlFlow::Exit` 的 `flow` 再次调用仍为 `Exit` 且返回同一文案

#### Scenario: 根窗口失败路径不插入 webviews
- **WHEN** 检查 `handle_start_cause_init` 的 OHOS 失败分支与事件循环末尾
- **THEN** OHOS 分支先调用 `next_root_window_init_action`，`Ignore`/`Exit` 直接返回且不访问 cfg；`is_visible_before_start = cfg.window.window.visible`、`cfg.window = cfg.window.with_visible(false)`、`explicit_window_size`、`explicit_window_position` 仅在 `let (Some(virtual_dom), Some(mut cfg))` 绑定之后执行
- **AND** 失败分支设置 `root_window_failed = true`、调用 `apply_root_window_failure`、记录 error 日志并返回，返回前不执行 `webviews.insert`
- **AND** 成功分支仍执行 `webviews.insert`；`launch_ohos` 回调末尾将 `app.control_flow` 写回 tao `*control_flow`
- **AND** 非 OHOS 分支仍使用 `WebviewInstance::new`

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
OHOS 主 UIAbility 窗口 `WindowHides` SHALL 保持 warn `"WindowHides is not supported for the main UIAbility window"`；窗口状态持久化 SHALL 仅在非 OHOS debug 构建编译并启用，OHOS 目标不编译持久化路径；debug 置顶 SHALL 仅在非 OHOS debug 构建应用（OHOS 不编译该 helper）；标题设置失败 SHALL 保持 warn `"failed to set window title: {error}"`；无装饰窗口标题 SHALL 被 `title_support` 拒绝并记录 warn，文档说明其为平台限制。

#### Scenario: 持久化与置顶真值表
- **WHEN** 检查 `app.rs` 生产源码、在 OHOS 目标编译，并计算 `debug_always_on_top(target_ohos, env_value, debug)`
- **THEN** 生产段不存在 `persist_window_state_enabled`；`handle_loop_destroyed` 直接调用 `self.persist_window_state()`；持久化路径保留 `#[cfg(all(debug_assertions, not(target_env = "ohos")))]` 且 OHOS 目标不编译持久化路径
- **AND** `(true, Some(true), true)`、`(true, None, true)`、`(true, Some(false), true)` 为 `None`
- **AND** `(false, Some(true), true)` 为 `Some(true)`，`(false, None, true)` 为 `Some(true)`，`(false, Some(false), true)` 为 `Some(false)`
- **AND** 非 debug 的 3 种组合均为 `None`
- **AND** `debug_always_on_top` 带 `#[cfg(not(target_env = "ohos"))]` 且无 `allow(dead_code)`

#### Scenario: 主窗口隐藏与标题拒绝
- **WHEN** 查询 `operation_support(WindowKind::UiAbility, WindowOp::Hide)`
- **THEN** 返回 `Unsupported("the main UIAbility window has no window-level hide API")`
- **AND** `title_support(false)` 返回 `Unsupported("window title is not displayed when decorations are disabled")`

#### Scenario: 未装饰标题仅 warn 且文档一致
- **WHEN** 检查 `document.rs` 的 `set_title` 文档与实现
- **THEN** 实现经 `crate::window_ops::set_title` 设置标题，失败记录 `tracing::warn!("failed to set window title: {error}")`，不 panic、不静默
- **AND** 文档说明无装饰窗口被 `title_support` 拒绝并记录 warn 属于平台限制

### Requirement: window_ops 显式拒绝保持清晰
OHOS `window_ops` SHALL 保持对 `AlwaysOnBottom`、`SetCursorPosition`、`StatePersistence`、无装饰标题、主窗口 Close 的显式拒绝，并锁定文案与子窗口配置校验顺序（scale → name → size）。`operation_support` 与 `perform` 对 `(UiAbility, Close)` 口径 SHALL 一致：`operation_support` 返回 `Unsupported`，`perform` 在执行前按同一判定返回 `WindowOpError::Unsupported`，不再保留 `MainWindowCloseRequiresAppEvent` 变体；主窗口 id `0` SHALL 通过共享常量/helper 判定。

#### Scenario: 操作支持完整矩阵
- **WHEN** 对 2 种 `WindowKind` 与 7 种 `WindowOp` 的全部 14 种组合调用 `operation_support`
- **THEN** `(UiAbility, Hide)` 返回 `Unsupported("the main UIAbility window has no window-level hide API")`
- **AND** `(UiAbility, Close)` 返回 `Unsupported("closing the main UIAbility window must go through the app close event path")`
- **AND** 其余 12 种组合均返回 `Supported`

#### Scenario: 主窗口 id 判定
- **WHEN** 以 `Some(0)`、`Some(1)`、`Some(-1)`、`Some(i64::MAX)`、`Some(i64::MIN)`、`None` 调用 `is_main_window_id`
- **THEN** 仅 `Some(0)` 返回 `true`
- **AND** `window_key(Some(0))` 返回 `Ok("main")`，`app.rs` 生产段使用 `is_main_window_id(` 且不含 `window_id() == Some(0)`，`menu_model.rs` 使用 `Some(MAIN_WINDOW_ID)` 且不含 `Some(0)`

#### Scenario: 特性与子窗口配置拒绝
- **WHEN** 查询 `feature_support`
- **THEN** 分别返回 `"always_on_bottom is a no-op on OHOS"`、`"set_cursor_position is not supported on OHOS"`、`"window state persistence is disabled on OHOS"`
- **AND** 子窗口配置非法时依次返回 scale factor、window name、width/height 三条校验消息

#### Scenario: Close 执行口径与变体移除
- **WHEN** 格式化 `WindowOpError::Unsupported { op: Close, kind: UiAbility, reason }` 并检查 `perform` 源码
- **THEN** Display 为 `"unsupported window operation Close on UiAbility: closing the main UIAbility window must go through the app close event path"`
- **AND** 源码不存在 `MainWindowCloseRequiresAppEvent`；`perform` 先调用 `operation_support(kind, op)` 再匹配操作，`Close` 分支直接调用 `window.close()` 且不含窗口 id 判断

### Requirement: print/zoom/query 失败传播
`DesktopService` SHALL 提供 `try_print` 与 `try_set_zoom_level` 返回 `Result<(), String>`；`print`/`set_zoom_level` 在失败时记录 warn 并保留原消息；`new_query` 在 `evaluate_script` 失败时 SHALL 使 pending query 以 `"Failed to evaluate query script: {err}"` 失败。

#### Scenario: 错误消息与查询失败
- **WHEN** `try_print` 失败于 `"x"`
- **THEN** 返回 `Err("Open print modal failed: x")`
- **AND** `query_eval_failure_message("x")` 返回 `"Failed to evaluate query script: x"` 并传给 `fail(request_id, ...)`
- **AND** `handle_eval_error` 使 pending query 收到 `Err("Failed to evaluate query script: boom")`
