# ohos-desktop-runtime-fixes Specification

## Purpose
Define correct runtime behavior for OpenHarmony desktop APIs: global shortcut registration lifecycle and key coverage, non-panicking window/file context APIs, capability-checked title handling, stronger path validation, file dialog parent window propagation, tray defaults, and cleanup of OHOS-dead desktop branches.

## Requirements

### Requirement: 全局快捷键注销无泄漏且状态一致
OHOS 快捷键管理器与注册表 SHALL 保证本地注册表与底层 monitor 状态一致：注销失败时 MUST 保留可重试条目；批量注销 MUST 尝试所有项并返回首个错误；移除全部快捷键 MUST NOT 丢失失败项。

#### Scenario: 单项注销失败保留条目
- **WHEN** 底层 monitor 注销某快捷键返回错误
- **THEN** 本地注册表仍保留该快捷键，monitor 仍受管理，后续可重试注销

#### Scenario: 批量注销遇到中间失败继续处理
- **WHEN** `unregister_all([a,b,c])` 中 b 注销失败
- **THEN** a 与 c 被成功注销，b 保留，返回 b 的首个错误

#### Scenario: remove_all 保留失败项
- **WHEN** 应用调用 `ShortcutRegistry::remove_all` 且部分插件注销失败
- **THEN** 成功项从表移除，失败项保留（无回调）以保持与 monitor 一致，并记录错误

### Requirement: 快捷键映射覆盖数字键盘与扩展键
`key_from_dioxus` 与 `AcceleratorKey` SHALL 支持 `Numpad0..9`、`Pause`、`CapsLock`、`Clear`，并提供唯一 wire 名与有效 OHOS KeyCode；原有 `Num0..9` 到主键盘数字的映射保持不变。

#### Scenario: 新增按键正确映射
- **WHEN** 将 Dioxus `KeyCode::Numpad0..=Numpad9`、`Pause`、`CapsLock`、`Clear` 转为加速键
- **THEN** 分别得到对应 `AcceleratorKey` 变体：wire 名为 `numpad0`..`numpad9`/`pause`/`capslock`/`clear`，OHOS KeyCode 为 2103..2112/2080/2074/2108，全部唯一且非零

#### Scenario: 不支持组合仍被拒绝
- **WHEN** 解析 `ctrl++` 加速键字符串
- **THEN** 返回显式解析/校验错误，不伪造成功

### Requirement: 桌面文件数据名称不 panic
`DesktopFileData::name()` SHALL 返回非 panic 的名称：有 `file_name` 时返回其 lossy 字符串，否则回退到完整路径的 lossy 字符串。

#### Scenario: 根路径或空文件名
- **WHEN** 对 `file_name()` 为 `None` 的路径（如根目录）调用 `name()`
- **THEN** 返回完整路径字符串，不 panic

### Requirement: 待解析窗口上下文不 panic
`PendingDesktopContext::resolve()` 与 `IntoFuture` SHALL 在窗口创建被取消时返回 `Err(Canceled)`，不得 panic；成功时返回 `Ok(DesktopContext)`。

#### Scenario: 窗口创建取消
- **WHEN** 等待一个 sender 已丢弃的 `PendingDesktopContext`
- **THEN** `resolve().await` 与 `.await` 返回 `Err(Canceled)`，不 panic

#### Scenario: 窗口创建成功
- **WHEN** 后台窗口创建发送 `DesktopContext`
- **THEN** `resolve().await` 返回 `Ok(context)`

### Requirement: 窗口标题遵循 OHOS 能力矩阵
OHOS 的 `DesktopDocument::set_title` SHALL 经窗口能力矩阵检查标题支持；无装饰窗口 MUST 被拒绝并记录，不得经 `Deref` 直接绕过矩阵调用 tao；非 OHOS 行为保持不变。

#### Scenario: OHOS 无装饰窗口设置标题
- **WHEN** OHOS 无装饰窗口的文档调用 `set_title("新标题")`
- **THEN** 能力矩阵返回 `UnsupportedTitle`，不调用底层 `window.set_title`

