# ohos-cli-scaffold Specification

## Purpose

定义 `dx init` 生成 OpenHarmony 可构建工程的外部行为：脚手架文件与依赖、目标路径冲突策略、
本地 fork 依赖接线（`--dioxus-path`）以及生成工程可直接 `dx build --platform ohos` 的冒烟契约。

## ADDED Requirements

### Requirement: `dx init` OHOS 脚手架生成

`dx init` SHALL 对生成工程应用与 `dx new` 相同的 OHOS scaffold：补齐 `Cargo.toml` 的
cdylib/mobile/OHOS 依赖与 build-dependency，生成可导出的 `App` 入口（`src/main.rs` 的
`pub fn App`、`src/lib.rs` 的 `#[path = "main.rs"]` 与 `#[ability]` / `with_openharmony_app`）、
`build.rs` 与 README 小节。适配 SHALL 幂等；模板缺少可导出 `App` 时 `src/lib.rs` SHALL 在
OHOS 目标写入 `compile_error!`。

#### Scenario: `dx init` 生成完整 OHOS scaffold
- **WHEN** 在不存在或空的目标目录中以包含 `fn App() -> Element` 的模板执行 `dx init`
- **THEN** 生成的 `Cargo.toml` 含 `crate-type = ["cdylib"]`、`mobile = ["dioxus/mobile"]`、OHOS target 依赖（`openharmony-ability`、`openharmony-ability-derive`、`napi-ohos`、`napi-derive-ohos`、`log`）与 `[build-dependencies].napi-build-ohos`；`src/main.rs` 含 `pub fn App(`；`src/lib.rs` 含 `#[path = "main.rs"]` 与 `with_openharmony_app`；`build.rs` 含 `napi_build_ohos::setup()`；`README.md` 含 `dx serve --ohos`

#### Scenario: 模板缺少 App 时生成明确错误入口
- **WHEN** 模板 `src/main.rs` 没有 `fn App` 定义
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
