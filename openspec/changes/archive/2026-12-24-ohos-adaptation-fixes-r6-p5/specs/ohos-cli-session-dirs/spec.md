# Spec Delta — ohos-cli-session-dirs

## ADDED Requirements

### Requirement: cli-config OHOS 环境变量文档与测试核实
`packages/cli-config` SHALL 在文档与测试中一致声明 OHOS 会话缓存目录语义：`DIOXUS_SESSION_CACHE_DIR` 在 Android/OHOS 被忽略，`DIOXUS_OHOS_SESSION_CACHE_DIR` 优先于默认回落，宿主侧路径规划不触碰宿主文件系统；核实不改变运行时行为。

#### Scenario: 文档与测试一致
- **WHEN** 检查 `packages/cli-config/src/lib.rs` 文档并运行 `cargo test -p dioxus-cli-config`
- **THEN** 文档包含 `DIOXUS_OHOS_SESSION_CACHE_DIR` 与 Android/OHOS 忽略 `DIOXUS_SESSION_CACHE_DIR` 的说明；`ohos_dirs_return_documented_constants`、`ut_resolve_ohos_session_cache_dir_*`、`ut_ohos_session_cache_dir_host_uses_planned_value`、`ohos_planned_helpers_do_not_touch_host_fs` 全部通过
