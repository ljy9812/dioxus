# ohos-deps-ability-plugins Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r3-p3. Update Purpose after archive.

## Requirements

### Requirement: 窗口置顶 API 门控
窗口置顶请求 SHALL 在 SDK API 低于 14 时返回明确的不支持错误，API 14 及以上 SHALL 正常派发。

#### Scenario: API<14 时 set_window_topmost 返回不支持错误
- **WHEN** SDK API 版本为 13 时调用窗口置顶
- **THEN** 返回 `Err`，消息含 `API 14`

#### Scenario: API>=14 时 set_window_topmost 正常派发
- **WHEN** SDK API 版本为 14 或 20 时调用窗口置顶
- **THEN** 门控返回 `Ok(())` 并正常派发请求

### Requirement: 窗口 attention 类型校验
窗口插件 `request_user_attention` SHALL 仅接受 `information`、`critical` 或取消（`None` 归一化为 `"cancel"`）三种类型，其他类型 SHALL 返回参数错误；`WindowUserAttentionRequest` 契约 SHALL 携带 `window_id` 与 `kind: String`。

#### Scenario: window 插件传递合法 attention 类型
- **WHEN** 类型为 `Some("information")`、`Some("critical")`、`None`
- **THEN** 归一化结果为 `Ok("information")`、`Ok("critical")`、`Ok("cancel")`

#### Scenario: 非法 attention 类型返回参数错误
- **WHEN** 类型为 `Some("bogus")` 或 `Some("")`
- **THEN** 返回 `Err`，消息含 `attention`

### Requirement: 自启动 API 门控
自启动查询 SHALL 在 SDK API 低于 21 时返回明确的不支持错误，API 21 及以上 SHALL 返回实际状态；自启动设置页为同一页面属平台限制并 SHALL 文档化。

#### Scenario: API<21 时 is_enabled 返回不支持错误
- **WHEN** SDK API 版本为 20 时查询自启动状态
- **THEN** 返回 `Err`，消息含 `API 21`

#### Scenario: API>=21 时 is_enabled 返回实际状态
- **WHEN** SDK API 版本为 21 时查询自启动状态
- **THEN** 门控返回 `Ok(())` 并继续查询实际状态

### Requirement: 剪贴板 HTML 读取与解码错误
剪贴板读取 SHALL 支持 `text/html` 条目并写入 `ClipboardContent.html`；非法 UTF-8 HTML SHALL 返回 `InvalidText` 错误；图片解码失败 SHALL 返回可识别错误（`InvalidImage`/`UnsupportedDimensions`/`BudgetExceeded`/`DecodeFailed`）并在写入路径记录告警。

#### Scenario: 读取剪贴板返回 HTML 内容
- **WHEN** 剪贴板含 `text/plain = "a"` 与 `text/html = "<b>x</b>"`
- **THEN** 结果为 `text = Some("a")`、`html = Some("<b>x</b>")`；无 HTML 条目时 `html = None`

#### Scenario: 非法 UTF-8 HTML 返回 InvalidText 错误
- **WHEN** `text/html` 条目字节为 `[0xff]`
- **THEN** 返回 `Err(InvalidText { mime: "text/html" })`

#### Scenario: 非法图片字节返回解码错误
- **WHEN** 图片字节非法或尺寸越界、预算不足、解码闭包返回错误
- **THEN** 分别返回 `Err(PixelMapDecodeError::InvalidImage)`、`Err(UnsupportedDimensions)`、`Err(BudgetExceeded)`（预算不变）、`Err(DecodeFailed)`（预算恢复）；解码闭包返回 `None` 且输入为 `b"not-an-image"` 时为 `InvalidImage`

### Requirement: accessibility 退订失败回滚
无障碍状态退订调用失败或被拒绝时 SHALL 恢复先前注册的状态变化处理器。

#### Scenario: 退订失败恢复先前订阅处理器
- **WHEN** 退订调用返回 `Err` 或返回 `accepted = false`
- **THEN** 处理器槽位恢复为原处理器；退订成功时槽位为空

### Requirement: 资源管理器锁中毒可观测
资源管理器锁中毒时 `resource_manager_result` SHALL 返回错误，`resource_manager` SHALL 记录告警并返回 `None`。

