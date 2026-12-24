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

### Requirement: OHOS 部署的 hdc 输出统一按退出码与错误标记判定
OHOS 部署中的 hdc 调用结果 SHALL 在进程退出码非零，或 stdout/stderr 含 `[Fail]` 或 `error:` 任一条件成立时判定为失败；该判定 SHALL 应用于通用命令成功校验、进程列表输出校验、staging 目录创建与文件发送、沙箱目录创建与暂存文件复制；`ensure_ohos_sandbox_dir` 在输出含 `File exists` 时 SHALL 仍视为目录已存在并接受（即使退出码非零）；失败错误消息 SHALL 包含命令标签或操作前缀以及原始 stdout/stderr 文本。

#### Scenario: 退出码为 0 但输出含 [Fail] 或 error: 判为失败
- **WHEN** 调用 `ensure_hdc_success` 传入成功退出码与 stdout `[Fail] bad`，或 stderr `error: y`，或成功退出码与空输出
- **THEN** 前两者返回错误且消息包含 `Failed to run <label>:` 与对应输出文本；空输出返回成功

#### Scenario: mkdir、send、ftpget 与 sandbox 目录的标记错误均报错
- **WHEN** fake hdc 在退出码 0 时于 staging mkdir、staging send、ftpget 复制暂存文件或 sandbox 目录创建（输出不含 `File exists`）返回含 `[Fail]` 的输出
- **THEN** 各操作均返回错误，消息分别包含 `Failed to create OHOS staging directory`、`Failed to stage OHOS file`、`Failed to copy OHOS staged asset`、以及 sandbox 目录错误前缀，并包含 `[Fail]` 输出

#### Scenario: sandbox File exists 例外仍视为成功
- **WHEN** sandbox 目录的 `ftpget -M` 退出码为 1 且输出为 `[Fail] File exists`，或退出码为 0 且输出为 `[Fail]` 但不含 `File exists`
- **THEN** 前者返回成功；后者返回错误

### Requirement: OHOS staging 错误文案通用化
`stage_ohos_file_to_session_cache` 的错误上下文与错误消息 SHALL 使用通用措辞 `Failed to stage OHOS file`，不得包含 `hotreloaded`，以同时适用于热重载资产与补丁 `.so`；`stage_ohos_file_to_sandbox` 的公开签名 SHALL 保持不变。

#### Scenario: send 失败文案不含 hotreloaded
- **WHEN** staging send 步骤失败（退出码非零或输出含错误标记）
- **THEN** 返回的错误消息包含 `Failed to stage OHOS file` 且不包含 `hotreloaded`

### Requirement: bftpd 进程匹配使用端口常量
bftpd 进程检测 SHALL 使用解析后的 bftpd 端口（默认 `OHOS_BFTPD_PORT` = 9021，可由 `DIOXUS_OHOS_BFTPD_PORT` 覆盖）构造匹配串 `-p <port>`，不得在进程匹配处硬编码该字面量；SHALL 提供按端口参数化的匹配行为供测试。

#### Scenario: 按端口参数化的 bftpd 进程匹配
- **WHEN** 进程输出为 `x bftpd -D -p 9022 -S` 且端口参数为 9022，或进程输出含 `bftpd` 与 `-p 9021`
- **THEN** 前者匹配为 true、端口 9021 时为 false；`ohos_bftpd_process_running` 默认对 `-p 9021` 输出为 true、对 `-p 9022` 输出为 false；`OHOS_BFTPD_PORT` 等于 9021

### Requirement: OHOS dev 启动透传 args 为 Want 参数
OHOS 开发模式启动 SHALL 将启动 `args` 从打开入口透传到命令计划生成；当 `args` 非空时 SHALL 将其编码为 Want 参数值并在 `aa start` 命令末尾追加 `--ps dioxus.args <encoded>`；当 `args` 为空时 SHALL NOT 追加任何参数且命令计划与既有 6 条命令一致；编码格式 SHALL 为每个参数 `<十进制 UTF-8 字节长度>:<小写十六进制字节>` 的连接；解码 SHALL 拒绝缺少冒号、非数字长度、长度越界、非十六进制字符、非法 UTF-8 与尾随垃圾，空串 SHALL 解码为空列表。

#### Scenario: 空 args 的命令计划保持 6 条
- **WHEN** 以空 `args` 生成 OHOS open 命令计划
- **THEN** 计划长度为 6，最后一条命令为 `shell aa start -a EntryAbility -b <application_id>`（带既有 device 前缀），不含 `--ps`

