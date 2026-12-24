# ohos-cli-scaffold Specification

## Purpose
定义 `dx init` 生成 OpenHarmony 可构建工程的外部行为：脚手架文件与依赖、目标路径冲突策略、
本地 fork 依赖接线（`--dioxus-path`）以及生成工程可直接 `dx build --platform ohos` 的冒烟契约。

## Requirements

### Requirement: `dx init` OHOS 脚手架生成
OHOS scaffold SHALL 仅对已启用 OHOS 的目标（显式 `--ohos` 选项，或已识别为 OHOS 项目）执行（门控规则见「OHOS scaffold 执行门控」）：
- 补齐 `Cargo.toml` 的 `mobile = ["dioxus/mobile"]` feature、OHOS target 依赖（`openharmony-ability`、`openharmony-ability-derive`、`napi-ohos`、`napi-derive-ohos`、`log`，其中 napi 精确版本 `=1.2.0`）与 `[build-dependencies].napi-build-ohos`，并确保 `[lib].crate-type` 合并包含 `cdylib`。
- 把 `src/main.rs` 的 `fn App` 导出为 `pub fn App`；模板缺少可导出 `App` 时在 `src/lib.rs` 写入针对 `target_env = "ohos"` 的 `compile_error!` 并记录跳过自动 App 导出的警告。
- 生成/追加 `src/lib.rs` 入口（含 `#[path = "main.rs"]` 与 `#[ability]` / `with_openharmony_app` 启动代码），生成/追加 `build.rs` 的 OHOS 条件 `napi_build_ohos::setup()` 调用，追加 `README.md` 的 `dx serve --ohos` 小节；已有用户 `src/lib.rs`/`build.rs` 按「已有用户 `src/lib.rs` 与 `build.rs` 不被覆盖」保留/追加。适配 SHALL 幂等。

#### Scenario: `dx init` 生成完整 OHOS scaffold
- **WHEN** 在不存在或空的目标目录中以包含 `fn App() -> Element` 的模板执行 `dx init --ohos`
- **THEN** 生成的 `Cargo.toml` 含 `crate-type` 包含 `cdylib`、`mobile = ["dioxus/mobile"]`、OHOS target 依赖（`openharmony-ability`、`openharmony-ability-derive`、`napi-ohos`、`napi-derive-ohos`、`log`）与 `[build-dependencies].napi-build-ohos`；`src/main.rs` 含 `pub fn App(`；`src/lib.rs` 含 `#[path = "main.rs"]` 与 `with_openharmony_app`；`build.rs` 含 `napi_build_ohos::setup()`；`README.md` 含 `dx serve --ohos`

#### Scenario: 模板缺少 App 时生成明确错误入口
- **WHEN** 以 `dx init --ohos` 使用 `src/main.rs` 没有 `fn App` 定义的模板
- **THEN** `src/lib.rs` 写入针对 `target_env = "ohos"` 的 `compile_error!`，命令日志给出跳过自动 App 导出的警告

#### Scenario: OHOS 适配幂等
- **WHEN** 对同一已适配工程再次应用 OHOS scaffold 适配
- **THEN** `src/main.rs`、`src/lib.rs`、`build.rs`、`Cargo.toml` 与本阶段生成内容一致，`README.md` 中 `dx serve --ohos` 小节只出现一次

### Requirement: `dx init` 目标路径冲突策略

`dx init` SHALL 在解析模板、联网检查与生成文件之前检查目标路径：路径存在且不是目录时 SHALL
失败；目录包含除 `.git`、`.hg`、`.svn`、`.jj` 之外的任何条目时 SHALL 失败；失败错误 SHALL
列出冲突条目名称；SHALL NOT 覆盖或修改任何已有文件；SHALL NOT 提供 `--force` 覆盖开关。
目标路径不存在、为空目录或仅含允许的 VCS 元数据目录时 SHALL 继续生成。

