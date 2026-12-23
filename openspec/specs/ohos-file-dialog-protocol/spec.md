# ohos-file-dialog-protocol Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 文件对话框解析失败仍消费 responder
OHOS 文件对话框请求解析失败 SHALL 记录错误并向 responder 返回 HTTP 500 JSON 错误响应（包含 `event`、`target`、`bubbles`、`target_name`、`values: []`、`error` 字段），保证 responder 总被消费；取消仍 SHALL 返回 HTTP 200 空文件列表响应；解析失败日志 SHALL 使用跨平台文案而不硬编码 OHOS。

#### Scenario: 空响应结构
- **WHEN** 检查测试 helper `empty_file_dialog_response()` 与取消路径的响应
- **THEN** helper 返回状态 200，`Content-Type` 为 `application/json`
- **AND** helper body 精确为 `{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}`
- **AND** `empty_file_dialog_response()` 位于 `#[cfg(test)]` 测试模块，仅用于固化响应结构；OHOS 取消路径通过 `respond_to_file_dialog(file_dialog, Vec::new(), responder)` 序列化完整请求对象（含原请求字段与 `accept`/`multiple`/`directory`），不新增所选文件条目（保留其余表单条目，通常 `values` 为空列表），状态 200、`Content-Type` 为 `application/json`

#### Scenario: 解析失败
- **WHEN** 请求缺少注入 header 或 header JSON 非法
- **THEN** `parse_file_dialog_request` 返回 `Err`
- **AND** 调用方记录 `"failed to parse the file dialog request: {err:?}"` 并响应错误响应，responder 被消费
- **AND** 源码不含 `"failed to parse the OHOS file dialog request"`

#### Scenario: 错误响应结构
- **WHEN** 调用 `file_dialog_error_response("OHOS file dialog failed: boom")`
- **THEN** 状态为 500，`Content-Type` 为 `application/json`
- **AND** JSON 字段为 `event == ""`、`target == 0`、`bubbles == false`、`target_name == ""`、`values == []`、`error == "OHOS file dialog failed: boom"`
- **AND** 含引号与 Unicode 的错误消息经序列化后可原样解析回

### Requirement: 文件对话框失败与取消可区分
OHOS 文件对话框 SHALL 通过 `try_get_file_event_async` 返回 `Result`，并以 `FileDialogOutcome::{Selected, Canceled, Failed}` 区分选中、取消与失败；协议 SHALL 对 `Selected` 返回 HTTP 200 正常响应，对 `Canceled` 记录 debug 日志并返回 HTTP 200 空文件列表，对 `Failed` 记录 error 日志并返回 HTTP 500 JSON 错误响应；线程 spawn 失败 SHALL 记录 error 日志并返回 HTTP 500 JSON 错误响应；取消 SHALL NOT 记录 error 日志。

#### Scenario: 失败与取消可区分
- **WHEN** `classify_file_dialog_result` 接收 `Ok(vec![])`、`Ok(vec!["/a"])`、`Err("boom")`
- **THEN** 分别返回 `Canceled`、`Selected(vec!["/a"])`、`Failed("boom")`
- **AND** 选项校验失败返回 `Err("invalid OHOS file dialog options: ...")`，show 失败返回 `Err("OHOS file dialog failed: ...")`
- **AND** 协议对 `Failed` 记录 error 日志并响应 500 错误响应，对 `Canceled` 不记录 error 日志

#### Scenario: 协议按结果分支响应
- **WHEN** 检查 `protocol.rs` OHOS worker 与 `respond_to_file_dialog` 生产源码
- **THEN** worker 调用 `classify_file_dialog_result`；`Selected` 调用 `respond_to_file_dialog(file_dialog, paths, responder)`；`Canceled` 记录 `tracing::debug!("OHOS file dialog canceled")` 并调用 `respond_to_file_dialog(file_dialog, Vec::new(), responder)`；`Failed` 记录 `tracing::error!("{err}")` 并调用 `responder.respond(file_dialog_error_response(&err))`
- **AND** `respond_to_file_dialog` 在追加条目、序列化或构建响应失败时响应错误响应后返回 `Err`

#### Scenario: 线程 spawn 失败响应错误
- **WHEN** 检查 OHOS 文件对话框线程 spawn 失败分支
- **THEN** 记录 `tracing::error!("failed to spawn the OHOS file dialog thread: {err}")`
- **AND** 调用 `responder.respond(file_dialog_error_response(...))`，不再响应 `empty_file_dialog_response()`

### Requirement: 父窗口 ID 透传
OHOS 文件对话框 SHALL 使用当前窗口 id 转换得到的 `parent_window_id` 构造 `FileDialogOptions`；无法转换或缺失时回退为 `0`。

#### Scenario: 窗口 ID 映射
- **WHEN** `dialog_parent_window_id` 接收 `Some(7)`、`Some(0)`、`None`、`Some(i64::MAX)`
- **THEN** 分别返回 `7`、`0`、`0`、`0`

### Requirement: 不可读条目保持容错
OHOS 文件对话框选中条目序列化时，不可读条目 SHALL 记录 warn 并跳过，其余条目 SHALL 按原始顺序插入到指定位置；空选择列表 SHALL 保持 `values` 不变并成功返回；非空列表全部不可读 SHALL 返回错误，由调用方响应 HTTP 500 错误响应。

#### Scenario: 跳过坏条目保留好条目
- **WHEN** 选中列表包含不可读路径与可读临时文件
- **THEN** `append_ohos_file_entries` 返回 `Ok(())`，不可读条目被跳过并记录 warn
- **AND** 可读条目按顺序出现在 `values` 的指定插入位置

#### Scenario: 空选择保持空列表
- **WHEN** 以空列表调用 `append_ohos_file_entries`
- **THEN** 返回 `Ok(())`
- **AND** `values` 不被修改

#### Scenario: 全部不可读返回错误响应
- **WHEN** 选中列表非空且全部路径不可读
- **THEN** `append_ohos_file_entries` 返回以 `"failed to read any OHOS file selection entry: "` 开头的 `Err`，`values` 不变
- **AND** `respond_to_file_dialog` 响应 HTTP 500 错误响应后返回 `Err`
