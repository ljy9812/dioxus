# Spec Delta

## ADDED Requirements

### Requirement: QueryResult 反序列化失败向等待方返回错误

桌面运行时收到无法反序列化为 `QueryResult` 的查询响应时 SHALL 按响应中的 query id 向等待方返回 `Err`（错误文本包含 `Invalid query result`）；无法提取 id 或找不到等待方时 SHALL 记录告警且 MUST NOT panic 或静默丢弃。

#### Scenario: 非法 QueryResult 回错给等待方

- **WHEN** 收到 `{"id":7,"method":"bogus"}` 这类无法反序列化的响应，且 id 7 有挂起查询
- **THEN** 挂起查询收到 `Err`，错误文本包含 `Invalid query result`；解析 helper 返回错误且 `query_result_id` 得到 `Some(7)`

#### Scenario: 无法提取 id 时记录告警不 panic

- **WHEN** 收到缺少 `id` 字段的非法响应（如 `{"method":"bogus"}`）
- **THEN** `query_result_id` 返回 `None`，运行时记录告警，不 panic 且不影响其他查询

### Requirement: 快捷键注销失败回滚保持表项一致

OHOS 快捷键后端注销失败时 SHALL 尝试以原 spec 重新注册以恢复表项；回滚成功时表项恢复为活跃 monitor，回滚失败时 SHALL 保留可重试条目（无 monitor 标记）并记录错误，后续注销 SHALL 先恢复再注销；未知 id 返回 `NotRegistered`。

#### Scenario: 注销成功移除条目

- **WHEN** 对存在的条目调用释放，底层注销成功
- **THEN** 条目从表中移除并返回 `Ok(())`

#### Scenario: 注销失败且回滚成功恢复条目

- **WHEN** 底层注销返回错误，重新注册成功
- **THEN** 返回映射后的错误，表中恢复含 monitor 与原 spec 的条目

#### Scenario: 注销失败且回滚失败保留可重试条目

- **WHEN** 底层注销返回错误，重新注册也失败
- **THEN** 返回映射后的错误，表中保留 monitor 为空的条目与原 spec，并记录错误日志

#### Scenario: 无 monitor 条目重试注销

- **WHEN** 对 monitor 为空的残留条目调用释放，恢复成功且随后注销成功
- **THEN** 条目从表中移除并返回 `Ok(())`；若恢复失败则保留该条目并返回 `Backend` 错误（消息含 `failed to restore`）

#### Scenario: 未知 id 返回 NotRegistered

- **WHEN** 对不存在的 id 调用释放
- **THEN** 返回 `HotkeyError::NotRegistered(id)`

### Requirement: 图标路径加载按请求尺寸缩放

托盘图标、菜单图标与窗口 `Icon` 从路径加载图标时 SHALL 在给定 `size = Some((w, h))` 时把解码后的 RGBA 图像缩放到该尺寸；`size = None` 时保留原尺寸；宽或高为 0 的请求尺寸 SHALL 返回错误且不 panic。

#### Scenario: 指定尺寸缩放

- **WHEN** 以 4×4 纯红 RGBA 图像和 `Some((2, 2))` 调用缩放 helper
- **THEN** 返回 2×2（8 字节）全红像素，宽度与高度均为 2

#### Scenario: 未指定尺寸保留原图

- **WHEN** 以 4×4 图像和 `None` 调用缩放 helper
- **THEN** 返回 4×4（16 字节）原像素，宽度与高度均为 4

#### Scenario: 零尺寸被拒绝

- **WHEN** 以 `Some((0, 2))` 调用缩放 helper
- **THEN** 返回错误，文本包含 `icon size must be non-zero`

### Requirement: 事件转换器降级不 panic

`SerializedHtmlEventConverter` 的 21 个事件转换方法 SHALL 在 `PlatformEventData` 无法 downcast 为预期序列化类型时记录告警并返回受控默认事件，MUST NOT 使用 `unwrap` 导致 panic；类型匹配时 SHALL 保留原有转换结果。

#### Scenario: 错误事件数据返回默认事件

- **WHEN** 以不匹配的 `PlatformEventData` 调用全部 21 个转换方法
- **THEN** 均不 panic；坐标默认为 `(0.0, 0.0)`，鼠标按钮集为空，修饰键为默认，键与代码为未识别，文件与表单值为空，图片 `load_error` 为 false

#### Scenario: 正确数据正常转换

