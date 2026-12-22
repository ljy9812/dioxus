# Spec Delta: ohos-deps-tao-windowing

## MODIFIED Requirements

### Requirement: 窗口创建属性消费
tao OHOS 窗口创建 SHALL 应用 builder 的几何（`inner_size`/`outer_position`）与背景色，包括首个 UIAbility 窗口；`focused`、`focusable`、`visible`、`preferred_theme` SHALL 在创建后应用；`window_icon` 请求 SHALL 在满足窗口图标下发条件时应用，不满足条件时记录含原因的告警且不 panic。

#### Scenario: 首个 UIAbility 窗口应用几何与背景色
- **WHEN** 在无已缓存 client 的情况下以位置 `(10, 20)`、尺寸 `800x600`、背景色 `#FF0000` 创建首个 UIAbility 窗口
- **THEN** 创建计划包含 `bounds = Some((10, 20, 800, 600))` 与 `background_color = Some("#FF0000")`，并排队应用

#### Scenario: focused/focusable/visible/preferred_theme 在创建后应用
- **WHEN** builder 设置 `focused = true`、`focusable = false`、`visible = true`、`preferred_theme = Some("dark")`
- **THEN** 创建计划携带对应的 `focused = true`、`focusable = false`、`visible = true`、`preferred_theme = Some("dark")`

#### Scenario: window_icon 请求记录告警且不 panic
- **WHEN** builder 或 `set_window_icon` 设置窗口图标，且窗口为 SubWindow-kind、API < 22、非 PC/2in1 形态，或图标非方形/超过 1024/无窗口 id
- **THEN** 创建或运行时路径生成 `WindowIconPlan::Skip`，记录包含原因的 `window_icon` 告警且不 panic，不派发 `set-window-icon`

#### Scenario: window_icon 创建期走图标下发路径
- **WHEN** builder 以方形 RGBA 图标（如 512x512）创建 API 22+ PC/2in1 的 UIAbility 窗口
- **THEN** 创建 seed 生成 `WindowIconPlan::Request { size: 512, rgba.len() == 512*512*4 }` 并派发

## ADDED Requirements

### Requirement: drag_window 显式 NotSupported
OHOS 上 tao `Window::drag_window` SHALL 返回 `Err(ExternalError::NotSupported(_))`，MUST NOT 返回 `Ok(())`；`tao/src/window.rs` 的 `drag_window` 文档 SHALL 在平台差异中标明 OpenHarmony 始终返回 `NotSupported`。

#### Scenario: drag_window 返回 NotSupported
- **WHEN** 在 OHOS 上调用 `Window::drag_window()`
- **THEN** 返回 `Err(ExternalError::NotSupported(_))`，且 `Display` 为 `the requested operation is not supported by Tao`

#### Scenario: drag_window 文档标注
- **WHEN** 审阅 `tao/src/window.rs` 的 `drag_window` 文档
- **THEN** 平台差异包含 OpenHarmony 始终返回 `ExternalError::NotSupported`

### Requirement: 窗口图标请求下发与跳过规则
OHOS 上 tao `set_window_icon(Some(icon))` SHALL 仅对 API 22+ PC/2in1 的 UIAbility-kind 窗口、方形 RGBA 且边长 ≤1024 的图标派发 plugin-window `set-window-icon`（`WindowIconRequest { window_id, rgba, size }`）；`None` SHALL 派发 `size = 0` 的空 RGBA 请求以恢复打包 Ability 图标；不满足条件时 SHALL 记录含原因的 `warn` 且不派发，MUST NOT panic。

#### Scenario: 方形图标派发 WindowIconRequest
- **WHEN** `window_id = Some(0)`、UIAbility-kind 窗口、API 22、PC/2in1 形态、图标为 2x2 且 16 字节 RGBA
- **THEN** 图标计划为 `Request { window_id: 0, rgba: 16 字节, size: 2 }`，并通过 `client.set_window_icon` 派发

#### Scenario: None 图标恢复默认
- **WHEN** 上述条件满足且调用 `set_window_icon(None)`
- **THEN** 图标计划为 `Request { window_id, rgba: [], size: 0 }`

#### Scenario: 非 UIAbility 窗口跳过
- **WHEN** 窗口为 SubWindow-kind（`is_ui_ability_window = false`）
- **THEN** 图标计划为 `Skip`，原因包含 `Window icons require a UIAbility window`，不派发

#### Scenario: API 或形态不满足跳过
- **WHEN** API 为 21 或设备形态非 PC/2in1
- **THEN** 图标计划为 `Skip`，原因包含 `Runtime window icons require API 22+ on PC/2in1`，不派发

#### Scenario: 非方形或超尺寸跳过
- **WHEN** 图标为 2x1 非方形、或边长 1025/2048 超过 1024、或 RGBA 字节数与尺寸不匹配
- **THEN** 图标计划为 `Skip`，原因包含 `square RGBA pixels`，不 panic 且不派发

#### Scenario: 无窗口 id 跳过
- **WHEN** 窗口 id 为 `None` 时调用 `set_window_icon`
- **THEN** 图标计划为 `Skip`，原因包含 `no window id`，不 panic 且不派发

### Requirement: 子窗口置顶显式降级
OHOS 上 tao `set_always_on_top` SHALL 仅对 UIAbility-kind 窗口记录意图位并派发 `setWindowTopmost`；SubWindow-kind 窗口 SHALL 记录 `error`（原因含 `setWindowTopmostForWindow` 仅支持 UIAbility 窗口）、不派发且不修改 `is_always_on_top()` 意图位；无窗口 id 时 SHALL 记录 `debug` 并跳过。

#### Scenario: UIAbility 窗口派发置顶
- **WHEN** 窗口 id 为 `Some(0)` 且 `is_ui_ability_window = true`，调用 `set_always_on_top(true)`
- **THEN** 决策为 `Dispatch`，意图位更新为 `true` 并派发 `set_window_topmost(0, true)`

#### Scenario: 子窗口跳过并保持意图位
- **WHEN** 窗口 id 为 `Some(3)` 且 `is_ui_ability_window = false`，调用 `set_always_on_top(true)`
- **THEN** 决策为 `SkipSubWindow`，记录 `error` 且不派发，`is_always_on_top()` 仍为 `false`

#### Scenario: 无窗口 id 跳过
- **WHEN** 窗口 id 为 `None` 时调用 `set_always_on_top`
- **THEN** 决策为 `SkipNoWindowId`，记录 `debug`，不派发且不 panic
