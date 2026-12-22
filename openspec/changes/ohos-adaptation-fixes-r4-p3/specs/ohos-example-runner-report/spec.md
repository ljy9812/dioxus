# Spec Delta: ohos-example-runner-report

## Purpose

约束 `example-ohos-runner` 报告写入器在清空 NDJSON 文件失败时不吞错，通过 hilog 告警通道可观测，同时保持报告目录与报告文件既有语义不变。

## ADDED Requirements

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
