# ohos-system-integration Specification

## Purpose
让 OpenHarmony 应用打开外部链接、在文件管理器中定位目录、读取深链、查询与跳转自启
设置，并申请系统权限。

## Requirements

### Requirement: 打开外部 URL

OHOS 应用 SHALL 能打开外部 URL；URL 必须带非空 scheme 且不含空白。

#### Scenario: 合法绝对 URL
- **WHEN** 传入 `https://example.com`、`mailto:a@b`、`myapp://open/path` 或
  `http+unix://x`
- **THEN** 校验通过并调用系统链接打开器

#### Scenario: 缺少 scheme
- **WHEN** 传入空字符串、`example.com` 或 `https:`
- **THEN** 校验失败，错误说明 URL 必须是带 scheme 的绝对地址

#### Scenario: 含空白
- **WHEN** 传入 `https://exa mple.com` 或 ` https://x`
- **THEN** 校验失败，错误说明 URL 不能包含空白

### Requirement: 在文件管理器中定位目录

OHOS 应用 SHALL 能在系统文件管理器中打开指定绝对目录；空路径 SHALL 被拒绝。

#### Scenario: 空 reveal 路径
- **WHEN** 传入空字符串或仅含空白的路径
- **THEN** 校验失败并返回错误

#### Scenario: 绝对路径打开文件管理器
- **WHEN** 传入存在的绝对目录路径（如 `/storage/Users/currentUser/Documents`）
- **THEN** 系统文件管理器打开该目录

### Requirement: 深链初始与最新 URI

OHOS 应用 SHALL 能读取冷启动 want 的初始 URI 与最近一次 want 的 URI；普通启动无
URI 时 SHALL 返回空。

#### Scenario: 普通启动无 URI
- **WHEN** 应用由桌面图标普通启动，未携带深链
- **THEN** 读取初始 URI 返回 `None`

#### Scenario: 深链启动设置初始 URI
- **WHEN** 应用由 `dioxusrunner://demo` 外部拉起
- **THEN** 读取初始 URI 返回 `Some("dioxusrunner://demo")`

#### Scenario: onNewWant 更新最新 URI
- **WHEN** 应用已运行，收到第二个深链 want
- **THEN** 最新 URI 变为第二个 want 的值，初始 URI 保持冷启动值不变

### Requirement: 自启设置

OHOS 应用 SHALL 能查询自启状态并打开系统自启设置页；API 21 以下查询 SHALL 返回
`false`。

#### Scenario: API 21 以下自启为 false
- **WHEN** 系统 API 版本低于 21，查询自启状态
- **THEN** 返回 `false`，不产生错误

#### Scenario: API 21+ 查询与设置页
- **WHEN** 系统 API 版本为 21 或更高，查询自启状态并调用 enable 或 disable
- **THEN** 查询返回系统当前状态，enable/disable 打开系统“应用启动管理”设置页

### Requirement: 申请系统权限

OHOS 应用 SHALL 能向系统申请一组权限；空列表或空白权限名 SHALL 被拒绝；结果 SHALL
与请求顺序一致。

#### Scenario: 空权限列表被拒绝
- **WHEN** 传入空列表或仅含空白字符串的列表
- **THEN** 返回错误，错误说明权限列表必须包含非空权限名

#### Scenario: 结果与请求顺序一致
- **WHEN** 请求 `["ohos.permission.CAMERA", "ohos.permission.MICROPHONE"]`
- **THEN** 返回两项结果，权限名顺序与请求一致

#### Scenario: 系统权限对话框
- **WHEN** 在设备上请求未授予的权限
- **THEN** 系统弹出权限对话框并列出所请求的权限

### Requirement: 外部 URL 单次校验与 detached 任务错误可返回

OHOS 打开外部 URL SHALL 仅校验一次 URL（`open_url` 校验后桥接层不再重复校验）；
`open_url_detached` SHALL 在非法 URL 时同步返回 `Err`，合法 URL 时返回可等待的
`DetachedUrlTask`，等待结果 SHALL 返回后台打开的成功或错误（含线程内桥接错误）；任务被取消
SHALL 解析为错误；fire-and-forget 调用方 SHALL 继续兼容（忽略任务不 panic）。

#### Scenario: 非法 URL 同步拒绝

- **WHEN** 以空串、`example.com`、`https:`、`https://exa mple.com` 或前导空白 `" https://x"` 调用 `open_url_detached`
- **THEN** 立即返回 `Err`，不启动线程或平台打开

#### Scenario: detached 任务返回完成结果

- **WHEN** 以 `Ok(())` 或 `Err("boom")` 构造完成任务的 `DetachedUrlTask` 并等待
- **THEN** 分别返回 `Ok(())` 与 `Err("boom")`

#### Scenario: 后台线程任务回传结果

