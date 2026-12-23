## ADDED Requirements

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
`serve/runner.rs::cleanup_ohos_port_forwards` MUST 使用 `OHOS_DEBUGGER_HOST_PORT` 构造清理计划，MUST NOT 硬编码 `10086`；清理计划仍包含 `rport rm tcp:<devserver_port> tcp:<devserver_port>` 与 `fport rm tcp:<debugger_port> tcp:<debugger_port>`（带可选设备前缀）。

#### Scenario: 清理计划与常量
- **WHEN** 生成清理计划并执行 runner 关闭清理
- **THEN** 带设备 `SERIAL`、devserver 端口 8080 时两条命令为 `["-t","SERIAL","rport","rm","tcp:8080","tcp:8080"]` 与 `["-t","SERIAL","fport","rm","tcp:10086","tcp:10086"]`；无设备时无 `-t` 前缀；OHOS 清理流程使用常量端口值 10086
