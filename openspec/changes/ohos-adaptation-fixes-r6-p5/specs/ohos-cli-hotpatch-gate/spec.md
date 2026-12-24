# Spec Delta — ohos-cli-hotpatch-gate

## ADDED Requirements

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
