# Spec Delta — ohos-cli-request-planning

## MODIFIED Requirements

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

## ADDED Requirements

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
