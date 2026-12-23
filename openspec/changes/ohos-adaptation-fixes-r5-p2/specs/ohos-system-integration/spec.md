# Spec Delta: ohos-system-integration

## MODIFIED Requirements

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
