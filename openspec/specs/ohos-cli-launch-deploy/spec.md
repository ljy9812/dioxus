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

### Requirement: open 计划中途失败回滚 rport
`open_ohos` 执行命令计划时，若第 2 条及之后的命令失败（`index > 0`），MUST best-effort 执行回滚命令 `rport rm tcp:<port> tcp:<port>`（带可选设备 `-t <serial>` 前缀），保留原始失败信息并合并回滚失败信息；首条命令（`rport` 建立）失败 MUST NOT 执行回滚；全部成功 MUST NOT 执行回滚。

#### Scenario: 中途失败执行回滚
- **WHEN** 3 条命令计划中第 2 条失败
- **THEN** 调用顺序为命令 1、命令 2、回滚命令；回滚命令为 `rport rm tcp:<port> tcp:<port>`（带设备前缀）；返回 `Err` 含原命令 label 与输出

#### Scenario: 首条失败不回滚
- **WHEN** 命令计划第 1 条失败
- **THEN** 不调用回滚命令；返回原始错误

#### Scenario: 回滚错误合并
- **WHEN** 第 2 条失败且回滚命令也失败
- **THEN** 返回错误同时包含原始失败信息与回滚失败信息

#### Scenario: 成功不回滚
- **WHEN** 全部命令成功
- **THEN** 不调用回滚命令，返回 `Ok(())`

### Requirement: `.env` 注入 asset override
`open_ohos` 写入设备 `.env` 前 SHALL 将解析后的 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR`（来自 `ohos_asset_override_dir()`）注入 env 列表；若用户提供的 envs 已包含同名键 MUST 保留原值且不重复追加。CLI MUST NOT 将 `DIOXUS_OHOS_SESSION_CACHE_DIR` 注入 `.env`（外部 runtime override）。注入路径 MUST 使用 `/` 分隔且无尾随 `/`（根路径除外）。

#### Scenario: 注入缺失键
- **WHEN** envs 为空，asset override 目录为 `/data/storage/el2/base/files/dx/`
- **THEN** 结果包含 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR=/data/storage/el2/base/files/dx`（无尾随 `/`），各出现一次；结果不包含 `DIOXUS_OHOS_SESSION_CACHE_DIR`

