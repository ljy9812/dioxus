# ohos-workspace-docs Specification

## Purpose
定义工作区文档引用与仓外路径依赖说明的可验证约定：悬空 notes 引用须明确说明其位于工作区外，仓外 `deps-tauri3` 路径依赖须文档化且任何入库文档不得包含个人绝对路径。

## Requirements

### Requirement: 悬空 notes 引用明确说明工作区外位置

`packages/cli-config` 中 `ohos_session_cache_dir` 的文档注释 SHALL 在引用 `notes/manual-tests-ohos.md` 时说明该 notes 位于工作区外、不随仓库分发；该注释 MUST NOT 以仓库内路径形式裸引用该文件，且 MUST NOT 包含个人绝对路径。

#### Scenario: notes 引用带工作区外说明

- **WHEN** 检查 `packages/cli-config/src/lib.rs` 中 `ohos_session_cache_dir` 的文档注释
- **THEN** 注释包含 `notes/manual-tests-ohos.md` 且上下文包含字面量 `outside this workspace`；不包含 `D:\`、`C:\Users` 或 `/home/` 等个人绝对路径

### Requirement: 仓外 deps-tauri3 路径依赖文档化

`README.md` SHALL 说明 `dioxus-desktop`、`dioxus-asset-resolver` 等 crate 通过主仓外同级 checkout 的 `deps-tauri3` 路径依赖（`../deps-tauri3/...`），并给出可选覆盖方式（同级目录 checkout 或 Cargo `[patch]`/path override）；文档 MUST NOT 复制个人绝对路径或引用签名私钥材料。

#### Scenario: README 包含仓外依赖与覆盖方式

- **WHEN** 检查 `README.md`
- **THEN** 存在 `deps-tauri3` 说明，包含 `../deps-tauri3` 路径依赖、同级 checkout 与 `[patch]`/path override 覆盖方式；文档不含 `D:\`、`C:\Users` 或 `/home/` 个人绝对路径，不引用 `signing/`

### Requirement: examples/ohos 路径依赖布局说明
`examples/ohos/{hello-ohos,example-ohos-runner,ohos-ffi-demo}/Cargo.toml` SHALL 以注释说明其 `../../../../deps-tauri3/...` 路径依赖要求 `deps-tauri3` 与 `dioxus` 仓库根同级；`examples/ohos/README.md` SHALL 说明该同级布局与可选 `[patch]`/path override 覆盖方式；上述文档 MUST NOT 包含个人绝对路径或引用 `signing/`。

#### Scenario: Cargo.toml 注释说明布局
- **WHEN** 检查三个 `examples/ohos/*/Cargo.toml` 的 OHOS 依赖段
- **THEN** 均含 `deps-tauri3` 同级布局与相对路径层级说明，且无个人绝对路径

#### Scenario: README 说明布局与覆盖
- **WHEN** 检查 `examples/ohos/README.md`
- **THEN** 说明 `../../../../deps-tauri3` 同级布局与 `[patch]`/path override 覆盖方式，且不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`