- **WHEN** 通过后台线程任务执行返回 `Ok(())` 或 `Err("boom")` 的闭包并等待
- **THEN** 分别返回对应结果；闭包错误被记录日志

#### Scenario: 任务取消返回错误

- **WHEN** 结果发送端被丢弃后等待 `DetachedUrlTask`
- **THEN** 返回 `Err`，文本包含 `canceled`

#### Scenario: OHOS 桥接层不重复校验

- **WHEN** 检查 `packages/desktop/src/url.rs` 的 OHOS 桥接实现
- **THEN** `open_validated_url` 不调用 `validate_url`；`open_url` 与 `open_url_detached` 各自仅校验一次

### Requirement: 通知暴露上游字段
OHOS 通知 SHALL 支持 `actions`、`silent`、`group`、`sender_name`、`image`、`avatar`、`slot`（含 `with_social(bool)` 映射 `"social"`/`"default"`）；校验错误文案 SHALL 与 plugin 一致：`"Notification supports at most 3 actions"`、`"Invalid notification tag, title, body or action"`、`"Notification image exceeds 16 MiB"`、`"Unsupported notification slot '{slot}'"`；旧 `icon`/`with_icon` SHALL 继续工作并映射到 `avatar`。

#### Scenario: 通知字段校验
- **WHEN** 构造包含 4 个 action 的通知
- **THEN** `validate()` 返回 `"Notification supports at most 3 actions"`
- **AND** action 的 `id` 或 `label` 空白返回 `"Invalid notification tag, title, body or action"`
- **AND** `image`/`avatar`/`icon` 超过 16 MiB 返回 `"Notification image exceeds 16 MiB"`
- **AND** `slot = "bad"` 返回 `"Unsupported notification slot 'bad'"`
- **AND** `slot = Some("default")` 通过校验，`with_social(true)` 后 `slot` 为 `Some("social")`

### Requirement: 深链 take_* 封装与事件推送
OHOS 深链模块 SHALL 暴露 `take_initial_uri()` 与 `take_want_parameters()` 同步封装；启动时 SHALL 拆分 `dioxus.args` 与其余参数并生成 `DeepLinkEvent { uri, parameters }`（parameters 不含 `dioxus.args`），通过 `UserWindowEvent::OhosDeepLink` 与 `use_deep_link_event_handler` 向用户代码派发。`OhosDeepLink` SHALL 仅作为启动期一次性事件；运行期 `onNewWant` 更新 SHALL 仅通过 `deep_link::latest_uri()` 轮询可见，文档 SHALL 说明上游无运行期推送订阅 API 的平台限制，且实现 MUST NOT 伪造运行期推送发送点。

#### Scenario: 启动期拆分
- **WHEN** want 参数包含 `"dioxus.args"` 字符串值与 `"other"` 参数
- **THEN** args 解码结果返回 `Some(vec)`，`DeepLinkEvent.parameters` 不包含 `dioxus.args` 项
- **AND** 缺失 `dioxus.args` 时 args 结果为 `Ok(None)`
- **AND** 启动事件经 `proxy.send_event(UserWindowEvent::OhosDeepLink(event))` 投递，可由 `use_deep_link_event_handler` 观察到；`DeepLinkEvent: Send`

#### Scenario: 运行期无推送订阅限制
- **WHEN** 检查 `ipc.rs`、`deep_link.rs` 与 `launch_ohos.rs` 生产源码
- **THEN** `OhosDeepLink` 文档包含 `startup` 且不含 `runtime event`
- **AND** `deep_link.rs` 文档包含 `latest_uri` 与运行期无推送订阅（`plugin-deep-link` 无订阅 API）限制说明
- **AND** `deep_link.rs` 生产段不含 `send_event(UserWindowEvent::OhosDeepLink`
- **AND** `launch_ohos.rs` 的 `OhosDeepLink(_)` 匹配臂带注释说明事件已由 `app.tick`/`apply_event` 分发

### Requirement: 自启动平台限制显式化
自启动模块 SHALL 提供 `supports_programmatic_toggle() -> bool` 返回 `false`，并在文档中说明 `enable`/`disable` 仅打开系统设置页、`is_enabled` 在 API < 21 恒为 false。

#### Scenario: 能力查询
- **WHEN** 调用 `supports_programmatic_toggle()`
- **THEN** 返回 `false`

### Requirement: 剪贴板错误启发式收紧与新 API
剪贴板读错误降级判断 SHALL 仅在消息包含 `read_pasteboard`、`permission denied`、带剪贴板上下文的 `authorization`、或带独立 `API 13`/`API-13` 上下文 token 的独立 `201` token 时返回 `true`（大小写不敏感）；`API 13` 上下文 SHALL 按非字母数字分词为独立 token（`api` 与 `13` 相邻，或单 token `api13`），`API 130` MUST NOT 视为 API 13 上下文；OHOS 实现 SHALL 暴露 `revision()`、`read_mime`、`write_mime`、`read_records`、`write_records`、`write_uris` 并启用 plugin `api-18` feature；启发式 SHALL 拒绝空串、非独立 `201` token、`API 130 (201)` 与无剪贴板上下文的 `authorization`。