- **WHEN** 以匹配的序列化事件数据调用对应转换方法
- **THEN** 返回的数据与序列化值一致（坐标、按钮、文本等保留）

### Requirement: WebView 事件处理失败返回受控响应

`handle_event` 在请求处理失败时 SHALL 记录错误并返回 HTTP 500 空响应体，MUST NOT panic；`handle_html_event` 在桌面上下文已释放时 SHALL 记录告警并返回默认同步事件响应（`SynchronousEventResponse::default()`，`preventDefault = false`）。

#### Scenario: 事件处理失败返回 500

- **WHEN** 事件处理返回错误（如非法 JSON 解析错误）
- **THEN** 响应状态码为 500、响应体为空，调用不 panic

#### Scenario: 上下文关闭后返回默认事件

- **WHEN** 桌面上下文 `Weak` 升级失败时收到 HTML 事件
- **THEN** 返回 `SynchronousEventResponse::default()`（`preventDefault = false`），不 panic

### Requirement: 文档与元素上下文关闭返回受控错误

文档 `eval` 在上下文关闭时 SHALL 返回失败的 evaluator（join/send/recv 均返回 `EvalError::Communication`），MUST NOT panic；元素查询、滚动与聚焦在上下文关闭时 SHALL 返回 `OperationFailed` 错误（`DesktopQueryError::Closed`，消息含 `no longer available`），序列化失败 SHALL 返回 `DesktopQueryError::Serialize`。

#### Scenario: 文档关闭后 eval 返回错误

- **WHEN** 对失败的 evaluator 调用 `poll_join`、`send` 或 `poll_recv`
- **THEN** 均返回包含 `window closed` 的 `EvalError::Communication`，不 panic

#### Scenario: 元素上下文关闭返回错误

- **WHEN** 对上下文已释放的元素调用 getter、`scroll_to`、`scroll` 或 `set_focus`
- **THEN** 返回 `OperationFailed`，其 `DesktopQueryError::Closed` 显示消息包含 `no longer available`

#### Scenario: 序列化错误映射

- **WHEN** 构造 `DesktopQueryError::Serialize("x")` 并显示
- **THEN** 显示文本包含 `Failed to serialize`

### Requirement: 自定义 index 注入与错误响应无 panic

桌面协议处理 SHALL 在自定义 index 缺少 `</head>` 或 `</body>` 时记录告警并跳过对应注入，仍返回 index 响应，MUST NOT panic；构造错误响应 SHALL 使用无 `unwrap` 的方式设置状态码与响应体。

#### Scenario: 标签存在与缺失

- **WHEN** 对 `"<head></head>"` 注入 `<script>` 并对 `"<body></body>"` 注入 head 内容
- **THEN** 前者返回 true 且内容变为 `"<head><script></script></head>"`；后者返回 false 且内容不变

#### Scenario: 错误响应设置状态码

- **WHEN** 调用 `error_response(500, b"err".to_vec())`
- **THEN** 响应状态码为 500、响应体为 `b"err"`，不 panic

### Requirement: 窗口事件发送结果受控处理

`new_window` 在发送新建窗口事件失败时 SHALL 记录错误并使返回的 `PendingDesktopContext` 解析为 `Err(Canceled)`（通过丢弃窗口 sender），MUST NOT panic；`close`/`close_window` 发送失败 SHALL 记录错误且不 panic。

#### Scenario: 事件发送结果报告

- **WHEN** 调用 `report_send_event` 传入成功结果与错误结果
- **THEN** 成功返回 true；错误返回 false 并记录错误，不 panic

#### Scenario: 新建窗口发送失败取消 pending

- **WHEN** `send_event(NewWindow)` 返回错误
- **THEN** 返回的 `PendingDesktopContext` 解析为 `Err(Canceled)`，不 panic

### Requirement: 零消费方桌面 API 移除

桌面 crate SHALL 移除零消费方的 `Config::pre_rendered`、`Config::resource_dir` 字段与 `with_resource_directory`、`with_prerendered` 方法，以及空结构体 `DesktopDataTransfer` 及其导出；移除后 crate 在 host 目标无 dead_code 告警。

#### Scenario: 符号与导出不存在

- **WHEN** 搜索桌面 crate 源码与导出
- **THEN** 不存在 `pre_rendered`、`resource_dir`、`with_resource_directory`、`with_prerendered`、`DesktopDataTransfer` 符号；`cargo check`/`clippy -D warnings` 通过
