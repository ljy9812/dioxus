# Spec Delta

## ADDED Requirements

### Requirement: 子窗口背景色透传到 WindowBuilder

OHOS 子窗口配置映射得到的 ARGB 背景色 SHALL 转换为 RGBA 元组并传给 tao
`WindowBuilder::with_background_color`；透明窗口 SHALL 映射为全零 RGBA；未设置背景色时
MUST NOT 调用该 setter；ARGB 转换 SHALL 为纯函数并可 host 测试。

#### Scenario: ARGB 转 RGBA 分量

- **WHEN** 对 `0xC8FF8000`、`0x00000000`、`0xFF112233` 调用 ARGB→RGBA 转换
- **THEN** 依次得到 `(255, 128, 0, 200)`、`(0, 0, 0, 0)`、`(17, 34, 51, 255)`

#### Scenario: 透明与未设置背景色

- **WHEN** 映射属性 `transparent = true` 与未设置背景色两组子窗口配置
- **THEN** 前者背景色 RGBA 为 `Some((0, 0, 0, 0))`；后者为 `None`，不调用 `with_background_color`

### Requirement: 新建窗口事件发送失败取消 pending

`new_window` 发送 `UserWindowEvent::NewWindow` 失败时 SHALL 记录错误并丢弃已创建窗口使
`PendingDesktopContext` 解析为 `Err(Canceled)`；成功时 SHALL 将窗口加入待处理队列并返回可
解析的上下文；`close`/`close_window` 发送失败 SHALL 记录错误且不 panic。

#### Scenario: 新建窗口事件发送失败

- **WHEN** 事件代理发送 `NewWindow` 返回错误
- **THEN** 返回的 `PendingDesktopContext` 解析为 `Err(Canceled)`，不 panic

#### Scenario: 关闭事件发送失败

- **WHEN** 关闭窗口时事件代理发送 `CloseWindow` 返回错误
- **THEN** 记录错误日志，调用不 panic

### Requirement: 多窗口示例消费 PendingDesktopContext

`examples/08-apis/multiwindow.rs` 创建弹出窗口时 SHALL 等待并消费返回的
`PendingDesktopContext`，解析失败 SHALL 记录告警，MUST NOT 直接丢弃返回值。

#### Scenario: 示例等待窗口创建结果

- **WHEN** 检查多窗口示例的 `new_window` 调用
- **THEN** 返回的 pending 经 `resolve().await` 处理，成功路径忽略、失败路径记录 `warn`；示例在 host `cargo check` 通过
