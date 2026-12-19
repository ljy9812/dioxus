# ohos-device-automation Specification

## Purpose

定义 `scripts/ohos-autotest.ps1` 的多设备矩阵行为：设备参数与选择、每设备独立执行与产物
目录、聚合 summary、失败退出码，以及签名材料只读复用与 Gate 2 手动设备层文档。

## ADDED Requirements

### Requirement: 多设备参数与设备选择

`ohos-autotest.ps1` SHALL 接受 `-Device` 为一个或多个序列号（PowerShell 数组或逗号分隔的
单个字符串），并 SHALL 接受 `-AllDevices` 以选择所有已连接设备。同时传入 `-Device` 与
`-AllDevices` SHALL 报参数冲突错误并退出 1。未提供选择参数时：无设备 SHALL 报错退出 1；
仅一台设备 SHALL 使用该设备；多台设备 SHALL 保持既有行为（选择第一台并输出警告，提示用
`-Device` 或 `-AllDevices`）。`-AllDevices` 且无设备 SHALL 报错退出 1。显式 `-Device` 中
任一序列号不在 `hdc list targets` 中时 SHALL 在构建/安装前报错退出 1，错误列出请求的设备
与当前已连接设备。设备选择顺序 SHALL 去重并保持输入顺序。

#### Scenario: 多值与非零退出码
- **WHEN** 连接两台设备 `A`、`B` 并执行 `ohos-autotest.ps1 -Device A,B`
- **THEN** 脚本在两台设备上分别执行同一 HAP 的测试，不再提示“仅使用首个设备”，最终按结果返回 0 或 1

#### Scenario: `-AllDevices` 选择全部设备
- **WHEN** 连接 `A`、`B` 并执行 `ohos-autotest.ps1 -AllDevices`
- **THEN** 脚本依次在 `A` 与 `B` 上执行测试并汇总结果

#### Scenario: 参数冲突或设备不存在
- **WHEN** 同时传入 `-Device A -AllDevices`，或 `-Device X` 而 `X` 不在已连接列表
- **THEN** 脚本在构建前报错退出 1，错误列出冲突或请求设备与当前已连接设备列表

#### Scenario: 未指定设备保持向后兼容
- **WHEN** 不传 `-Device`/`-AllDevices` 且仅连接一台设备；或不传且连接多台设备
- **THEN** 单设备时使用该设备；多设备时选取第一台并输出使用 `-Device`/`-AllDevices` 的警告；零设备时报错退出 1

### Requirement: 单次构建与每设备执行

脚本 SHALL 在设备循环外仅执行一次构建与签名预置（`Set-OhosSigningConfig` 读取
`signing/example-ohos-runner`，签名材料 SHALL 只读复用且不被修改），矩阵中各设备 SHALL 复用
同一 signed HAP；每台设备 SHALL 独立执行 `hdc -t <serial>` 安装（含既有 uninstall 重试）、
清理 hilog、`aa force-stop`、`aa start`、`DIOXUSRunner` hilog 轮询与报告回收。单台设备安装、
启动或超时失败 SHALL 记录该设备失败并继续处理其余设备（不中止整个矩阵）。

#### Scenario: 多设备复用一次构建
- **WHEN** 通过 `-Device A,B` 运行矩阵
- **THEN** `dx build --platform ohos --package example-ohos-runner --features autotest` 仅执行一次，两台设备使用同一 signed HAP 安装运行

#### Scenario: 单设备失败继续其余设备
- **WHEN** 设备 `A` 在运行中超时或测试失败而设备 `B` 正常
- **THEN** 脚本完成 `B` 的执行、记录 `A` 的失败阶段与超时/失败信息与 faultlog，最终整体 exit 1

#### Scenario: 签名只读复用
- **WHEN** 检查设备自动化流程与 `signing/` 目录
- **THEN** 签名配置仅从 `signing/example-ohos-runner/signing-config.json5` 读取写入生成工程，签名材料文件内容与时间戳不变，无需新增签名材料

### Requirement: 每设备产物目录与聚合 summary

