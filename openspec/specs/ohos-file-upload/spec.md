# ohos-file-upload Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 文件上传 I/O 非阻塞
`DesktopFileData` 的 `read_bytes`、`read_string`、`byte_stream` SHALL 不在异步执行线程上执行阻塞文件读取：非 OHOS 且启用 `tokio_runtime` 时使用 `tokio::fs`；OHOS 或无 tokio 时通过独立线程执行读取并经 oneshot 返回结果。

#### Scenario: 读取现有文件
- **WHEN** 在无 tokio 的 `futures::executor::block_on` 中调用 `read_bytes`
- **THEN** 返回临时文件字节内容
- **AND** 读取缺失文件返回 `Err` 而不是 panic

#### Scenario: 线程 IO helper
- **WHEN** 调用 `spawn_blocking_io` 执行返回 `42` 的闭包
- **THEN** 异步结果为 `Ok(42)`

### Requirement: 元数据失败不 panic
`DesktopFileData::size()` 与 `last_modified()` 在 `metadata` 失败时 SHALL 返回 `0` 并记录告警（size 场景），不 panic、不新增 `unwrap`/`expect`；二者 SHALL 在文档中说明为同步 trait 方法、在调用线程读取 metadata 的显式降级（文件内容读取保持异步/独立线程）；现有文件 SHALL 返回内容长度与修改时间秒数。

#### Scenario: 缺失文件元数据
- **WHEN** 对不存在的路径调用 `size()` 与 `last_modified()`
- **THEN** 分别返回 `0` 与 `0`
- **AND** `file_size_or_zero` 对缺失路径返回 `0`

#### Scenario: 现有文件元数据与同步降级
- **WHEN** 对内容为 `b"hello"` 的临时文件调用 `size()` 与 `last_modified()`，并检查源码文档
- **THEN** `size()` 返回 `5`，`last_modified()` 返回 `metadata.modified()` 距 `UNIX_EPOCH` 的秒数
- **AND** `DesktopFileData`/`NativeFileData` 文档包含同步、调用线程与失败返回 `0` 的说明

### Requirement: 文件上传模块卫生
`file_upload.rs` SHALL 移除文件级 `#![allow(unused)]` 与死 `tokio` 导入；仅在启用 `tokio_runtime` 的非 OHOS 目标保留实际使用的 tokio 导入；仅测试使用的 OHOS `get_file_event_async(parent_window_id)` 兼容包装 SHALL 删除；`spawn_blocking_io` SHALL 以 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 门控而非 `allow(dead_code)`。

#### Scenario: 无文件级 allow
- **WHEN** 检查 `file_upload.rs` 源码
- **THEN** 文件顶部不存在 `#![allow(unused)]`
- **AND** 未使用的 `tokio::{fs::File, io::AsyncReadExt}` 导入被移除
- **AND** `spawn_blocking_io` 使用 `#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]` 且不含 `allow(dead_code)`

#### Scenario: 兼容包装移除与 cfg 替代 allow
- **WHEN** 检查 `file_upload.rs` 生产源码
- **THEN** 不存在 OHOS `fn get_file_event_async(&self, parent_window_id: i32) -> Vec<PathBuf>` 兼容包装
- **AND** 生产段包含 `map_ohos_file_selection`

### Requirement: OHOS 选择 URI 映射区分取消与失败
OHOS 文件对话框 SHALL 将选择 URI 列表映射为路径：空列表 SHALL 视为取消返回 `Ok(vec![])`；部分 URI 无法映射 SHALL 记录 warn 并跳过；非空列表全部无法映射 SHALL 返回 `Err("OHOS file dialog failed: no selected file URI could be mapped to a path")`；结果 SHALL 保持原始顺序；选项校验与 picker 失败 SHALL 分别以 `"invalid OHOS file dialog options: "` 与 `"OHOS file dialog failed: "` 为前缀返回错误。

#### Scenario: 空选择为取消
- **WHEN** 以空列表调用 `map_ohos_file_selection`
- **THEN** 返回 `Ok(vec![])`

#### Scenario: 部分坏 URI 保留好路径
- **WHEN** 以 `["file://docs/a/b.txt", "file://media/x", "file://docs/c d.txt"]` 调用 `map_ohos_file_selection`
- **THEN** 返回 `Ok([PathBuf::from("/a/b.txt"), PathBuf::from("/c d.txt")])`
- **AND** 不可映射的 `file://media/x` 被跳过并记录 warn

#### Scenario: 全部坏 URI 报错
- **WHEN** 以 `["file://media/x", "http://x"]` 调用 `map_ohos_file_selection`
- **THEN** 返回 `Err("OHOS file dialog failed: no selected file URI could be mapped to a path")`

#### Scenario: 选项与 picker 错误前缀
- **WHEN** 检查 `try_get_file_event_async` 生产源码
- **THEN** 选项校验失败返回 `"invalid OHOS file dialog options: {error}"`，picker 失败返回 `"OHOS file dialog failed: {error}"`
- **AND** 成功路径调用 `map_ohos_file_selection(&selection.files)`，不再内联 `filter_map` 丢弃全部失败
