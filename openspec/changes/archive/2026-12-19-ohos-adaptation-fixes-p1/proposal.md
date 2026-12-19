# Proposal — ohos-adaptation-fixes-p1

## Why

OHOS 适配审计（`../review-report/ohos-adaptation-gap-audit.md`）确认运行时有 7 条
「必须优先修」中的 6 条位于本 phase，以及大量桌面 API 缺陷、进程级句柄固定与死代码：

- 默认 `dioxus::launch` / `LaunchBuilder::new().launch` 在 OHOS 必然 panic：`Config::new()`
  没有 `event_loop`，`setup_ohos_runtime` 提前返回且不注册插件；tao 的 `EventLoop::new`
  又硬性要求显式 `OpenHarmonyApp`。
- `dioxus/desktop` feature 启用 `dioxus-desktop/default`，把 `tokio_runtime` 带到 OHOS；
  `webview.rs` 的 `tokio::runtime::Handle::current()` 在无 tokio runtime 的 OHOS panic。
- 外部链接绕过统一入口直接 `webbrowser::open`；`asset-resolver::read_asset_bytes` 使用
  `tokio::task::spawn_blocking`；`disable_dma_buf` 的 `cfg!(target_os = "linux")` 把
  OHOS 归入 Linux 桌面路径。
- 快捷键 `unregister` 先删本地表再注销、`unregister_all` 首错早退导致 monitor 泄漏，
  `key_from_dioxus` 缺 Numpad/Pause/CapsLock/Clear；`HotKeyState::Released` 插件无法提供。
- `OHOS_APP`、asset `PROVIDER`、notification/menubar/trayicon 句柄使用 `OnceLock`，
  Ability 重建或重复 setup 后静默保留旧句柄；菜单默认初始化与用户 `set_menubar` 存在竞态；
  托盘默认值与示例契约冲突；剪贴板读权限拒绝伪装成空；`PendingDesktopContext::resolve`
  与 `DesktopFileData::name` 会 panic；`document::set_title` 绕过能力矩阵。

本 phase 将这些运行时缺陷一次性修完，并为后续 p3（资源 FFI/热重载）交付可刷新的启动链与
全局句柄基础设施。

## What

- 修复 `packages/desktop`、`packages/dioxus`、`packages/asset-resolver` 的启动链、配置、
  句柄刷新、快捷键、URL/路径校验、菜单/托盘/剪贴板/文件对话框/窗口标题等桌面运行时行为。
- 按需修改 `../deps-tauri3` 的 `openharmony-ability`（当前 Ability 全局句柄）与 `tao`
  （事件循环默认取当前 Ability）以及 `wry`（sync app 句柄可刷新），并同步 companion repo
  `ljy9812/dioxus-ohos-deps` 与 setup/patch 契约文档。
- 清理运行时侧 OHOS 死代码；平台无 API 能力保持显式 `Unsupported`/`Err`；§9 无法判定项
  只记录、不做代码改动（`launch_virtual_dom_blocking` 返回类型见 design D10 的正式例外记录）。

## Capabilities

### New Capabilities

- `ohos-launch-bootstrap`: 默认启动自举、Ability 当前句柄获取、13 个插件探测注册、
  `tokio_runtime` 在 OHOS 的编译门控、外部 URL 统一入口、`disable_dma_buf` 平台门控、
  OHOS 启动函数回调模型。
- `ohos-runtime-handles`: 进程级句柄（`OHOS_APP`、asset `PROVIDER`、notification、
  menubar、trayicon、wry sync app）可刷新、init 失败状态复位、菜单默认/用户写入时序、
  autotest 菜单窗口键解析。
- `ohos-asset-resolution`: `read_asset_bytes` 无 tokio 依赖、asset 根目录与路径解析无
  panic、Linux 桌面 lib 扫描 cfg 隔离、ResourceManager provider 刷新。
- `ohos-desktop-runtime-fixes`: 快捷键生命周期与 key 映射、`HotKeyState::Released`
  降级语义、`DesktopFileData::name`、`PendingDesktopContext::resolve`、`drag` 错误日志、
  `document::set_title` 能力矩阵、`validate_reveal_path` 增强、`file_dialog`
  `parent_window_id` 透传、托盘默认值/右键/init 复位、死代码清理。

### Modified Capabilities

- `ohos-clipboard`: 读权限被拒返回可识别错误，不再与空剪贴板同为 `Ok(None)`。
- `ohos-tray-statusbar`: `TrayQuickOperation` 默认 `ability_name` 改为空字符串，与示例
  契约一致；右键无内置窗口动作。
- `ohos-desktop-event-wiring`: 插件注册仍幂等（仅未注册时注册），但菜单/状态栏事件转发器
  与客户端在重复初始化时重新建立并令旧转发线程退出；修正“重复注册为 no-op”与句柄刷新
  需求冲突。

## Impact

- 代码：`packages/desktop/src/{config.rs, launch_ohos.rs, launch.rs, webview.rs, app.rs,
  ipc.rs, url.rs, shortcut.rs, accelerator.rs, menubar.rs, menu_model.rs, trayicon.rs,
  clipboard.rs, file_dialog.rs, file_upload.rs, desktop_context.rs, window_ops.rs,
  document.rs, protocol.rs, notification.rs, util.rs}`、`packages/desktop/Cargo.toml`、
  `packages/dioxus/Cargo.toml`、`packages/asset-resolver/{Cargo.toml, src/lib.rs,
  src/native.rs, src/util.rs}`、`examples/ohos/example-ohos-runner/src/tests/{menu.rs,
  system.rs, window.rs}`、`examples/08-apis/multiwindow_with_tray_icon.rs`（如需随契约更新）。
- 依赖源码（不提交到本仓）：`../deps-tauri3/openharmony-ability/crates/{ability,derive}`、
  `../deps-tauri3/tao/src/{event_loop.rs, platform_impl/ohos/event_loop.rs}`、
  `../deps-tauri3/wry/src/ohos/mod.rs`；同步 companion repo `ljy9812/dioxus-ohos-deps`
  的 pinned rev 与 `../notes/ohos-setup.md`；`patches/manifest.json` 的 `includedPaths`
  仍只覆盖 dioxus 路径，不纳入 deps 源码；p1 代码提交后按任务重生成并校验 patch series
  （`scripts/ohos/generate-patches.ps1`、`scripts/ohos/validate-patches.ps1`）。
- 文档/记录：`../notes/manual-tests-ohos.md` 增加 p1 真机 smoke 与 tray 默认值/右键记录；
  `../notes/ohos-setup.md` 更新 deps-tauri3 companion rev 契约；§9 无法判定项只记录。
- 非目标：不修改 `signing/`、`.mcp.json`、`.cargo/config.toml`；不改 CLI/模板/脚本
  （p2）与 manganis FFI/subsecond（p3）；不伪造平台无 API 能力。
