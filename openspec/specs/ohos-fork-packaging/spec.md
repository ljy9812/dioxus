# ohos-fork-packaging Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p1. Update Purpose after archive.

## Requirements

### Requirement: Cargo 依赖形状

两个 fork crate 的 OHOS target 依赖 SHALL 仅使用 companion 仓内同仓 path 依赖的本地结构化插件 crates，MUST NOT 引用旧 `Eulogizethesun/openharmony-ability` git 依赖、`serde_json` 或 `base64`；tray-icon 的 `muda` 依赖 MUST 为同仓 path `../muda` 且保持版本 `0.19.1`、`default-features = false`；feature 语义在 OHOS 上保持惰性/可选；两 crate 的 `[dependencies]` MUST 包含 `png = "0.18"` 以支持无条件编译的纯转换层与 host UT。

#### Scenario: muda OHOS 依赖仅本地 path
- **WHEN** 检查 `muda/Cargo.toml` 的 `[target.'cfg(target_env = "ohos")'.dependencies]`
- **THEN** 包含 `openharmony-ability`、`openharmony-ability-plugin-menu`（`path = "../openharmony-ability/crates/..."`）、`futures-executor`、`png`、`log`，且不含 `git =`、`serde_json`、`base64`

#### Scenario: tray-icon 的 muda 依赖为同仓 path
- **WHEN** 检查 `tray-icon/Cargo.toml`
- **THEN** `muda = { path = "../muda", version = "0.19.1", default-features = false }`；OHOS target 依赖包含 path 形式的 `openharmony-ability`、`openharmony-ability-plugin-statusbar`、`openharmony-ability-plugin-menu` 与 `futures-executor`、`png`、`log`，不含 `git =`、`serde_json`、`base64`、`serde`

#### Scenario: feature 语义在 OHOS 保持
- **WHEN** 以默认 feature 或 `--no-default-features` 构建 OHOS target
- **THEN** `libxdo`/`gtk` 仅影响非 OHOS linux target 依赖（OHOS 不引入 gtk/libxdo/libappindicator），`common-controls-v6` 为空 feature，`serde` 为可选且不被 OHOS 后端使用

#### Scenario: png 为常规依赖支持 host UT
- **WHEN** 检查两 crate 的 `[dependencies]`
- **THEN** 均包含 `png = "0.18"`，`ohos_pure` 在 host 非测试构建与 host 测试均可编解码 PNG

### Requirement: host 可编译、测试与 lint 通过

两个 fork crate SHALL 在 companion 布局 `deps-tauri3/{muda,tray-icon}` 下通过 host 测试、OHOS target 编译检查与严格 clippy。

#### Scenario: host 测试通过
- **WHEN** 在 `deps-tauri3/muda` 与 `deps-tauri3/tray-icon` 分别运行 `cargo test -p muda`、`cargo test -p tray-icon`
- **THEN** 全部测试通过，0 failed，纯转换层 UT 覆盖正常与边界/反例用例

#### Scenario: OHOS target check 通过
- **WHEN** 加载 env.ps1 并设置 `DIOXUS_OHOS_ABILITY_SRC` 后在两个 companion 目录运行 `cargo check --target aarch64-unknown-linux-ohos`
- **THEN** 编译通过，无错误

#### Scenario: clippy 严格通过
- **WHEN** 在两个 companion 目录运行 `cargo clippy --all-targets -- -D warnings`
- **THEN** 0 warnings 通过

### Requirement: companion 同步与 pin

p1 改写后的 `muda/` 与 `tray-icon/` SHALL 同步到 companion 布局 `D:\xuqiu\dioxus-ohos\deps-tauri3\{muda,tray-icon}`，内容与源码真源 `deps-eulogize/{muda,tray-icon}` 一致（排除 `target/`、`Cargo.lock`）；设计文档 MUST 记录版本与 companion 子路径 pin 供 p2/p5 引用；p1 MUST NOT 修改 `deps-tauri3/{tao,wry,openharmony-ability}`。

#### Scenario: companion 目录与源码真源一致
- **WHEN** 比较 `deps-eulogize/{muda,tray-icon}` 与 `deps-tauri3/{muda,tray-icon}`（排除 `target/`、`Cargo.lock`）
- **THEN** 逐文件无差异；`deps-tauri3/tao`、`deps-tauri3/wry`、`deps-tauri3/openharmony-ability` 未改动

#### Scenario: 设计记录版本与路径 pin
- **WHEN** 查阅 p1 设计文档 D1
- **THEN** 记录 muda `0.19.1`（子路径 `muda/`）、tray-icon `0.24.0`（子路径 `tray-icon/`）、companion 仓 `ljy9812/dioxus-ohos-deps` 与同步后回填的 commit 字段

### Requirement: 生产 OHOS 代码无 panic 面

生产 OHOS 代码（纯层非测试段与 `platform_impl/ohos`）MUST NOT 包含 `.unwrap()`、`.expect(`、`panic!(`、`todo!(`、`unimplemented!(`；互斥锁 MUST poison-tolerant；线程 spawn 失败 MUST 返回 `ChannelClosed` 错误而非 panic。

#### Scenario: 生产 OHOS 代码无 unwrap/expect/panic
- **WHEN** 静态扫描 `muda/src/ohos_pure.rs`、`muda/src/platform_impl/ohos/*.rs`、`tray-icon/src/ohos_pure.rs`、`tray-icon/src/platform_impl/ohos/*.rs` 的非测试段
- **THEN** `.unwrap(`、`.expect(`、`panic!(`、`todo!(`、`unimplemented!(` 0 命中
