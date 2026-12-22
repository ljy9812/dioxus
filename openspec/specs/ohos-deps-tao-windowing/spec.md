# ohos-deps-tao-windowing Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r3-p3. Update Purpose after archive.

## Requirements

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

### Requirement: 窗口标题缓存
窗口标题缓存 SHALL 在创建时以 builder 标题初始化；标题锁中毒时读写 SHALL 恢复数据且不 panic。

#### Scenario: 标题缓存从 builder 标题初始化
- **WHEN** builder 标题为 `Some("My App")` 或 `None`
- **THEN** 初始标题缓存分别为 `Some("My App")` 与 `None`

#### Scenario: 标题锁中毒后仍可读写且不 panic
- **WHEN** 标题 `Mutex` 被毒化后调用读写
- **THEN** 读取返回保护值，写入 `"ok"` 后可读回 `"ok"`，不 panic

### Requirement: 异步 setter 队列一致性
`set_cursor_grab`、`set_ignore_cursor_events`、`set_cursor_visible`、`set_content_protection` 在窗口 client 未就绪时 SHALL 排队并在就绪后应用；无窗口 id 时 SHALL 返回 `NotSupported`；`set_cursor_position` SHALL 保持返回 `NotSupported`。

#### Scenario: 客户端未就绪时异步 setter 排队并在就绪后应用
- **WHEN** 有窗口 id 且 client 未就绪 / 已就绪
- **THEN** 决策分别为 `Queue` / `Dispatch`

#### Scenario: 无窗口 id 时异步 setter 返回 NotSupported
- **WHEN** 窗口 id 为 `None`（无论 client 是否就绪）
- **THEN** 决策为 `NotSupported`

#### Scenario: set_cursor_position 保持 NotSupported
- **WHEN** 调用 `set_cursor_position`
- **THEN** 返回 `NotSupported` 错误，消息含 `set_cursor_position is not supported on OHOS`

### Requirement: 子窗口可见性回滚
子窗口 `set_visible(false)` 的平台调用失败时 SHALL 回滚镜像可见状态并记录告警；成功时 SHALL 保留新状态；`set_visible(true)` 的延迟 op 在 replay 丢弃时 SHALL 同样恢复调用前镜像。

#### Scenario: 子窗口隐藏失败回滚镜像可见状态
- **WHEN** 镜像状态为 `{visible: true, minimized: false}`，隐藏调用返回 `Err` 或 `Ok`
- **THEN** 失败时恢复为 `{visible: true, minimized: false}`，成功时变为 `{visible: false, minimized: true}`

#### Scenario: 子窗口显示延迟 op 丢弃回滚镜像
- **WHEN** 镜像状态为 `{visible: false, minimized: true}`，显示 op 排队后 replay 时 bridge client 仍不可解析
- **THEN** 镜像恢复为 `{visible: false, minimized: true}`

### Requirement: WindowResize 派发
Surface 尺寸变化 SHALL 更新内区缓存并去重派发 `Resized`；外框-only 尺寸变化 SHALL 仅更新外框缓存；DefaultXComponent 的尺寸变化 SHALL 归属到实际窗口；`Event::WindowResize` 的 `source` 字段 SHALL 区分 `Window` 与 `Surface` 来源。

#### Scenario: Surface 尺寸变化更新内区缓存并派发 Resized
- **WHEN** `source = Surface`、内区尺寸 `(800, 600)`、上次派发为 `None`
- **THEN** 派发 `Resized(800x600)` 且上次派发缓存更新为 `(800, 600)`

#### Scenario: 重复尺寸变化去重不重复派发
- **WHEN** `source = Surface`、内区尺寸 `(800, 600)`、上次派发为 `Some((800, 600))`
- **THEN** 结果为去重（不派发事件）

#### Scenario: 外框尺寸变化仅更新外框缓存
- **WHEN** `source = Window`、尺寸 `(800, 600)`、上次派发为 `None`
- **THEN** 结果为仅更新外框缓存（不派发 `Resized`）

#### Scenario: DefaultXComponent 尺寸变化归属到实际窗口
- **WHEN** 事件 owner 窗口 id 为 `0` 且已注册实际窗口 id `7`；或 owner 为 `7` 且无注册映射
- **THEN** 解析出的窗口 id 分别为 `7` 与 `7`

### Requirement: IME 与按键事件映射
IME 删除后移与光标移动 SHALL 映射为合成按键；预览、结束预览、选择与扩展动作 SHALL 仅记录调试日志且不误发按键；未知按键 Action SHALL 被忽略而不误判为 `Released`。

#### Scenario: 删除后移与光标移动映射为合成按键
- **WHEN** 收到 `DeleteForward` 或 `MoveCursor` 的 Up/Down/Left/Right
- **THEN** 映射为合成 `Delete` 或 `ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight`

#### Scenario: 预览与选择事件不误发按键并记录调试日志
- **WHEN** 收到 `Preview`、`FinishPreview`、`Selection`、`ExtendAction`
- **THEN** 映射为仅日志（不派发按键事件）

#### Scenario: 未知按键 Action 不派发 Released
- **WHEN** 按键 Action 为 Down、Up 或其他值
- **THEN** 分别返回 `Some(Pressed)`、`Some(Released)`、`None`（忽略）

### Requirement: scancode 双向映射
已知 tao `KeyCode` SHALL 映射为 OHOS scancode 并可逆向还原；未知 scancode SHALL 返回 `KeyCode::Unidentified(NativeKeyCode::Ohos(scancode))`。

