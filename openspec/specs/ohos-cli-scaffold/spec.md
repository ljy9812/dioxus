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
OHOS scaffold 写入的 `openharmony-ability`/`openharmony-ability-derive` git 依赖 SHALL 包含 `rev` 键，值为 `OHOS_ABILITY_REV` 常量（与 `deps-tauri3` 固定 pin `d723ff89` 对应）；`napi-ohos`、`napi-derive-ohos`、`napi-build-ohos` 版本 SHALL 使用精确版本约束 `=1.2.0`（对应 `Cargo.lock` 的 `napi-ohos 1.2.0`），不得使用宽泛的 `"1.2"`。仅当未找到 sibling `dioxus` 源码树时使用该 git 依赖；`--dioxus-path` 路径依赖保持不变。

#### Scenario: git 依赖包含 rev 且 napi 精确锁定
- **WHEN** 在没有 sibling ability 源码的项目上执行 OHOS scaffold
- **THEN** `Cargo.toml` OHOS 依赖中 `openharmony-ability` 与 `openharmony-ability-derive` 的 inline table 含 `rev = "<OHOS_ABILITY_REV>"`，`napi-ohos`/`napi-derive-ohos`/`napi-build-ohos` 值为 `=1.2.0`

#### Scenario: 路径依赖模式不受影响
- **WHEN** 以 `--dioxus-path` 指向含 sibling ability crate 的源码树执行 scaffold
- **THEN** ability 依赖使用 path，`OHOS_ABILITY_REV` 不写入
