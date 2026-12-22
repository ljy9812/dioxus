# Spec Delta: ohos-webview-capabilities

## REMOVED Requirements

### Requirement: Cookie 读写验证
**Reason**: OHOS `delete_cookie` 由静默 no-op 改为返回明确的 `OpenHarmonyWebviewError`，原需求中「`delete_cookie` 的 no-op 行为文档化」与场景「delete_cookie OHOS no-op 文档」失效。
**Migration**: 由新增需求「Cookie 读写与 delete_cookie 显式错误」替代；runner 的 `webview.cookie_roundtrip` 用例与失败判 `Fail` 语义不变。

## ADDED Requirements

### Requirement: Cookie 读写与 delete_cookie 显式错误
runner SHALL 提供 `webview.cookie_roundtrip`（SideEffect）用例：向带 Domain 的 cookie 写入值并通过 `cookies_for_url` 轮询读回，不依赖网络请求；失败、超时或缺失 SHALL 判为 `Fail`。OHOS 上 `delete_cookie` SHALL 返回明确的 `OpenHarmonyWebviewError` 且不作为设备验证项。

#### Scenario: Domain cookie 读回
- **WHEN** 构造 name 为 `runner_cookie`、value 为 `runner-value`、domain 为 `runner.invalid`、path 为 `/` 的 cookie 并写入，随后轮询 `cookies_for_url("https://runner.invalid/")`
- **THEN** 在超时内读回的 cookie 列表包含该 name/value，用例返回 `Pass`

#### Scenario: cookie 失败判 Fail
- **WHEN** `set_cookie` 返回错误或轮询超时仍未读回目标 cookie
- **THEN** 用例返回带原因的 `Fail`

#### Scenario: delete_cookie OHOS 明确错误
- **WHEN** 阅读 OHOS WebView cookie 能力文档或设计说明
- **THEN** 明确指出 OHOS `delete_cookie` 返回 `OpenHarmonyWebviewError`（不清理任何 cookie）、不纳入设备自动验证