#### Scenario: OHOS 有装饰窗口设置标题
- **WHEN** OHOS 有装饰窗口的文档调用 `set_title("新标题")`
- **THEN** 经能力矩阵调用底层标题设置

### Requirement: 揭示路径校验增强
`url::validate_reveal_path` SHALL 拒绝空/全空白、包含 NUL 或 ASCII 控制字符、非以 `/` 开头的相对路径以及包含 `..` 路径组件的路径，并允许合法绝对目录路径。

#### Scenario: 非法揭示路径被拒绝
- **WHEN** 传入 `""`、`"   "`、`"relative/dir"`、`"/a/../b"` 或含 `\0` 的路径
- **THEN** 返回校验错误

#### Scenario: 合法绝对路径通过
- **WHEN** 传入 `"/storage/Users/currentUser/Documents"`
- **THEN** 校验通过

### Requirement: 文件对话框父窗口 ID 透传
OHOS `file_dialog::show` SHALL 在完成选项校验后把非负 `parent_window_id` 传给插件 `PluginOptions`；负值 MUST 在校验阶段被拒绝。

#### Scenario: 正父窗口 ID 透传
- **WHEN** 以 `parent_window_id = 42` 调用 OHOS 文件对话框
- **THEN** 构造的插件选项包含 `parent_window_id = Some(42)`

#### Scenario: 负父窗口 ID 被拒绝
- **WHEN** 以 `parent_window_id = -1` 调用选项校验
- **THEN** 校验返回错误且不调用插件

### Requirement: 托盘默认快捷操作与右键契约
`TrayQuickOperation` 默认 `ability_name` SHALL 为空字符串，表示不请求快捷操作面板，与示例契约一致；右键点击 MUST 交付给用户事件 hook 但不触发内置窗口显示或聚焦动作；托盘初始化线程失败 MUST 复位全局状态。

#### Scenario: 默认载荷不请求快捷操作
- **WHEN** 以 `TrayItem::new(valid_icon)` 且未显式设置快捷操作构建载荷
- **THEN** `ability_name == ""`，其余默认字段保持不变

#### Scenario: 右键无内置窗口动作
- **WHEN** 应用收到托盘 `RightClick` 且 `use_tray_icon_event_handler` 已注册
- **THEN** 用户 hook 收到事件，内置路径不改变窗口可见性或焦点

#### Scenario: 托盘事件线程启动失败
- **WHEN** 托盘事件转发线程创建失败
- **THEN** 全局托盘客户端与托盘项状态为空，后续调用返回 `TrayError::BridgeUnavailable`

### Requirement: 拖动窗口失败可见
`DesktopService::drag()` SHALL 在窗口拖动请求返回错误时记录日志而非静默丢弃。

#### Scenario: 拖动窗口返回错误
- **WHEN** 全屏检查通过但底层 `drag_window()` 返回错误
- **THEN** 该错误被记录到日志，不 panic

### Requirement: OHOS 桌面死代码清理
OHOS 运行时 SHALL NOT 编译仅属于桌面 Windows/Linux/macOS 的事件匹配分支；`WindowsDrag*` 事件及其生产/消费路径 MUST 仅在 Windows 目标编译；菜单事件转换函数 SHALL 被生产转发线程实际使用而非无消费者。

#### Scenario: OHOS 编译不含桌面事件分支
- **WHEN** 以 OHOS 目标编译 desktop crate
- **THEN** `launch_ohos` 不含 `GlobalHotKey/MudaMenu/TrayMenu/TrayIcon` 桌面匹配分支，`WindowsDrag*` 变体与分支不参与编译

#### Scenario: 菜单纯转换有生产消费者
- **WHEN** OHOS 菜单转发线程收到插件点击或打开事件
- **THEN** 通过 `menu_event_from_click`/`menu_event_from_open` 生成 `ItemClick`/`WillOpen` 事件并发送到事件循环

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
