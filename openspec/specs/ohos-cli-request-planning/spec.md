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

### Requirement: `--bundle ohos` 平台推导
`dx` SHALL 在请求规划开始时解析构建平台：`--bundle ohos`，或 `--target *-ohos` 且未显式指定 `--platform`（`Platform::Unknown`）且未给出非 `ohos` 的 `--bundle` 时，推导为 `Platform::Ohos`；显式非 OHOS `--platform` 永远优先（`--platform web --bundle ohos` 仍为 Web）。以下组合 MUST 返回包含修复建议的错误：`--platform ohos` 搭配非 `ohos` 的 `--bundle`（如 `--bundle web`）；`--platform ohos` 搭配非 `*-ohos` 的 `--target`；显式非 OHOS `--platform` 搭配 `*-ohos` 的 `--target`；`--bundle ohos` 搭配非 `*-ohos` 的 `--target`；`--platform` 未指定且 `--bundle` 非 `ohos` 但 `--target *-ohos`。推导/校验结果 MUST 在 `BuildRequest::new` 的所有平台相关分支之前生效，使 `--bundle ohos`、`--target *-ohos` 与 `--platform ohos` 产生等价的 identifier/lib_name 校验、设备 ABI 探测、triple 与 linker 选择。

#### Scenario: 平台推导组合矩阵
- **WHEN** 以 `(Unknown, Some(Ohos))`、`(Unknown, Some(Android))`、`(Unknown, None)`、`(Android, Some(Ohos))`、`(Ohos, None)`、`(Ohos, Some(Ohos))`、`(Web, Some(Ohos))` 以及 `(MacOS/Windows/Linux/Ios/Server/Liveview, Some(Ohos))` 且无 target 调用平台解析
- **THEN** 依次得到 `Ohos`、`Unknown`、`Unknown`、`Android`、`Ohos`、`Ohos`、`Web`；其余显式平台均保持原平台不变

#### Scenario: `--target *-ohos` 推导与冲突拒绝
- **WHEN** 以 `(Unknown, None, Some(aarch64-unknown-linux-ohos))`、`(Unknown, Some(Web), Some(aarch64-unknown-linux-ohos))`、`(Ohos, Some(Web), None)`、`(Ohos, None, Some(x86_64-unknown-linux-gnu))`、`(Web, None, Some(aarch64-unknown-linux-ohos))`、`(Unknown, Some(Ohos), Some(x86_64-unknown-linux-gnu))` 调用平台解析
- **THEN** 第一组得到 `Ohos`；其余五组返回错误，消息分别包含 `--bundle web conflicts with --target`、`--platform ohos conflicts with --bundle web`、`--platform ohos conflicts with --target`、`--target ... is an OpenHarmony target`、`--bundle ohos conflicts with --target` 的提示

#### Scenario: 请求初始化统一使用推导平台
- **WHEN** 以 `--bundle ohos` 或 `--target aarch64-unknown-linux-ohos` 且未指定 `--platform` 初始化构建请求，或检查请求初始化后的平台相关决策
- **THEN** 与 `--platform ohos` 一样执行 OHOS identifier/lib_name 校验、设备 ABI 探测与 OHOS triple/linker 选择；显式 `--platform android --bundle ohos` 仍按 Android 规划

### Requirement: `bundle_identifier()` 失败传播
`BuildRequest::bundle_identifier()` SHALL 返回 `Result<String>`，在标识符解析失败（如非法 OHOS `ohos.identifier` 覆盖）时向调用方返回包含非法值信息的错误，MUST NOT 记录日志后静默回退 `com.example.*`。所有调用点 MUST 传播错误（`?`）或在无法传播的上下文（`serve/runner.rs::client_connected` 的 iOS 容器查询）显式记录 warn 并跳过该查询。

#### Scenario: 非法 OHOS identifier 报错
- **WHEN** OHOS 配置提供非法 identifier（如 `com.bad-name.app`、`com.1app`、`com`），调用 `resolve_bundle_identifier` 或 `bundle_identifier()`
- **THEN** 返回 `Err` 且错误信息包含非法值，不返回 `com.example.*` 回退值

#### Scenario: 合法与默认 identifier
- **WHEN** OHOS 配置提供合法 override（如 `com.acme_app.app`）或未提供 identifier
- **THEN** 返回 `Ok("com.acme_app.app")` 或默认 `com.example.<小写下划线可执行名>`

#### Scenario: 调用点传播或显式降级
- **WHEN** 以非法 identifier 触发各调用点（含 iOS 容器查询）或执行全 target 编译
- **THEN** 除 `serve/runner.rs::client_connected` 外调用点返回包含非法值的错误；`client_connected` 记录 warn 并跳过 `xcrun simctl get_app_container` 查询，不 panic；全部 target 编译通过

### Requirement: OHOS 宿主平台判定
`Platform::from_identifier("desktop")` 与宿主 bundle 格式判定在 OHOS 宿主（`target_env = "ohos"`）上 SHALL 分别返回 `Platform::Ohos` 与 `BundleFormat::Ohos`，不得因 OHOS 满足 `unix`/`target_os = "linux"` 而判定为 Linux；macOS、Windows、Linux 的既有映射 MUST 保持不变，无匹配平台别名时 `from_identifier` 返回 `None`（保持既有 clap 非法值报错路径），无匹配宿主 bundle 格式回退 `BundleFormat::Web`。

#### Scenario: OHOS 宿主不被误判为 Linux
- **WHEN** 宿主判定输入为 OHOS 与 unix/linux 同时为真
- **THEN** desktop 平台别名返回 `Ohos`，宿主 bundle 格式返回 `Ohos`

#### Scenario: 其它宿主映射不变
- **WHEN** 宿主判定输入分别为 macOS、Windows、Linux、无匹配
- **THEN** 平台别名分别返回 `MacOS`、`Windows`、`Linux`、`None`；宿主 bundle 格式分别为 `MacOs`、`Windows`、`Linux`、`Web`

### Requirement: OhosConfig 应用元数据字段与优先级
`[ohos]` 配置 SHALL 支持可选字段 `icon`、`app_name`、`version_name`（字符串）。应用名 MUST 按 `[ohos] app_name`、`[application] name`、可执行名 PascalCase 回退顺序解析；版本名 MUST 按 `[ohos] version_name`、`[bundle] version`、crate 版本回退顺序解析；图标源 MUST 按 `[ohos] icon`、`[bundle] icon` 首项、无 回退顺序解析（相对路径相对 crate 目录解析）。显式配置的空串、纯空白或含控制字符值 MUST 导致构建失败且错误信息包含字段名；`versionCode` 计算不变。

#### Scenario: 优先级解析
- **WHEN** 同时配置 `[ohos] app_name` 与 `[application] name`，或同时配置 `[ohos] version_name` 与 `[bundle] version`，或同时配置 `[ohos] icon` 与 `[bundle] icon`
- **THEN** 分别取 `[ohos]` 字段值；未配置时依次回退到后序来源

#### Scenario: 非法元数据报错
- **WHEN** `[ohos] app_name` 为空串或含换行/控制字符，或 `[ohos] version_name` 为空，或 `[ohos] icon` 为空串
- **THEN** 构建返回错误且错误信息包含对应字段名（如 `ohos.app_name`、`ohos.version_name`、`ohos.icon`）
