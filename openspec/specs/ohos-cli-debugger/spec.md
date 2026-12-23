# ohos-cli-debugger Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r5-p1. Update Purpose after archive.

## Requirements

### Requirement: lldb-server 按构建 triple 选择设备 ABI
OHOS 调试器 MUST 按构建 triple 的架构选择设备 ABI 的 `lldb-server`：`aarch64` → `aarch64-linux-ohos`、`arm` → `arm-linux-ohos`、`x86_64` → `x86_64-linux-ohos`。候选按顺序为 `native_root/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server`（版本降序）与 `sdk_root/hms/native/lldb/<abi>-linux-ohos/lldb-server`，首个存在的普通文件命中。`i686` 与非 OHOS triple MUST 显式报错；缺失时错误列出期望候选（无版本时含 clang 模式路径与 HMS）。MUST NOT 使用 `llvm/bin/lldb-server`。

#### Scenario: aarch64/arm/x86_64 命中候选
- **WHEN** SDK 目录树包含 `native/llvm/lib/clang/15.0.4/bin/{aarch64,arm,x86_64}-linux-ohos/lldb-server`，分别以对应 OHOS triple 解析
- **THEN** 每个 triple 均命中对应 ABI 目录的 `lldb-server` 路径；ABI 映射分别返回 `aarch64-linux-ohos`、`arm-linux-ohos`、`x86_64-linux-ohos`

#### Scenario: HMS 候选与版本降序
- **WHEN** clang 目录不存在而 `sdk/hms/native/lldb/<abi>-linux-ohos/lldb-server` 存在，或 clang 目录同时存在 `15.0.4` 与 `20.0.0` 两个版本
- **THEN** 前者命中 HMS 候选；后者选择 `20.0.0` 的候选路径

#### Scenario: Windows 宿主 SDK 不误用 llvm/bin
- **WHEN** SDK 仅有 `native/llvm/bin/lldb-server.exe`（及/或 `native/llvm/bin/lldb-server`），不存在设备 ABI 候选
- **THEN** 解析返回 `Err`，错误列出 clang 模式/HMS 设备候选路径且不包含 `llvm/bin/lldb-server` 作为命中结果

#### Scenario: i686 与不支持 triple 显式报错
- **WHEN** 以 `i686-unknown-linux-ohos`、`riscv64-unknown-linux-ohos` 或非 OHOS triple（如 `aarch64-unknown-linux-gnu`）解析
- **THEN** i686 错误含 `i686` 与不支持说明；riscv64 错误含该 triple；非 OHOS triple 错误含 `OpenHarmony target triple`

#### Scenario: 缺失列出候选路径
- **WHEN** SDK 目录树为空时解析 aarch64 OHOS triple
- **THEN** 返回 `Err`，错误信息同时包含 clang 资源目录模式路径 `llvm/lib/clang/<version>/bin/aarch64-linux-ohos/lldb-server` 与 HMS 候选路径 `hms/native/lldb/aarch64-linux-ohos/lldb-server`

### Requirement: debugger setup 计划与端口常量
OHOS debugger setup MUST 依次包含 `shell mkdir -p /data/local/tmp/dx`、`file send` 到 `/data/local/tmp/dx/lldb-server`、`shell chmod 755` 与 `fport tcp:10086 tcp:10086`（带可选 `-t <serial>` 前缀）。server 命令 MUST 在 `/data/local/tmp/dx` 运行并监听 `*:10086`；attach URL MUST 指向 `connect://localhost:10086` 并含目标 PID。OHOS 调试流程与端口转发清理 MUST 使用同一端口常量 `OHOS_DEBUGGER_HOST_PORT`（值 10086），MUST NOT 在 OHOS 流程硬编码字面量。

#### Scenario: setup 首条 mkdir 与后续命令
- **WHEN** 以带设备 `SERIAL` 与不带设备生成 debugger attach 计划
- **THEN** `setup_commands` 长度 4，首条为 `shell mkdir -p /data/local/tmp/dx`，随后 `file send`、`shell chmod 755 /data/local/tmp/dx/lldb-server`、`fport tcp:10086 tcp:10086`；所有命令带或不带 `-t SERIAL` 前缀一致；`server_command` 含 `cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:10086'`

#### Scenario: attach URL 与端口常量
- **WHEN** 生成 attach URL 与清理计划
- **THEN** URL 含 `'pid':'4321'` 与 `platform connect connect://localhost:10086`；清理计划生成 `rport rm tcp:<devserver_port> tcp:<devserver_port>` 与 `fport rm tcp:10086 tcp:10086`（带可选设备前缀）；OHOS 调试与清理流程使用同一端口常量值 `10086`

### Requirement: lldb-server 子进程生命周期
OHOS `open_debugger` 启动的 `hdc` lldb-server 子进程 MUST 由 `AppBuilder` 持有的句柄管理，子进程在句柄 drop 时 MUST 被终止。`soft_kill`、`open_ohos` 重启与重复 `open_debugger` MUST 停止旧子进程（发送停止信号并等待监控任务结束）；句柄被 Drop 时 MUST 发送停止信号使监控任务取消、子进程被回收。监控任务的 stderr 收集与退出摘要行为 MUST 保持不变。

#### Scenario: 启动后由句柄管理并终止
- **WHEN** OHOS 调试器启动一个长生命周期子进程后触发停止/关闭/重复 attach
- **THEN** 旧子进程在 5 秒超时内结束并被回收；自然退出的子进程停止调用亦完成；stderr 收集与退出摘要行为不变

#### Scenario: shutdown/重启/重复 attach 回收子进程
- **WHEN** 分别执行 `soft_kill`、`open_ohos` 重启与重复 `open_debugger`
- **THEN** 旧 lldb-server 子进程均被停止，不遗留后台进程；监控任务的 stderr 收集与退出摘要行为不变

#### Scenario: handle 停止与 Drop 信号
- **WHEN** 构造含停止信号发送端的 `OhosLldbServerHandle` 并将其 Drop
- **THEN** 接收端观察到停止信号或通道关闭，不 panic
