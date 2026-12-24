# ohos-adaptation-fixes-r6-p1 — muda/tray-icon OHOS fork 结构化 API 适配

## Why

r6 Route A 以 muda 0.19.1 + tray-icon 0.24.0 OHOS fork 接入为主线，但 fork 源码（`D:\xuqiu\dioxus-ohos\deps-eulogize\{muda,tray-icon}`）的 OHOS 后端（合计约 4278 行）仍假定旧版 `Eulogizethesun/openharmony-ability` `ohdev-git` 的 JSON/自由函数 API（`register_menu_event_sender`、`StatusBarAboutMetadata`、base64 图标字符串、`serde_json` 菜单 wire）。本地 `D:\xuqiu\dioxus-ohos\deps-tauri3` 是结构化 API 栈（`crates/plugin-menu`、`crates/plugin-statusbar`、`crates/ability`，1.0.0-beta.x）：

- `plugin-menu`：`MenuClient::new(&app)` / `set_click_sender` / `set_open_sender` / `set_menubar` / `popup` / `set_menubar_visible` / `execute_predefined`；`MenuItemData.icon: Option<Vec<u8>>` 原始编码字节（PNG/WebP）、`accelerator_display_only`、`predefined_type`、`about_metadata`；`MenuClickEvent` / `MenuOpenEvent`；`MenuBridgePlugin`。
- `plugin-statusbar`：`StatusBarClient::new(&app)` / `set_event_sender` / `add` / `remove` / `update_icon` / `update_menu` / `update_tips` / `execute_predefined`；`StatusBarIcon { white, black, size }`；结构化 `StatusBarMenuItem` / `StatusBarSubMenuItem` / `StatusBarMenuAction` / `StatusBarMenuItemOptions`；`AboutMetadataData`；`StatusBarClickEvent::{IconClick, MenuClick}`；`StatusBarBridgePlugin`。

现状还存在多处必然失败点：fork 引用的旧 `openharmony-ability-plugin-*` git 依赖不可用；`MenuClient::new` 的错误语义是「插件未注册 / 会话已关闭」；ArkTS 侧 `add-items`/`update-icon` 在无有效图标字节时抛错（旧 `set_icon(None)` 发送空 `StatusBarIcon` 必然失败）；`set_ohos_app` 先占 `OnceCell` 再 `.expect` client 构造，失败即 panic 且无法在 AbilityDestroyed 后重建；旧状态栏 `hover_tips` 按字节长度校验而 ArkTS 按 UTF-16 `.length` 且超长静默忽略；旧 muda 有 `encode_rgba_to_png().unwrap()`、线程 spawn `.expect`、互斥锁 `.unwrap()` 等 panic 面。p1 必须把两个 fork 的 OHOS 后端重写为本地结构化 API，抽出 host 可测的纯转换层，并同步到 companion 仓 `deps-tauri3/{muda,tray-icon}` 供 p2 消费。

## What Changes

- **muda OHOS 后端**（`deps-eulogize/muda`）：
  - 新增无条件编译的纯转换模块 `src/ohos_pure.rs`：错误枚举 `OhosError`、wire 镜像类型 `OhosMenuItem`/`OhosAboutMetadata`/`OhosPredefinedType`/`OhosItemKind`、构造/校验/编码函数（菜单项构造、about 映射、图标 RGBA 校验与 PNG 编码、window_id/坐标校验、`accelerator_display_only` 规则、`MenuOpenEvent`）与 host UT。
  - 重写 `src/platform_impl/ohos/mod.rs`：仅使用 `openharmony_ability_plugin_menu::{MenuClient, MenuClickEvent, MenuOpenEvent, MenuSetMenubarRequest, MenuPopupRequest, MenuSetVisibleRequest}`；`set_ohos_app(app) -> Result<()>` 负责 client 构造、事件 sender 注入、事件线程启动与重建语义；`Menu::popup`/`refresh_menubar`/`set_menubar_visible` 走「纯层校验转换 → worker 线程 block_on」；移除 `set_menu_client`/`set_menu_json`/`ContextMenu::ohos_context_menu` 等 JSON 入口，新增 `ContextMenu::ohos_menu_items(&self) -> Result<Vec<OhosMenuItem>>`；移除 `serde_json`/`base64` 依赖；去除生产路径 unwrap/expect/panic。
  - `src/error.rs`：OHOS 变体改为 `Ohos(#[from] OhosError)`（保留错误分类）。
