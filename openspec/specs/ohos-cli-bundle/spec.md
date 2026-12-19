# ohos-cli-bundle Specification

## Purpose
定义 `dx bundle` 在 OpenHarmony 目标上的明确行为：拒绝打包并给出正确替代命令，避免产出
误导性的 bundle 目录/成功结果。

## Requirements

### Requirement: OHOS 目标 `dx bundle` 打包 HAP
`dx bundle --platform ohos` SHALL 不再拒绝 OHOS 目标，而是通过 `AppBuilder` 完成构建后复用 `BuildRequest::ohos_hap_path()` 定位的 HAP（优先 `entry-default-signed.hap`，否则 `entry-default-unsigned.hap`），清空并重建 `client.bundle_dir(BundleFormat::Ohos)`，将 HAP 以原文件名复制到该 bundle 目录，并把该副本路径加入 `StructuredOutput::BundleOutput.bundles`。若构建后 HAP 不存在 SHALL 返回包含期望路径的错误。OHOS 的默认 package types SHALL 保持为空列表；显式 `--package-types` 为任意非空列表时 SHALL 报错拒绝，空列表 SHALL 接受。指定 `--out-dir` 时沿用既有复制逻辑把 bundle 产物复制到该目录。

#### Scenario: OHOS bundle 产出 HAP 副本
- **WHEN** 对 OHOS 目标执行 `dx bundle --platform ohos` 且构建产出 `entry-default-signed.hap`
- **THEN** `target/dx/<main_target>/bundle/ohos/entry-default-signed.hap` 存在且内容与组装产物一致，输出 bundles 包含该路径

#### Scenario: 缺少 HAP 时返回错误
- **WHEN** 构建结束后 `ohos_hap_path()` 指向的文件不存在
- **THEN** 命令以错误失败，错误信息包含期望的 HAP 路径

#### Scenario: OHOS 拒绝非空 package types
- **WHEN** 对 OHOS 执行 `dx bundle --platform ohos --package-types apk`
- **THEN** 以错误失败并说明 OHOS 不支持 package types

#### Scenario: OHOS 接受空 package types
- **WHEN** 对 OHOS 执行 `dx bundle --platform ohos`（默认空 package types）或显式传空列表
- **THEN** 校验通过并继续打包 HAP
