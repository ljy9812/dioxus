# Spec Delta

## ADDED Requirements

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
