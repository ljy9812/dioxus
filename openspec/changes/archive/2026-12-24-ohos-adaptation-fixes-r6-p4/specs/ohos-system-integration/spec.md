# Spec Delta: ohos-system-integration

## ADDED Requirements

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
