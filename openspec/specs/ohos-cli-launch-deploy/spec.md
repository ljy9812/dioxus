# ohos-cli-launch-deploy Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 启动命令失败回传
`open_ohos` SHALL 在调用方异步上下文中直接执行完整 hdc 命令计划，并在任一命令失败（退出码非 0 或输出错误标记）时向 `open()`/`open_all()` 调用方返回带命令 label 与输出的错误；成功时记录启动日志并返回成功。MUST NOT 用 detached spawn 后立即返回成功；命令计划 MUST 继续透传 CLI args。

#### Scenario: open_ohos 失败回传
- **WHEN** 命令计划中某条 hdc 命令失败，或全部成功
- **THEN** 失败时 `open_ohos` 返回 `Err` 含命令 label 与输出；成功时返回 `Ok(())` 并记录启动日志；`open_ohos` 不含 `tokio::task::spawn` 且透传 `&args`

### Requirement: want args 编码契约
CLI 侧 SHALL 保持 `dioxus.args` want 参数编码格式：`args` 为空返回 `None`；否则每个参数编码为 `<UTF-8 字节长度十进制>:<逐字节两位小写十六进制>` 并依次拼接；空字符串参数编码为 `0:`。常量键名 MUST 保持 `dioxus.args`。生产代码 MUST NOT 包含设备侧解码函数（解码辅助仅存在于测试代码）。

#### Scenario: want args 编码契约
- **WHEN** 编码空列表、`[""]`、`["a"]`、`["--flag","hello world"]`、`["a:b"]`、`["你好"]`，或解码非法串
- **THEN** 编码依次为 `None`、`"0:"`、`"1:61"`、`"6:2d2d666c616711:68656c6c6f20776f726c64"`、`"3:613a62"`、`"6:e4bda0e5a5bd"`；测试解码拒绝 `"abc"`、`"1:"`、`"1:6g"`、`"2:61"`、`"1:ff"`、`"-1:61"`；键名为 `"dioxus.args"`

### Requirement: soft_kill 失败传播
OHOS `soft_kill` SHALL 在 tools/hdc 解析失败、force-stop 命令执行失败或退出码非成功时返回带 bundle id 的错误；成功返回成功。`shutdown` MUST 在尝试全部清理后返回首个错误；`open_all` MUST 记录失败并继续启动。

#### Scenario: soft_kill 失败
- **WHEN** OHOS force-stop 退出码非 0、tools/hdc 不可用，或 force-stop 成功，或非 OHOS 平台
- **THEN** 失败返回 `Err` 含 bundle id；成功与非 OHOS 返回 `Ok(())`

### Requirement: 热重载资源推送失败传播
OHOS 热重载资源推送失败 SHALL 返回包含资源名的错误，MUST NOT 静默从结果中丢弃；调用方 MUST 记录错误并继续处理其余文件。

#### Scenario: 资源推送失败传播
- **WHEN** `ohos_asset_push_outcome` 收到失败结果或成功结果，或 `hotreload_bundled_assets` 的 OHOS 推送失败
- **THEN** 失败返回 `Err` 含资源名与原因；成功返回 `Ok(())`；`hotreload_bundled_assets` 返回 `Err` 而非静默丢弃

### Requirement: bftpd 端口精确匹配
bftpd 运行检测 SHALL 按空白切分进程行，要求存在 basename 为 `bftpd` 的 token 且存在相邻 token `-p` 与与目标端口完全相等的十进制 token；子串匹配（如 `-p 90210` 匹配 9021）MUST 不发生。

#### Scenario: bftpd 端口精确匹配
- **WHEN** ps 输出含 `bftpd -p 9021`、`bftpd -p 90210`、多行混合或无 `-p`
- **THEN** 仅端口完全相等的行匹配；`-p 90210` 不匹配 9021

### Requirement: OHOS 端口转发清理
shutdown 在 OHOS 目标上 SHALL 执行端口转发清理：`rport rm tcp:<devserver_port> tcp:<devserver_port>` 与 `fport rm tcp:<debugger_host_port> tcp:<debugger_host_port>`（均带可选设备 `-t <serial>` 前缀，debugger 端口 10086）；清理失败 MUST 记录错误且不中断其余清理。

#### Scenario: 端口转发清理计划
- **WHEN** 生成清理计划（带设备 `SERIAL`、devserver 端口 8080，或无设备）
- **THEN** 两条命令分别为 `["-t","SERIAL","rport","rm","tcp:8080","tcp:8080"]`、`["-t","SERIAL","fport","rm","tcp:10086","tcp:10086"]`；无设备时无 `-t` 前缀

### Requirement: .env 值转义与键校验
写入 OHOS 会话缓存 `.env` 时，值 SHALL 转义 `\`→`\\`、换行→`\n`、回车→`\r`，其余字符原样；键 MUST 非空且不含 `=`、换行、回车，否则返回错误并指明键。简单值（无特殊字符）输出 MUST 保持 `KEY=VALUE` 形式。

#### Scenario: .env 转义
- **WHEN** 写入含普通值、换行值、反斜杠值、回车值、含 `=` 值，或非法键
- **THEN** 行输出分别为 `KEY=VALUE`、`MULTI=a\nb`、`SLASH=c\\d`、`CR=e\rf`、`EQ=x=y`（`\n`/`\r`/`\\` 为字面两字符）；非法键返回 `Err` 含键名；两简单键输出仍为 `"KEY=VALUE\nB=2"`

### Requirement: pidof 输出解析
`parse_ohos_pidof_output` SHALL 在输出为空时返回错误，在任意 token 非十进制 u32 时返回错误，否则返回首个 token 的 PID（多 PID 取首个）。

#### Scenario: pidof 多值
- **WHEN** 输出为 `"1 2"`、`"4321"`、`""`、`"abc"` 或 `"12 abc"`
- **THEN** `"1 2"` 返回 `Ok(1)`；`"4321"` 返回 `Ok(4321)`；其余返回 `Err`

### Requirement: 调试器 pidof 退出码与输出处理
`open_debugger` 的 OHOS 分支 SHALL 检查 pidof 命令退出码与 hdc 错误标记，并仅解析 stdout；失败时 MUST 返回含 stderr 的错误，MUST NOT 将 stderr 当作 PID 输出解析。

#### Scenario: open_debugger pidof 失败处理
- **WHEN** pidof 非成功且 stderr 有文本、stdout 为空且成功、或 stdout 为 `4321`
- **THEN** 前两者返回 `Err`（含 stderr 或 `pidof output is empty`），不把 stderr 当 PID；`4321` 生成 attach plan
