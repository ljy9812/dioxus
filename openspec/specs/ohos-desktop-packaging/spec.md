# ohos-desktop-packaging Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p2. Update Purpose after archive.

## Requirements

### Requirement: OHOS path 依赖与依赖卫生

`packages/desktop/Cargo.toml` SHALL 在 `[target.'cfg(target_env = "ohos")'.dependencies]` 以改名键声明 `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }` 与 `tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`（Cargo 1.95 拒绝同一依赖键跨 target 混用 path 与 registry 源：`Dependency 'muda' has different source paths depending on the build target`）；桌面 target 的 `muda`/`tray-icon` workspace 依赖与根 `Cargo.toml` MUST 保持不变（不新增 `[patch.crates-io]`）；`libc` MUST 仅对 `target_os = "android"` 声明，`webbrowser` MUST 仅对 `not(target_env = "ohos")` 声明，OHOS target 段 MUST 移除未使用的 `crossbeam-channel`。

#### Scenario: OHOS target 依赖同仓 muda 与 tray-icon 路径
- **WHEN** 审查 `packages/desktop/Cargo.toml` 的 `cfg(target_env = "ohos")` 段并运行 `cargo tree -p dioxus-desktop --target aarch64-unknown-linux-ohos -e normal`
- **THEN** 清单含 `muda_ohos = { package = "muda", path = "../../../deps-tauri3/muda", default-features = false }` 与 `tray_icon_ohos = { package = "tray-icon", path = "../../../deps-tauri3/tray-icon", default-features = false }`；依赖树中 `muda` 为 0.19.1 路径依赖、`tray-icon` 为 0.24.0 路径依赖，不含 crates.io 版 `muda 0.17.x`/`tray-icon 0.21.x`

#### Scenario: 桌面依赖与根清单保持不变
- **WHEN** 审查根 `Cargo.toml` 与 `packages/desktop/Cargo.toml` 的桌面 target 段
- **THEN** 根 `Cargo.toml` 不含 `[patch.crates-io]`，含 `muda = "0.17.0"` 与 `tray-icon = "0.21.0"`；`packages/desktop/Cargo.toml` 桌面 target 段保留 `muda = { workspace = true }` 与 `tray-icon = { workspace = true }`；host `cargo check -p dioxus-desktop` 与 `cargo test -p dioxus-desktop --lib` 通过

#### Scenario: libc 与 webbrowser 按平台 cfg 门控且移除未使用 crossbeam-channel
- **WHEN** 审查 `packages/desktop/Cargo.toml`
- **THEN** `libc = "0.2.174"` 仅出现在 `[target.'cfg(target_os = "android")'.dependencies]`；`webbrowser = { workspace = true }` 仅出现在 `[target.'cfg(not(target_env = "ohos"))'.dependencies]`；OHOS target 段不含 `crossbeam-channel`，仍含 `futures` 与 `futures-channel` 通用依赖

### Requirement: 示例使用桌面同名 API

`examples/08-apis/custom_menu.rs` 与 `examples/08-apis/multiwindow_with_tray_icon.rs` SHALL 通过平台别名 `dioxus::mobile as platform`（OHOS）/`dioxus::desktop as platform`（其它）使用与桌面同名的菜单/托盘 API，仅保留最小启动 cfg；OHOS 下 MUST 能以 `--no-default-features --features mobile --target aarch64-unknown-linux-ohos` 编译。

#### Scenario: custom_menu 示例 OHOS 编译且使用桌面同名 API
- **WHEN** 审查 `examples/08-apis/custom_menu.rs` 并在 OHOS target 上执行示例编译门控
- **THEN** 文件含 `use dioxus::mobile as platform;` 与 `use dioxus::desktop as platform;`、`use platform::muda::*;`、`use platform::use_muda_event_handler;`、`platform::Config::new().with_menu(menu)`、`dioxus::LaunchBuilder::mobile().with_cfg(config)`；不含 `dioxus::mobile::menubar` 与 `spawn(set_menubar`；`cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example custom_menu` 通过

#### Scenario: multiwindow_with_tray_icon 示例 OHOS 编译且使用桌面同名 API
- **WHEN** 审查 `examples/08-apis/multiwindow_with_tray_icon.rs` 并在 OHOS target 上执行示例编译门控
- **THEN** 文件含 `use platform::trayicon::{default_tray_icon, init_tray_icon};`、`use platform::use_tray_icon_event_handler;`、`platform::trayicon::TrayIconEvent::Click`、`init_tray_icon(default_tray_icon(), None)`、`platform::window()`、`with_ohos_window_label`、`dioxus::LaunchBuilder::mobile()`；不含 `TrayItem`、`TrayIconImage`、`TrayQuickOperation`、`trayicon::add(`；`cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example multiwindow_with_tray_icon` 通过

