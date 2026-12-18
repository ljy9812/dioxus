# ohos-release-hooks Specification

## Purpose

定义 release 构建移除 autotest 测试钩子、钩子门控收窄与静态/产物扫描脚本的失败语义。

## ADDED Requirements

### Requirement: release 构建不含测试钩子

`packages/desktop/src/menu_model.rs::simulate_click_error` SHALL 门控为
`cfg(any(all(feature = "autotest", target_env = "ohos"), test))`；其余
`simulate_*`/`query_*` 钩子 SHALL 保持 `all(feature = "autotest", target_env = "ohos")`；
runner 的 `autotest` feature SHALL 仍控制自启动与钩子调用。未启用 `autotest` feature
的 OHOS 依赖解析 SHALL NOT 出现 `dioxus feature "autotest"` 或
`dioxus-desktop feature "autotest"`。

#### Scenario: 钩子门控收窄
- **WHEN** 检查 `menu_model.rs` 与 `cargo test -p dioxus-desktop --lib`
- **THEN** `simulate_click_error` 仅在 autotest+OHOS（或测试）编译；其他 `simulate_*`/`query_*` 公开函数无缺失 autotest 门控者；desktop lib 测试通过

#### Scenario: 无 autotest 特性解析
- **WHEN** 运行 `scan-release-hooks.ps1 -StaticOnly`
- **THEN** 以 `--features mobile`（不带 autotest）解析的 tree 无 autotest feature 行，featuresClean=true；合成含 autotest 行的输入判定失败

### Requirement: 钩子泄漏扫描脚本

仓库 SHALL 提供 `scripts/ohos/scan-release-hooks.ps1`，支持 `-StaticOnly`、`-Hap`、
`-Binary`、`-Target`、`-Package`、`-OutDir`、`-SelfTest`。禁止 token 集合固定为
`simulate_menu_click`、`query_menu_items`、`query_statusbar_items`、
`simulate_click_error`、`DIOXUS_AUTOTEST`；禁止库条目/字符串为 `libssl.so`、
`libcrypto.so`。静态模式 SHALL 校验依赖树无 autotest；产物模式 SHALL 解压 HAP 内
`libs/<abi>/*.so` 与 `-Binary` 并扫描 token/库条目/字符串，命中或缺少 `libs/*` SHALL
exit 1 并写 `hook-scan-summary.json`。验证证据 SHALL 入档 `../notes/release-ohos.md`。

#### Scenario: 静态扫描通过/失败语义
- **WHEN** 运行 `-StaticOnly`
- **THEN** 当前依赖树通过 exit 0、summary `featuresClean=true`；tree 含 `dioxus-desktop feature "autotest"` 或 cargo tree 命令失败时 exit 1，不跳过

#### Scenario: 产物扫描通过/失败语义
- **WHEN** 扫描 release HAP/`.so`
- **THEN** 含任一禁止 token 或 `libssl.so`/`libcrypto.so` 条目/字符串时报告位置并 exit 1；无命中且存在 `libs/*/*.so` 时通过；HAP 无 `libs/*` 条目视为失败

#### Scenario: 验证证据入档
- **WHEN** 检查 `../notes/release-ohos.md`
- **THEN** 记录静态扫描与 release HAP 产物扫描的命令、token 集合、命中数 0 与 HAP 路径
