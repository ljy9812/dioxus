# ohos-multi-arch Specification

## Purpose

定义 OHOS 多架构（armv7/x86_64，可选 aarch64）build-only 构建、前置检查、unsigned
产物与 ELF/ABI 校验，以及真机覆盖边界。

## ADDED Requirements

### Requirement: 多架构构建脚本与前置检查

仓库 SHALL 提供 `scripts/ohos/build-multiarch.ps1`，默认架构为
`armv7-unknown-linux-ohos` 与 `x86_64-unknown-linux-ohos`（`-Architectures` 可含
`aarch64-unknown-linux-ohos`），支持 `-Release`、`-OutDir`、`-Package`、`-DxPath`、
`-SkipBuild`/`-HapPath`。脚本 SHALL 在构建前检查每个 triple 的 rustup target、SDK
sysroot 目标目录（`arm-linux-ohos`/`x86_64-linux-ohos`/`aarch64-linux-ohos`）与
linker/编译器文件，缺失时列出缺项并 exit 1，不跳过。每个架构产物 SHALL 输出到
`OutDir/<triple>/` 并写入 `summary.json`（含 triple、abi、HAP 路径/字节、unsigned、
elfMachine、soName、buildMs、ok）。

#### Scenario: 默认架构与产物目录
- **WHEN** 未传 `-Architectures` 运行脚本
- **THEN** 仅处理 `armv7-unknown-linux-ohos` 与 `x86_64-unknown-linux-ohos`；每架构写入 `OutDir/<triple>/`，`summary.json` 含约定字段与 abi 映射（armeabi-v7a/x86_64）

#### Scenario: 前置缺失快速失败
- **WHEN** rustup target、SDK sysroot 目标目录或 linker 缺失
- **THEN** `Test-MultiarchPrereqs` 列出所有缺项并以 exit 1 失败，不启动任何 `dx build`

#### Scenario: ELF 与 ABI 校验失败语义
- **WHEN** 校验 HAP 内 `libs/<abi>/*.so` 的 ELF `e_machine`
- **THEN** armv7=40、aarch64=183、x86_64=62；ABI 目录缺失、机器类型不匹配或缺少 `.so` 条目时 exit 1 并报告期望/实际值

### Requirement: 无签名构建与真机边界

多架构脚本 SHALL 在无签名材料时完成 unsigned HAP 构建/校验，SHALL NOT 读取或写入
`signing/`；`../notes/release-ohos.md` SHALL 记录 armv7/x86_64 仅 build-only、真机/
模拟器仅 arm64 的豁免。

#### Scenario: 无签名构建不读取签名材料
- **WHEN** 在无 `signing/` 的 CI 或本地运行多架构脚本
- **THEN** 构建/校验通过并产出 unsigned HAP 与 summary；存在 `signing/` 时构建前后其文件与 mtime 不变

#### Scenario: arm64 真机豁免文档
- **WHEN** 检查 `../notes/release-ohos.md`
- **THEN** 明确 armv7/x86_64 仅做 build-only 无真机/模拟器验证，设备仅 arm64