#### Scenario: 启发式正负例
- **WHEN** 判定 `"native clipboard requires OpenHarmony API 13 or later (201)"`
- **THEN** 返回 `true`
- **AND** `"authorization failed"`、`"native clipboard requires OpenHarmony API 18 (201)"`、`"authorization token missing"` 返回 `false`
- **AND** 既有 4 条权限正例保持 `true`

#### Scenario: 启发式边界 token 与大小写
- **WHEN** 以 `""`、`"2010"`、`"OpenHarmony API 130 (201)"`、`"OpenHarmony API 13 (201)"`、`"API-13 required (201)"`、`"API 13 without token"`、`"READ_PASTEBOARD"`、`"Permission Denied"`、`"authorization clipboard"`、`"authorization"` 调用降级判断
- **THEN** 依次返回 `false`、`false`、`false`、`true`、`true`、`false`、`true`、`true`、`true`、`false`

### Requirement: 快捷键非 OHOS 解析无 panic
非 OHOS 的 `IntoAccelerator for &str` SHALL NOT 使用 `unwrap()`；非法快捷键字符串 SHALL 记录
`tracing::warn!` 并返回 `HotKey::new(None, Code::Unidentified)` 哨兵。OHOS 侧 SHALL 保持仅 `Pressed`
状态文档与 `supports_key_release() == false`；`Clear` SHALL 无 keycode 并在注册时拒绝。

#### Scenario: 非法快捷键串不 panic
- **WHEN** 在非 OHOS host 以 `"NotAKey"` 构造 `IntoAccelerator`
- **THEN** 返回 `HotKey { id: None, key: Code::Unidentified }` 且不 panic；`"Ctrl+Shift+A"` 正常解析

#### Scenario: 生产段无 unwrap
- **WHEN** 检查 `shortcut.rs` 生产段非 OHOS `IntoAccelerator for &str` 块
- **THEN** 不含 `.unwrap()`

#### Scenario: Pressed-only 与 Clear
- **WHEN** 检查 `shortcut.rs` 与 `accelerator.rs` 生产段并运行相关测试
- **THEN** `supports_key_release` 返回 `false`，文档含仅 `Pressed` 说明；`Clear` 无 keycode，`ut_clear_key_is_rejected_on_ohos` 通过且文档含拒绝说明

### Requirement: autostart 错误原因透传
`autostart.rs` SHALL 使用 `anyhow::Error::new(error).context("...")`（`napi_ohos::Error<Status>`
实现 `std::error::Error + Send + Sync`）保留插件错误原因；`supports_programmatic_toggle()` SHALL 返回
`false`，文档 SHALL 记录 API<21 边界。

#### Scenario: 错误保留原因
- **WHEN** 检查 `autostart.rs` 生产段并运行测试
- **THEN** 生产段含 `anyhow::Error::new(error).context(` ≥4 次且不含 `anyhow!(error.to_string())`；`supports_programmatic_toggle()` 返回 `false`；文档含 `API 21` 说明

### Requirement: notification 自动订阅评估结论与 PM 交接
`notification.rs` SHALL NOT 实现自动订阅，SHALL NOT 调用 `requestEnableNotification`/
`isNotificationEnabled`；模块与 `parse_response` 文档 SHALL 说明响应 URI 经 `onNewWant` 交付、自动
订阅不支持（引用 p3 设计 D13）与显式授权由 bridge publish 路径处理；显式授权请求/状态查询 API 因
deps-tauri3 `plugin-notification` 未暴露且属 p3 文件，SHALL 作为 PM 交接项声明。

#### Scenario: 无自动订阅调用且文档引用 p3 结论
- **WHEN** 检查 `notification.rs` 生产段
- **THEN** 不含 `requestEnableNotification`/`isNotificationEnabled`/`auto_subscribe`；文档含 `onNewWant`、`p3` 与 `auto-subscribe`/`自动订阅` 说明

### Requirement: clipboard HTML 读语义文档
`clipboard.rs` 文档 SHALL 说明 `read_html` 经 `text/html` MIME 读取、系统剪贴板可能仅返回纯文本
或省略 HTML 片段，调用方应处理 `None`/纯文本降级；`revision()` 文档 SHALL 保持 API 18+、非订阅、
非全局单调说明。

#### Scenario: HTML 语义与 revision 文档
- **WHEN** 检查 `clipboard.rs` 生产段文档
- **THEN** 含 `text/html`、纯文本/HTML 降级说明与 `API 18` revision 说明
