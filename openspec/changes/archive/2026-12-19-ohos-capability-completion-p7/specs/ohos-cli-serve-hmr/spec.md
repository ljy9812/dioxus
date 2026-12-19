# ohos-cli-serve-hmr Specification

## Purpose

定义 `dx serve --platform ohos` 的真机热重载链路契约（devserver WebSocket 连接、RSX 模板热
重载、Rust 全量重建/重装/重启、启动日志与重建前停止旧进程）、`--hot-patch` 在 OHOS 的明确
拒绝，以及可重复的脚本化手动验证流程与归档要求。

## ADDED Requirements

### Requirement: OHOS debug `dx serve` HMR 全链路

`dx serve --platform ohos`（debug 构建）SHALL 完成：构建 OHOS 应用、为 devserver 端口建立
设备反向转发（`hdc rport`）、把含 devserver 地址与构建标识的会话 `.env` 推送到设备并启动
安装好的 signed HAP、由 `EntryAbility` 拉起应用；应用 SHALL 通过 `/_dioxus` WebSocket
连接 devserver。仅修改 RSX 模板内容且模板 diff 可用时，devserver SHALL 推送模板热重载消息
使页面更新而不重新构建、不重装、不重启应用；修改 Rust 文件中非 RSX 内容时 SHALL 触发全量
重建，并在构建完成后重装 HAP、重启应用并重新建立 devserver 连接。资源文件热重载 SHALL
沿用既有 OHOS 资产推送路径。HMR 连接仅在 debug 构建且启用 devtools 时生效；release 构建
SHALL NOT 被视为支持 HMR，并应在文档中说明。

#### Scenario: 首次 serve 启动并连接 devserver
- **WHEN** 在 OHOS 设备上执行 `dx serve --platform ohos`（debug，应用启用 devtools 且存在有效签名）
- **THEN** 应用安装并启动成功后日志出现 `OpenHarmony app launched`，随后 devserver 新连接日志出现 `Devtools client connected`

#### Scenario: RSX 模板修改热重载不重装
- **WHEN** serve 运行中仅修改页面 RSX 模板中的静态文本（如 `src/views/home.rs` 的 `h1` 文本）
- **THEN** 日志出现 `Hotreloading:` 且包含对应文件，`OpenHarmony app launched` 与 `Devtools client connected` 计数不增加，页面显示更新后的文本

#### Scenario: 非 RSX Rust 修改触发全量重建与重装
- **WHEN** serve 运行中修改 Rust 源文件的非 RSX 内容（如增改一个常量或非模板表达式）
- **THEN** 触发全量重建，完成后日志新增一次 `OpenHarmony app launched` 与一次新的 `Devtools client connected`，设备上运行新构建的应用

#### Scenario: release 构建不支持 HMR 需文档化
- **WHEN** 阅读 OHOS serve/HMR 文档或检查 release 构建条件
- **THEN** 文档明确说明 HMR 需要 debug 构建与 devtools（`debug_assertions` + `devtools`），release 不建立热重载连接

### Requirement: `--hot-patch` 在 OHOS 明确拒绝

当目标为 OHOS 且启用 `--hot-patch` 时，`dx serve` SHALL 在启动构建/安装前以非零结果失败，
错误信息 SHALL 包含固定说明：`Hot-patching (--hot-patch) is not supported for the OpenHarmony
target` 并提示移除 `--hot-patch` 使用全量重建与热重载。`dx tools hotpatch` 的目标为 OHOS 时
SHALL 以同一说明失败（在读取 stdin 与构建前）。OHOS 未启用 `--hot-patch` 时（包括 `dx run`
强制禁用）SHALL 正常继续；非 OHOS 格式的 `--hot-patch` 行为 SHALL 保持不变。

#### Scenario: serve OHOS 启用 hot-patch 被拒绝
- **WHEN** 执行 `dx serve --platform ohos --hot-patch`
- **THEN** 命令在构建与安装前失败并返回非零退出码，错误包含 `Hot-patching (--hot-patch) is not supported for the OpenHarmony target`，不产生 hotpatch/Fat 构建产物