#### Scenario: 非空目录被拒绝且不覆盖
- **WHEN** 目标目录已存在并包含 `Cargo.toml` 或 `notes/`，执行 `dx init <dir>`
- **THEN** 命令以非零退出码失败，错误信息列出 `Cargo.toml` / `notes` 等冲突条目，已有文件内容保持不变

#### Scenario: 空目录或仅 VCS 元数据目录被接受
- **WHEN** 目标路径不存在、存在但为空、或仅包含 `.git`（及 `.hg`/`.svn`/`.jj`）
- **THEN** 路径检查通过并继续模板解析与工程生成

#### Scenario: 已存在文件路径被拒绝
- **WHEN** 目标路径是一个已存在的普通文件
- **THEN** 命令以非零退出码失败并说明路径存在但不是目录，该文件不被修改

### Requirement: 本地 fork 依赖接线（`--dioxus-path`）

`dx init` 与 `dx new` SHALL 接受可选 `--dioxus-path <PATH>`：无效值（非 `dioxus` crate
目录）SHALL 在创建目标目录或联网前失败；有效值 SHALL 把生成工程的 `[dependencies].dioxus`
改写为 `path = "<canonical path>"`，保留 `features` 等键并移除 `version`。祖先目录存在
sibling ability crates 时 OHOS target 依赖 SHALL 使用其 path，否则保持 git 模板依赖；
未传参数时 SHALL 保持模板原有 `dioxus` 依赖。

#### Scenario: 改写 dioxus 依赖并保留 features
- **WHEN** 模板含 `dioxus = { version = "0.7.0", features = ["router"] }`，以有效的 `--dioxus-path` 执行 `dx init`
- **THEN** 生成 `Cargo.toml` 的 `dioxus` 依赖包含 `path = "<canonical dioxus crate dir>"` 与 `features = ["router"]`，不包含 `version`

#### Scenario: 非法 `--dioxus-path` 提前失败
- **WHEN** `--dioxus-path` 指向不存在目录、非 `dioxus` crate（`Cargo.toml` 缺少 `package.name = "dioxus"`）或文件
- **THEN** 命令在创建目标目录之前失败，错误信息包含 `--dioxus-path` 与 `package.name = "dioxus"`

#### Scenario: 优先使用 sibling ability path
- **WHEN** `--dioxus-path` 所在 fork 布局存在 `deps-tauri3/openharmony-ability/crates/ability/Cargo.toml` 与 `derive/Cargo.toml`
- **THEN** 生成工程的 OHOS target 依赖中 `openharmony-ability` 与 `openharmony-ability-derive` 为指向这些 crates 目录的 `path` 依赖，无 `git` 字段

#### Scenario: 无 sibling 时回退 git 依赖
- **WHEN** `--dioxus-path` 有效但祖先目录中不存在上述 ability crates
- **THEN** 生成工程的 OHOS target 依赖保持 `git = "https://github.com/harmony-contrib/openharmony-ability.git"`

#### Scenario: 未指定 `--dioxus-path` 保持模板依赖
- **WHEN** 不传 `--dioxus-path` 执行 `dx init` 或 `dx new`
- **THEN** 生成工程 `Cargo.toml` 的 `dioxus` 依赖保持模板原样，同时仍写入 OHOS scaffold

### Requirement: 生成工程可构建与 `dx init` 冒烟

通过 `--dioxus-path` 生成的 OHOS 工程 SHALL 无需手工改写 `Cargo.toml` 即可执行
`dx build --platform ohos` 并在
`target/dx/<crate>/debug/ohos/entry/build/default/outputs/default/` 产出
`entry-default-signed.hap` 或 `entry-default-unsigned.hap`。工作区 SHALL 提供
`scripts/ohos-init-smoke.ps1` 自动验证脚手架生成、冲突拒绝与构建产物，成功 exit 0、失败
exit 1，输出日志与含各检查结果的 summary；无法执行的检查 SHALL 记为失败/豁免而非伪造通过。