#### Scenario: 已知 KeyCode 映射为 scancode 并可逆向还原
- **WHEN** 正向表映射 `2017 -> KeyA`、`2018 -> KeyB`
- **THEN** 反向表 `KeyA -> 2017`，按 scancode `2018` 查找得到 `KeyB`

#### Scenario: 未知 scancode 返回 Unidentified
- **WHEN** 正向表对 scancode `9999` 返回 `Unidentified`，对 `2017` 返回 `KeyA`
- **THEN** `9999` 映射为 `Unidentified(NativeKeyCode::Ohos(9999))`，`2017` 映射为 `KeyA`

### Requirement: request_user_attention 类型传递
`request_user_attention` SHALL 将 `UserAttentionType::Informational` / `Critical` 类型以 `"information"` / `"critical"` 传递到窗口插件契约，`None` SHALL 传递 `"cancel"` 表示取消请求。

#### Scenario: request_user_attention 传递 information/critical 类型
- **WHEN** 类型为 `Informational` 或 `Critical`
- **THEN** 映射结果分别为 `"information"` 与 `"critical"`，ArkTS 侧接收 `kind` 参数并按类型发布通知

#### Scenario: request_user_attention 取消类型清除请求
- **WHEN** 类型为 `None`
- **THEN** 映射结果为 `"cancel"`，ArkTS 侧取消该窗口通知并清除记录

### Requirement: rwh_04/rwh_05 编译期拒绝
OHOS 目标启用 `rwh_04` 或 `rwh_05` feature 时 SHALL 在编译期以明确错误消息拒绝，MUST NOT 依赖运行时 `unreachable!`。

#### Scenario: 启用 rwh_04/rwh_05 时编译期明确拒绝
- **WHEN** 以 `--features rwh_04` 对 OHOS 目标执行 `cargo check -p tao`
- **THEN** 编译失败且错误消息含 `rwh_04/rwh_05 are not supported on OpenHarmony`

### Requirement: EventLoop 初始化与运行
`EventLoop::new` 签名与返回类型 SHALL 保持不变；缺少 `OpenHarmonyApp` 或 bridge runtime 初始化失败时 SHALL 记录初始化错误，`run_return` SHALL 安全返回 0；`run` SHALL 不再使用 `Box::leak`，且 `run` 返回后已注册的事件处理器与事件通道 SHALL 仍由运行循环闭包保活。

#### Scenario: EventLoop 缺少 app 时记录初始化错误且 run 安全返回
- **WHEN** 创建 `EventLoop` 时无可用 `OpenHarmonyApp` 且随后调用 `run_return`
- **THEN** 初始化错误消息含 `OpenHarmonyApp`，`run_return` 返回 0 且不调用事件处理器

#### Scenario: EventLoop::new 返回类型保持兼容
- **WHEN** 编译 `let event_loop: EventLoop<()> = EventLoop::new();`
- **THEN** OHOS 目标编译通过

#### Scenario: run 不泄漏事件循环内存
- **WHEN** 检查 `tao/src/platform_impl/ohos/event_loop.rs` 并运行 `run` / `run_return`
- **THEN** 源码不含 `Box::leak`；`run` 返回后事件处理器仍可被运行循环闭包调用且不 panic

### Requirement: NewWant 解析语义
`NewWant` 空 URI SHALL 派发空 `Opened` 事件；非空 URI 解析失败时 SHALL 记录错误且 MUST NOT 派发 `Opened`。

#### Scenario: NewWant 解析失败不派发空 Opened
- **WHEN** `NewWant` 携带无法解析的 URI（如 `"::bad"`）
- **THEN** URI 解析结果为 `None`，记录错误且不派发 `Opened`

#### Scenario: NewWant 空 URI 仍派发 Opened
- **WHEN** `NewWant` 携带空 URI 或合法 URI `"https://a.example/"`
- **THEN** 解析结果分别为 `Some([])` 与 `Some([url])`，均派发 `Opened`

### Requirement: 生命周期事件映射
`Pause` 主事件 SHALL 派发 `Event::Suspended`；`SaveState` SHALL 仅记录调试日志且不 panic。

#### Scenario: Pause 派发 Suspended 事件
- **WHEN** 事件循环收到 `MainEvent::Pause`
- **THEN** 事件处理器收到 `Event::Suspended`

#### Scenario: SaveState 记录调试日志且不 panic
- **WHEN** 事件循环收到 `MainEvent::SaveState`
- **THEN** 仅记录调试日志，不派发事件且不 panic

### Requirement: 显示器回退
未命名或已断开的显示器 SHALL 使用 `Display {id}` 命名；缩放因子与尺寸回退 SHALL 为确定值。

#### Scenario: 未命名显示器使用 Display {id} 命名
- **WHEN** 显示器 id 为 `3` 且名称为 `None`、`Some("")` 或 `Some("Built-in")`
- **THEN** 名称分别为 `"Display 3"`、`"Display 3"`、`"Built-in"`

#### Scenario: 缩放与尺寸回退有确定值
- **WHEN** 缩放为 `0.0`、`-1.0`、`2.5`，尺寸为 `(0, 0)`、`(800, 0)`
- **THEN** 缩放回退为 `1.0`、`1.0`、`2.5`；尺寸回退为 `(1, 1)`、`(800, 1)`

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
