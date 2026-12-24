# Spec Delta: ohos-manganis-ffi

## ADDED Requirements

### Requirement: manganis FNV-1a 与错误文案回归守卫
`manganis-macro` 的 `plugin_hash_for` SHALL 保持 FNV-1a 64-bit（不含 `DefaultHasher`）并保留固定
向量测试；`manganis::ohos::not_available_error` SHALL 保持文案指向 `set_invoker`；生成模块的
`#![allow(unused_imports, dead_code, non_snake_case)]` 与路径拼接双斜杠 SHALL 记录为已论证卫生项。

#### Scenario: 哈希与文案守卫
- **WHEN** 检查 `manganis-macro/src/ffi/ohos.rs` 与 `manganis/src/ohos.rs` 生产段并运行相关测试
- **THEN** 生产段含 FNV-1a 常量且不含 `DefaultHasher`；错误文案含 `set_invoker`；固定向量与文案测试通过

#### Scenario: 卫生项记录
- **WHEN** 检查生成代码与相关注释
- **THEN** 注释记录生成模块 allow 理由与路径拼接双斜杠说明