#### Scenario: 生成工程构建产出 HAP
- **WHEN** 对 `dx init --dioxus-path <fork>/packages/dioxus` 生成的工程执行 `dx build --platform ohos`
- **THEN** 构建成功，产物目录中存在 `entry-default-signed.hap` 或 `entry-default-unsigned.hap`

#### Scenario: 冒烟脚本验证 init 与构建
- **WHEN** 运行 `scripts/ohos-init-smoke.ps1`
- **THEN** 脚本使用本地最小模板执行 `dx init`、复跑确认冲突拒绝且文件未被覆盖、执行 `dx build --platform ohos` 并断言 HAP 产物，写出日志与 summary，全部通过时 exit 0，任一检查失败时 exit 1

#### Scenario: 冒烟脚本不伪造失败通过
- **WHEN** 模板生成、冲突拒绝或 HAP 构建任一断言失败
- **THEN** 脚本记录失败阶段与日志路径并返回 exit 1，summary 中对应检查为失败

### Requirement: OHOS scaffold 执行门控
OHOS scaffold SHALL 仅在传入 `--ohos` 或生成工程已含 OHOS 标记时执行：未传 `--ohos` 时仅当 `Cargo.toml` 含 `target_env = "ohos"` 或 `openharmony-ability` 依赖、`Dioxus.toml` 含 `[ohos]`、`src/lib.rs` 含 `with_openharmony_app`、或 `build.rs` 含 `napi_build_ohos` 时执行；否则 SHALL 跳过并记录提示日志，不修改 `Cargo.toml`/`src/main.rs`/`src/lib.rs`/`build.rs`/`README.md`。`dx new` 与 `dx init` 均 SHALL 提供 `--ohos` 开关。

#### Scenario: 未传 --ohos 的普通项目不执行脚手架
- **WHEN** 对新生成的默认模板项目执行 `dx new demo`（未传 `--ohos`）
- **THEN** `src/lib.rs`、`build.rs` 不被创建，`Cargo.toml` 不新增 OHOS 依赖与 `mobile` feature，且记录跳过提示

#### Scenario: 显式 --ohos 执行完整脚手架
- **WHEN** 以 `--ohos` 执行 `dx new demo` 且模板含 `fn App() -> Element`
- **THEN** 按「`dx init` OHOS 脚手架生成」生成全部 OHOS scaffold 文件与依赖

#### Scenario: 已识别为 OHOS 项目时自动执行
- **WHEN** 目标项目 `Cargo.toml` 已含 `openharmony-ability` 依赖且未传 `--ohos`
- **THEN** 执行 OHOS scaffold

### Requirement: crate-type 合并保留既有值
OHOS scaffold 更新 `Cargo.toml` 的 `[lib]` 时 SHALL 解析已有 `crate-type` 数组并在缺少 `cdylib` 时追加 `cdylib`，原有元素与顺序 SHALL 保留；`crate-type` 不存在时写入 `["cdylib"]`；已有 `crate-type` 为非数组时 SHALL 返回错误而不覆盖原值。

#### Scenario: rlib 保留并追加 cdylib
- **WHEN** `[lib]` 已有 `crate-type = ["rlib"]`
- **THEN** 更新后 `crate-type` 为 `["rlib", "cdylib"]`

#### Scenario: 已含 cdylib 幂等
- **WHEN** `[lib]` 已有 `crate-type = ["cdylib", "rlib"]`
- **THEN** 更新后保持 `["cdylib", "rlib"]` 不变

#### Scenario: crate-type 缺失时写入
- **WHEN** `[lib]` 存在但无 `crate-type`
- **THEN** 更新后 `crate-type` 为 `["cdylib"]`

### Requirement: 已有用户 `src/lib.rs` 与 `build.rs` 不被覆盖
`src/lib.rs` 已存在且非空（非本工具生成）时 SHALL 保留原内容并在末尾追加带起止标记与 `#[cfg(target_env = "ohos")]` 门控的 OHOS 入口块并记录日志；重复执行不重复追加。无标记但同时含 `with_openharmony_app` 与 `#[path = "main.rs"]` 的旧版生成文件 SHALL 整体重写为带标记模板（记录日志）而不追加。不存在或空白时写入带标记的完整模板。`build.rs` 已存在、非空且不含 `napi_build_ohos::setup()` 时 SHALL 保留原代码并在 `main()` 内追加条件调用或返回错误；已含或不存在时按模板幂等生成。