#### Scenario: 非空 args 在 aa start 追加 Want 参数
- **WHEN** 以 `args = ["a", "b c"]` 或 `args = ["--flag"]` 生成 OHOS open 命令计划
- **THEN** 计划长度仍为 6，最后一条命令在 `-b <application_id>` 之后追加 `--ps`、`dioxus.args`、`1:613:622063`（或 `6:2d2d666c6167`）

#### Scenario: Want 参数编码往返与非法输入拒绝
- **WHEN** 对 `[]`、`[""]`、`["a"]`、`["--flag", "hello world"]`、`["--flag", "你好"]` 执行编码/解码，并对 `abc`、`1`、`1:`、`1:6`、`1:6g`、`2:61`、`1:61x`、`1:ff`、`:61`、`-1:61` 执行解码
- **THEN** 空切片编码为无值；`[""]` 编码为 `0:`；`["a"]` 编码为 `1:61`；`["--flag", "hello world"]` 编码为 `6:2d2d666c616711:68656c6c6f20776f726c64`；`["--flag", "你好"]` 往返一致；空串解码为空列表；所有非法输入返回错误

#### Scenario: open 调用链透传 args 切片
- **WHEN** 检查 `AppBuilder::open` 的 OHOS 分支与 `open_ohos` 调用
- **THEN** `open` 将 `args` 传入 `open_ohos`，`open_ohos` 接收 `args: &[String]` 并传入 `ohos_open_command_plan`

### Requirement: OHOS lldb-server 子进程退出跟踪
OHOS debugger attach SHALL 保留 `lldb-server` 子进程句柄，将 stdout 置空、stderr 管道由后台任务读取排空，并等待子进程退出；退出摘要 SHALL 区分正常退出、带退出码退出与信号终止；后台任务 SHALL 在成功时记录 debug 日志、非零/信号/等待错误时记录 warn 日志并包含摘要与 stderr；spawn 配置 SHALL 保持 `kill_on_drop(false)`。

#### Scenario: lldb-server 退出摘要字符串
- **WHEN** 以 `(success=true, code=Some(0))`、`(false, Some(1))`、`(false, None)` 生成退出摘要
- **THEN** 分别得到 `OpenHarmony lldb-server exited cleanly`、`OpenHarmony lldb-server exited with status 1`、`OpenHarmony lldb-server terminated by signal`

#### Scenario: 后台监视任务排空 stderr 并报告退出状态
- **WHEN** 监视任务接管一个退出码为 3 且向 stderr 输出 `boom` 的子进程，以及一个退出码为 0 的子进程
- **THEN** 前者报告 `success=false`、摘要含 `status 3`、捕获的 stderr 含 `boom`；后者报告 `success=true`、摘要为 `OpenHarmony lldb-server exited cleanly`；`open_debugger` 的 OHOS 分支将 stdout 设为空并调用监视任务

### Requirement: OHOS 部署端口环境变量覆盖与校验
OHOS 部署 SHALL 支持 `DIOXUS_OHOS_BFTPD_PORT`（默认 9021）与 `DIOXUS_OHOS_DEBUGGER_HOST_PORT`（默认 10086）；取值为 1..=65535 的十进制整数时 SHALL 采用，缺失、空白或非法（0、非数字、越界）时 SHALL 记录警告并回退默认值。bftpd 轮询配置 SHALL 携带解析后的 bftpd 端口；`ensure_ohos_bftpd` 的进程匹配与启动命令（`/system/bin/bftpd -D -p <port>`）、暂存文件拷贝（`copy_ohos_staged_file_to_sandbox`）与沙箱目录创建（`ensure_ohos_sandbox_dir`）中的 `ftpget -p <port>` SHALL 使用该端口；调试器 attach 计划与端口清理计划 SHALL 使用解析后的调试端口；`ohos_open_command_plan` 的 devserver 端口参数保持既有语义。

#### Scenario: 有效端口覆盖贯通 bftpd 与 ftpget
- **WHEN** 设置 `DIOXUS_OHOS_BFTPD_PORT=9123` 与 `DIOXUS_OHOS_DEBUGGER_HOST_PORT=10087`
- **THEN** bftpd 轮询配置端口为 9123；bftpd 进程匹配与启动命令使用 `-p 9123`；暂存文件拷贝与沙箱目录创建的 `ftpget` 使用 `-p 9123`；调试器 attach 计划与端口清理计划使用 10087

#### Scenario: 非法端口告警回退
- **WHEN** 设置 `DIOXUS_OHOS_BFTPD_PORT=0`、`abc` 或 `70000`
- **THEN** 记录包含环境变量名与默认值的警告，解析结果回退为 9021