- **tray-icon OHOS 后端**（`deps-eulogize/tray-icon`）：
  - 新增无条件编译的纯转换模块 `src/ohos_pure.rs`：错误枚举 `TrayOhosError`、结构化 wire 镜像类型（`PureStatusBarIcon`/`PureStatusBarMenuItem`/`PureStatusBarSubMenuItem`/`PureStatusBarMenuAction`/`PureStatusBarMenuItemOptions`/`PureQuickOperation`/`PureStatusBarAddRequest`）、图标 white/black 映射（模板 → 单色阈值 128 双图；非模板 → 同图）、size = min(w,h,256) 最近邻缩放、hover_tips UTF-16 ≤128 校验、菜单分组/菜单码重映射/助记符剥离/PNG 解码/预定义动作分类/事件映射与 host UT。
  - 重写 `src/platform_impl/ohos/{mod.rs,event.rs,icon.rs}`：仅使用 `openharmony_ability_plugin_statusbar::{StatusBarClient, StatusBarAddRequest, StatusBarRemoveRequest, StatusBarUpdateIconRequest, StatusBarUpdateMenuRequest, StatusBarUpdateTipsRequest, StatusBarPredefinedRequest, StatusBarClickEvent, AboutMetadataData}`；`set_ohos_app(app) -> Result<()>` 去重/重建语义；`set_icon(None)` 返回 `NotSupported`（提示 `set_visible(false)`）；事件线程用单通道 + `std::thread` + `futures_executor::block_on`，无 tokio；结构化菜单重建替代 JSON patch；去除 `serde_json`/`base64` 依赖与 panic 面。
  - `src/error.rs`：OHOS 变体合并为 `Ohos(#[from] TrayOhosError)`。
- **Cargo**：`muda/Cargo.toml` OHOS target 依赖改为 `openharmony-ability`、`openharmony-ability-plugin-menu` 同仓 path 依赖 + `futures-executor`/`png`/`log`，移除 git 依赖与 `serde_json`/`base64`；`tray-icon/Cargo.toml` 的 `muda` 改为同仓 path `muda = { path = "../muda", version = "0.19.1", default-features = false }`，OHOS target 依赖改为同仓 path 的 `openharmony-ability`/`plugin-statusbar`/`plugin-menu` + `futures-executor`/`png`/`log`，移除 git 依赖与 `base64`/`serde`/`serde_json`；两个 crate 的 `[dev-dependencies]` 补 `png = "0.18"` 以支持 host UT。
- **Companion 同步**：将改写后的 `muda/`、`tray-icon/` 同步到 `D:\xuqiu\dioxus-ohos\deps-tauri3\{muda,tray-icon}`（排除 `target/`、`Cargo.lock`）；不修改 tao/wry/openharmony-ability。
- **不修改**：`dioxus/packages/**`、`dioxus/examples/**`、`dioxus/Cargo.toml`、`dioxus/patches/**`、`dioxus/.github/**`、notes 文档、`deps-tauri3/{tao,wry,openharmony-ability}`。

## Capabilities

### New Capabilities

- `ohos-fork-menu`：muda OHOS 后端的结构化菜单能力（client 初始化/幂等、菜单项字段映射、图标字节校验、快照语义、事件与预定义动作、错误分类）。
- `ohos-fork-tray`：tray-icon OHOS 后端的状态栏托盘能力（client 初始化/幂等、图标 white/black 映射与不缩放降级、结构化托盘菜单、hover tips、事件与预定义动作、错误分类）。
- `ohos-fork-packaging`：两个 fork crate 的 Cargo 依赖、同仓 path 解析、host 可测纯层与 companion 同步/pin 约定。

## Impact

- 影响 fork 源码仓 `deps-eulogize/{muda,tray-icon}`（源码与 Cargo.toml）及 companion 镜像 `deps-tauri3/{muda,tray-icon}`；dioxus 仓仅新增本 openspec change。
- p1 → p2 交接：fork 公开 API 形状（`muda::{set_ohos_app, set_menu_open_handler, MenuOpenEvent, Menu::popup, Menu::refresh_menubar, set_menubar_visible, dispatch_menu_bridge_call, set_on_menu_change, send_menu_event, last_bridge_error, register_check_items, toggle_check_item, ContextMenu::ohos_menu_items}`、`tray_icon::{set_ohos_app, last_bridge_error}`）、`launch_ohos.rs` 初始化顺序与幂等约束、图标原始字节格式与校验、托盘 white/black 映射规则、状态栏尺寸不缩放降级语义、菜单快照语义、错误类型分类、事件 sender 注入方式、纯转换层模块名与函数签名（host UT 锚点）。
- p1 → p5 只读 pin：muda 0.19.1 / tray-icon 0.24.0 + companion 仓 `ljy9812/dioxus-ohos-deps` 子路径 `muda/`、`tray-icon/` + companion commit（p1 同步时记录）。
- 所有 cargo 门控在 `deps-tauri3/{muda,tray-icon}` 执行（同仓 path 依赖仅在 companion 布局可解析）。
