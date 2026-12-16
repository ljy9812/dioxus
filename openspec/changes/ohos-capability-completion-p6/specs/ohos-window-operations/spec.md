# ohos-window-operations Specification

## Purpose

为 OpenHarmony 窗口提供明确、可测试的操作映射：最小化、最大化、恢复、显示、隐藏、关闭，
以及窗口状态枚举转换、无装饰窗口标题与明确不支持的窗口特性。

## ADDED Requirements

### Requirement: 窗口操作支持矩阵

OHOS 窗口操作 SHALL 通过支持矩阵区分支持与不支持：`Minimize`、`Maximize`、`Restore`、
`Show`、`Hide`、`ToggleMaximized`、`Close` 对 `SubWindow` 全部支持；对 `UiAbility` 仅
`Hide` 不支持并返回包含固定原因的错误，其余支持。`Close` 对主窗口运行时 SHALL 返回
“需走应用关闭事件路径”的错误，由应用关闭流程退出应用。

#### Scenario: 子窗最小化与恢复
- **WHEN** 对 `SubWindow` 执行 `Minimize` 后状态为 `Minimized`，再执行 `Restore`
- **THEN** 最小化后 `is_minimized()` 为 true 且状态为 `Minimized`；恢复后 `is_minimized()` 为 false 且状态为 `Normal`

#### Scenario: 子窗最大化与恢复
- **WHEN** 对 `SubWindow` 执行 `Maximize` 后状态为 `Maximized`，再执行 `Restore`
- **THEN** 最大化后 `is_maximized()` 为 true 且状态为 `Maximized`；恢复后 `is_maximized()` 为 false 且状态为 `Normal`

#### Scenario: 最大化翻转
- **WHEN** 对未最大化的窗口执行 `ToggleMaximized`，再执行一次 `ToggleMaximized`
- **THEN** 第一次后 `is_maximized()` 为 true，第二次后为 false

#### Scenario: 主窗隐藏不支持
- **WHEN** 对 `UiAbility` 主窗口执行 `Hide`
- **THEN** 返回 `Unsupported` 错误（携带 `WindowOp::Hide`、`WindowKind::UiAbility` 与固定原因），窗口可见状态不变

#### Scenario: 子窗隐藏与显示
- **WHEN** 对 `SubWindow` 执行 `Hide` 后执行 `Show`
- **THEN** 隐藏后 `is_visible()` 为 false，显示后 `is_visible()` 为 true

#### Scenario: 子窗关闭销毁
- **WHEN** 对 `SubWindow` 执行 `Close`
- **THEN** 返回 `Ok(())` 并调用窗口销毁路径（非 id0 的 `WindowExtOpenHarmony::close`）

#### Scenario: 主窗关闭需应用事件
- **WHEN** 对 `UiAbility` 主窗口（window id 0）执行 `Close`
- **THEN** 返回 `MainWindowCloseRequiresAppEvent` 错误，不直接销毁主窗口

### Requirement: 窗口关闭请求映射

OHOS 应用对关闭请求 SHALL 按窗口种类与 `WindowCloseBehaviour` 处理：主窗口关闭请求 SHALL
移除窗口并退出应用；`WindowHides` 下主窗口不伪装隐藏并记录警告，子窗口 SHALL 隐藏；子
窗口关闭请求 SHALL 销毁该子窗口。

#### Scenario: 关闭请求按行为处理
- **WHEN** 收到窗口关闭请求
- **THEN** `WindowCloses` 下主窗口触发应用退出、子窗口被销毁；`WindowHides` 下子窗口隐藏（`set_visible(false)`），主窗口记录警告且不隐藏、不退出

### Requirement: 窗口状态枚举转换

OHOS 窗口状态 SHALL 由最小化、最大化、全屏标志转换为 `WindowState`，并 SHALL 能按状态
推导恢复动作。优先级 SHALL 为 Fullscreen > Minimized > Maximized > Normal。

#### Scenario: 状态优先级组合
- **WHEN** 对 `(minimized, maximized, fullscreen)` 的 8 种布尔组合调用状态转换
- **THEN** 全屏为 true 时恒为 `Fullscreen`；否则最小化为 true 时为 `Minimized`；否则最大化为 true 时为 `Maximized`；否则为 `Normal`

#### Scenario: 恢复动作映射
- **WHEN** 对 `Normal`、`Minimized`、`Maximized`、`Fullscreen` 分别推导恢复动作
- **THEN** 依次得到 `None`、`RestoreMinimized`、`RestoreMaximized`、`ExitFullscreen`

### Requirement: 无装饰窗口标题

OHOS 无装饰窗口不显示标题；设置标题 SHALL 在该条件下返回 `UnsupportedTitle` 错误且不调用
底层标题设置，有装饰窗口 SHALL 正常设置标题。

#### Scenario: 无装饰标题不支持
- **WHEN** 对 `decorations = false` 的窗口调用标题设置接口
- **THEN** 返回 `UnsupportedTitle` 错误且不修改底层标题

#### Scenario: 有装饰标题成功
- **WHEN** 对 `decorations = true` 的窗口调用标题设置接口
- **THEN** 返回 `Ok(())` 并更新窗口标题

### Requirement: 明确不支持的窗口特性

OHOS 上 `always_on_bottom`、`set_cursor_position` 与窗口状态持久化 SHALL 被明确标记为不支持，
不得伪装成功；OHOS 构建 SHALL 禁用窗口状态持久化写入与恢复。

#### Scenario: 不支持特性标记
- **WHEN** 查询 `always_on_bottom`、`set_cursor_position`、`state_persistence` 的支持情况
- **THEN** 三者均返回 `Unsupported` 及各自的固定原因字符串

#### Scenario: OHOS 禁用状态持久化
- **WHEN** 在 OHOS 上以 debug 或 release 构建运行并退出窗口
- **THEN** 不编译也不调用窗口状态持久化写入，不生成 `window-state.json`；状态恢复路径保持早退

#### Scenario: OHOS debug 不默认置顶
- **WHEN** 在 OHOS 上以 debug 构建创建默认 `Config`
- **THEN** 窗口 `always_on_top` 保持默认 false，不自动注入置顶

### Requirement: 窗口背景色映射

OHOS 窗口背景色参数 SHALL 按透明优先规则映射：透明为 true 时 SHALL 得到全透明值，否则
将 RGBA 打包为 ARGB，未设置时为 `None`。

#### Scenario: 背景色参数映射
- **WHEN** 以 `(transparent, background_color)` 为 `(true, Some((255,128,0,200)))`、`(false, Some((255,128,0,200)))`、`(false, None)` 调用映射
- **THEN** 依次得到 `Some(0x00000000)`、`Some(0xC8FF8000)`、`None`