### Requirement: OHOS 启动顺序与单一 client

`launch_ohos.rs` 的 `setup_ohos_runtime` SHALL 在插件注册与 `install_ohos_ffi_invoker` 之后、`menubar::init`/`trayicon::init`/`notification::init` 之前依次调用 `muda::set_ohos_app(ohos_app.clone())` 与 `tray_icon::set_ohos_app(ohos_app.clone())` 并映射为启动错误；MUST 保留 `pub(crate) fn ohos_app()` 与 `AppControlBridgePlugin`；MUST NOT 重复注册 plugin 或创建第二套 client。

#### Scenario: launch_ohos 先绑定共享 app 再初始化菜单与托盘
- **WHEN** 审查 `packages/desktop/src/launch_ohos.rs` 的 `setup_ohos_runtime`
- **THEN** 生产段索引顺序为 `install_ohos_ffi_invoker` < `muda::set_ohos_app(ohos_app.clone())` < `tray_icon::set_ohos_app(ohos_app.clone())` < `crate::menubar::init(proxy.clone())?` < `crate::trayicon::init(proxy)?` < `crate::notification::init(&ohos_app)?`；两处 `set_ohos_app` 分别以 `menu_client_init_error`、`statusbar_client_init_error` 映射错误

#### Scenario: launch_ohos 保留 AppControlBridgePlugin 与 ohos_app()
- **WHEN** 审查 `launch_ohos.rs` 生产段
- **THEN** 保留 `AppControlBridgePlugin` 注册与 `pub(crate) fn ohos_app()`；保留 `*control_flow = app.control_flow`、`UserWindowEvent::OhosDeepLink(_) => {}` 及其前 `// Delivered` 注释（含 `app.tick`/`apply_event`）、无 `UserWindowEvent::Shutdown`、`create_lifecycle_handle`/`returns unit`/`NAPI` 文档与 `load_debug_env_file` 结构

#### Scenario: 启动路径不重复注册 plugin 且不创建第二套 client
- **WHEN** 审查 `launch_ohos.rs`、`menubar.rs` 与 `trayicon.rs` 生产段
- **THEN** `launch_ohos.rs` 不含 `MenuClient::new`、`StatusBarClient::new`、`crate::menubar::init(&ohos_app`、`crate::trayicon::init(&ohos_app`；`ensure_bridge_plugin!` 对 `MenuBridgePlugin` 与 `StatusBarBridgePlugin` 各注册一次；`menubar.rs`/`trayicon.rs` 生产段分别只经 `muda::menu_client()`/`tray_icon::statusbar_client()` 访问 client

### Requirement: CI companion 缺失检查

`.github/workflows/ohos-host.yml` 与 `.github/workflows/ohos-release.yml`（bash 与 pwsh 两份清单）的 `ws/deps-tauri3` 缺失检查 SHALL 包含 `muda/Cargo.toml` 与 `tray-icon/Cargo.toml`；物化 MUST 复用既有 `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/`OHOS_DEPS_ARCHIVE_URL`，MUST NOT 新增环境变量。

#### Scenario: ohos-host 工作流检查 muda 与 tray-icon 清单
- **WHEN** 审查 `.github/workflows/ohos-host.yml`
- **THEN** 文件中 `muda/Cargo.toml` 出现 1 次、`tray-icon/Cargo.toml` 出现 1 次（与 `tao/Cargo.toml`、`wry/Cargo.toml`、`openharmony-ability/crates/ability/Cargo.toml`、`openharmony-ability/crates/derive/Cargo.toml` 同一清单）；含 `OHOS_DEPS_REPO`、`OHOS_DEPS_REF`、`OHOS_DEPS_ARCHIVE_URL`

#### Scenario: ohos-release 工作流检查 muda 与 tray-icon 清单
- **WHEN** 审查 `.github/workflows/ohos-release.yml`
- **THEN** 文件中 `muda/Cargo.toml` 出现 2 次、`tray-icon/Cargo.toml` 出现 2 次（bash 清单 + pwsh `foreach` 清单各 1 次）；未引入新的 env 变量名
