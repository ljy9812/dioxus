# ohos-native-hot-reload-gating Specification

## Purpose
约束 `dioxus-native` 的 hot-reload 编译门控在 OpenHarmony 目标上被排除，避免在没有 native 后端且 `target_os = "linux"` 的 OHOS 目标上误启用 devtools 连接。

## Requirements

### Requirement: dioxus-native hot-reload 门控排除 OHOS
`dioxus-native` 中所有启用 hot-reload 的编译门控（事件循环 devtools 连接、`DioxusNativeEvent::DevserverEvent` 变体、匹配分支与兜底分支）SHALL 在 `feature = "hot-reload"`、`debug_assertions`、`not(target_os = "android")`、`not(target_os = "ios")` 基础上包含 `not(target_env = "ohos")`；模块文档 SHALL 说明 native 渲染器没有 OpenHarmony 后端。

#### Scenario: 所有 hot-reload cfg 含 not(target_env = "ohos")
- **WHEN** 检查 `packages/native/src/lib.rs` 与 `packages/native/src/dioxus_application.rs` 中每处包含 `feature = "hot-reload"` 的 `cfg` 属性
- **THEN** 每处均包含 `not(target_env = "ohos")`，`lib.rs` 1 处、`dioxus_application.rs` 3 处，共不少于 4 处

#### Scenario: 目标组合求值排除 OHOS
- **WHEN** 以 `(target_os, target_env, debug_assertions, feature)` 组合求值 hot-reload 门控谓词
- **THEN** `("linux", "ohos", true, true)` 为 false，`("linux", "", true, true)` 为 true，`("android", "", true, true)` 与 `("ios", "", true, true)` 为 false，`("windows", "", true, true)` 为 true，`("windows", "", false, true)` 与 `("windows", "", true, false)` 为 false

#### Scenario: 文档说明无 OHOS 后端
- **WHEN** 检查 `packages/native/src/lib.rs` 的模块文档与 `hot-reload` feature 说明
- **THEN** 包含 `no OpenHarmony backend` 与 `target_env = "ohos"` 说明

#### Scenario: host 构建与测试不受影响
- **WHEN** 执行 `cargo check -p dioxus-native`、`cargo test -p dioxus-native --lib` 与 `cargo clippy -p dioxus-native --all-targets -- -D warnings`
- **THEN** 全部成功，源码守卫与目标组合测试通过（若 host 因上游平台依赖不可构建，记录边界并运行等价源码守卫检查）

### Requirement: OHOS hot-reload cfg 守卫回归
`packages/native` 的 hot-reload 编译门控 SHALL 保持 `not(target_env = "ohos")`；`Cargo.toml` SHALL
以注释说明默认 hot-reload feature 在 OHOS 上不生效且无 native 后端；已有源码守卫与组合表测试 SHALL
保留并运行通过。

#### Scenario: 源码守卫保持
- **WHEN** 检查 `packages/native/src/lib.rs` 与 `dioxus_application.rs` 生产段并运行 `cargo test -p dioxus-native`
- **THEN** 4 处 hot-reload cfg 均含 `not(target_env = "ohos")`；`hot_reload_cfg_excludes_ohos_target_env` 与谓词矩阵测试通过

#### Scenario: Cargo 注释说明
- **WHEN** 检查 `packages/native/Cargo.toml`
- **THEN** 注释含 `OHOS` 与 `hot-reload`/`hot_reload` 说明（默认 hot-reload feature 在 OHOS 不生效，无 native 后端）
