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
`DesktopFileData::size()` 与 `last_modified()` 在 `metadata` 失败时 SHALL 返回 `0` 并记录告警（size 场景），不 panic、不新增 `unwrap`/`expect`。

#### Scenario: 缺失文件元数据
- **WHEN** 对不存在的路径调用 `size()`
- **THEN** 返回 `0`
- **AND** `file_size_or_zero` 对缺失路径返回 `0`

### Requirement: 文件上传模块卫生
`file_upload.rs` SHALL 移除文件级 `#![allow(unused)]` 与死 `tokio` 导入；仅在启用 `tokio_runtime` 的非 OHOS 目标保留实际使用的 tokio 导入。

#### Scenario: 无文件级 allow
- **WHEN** 检查 `file_upload.rs` 源码
- **THEN** 文件顶部不存在 `#![allow(unused)]`
- **AND** 未使用的 `tokio::{fs::File, io::AsyncReadExt}` 导入被移除
