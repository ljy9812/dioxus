# ohos-cli-scripts Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-p2. Update Purpose after archive.

## Requirements

### Requirement: `release-smoke.ps1` 跨 tag 检测 crash 标记
`release-smoke.ps1` 的安装启动冒烟 SHALL 对未按 `DioxusRunner` 过滤的 `hilog -x` 输出执行 forbidden 标记检测（`Fatal signal`、`panicked at` 等），避免其他 tag 输出的崩溃标记被过滤掉；`first frame <n>ms` 标记仍须在日志中存在。`Get-ReleaseLogFindings` SHALL 对整段日志报告 forbidden 命中并提取 first frame。`-SelfTest` SHALL 覆盖其他 tag（非 `DioxusRunner`）的 forbidden 标记命中与缺失 first frame 的失败场景。

#### Scenario: 其他 tag 的 crash 标记被检出
- **WHEN** 日志同时含 `I DioxusRunner: first frame 321ms` 与 `E C01500: Fatal signal 11`
- **THEN** `Get-ReleaseLogFindings` 报告 forbidden 命中 `Fatal signal`，冒烟失败

#### Scenario: 干净日志通过
- **WHEN** 日志仅有 `I DioxusRunner: first frame 321ms` 且无 forbidden 标记
- **THEN** forbidden 命中为空且 firstFrameMs 为 321

### Requirement: `perf-baseline.ps1` 依据 ok 返回退出码
`perf-baseline.ps1` 主流程 SHALL 在 `summary.ok` 为 false 时以非零退出码（1）结束，为 true 时退出 0；退出码判定 SHALL 由可单测的纯函数完成，`-SelfTest` SHALL 覆盖 ok=true→0 与 ok=false→1。

#### Scenario: ok=false 退出码为 1
- **WHEN** `Write-PerfSummary` 产出 `ok=false` 的 summary
- **THEN** 退出码判定函数返回 1

#### Scenario: ok=true 退出码为 0
- **WHEN** 产出 `ok=true` 的 summary
- **THEN** 退出码判定函数返回 0

### Requirement: `build-multiarch.ps1` 加载 env.ps1 并注入 ability 源码
`build-multiarch.ps1` SHALL 在解析 SDK 环境之前，若 `<WorkspaceRoot>/scripts/env.ps1` 存在则 dot-source 加载；若 `<WorkspaceRoot>/deps-tauri3/openharmony-ability` 存在且 `DIOXUS_OHOS_ABILITY_SRC` 未设置，SHALL 将其设为该路径。主流程与辅助函数共用该初始化路径，`-SelfTest` SHALL 使用临时目录验证 env.ps1 加载与 ability 路径注入不影响用户已设置的 `DIOXUS_OHOS_ABILITY_SRC`。

#### Scenario: 加载 env.ps1 设置的环境变量
- **WHEN** 临时工作区 `scripts/env.ps1` 设置自定义环境变量
- **THEN** 初始化后该变量在当前进程生效

#### Scenario: 注入 ability 源码目录
- **WHEN** 临时工作区存在 `deps-tauri3/openharmony-ability` 且 `DIOXUS_OHOS_ABILITY_SRC` 未设置
- **THEN** 初始化后 `DIOXUS_OHOS_ABILITY_SRC` 指向该目录的绝对路径

#### Scenario: 用户已设置 ability 源码时保留
- **WHEN** `DIOXUS_OHOS_ABILITY_SRC` 已设置为自定义路径
- **THEN** 初始化不覆盖该值

### Requirement: `scan-release-hooks.ps1` 参数化 features 并清理死变量
`scan-release-hooks.ps1` SHALL 通过 `-Features` 参数（默认 `mobile`）构建 `cargo tree --features ...` 查询，SHALL NOT 在函数中硬编码 `--features mobile`；`-SelfTest` SHALL 覆盖自定义 features 传入。脚本 SHALL 删除未使用的 `$archives` 变量赋值与 `$null = $archives` 死代码且不改变扫描结果。

#### Scenario: 默认 features 为 mobile
- **WHEN** 未传 `-Features`
- **THEN** 解析出的 cargo tree 参数包含 `--features mobile`

#### Scenario: 自定义 features 生效
- **WHEN** 传入 `-Features mobile,desktop`
- **THEN** cargo tree 参数包含 `--features mobile,desktop`

