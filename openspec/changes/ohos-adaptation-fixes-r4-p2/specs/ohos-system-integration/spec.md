# ohos-system-integration

## ADDED Requirements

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
OHOS 深链模块 SHALL 暴露 `take_initial_uri()` 与 `take_want_parameters()` 同步封装；启动时 SHALL 拆分 `dioxus.args` 与其余参数并生成 `DeepLinkEvent { uri, parameters }`（parameters 不含 `dioxus.args`），通过 `UserWindowEvent::OhosDeepLink` 与 `use_deep_link_event_handler` 向用户代码派发。

#### Scenario: 启动期拆分
- **WHEN** want 参数包含 `"dioxus.args"` 字符串值与 `"other"` 参数
- **THEN** args 解码结果返回 `Some(vec)`，`DeepLinkEvent.parameters` 不包含 `dioxus.args` 项
- **AND** 缺失 `dioxus.args` 时 args 结果为 `Ok(None)`
- **AND** 启动事件经 `proxy.send_event(UserWindowEvent::OhosDeepLink(event))` 投递，可由 `use_deep_link_event_handler` 观察到；`DeepLinkEvent: Send`

### Requirement: 自启动平台限制显式化
自启动模块 SHALL 提供 `supports_programmatic_toggle() -> bool` 返回 `false`，并在文档中说明 `enable`/`disable` 仅打开系统设置页、`is_enabled` 在 API < 21 恒为 false。

#### Scenario: 能力查询
- **WHEN** 调用 `supports_programmatic_toggle()`
- **THEN** 返回 `false`

### Requirement: 剪贴板错误启发式收紧与新 API
剪贴板读错误降级判断 SHALL 仅在消息包含 `read_pasteboard`、`permission denied`、带剪贴板上下文的 `authorization`、或带 API 13 上下文的 `201` token 时返回 `true`；OHOS 实现 SHALL 暴露 `revision()`、`read_mime`、`write_mime`、`read_records`、`write_records`、`write_uris` 并启用 plugin `api-18` feature。

#### Scenario: 启发式正负例
- **WHEN** 判定 `"native clipboard requires OpenHarmony API 13 or later (201)"`
- **THEN** 返回 `true`
- **AND** `"authorization failed"`、`"native clipboard requires OpenHarmony API 18 (201)"`、`"authorization token missing"` 返回 `false`
- **AND** 既有 4 条权限正例保持 `true`
