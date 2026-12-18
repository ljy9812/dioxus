# ohos-release-profile Specification

## Purpose

定义 OHOS 发布构建的 profile 组合、评估边界、体积测量脚本与决策归档契约。

## ADDED Requirements

### Requirement: OHOS release profile 定义与采用

根 `Cargo.toml` SHALL 定义 `ohos-release`（`inherits = "release"`、`incremental = false`、
`lto = "thin"`、`codegen-units = 1`、`strip = "symbols"`，不覆盖 `panic`）作为 dx
`--release` 的默认 OHOS profile；SHALL 另定义仅用于评估的 `ohos-release-fat`
（`lto = true`）与 `ohos-release-abort`（`panic = "abort"`），且默认构建 SHALL NOT
启用 `panic = "abort"`。dx 既有的 `profile_args`/`post_process_executable` strip 流程
保持，不修改 `platform.rs` 的 profile 选择。

#### Scenario: 默认 release profile 组合
- **WHEN** 检查根 `Cargo.toml` 的 profile 段
- **THEN** `ohos-release` 存在且含 `inherits = "release"`、`incremental = false`、`lto = "thin"`、`codegen-units = 1`、`strip = "symbols"`，无 `panic` 键

#### Scenario: 评估 profile 不改变默认 panic 策略
- **WHEN** 检查 `ohos-release-fat`、`ohos-release-abort` 与 release 文档
- **THEN** 前者含 `lto = true`、后者含 `panic = "abort"`，两者不作默认；`../notes/release-ohos.md` 记录不采用 abort 的理由（ability bridge 的 `catch_unwind` 隔离）

### Requirement: 体积测量脚本与决策记录

仓库 SHALL 提供 `scripts/ohos/measure-size.ps1`，支持 `debug`/`release`/`fat`/`abort`
变体，测量 HAP 总字节、HAP 内 `libs/<abi>/*.so` 未压缩/压缩字节、最大 cdylib 字节与
构建耗时，写出 `size-summary.json` 与 `size-table.md`；HAP 缺失 SHALL 以非零退出码
失败。测量结果与 profile 组合评估 SHALL 归档至 `../notes/release-ohos.md`，包含 debug
基线（HAP 33.5 MB / cdylib 67.7 MiB）与本机实测对比。

#### Scenario: 体积测量脚本输出与缺失产物失败
- **WHEN** 对有效 HAP 运行或 `-SkipBuild -HapPath` 指向不存在的 HAP
- **THEN** 有效输入产出含 `hapBytes`/`libs`/`cdylibBytes`/`buildMs` 的 summary 与表格；缺失 HAP 时 exit 1 并报告路径

#### Scenario: 组合评估与基线对比入档
- **WHEN** 检查 `../notes/release-ohos.md`
- **THEN** 表格含 debug/release/fat/abort 四行及 HAP/cdylib/构建耗时列，记录参考基线与实测值，并记录 strip 回退判定（若发生）与 abort 不采用结论
