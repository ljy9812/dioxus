# ohos-asset-paths Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 资源路径拒绝父目录穿越
OHOS 资源路径规范化 SHALL 在 percent-decode 与反斜杠规范化后拒绝任何 `..` 路径组件，返回 `None`；调用方 SHALL 不将其拼接为 rawfile 路径。

#### Scenario: 含 `..` 的路径被拒绝
- **WHEN** 规范化 `"../secret"`、`"/assets/../secret"`、`"a/../b"`、`"..\\secret"`、`"%2e%2e/secret"`、`"/assets/%2E%2E/x"`、`"assets/../"`
- **THEN** 均返回 `None`
- **AND** `"a/b.txt"` 与 `"/assets/a/b.txt"` 返回 `Some("a/b.txt")`

### Requirement: asset-resolver 依赖门控
`dioxus-asset-resolver` 的 OHOS `plugin-resource` 依赖 SHALL 为 optional，仅在 `native` feature（及 OHOS 目标）下启用，默认构建不引入该路径依赖。

#### Scenario: 依赖门控
- **WHEN** 检查 `packages/asset-resolver/Cargo.toml`
- **THEN** `openharmony-ability-plugin-resource` 声明为 `optional = true` 且被 `native` feature 启用
- **AND** `cargo test -p dioxus-asset-resolver --features native` 通过

### Requirement: OHOS 缓存路径探测与可配置
`cli-config` SHALL 提供环境变量覆盖与可写性探测：`DIOXUS_OHOS_SESSION_CACHE_DIR` 非空时优先使用；否则探测 `/data/local/tmp/dx/` 可写，可写则使用该默认值，不可写回退到 `/data/storage/el2/base/files/dx/`；`DIOXUS_OHOS_ASSET_OVERRIDE_DIR` 非空时覆盖资源覆盖目录。

#### Scenario: 会话缓存目录解析
- **WHEN** `resolve_ohos_session_cache_dir(Some("/tmp/custom"), |_| false)`
- **THEN** 返回 `/tmp/custom`
- **AND** `resolve_ohos_session_cache_dir(None, |_| true)` 返回 `/data/local/tmp/dx/`
- **AND** `resolve_ohos_session_cache_dir(None, |_| false)` 返回 `/data/storage/el2/base/files/dx/`
- **AND** 空白环境变量值被忽略

#### Scenario: 资源覆盖目录与探测
- **WHEN** `resolve_ohos_asset_override_dir(Some("/tmp/assets"))`
- **THEN** 返回 `/tmp/assets`；`None` 返回 `/data/storage/el2/base/files/dx/`
- **AND** `probe_writable_dir` 对可创建并可写探针文件的临时目录返回 `true`