#### Scenario: `dx tools hotpatch` 目标为 OHOS 被拒绝
- **WHEN** 以 OHOS 目标执行 `dx tools hotpatch --aslr-reference ...`
- **THEN** 命令在读取 stdin 与构建前失败，错误包含相同的 `Hot-patching (--hot-patch) is not supported for the OpenHarmony target` 文案

#### Scenario: 禁用 hot-patch 或非 OHOS 目标不受影响
- **WHEN** OHOS 未启用 `--hot-patch`，或以其他平台格式启用 `--hot-patch`
- **THEN** 校验通过并继续原有流程

### Requirement: OHOS 启动卫生与可观测日志

在 OHOS 上安装并启动 HAP 之前，`dx` SHALL 对目标 bundle 执行 `aa force-stop` 以停止可能仍在
运行的旧实例，并 SHALL 容忍该命令失败（例如应用未运行时）继续安装；成功完成 `aa start` 后
SHALL 输出包含 `OpenHarmony app launched` 的信息级日志，启动流程失败时 SHALL 输出包含
`Failed to launch OpenHarmony app` 的错误日志。devserver 接受新的 devtools WebSocket 连接时
SHALL 输出包含 `Devtools client connected` 的信息级日志。上述日志标记 SHALL 在非 TUI 输出中
可被脚本捕获。

#### Scenario: 重建前停止旧进程
- **WHEN** 全量重建完成并再次安装启动 OHOS 应用
- **THEN** 安装前执行 `aa force-stop <bundle>`，旧应用实例被停止，新启动实例独占运行

#### Scenario: force-stop 失败容忍
- **WHEN** 应用尚未运行或 `aa force-stop` 返回非零
- **THEN** `dx` 不因此中止流程，继续推送 `.env`、安装与 `aa start`

#### Scenario: 启动失败可见
- **WHEN** `hdc install` 或 `aa start` 等启动步骤失败
- **THEN** 日志输出包含 `Failed to launch OpenHarmony app` 的错误并附带失败原因

### Requirement: 脚本化 HMR 手动验证流程

工作区 SHALL 提供 `scripts/ohos-serve-hmr-smoke.ps1`：以 `example-ohos-runner`（复用
`signing/example-ohos-runner` 签名材料，只读）准备并启动 `dx serve --platform ohos`，等待
首次 `OpenHarmony app launched` 与 `Devtools client connected`；备份并修改
`src/views/home.rs` 的 RSX 文本验证热重载且不重装；再修改非 RSX Rust 内容验证全量重建/重装/
重连；在 `finally` 中恢复源文件、停止 `dx` 进程、按参数清理设备应用。脚本 SHALL 写出 serve
日志与含各断言结果的 `summary.json`；全部断言通过 exit 0，任一超时/断言失败 exit 1 并保留
失败日志；人工目视页面结果 SHALL 记入 `notes/manual-tests-ohos.md`，脚本不把未目视项记为
自动 PASS。

#### Scenario: HMR 冒烟全部通过
- **WHEN** 在签名有效且设备可用的环境运行 `scripts/ohos-serve-hmr-smoke.ps1`
- **THEN** 脚本完成 RSX 热重载与全量重建两阶段断言，恢复源文件，写出日志与 `summary.json`（包含 `rsxHotReload`、`fullRebuild`、`launchedCount`、`connectedCount`、`result`），返回 exit 0

#### Scenario: HMR 失败时恢复现场并返回失败
- **WHEN** 等待连接、热重载或全量重建任一阶段超时或标记缺失
- **THEN** 脚本在 `finally` 中恢复 `home.rs` 原始内容并停止 `dx`，写出失败日志与 summary，返回 exit 1，不伪造 PASS

#### Scenario: HMR 手动结果入档
- **WHEN** 检查 `notes/manual-tests-ohos.md`
- **THEN** 存在 `Toolchain` 章节中的 `toolchain.hmr_rsx` 与 `toolchain.hmr_rebuild` 行，备注记录脚本运行日期、设备序列号与目视结果（或显式未验证/豁免原因）
