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

### Requirement: OHOS 构建 harness 与参数冲突用例
CLI 测试 harness SHALL 提供 `harness-ohos-bundle` 用例：先断言 `dx build --platform ohos --bundle web` 失败且错误包含参数冲突信息（无需 SDK），再在 OHOS 工具链完整时断言 `dx build --target aarch64-unknown-linux-ohos` 推导 OHOS 平台并生成 CDyLib 产物，工具链不完整时经 skip 守卫打印 `SKIP` 原因。`packages/cli-harnesses/README.md` SHALL 列出 OHOS 平台解析规则（`--platform ohos`、`--bundle ohos`、`--target *-ohos` 推导与冲突规则）、该用例覆盖内容与 skip 条件。

#### Scenario: 参数冲突用例无需 SDK
- **WHEN** 运行 `harness-ohos-bundle` 的参数冲突步骤
- **THEN** `dx build --platform ohos --bundle web` 返回非零退出码且输出含 `--platform ohos conflicts with --bundle web`

#### Scenario: target 推导用例带 skip 守卫
- **WHEN** 运行 `harness-ohos-bundle` 的 `--target aarch64-unknown-linux-ohos` 步骤
- **THEN** OHOS 工具链缺失时输出 `SKIP harness-ohos-bundle: <原因>`；完整时构建成功、平台为 `BundleFormat::Ohos`、triple 为 `aarch64-unknown-linux-ohos`、产物为 CDyLib

#### Scenario: README 记录 OHOS harness
- **WHEN** 检查 `packages/cli-harnesses/README.md`
- **THEN** 平台列表含 OHOS 条目与 `--target *-ohos` 推导/冲突说明，并说明 `harness-ohos-bundle` 与 skip 条件
