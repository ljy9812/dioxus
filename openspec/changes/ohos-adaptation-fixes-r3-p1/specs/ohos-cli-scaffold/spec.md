# Spec Delta

## ADDED Requirements

### Requirement: OHOS scaffold inner attribute 位于 crate 根
生成的 `src/lib.rs` SHALL 将 `#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 置于文件首行（可选 UTF-8 BOM 之后）且仅出现一次，不得出现在 managed block 或用户 item 之后；新建、追加到已有 `lib.rs`、更新旧 managed block 与重写 legacy 模板时均 SHALL 满足该位置约束，前导空白或注释 SHALL 被移到属性之后保留；当 `src/main.rs` 不存在公开 `App` 入口而写入 compile_error 模板时 SHALL NOT 写入该 inner attribute；对已满足约束的文件重复执行 scaffold SHALL 保持字节不变。

#### Scenario: Created 模板首行含 inner attribute 且仅一次
- **WHEN** 空项目的 `src/main.rs` 定义 `pub fn App() {}` 并执行 OHOS scaffold 创建 `src/lib.rs`
- **THEN** `src/lib.rs` 以 `#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 加换行开头，该属性出现次数为 1，且 `#[path = "main.rs"]` 的位置在该属性之后

#### Scenario: Appended 与旧 managed block 升级后 inner attribute 位于顶部且幂等
- **WHEN** 已有 `src/lib.rs` 含用户代码 `pub fn helper() {}` 且无 managed block，或含前导空行/注释 `// 你好` 与用户函数，或含旧版 managed block（block 体内带 inner attribute）
- **THEN** 执行 scaffold 后文件首行为 inner attribute、出现次数为 1、用户代码/注释与 managed block 保留、managed block 内不含 `#![`；再次执行 scaffold 文件字节不变

#### Scenario: 无 App 的 compile_error 模板不写 inner attribute
- **WHEN** `src/main.rs` 不存在公开 `App` 入口并执行 OHOS scaffold
- **THEN** `src/lib.rs` 包含 `compile_error!` 且不包含 `#![cfg_attr(not(target_env = "ohos")`

### Requirement: `--dioxus-path` 依赖改写清除冲突源键
使用 `--dioxus-path` 时，对 `Cargo.toml` 中 `dependencies.dioxus` 的改写 SHALL 移除所有依赖源键（`version`、`workspace`、`git`、`branch`、`tag`、`rev`、`registry`、`registry-index`、`path`）后再写入指向本地路径的 `path`，使 `workspace = true` 与 `path` 不得同时存在；SHALL 保留 `features`、`default-features`、`package`、`optional` 及其它非源键；字符串形式的依赖 SHALL 转换为仅含 `path` 的 inline table；其它依赖的键（含 `workspace = true`）SHALL 保持不变。

#### Scenario: workspace 与表形式依赖改写后仅保留 path 及兼容键
- **WHEN** `Cargo.toml` 中 `dioxus` 的 inline 或 `[dependencies.dioxus]` 表形式分别包含 `version`、`workspace`、`git`、`branch`、`tag`、`rev`、`registry`、`registry-index`、`path` 九个源键（逐值覆盖）及 `features = ["router"]`、`default-features = false`、`package = "dioxus"`、`optional = true`、`custom-key = "x"`，并使用 `--dioxus-path` 执行 scaffold
- **THEN** 解析后的 `dependencies.dioxus` 键集合仅包含 `path`、`features`、`default-features`、`package`、`optional`、`custom-key`，九个源键逐一不出现，`path` 指向传入路径，`features` 为 `["router"]`

#### Scenario: 字符串依赖转换为仅 path 的 inline table
- **WHEN** `Cargo.toml` 中 `dioxus = "0.7.0"` 并使用 `--dioxus-path` 执行 scaffold
- **THEN** `dependencies.dioxus` 成为仅含 `path` 键的表，`path` 指向传入路径且使用 `/` 分隔，不包含 `version`

