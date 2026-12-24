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
`dx doctor` SHALL 输出 `OHOS` 段，列出 SDK native root、hdc、ohpm、hvigorw、cc、cxx、linker、ar、ranlib、sysroot、lldb-server 与 hdc 设备（路径、值或 `not found` 提示）；`ohpm`/`hvigorw` MUST 采用与构建一致的 PATH 回退解析；`hdc` 解析失败时 MUST 保留失败原因（`not found (<reason>)`）。缺少工具或 SDK 组件时 SHALL 输出可操作的修复提示（`hint:` 行）。Toolchains 段 SHALL 输出 `aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`、`i686-unknown-linux-ohos` 四个 target 的安装标记。无 OHOS SDK 时 MUST 显示 `not found` 提示且 `dx doctor` 仍成功退出。

#### Scenario: doctor OHOS 段
- **WHEN** `OhosTools` 不存在，或伪造 rustlib 仅安装 `aarch64-unknown-linux-ohos`
- **THEN** 无 tools 时工具状态均为 `not found` 且四个 target 均为未安装；伪造 rustlib 时仅 aarch64 为已安装且 target 顺序固定；报告含 `OHOS`、`sdk native`、`hdc`、`ohpm`、`hvigorw`、`cc`、`cxx`、`linker`、`ar`、`ranlib`、`sysroot`、`lldb-server`、`devices` 与四个 target 名

#### Scenario: ohpm/hvigorw PATH 回退与 hdc 错误原因
- **WHEN** DevEco 目录下不存在 `ohpm`/`hvigorw` 但 PATH 中存在；或 hdc 解析返回错误 `"hdc not found"`
- **THEN** doctor 显示 PATH 中的路径；hdc 行显示 `not found (hdc not found)` 而不丢失原因

#### Scenario: 缺失项给出修复提示
- **WHEN** 缺少 native root、`cc`、`ohpm` 或任一 OHOS Rust target
- **THEN** 报告 `hint:` 行包含设置 `DEVECO_HOME`/`OHOS_SDK_NATIVE`、DevEco 工具或 PATH、`rustup target add <missing targets>` 对应提示；全部齐全时无 `hint:` 行

### Requirement: hdc list targets 解析
`first_device_serial` SHALL 检查 `hdc list targets` 退出码，非成功时记录警告并返回 `None`；成功时跳过空行、`[empty]`（忽略大小写）与含空白字符的行，返回首个合法序列号。

#### Scenario: first_device_serial 解析
- **WHEN** 输出为 `"[empty]\n"`、`"ERR: something\n"`、`"SERIAL1\nSERIAL2\n"`、`"[empty]\nSERIAL1\n"`，或命令退出非 0
- **THEN** 依次返回 `None`、`None`、`Some("SERIAL1")`、`Some("SERIAL1")`、`None`

### Requirement: doctor Setup 含 OHOS 提示
`dx doctor` 输出的环境 Setup 指引 SHALL 包含一行 OHOS 提示，说明安装 DevEco Studio（SDK 自动探测，或设置 `DEVECO_HOME`/`OHOS_SDK_NATIVE`）、通过 `DIOXUS_OHOS_ABILITY_SRC` 提供 companion 依赖，并提示运行 `dx doctor` 验证。

#### Scenario: Setup 输出包含 OHOS 行
- **WHEN** 运行 `dx doctor` 并检查 Setup 段
- **THEN** 输出含 `OHOS:` 开头的行，包含 `DevEco Studio`、`DEVECO_HOME`、`OHOS_SDK_NATIVE`、`DIOXUS_OHOS_ABILITY_SRC`；既有 Web/iOS/Android/macOS/Windows/Linux/nix 行保持不变

### Requirement: OHOS 测试 harness skip 条件完整
OHOS 测试 harness 的 skip 判定 SHALL 依次校验：OHOS SDK native root 可解析、`llvm/bin` 目录存在、`sysroot` 目录存在、`hvigorw` 可解析（DevEco tools 或 PATH）、`ohpm` 可解析（DevEco tools 或 PATH）、`hdc` 可解析（SDK `toolchains` 或 PATH）、宿主架构可映射 OHOS target 且该 target 的 Rust 标准库目录 `rustlib/<target>` 存在。任一缺失时 SHALL 返回包含缺失项名称的原因字符串；全部满足时 SHALL 返回 `None`；工具经 PATH 命中时 MUST NOT 被跳过。

#### Scenario: 各项缺失返回独立原因
- **WHEN** 分别构造 native root 缺失、`llvm/bin` 缺失、`sysroot` 缺失、`hvigorw` 缺失、`ohpm` 缺失、`hdc` 缺失、OHOS Rust target 缺失、宿主架构不支持
- **THEN** skip 原因分别包含 `OHOS SDK native root`、`llvm/bin`、`sysroot`、`hvigorw`、`ohpm`、`hdc`、`OHOS Rust target`、`unsupported host architecture`

#### Scenario: 工具链完整不跳过
- **WHEN** 上述全部条件满足（包括 DevEco 目录缺失但 PATH 提供工具的情形）
- **THEN** skip 判定返回 `None`，harness 执行

### Requirement: 设备 ABI 探测失败告警
OHOS 设备 ABI 探测在无设备、指定/首个设备执行 `hdc` 失败或输出无法解析时 SHALL 记录 `tracing` 警告并说明将回退宿主架构；探测成功时 MUST NOT 告警。构建请求在显式指定 `--target` 时 SHALL NOT 执行设备探测。

#### Scenario: 无设备或探测失败告警
- **WHEN** 无设备可用、`hdc` 执行返回错误或输出不含可识别 ABI
- **THEN** 记录一条含 `falling back to host architecture` 的警告并返回 `None`（回退宿主架构）；成功解析 ABI 时不产生警告

### Requirement: Unix OHOS 工具包装器命名约定
Unix 宿主上的 OHOS C/C++ 编译器与链接器路径 SHALL 使用完整 Rust target triple 命名的包装器（`<full-triple>-clang`、`<full-triple>-clang++`，链接器同 cc）；Windows 宿主 SHALL 使用 SDK 的 `clang.exe`/`clang++.exe` 并通过 `.cmd` shim 传递 `--target=<sysroot_target>` 与 `--sysroot=<sysroot>`。相关工具解析函数文档 SHALL 说明该约定。

#### Scenario: Unix 使用完整 triple 包装器
- **WHEN** 在 Unix 宿主为 `aarch64`/`armv7`/`x86_64`/`i686` 架构解析 cc/cxx/linker
- **THEN** 返回路径文件名分别为 `<triple>-clang` 与 `<triple>-clang++`（如 `aarch64-unknown-linux-ohos-clang`、`aarch64-unknown-linux-ohos-clang++`）

#### Scenario: Windows 使用 clang.exe 与 shim
- **WHEN** 在 Windows 宿主解析 cc/cxx/linker
- **THEN** 使用 `clang.exe`/`clang++.exe` 与包含 `--target=` 和 `--sysroot=` 的 `.cmd` shim