#### Scenario: 保留用户键
- **WHEN** envs 已含 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR=/user`
- **THEN** 保留 `/user` 原条目且不重复；结果不包含 `DIOXUS_OHOS_SESSION_CACHE_DIR`

### Requirement: sandbox 目标复用 asset override 与设备路径规范化
`ohos_staged_patch_target(name)` 与 `copy_file_to_ohos_tmp` 的 sandbox 目标 MUST 基于 `dioxus_cli_config::ohos_asset_override_dir()`（尊重 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR` 覆盖），MUST NOT 硬编码 `/data/storage/el2/base/files/dx/`。设备路径拼接 MUST 规范化为 `/` 分隔、合并重复 `/`、去掉目录尾随 `/` 与文件名前导 `/`、`name` 中的 `\` 转为 `/`、空文件名返回规范化目录。

#### Scenario: staged patch 目标使用 override
- **WHEN** 调用 `ohos_staged_patch_target("libfoo-patch.so")`
- **THEN** 结果等于 `ohos_device_path(&ohos_asset_override_dir(), "libfoo-patch.so")`；未设置 env 时等于 `/data/storage/el2/base/files/dx/libfoo-patch.so`；设置 env 时使用覆盖目录且不含硬编码路径

#### Scenario: 设备路径规范化
- **WHEN** 以 Windows 反斜杠目录、尾随 `/`、重复 `/`、前导 `/` 文件名、空文件名、含空格文件名与含反斜杠文件名调用 `ohos_device_path`
- **THEN** `(r"\data\storage\el2\base\files\dx\", "lib.so")` → `/data/storage/el2/base/files/dx/lib.so`；`("/a/b/", "/c d.so")` → `/a/b/c d.so`；`("/a//b", "x")` → `/a/b/x`；`("/a/b/", "")` → `/a/b`；`("/", "")` → `/`；`("/a", r"\b\c.so")` → `/a/b/c.so`；结果不含 `\`

#### Scenario: open 计划远端路径规范化
- **WHEN** 以 Windows 风格 `Path`（如 `\data\storage\el2\base\files\dx\session\`）生成 `ohos_open_command_plan`
- **THEN** mkdir 参数为 `/data/storage/el2/base/files/dx/session`，`file send` 目标为 `/data/storage/el2/base/files/dx/session/.env`，计划中无 `\`

### Requirement: 暂存与会话目录规划分离
`stage_ohos_file_to_session_cache` MUST 使用 `dioxus_cli_config::ohos_remote_staging_dir()`（无覆盖默认 `/data/local/tmp/dx/`）作为设备暂存目录并生成规范化路径。`open_ohos` 的 `.env` 发送目标 MUST 使用 `dioxus_cli_config::ohos_planned_env_dirs()`：无 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时为回落目录与临时目录两个目标，有覆盖时仅覆盖目录。两者 MUST NOT 互相替代，且宿主 CLI MUST NOT 在宿主上调用 `ohos_session_cache_dir()` 的设备探测。

#### Scenario: 暂存使用设备临时目录
- **WHEN** 解析暂存目录默认/覆盖值，或通过 fake hdc 执行暂存
- **THEN** 默认 `/data/local/tmp/dx/`，env 覆盖优先；staged 路径为 `ohos_device_path(ohos_remote_staging_dir(), "libfoo-patch.so")` 形式；mkdir/send 失败错误保留原 label

#### Scenario: 会话 `.env` 多目标发送
- **WHEN** 无 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时生成 open 计划，或设置该覆盖后生成计划
- **THEN** 无覆盖时计划包含 `/data/storage/el2/base/files/dx/session` 与 `/data/local/tmp/dx` 两个目录各自的 `shell mkdir -p` 与 `file send <env> <dir>/.env` 命令（共 8 条）；有覆盖时仅包含覆盖目录的 mkdir/send（共 6 条）

### Requirement: bftpd 启动确认轮询可配置
`ensure_ohos_bftpd` SHALL 在初始 `ps -ef` 显示 bftpd 未运行时执行 `aa process` 启动并按可配置总超时与指数退避轮询确认：默认总超时 5 秒、初始间隔 200ms、最大间隔 1 秒；环境变量 `DIOXUS_OHOS_BFTPD_TIMEOUT_MS` 为正十进制毫秒时覆盖总超时，空白/0/负数/非法/溢出 MUST 回落默认值。超时 MUST 返回含 `bftpd did not start in time` 与最近 `ps` 输出的错误；总超时为 0 时 MUST 在初始检查/启动后立即报错且不睡眠等待；初始 `ps` 错误标记与 `aa process` 失败 MUST 保持原错误语义。

#### Scenario: 默认配置与环境变量解析
- **WHEN** 读取默认配置并以 `"1500"`、`" 250 "`、`""`、`"   "`、`"0"`、`"-5"`、`"abc"`、超大值作为 `DIOXUS_OHOS_BFTPD_TIMEOUT_MS`
- **THEN** 默认总超时 5s、初始 200ms、最大 1s；`"1500"`/`" 250 "` 得到 1500ms/250ms；其余回落 5s

#### Scenario: 启动确认与退避
- **WHEN** fake hdc 已运行（初始 ps 命中）、`ps_start`（启动后命中）、`ps_fail`（初始 ps 失败）或 `aa_fail`
- **THEN** 已运行直接 `Ok(())` 且不执行 `aa process`；`ps_start` 在短超时配置下 `Ok(())`；初始 `ps_fail` 返回含 `Failed to inspect OpenHarmony processes`；`aa_fail` 返回含 `hdc shell aa process -p bftpd`

#### Scenario: 超时报错、零超时与轮询 ps 错误
- **WHEN** fake hdc 为 `ps_missing`（分别使用短总超时与 `total_timeout = 0`）或 `ps_poll_fail`（初始 ps 正常、启动后 ps 失败）
- **THEN** 均返回 `Err` 含 `bftpd did not start in time` 与 `init`；`total_timeout = 0` 不进入等待睡眠且耗时远小于默认超时；`ps_poll_fail` 继续轮询至超时，不提前返回 `Failed to inspect`

### Requirement: 端口转发清理使用调试端口常量
`serve/runner.rs::cleanup_ohos_port_forwards` MUST 使用解析后的调试端口（默认 `OHOS_DEBUGGER_HOST_PORT` = 10086，可由 `DIOXUS_OHOS_DEBUGGER_HOST_PORT` 覆盖）构造清理计划，MUST NOT 硬编码 `10086`；清理计划仍包含 `rport rm tcp:<devserver_port> tcp:<devserver_port>` 与 `fport rm tcp:<debugger_port> tcp:<debugger_port>`（带可选设备前缀）。runner SHALL 提供按端口参数化的清理入口供测试注入。

#### Scenario: 清理计划与常量
- **WHEN** 生成清理计划并执行 runner 关闭清理（未设置覆盖环境变量）
- **THEN** 带设备 `SERIAL`、devserver 端口 8080 时两条命令为 `["-t","SERIAL","rport","rm","tcp:8080","tcp:8080"]` 与 `["-t","SERIAL","fport","rm","tcp:10086","tcp:10086"]`；无设备时无 `-t` 前缀；OHOS 清理流程使用解析后的端口值

#### Scenario: 清理计划使用覆盖端口
- **WHEN** 设置 `DIOXUS_OHOS_DEBUGGER_HOST_PORT=10087` 或通过按端口参数化的清理入口传入 10087 执行 runner 关闭清理
- **THEN** `fport rm` 命令使用 `tcp:10087` 而非 `tcp:10086`