单设备运行 SHALL 保持原平铺布局（`<OutDir>/hilog.txt`、报告文件、`faultlog/`）。多设备运行
时每台设备 SHALL 使用独立目录 `<OutDir>/<serial>/`（序列号中不适合文件名的字符替换为 `_`）
分别保存 `hilog.txt`、可回收的 `test-report.json`/`test-report.ndjson` 与 `faultlog/`。每次
运行（单设备或多设备）SHALL 在 `<OutDir>/summary.json` 写入聚合结果，包含运行时间、bundle
以及 `devices` 数组；每项 SHALL 包含 `serial`、`result`（`passed`/`failed`/`timeout`）、
`exitCode`、`artifactsDir`、解析到的 `summary`（`total`/`passed`/`failed`/`skipped`/
`durationMs`，无可用 summary 时为 `null`）和 `faultlog` 路径信息。

#### Scenario: 多设备产物隔离与聚合
- **WHEN** 以 `-Device A,B` 完成运行
- **THEN** 存在 `<OutDir>/A/hilog.txt`、`<OutDir>/B/hilog.txt` 及各自报告/faultlog 目录，且 `<OutDir>/summary.json` 的 `devices` 数组含 `A` 与 `B` 两项及各自计数与结果

#### Scenario: 单设备平铺布局保持
- **WHEN** 仅在一台设备上运行
- **THEN** `<OutDir>/hilog.txt` 等产物位于 `<OutDir>` 根下（路径兼容既有归档），同时生成 `<OutDir>/summary.json`

### Requirement: 失败退出码与设备清理

脚本 SHALL 仅在所有目标设备均成功（解析到有效 `TEST SUMMARY` 且 `failed == 0` 且未超时）时
返回 exit 0；任一设备安装失败、超时、无法解析 summary 或 `failed > 0` 时 SHALL 在完成其余
设备后返回 exit 1。失败设备 SHALL 回收最新 `jscrash`/`cppcrash`/`appfreeze` faultlog。未传
`-KeepApp` 时每台设备 SHALL 在结束时卸载应用；传入 `-KeepApp` 时保留。

#### Scenario: 全部设备通过返回 0
- **WHEN** 所有目标设备均得到 `failed=0` 的 TEST SUMMARY
- **THEN** 脚本返回 exit 0 且 `summary.json` 中每项 `result` 为 `passed`

#### Scenario: 任一设备失败返回 1
- **WHEN** 任一设备出现测试失败、超时或安装失败
- **THEN** 脚本返回 exit 1，`summary.json` 中对应项 `result` 为 `failed` 或 `timeout` 并保留下载的 faultlog

#### Scenario: 默认卸载与 KeepApp
- **WHEN** 未传 `-KeepApp`；或传入 `-KeepApp`
- **THEN** 每台设备结束时分别执行卸载（`bm uninstall -n <bundle>`）；`-KeepApp` 时保留已安装应用

### Requirement: 设备层 Gate 2 与文档

设备测试 SHALL 继续作为 Gate 2 手动/脚本门禁，SHALL NOT 添加 GitHub-hosted CI 设备 job；
CI host 层 SHALL 不依赖设备或 OpenHarmony SDK。`notes/ohos-setup.md` SHALL 记录多设备调用
示例（`-Device A,B` 与 `-AllDevices`）、产物目录与 `summary.json`/退出码契约、签名复用方式
以及设备测试在 CI 中的定位（人工/自托管触发，非 hosted runner）。

#### Scenario: 文档记录多设备与 Gate 2 契约
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 存在设备自动化小节，包含 `-Device` 多值/`-AllDevices` 说明、`<OutDir>/<serial>/` 与 `summary.json` 字段说明、退出码规则、`signing/example-ohos-runner` 只读复用说明，以及“设备层保持 Gate 2 手动触发、不入 hosted CI”的说明

#### Scenario: CI 不包含设备自动化 job
- **WHEN** 检查 `.github/workflows/ohos-host.yml` 与上游工作流
- **THEN** 不存在 `hdc`、OHOS SDK 或设备运行步骤，设备自动化仅由 `scripts/ohos-autotest.ps1` 在 Gate 2 人工触发
