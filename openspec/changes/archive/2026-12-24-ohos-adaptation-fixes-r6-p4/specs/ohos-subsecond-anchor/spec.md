# Spec Delta: ohos-subsecond-anchor

## ADDED Requirements

### Requirement: OHOS anchor 回归守卫与 hot-patch 平台限制记录
`subsecond` SHALL 保持 `OHOS_ANCHOR_SYMBOL`/`__dioxus_subsecond_anchor` 与 `runtime_main_address` 的
`not(target_env = "ohos")` 门控；文档 SHALL 记录 `dx serve --hot-patch` triple 门控仅支持
aarch64/x86_64，OHOS 设备 `dlopen` 行为「待真机验证」。

#### Scenario: anchor 源码守卫
- **WHEN** 检查 `packages/subsecond/subsecond/src/lib.rs` 生产段并运行 `cargo test -p subsecond`
- **THEN** 生产段含 `OHOS_ANCHOR_SYMBOL` 与 `__dioxus_subsecond_anchor`；`runtime_main_address` 的 cfg 含 `not(target_env = "ohos")`；守卫测试通过

#### Scenario: 平台限制记录
- **WHEN** 检查 `subsecond` 相关文档注释
- **THEN** 含 `hot-patch`、`aarch64` 与 `待真机验证`（或 `pending device`）说明
