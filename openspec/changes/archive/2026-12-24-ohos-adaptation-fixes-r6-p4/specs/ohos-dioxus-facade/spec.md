# Spec Delta: ohos-dioxus-facade

## ADDED Requirements

### Requirement: launch 优先级文档与实现一致
`packages/dioxus/src/launch.rs` 文档 SHALL 描述 `LaunchBuilder::new()` 的实际优先级
`native > desktop > mobile > web > server > liveview`，MUST NOT 保留旧错误顺序
（`liveview > server > native > desktop > mobile > web`）；`lib.rs` SHALL 文档说明 `dioxus::mobile`
仅在 `mobile` feature 下可用及 OHOS 约定 `--no-default-features --features mobile`。

#### Scenario: 文档顺序源码守卫
- **WHEN** 检查 `launch.rs` 生产段文档
- **THEN** 含 `native > desktop > mobile > web > server > liveview` 且不含 `liveview > server > native`；`ut_launch_fullstack_url_and_docs_source` 通过

#### Scenario: mobile gating 文档
- **WHEN** 检查 `packages/dioxus/src/lib.rs` 生产段
- **THEN** 含 `--no-default-features --features mobile` 与 `mobile` feature 说明

### Requirement: devtools 连接失败可观测
`packages/devtools/src/lib.rs` 的 `connect`、`connect_subsecond`、`connect_at` 函数体 SHALL 在缺
endpoint 或连接失败时记录 `tracing::debug!`（不 panic、不阻塞 OHOS mobile 路径），这三个函数体
MUST NOT 使用 `unwrap()`；`apply_changes` 公共 API 保持 `.unwrap()` 契约并在文档注明 panic 条件；
`HotReloadEvent` 文档 SHALL 说明 debug 构建条件。

#### Scenario: 静默失败改为日志
- **WHEN** 检查 `devtools/src/lib.rs` 生产段并运行 `devtools_apply_patch_result_logged_no_panic`
- **THEN** `connect`/`connect_subsecond`/`connect_at` 函数体各含 `tracing::debug!` 且不含 `.unwrap()`；`apply_changes` 文档含 panic 说明；`HotReloadEvent` 文档含 `debug`；测试通过