#### Scenario: 用户已有 lib.rs 保留并追加
- **WHEN** `src/lib.rs` 已有用户代码 `pub fn helper() {}` 且执行 OHOS scaffold
- **THEN** 文件仍包含 `pub fn helper() {}`，并在标记块中包含 `with_openharmony_app`，日志记录追加动作

#### Scenario: 用户已有 build.rs 保留并追加
- **WHEN** `build.rs` 已有 `fn main() { println!("cargo:rerun-if-changed=foo"); }` 且执行 OHOS scaffold
- **THEN** 原有 `rerun-if-changed` 行保留且新增 OHOS 条件 `napi_build_ohos::setup()` 调用，日志记录追加动作

#### Scenario: 重复执行不重复追加
- **WHEN** 对已追加过的 `src/lib.rs`/`build.rs` 再次执行 OHOS scaffold
- **THEN** 文件内容与上次一致，标记块仅出现一次

### Requirement: `ensure_child_table` 不 panic
`ensure_table` 与 `ensure_child_table` SHALL 处理非表类型 TOML 项：`ensure_table` 将非表项重置为表；`ensure_child_table` 在子项存在但不是表（如 inline table 或标量）时 SHALL 替换为空表或返回可传播错误，SHALL NOT 调用 `expect` panic。允许的替换行为 SHALL 在更新前记录 warning。

#### Scenario: 非表子项不 panic
- **WHEN** `Cargo.toml` 的 `[target.'cfg(target_env = "ohos")']` 被写成标量值后执行 scaffold
- **THEN** 操作返回成功或错误但进程不 panic，且生成的依赖表结构有效

### Requirement: 脚手架外部依赖版本锁定
OHOS scaffold 写入的 `openharmony-ability`/`openharmony-ability-derive` 依赖 SHALL 包含 `rev` 键（值为 `OHOS_ABILITY_REV` 常量，与 `deps-tauri3` 固定 pin 对应）或 path（sibling 源码/`--dioxus-path` 模式）；已存在的旧 `rev`、`branch`、`tag`、冲突的 `path`/`git` 源键 MUST 被更新/移除，非源键（`features`、`default-features`、`package`、`optional`）SHALL 保留。`napi-ohos`、`napi-derive-ohos`、`napi-build-ohos` 版本 SHALL 被覆盖为精确版本约束 `=1.2.0`（对应 `Cargo.lock` 的 `napi-ohos 1.2.0`），不得使用宽泛的 `"1.2"` 或残留旧值；`log` 依赖 SHALL 仅在缺失时插入（不覆盖用户版本）。仅当未找到 sibling `dioxus` 源码树时使用 git 依赖。

#### Scenario: git 依赖包含 rev 且 napi 精确锁定
- **WHEN** 在没有 sibling ability 源码的项目上执行 OHOS scaffold
- **THEN** `Cargo.toml` OHOS 依赖中 `openharmony-ability` 与 `openharmony-ability-derive` 的 inline table 含 `rev = "<OHOS_ABILITY_REV>"`，`napi-ohos`/`napi-derive-ohos`/`napi-build-ohos` 值为 `=1.2.0`

#### Scenario: 路径依赖模式不受影响
- **WHEN** 以 `--dioxus-path` 指向含 sibling ability crate 的源码树执行 scaffold
- **THEN** ability 依赖使用 path，`OHOS_ABILITY_REV` 不写入

