# ohos-cli-tooling Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: Linux deveco_home 候选路径
DevEco Studio 目录探测 SHALL 依次尝试：`DEVECO_HOME`、`DEVECO_STUDIO_HOME`、`%LOCALAPPDATA%/Programs/DevEco Studio`（仅当 `LOCALAPPDATA` 存在）、`/Applications/DevEco-Studio.app/Contents`、`$HOME/deveco-studio`、`/opt/deveco-studio`、`/usr/local/deveco-studio`；环境变量候选直接采用，路径候选 MUST 存在才采用；`$HOME` 取 `HOME` 或 `USERPROFILE`。

#### Scenario: Linux deveco_home 候选
- **WHEN** 未设置 DevEco 环境变量且仅 `/opt/deveco-studio`、仅 `$HOME/deveco-studio` 或仅 `/usr/local/deveco-studio` 存在；或设置了 `DEVECO_HOME`
- **THEN** 返回对应存在的候选；设置 `DEVECO_HOME` 时优先返回该值

### Requirement: dx doctor OHOS 检查段
`dx doctor` SHALL 输出 `OHOS` 段，列出 SDK native root、hdc、ohpm、hvigorw 的状态（路径或 `not found` 提示），并在 Toolchains 段输出 `aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`、`i686-unknown-linux-ohos` 四个 target 的安装标记。无 OHOS SDK 时 MUST 显示 `not found` 提示且 `dx doctor` 仍成功退出。

#### Scenario: doctor OHOS 段
- **WHEN** `OhosTools` 不存在，或伪造 rustlib 仅安装 `aarch64-unknown-linux-ohos`
- **THEN** 无 tools 时四项工具状态均为 `not found` 且四个 target 均为未安装；伪造 rustlib 时仅 aarch64 为已安装且 target 顺序固定；报告含 `OHOS`、`sdk native`、`hdc`、`ohpm`、`hvigorw` 与四个 target 名

### Requirement: hdc list targets 解析
`first_device_serial` SHALL 检查 `hdc list targets` 退出码，非成功时记录警告并返回 `None`；成功时跳过空行、`[empty]`（忽略大小写）与含空白字符的行，返回首个合法序列号。

#### Scenario: first_device_serial 解析
- **WHEN** 输出为 `"[empty]\n"`、`"ERR: something\n"`、`"SERIAL1\nSERIAL2\n"`、`"[empty]\nSERIAL1\n"`，或命令退出非 0
- **THEN** 依次返回 `None`、`None`、`Some("SERIAL1")`、`Some("SERIAL1")`、`None`
