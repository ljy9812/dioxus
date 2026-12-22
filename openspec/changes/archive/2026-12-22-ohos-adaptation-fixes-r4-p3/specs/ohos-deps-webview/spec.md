# Spec Delta: ohos-deps-webview

## ADDED Requirements

### Requirement: delete_cookie 与 focus_parent 显式不支持错误
OHOS 上 wry `WebView::delete_cookie` 与 `WebView::focus_parent` SHALL 返回 `Err(Error::OpenHarmonyWebviewError(_))` 且错误消息为固定文案，MUST NOT 返回 `Ok(())`；`focus_parent` 失败时 MUST NOT 将焦点移到 webview；`wry/src/lib.rs` 两方法文档 SHALL 同步为返回该错误。

#### Scenario: delete_cookie 返回显式错误
- **WHEN** 在 OHOS 上调用 `WebView::delete_cookie`
- **THEN** 返回 `Err(Error::OpenHarmonyWebviewError(msg))`，`msg` 等于 `delete_cookie is not supported on OHOS: the platform exposes no single-cookie deletion API`

#### Scenario: focus_parent 返回显式错误
- **WHEN** 在 OHOS 上调用 `WebView::focus_parent`
- **THEN** 返回 `Err(Error::OpenHarmonyWebviewError(msg))`，`msg` 等于 `focus_parent is not supported on OHOS: the bridge exposes no blur or parent-focus operation`，且不派发 Focus 操作

#### Scenario: 文档同步
- **WHEN** 审阅 `wry/src/lib.rs` 的 `delete_cookie` 与 `focus_parent` 文档
- **THEN** 两处均写明 OpenHarmony 返回 `OpenHarmonyWebviewError`，不再写「no-op 返回 `Ok(())`」
