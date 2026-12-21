# Spec Delta

## ADDED Requirements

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
bftpd 进程检测 SHALL 使用端口常量 `OHOS_BFTPD_PORT`（值 9021）构造匹配串 `-p 9021`，不得在进程匹配处硬编码该字面量；SHALL 提供按端口参数化的匹配行为供测试。

#### Scenario: 按端口参数化的 bftpd 进程匹配
- **WHEN** 进程输出为 `x bftpd -D -p 9022 -S` 且端口参数为 9022，或进程输出含 `bftpd` 与 `-p 9021`
- **THEN** 前者匹配为 true、端口 9021 时为 false；`ohos_bftpd_process_running` 对 `-p 9021` 输出为 true、对 `-p 9022` 输出为 false；`OHOS_BFTPD_PORT` 等于 9021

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
