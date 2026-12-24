# Spec Delta: ohos-native-hot-reload-gating

## ADDED Requirements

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