#### Scenario: 过时依赖被更新且非源键保留
- **WHEN** 已有 `Cargo.toml` 含 `napi-ohos = "1.1"`、`openharmony-ability` 旧 `rev`/`branch` 以及 `features = ["x"]`，并含 `log = "0.4.99"`
- **THEN** `napi-ohos` 被改为 `=1.2.0`；ability 依赖更新为当前 `rev` 且移除 `branch`/冲突 `path`、保留 `features`；`log` 保持 `"0.4.99"`

#### Scenario: git 与 path 源键互斥切换
- **WHEN** 依赖由 git 模式切换为 path 模式或反向切换
- **THEN** 目标源键（`path` 或 `git`+`rev`）被设置，冲突源键（`git`/`rev`/`branch`/`tag`/`version` 或 `path`）被移除，其它键保留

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

### Requirement: 脚手架 ability rev 对齐
`dx new --ohos` / `dx init --ohos` 生成的 git 依赖 SHALL 使用 `openharmony-ability` rev `2a74f81d`（与同步后 `deps-tauri3/openharmony-ability` commit 对齐）与仓库 `https://github.com/harmony-contrib/openharmony-ability.git`。

#### Scenario: 脚手架 rev 与 sibling 布局
- **WHEN** 无 sibling 源码目录时生成 OHOS 依赖
- **THEN** 生成的 `Cargo.toml` 中 `openharmony-ability` 与 `openharmony-ability-derive` 的 `rev` 为 `2a74f81d`

### Requirement: sibling ability 布局可配置
sibling 源码依赖发现 SHALL 按顺序尝试：环境变量 `DIOXUS_OHOS_ABILITY_SRC` 指向的仓根下 `crates/ability` 与 `crates/derive`；`dioxus_path` 各祖先目录下 `deps-tauri3/openharmony-ability/crates`；各祖先目录下 `openharmony-ability/crates`。首个同时存在两个 `Cargo.toml` 的候选 MUST 被采用为 path 依赖；全部未命中时回退 git+rev。

#### Scenario: sibling 布局候选
- **WHEN** 设置 `DIOXUS_OHOS_ABILITY_SRC` 指向含 `crates/{ability,derive}/Cargo.toml` 的目录；或仅存在祖先 `deps-tauri3/openharmony-ability/crates`；或仅存在祖先 `openharmony-ability/crates`
- **THEN** 分别命中对应候选并使用 path 依赖；候选顺序为 env → deps-tauri3 → sibling

### Requirement: ability 源候选
脚手架与构建代码 SHALL 识别环境变量 `DIOXUS_OHOS_ABILITY_SRC` 作为 ability 源候选；`ability_crates_candidates` MUST 按顺序返回候选：显式 `DIOXUS_OHOS_ABILITY_SRC`（`<src>/crates`）→ 各祖先目录的 `deps-tauri3/openharmony-ability/crates` → 各祖先目录的 `openharmony-ability/crates`；仅当候选目录下 `ability/Cargo.toml` 与 `derive/Cargo.toml` 均存在时命中；env 指向无效目录时 MUST 回落到后续候选。候选布局目录名 MUST 收敛为命名常量并注释优先级。

#### Scenario: 候选顺序与 env 回落
- **WHEN** 调用 `ability_crates_candidates` 并检查 `OHOS_ABILITY_REV`；env 指向有效目录、无效目录，或仅祖先 `deps-tauri3`/sibling 目录存在
- **THEN** 候选顺序为 env → 祖先 `deps-tauri3/openharmony-ability/crates` → 祖先 `openharmony-ability/crates`；env 无效时回落到祖先 `deps-tauri3` 候选；`OHOS_ABILITY_REV == "2a74f81d"`；无候选命中返回 `None`

#### Scenario: ability 源环境变量在脚手架与构建中一致
- **WHEN** 通过 `DIOXUS_OHOS_ABILITY_SRC` 指定有效 ability 源并运行脚手架/构建准备
- **THEN** 脚手架与构建均使用该源目录的 ability/derive crate；未设置或无效时按候选顺序回落

