# ohos-cli-bundle Specification

## Purpose

定义 `dx bundle` 在 OpenHarmony 目标上的明确行为：拒绝打包并给出正确替代命令，避免产出
误导性的 bundle 目录/成功结果。

## ADDED Requirements

### Requirement: OHOS 目标 `dx bundle` 明确拒绝

当客户端或服务端构建目标格式为 OHOS 时，`dx bundle` SHALL 在开始任何应用编译之前以非零
退出码失败，错误信息 SHALL 说明 `dx bundle` 不支持 OpenHarmony，并给出替代指引：使用
`dx build --platform ohos` 产出 HAP，且提及
`entry-default-signed.hap`（位于生成的 OHOS 输出目录
`entry/build/default/outputs/default/`）。即使显式传入 `--package-types`，OHOS 目标仍 SHALL
以同一错误拒绝。拒绝时 SHALL NOT 生成 `bundles` 列表、复制输出目录或报告 bundling 成功；
OHOS 的默认 package types 仍 SHALL 为空列表且 OHOS 不接受任何 package type。非 OHOS
格式的 bundle 行为 SHALL 保持不变。

#### Scenario: 默认参数下 OHOS bundle 被拒绝
- **WHEN** 对 OHOS 目标执行 `dx bundle --platform ohos`
- **THEN** 命令在构建前失败并返回非零退出码，错误包含 `dx bundle`、`does not support OpenHarmony`、`dx build --platform ohos` 与 `entry-default-signed.hap`，不创建/复制 bundle 输出目录

#### Scenario: 显式 package type 不改变 OHOS 拒绝
- **WHEN** 对 OHOS 目标执行 `dx bundle --platform ohos --package-types apk`（或任意 package type）
- **THEN** 仍以相同的 OHOS 不支持错误失败，不产生 bundle 产物

#### Scenario: 非 OHOS 格式保持原有行为
- **WHEN** 以 Web、Server、Linux、macOS、Windows、Android 或 iOS 格式执行 bundle
- **THEN** 支持性校验通过并沿用原有默认 package types 与分发逻辑
