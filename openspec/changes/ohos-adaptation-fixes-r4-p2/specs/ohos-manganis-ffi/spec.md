# ohos-manganis-ffi

## ADDED Requirements

### Requirement: FFI 生成模块名按插件唯一化
`#[manganis::ffi]` 宏生成的模块名 SHALL 基于插件名与源路径的 hash 唯一化（OHOS 前缀 `__ffi_ohos_`，Android 前缀 `__ffi_android_`，Darwin 前缀 `__ffi_darwin_`），同一模块中多个不同插件块不再产生重复模块定义错误（E0428）。

#### Scenario: 不同插件生成不同模块名
- **WHEN** 解析两个不同插件名或不同源路径的 FFI 声明并生成代码
- **THEN** 生成的模块名均以 `__ffi_ohos_` 开头且彼此不同
- **AND** 相同输入重复生成得到相同模块名
- **AND** 模块名后缀与 `__OHOS_PLUGIN_METADATA` 的 plugin hash 一致

#### Scenario: OHOS 生成器仍仅限 OHOS 目标
- **WHEN** 生成 OHOS FFI 代码
- **THEN** `cfg (target_env = "ohos")` 出现次数仍为 2
- **AND** 生成代码不含 host 平台 token

### Requirement: manganis-core 移除零消费方 Platform::Ohos
`manganis-core::ffi` SHALL 移除无生产消费方的 `Platform::Ohos` 变体，并更新 `PlatformFlags::all()` 为 `0b000111`、`mobile()` 为 `0b000011`；`OhosPluginMetadata` 与 `SymbolData::OhosPlugin` SHALL 保留。

#### Scenario: 平台掩码与变体一致
- **WHEN** 调用 `PlatformFlags::all()` 与 `PlatformFlags::mobile()`
- **THEN** 原始值分别为 `0b000111` 与 `0b000011`
- **AND** `Platform` 枚举不再包含 `Ohos` 变体
