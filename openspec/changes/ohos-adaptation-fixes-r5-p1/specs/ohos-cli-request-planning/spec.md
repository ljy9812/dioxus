## ADDED Requirements

### Requirement: `--bundle ohos` 平台推导
`dx` SHALL 在请求规划开始时把平台推导为：当 `--bundle` 为 `ohos` 且未显式指定 `--platform`（`Platform::Unknown`）时使用 `Platform::Ohos`；显式 `--platform` 永远优先；其它 bundle 格式（android/web/ios/macos/windows/linux/server/liveview）MUST NOT 推导平台。推导结果 MUST 在 `BuildRequest::new` 的所有平台相关分支之前生效，使 `--bundle ohos` 与 `--platform ohos` 产生等价的 identifier/lib_name 校验、设备 ABI 探测、triple 与 linker 选择。

#### Scenario: 平台推导组合矩阵
- **WHEN** 以 `(Unknown, Some(Ohos))`、`(Unknown, Some(Android))`、`(Unknown, None)`、`(Android, Some(Ohos))`、`(Ohos, None)`、`(Ohos, Some(Web))`、`(Web, Some(Ohos))` 以及 `(MacOS/Windows/Linux/Ios/Server/Liveview, Some(Ohos))` 调用平台推导
- **THEN** 前七组依次得到 `Ohos`、`Unknown`、`Unknown`、`Android`、`Ohos`、`Ohos`、`Web`；其余显式平台均保持原平台不变

#### Scenario: 请求初始化统一使用推导平台
- **WHEN** 以 `--bundle ohos` 且未指定 `--platform` 初始化构建请求，或检查请求初始化后的平台相关决策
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
