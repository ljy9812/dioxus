# ohos-example-runner-report Specification

## Purpose
约束 `example-ohos-runner` 报告写入器在清空 NDJSON 文件失败时不吞错，通过 hilog 告警通道可观测，同时保持报告目录与报告文件既有语义不变。

## Requirements

### Requirement: 报告清空失败可观测
`ReportWriter::start` 清空 `test-report.ndjson` 失败时 SHALL 通过 `hilog::warn` 记录包含路径与错误原因的告警，MUST NOT 静默忽略；成功时 SHALL 将 NDJSON 截断为空文件并保持 `dir()` 返回报告目录。

#### Scenario: 清空失败记录告警
- **WHEN** 使 `test-report.ndjson` 清空失败（如目标路径为目录）并调用 `ReportWriter::start()`
- **THEN** 输出包含 `clear <path> failed: <error>` 的 warn，且不 panic

#### Scenario: 清空成功保持既有语义
- **WHEN** 在可写报告目录调用 `ReportWriter::start()`
- **THEN** `test-report.ndjson` 存在且为空，`dir()` 等于报告目录

### Requirement: 既有报告通道保持
`append`/`finish` 的失败告警与 NDJSON/JSON schema SHALL 保持不变，既有 runner 报告测试 SHALL 继续通过。

#### Scenario: 既有测试保持
- **WHEN** 运行 `cargo test -p example-ohos-runner --lib`
- **THEN** 报告相关既有 UT 全部通过

### Requirement: BASE_PATH 与 DEVICE 可刷新
runner 的 `BASE_PATH` 与 `DEVICE` SHALL 支持后写覆盖（`RwLock`/`Mutex` 替换语义），
`set_base_path` 与 `init_ability_context` SHALL 可重复调用；既有子进程隔离测试保持。

#### Scenario: 同进程替换
- **WHEN** 依次 `set_base_path(A)`、`set_base_path(B)` 并读取
- **THEN** 读回 `B`；`device()` 在替换后返回新值

### Requirement: report 序列化失败不静默
`harness/report.rs::append` 序列化失败 SHALL 记录告警（OHOS `hilog::warn!` 或 host `eprintln!`）并返回，
MUST NOT 静默丢弃。

#### Scenario: 生产段守卫
- **WHEN** 检查 `harness/report.rs` 生产段
- **THEN** 不含 `let Ok(line) = serde_json::to_string` 后直接 `return` 的静默分支；含告警日志

### Requirement: PDF 导出目录创建错误显式失败
`pdf_export` 的父目录创建失败 SHALL 返回 `Fail` 结果含路径与错误，不得忽略 `create_dir_all` 结果；
helper SHALL host 可测。

#### Scenario: 父目录为文件
- **WHEN** 以已存在文件作为父路径调用 `ensure_parent_dir` 或 `pdf_export`
- **THEN** helper 返回 `Err`；`pdf_export` 返回 `Fail` 且含路径与错误信息

#### Scenario: 父目录缺失
- **WHEN** 以不存在路径调用 `ensure_parent_dir`
- **THEN** 返回 `Ok(())` 且目录被创建

### Requirement: runner allow 清理与用例数保持
runner 生产段无依据 `allow(dead_code)` SHALL 清理或改为精确 `cfg` 并注释理由；34 个测试用例与 14 个
manual 用例保持。

#### Scenario: 守卫与计数
- **WHEN** 运行 `ut_runner_has_34_unique_cases`、`ut_manual_cases_have_reasons` 与 allow 守卫测试
- **THEN** 34 个唯一 case、14 个 manual 原因；生产段无未论证 allow
