# ohos-cli-hotpatch-gate Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 热补丁架构门控
OHOS 热补丁 SHALL 仅接受 `aarch64-unknown-linux-ohos` 与 `x86_64-unknown-linux-ohos`；`armv7-unknown-linux-ohos` 与 `i686-unknown-linux-ohos` MUST 被显式拒绝，错误信息包含 offending triple 与 `aarch64`/`x86_64` 提示。补丁锚点指令 MUST 保持 AArch64 `[0xC0,0x03,0x5F,0xD6]`、X86_64 `[0xC3]`，其他架构无锚点。

#### Scenario: 架构门控与文档
- **WHEN** 对 aarch64/x86_64/armv7/i686 OHOS triple 校验热补丁支持
- **THEN** aarch64/x86_64 通过；armv7/i686 返回 `Err` 含 triple 与架构提示；anchor bytes 与上述值一致

### Requirement: 热补丁门控死代码治理
生产代码 SHALL NOT 包含 `validate_hotpatch_support` 死函数；`hotpatch_target_supported(Ohos)` MUST 返回 `false`（OHOS 必须经 triple 门控判断），其他 7 种 BundleFormat MUST 返回 `true`；`hotpatch_target_supported_for_triple` 对 OHOS 使用 `ohos_hotpatch_triple_supported(triple)`。

#### Scenario: 死代码移除与 OHOS bundle 级语义
- **WHEN** 检查 `runner.rs` 源码并调用 bundle 级与 triple 级门控
- **THEN** `validate_hotpatch_support` 不存在；`hotpatch_target_supported(Ohos)` 为 false 其余为 true；`validate_hotpatch_support_for_triple(Ohos, aarch64, true)` 为 `Ok`、armv7 为 `Err`、armv7 且禁用为 `Ok`

### Requirement: 测试 harness 覆盖 OHOS i686
`harness-fullstack-multi-target` 的 OHOS `device_triples` SHALL 包含 `aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`、`i686-unknown-linux-ohos` 四项。

#### Scenario: harness i686
- **WHEN** 读取 `test_harnesses.rs` 的 OHOS device triples 配置
- **THEN** 四项均存在
