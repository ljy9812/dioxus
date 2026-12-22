# ohos-cli-request-planning Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: 非法 OHOS bundle identifier 显式失败
当 `[ohos] identifier`（或解析到 OHOS 的 identifier override）不满足 OHOS bundle 名校验（至少两段点分隔、每段以 ASCII 字母开头、仅含 ASCII 字母/数字/`_`）时，构建请求规划 SHALL 返回错误并包含非法值，MUST NOT 静默回退默认值。合法 override MUST 原样使用；未配置 MUST 使用默认 `com.example.<小写下划线化可执行名>`；非 OHOS 平台的既有回退行为 MUST 保持不变。

#### Scenario: 非法 OHOS identifier
- **WHEN** override 为 `com.bad-name.app`、`com.1app`、`com`，或为合法 `com.acme_app.app`/未配置，或非 OHOS 平台非法 override
- **THEN** OHOS 非法 override 返回 `Err` 且错误含该值；合法 override 返回 `Ok("com.acme_app.app")`；未配置返回 `Ok("com.example.<name>")`；Linux 非法 override 仍回退 `com.example.MyApp`

### Requirement: OHOS 库名可配置
`[ohos] lib_name` SHALL 覆盖生成的库名与 native module 名，默认值为可执行名把 `-` 替换为 `_`。库名 MUST 非空、以 ASCII 字母开头、仅含 ASCII 字母/数字/`_`、不得以 `lib` 开头（忽略大小写）、不得以 `.so` 结尾（忽略大小写），否则构建 MUST 返回错误并提示 `[ohos] lib_name`。生成的库文件名 MUST 为 `lib<lib_name>.so`，`EntryAbility.ets` 与 `moduleName` MUST 使用 `<lib_name>`。

#### Scenario: OHOS 库名默认与覆盖
- **WHEN** 可执行名 `my-app` 未配置 `lib_name`；或配置 `custom_app`；或配置 `""`/`libfoo`/`Libfoo`/`foo.so`/`1app`/`a-b`/非 ASCII
- **THEN** 默认得 `my_app` 与 `libmy_app.so`；配置 `custom_app` 得 `custom_app` 与 `libcustom_app.so`；非法值返回 `Err` 且错误含 `lib_name`

### Requirement: workspace spec 读取错误传播
重写 vendored 模块 `oh-package.json5` 的 workspace 依赖时，若清单文件不存在（NotFound）SHALL 返回成功且不修改；其他读取失败、JSON5 解析失败、序列化/写入失败 MUST 返回带路径上下文的错误，MUST NOT 静默成功。

#### Scenario: workspace spec 读取失败
- **WHEN** 模块目录缺少 `oh-package.json5`，或文件不可读（非 NotFound），或内容不是合法 JSON5
- **THEN** 缺失返回 `Ok(())`；不可读返回 `Err` 含路径；非法 JSON5 返回 `Err` 含 `failed to parse`；合法含 `workspace:*` 仍被重写

### Requirement: host OHOS triple 映射与拒绝
未指定 target 且未探测到设备时，OHOS 目标 triple SHALL 按宿主架构映射：Aarch64→`aarch64-unknown-linux-ohos`、X86_64→`x86_64-unknown-linux-ohos`、Arm→`armv7-unknown-linux-ohos`、X86_32→`i686-unknown-linux-ohos`；其他架构 MUST 返回错误，MUST NOT 回退宿主 triple。

#### Scenario: host triple 映射与拒绝
- **WHEN** 宿主架构为 Aarch64、X86_64、Arm、X86_32，或 Riscv64/Wasm32
- **THEN** 前四者分别得对应 OHOS triple；后两者返回 `Err` 且错误含 `Unsupported OpenHarmony host architecture`

### Requirement: 工具链完整性校验
OHOS 构建工具校验 SHALL 依次检查 linker、cc、cxx、ar、ranlib、sysroot、hdc、hvigorw、ohpm 存在且可执行（sysroot 为目录存在），首个缺失项 MUST 返回包含工具名、路径与 SDK 环境变量提示的错误。

#### Scenario: 工具链完整性
- **WHEN** 上述 9 项中任一项单独缺失，或全部存在
- **THEN** 缺失时返回 `Err` 含对应工具名与路径；全部存在返回 `Ok(())`

### Requirement: HAP 路径存在性
`ohos_hap_path` SHALL 在 `entry-default-signed.hap` 存在时返回该路径，否则在 `entry-default-unsigned.hap` 存在时返回该路径；两者均不存在时 MUST 返回错误并列出两个候选路径，MUST NOT 返回不存在的路径。

#### Scenario: HAP 路径存在性
- **WHEN** 仅 signed 存在、仅 unsigned 存在，或两者都不存在
- **THEN** 前两者分别返回对应路径；两者都不存在返回 `Err` 含两个候选路径与 `not found`

### Requirement: versionCode 上限校验
OHOS `versionCode` SHALL 保持 `major*1_000_000 + minor*1_000 + patch` 公式，并要求 major、minor、patch 均 ≤ 999；任一超过 999 MUST 返回错误（含版本号与 `999`），MUST NOT 生成溢出或歧义编码。

#### Scenario: versionCode 上限
- **WHEN** 版本为 `1.2.3`、`0.999.999`、`1.1000.0` 或 `0.0.1000`
- **THEN** 前两者得 `1_002_003` 与 `999_999`；后两者返回 `Err` 含版本号与 `999`
