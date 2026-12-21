# Spec Delta

## ADDED Requirements

### Requirement: build-multiarch.ps1 环境变量归一化与 clang target 一致
多架构构建脚本 SHALL 将 `--target=` 设为对应 triple 的 sysroot 目标目录名：aarch64 为 `aarch64-linux-ohos`，armv7 为 `arm-linux-ohos`，x86_64 为 `x86_64-linux-ohos`，不得为 armv7 输出 `armv7-linux-ohos`；`CFLAGS_<triple>` 与 `CXXFLAGS_<triple>` SHALL 包含 `--target=<sysroot 目标>`、`--sysroot=<native>/sysroot` 与 `-D__MUSL__`；SelfTest SHALL 覆盖四环境变量归一化与优先级、三架构 flags 与 HAP 探测场景并以退出码 0 结束。

#### Scenario: armv7 clang target 使用 arm-linux-ohos
- **WHEN** 以 armv7 与其它支持架构调用架构编译环境设置
- **THEN** `CFLAGS_armv7_unknown_linux_ohos` 与 `CXXFLAGS_armv7_unknown_linux_ohos` 含 `--target=arm-linux-ohos` 且不含 `armv7-linux-ohos`；aarch64 含 `--target=aarch64-linux-ohos`；x86_64 含 `--target=x86_64-linux-ohos`；均含 `-D__MUSL__`

#### Scenario: SelfTest 覆盖环境归一化与三架构 flags 并通过
- **WHEN** 以 `-SelfTest` 运行 `scripts/ohos/build-multiarch.ps1`
- **THEN** 进程退出码为 0，SelfTest 覆盖环境变量归一化（含 `OHOS_SDK_NATIVE`/`OHOS_NDK_HOME`/`OHOS_SDK_HOME`/`DEVECO_SDK_HOME` 与优先级）、三架构 flags 与 HAP 探测断言

### Requirement: Find-MultiarchHap 按输出树探测
HAP 查找 SHALL 支持 `-Root` 参数（默认仓库根）；SHALL 在 `target/dx/<包名将 '-' 替换为 '_'>/<profile>` 下递归查找 `entry-default-*.hap`，若存在未签名文件则仅在未签名集合中取最新修改时间，否则在签名集合中取最新；未找到时 SHALL 在 `target/dx/<sanitized>` 下递归按同一规则取最新；找不到时 SHALL 返回空值；不得硬编码 `entry/build/default/outputs/default` 作为唯一路径。

#### Scenario: 标准与替代输出布局均可找到 HAP
- **WHEN** 临时根目录下存在 `target/dx/pkg/release/ohos/entry/build/default/outputs/default/entry-default-unsigned.hap`，或替代布局 `target/dx/pkg/release/ohos/entry/build/default/outputs/entry/entry-default-signed.hap`
- **THEN** 查找分别返回对应 HAP 路径

#### Scenario: 按 profile 与最新时间选择 HAP
- **WHEN** debug 与 release 输出均存在；或同一 profile 下存在两个修改时间不同的未签名 HAP；或存在较旧的未签名 HAP 与较新的签名 HAP；或仅存在两个修改时间不同的签名 HAP
- **THEN** 启用 Release 时返回 release 路径、否则返回 debug 路径；两个未签名取较新者；未签名与签名并存时返回未签名者；仅签名时取较新者

#### Scenario: 无 HAP 时返回 null
- **WHEN** `target/dx` 下不存在任何 HAP
- **THEN** 查找返回空值

#### Scenario: SelfTest 覆盖 HAP 探测场景
- **WHEN** 以 `-SelfTest` 运行 `scripts/ohos/build-multiarch.ps1`
- **THEN** SelfTest 包含并覆盖上述标准/替代布局、profile/未签名优先/最新选择与空结果断言，退出码为 0

### Requirement: gen-cargo-config.ps1 生成 OHOS Cargo 配置
仓库 SHALL 提供 `scripts/ohos/gen-cargo-config.ps1`，接受可选 `-NativeRoot`、`-OutFile`（默认仓库根 `.cargo/config.toml`）与 `-SelfTest`；脚本 SHALL 生成 aarch64、armv7、x86_64 三个 `[target.<triple>]` 段，每段包含 `linker`（Windows 为 `<native>/llvm/bin/clang.exe`；Unix 为 `<native>/llvm/bin/<triple>-clang`）与含 `--target=<sysroot 目标>`、`--sysroot=<native>/sysroot`、`-L native=<native>/sysroot/usr/lib/<sysroot 目标>` 的 `rustflags`，路径使用 `/`，armv7 目标为 `arm-linux-ohos`。

#### Scenario: 生成三段目标配置且 armv7 目标正确
- **WHEN** 以有效 `-NativeRoot` 运行生成器写入临时 `-OutFile`
- **THEN** 输出包含 `[target.aarch64-unknown-linux-ohos]`、`[target.armv7-unknown-linux-ohos]`、`[target.x86_64-unknown-linux-ohos]` 三段；每段含 `--target=` 与 `usr/lib/<sysroot 目标>`；armv7 段含 `--target=arm-linux-ohos` 且全文不含 `armv7-linux-ohos`；Windows linker 指向 `<native>/llvm/bin/clang.exe` 且路径使用 `/`

### Requirement: gen-cargo-config.ps1 缺省 native root 与失败
未提供 `-NativeRoot` 时，生成器 SHALL 按四环境变量归一化后 autodetect native root；无有效 native root 时 SHALL 非零退出且不创建/不修改 OutFile；写入前 SHALL 确保父目录存在。

#### Scenario: 缺省 native root 归一化与无根失败
- **WHEN** 未传 `-NativeRoot`，`OHOS_NDK_HOME` 为 `<tmp>/sdk/native` 或 `OHOS_SDK_HOME` 为 `<tmp>/sdk`；或四个环境变量与 autodetect 均无效
- **THEN** 前两者解析 native root 为 `<tmp>/sdk/native` 并成功生成；后者非零退出且不创建/不修改 OutFile

### Requirement: gen-cargo-config.ps1 SelfTest 与本地配置不入库
生成器 SelfTest SHALL 验证生成内容、环境变量归一化、无根失败与仓库 `.gitignore` 忽略 `/.cargo/config.toml`；生成的本地 `.cargo/config.toml` SHALL NOT 入库，SelfTest 生成的配置内容 SHALL 仅引用传入的 native root 且不含仓库工作区绝对路径。

#### Scenario: SelfTest 与 gitignore 检查
- **WHEN** 以 `-SelfTest` 运行生成器
- **THEN** 退出码为 0，断言仓库根 `.gitignore` 含 `/.cargo/config.toml`，生成内容中所有 linker/rustflags 路径以传入 native root 开头且不含仓库根路径（如 `D:/xuqiu`）