### Requirement: `measure-size.ps1` 基线判定
`measure-size.ps1` SHALL 支持可选 `-BaselinePath <json>`（格式：`{ "<variant>": { "hapBytes": <int>, "cdylibBytes": <int> } }`）：提供时按同一 variant 比较，`hapBytes` 或 `cdylibBytes` 超过基线的 105% 判定为回归（`ok=false`）并以非零退出码结束；不超过时 `ok=true` 退出 0；基线缺失该 variant 或未提供 `-BaselinePath` 时不判回归（退出 0）。

#### Scenario: 超过基线 105% 判定回归
- **WHEN** 当前 debug HAP 字节数为基线 105% 加 1 字节
- **THEN** 比较结果 `ok=false`，主流程退出码 1

#### Scenario: 恰好 105% 通过
- **WHEN** 当前字节数恰好等于基线 105%（整除）
- **THEN** 比较结果 `ok=true`

#### Scenario: 未提供基线不判回归
- **WHEN** 未传 `-BaselinePath`
- **THEN** 退出 0 且 summary 无回归错误

### Requirement: `measure-size.ps1` 输出去硬编码
`Write-SizeSummary` SHALL 移除写死的 `Reference baseline (roadmap record, ...): debug HAP 33.5 MB / cdylib 67.7 MiB.` 文本；summary JSON 与 markdown 表 SHALL 记录基线比较结果（`baseline`、`deltaBytes`、`ratio`、`ok`，未提供基线时为空/省略），且任何输出都不出现 `Reference baseline` 或 `33.5 MB`。

#### Scenario: markdown 不含硬编码基线文本
- **WHEN** 生成 size-table.md（含或不含基线）
- **THEN** 内容不包含 `Reference baseline` 与 `33.5 MB`

### Requirement: `check-tls-matrix.ps1` 精确匹配 feature 与包
`Test-TreeFeatureExpectations` SHALL 以行级/词边界精确匹配 feature 与包：feature 规格 `<package> feature "<name>"` 仅匹配去除树形前缀后后缀为 `<package> feature "<name>"` 的行（不得让 `...-extra` 满足 `...`）；包规格 `<name> v` 仅匹配存在 `<name> v<版本>` 包段的行（不得让 `openssl-sys-vendored v1` 或 `not-openssl-sys v1` 命中 `openssl-sys v`）。`-SelfTest` SHALL 增加上述子串假阳性/假阴性场景。

#### Scenario: feature 前缀子串不误判
- **WHEN** 树输出含 `tungstenite feature "rustls-tls-webpki-roots-extra"`
- **THEN** 要求 `tungstenite feature "rustls-tls-webpki-roots"` 的检查报告缺失，禁止检查不误判为命中该更短 feature

#### Scenario: 包名边界精确
- **WHEN** 树输出含 `not-openssl-sys v0.1.0` 或 `openssl-sys-vendored v0.2.0`
- **THEN** 禁止 `openssl-sys v` 的检查不报告命中

#### Scenario: 版本化包名正常命中
- **WHEN** 树输出含 `├── openssl-sys v0.9.104`
- **THEN** 禁止 `openssl-sys v` 的检查报告命中

### Requirement: 脚本 SelfTest 与补丁二进制决策记录
六个脚本（`release-smoke.ps1`、`perf-baseline.ps1`、`build-multiarch.ps1`、`scan-release-hooks.ps1`、`measure-size.ps1`、`check-tls-matrix.ps1`）SHALL 保持既有 `-SelfTest` 开关并在 SelfTest 通过时退出 0、失败时退出 1，且不引入新的外部工具依赖。`patches/README.md` SHALL 记录 `patches/v0.7.11/0006-*` 与 `0022-*` 内含约 8MB openssl 预编译二进制的保留决策（保留且不删除，因 manifest 哈希与应用链依赖），无 patch 文件内容变更。

#### Scenario: 各脚本 SelfTest 通过
- **WHEN** 依次执行六个脚本的 `-SelfTest`
- **THEN** 每个脚本退出码为 0

#### Scenario: 补丁二进制保留记录
- **WHEN** 读取 `patches/README.md`
- **THEN** 存在关于 openssl 预编译二进制约 8MB 的保留说明，且 patches manifest 校验保持通过
