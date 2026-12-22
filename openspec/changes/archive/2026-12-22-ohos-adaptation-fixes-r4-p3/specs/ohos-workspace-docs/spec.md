# Spec Delta: ohos-workspace-docs

## ADDED Requirements

### Requirement: examples/ohos 路径依赖布局说明
`examples/ohos/{hello-ohos,example-ohos-runner,ohos-ffi-demo}/Cargo.toml` SHALL 以注释说明其 `../../../../deps-tauri3/...` 路径依赖要求 `deps-tauri3` 与 `dioxus` 仓库根同级；`examples/ohos/README.md` SHALL 说明该同级布局与可选 `[patch]`/path override 覆盖方式；上述文档 MUST NOT 包含个人绝对路径或引用 `signing/`。

#### Scenario: Cargo.toml 注释说明布局
- **WHEN** 检查三个 `examples/ohos/*/Cargo.toml` 的 OHOS 依赖段
- **THEN** 均含 `deps-tauri3` 同级布局与相对路径层级说明，且无个人绝对路径

#### Scenario: README 说明布局与覆盖
- **WHEN** 检查 `examples/ohos/README.md`
- **THEN** 说明 `../../../../deps-tauri3` 同级布局与 `[patch]`/path override 覆盖方式，且不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`