#### Scenario: 锁中毒时 resource_manager_result 返回错误且 resource_manager 返回 None
- **WHEN** 资源管理器 `RwLock` 被毒化后调用两个接口
- **THEN** `resource_manager_result()` 返回 `Err`，`resource_manager()` 返回 `None`

### Requirement: 几何与布局回退可观测
窗口几何查询 SHALL 提供 `Option` 版本 `try_window_rect_for` 与 `try_content_rect_for` 并被既有 `window_rect_for`/`content_rect_for` 消费（回退默认零矩形）；布局缩放查询失败 SHALL 记录告警并回退 1.0；未命名显示器 SHALL 使用 `Display {id}` 命名；内区尺寸更新 SHALL 保留 drawable 的窗口相对 `left`/`top` 偏移并仅更新宽高。

#### Scenario: 窗口几何 Option 查询与旧回退接口并存
- **WHEN** 查询未知窗口 id 与已知窗口 id 的几何
- **THEN** 未知 id：`try_window_rect_for` 与 `try_content_rect_for` 均返回 `None`，`window_rect_for` 与 `content_rect_for` 均返回默认零矩形；已知 id：`try_window_rect_for` 等于 `window_rect_for` 且 `try_content_rect_for` 等于 `content_rect_for`

#### Scenario: 布局缩放失败记录告警并回退 1.0
- **WHEN** 布局缩放查询返回错误
- **THEN** 记录告警并返回 `1.0`

#### Scenario: 未命名显示器回退使用 Display {id}
- **WHEN** 显示器 id 为 `7` 且名称缺失
- **THEN** 回退名称为 `"Display 7"`，缩放失败回退 `1.0`

#### Scenario: set_inner_rect_size 保留 drawable 偏移并更新尺寸
- **WHEN** outer 为 `(left=100, top=200, width=400, height=300)`、drawable 为 `(left=10, top=20, width=300, height=250)`，调用 `set_inner_rect_size(id, 320, 260)`
- **THEN** drawable 更新为 `(left=10, top=20, width=320, height=260)`，`inner_rect_for` 为 `(left=110, top=220, width=320, height=260)`，outer 不变；无 drawable 快照时 drawable 为 `(left=0, top=0, width=320, height=260)`

### Requirement: 软键盘失败可观测
软键盘显示失败 SHALL 记录错误日志并可通过查询接口获取最近错误。

#### Scenario: 软键盘显示失败记录错误并可查询最近错误
- **WHEN** 显示软键盘的底层调用返回 `Err("no ime")`
- **THEN** 返回 `Err`，`last_keyboard_error()` 返回 `Some("no ime")`；后续成功时清空为 `None`

### Requirement: WindowResize 事件来源标识
`Event::WindowResize` SHALL 携带 `source: ResizeSource`（`Window` 或 `Surface`）以区分外框与 Surface 尺寸变化。

#### Scenario: WindowResize 事件携带来源标识
- **WHEN** 构造 `Event::WindowResize { window_id: 7, size, source: ResizeSource::Window }` 与 `source: ResizeSource::Surface`
- **THEN** 两个事件的 `source` 字段分别等于 `Window` 与 `Surface`，可直接比较区分

### Requirement: 合成 rect 刷新入口
ArkTS `WindowManager` SHALL 提供 `notifyWindowRectLayout(windowId)`，对主窗口与受管窗口读取 rect 快照并经 `events.rectChange` 分发且调用 `BridgeHostRegistry.refreshComponentWindowRect`；主窗口装饰变化与 WebView 区域变化 SHALL 调用该入口。

#### Scenario: 主窗口装饰或 WebView 区域变化触发合成 rect 刷新
- **WHEN** 检查 ArkTS `WindowManager.ets` 与 `WebviewBuilder.ets`
- **THEN** `WindowManager.ets` 定义 `notifyWindowRectLayout` 且 `setDecorationsForWindow` 调用它；`WebviewBuilder.ets` 的 `handleWebviewAreaChange` 调用 `notifyWindowRectLayout(data.windowId ?? 0)`；真机行为记录到 manual-tests 第十六章并标注「待真机验证」