#### Scenario: 其它依赖的 workspace 键不受影响
- **WHEN** `Cargo.toml` 同时含 `dioxus = { workspace = true }` 与 `serde = { workspace = true }` 并使用 `--dioxus-path` 执行 scaffold
- **THEN** `serde` 仍为 `{ workspace = true }` 且未添加 `path`

### Requirement: `App` 入口基于语法解析识别与补齐可见性
脚手架 SHALL 通过语法解析（而非文本正则）在 `src/main.rs` 的顶层函数中查找名为 `App` 的入口：已具备 crate 根可见性（`pub`、`pub(crate)`、`pub(super)`）时 SHALL 不改写文件；私有、`pub(self)` 或限定到其它模块的可见性 SHALL 被替换为 `pub`，同时保留属性、`async`、`unsafe`、签名与函数体；嵌套模块中的 `App` SHALL NOT 被视为入口；文件无法解析或不存在顶层 `App` 时 SHALL 记录警告、保持文件字节不变并返回未找到；对已补齐的文件再次执行 SHALL 幂等。

#### Scenario: 属性、async 与私有 App 被补齐为 pub 且其余语法保留
- **WHEN** `src/main.rs` 含 `#[component] async fn App() -> Element { ... }`、或 `unsafe fn App()`、或带非 ASCII 前缀注释 `// 你好` 的 `async fn App()`
- **THEN** 对应函数变为 `pub async fn App()` 或 `pub unsafe fn App()`，属性行、注释、返回类型与函数体保持不变，`update_ohos_main_rs` 返回 `true`

#### Scenario: 已具备 crate 根可见性的 App 不改写而受限可见性被替换为 pub
- **WHEN** `src/main.rs` 含 `pub(crate) fn App()` 或 `pub(super) fn App()`；或含 `pub(self) fn App()`、`pub(in crate::views) fn App()`
- **THEN** 前两者文件字节不变并返回 `true`；后两者变为 `pub fn App()` 且不残留原限定可见性

#### Scenario: 嵌套、缺失或不可解析的 App 不改写并返回未找到
- **WHEN** `src/main.rs` 仅有 `mod inner { fn App() {} }`、或没有 `App` 函数、或存在语法错误
- **THEN** `update_ohos_main_rs` 返回 `false`，`src/main.rs` 字节不变，后续 `src/lib.rs` 使用 compile_error 模板

#### Scenario: App 可见性补齐幂等
- **WHEN** 对已由脚手架补齐为 `pub fn App()` 的 `src/main.rs` 再次执行 `ensure_public_app` 或 `update_ohos_main_rs`
- **THEN** 文件字节不变，返回 `true`

### Requirement: `is_ohos_project` 解析 `Dioxus.toml` 顶层 `ohos` 表
OHOS 工程检测 SHALL 在 `Dioxus.toml` 存在且可解析为 TOML 时，仅当顶层存在 `ohos` 键（表、inline table 或其它值）才判定为 OHOS 工程；注释或字符串字面量中的 `[ohos]` SHALL NOT 构成标记；无法解析的 `Dioxus.toml` SHALL 视为无标记；`Cargo.toml`、`src/lib.rs`、`build.rs` 的既有标记检测保持不变。

#### Scenario: 注释与字符串中的 [ohos] 不误判
- **WHEN** 项目仅有 `Dioxus.toml` 内容 `# [ohos]` 加 `title = "[ohos]"`，或 `[application]` 表内 `title = "[ohos]"`
- **THEN** `is_ohos_project` 返回 `false`

#### Scenario: 合法表与 inline 表判定为 OHOS 而非法 TOML 判定为非 OHOS
- **WHEN** `Dioxus.toml` 内容为 `[ohos]`、或 `ohos = { permissions = [] }`、或非法 TOML `[ohos`
- **THEN** 前两者 `is_ohos_project` 返回 `true`，非法 TOML 返回 `false`