### Requirement: 脚手架 README 与注释一致
`OHOS_README_SECTION` SHALL 准确描述实现：占位 PNG 在文件缺失或内容仍等于内置占位图时写入，自定义 `background.png`/`foreground.png`/`startIcon.png` 保留（MUST NOT 出现 "only written when absent"）；debugger 段 MUST 描述按构建目标 ABI 选择设备 `lldb-server`，候选路径 `native/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server` 与 `hms/native/lldb/<abi>-linux-ohos/lldb-server`，推送到 `/data/local/tmp/dx/lldb-server`，`hdc fport` 转发端口 10086 并打开 CodeLLDB attach URL（MUST NOT 出现 `llvm/bin/lldb-server`）。

#### Scenario: README lldb-server 与图标语义
- **WHEN** 检查 `OHOS_README_SECTION` 及脚手架生成的 README 输出
- **THEN** 含 `native/llvm/lib/clang/`、`hms/native/lldb/`、`/data/local/tmp/dx`、`fport`、`10086`、`placeholder`、`custom`；不含 `llvm/bin/lldb-server` 与 `only written when absent`；生成 README 含同一段落

### Requirement: 代码卫生与占位项记录
`ohos_permission_entries` MUST NOT 保留未使用参数（签名仅为 `config`）；`OHOS_PLUGIN_FACTORIES` MUST 位于 `request.rs` 的 `#[cfg(test)]` 模块内并注释用途；`decode_ohos_want_args`/`hex_nibble` MUST 仅存在于 `ohos_deploy.rs` 测试模块且注释用途；`rewrite_ohos_workspace_spec` 的 `workspace:*` 说明文档 MUST 位于该函数上，`resolve_ohos_hap_path` 保留自身 HAP 路径文档；默认 description MUST 保持 `"{executable_name} (Dioxus OHOS app)"` 并在文档/测试记录；占位 PNG 写入语义 MUST 为"缺失或内容等于内置占位图时写入，自定义文件（含空文件）保留"；p1 范围内 MUST NOT 新增或保留无依据的 `allow(dead_code)`。

#### Scenario: 未使用参数与测试夹具收敛
- **WHEN** 调用 `ohos_permission_entries(&config)` 并检查 `request.rs`/`ohos_deploy.rs` 生产段
- **THEN** 编译通过且权限条目/原因结果与既有断言一致；`request.rs` 生产段不含 `OHOS_PLUGIN_FACTORIES`（测试模块含之且 `every_bridge_factory_is_registered` 通过）；`ohos_deploy.rs` 生产段不含 `decode_ohos_want_args`/`hex_nibble`

#### Scenario: 注释归位与默认 description
- **WHEN** 检查 `request.rs` 文档注释并调用 `ohos_default_description`
- **THEN** "Upstream plugin packages declare" 文档紧邻 `fn rewrite_ohos_workspace_spec`，`resolve_ohos_hap_path` 文档以 "Resolve the final HAP path" 开头；默认 description `my-app` → `"my-app (Dioxus OHOS app)"`，不出现 `"Please describe the basic information."`

#### Scenario: 占位 PNG 写入语义
- **WHEN** 目标路径缺失、已有内容等于内置占位图、已有自定义 PNG（含空文件）
- **THEN** 缺失时写入内置占位图；等于占位图时返回 `Ok` 且内容不变；自定义文件内容保留

### Requirement: OHOS 依赖版本常量一致性测试
`ohos_scaffold` 测试 SHALL 校验 `OHOS_NAPI_VERSION` 去掉前缀 `=` 后与工作区 `Cargo.lock` 中 `napi-ohos`、`napi-derive-ohos`、`napi-build-ohos` 的版本一致，并校验 `OHOS_ABILITY_REV` 为 8 位十六进制短 git rev。

#### Scenario: 常量与 Cargo.lock 一致
- **WHEN** 运行 `ohos_scaffold` 单元测试
- **THEN** `OHOS_NAPI_VERSION` 与 `Cargo.lock` 中三个 napi 包版本一致；`OHOS_ABILITY_REV` 长度为 8 且全为十六进制字符
