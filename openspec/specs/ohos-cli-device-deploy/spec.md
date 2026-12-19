# ohos-cli-device-deploy Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-p2. Update Purpose after archive.

## Requirements

### Requirement: OHOS `soft_kill` 停止应用
`AppBuilder::soft_kill` 在 `BundleFormat::Ohos` 时 SHALL stop 当前应用：中止正在运行的 `spawn_handle` 监视任务，并通过 `hdc`（指定 `--device` 时带 `-t <serial>`）执行 `shell aa force-stop <bundle_identifier>`；命令失败 SHALL 记录 warning 日志，SHALL NOT 阻塞或 panic。OHOS 不依赖 `child` 进程句柄，`child` 为 `None` 时 SHALL NOT 提前返回而跳过清理。

#### Scenario: OHOS soft_kill 调用 aa force-stop
- **WHEN** 对 bundle 格式为 OHOS 且指定设备 `SERIAL` 的应用调用 `soft_kill`
- **THEN** 执行 `hdc -t SERIAL shell aa force-stop <bundle_identifier>` 并中止 `spawn_handle`

#### Scenario: 未指定设备时不带 -t
- **WHEN** OHOS 应用未指定 `--device`
- **THEN** force-stop 命令参数不含 `-t`

### Requirement: `ensure_ohos_bftpd` 校验进程列表与启动结果
`ensure_ohos_bftpd` SHALL 检查 `hdc shell ps -ef` 的命令退出码；非零退出或输出包含错误标记（如 `error:`/`[Fail]`）时 SHALL 返回错误并携带 stdout/stderr。仅当存在包含 `bftpd` 与 `-p 9021` 的进程行时视为已运行；否则启动 `aa process -b <application_id> -a EntryAbility -p "/system/bin/bftpd -D -p 9021" -S`，启动成功后 SHALL 重新查询进程列表确认 `bftpd` 已运行（最多 3 次、间隔 200ms），未确认时返回错误。

#### Scenario: ps 输出含目标进程行视为已运行
- **WHEN** `ps -ef` 成功退出且输出某行同时含 `bftpd` 与 `-p 9021`
- **THEN** 不执行 `aa process`，返回成功

#### Scenario: ps 命令失败时报错
- **WHEN** `ps -ef` 退出码非零或输出含 `[Fail]`
- **THEN** 返回错误并包含命令输出

#### Scenario: 启动后未在进程列表确认
- **WHEN** 启动命令成功但后续 3 次 `ps -ef` 均无目标进程行
- **THEN** 返回错误说明 bftpd 未启动

### Requirement: `open_ohos` 错误不再吞掉
`open_ohos` SHALL 在 `.env` 写入失败（目录创建或文件写入）时返回错误；`hdc rport tcp:<port> tcp:<port>` 的 spawn 失败或非零退出码 SHALL 使启动任务失败并返回包含 stderr/stdout 的错误；`hdc install` 与 `aa start` 保持既有错误传播。所有 hdc 命令在指定设备时 SHALL 带 `-t <serial>`。启动失败 SHALL 通过 `ohos_launch_failed_log` 记录并向上返回 `Err`。

#### Scenario: rport 非零退出导致启动失败
- **WHEN** `hdc rport tcp:8080 tcp:8080` 返回非零退出码
- **THEN** 启动任务返回错误，错误包含 rport 目标端口与命令输出

#### Scenario: .env 写入失败导致启动失败
- **WHEN** 会话缓存目录不可写导致 `.env` 写入失败
- **THEN** 启动任务返回错误，错误包含 `.env` 路径

#### Scenario: 指定设备时所有 hdc 调用带 -t
- **WHEN** 使用 `--device SERIAL` 启动 OHOS 应用
- **THEN** rport、`file send`、force-stop、install、`aa start` 命令均以 `-t SERIAL` 开头

### Requirement: 热重载拷贝错误可观测
`hotreload_bundled_assets` 的 OHOS 分支调用 `copy_file_to_ohos_tmp` 失败时 SHALL 记录 error 日志（包含源文件与错误），SHALL NOT 静默丢弃；仅成功拷贝的资源 SHALL 加入返回的 bundled names。

#### Scenario: 热重载推送失败记录 error
- **WHEN** OHOS 热重载资源拷贝返回错误
- **THEN** 记录包含资源路径的错误日志，返回列表不包含该资源名

### Requirement: OHOS debugger attach 显式错误
`open_debugger` 的 OHOS 分支 SHALL 在应用未运行或缺少调试器依赖时返回带指引的错误，SHALL NOT 以 warning 伪装成功。应用是否运行通过 `hdc [-t <serial>] shell pidof <bundle_identifier>` 解析 PID 判断：输出为空、非数字或包含多个值时返回包含 bundle identifier 的错误。调试器依赖为 OpenHarmony SDK native `llvm/bin/lldb-server`：不存在时返回包含 `lldb-server` 与期望路径的错误，且不打开编辑器。

#### Scenario: 缺少 lldb-server 时显式报错
- **WHEN** SDK native `llvm/bin/lldb-server` 不存在
- **THEN** 返回错误，错误包含 `lldb-server` 与期望路径，不打开编辑器

#### Scenario: 应用未运行时显式报错
- **WHEN** `pidof <bundle_identifier>` 输出为空
- **THEN** 返回错误，错误包含 bundle identifier

### Requirement: OHOS debugger attach 命令计划
当 PID 解析成功且 `lldb-server` 存在时，OHOS 调试器计划 SHALL 通过可 host 测试的纯函数生成，包含：`hdc [-t <serial>] file send <lldb-server> /data/local/tmp/dx/lldb-server`、`hdc [-t <serial>] fport tcp:10086 tcp:10086`、设备侧 `lldb-server platform --server --listen '*:10086'` 命令，以及引用 `localhost:10086` 与 PID 的 CodeLLDB attach URL；指定设备时上述 hdc 命令均带 `-t <serial>`。OHOS 手册文档 SHALL 说明该能力依赖 SDK 内 `lldb-server` 与真机验证边界。

#### Scenario: 完整计划生成
- **WHEN** 设备 `SERIAL` 返回 PID `4321` 且 `lldb-server` 存在
- **THEN** 计划命令均带 `-t SERIAL`，包含 `fport tcp:10086 tcp:10086`，attach URL 包含 `4321` 与 `localhost:10086`
