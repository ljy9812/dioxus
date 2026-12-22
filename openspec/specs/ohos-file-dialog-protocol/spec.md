# ohos-file-dialog-protocol Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 文件对话框解析失败仍消费 responder
OHOS 文件对话框请求解析失败 SHALL 记录错误并向 responder 返回与取消一致的空文件列表响应（HTTP 200 JSON，`values: []`），保证 responder 总被消费。

#### Scenario: 空响应结构
- **WHEN** 调用 `empty_file_dialog_response()`
- **THEN** 状态为 200，`Content-Type` 为 `application/json`
- **AND** body 为 `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}`

#### Scenario: 解析失败
- **WHEN** 请求缺少注入 header 或 header JSON 非法
- **THEN** `parse_file_dialog_request` 返回 `Err`
- **AND** 调用方记录错误并响应空文件列表，responder 被消费

### Requirement: 文件对话框失败与取消可区分
OHOS 文件对话框 SHALL 通过 `try_get_file_event_async` 返回 `Result`，并以 `FileDialogOutcome::{Selected, Canceled, Failed}` 区分选中、取消与失败；失败 SHALL 记录 error 日志，取消 SHALL 不记录错误日志；两者响应体均为空文件列表。

#### Scenario: 失败与取消可区分
- **WHEN** `classify_file_dialog_result` 接收 `Ok(vec![])`、`Ok(vec!["/a"])`、`Err("boom")`
- **THEN** 分别返回 `Canceled`、`Selected(vec!["/a"])`、`Failed("boom")`
- **AND** 选项校验失败返回 `Err("invalid OHOS file dialog options: ...")`，show 失败返回 `Err("OHOS file dialog failed: ...")`
- **AND** 协议对 `Failed` 记录 error 日志并响应空列表，对 `Canceled` 不记录 error 日志

### Requirement: 父窗口 ID 透传
OHOS 文件对话框 SHALL 使用当前窗口 id 转换得到的 `parent_window_id` 构造 `FileDialogOptions`；无法转换或缺失时回退为 `0`。

#### Scenario: 窗口 ID 映射
- **WHEN** `dialog_parent_window_id` 接收 `Some(7)`、`Some(0)`、`None`、`Some(i64::MAX)`
- **THEN** 分别返回 `7`、`0`、`0`、`0`

### Requirement: 不可读条目保持容错
OHOS 文件对话框选中条目序列化时，不可读条目 SHALL 记录 warn 并跳过，其余条目 SHALL 按原始顺序插入到指定位置。

#### Scenario: 跳过坏条目保留好条目
- **WHEN** 选中列表包含不可读路径与可读临时文件
- **THEN** 不可读条目被跳过并记录 warn
- **AND** 可读条目按顺序出现在 `values` 的指定插入位置
