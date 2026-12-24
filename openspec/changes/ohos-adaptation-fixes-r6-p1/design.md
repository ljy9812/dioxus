# ohos-adaptation-fixes-r6-p1 设计文档

## Context

本 phase 对应 roadmap `ohos-adaptation-fixes-r6-master` 的 Phase 1：把 muda 0.19.1 / tray-icon 0.24.0 OHOS fork 的 OHOS 后端从旧 `Eulogizethesun/openharmony-ability` `ohdev-git` JSON/自由函数 API 重写为本地结构化 `plugin-menu`/`plugin-statusbar` API，抽出 host 可测的纯转换层，并同步到 companion 镜像 `deps-tauri3/{muda,tray-icon}`。

已核实的输入事实（源码核对）：

- fork 源码位于仓外 `D:\xuqiu\dioxus-ohos\deps-eulogize\{muda,tray-icon}`（本地无 `.git`）；本地结构化 API 位于 `D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability\crates\{ability,plugin-menu,plugin-statusbar}`。
- muda OHOS 现状：`src/platform_impl/ohos/mod.rs` 1787 行（含 900+ 行旧测试）、`icon.rs` 30 行；使用 `register_menu_event_sender`、`MenuSetMenubarRequest { json_data, window_id }`、`MenuPopupRequest { json_data, x, y, window_id }`、`MenuClient::set_menu_json`、`set_menu_client`、`serde_json`、`base64`；`encode_rgba_to_png` 用 `.unwrap()`；worker 线程 spawn 用 `.expect`；`CHECK_ITEMS`/`LAST_BRIDGE_ERROR`/`MENU_CHANGE_HANDLER` 锁用 `.unwrap()`；`MenuChild` 仅在 `platform_impl/ohos/mod.rs` 以 `#[cfg(target_env = "ohos")]` 存在（host 不可见）。
- tray-icon OHOS 现状：`src/platform_impl/ohos/mod.rs` 1776 行、`event.rs` 363 行、`icon.rs` 322 行；`set_ohos_app` 先 `OnceCell::set` 占位再 `StatusBarClient::new().expect(...)`/`MenuClient::new().expect(...)`，并自行 `app.register_plugin(StatusBarBridgePlugin/MenuBridgePlugin)` 与 `muda::set_menu_client(menu_client)`；`StatusBarAddRequest::from(&StatusBarItem)`；`MenuJsonItem`/`AboutMetadataJson`（`serde_json`）与 `StatusBarAboutMetadata`（插件已不存在）；`decode_icon_from_base64`；`build_item_options` 使用不存在的 `icon`/`selected_icon` 字段；`rebuild_menu_with_checked` 通过 JSON patch；`event.rs` 调 `register_icon_click_sender`/`register_menu_click_sender` 自由函数（插件已不存在）。
- 本地插件 API：`MenuClient::new(&app)`/`is_active()`/`set_click_sender`/`set_open_sender`/`set_menubar`/`popup`/`set_menubar_visible`/`execute_predefined`/`popup_commands`/`popup_menubar`；`MenuItemData { id, item_type, text, enabled, accelerator, accelerator_display_only, predefined_type, checked, icon: Option<Vec<u8>>, native_icon, submenu_items, about_metadata }`；`AboutMetadataData { name, version, short_version, authors, comments, copyright, license, website }`；`MenuClickEvent { menu_id, window_id }`、`MenuOpenEvent { window_id }`；`StatusBarClient::new(&app)`/`is_active()`/`set_event_sender`/`subscribe_events`/`add`/`remove`/`update_icon`/`update_menu`/`update_tips`/`execute_predefined`；`StatusBarAddRequest { white_icon, black_icon, icon_size, ability_name, title, height, module_name, loading_status, menu_groups, hover_tips }`；`StatusBarIcon { white, black, size }`；`StatusBarMenuItem { title, menu_code, sub_menu, menu_action, options }`；`StatusBarSubMenuItem { sub_title, menu_code, menu_action: StatusBarMenuAction, options }`；`StatusBarMenuAction { ability_name, module_name, menu_code, notify_only }`；`StatusBarMenuItemOptions { selected, icon_rgba, icon_width, icon_height }`；`StatusBarPredefinedRequest { action, about_metadata }`；`StatusBarClickEvent::{IconClick { click_type }, MenuClick { menu_code }}`。
- ArkTS 校验（`plugins/menu/src/main/ets/MenuPlugin.ets`、`plugins/statusbar/src/main/ets/*`）：菜单 `popup-items` 要求 items 为数组、`windowId` 为字符串、`x/y` 默认 0 且必须 finite；`resolveWindow`：`"main"`/`"0"` → 主窗，否则 `Number(windowId)` 数值，非数值抛 `No menu window '<windowId>'`；状态栏 `add-items`/`update-icon`：`iconSize` 为正整数，`whiteIcon`/`blackIcon` 至少一个有效字节数组，否则抛 `add: no valid icon data provided`/`update-icon: no valid icon data provided`；`hoverTips` 以 JS UTF-16 `.length` 判定，>128 静默忽略；`accelerator_matcher.ets` 对 `enabled === false` 跳过、`accelerator && acceleratorDisplayOnly !== true` 注册插件侧匹配。
- `packages/desktop/src/launch_ohos.rs`：`OHOS_APP.replace(ohos_app.clone())` 在 123 行；`ensure_bridge_plugin!` 探测 `registered_plugin` 后按需 `register_plugin`，已包含 `AppControlBridgePlugin`（~147-151）与 `MenuBridgePlugin`/`StatusBarBridgePlugin`（~215-233）；`menubar::init` 在 247 行、`trayicon::init` 在 248 行、`notification::init` 在 250 行；随后 `launch_virtual_dom_blocking`。
- 无 tokio：OHOS 启动路径无 tokio runtime；事件线程与异步调用只能 `std::thread` + `futures_executor::block_on`（`futures-executor 0.3`），禁止 tokio。
- 本地 `deps-tauri3` 不是 git 仓；同仓 path 依赖 `../muda`、`../openharmony-ability/...` 只在 companion 布局（`deps-tauri3/{muda,tray-icon}` 与 `deps-tauri3/openharmony-ability` 同级）可解析。Cargo 即使目标为 host 也会解析 manifest 中的 `[target.'cfg(target_env = "ohos")'.dependencies]` path 依赖，因此 `deps-eulogize` 内无法完成 cargo 门控。

## Goals / Non-Goals

Goals：

1. muda OHOS 后端仅使用本地结构化 `plugin-menu` API，`MenuItemData` 全字段映射（`icon` 原始 PNG 字节、`accelerator_display_only`、`predefined_type`、`about_metadata`、`submenu_items`）有 host UT；无 JSON/base64 残留；无旧 git 依赖。
2. tray-icon OHOS 后端仅使用本地结构化 `plugin-statusbar` API，`StatusBarIcon { white, black, size }` 映射、结构化 `StatusBarMenuItem` 转换、`AboutMetadataData`、事件 sender/映射有 host UT；white/black 映射与不缩放/必填校验降级语义写入注释与文档；`set_ohos_app` 幂等/重建语义明确且不 panic。
3. 快照语义、事件回传、预定义动作、错误分类（通道关闭/图标非法/参数非法/桥未就绪/调用失败/不支持）与既有桌面 API 形状兼容；`set_ohos_app` 与 `launch_ohos.rs` 的初始化契约文档化，不产生重复注册/双 client。
4. 纯转换层 host UT 覆盖边界/反例；`cargo check --target aarch64-unknown-linux-ohos`、clippy `-D warnings`、host `cargo test` 通过；生产 OHOS 路径无新增 `unwrap()/expect()/panic!`。
5. companion 同步内容与 pin 写入本设计并交接 p2/p5；不修改 `deps-tauri3/{tao,wry,openharmony-ability}`。

Non-Goals：

- 不修改 `dioxus/packages/**`、`dioxus/examples/**`、`dioxus/Cargo.toml`、`dioxus/patches/**`、`dioxus/.github/**`（p2/p5 负责）。
- 不修改 `deps-tauri3/{tao,wry,openharmony-ability}`。
- 不为 OHOS 新增不存在的菜单/托盘能力（如状态栏多级子菜单、禁用项、托盘位置 `rect()`、图标尺寸缩放）；只做显式降级/错误分类。
- 不保留旧 JSON/自由函数 API 兼容层。
- 不改 notes 文档。

## Decisions

### D1 Companion 布局、同步与 pin

- **唯一源码真源**：`D:\xuqiu\dioxus-ohos\deps-eulogize\{muda,tray-icon}`。p1 实现先改这里，再把两目录镜像到 `D:\xuqiu\dioxus-ohos\deps-tauri3\{muda,tray-icon}`（排除 `target/`、`Cargo.lock`、`.git/`、`*.swp`、`.botgate-gate/`）。两处内容必须逐文件一致（门控 `diff -r` 断言）。
- **所有 cargo 门控在 `deps-tauri3/{muda,tray-icon}` 执行**：同仓 path 依赖 `../muda`、`../openharmony-ability/crates/*` 仅在此布局可解析。`deps-eulogize` 只作为编辑源。
- **companion 仓布局**：`ljy9812/dioxus-ohos-deps` 根目录下新增 `muda/`、`tray-icon/`（与 `tao/`、`wry/`、`openharmony-ability/` 同级）。CI 通过既有 `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/`OHOS_DEPS_ARCHIVE_URL` 物化到 `ws/deps-tauri3`；p2 在两个 workflow 检查清单补 `muda/Cargo.toml`、`tray-icon/Cargo.toml`。p1 不修改 workflow。
- **pin（p1 → p5 只读）**：
  - muda：`0.19.1`，companion 子路径 `muda/`；
  - tray-icon：`0.24.0`，companion 子路径 `tray-icon/`；
  - companion commit：p1 同步落盘后记录的 `ljy9812/dioxus-ohos-deps` commit SHA（在实现时由同步步骤产出并回填到 `tasks.md` 勾选注记或 `design.md` 的 Pin 表；本设计先固定版本与路径字段，commit 字段标为「同步后回填」）。
  - 依赖基线：本地 `openharmony-ability` crates 为 path 依赖（不 pin 版本，由 companion 仓内 `openharmony-ability/` 决定）；p5 在 `patches/UPSTREAM_MATRIX.md` 记录 muda 0.19.1 / tray-icon 0.24.0 fork pin。
- p1 **不**修改 `deps-tauri3/{tao,wry,openharmony-ability}`、`dioxus` 源码/配置、notes。

**p1 同步 pin 表（实现后回填）**：

| 组件 | 版本 | companion 子路径 | 同步文件数 | 内容 pin（sha256，排除 `target/`、`.botgate-gate/`、`Cargo.lock`、`*.swp`） |
|---|---|---|---|---|
| muda | `0.19.1` | `muda/` | 65 | `235744ebd8c67cc59980adc9b56259ca9772f3d92d95335911d12de5bc1d9f6f` |
| tray-icon | `0.24.0` | `tray-icon/` | 37 | `b8a6f9757c81651d84caff71a3769190b312b8a46baa053006f60d8a8e73b0c1` |
| 合并 | — | `muda/` + `tray-icon/` | 102 | `4f5efeeaead975a60d000f998e8e2bbc795d7713441e8bcd197fd8fc29165081` |

- companion commit SHA：本地 `deps-tauri3` 不是 git 仓（无 `.git`），p1 无法在本地生成 `ljy9812/dioxus-ohos-deps` commit SHA；以表中**内容 pin** 固化同步结果（每个 crate 文件按路径排序逐行 `sha256sum` 再整体 `sha256sum`）。**同步已完成**（PM，2026-12-24）：`ljy9812/dioxus-ohos-deps` commit `e9f5969d4f6e0fefe2e6fcb5fcd8f0651fe54540`（`muda/` 65 文件 + `tray-icon/` 37 文件与上表一致，另同步 `tao/`、`wry/`、`openharmony-ability/` 全量源码，含 muda/tray-icon 依赖的 `plugin-menu`/`plugin-statusbar` 更新），可写入 `OHOS_DEPS_REF`。
- 同步一致性：`deps-eulogize/{muda,tray-icon}` 与 `deps-tauri3/{muda,tray-icon}` 的 `diff -r`（排除 `target/`、`Cargo.lock`、`.git/`、`*.swp`、`.botgate-gate/`）无差异；`deps-tauri3/{tao,wry,openharmony-ability}` 未改动（p1 只同步 `muda/`、`tray-icon/` 两目录）。

### D2 Cargo 依赖与 feature 语义

**`muda/Cargo.toml`**：

- `[features]` 保持不变：`default = ["libxdo", "gtk"]`、`libxdo = ["dep:libxdo"]`、`gtk = ["dep:gtk"]`、`common-controls-v6 = []`、`serde = ["dep:serde", "dpi/serde", "keyboard-types/serde"]`。
  - OHOS 语义：`libxdo`/`gtk` 的 optional deps 只存在于非 OHOS linux target 段（`cfg(all(any(target_os = "linux", ...), not(target_env = "ohos")))`），OHOS 上打开 feature 不引入任何依赖（惰性）；`common-controls-v6` 为空 feature；`serde` 仅影响可选 `serde` derive 与 `dpi`/`keyboard-types` 的 serde feature。p2 消费时建议 `default-features = false`（见 D7）。
- `[target.'cfg(target_env = "ohos")'.dependencies]` 改为：
  - `openharmony-ability = { path = "../openharmony-ability/crates/ability" }`
  - `openharmony-ability-plugin-menu = { path = "../openharmony-ability/crates/plugin-menu" }`
  - `futures-executor = "0.3"`
  - `png = "0.18"`
  - `log = "0.4"`
  - 移除：`serde`（OHOS target 段）、`serde_json`、`base64`、`png`（保留）、`openharmony-ability-plugin-menu` git 依赖（改为 path）、旧 `openharmony-ability` git 依赖（改为 path）。
- 在 `[dependencies]` 增加 `png = "0.18"`（`ohos_pure` 无条件编译，`encode_icon_png`/`decode_png_to_rgba` 在 host 与 OHOS 均可用；既有 macOS/OHOS target 段的 `png = "0.18"` 与常规依赖同版本合并）。既有 `image = { version = "0.25", features = ["png"] }` 保留。
- 普通依赖 `crossbeam-channel`、`keyboard-types`、`once_cell`、`thiserror`、`dpi` 不变；`serde` optional 依赖不变。
- 非 OHOS target 段（windows/macos/linux）不变。

**`tray-icon/Cargo.toml`**：

- `[dependencies]` 的 `muda` 改为同仓 path：`muda = { path = "../muda", version = "0.19.1", default-features = false }`。版本语义保持 0.19.1；不修改 dioxus 根 `Cargo.toml`，不加 `[patch.crates-io]`。
- `[features]` 保持不变：`default = ["libxdo", "gtk"]`、`libxdo = ["muda/libxdo"]`、`serde = ["muda/serde", "dep:serde"]`、`common-controls-v6 = ["muda/common-controls-v6"]`、`gtk = ["muda/gtk", "dep:libappindicator"]`。
  - OHOS 语义：`muda/libxdo`/`muda/gtk` 在 OHOS 上不引入依赖（muda 的对应 optional deps 仅非 OHOS linux）；`gtk` 的 `dep:libappindicator` 仅存在于非 OHOS linux target 段；`common-controls-v6` 透传为空 feature；`serde` 可选且 OHOS 后端不使用。
- `[target.'cfg(target_env = "ohos")'.dependencies]` 改为：
  - `openharmony-ability = { path = "../openharmony-ability/crates/ability" }`
  - `openharmony-ability-plugin-statusbar = { path = "../openharmony-ability/crates/plugin-statusbar" }`
  - `openharmony-ability-plugin-menu = { path = "../openharmony-ability/crates/plugin-menu" }`
  - `futures-executor = "0.3"`
  - `png = "0.18"`
  - `log = "0.4"`
  - 移除：`base64`、`serde`、`serde_json`、旧 git 依赖。
- 在 `[dependencies]` 增加 `png = "0.18"`（`ohos_pure` 无条件编译需要；与既有 macOS/OHOS target 段同版本合并）。
- 重写第 101-104 行的过时注释（原称「no [patch.crates-io]… consumer's workspace patch muda」），改为说明：muda 通过同仓 path 依赖解析（`../muda`），不再依赖消费者 workspace patch；不在此 manifest 加 `[patch.crates-io]`。
- 非 OHOS target 段不变。

### D3 muda 纯转换层 `muda::ohos_pure`

新增 `muda/src/ohos_pure.rs`，在 `src/lib.rs` 中以**无条件**私有 `mod ohos_pure;` 声明（host 与 OHOS 均编译；不依赖 `platform_impl`、不依赖 `MenuChild`、不依赖插件类型）。可见性最小化：`lib.rs` 仅 `pub use crate::ohos_pure::{OhosAboutMetadata, OhosError, OhosItemKind, OhosMenuItem, OhosPredefinedType};`（`MenuOpenEvent` 在 OHOS 导出段 re-export）；`OhosItemKind::as_str`/`OhosPredefinedType::as_str` 为 `pub`；下文纯层函数签名中的 `pub fn` 一律按 `pub(crate) fn` 落地（仅 crate 内平台层与模块内 `#[cfg(test)]` 使用，不属 p2 契约）。纯层可依赖 `crate::{AboutMetadata, PredefinedMenuItemType}`（两者均非平台 cfg）、`png`、`thiserror`、`log`。

类型与函数（全部 `pub`，除非注明）：

```rust
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OhosError {
    #[error("operation not supported on OpenHarmony: {0}")]
    NotSupported(String),
    #[error("invalid icon: {0}")]
    InvalidIcon(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("menu bridge unavailable: {0}")]
    BridgeUnavailable(String),
    #[error("menu bridge call failed: {0}")]
    BridgeCallFailed(String),
    #[error("menu bridge channel closed: {0}")]
    ChannelClosed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OhosItemKind { Item, Submenu, Predefined, Check, Icon }
impl OhosItemKind { pub fn as_str(self) -> &'static str } // "item"/"submenu"/"predefined"/"check"/"icon"

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OhosPredefinedType {
    Separator, Copy, Cut, Paste, SelectAll, Undo, Redo, Minimize, Maximize, Fullscreen,
    Hide, HideOthers, ShowAll, CloseWindow, Quit, About, Services, BringAllToFront, None,
}
impl OhosPredefinedType { pub fn as_str(self) -> &'static str }
// "separator","copy","cut","paste","selectAll","undo","redo","minimize","maximize",
// "fullscreen","hide","hideOthers","showAll","close","quit","about","services",
// "bringAllToFront","none"（与旧 to_menu_item_data 逐项一致）

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OhosAboutMetadata {
    pub name: Option<String>, pub version: Option<String>, pub short_version: Option<String>,
    pub authors: Option<Vec<String>>, pub comments: Option<String>,
    pub copyright: Option<String>, pub license: Option<String>, pub website: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OhosMenuItem {
    pub id: String, pub item_type: String, pub text: Option<String>, pub enabled: Option<bool>,
    pub accelerator: Option<String>, pub accelerator_display_only: Option<bool>,
    pub predefined_type: Option<String>, pub checked: Option<bool>,
    pub icon: Option<Vec<u8>>, pub native_icon: Option<String>,
    pub submenu_items: Option<Vec<OhosMenuItem>>, pub about_metadata: Option<OhosAboutMetadata>,
}

pub struct OhosItemSpec<'a> {
    pub id: &'a str,
    pub kind: OhosItemKind,
    pub text: &'a str,
    pub enabled: bool,
    pub accelerator: Option<&'a str>,
    pub predefined: Option<OhosPredefinedType>,
    pub checked: Option<bool>,
    pub icon: Option<(&'a [u8], u32, u32)>, // (rgba, width, height)
    pub native_icon: Option<&'a str>,
    pub submenu_items: Option<Vec<OhosMenuItem>>,
    pub about: Option<&'a AboutMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuOpenEvent { pub window_id: String }
```

函数契约：

- `pub fn build_menu_item(spec: OhosItemSpec<'_>) -> Result<OhosMenuItem, OhosError>`：
  - `item_type = spec.kind.as_str().to_string()`；`text = Some(spec.text.to_string())`；`enabled = Some(spec.enabled)`；`accelerator = spec.accelerator.map(str::to_string)`；`accelerator_display_only = accelerator_display_only(spec.accelerator)`；`predefined_type = spec.predefined.map(|p| p.as_str().to_string())`；
  - `checked = if spec.kind == OhosItemKind::Check { spec.checked.or(Some(false)) } else { None }`；
  - `icon = match spec.icon { Some((rgba, w, h)) => Some(encode_icon_png(rgba, w, h)?), None => None }`；
  - `native_icon = spec.native_icon.map(str::to_string)`；`submenu_items = spec.submenu_items`；
  - `about_metadata = if spec.predefined == Some(OhosPredefinedType::About) { spec.about.map(about_metadata_to_ohos) } else { None }`；
  - 失败只可能来自图标编码（`InvalidIcon`），无 panic。
- `pub fn about_metadata_to_ohos(meta: &AboutMetadata) -> OhosAboutMetadata`：逐字段克隆 `name/version/short_version/authors/comments/copyright/license/website`；丢弃 `website_label`/`credits`/`icon`（插件 `AboutMetadataData` 无对应字段，注释说明）。
- `pub(crate) fn predefined_type_from_muda(kind: &PredefinedMenuItemType) -> OhosPredefinedType`：19 个变体一一映射（`About(_)` → `About`）。
- `pub fn accelerator_display_only(_accelerator: Option<&str>) -> Option<bool>`：恒返回 `None`。依据：ArkTS `accelerator_matcher.ets` 仅当 `accelerator && acceleratorDisplayOnly !== true` 时注册插件侧匹配；`None` 与旧 JSON 省略该字段行为一致（插件侧匹配）；`Some(true)` 仅展示不匹配，muda OHOS 当前无「展示但不匹配」需求；返回 `None` 同时保留 `MenuItemData.accelerator_display_only` 字段映射（`None` 透传）。
- `pub fn validate_window_id(window_id: &str) -> Result<(), OhosError>`：空串 → `InvalidArgument("window_id must not be empty")`；`"main"` 或全部 ASCII 数字（`chars().all(|c| c.is_ascii_digit())`）→ `Ok`；否则 → `InvalidArgument(format!("invalid window_id '{window_id}': expected \"main\" or a numeric id"))`（与 ArkTS `resolveWindow` 语义对齐）。
- `pub fn validate_popup_position(x: Option<f64>, y: Option<f64>) -> Result<(), OhosError>`：`Some(v)` 且 `!v.is_finite()` → `InvalidArgument("popup position must be finite")`；`None`/有限值 → `Ok`。
- `pub fn validate_icon_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), OhosError>`：`width == 0 || height == 0` → `InvalidIcon("icon dimensions must be non-zero")`；`width.checked_mul(height).and_then(|p| p.checked_mul(4))` 为 `None` 或 `!= rgba.len()` → `InvalidIcon("rgba length ... does not match ...")`。
- `pub fn encode_icon_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, OhosError>`：先 `validate_icon_rgba`；用 `png::Encoder` 写 RGBA8（`set_color(ColorType::Rgba)`、`set_depth(BitDepth::Eight)`、`write_header`、`write_image_data`），任意 encoder 错误 → `InvalidIcon(format!("PNG encode failed: {e}"))`；返回 PNG 字节（签名 `89 50 4E 47 0D 0A 1A 0A`）。

纯层 `#[cfg(test)] mod tests` 覆盖 D9 与 Test Design 表所列用例。

### D4 muda OHOS 平台层

`src/platform_impl/ohos/mod.rs` 重写为「状态 + 平台调用」薄层；`src/platform_impl/ohos/icon.rs` 保留 `PlatformIcon { raw, width, height }` 与 `from_rgba` 校验（不变），不再承担 PNG 编码。

- **状态**：
  - `static MENU_CLIENT: Mutex<Option<MenuClient>> = Mutex::new(None);`（替换 `OnceCell`；锁一律 `unwrap_or_else(|p| p.into_inner())`）。
  - `static MENU_EVENT_THREAD_STARTED: AtomicBool`；`static CLICK_CHANNEL: Lazy<(Sender<MenuClickEvent>, Receiver<MenuClickEvent>)>`；`static OPEN_CHANNEL: Lazy<(Sender<MenuOpenEvent>, Receiver<MenuOpenEvent>)>`。
  - `static MENU_OPEN_HANDLER: RwLock<Option<Arc<dyn Fn(MenuOpenEvent) + Send + Sync>>>`。
  - `CHECK_ITEMS`、`LAST_BRIDGE_ERROR`、`MENU_CHANGE_HANDLER`、`MENU_CHANGE_PENDING` 保留（锁 poison-tolerant）。
- **`pub fn set_ohos_app(app: OpenHarmonyApp) -> crate::Result<()>`**（OHOS only）：
  1. 锁 `MENU_CLIENT`；若已有 client 且 `is_active()` → `log::warn!` 并返回 `Ok(())`（首注册保持权威，幂等不 panic）。
  2. 否则 `MenuClient::new(&app).map_err(|e| crate::Error::Ohos(OhosError::BridgeUnavailable(e.to_string())))?`。
  3. 启动事件线程（`MENU_EVENT_THREAD_STARTED.swap(true, AcqRel)` 守卫；`std::thread::Builder::new().name("muda-ohos-events").spawn(...)`；spawn 失败回滚 `MENU_EVENT_THREAD_STARTED=false` 并返回 `Err(OhosError::ChannelClosed(...).into())`）。线程体：`crossbeam_channel::select!` 监听 `CLICK_CHANNEL.1` 与 `OPEN_CHANNEL.1`；click → `emit_menu_click(&ev.menu_id)`；open → 克隆 `Arc` handler（释放读锁后）调用 `handler(MenuOpenEvent { window_id: ev.window_id })`；`None` 时 `log::debug!` 忽略。
  4. `client.set_click_sender(CLICK_CHANNEL.0.clone()).map_err(|e| OhosError::BridgeCallFailed(e.to_string()))?`；`client.set_open_sender(OPEN_CHANNEL.0.clone()).map_err(...)?`。
  5. 存入 `MENU_CLIENT`，返回 `Ok(())`。任一步失败都不写入 client（状态保持「未初始化」），后续调用可重试。
  - 不注册 plugin（由 `launch_ohos.rs` 的 `ensure_bridge_plugin!` 负责）；不创建第二个 client。
- **`pub fn menu_client() -> crate::Result<MenuClient>`**（OHOS only，供 p2 复用同一 client 做 `popup_commands`/`popup_menubar`/`execute_predefined`/`is_menubar_visible`）：锁内取 client；`None` 或 `!is_active()` → `Err(OhosError::BridgeUnavailable("muda OHOS menu client is not initialized").into())`；否则 `Ok(client.clone())`（`MenuClient: Clone`）。
- **`fn require_client(op: &str) -> crate::Result<MenuClient>`**：`menu_client()` 失败时 `record_bridge_error(op, &e)` 并返回该错误。
- **`fn with_menu_client(op: &str, f: impl FnOnce(&MenuClient))`**（worker 侧）：取 `menu_client()`，失败记录 `LAST_BRIDGE_ERROR` 并 `log::error!`，不 panic。
- **worker 线程**：`menu_bridge_worker_tx() -> Result<&'static Sender<MenuBridgeCommand>, OhosError>`；首次调用 `Builder::new().name("menu-bridge").spawn(...)`，spawn 失败返回 `Err(ChannelClosed("failed to spawn menu-bridge worker thread: ..."))`（不再 `.expect`）。`dispatch_menu_bridge_call(f) -> crate::Result<()>`：`send` 失败 → `Err(ChannelClosed("menu bridge worker channel closed").into())`；成功 `Ok(())`。`notify_menu_change()` 内部调用 `dispatch_menu_bridge_call` 并 `log::warn!` 失败（不 panic）。
- **事件发射**：`pub fn emit_menu_click(menu_id: &str)`：若 `CHECK_ITEMS` 含该 id → `toggle_check_item(menu_id)`（内部翻转 Arc 并 `MenuEvent::send`）；否则 `MenuEvent::send(MenuEvent { id: MenuId::new(menu_id.to_string()) })`。`pub fn send_menu_event(menu_id: String)` 调 `emit_menu_click(&menu_id)`（tray-icon 托盘菜单点击入口）。
- **`pub fn set_menu_open_handler<F: Fn(MenuOpenEvent) + Send + Sync + 'static>(handler: Option<F>)`**（OHOS only）：写入 `MENU_OPEN_HANDLER`（`Some(Arc::new(handler))` / `None`）。
- **`Menu` / `MenuChild` 转换**：
  - 新增 `fn to_ohos_items(children: &[Rc<RefCell<MenuChild>>]) -> crate::Result<Vec<OhosMenuItem>>`：逐 child `to_ohos_item`；`to_ohos_item(&MenuChild) -> crate::Result<OhosMenuItem>`：按 `item_type`/`predefined_item_type`/`checked`/`icon`/`native_icon`/`children` 组装 `OhosItemSpec`（`icon` 传 `(&i.inner.raw, i.inner.width, i.inner.height)`；`submenu_items = children.map(to_ohos_items)?`），调 `build_menu_item`。
  - `pub fn Menu::to_ohos_items(&self) -> crate::Result<Vec<OhosMenuItem>>`（对 `self.children`）；`Menu::to_menu_items(&self) -> Vec<MenuItemData>` 保留为 `self.to_ohos_items().map(|v| v.into_iter().map(MenuItemData::from).collect()).unwrap_or_default()`（兼容既有 p2/文档；失败时 log warn）。
  - `impl From<OhosMenuItem> for openharmony_ability_plugin_menu::MenuItemData`（在 `platform_impl/ohos/mod.rs`，OHOS cfg）：逐字段映射（`icon` 原样 `Vec<u8>`；`submenu_items` 递归 `map(Into::into)`；`about_metadata` 映射到 `AboutMetadataData`）。
  - `Menu::popup(&self, x: Option<f64>, y: Option<f64>, window_id: &str) -> crate::Result<()>`：`let client = require_client("popup")?;` `validate_window_id(window_id)?`；`validate_popup_position(x, y)?`；`collect_check_items(&self.children)`；`let items = self.to_ohos_items()?`；`if items.is_empty() { return Ok(()); }`（空 items 不派发，ArkTS `popup-items` 空数组无可见菜单且无意义）；`dispatch_menu_bridge_call(move || with_menu_client("popup", |c| { if let Err(e) = futures_executor::block_on(c.popup(MenuPopupRequest { items: items.into_iter().map(MenuItemData::from).collect(), x, y, window_id: window_id.to_string() })) { record_bridge_error("popup", &e); } }))`。
  - `MenuChild::popup(&self, x, y, window_id) -> crate::Result<()>`：`self.children` 为 `Some` 时走同一 `dispatch_popup(children, x, y, window_id)`，`None` 时 `Ok(())`。
  - `Menu::refresh_menubar(&self, window_id: &str) -> crate::Result<()>`：`require_client("set_menubar")?`；`validate_window_id(window_id)?`；`collect_check_items(&self.children)`；`let items = self.to_ohos_items()?`（空允许：清空 menubar）；`dispatch_menu_bridge_call` 调 `client.set_menubar(MenuSetMenubarRequest { items, window_id })`。
  - `pub fn set_menubar_visible(visible: bool, window_id: &str) -> crate::Result<()>`：`require_client("set_menubar_visible")?`；`validate_window_id(window_id)?`；`dispatch_menu_bridge_call` 调 `client.set_menubar_visible(MenuSetVisibleRequest { visible, window_id })`。
- **移除**：`set_menu_client`、`set_menu_json`、`Menu::to_json`、`MenuChild::to_json`、`ContextMenu::ohos_context_menu`（trait 方法）、`platform_impl/mod.rs` 与 `lib.rs` 的对应 re-export、旧 `menu_event_receiver`（改为内部 channel）。`Menu::to_menu_items` 保留（返回 `Vec<MenuItemData>`）。旧 OHOS 测试（JSON/base64/`MenuItemData` 字符串化）全部删除，替换为 `ohos_pure` 测试；平台层不写需 `block_on`/client 的 host 不可运行测试。
- **新增 trait 方法**（`src/lib.rs` `ContextMenu`）：
  ```rust
  #[cfg(target_env = "ohos")]
  fn ohos_menu_items(&self) -> crate::Result<Vec<crate::ohos_pure::OhosMenuItem>>;
  ```
  `Menu` 与 `Submenu` 实现（`Submenu` 通过 `self.inner.borrow().children` → `to_ohos_items`）；无需 `MenuClient`，tray-icon 可在任何阶段调用（用于托盘菜单转换）。`ContextMenu` 是 crate 内封闭 trait（仅 `Menu`/`Submenu` 实现），不提供默认方法，两个实现必须显式实现。
- **`crate::Error`**（`src/error.rs`）：`#[cfg(target_env = "ohos")] #[error(transparent)] Ohos(#[from] crate::ohos_pure::OhosError)`，删除 `OhosBridgeError(String)`。`#[non_exhaustive]` 保留。
- **lib.rs 导出**：无条件私有 `mod ohos_pure;` + 无条件 `pub use crate::ohos_pure::{OhosAboutMetadata, OhosError, OhosItemKind, OhosMenuItem, OhosPredefinedType};`（其余纯层函数 `pub(crate)`）。OHOS 段（`#[cfg(target_env = "ohos")]`）导出：`set_ohos_app`、`menu_client`、`set_menu_open_handler`、`send_menu_event`、`dispatch_menu_bridge_call`、`set_menubar_visible`、`set_on_menu_change`、`last_bridge_error`、`register_check_items`、`toggle_check_item`、`MenuOpenEvent`（re-export `ohos_pure::MenuOpenEvent`）。删除 `set_menu_client`/`set_menu_json` 导出。`last_bridge_error` 返回 `Option<String>`（last-wins 格式化 `"{op}: {err}"`），保持既有签名避免 p2 改动；同步错误分类通过 `crate::Error::Ohos(OhosError::...)` 暴露。
- **`register_check_items`**（`src/menu.rs` 现有 `Menu::register_check_items` + `impl ContextMenu for Menu` 中调用）保留；`collect_check_items` 改 poison-tolerant；`toggle_check_item` 锁 poison-tolerant，保持返回 `Option<bool>` 并发送 `MenuEvent`。
- **快照语义（文档化）**：菜单对象只保存 Rust 侧结构；`popup`/`refresh_menubar` 把当前树快照转换为 `MenuItemData` 列表发送给 ArkTS，ArkTS 不持有 muda 对象引用；修改菜单项（`set_text`/`set_enabled`/`set_checked`/`set_icon`/增删）后必须再次 `popup` 或 `refresh_menubar` 才在界面生效。`notify_menu_change` 仅通知 embedder 刷新，不自动重推（与 p2 约定一致，注释写入 `Menu::popup`/`refresh_menubar`/`MenuChild` 与 crate 文档）。
- **无 tokio**：仅 `std::thread` + `futures_executor::block_on` + `crossbeam_channel::select!`（已在依赖中）；不引入 tokio/futures-timer。
- **无 panic 面**：生产 OHOS 代码（`src/ohos_pure.rs` 非 test 部分、`src/platform_impl/ohos/{mod.rs,icon.rs}`、`src/error.rs`、`src/lib.rs` OHOS 段）不得出现 `.unwrap()`/`.expect(`/`panic!`/`todo!`/`unimplemented!`/数组越界索引；锁一律 poison-tolerant；线程 spawn 返回 `Result`。

### D5 tray-icon 纯转换层 `tray_icon::ohos_pure`

新增 `tray-icon/src/ohos_pure.rs`，`src/lib.rs` 无条件私有 `mod ohos_pure;`。可见性最小化：`lib.rs` 仅 `pub use crate::ohos_pure::TrayOhosError;`（`crate::Error::Ohos` 公开变体需要）；其余纯层类型与函数一律 `pub(crate)`（下文 `pub fn` 按 `pub(crate) fn` 落地；p2 不消费纯层，`set_checked_in_groups` 亦为 `pub(crate)`）。`statusbar_client()` 返回类型 `StatusBarClient` 由 `lib.rs` 在 `#[cfg(target_env = "ohos")]` 下 `pub use openharmony_ability_plugin_statusbar::StatusBarClient;` re-export 供 p2 命名。可依赖 `crate::{QuickOperationConfig, TrayIconEvent, TrayIconId, MouseButton, MouseButtonState, Rect}`、`crate::dpi::PhysicalPosition`、`muda::{OhosMenuItem, OhosAboutMetadata}`、`png`、`log`、`thiserror`、`std`。不依赖 `platform_impl` 或插件类型。

```rust
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TrayOhosError {
    #[error("operation not supported on OpenHarmony: {0}")]
    NotSupported(String),
    #[error("invalid icon: {0}")]
    InvalidIcon(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("status bar bridge unavailable: {0}")]
    BridgeUnavailable(String),
    #[error("status bar bridge call failed: {0}")]
    BridgeCallFailed(String),
    #[error("status bar bridge channel closed: {0}")]
    ChannelClosed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarIcon { pub white: Option<Vec<u8>>, pub black: Option<Vec<u8>>, pub size: u32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PureQuickOperation {
    pub ability_name: String, pub title: String, pub height: u32,
    pub module_name: Option<String>, pub loading_status: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarMenuAction {
    pub ability_name: String, pub module_name: Option<String>,
    pub menu_code: Option<String>, pub notify_only: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarMenuItemOptions {
    pub selected: Option<bool>, pub icon_rgba: Option<Vec<u8>>,
    pub icon_width: Option<u32>, pub icon_height: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarSubMenuItem {
    pub sub_title: String, pub menu_code: Option<String>,
    pub menu_action: PureStatusBarMenuAction,
    pub options: Option<PureStatusBarMenuItemOptions>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarMenuItem {
    pub title: String, pub menu_code: Option<String>,
    pub sub_menu: Option<Vec<PureStatusBarSubMenuItem>>,
    pub menu_action: Option<PureStatusBarMenuAction>,
    pub options: Option<PureStatusBarMenuItemOptions>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PureStatusBarAddRequest {
    pub white_icon: Option<Vec<u8>>, pub black_icon: Option<Vec<u8>>, pub icon_size: u32,
    pub ability_name: String, pub title: String, pub height: u32,
    pub module_name: Option<String>, pub loading_status: Option<bool>,
    pub menu_groups: Option<Vec<Vec<PureStatusBarMenuItem>>>, pub hover_tips: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredefinedActionKind { Execute, WarnNoOp, Ignore }
```

函数契约：

- `pub fn status_bar_icon_from_rgba(rgba: &[u8], width: u32, height: u32, is_template: bool) -> Result<PureStatusBarIcon, TrayOhosError>`：
  - 校验：`width == 0 || height == 0` 或 `width*height*4 != rgba.len()`（checked）→ `InvalidIcon`。
  - `const MAX_STATUS_BAR_ICON_EDGE: u32 = 256;` `size = width.min(height).min(256)`；若 `width != size || height != size` → `scale_rgba(rgba, width, height, size, size)`（最近邻：`src_x = (dst_x as f32 * src_w as f32 / dst_w as f32) as u32`，同 y），否则 `rgba.to_vec()`。
  - 模板：`white = Some(to_monochrome(&scaled, 255))`、`black = Some(to_monochrome(&scaled, 0))`；非模板：`white = Some(scaled.clone())`、`black = Some(scaled)`；`size` 写入。`to_monochrome`：`const ALPHA_THRESHOLD: u8 = 128;` alpha < 128 → `[0,0,0,0]`，否则 `[color,color,color,255]`。
  - 注释保留原 `MAX_STATUS_BAR_ICON_EDGE` 说明（ArkTS 侧按密度缩放 PixelMap；不在此做 24vp 固定缩放）。
- `pub fn validate_hover_tips(tips: &str) -> Result<(), TrayOhosError>`：`tips.encode_utf16().count() <= 128` → `Ok`，否则 `InvalidArgument("hover tips exceed 128 UTF-16 code units")`。依据 ArkTS `hoverTips.length > 128` 静默忽略（JS `.length` 为 UTF-16 码元数）。空串由调用方归一为 `None`（不调用 update_tips）。
- `pub fn strip_mnemonics(text: &str) -> String`：单个 `&` 丢弃（标记下一字符为助记符），`&&` → 单个 `&`；其他字符原样。
- `pub fn is_separator(item: &OhosMenuItem) -> bool`：`item.item_type == "separator" || (item.item_type == "predefined" && item.predefined_type.as_deref() == Some("separator"))`。
- `pub fn split_menu_groups(items: Vec<OhosMenuItem>) -> Vec<Vec<PureStatusBarMenuItem>>`：按分隔符切组；连续/首尾分隔符不产生空组；空输入 → 空 `Vec`；组内元素经 `menu_item_to_status_bar_item`。
- `pub fn menu_item_to_status_bar_item(item: OhosMenuItem) -> PureStatusBarMenuItem`：
  - `submenu`：`title = strip_mnemonics(text.unwrap_or_default())`、`menu_code = None`、`sub_menu = Some(children.filter(!is_separator).map(...))`、`menu_action = None`、`options = None`；子项：`sub_title = strip_mnemonics(child.text)`、`menu_code = Some(child.id)`、`menu_action = PureStatusBarMenuAction { ability_name: "", module_name: None, menu_code: Some(child.id), notify_only: Some(true) }`、`options = build_item_options(child.item_type, child.checked, child.icon)`；嵌套子菜单（child.item_type == "submenu"）降级为叶子（丢弃其子项），由 `menu_has_nested_submenu` 触发一次 warn。
  - 其他：`title = strip_mnemonics(text)`、`menu_code = Some(id)`、`sub_menu = None`、`menu_action = Some(PureStatusBarMenuAction { ability_name: "", module_name: None, menu_code: Some(id), notify_only: Some(true) })`、`options = build_item_options(item_type, checked, icon)`。
  - `predefined_type` 不写入菜单项（仅进入元数据映射）。
- `pub fn build_item_options(item_type: &str, checked: Option<bool>, icon_png: Option<&[u8]>) -> Option<PureStatusBarMenuItemOptions>`：
  - `selected = if item_type == "check" { checked } else { None }`；
  - `icon`：仅 `item_type == "icon"` 且 `icon_png` 为 `Some(bytes)` 时 `decode_png_to_rgba(bytes)`：成功 → `(Some(rgba), Some(w), Some(h))`；失败 → `log::warn!` 并 `(None, None, None)`；
  - `selected.is_some() || icon_rgba.is_some()` → `Some(PureStatusBarMenuItemOptions { selected, icon_rgba, icon_width, icon_height })`，否则 `None`。
- `pub fn decode_png_to_rgba(png_bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), TrayOhosError>`：`png::Decoder` → `read_info` → `output_buffer_size`（`None` → `InvalidIcon`）→ `next_frame`；`ColorType::Rgba` → 截取 `buffer_size()` 拷贝；`ColorType::Rgb` → 每 3 字节追加 `255`；其他 color type → `Err(InvalidIcon("unsupported PNG color type: ..."))`；decoder 错误 → `InvalidIcon(...)`。
- `pub fn remap_menu_codes_to_indices(groups: &mut [Vec<PureStatusBarMenuItem>]) -> Vec<String>`：遍历组→项→子项；凡 `menu_code` 为 `Some(original)` 的项按访问顺序分配 `"0","1",...`，把 `menu_code` 与 `menu_action.menu_code`（子项另含 `sub.menu_action.menu_code`）改为序号，`flat_ids.push(original)`；返回 `flat_ids`。重复原始 id 各自占一个序号（不合并、不报错，文档说明）。
- `pub fn collect_menu_metadata(items: &[OhosMenuItem]) -> (HashMap<String, String>, HashMap<String, OhosAboutMetadata>)`：递归遍历（含 `submenu_items`）；`item_type == "predefined"` 且 `predefined_type == Some(pt)`：`pt != "separator"` → `predefined_map.insert(id, pt)`；`pt == "about"` 且 `about_metadata == Some(meta)` → `about_map.insert(id, meta)`；分隔符不进入 `predefined_map`。不触发日志（纯函数）。
- `pub fn menu_has_disabled_items(items: &[OhosMenuItem]) -> bool`：任一（递归）`enabled == Some(false)` 且非分隔符 → `true`（平台层据此一次性 `log::warn!`）。
- `pub fn menu_has_nested_submenu(items: &[OhosMenuItem]) -> bool`：任一组内（递归）`item_type == "submenu"` 的子项中存在 `item_type == "submenu"` → `true`（平台层一次性 warn）。
- `pub fn translate_menu_code(raw_code: &str, flat_ids: &[String]) -> String`：`flat_ids.is_empty()` → `raw_code.to_string()`；`raw_code.parse::<usize>()` 且 `idx < flat_ids.len()` → `flat_ids[idx].clone()`；否则 `raw_code.to_string()`。
- `pub fn predefined_action_kind(predefined_type: &str) -> PredefinedActionKind`：
  - `Execute`：`"minimize" | "hide" | "maximize" | "close" | "fullscreen" | "about" | "quit" | "copy" | "cut" | "paste" | "selectAll" | "undo" | "redo" | "showAll" | "bringAllToFront"`；
  - `WarnNoOp`：`"hideOthers" | "services"`（macOS-only，无 OHOS 对应，warn 一次）；
  - `Ignore`：其余（`"separator"`、`"none"`、未知字符串）。
- `pub fn quick_operation_from_attrs(config: Option<&QuickOperationConfig>, title: Option<&str>) -> PureQuickOperation`：`Some(cfg)` → `ability_name = cfg.ability_name.clone()`、`title = if cfg.title.is_empty() { title.unwrap_or_default().to_string() } else { cfg.title.clone() }`、`height = cfg.height`、`module_name = cfg.module_name.clone()`、`loading_status = cfg.loading_status`；`None` → `ability_name = String::new()`、`title = title.unwrap_or_default().to_string()`、`height = 200`、`module_name = None`、`loading_status = None`。
- `pub fn build_add_request(icon: &PureStatusBarIcon, quick_operation: PureQuickOperation, menu_groups: Option<Vec<Vec<PureStatusBarMenuItem>>>, hover_tips: Option<String>) -> Result<PureStatusBarAddRequest, TrayOhosError>`：
  - `icon.size == 0` → `InvalidIcon("icon size must be non-zero")`；
  - `white`/`black` 均 `None` → `InvalidIcon("add: no valid icon data provided")`；若某侧为 `Some(v)` 且 `v.is_empty()` → 视为该侧无效（`InvalidIcon`）；两侧都无效 → 同上错误（对齐 ArkTS 至少一侧有效）；
  - `hover_tips`：`Some("")` → `None`；`Some(t)` → `validate_hover_tips(&t)?`；
  - 返回 `PureStatusBarAddRequest`（字段与插件 `StatusBarAddRequest` 一一对应）。
- `pub fn build_icon_update(icon: &PureStatusBarIcon) -> Result<PureStatusBarIcon, TrayOhosError>`：校验规则同 `build_add_request` 的图标部分（供 `update_icon`）。
- `pub fn icon_click_button(click_type: &str) -> MouseButton`：`"rightClick"` → `MouseButton::Right`；其他（含 `"leftClick"`、`"middleClick"`、未知）→ `MouseButton::Left`（`log::debug!` 记录未知值，由平台层调用时记录或纯层内记录均可，设计定为纯层内 `log::debug!`）。
- `pub fn tray_click_event(tray_id: TrayIconId, button: MouseButton) -> TrayIconEvent`：`TrayIconEvent::Click { id: tray_id, position: PhysicalPosition::new(0.0, 0.0), rect: Rect::default(), button, button_state: MouseButtonState::Up }`（StatusBar 回调无坐标/按下态；见 event 模块头注释）。

### D6 tray-icon OHOS 平台层

文件合并为 `src/platform_impl/ohos/mod.rs`（状态、client、TrayIcon、worker）+ `event.rs`（事件线程、预定义执行、菜单重建）+ `icon.rs`（保留 `PlatformIcon` + `from_rgba`，`icon_to_status_bar_icon` 改调 `ohos_pure::status_bar_icon_from_rgba`）。`platform_impl/mod.rs` 的 OHOS re-export 更新为 `set_ohos_app`、`send_icon_click`、`last_bridge_error`。

- **状态**：
  - `static STATUSBAR_CLIENT: Mutex<Option<StatusBarClient>> = Mutex::new(None);`（替换 `OnceCell`）。
  - `static EVENT_THREAD_STARTED: AtomicBool`；`static EVENT_CHANNEL: Lazy<(Sender<StatusBarClickEvent>, Receiver<StatusBarClickEvent>)>`（单通道替换 ICON/MENU 双通道）。
  - `static TRAY_VISIBLE: AtomicBool`、`static TRAY_ID: RwLock<Option<TrayIconId>>`、`static MENU_METADATA: Lazy<Mutex<MenuMetadata>>`（字段改为 `predefined_map: HashMap<String, String>`、`about_metadata: HashMap<String, OhosAboutMetadata>`、`flat_ids: Vec<String>`、`menu_groups: Option<Vec<Vec<PureStatusBarMenuItem>>>`——保存**未重映射**的原始 id 版本（`menu_code` 为原始 id），替换 `menu_json: Option<String>`；发送与重建前克隆并 `remap_menu_codes_to_indices` 生成发送 groups 与 `flat_ids`）。
  - `static LAST_BRIDGE_ERROR: Mutex<Option<String>>`、`WARNED_DISABLED_ITEMS`、`WARNED_NESTED_SUBMENU` 保留；锁 poison-tolerant。
- **`pub fn set_ohos_app(app: OpenHarmonyApp) -> crate::Result<()>`**：
  1. 锁 `STATUSBAR_CLIENT`；已有且 `is_active()` → `log::warn!` 返回 `Ok(())`。
  2. `StatusBarClient::new(&app).map_err(|e| Error::Ohos(TrayOhosError::BridgeUnavailable(e.to_string())))?`。
  3. 启动事件转发线程（`EVENT_THREAD_STARTED.swap(true, AcqRel)`；spawn 失败回滚并返回 `Err(Error::Ohos(TrayOhosError::ChannelClosed(...)))`；线程名 `"tray-ohos-events"`）。
  4. `client.set_event_sender(EVENT_CHANNEL.0.clone()).map_err(|e| Error::Ohos(TrayOhosError::BridgeCallFailed(e.to_string())))?`。
  5. 存 client，返回 `Ok(())`。
  - **不注册任何 plugin**（`launch_ohos.rs` 的 `ensure_bridge_plugin!` 已注册 `MenuBridgePlugin`/`StatusBarBridgePlugin`）；**不创建 `MenuClient`**、不调用 `muda::set_ohos_app`（muda 与 tray-icon 的 `set_ohos_app` 相互独立，由 p2 分别调用；tray-icon 托盘菜单转换只用 `muda::ContextMenu::ohos_menu_items`，不需要 muda client）。
- **`pub fn statusbar_client() -> crate::Result<StatusBarClient>`**（内部 `fn require_client(op)` + 公开 `pub fn statusbar_client()`，OHOS only，供 p2/测试复用；未初始化或 `!is_active()` → `BridgeUnavailable("tray-icon OHOS status bar client is not initialized")`）。
- **worker 线程**：`"tray-bridge"` 与 `dispatch_bridge_call(f) -> crate::Result<()>`：spawn 失败 → `Err(ChannelClosed("failed to spawn tray-bridge worker thread: ...").into())`；`send` 失败 → `Err(ChannelClosed(...).into())`。返回 `Result` 的 `TrayIcon` 方法（`new`/`set_icon`/`set_tooltip`/`set_visible`/`set_icon_as_template`/`set_icon_with_as_template`）本地校验、`require_client` 或 dispatch 失败时返回 `Err` 且不派发；返回 `()` 的方法（`set_menu`/`set_title`/`set_quick_operation`）在 `require_client`/dispatch 失败时 `record_bridge_error` + `log::warn!`（不 panic）；worker 内 bridge 调用失败 `record_bridge_error`（`LAST_BRIDGE_ERROR`，`last_bridge_error() -> Option<String>` 保留）。`tray_icon::last_bridge_error() -> Option<Error>` 映射为 `Error::Ohos(TrayOhosError::BridgeCallFailed(msg))`。
- **`TrayIcon::new(id, attrs) -> crate::Result<Self>`**：
  1. 单托盘守卫：`TRAY_VISIBLE.load(Acquire)` → `Err(Error::Ohos(TrayOhosError::NotSupported("only one statusbar tray per ability".to_string())))`。
  2. 保留 `temp_dir_path`/`menu_on_left_click`/`menu_on_right_click` 的 `log::warn!`（一次/每次创建；文案保留）。
  3. `if let Some(menu) = attrs.menu.as_ref().and_then(|m| m.as_menu()) { muda::register_check_items(menu); }`。
  4. 菜单转换（见下）：`raw_groups = split_menu_groups(items)`（原始 id，未重映射）、`(predefined_map, about_metadata) = collect_menu_metadata(&items)`；克隆 `raw_groups` 并 `remap_menu_codes_to_indices` 得发送 groups 与 `flat_ids`；向 `MENU_METADATA` 写入 `menu_groups: Some(raw_groups)`、`predefined_map`、`about_metadata`、`flat_ids`；菜单含禁用项 → `warn_disabled_item_once`；含嵌套子菜单 → `warn_nested_submenu_once`。
  5. `let item = build_item_from_attrs(&attrs)?;`（`Error::OsError(io::Error::new(InvalidData, "No icon provided"))` 保留；图标非法 → `Error::Ohos(InvalidIcon(...))`；tooltip 非法 → `Error::Ohos(InvalidArgument(...))`）。`let request = PureStatusBarAddRequest → StatusBarAddRequest`。
  6. `dispatch_bridge_call(move || with_statusbar_client("add", |client| { let _ = block_on(client.remove(StatusBarRemoveRequest {})) (warn on Err); if let Err(e) = block_on(client.add(request)) { record_bridge_error("add", &e); } }))?`（预 add 的 best-effort remove 保留）。
  7. `event::register_tray_id(id)`；事件转发线程由 `set_ohos_app` 启动并复用同一 `EVENT_CHANNEL`（`TrayIcon::new` 不启动线程；因第 6 步已要求 `set_ohos_app` 成功，线程必已启动）；`TRAY_VISIBLE.store(true, Release)`；返回 `Ok(Self { attrs: RefCell::new(attrs), is_visible: RefCell::new(true) })`。
  - 注意：若 `new` 在 `set_ohos_app` 之前调用，`require_client("add")` 失败 → 返回 `Err(BridgeUnavailable)`（不置 `TRAY_VISIBLE`）；`new` 仅在 `set_ohos_app` 成功之后可成功。
- **`TrayIcon::set_icon(&mut self, icon: Option<Icon>) -> crate::Result<()>`**：
  - `Some(i)`：`icon_to_status_bar_icon(&i.inner, attrs.icon_is_template)`（纯层 `status_bar_icon_from_rgba`，失败 → `Error::Ohos(InvalidIcon)`）；`StatusBarUpdateIconRequest::from(StatusBarIcon { white, black, size })`；`require_client("update_icon")?`；dispatch `client.update_icon(request)`；成功后 `attrs.icon = Some(i)`。
  - `None`：**不发送空图标**（ArkTS `update-icon` 在无有效字节时抛 `update-icon: no valid icon data provided`）。返回 `Err(Error::Ohos(TrayOhosError::NotSupported("set_icon(None) cannot clear statusbar icon pixels; use set_visible(false) to hide the tray".to_string())))`；**不修改** `attrs.icon` 与 `attrs.icon_is_template`（避免后续 `set_title`/`set_quick_operation`/`set_icon_as_template` 重建失效）；不派发。
  - 注释更新：说明 OHOS 语义差异与替代 `set_visible(false)`。
- **`TrayIcon::set_menu(&mut self, menu: Option<Box<dyn ContextMenu>>)`**：
  - `Some(m)`：`if let Some(menu) = m.as_menu() { muda::register_check_items(menu); }`；`let items = match m.ohos_menu_items() { Ok(items) => items, Err(e) => { log::warn!("set_menu: failed to convert OHOS menu: {e}"); return; } };`（转换失败保留现有菜单与 `MENU_METADATA`，不派发）；`(predefined_map, about_metadata) = collect_menu_metadata(&items)`；`let raw_groups = split_menu_groups(items)`（原始 id）；`let mut send_groups = raw_groups.clone(); let flat_ids = remap_menu_codes_to_indices(&mut send_groups)`；更新 `MENU_METADATA`（`predefined_map`/`about_metadata`/`flat_ids`/`menu_groups: Some(raw_groups)`）；`if menu_has_disabled_items` warn；`if menu_has_nested_submenu` warn；`dispatch_bridge_call` 调 `with_statusbar_client("update_menu", |client| { block_on(client.update_menu(StatusBarUpdateMenuRequest { menu_groups: send_groups.into_iter().map(...).collect() })) })`（空 groups 也派发以清空；`require_client`/dispatch 失败 → `record_bridge_error` + `log::warn!`，方法返回 `()`）；派发成功后 `attrs.menu = Some(m)`。
  - `None`：清空 `MENU_METADATA` 四个字段；dispatch `update_menu` with `menu_groups: vec![]`；`attrs.menu = None`。
- **`TrayIcon::set_tooltip(&mut self, tooltip: Option<S>) -> crate::Result<()>`**：`tips = tooltip.map(|s| s.as_ref().to_string()).filter(|s| !s.is_empty())`；`Some(t)` → `validate_hover_tips(&t)?`（UTF-16 ≤128，否则 `Error::Ohos(InvalidArgument(...))`，不派发、不改 attrs）；`require_client("update_tips")?`；dispatch `client.update_tips(StatusBarUpdateTipsRequest { tips: t })`；`attrs.tooltip = tips`。`None`/空串：不派发（ArkTS 无 clear-tips 语义；`hover_tips` 在 add 重建时按 `attrs.tooltip` 省略），`attrs.tooltip = None`。
- **`TrayIcon::set_title` / `set_quick_operation` / `set_icon_as_template` / `set_icon_with_as_template`**：保留现有「可见时 remove+add 重建、`build_item_from_attrs` 失败（无图标）时 warn 并保留现有项」语义；重建使用 `build_item_from_attrs(&attrs)` → `StatusBarAddRequest::from(&item)`；`set_title`/`set_quick_operation` 返回 `()`，`require_client`/dispatch 失败时 `record_bridge_error` + `log::warn!`；`set_icon_as_template` 值未变直接 `Ok(())`，无图标时 warn 并返回 `Ok(())`；`set_icon_with_as_template(icon, is_template)`：`icon` 为 `None` 时与 `set_icon(None)` 一致返回 `Err(Error::Ohos(TrayOhosError::NotSupported(...)))` 且**不修改** `attrs.icon_is_template`、不派发；`Some(icon)` 时先置 `attrs.icon_is_template = is_template` 再走 `set_icon(Some(icon))`。
- **`TrayIcon::set_visible(visible)`**：`true` 且当前不可见 → `require_client("set_visible add")?`、`build_item_from_attrs(&attrs)?`、dispatch `client.add(request)`、置 `is_visible=true`、`TRAY_VISIBLE=true`；`false` 且当前可见 → dispatch `client.remove(StatusBarRemoveRequest {})`、置 `is_visible=false`、`TRAY_VISIBLE=false`；其他 no-op `Ok(())`。
- **`set_temp_dir_path`**：保留 warn（文案改为「icons are transferred through the bridge, not written to disk」——移除 base64 字样）。
- **`rect()`**：返回 `None`（注释保留）。
- **`Drop`**：可见时 dispatch `remove` 并置 `TRAY_VISIBLE=false`（不 unregister handler，插件生命周期管理）。
- **事件转发线程**（`event.rs`）：
  - `start_event_forward_thread() -> crate::Result<()>`：`EVENT_THREAD_STARTED.swap(true, AcqRel)`；spawn 失败回滚 + `Err(ChannelClosed)`；线程循环 `for ev in &EVENT_CHANNEL.1`：
    - `StatusBarClickEvent::IconClick { click_type }` → `TrayIconEvent::send(tray_click_event(get_current_tray_id(), icon_click_button(&click_type)))`；
    - `StatusBarClickEvent::MenuClick { menu_code }` → 读 `MENU_METADATA` 快照：`code = translate_menu_code(&menu_code, &flat_ids)`；若 `predefined_map.get(&code)` 为 `Some(pt)` → `execute_predefined_action(pt, about_metadata.get(&code).cloned())`；否则若 `muda::toggle_check_item(&code)` 返回 `Some(checked)` → `rebuild_menu_with_checked(&code, checked)`；否则 `muda::send_menu_event(code)`。
  - `execute_predefined_action(predefined_type: &str, about_metadata: Option<OhosAboutMetadata>)`：`predefined_action_kind`：`Execute` → `require_client("execute_predefined")` 成功则 dispatch `client.execute_predefined(StatusBarPredefinedRequest { action: predefined_type.to_string(), about_metadata: about_metadata.map(Into::into) })`（`AboutMetadataData`）；`WarnNoOp` → `log::warn!`；`Ignore` → `log::debug!`。
  - `rebuild_menu_with_checked(id: &str, checked: bool)`：`MENU_METADATA.menu_groups` 保存的是**未重映射**（原始 id）groups 克隆；取该克隆（`None` → 返回）；纯层 `set_checked_in_groups(&mut groups, id, checked) -> bool`（遍历顶层项与子项，匹配 `menu_code == Some(id)` 时把 `options.selected = Some(checked)`，命中返回 true；未命中返回 false）；命中 → `let mut send_groups = groups.clone(); let new_flat_ids = remap_menu_codes_to_indices(&mut send_groups)`，更新 `MENU_METADATA.flat_ids = new_flat_ids`，dispatch `client.update_menu(StatusBarUpdateMenuRequest { menu_groups: send_groups... })`（**结构化，无 JSON**）；未命中 → `log::debug!`。`MENU_METADATA.menu_groups` 始终保持原始 id 版本不被就地重映射。
  - `send_icon_click(click_type: String)`（`pub`，lib.rs `#[doc(hidden)]` re-export）：`let _ = EVENT_CHANNEL.0.send(StatusBarClickEvent::IconClick { click_type });`。
- **`build_item_from_attrs(attrs) -> crate::Result<PureStatusBarAddRequest>`**：
  - `let icon = attrs.icon.as_ref().ok_or_else(|| Error::OsError(io::Error::new(io::ErrorKind::InvalidData, "No icon provided")))?;`
  - `let status_bar_icon = ohos_pure::status_bar_icon_from_rgba(&icon.inner.rgba, icon.inner.width, icon.inner.height, attrs.icon_is_template)?;`
  - `let quick_operation = quick_operation_from_attrs(attrs.quick_operation.as_ref(), attrs.title.as_deref());`
  - `let menu_groups = MENU_METADATA.lock() 中 menu_groups 克隆 → let mut g = ...; remap_menu_codes_to_indices(&mut g); g.filter(|g| !g.is_empty())`（`MENU_METADATA` 由 `new` 第 4 步或 `set_menu` 写入，保证发送 groups 与 `flat_ids` 同源；此处不重复调用 `ohos_menu_items`）。
  - `let hover_tips = attrs.tooltip.clone().filter(|s| !s.is_empty());`
  - `build_add_request(&status_bar_icon, quick_operation, menu_groups, hover_tips)` → 映射到 `crate::Error`。
  - `impl From<PureStatusBarAddRequest> for StatusBarAddRequest`（platform_impl，OHOS cfg）逐字段转换，`menu_groups` 映射 `PureStatusBarMenuItem → StatusBarMenuItem`。
- **`crate::Error`**（`src/error.rs`）：OHOS 变体合并为 `#[cfg(target_env = "ohos")] #[error(transparent)] Ohos(#[from] crate::ohos_pure::TrayOhosError)`；删除 `OhosError(String)` 与 `Unsupported(String)`。`#[non_exhaustive]` 保留。
- **lib.rs**：`set_ohos_app(app) -> crate::Result<()>`（签名从 `()` 改为 `Result<()>`；p2 调用处 `?` 传播）；`last_bridge_error() -> Option<Error>`（映射 `Error::Ohos(TrayOhosError::BridgeCallFailed)`）；新增 `#[cfg(target_env = "ohos")] pub fn statusbar_client() -> crate::Result<StatusBarClient>`（公开，供 p2 复用同一 client，避免创建双 client）并 `#[cfg(target_env = "ohos")] pub use openharmony_ability_plugin_statusbar::StatusBarClient;`；`mod ohos_pure;` 私有模块 + `pub use crate::ohos_pure::TrayOhosError;`。`set_icon`/`set_tooltip`/`set_menu`/`set_visible` 等公开方法签名不变。
- **无 tokio / 无 panic**：同 D4；`event.rs` 线程体使用 `for ev in &EVENT_CHANNEL.1`；所有锁 poison-tolerant；`unwrap`/`expect` 清零（生产代码）。

### D7 初始化顺序、幂等与 p1 → p2 交接契约

**launch_ohos.rs 顺序（p2 实现，p1 只定义契约）**：

1. 现有 `setup_ohos_runtime`/`OHOS_APP.replace(ohos_app.clone())`（123 行）之后。
2. `ensure_bridge_plugin!` 注册 `AppControlBridgePlugin`、`MenuBridgePlugin`、`StatusBarBridgePlugin` 等（现有 215-233 行，探测 `registered_plugin` 后仅注册未注册者；**p2 不得重复注册**，也不得删除这两项）。
3. 在 `menubar::init`/`trayicon::init` 调用位置（现有 247-248 行，根窗口创建之前）：
   ```rust
   muda::set_ohos_app(ohos_app.clone()).map_err(...)?;
   tray_icon::set_ohos_app(ohos_app).map_err(...)?;
   ```
   （两者相互独立、可任意先后；都在 plugin 注册之后、任何 `Menu::popup`/`refresh_menubar`/`TrayIcon::new` 之前）。失败以 `?` 中止启动（错误可观测），不得静默吞掉。
4. `menubar::init`/`trayicon::init`/`notification::init`（250 行）保留或由 p2 按 Route A 调整；`launch_virtual_dom_blocking` 不变。

**幂等与重建**：

- 同一活跃会话内重复 `set_ohos_app`：`log::warn!` + `Ok(())`，首个 client 保持权威；不重建、不重复注入 sender、不 panic。
- 会话关闭（`AbilityDestroyed` → `client.is_active() == false`）后再次 `set_ohos_app(new_app)`：重建 client、重新注入 sender（`set_click_sender`/`set_open_sender`/`set_event_sender`）、事件线程已启动则复用（sender 指向同一 channel，旧 channel 继续有效），存新 client。
- 失败（插件未注册/无活跃 bridge session）：返回 `Err(Error::Ohos(OhosError::BridgeUnavailable(...)))` / `Err(Error::Ohos(TrayOhosError::BridgeUnavailable(...)))`，不写入状态，后续可重试；不 panic。
- 禁止双 client：muda 持有唯一 `MenuClient`（通过 `muda::menu_client()` 克隆共享）；tray-icon 持有唯一 `StatusBarClient`（通过 `tray_icon::statusbar_client()` 克隆共享）；p2 不得自行 `MenuClient::new`/`StatusBarClient::new`，也不得 `register_plugin` 这两个插件。

**p1 → p2 公开 API 契约（OHOS target）**：

- muda：`pub use` 既有 `Menu`、`MenuItem`、`Submenu`、`PredefinedMenuItem`、`CheckMenuItem`、`IconMenuItem`、`Icon`、`NativeIcon`、`AboutMetadata`、`MenuId`、`MenuEvent`、`MenuEvent::receiver/set_event_handler/send`、`ContextMenu`（含 `ohos_menu_items`）、`Menu::new/add_menu_item/remove/items/register_check_items/to_menu_items/to_ohos_items/popup/refresh_menubar`、`MenuChild::popup`、`set_ohos_app`、`menu_client`、`set_menu_open_handler`、`send_menu_event`、`dispatch_menu_bridge_call`、`set_menubar_visible`、`set_on_menu_change`、`last_bridge_error`、`register_check_items`、`toggle_check_item`、`MenuOpenEvent`、re-export 类型 `OhosError`/`OhosMenuItem`/`OhosItemKind`/`OhosPredefinedType`/`OhosAboutMetadata`（纯层函数 `build_menu_item`/`encode_icon_png`/`validate_*`/`accelerator_display_only`/`about_metadata_to_ohos` 为 `pub(crate)`，不属 p2 契约）。
- tray-icon：`pub use` 既有 `TrayIcon`、`TrayIconBuilder`、`TrayIconAttributes`、`TrayIconEvent`（`receiver/set_event_handler/send`、`Click`）、`MouseButton`、`MouseButtonState`、`Rect`、`TrayIconId`、`Icon`、`BadIcon`、`QuickOperationConfig`、`menu` 模块、`dpi`、`set_ohos_app`、`last_bridge_error`、`statusbar_client`、`TrayOhosError`、`StatusBarClient`（re-export；纯层类型 `PureStatusBar*`/`PredefinedActionKind` 与转换函数 `status_bar_icon_from_rgba`/`validate_hover_tips`/`strip_mnemonics`/`is_separator`/`split_menu_groups`/`menu_item_to_status_bar_item`/`build_item_options`/`decode_png_to_rgba`/`remap_menu_codes_to_indices`/`collect_menu_metadata`/`menu_has_disabled_items`/`menu_has_nested_submenu`/`translate_menu_code`/`predefined_action_kind`/`quick_operation_from_attrs`/`build_add_request`/`build_icon_update`/`icon_click_button`/`tray_click_event`/`set_checked_in_groups` 均为 `pub(crate)`，不属 p2 契约）。
- 事件 sender 注入方式：muda 事件线程拥有 `CLICK_CHANNEL`/`OPEN_CHANNEL`，`set_ohos_app` 内通过 `MenuClient::set_click_sender`/`set_open_sender` 注入；tray-icon 事件线程拥有 `EVENT_CHANNEL`，`set_ohos_app` 内通过 `StatusBarClient::set_event_sender` 注入。p2 不接触 sender。
- 图标原始字节格式与校验：muda 菜单项 `icon` 为 PNG 编码的原始字节（RGBA8，由 `encode_icon_png` 从 `PlatformIcon { raw, width, height }` 编码；维度/长度非法 → `OhosError::InvalidIcon`，`popup`/`refresh_menubar` 同步返回 `Err`，不派发）。tray-icon 托盘图标为 RGBA 原始像素，经 `status_bar_icon_from_rgba` 生成 white/black/size；托盘菜单图标字节为 PNG，解码失败 warn 并省略图标。
- 托盘 white/black 映射规则：`is_template == true` → `white = to_monochrome(scaled, 255)`、`black = to_monochrome(scaled, 0)`（alpha ≥ 128 不透明，否则透明；RGB 置为 255/0）；`is_template == false` → `white = black = scaled`。`size = min(width, height, 256)`，最近邻缩放；OHOS 不做 24vp 固定缩放（ArkTS 按密度缩放），不缩放语义在注释/文档记录。
- 状态栏尺寸/不缩放降级语义：同上；`StatusBarMenuItemOptions.icon_rgba` 为菜单图标解码后的 RGBA（不缩放），`icon_width`/`icon_height` 为解码尺寸；`rect()` 恒 `None`；`set_icon(None)` 返回 `NotSupported`；状态栏菜单项无 `enabled` 字段（禁用项仍可点击，warn 一次）；子菜单仅一级（嵌套降级为叶子，warn 一次）。
- 菜单快照语义：`popup`/`refresh_menubar` 每次发送当前树快照；修改后需重新调用；ArkTS 不持有 muda 对象；`notify_menu_change` 只通知 embedder。
- 错误类型分类：muda `crate::Error::Ohos(OhosError::{NotSupported, InvalidIcon, InvalidArgument, BridgeUnavailable, BridgeCallFailed, ChannelClosed})`；tray-icon `crate::Error::Ohos(TrayOhosError::{...同六类...})`；`last_bridge_error()` 返回 `Option<String>`（muda）/`Option<Error>`（tray-icon，`Ohos(BridgeCallFailed(msg))`）。
- `accelerator_display_only`：纯层恒 `None`（插件侧匹配）；`MenuItemData.accelerator_display_only` 透传 `None`。

### D8 错误分类与触发点汇总

| 错误类别 | muda 触发点 | tray-icon 触发点 |
|---|---|---|
| `NotSupported` | `ContextMenu` 无 OHOS 菜单（不适用）/未来能力 | `TrayIcon::new` 第二个托盘；`set_icon(None)`；`set_icon_with_as_template(None, ..)` |
| `InvalidIcon` | `encode_icon_png` 维度/长度非法、PNG 编码失败；`popup`/`refresh_menubar`/`to_ohos_items` 传播 | `status_bar_icon_from_rgba` 维度/长度非法；`build_add_request`/`build_icon_update` 无有效图标/`size == 0`；`decode_png_to_rgba`（托盘菜单图标解码失败为 warn+省略，不返回错误） |
| `InvalidArgument` | `validate_window_id`、`validate_popup_position` | `validate_hover_tips`（>128 UTF-16 单元） |
| `BridgeUnavailable` | `set_ohos_app` 的 `MenuClient::new` 失败（插件未注册/会话关闭）；`menu_client()` 未初始化或 `!is_active()` | `set_ohos_app` 的 `StatusBarClient::new` 失败；`statusbar_client()` 未初始化或 `!is_active()` |
| `BridgeCallFailed` | `set_click_sender`/`set_open_sender` 失败；worker 记录的桥调用失败进入 `last_bridge_error` 字符串 | `set_event_sender` 失败；worker 记录的桥调用失败进入 `last_bridge_error` |
| `ChannelClosed` | 事件线程 spawn 失败；worker 线程 spawn/发送失败 | 事件线程 spawn 失败；worker 线程 spawn/发送失败 |

`Display` 文案前缀固定为上述 `#[error(...)]` 文案；测试断言 `variant` 与关键子串（如 `"menu bridge unavailable"`、`"invalid icon"`、`"only one statusbar tray per ability"`、`"add: no valid icon data provided"`）。

### D9 测试策略、覆盖率与门控

- **Host UT 位置**：`muda/src/ohos_pure.rs` 内 `#[cfg(test)] mod tests`；`tray-icon/src/ohos_pure.rs` 内 `#[cfg(test)] mod tests`。不写依赖 OHOS target 或 `block_on(client)` 的 UT（平台层用 `cargo check --target aarch64-unknown-linux-ohos` 编译门控 + 真机 p5 验证）。
- **运行目录**：所有 cargo 命令在 `D:\xuqiu\dioxus-ohos\deps-tauri3\{muda,tray-icon}` 执行（先完成 D1 同步）。命令前 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 且 `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；同一时刻只跑一条 cargo 命令。
- **门控命令**：
  - `cargo test -p muda`（在 `deps-tauri3/muda`，host）
  - `cargo test -p tray-icon`（在 `deps-tauri3/tray-icon`，host）
  - `cargo clippy -p muda --all-targets -- -D warnings`、`cargo clippy -p tray-icon --all-targets -- -D warnings`（host）
  - `cargo check -p muda --target aarch64-unknown-linux-ohos`、`cargo check -p tray-icon --target aarch64-unknown-linux-ohos`（需 env.ps1 与 `DIOXUS_OHOS_ABILITY_SRC`；验证结构化插件依赖与 OHOS 平台层编译）
  - `cargo clippy -p muda --target aarch64-unknown-linux-ohos -- -D warnings`、`cargo clippy -p tray-icon --target aarch64-unknown-linux-ohos -- -D warnings`（若工具链可用）
  - 覆盖率：基线 `0ad02b914`；host 可插桩增量行（`ohos_pure.rs`、`error.rs`、`lib.rs` OHOS 导出段）≥80%；`cargo llvm-cov` 或等价工具记录。
  - 同步一致性：`diff -r deps-eulogize/muda deps-tauri3/muda`（排除 `target/`、`Cargo.lock`）无差异；tray-icon 同。
  - 静态守卫：对 `muda/src/ohos_pure.rs`（非 test 段）、`muda/src/platform_impl/ohos/*.rs`、`tray-icon/src/ohos_pure.rs`（非 test 段）、`tray-icon/src/platform_impl/ohos/*.rs` 扫描 `.unwrap(`、`.expect(`、`panic!(`、`todo!(`、`unimplemented!(`，生产段零命中（测试模块内允许）。
  - 依赖守卫：`muda/Cargo.toml`、`tray-icon/Cargo.toml` OHOS target 段无 `git =`、`serde_json`、`base64`；`tray-icon` 的 `muda` 为 `path = "../muda"` 且 `version = "0.19.1"`、`default-features = false`。
- **覆盖率目标**：`muda/src/ohos_pure.rs` 与 `tray-icon/src/ohos_pure.rs` 的每个 `pub fn` 至少 1 个正常用例 + 1 个边界/反例用例；错误枚举每个变体至少 1 个触发用例；常量集（`OhosPredefinedType` 19 项、`OhosItemKind` 5 项、`predefined_action_kind` 15/2/Ignore 类、`strip_mnemonics` 三种模式、alpha 阈值 127/128、UTF-16 128/129、尺寸 256 边界）正反覆盖。
- **对抗性审查**（实现后）：逐条反驳映射/错误/注释声明：空字节图标、非 PNG/WebP 字节、零维图标、重复菜单 id、about metadata 缺字段、window id `"0"`/`"main"`/`"abc"`/空、坐标 `NaN`/`Infinity`/`None`、tooltip 空串/128/129/多字节 emoji、sender 断开（`ChannelClosed`）、多级子菜单、禁用项、分隔符首尾/连续、空菜单、`set_icon(None)`、`set_menu(None)`、嵌套 submenu 图标解码失败、`flat_ids` 越界/非数字回退。

### D10 注释一致性核对清单

实现完成后逐条核对并修正注释/文档（不得保留失实声明）：

1. `muda/src/platform_impl/ohos/mod.rs` 文件头与 `Menu::popup`/`refresh_menubar`：删除 JSON/base64/`set_menu_json`/`register_menu_event_sender` 描述；写明快照语义、worker FIFO、无 tokio、`MenuOpenEvent` 处理。
2. `muda/src/lib.rs` OHOS 段：`set_menu_client`/`set_menu_json` 文档删除；`set_ohos_app` 文档写明初始化顺序（plugin 已注册、launch_ohos 调用时机）、幂等/重建、`BridgeUnavailable`。
3. `muda/src/error.rs`：OHOS 变体注释改为 `Ohos(OhosError)` 分类说明。
4. `muda/Cargo.toml`：OHOS target 段注释（如存在）说明本地 path 依赖；无 `serde_json`/`base64`/git 残留。
5. `tray-icon/src/platform_impl/ohos/mod.rs` 文件头与 `set_ohos_app`：删除 `OHOS_APP`/双 `OnceCell`/`.expect` 说明；写明不注册 plugin、不建 MenuClient、与 `muda::set_ohos_app` 独立、幂等/重建；`set_icon` 注释写明 `None` 返回 `NotSupported` 且推荐 `set_visible(false)`；`set_temp_dir_path` 删除 base64 字样。
6. `tray-icon/src/platform_impl/ohos/icon.rs`：删除 `RefCell`/`icon_to_status_bar_icon` 旧注释；保留 `MAX_STATUS_BAR_ICON_EDGE` 与密度缩放说明、white/black 映射规则。
7. `tray-icon/src/platform_impl/ohos/event.rs` 文件头：保留 OHOS StatusBar 回调限制（无双击/悬停/坐标/中键/按下态）；删除 `register_icon_click_sender`/`register_menu_click_sender`/双通道描述；写明单通道与结构化重建。
8. `tray-icon/src/lib.rs`：`set_ohos_app` 文档由「first registration authoritative, duplicate warns」改为「active client 幂等；inactive（AbilityDestroyed）重建；失败返回 BridgeUnavailable」；`TrayIcon::set_icon`（约 526-528 行）OHOS 文档由「`None` clears the icon pixels but keeps the entry」改为「`None` 返回 `NotSupported` 错误，保留现有图标与 `icon_is_template` 不变，不派发；隐藏托盘请用 `set_visible(false)`」；`set_icon_with_as_template` 的 `None` 行为文档同 `set_icon(None)`（返回 `Err(NotSupported)` 且不改模板状态）；`last_bridge_error` 返回类型说明更新；`QuickOperationConfig` 注释保留；`TrayIconAttributes` 中 OHOS 平台说明核对（`menu_on_left_click`/`menu_on_right_click`/`temp_dir_path`/`icon_is_template` 与实现一致）。
9. `tray-icon/Cargo.toml` 第 101-104 行注释重写为同仓 path 方案说明。
10. `tray-icon/src/error.rs`：OHOS 变体注释与 `TrayOhosError` 分类一致。
11. `muda/src/ohos_pure.rs` / `tray-icon/src/ohos_pure.rs` 模块头：说明「host 可测纯层、不含平台调用、与 `platform_impl/ohos` 的边界」。
12. `ContextMenu::ohos_menu_items` 文档：替代 `ohos_context_menu`，返回结构化条目，图标为 PNG 字节，失败分类。

### D11 文件粒度规划

| 文件 | 目标行数（含测试） | 说明 |
|---|---|---|
| `muda/src/ohos_pure.rs` | ≤ 900（非 test ≤ 450） | 类型 + 函数 + `#[cfg(test)] mod tests`；若超 1000 行，测试拆到 `muda/tests/ohos_pure.rs`（集成测试，仅用 `pub` API） |
| `muda/src/platform_impl/ohos/mod.rs` | ≤ 1000（非 test ≤ 950） | 状态、client、worker、Menu/MenuChild 转换、事件线程；无旧 JSON 测试；若超 1000，事件线程拆 `event.rs` |
| `muda/src/platform_impl/ohos/icon.rs` | ≤ 40 | 保留 `PlatformIcon`/`from_rgba` |
| `muda/src/lib.rs` / `error.rs` / `menu.rs` / `platform_impl/mod.rs` | 增量 ≤ 80 行/文件 | 导出、trait 方法、error 变体 |
| `tray-icon/src/ohos_pure.rs` | ≤ 950（非 test ≤ 500） | 类型 + 函数 + `#[cfg(test)] mod tests`；超限拆 `tray-icon/tests/ohos_pure.rs` |
| `tray-icon/src/platform_impl/ohos/mod.rs` | ≤ 800 | 状态、client、TrayIcon 方法、worker、`build_item_from_attrs` |
| `tray-icon/src/platform_impl/ohos/event.rs` | ≤ 250 | 事件线程、预定义执行、`rebuild_menu_with_checked`、`send_icon_click` |
| `tray-icon/src/platform_impl/ohos/icon.rs` | ≤ 80 | `PlatformIcon`/`from_rgba` + 调纯层 |
| `tray-icon/src/lib.rs` / `error.rs` / `platform_impl/mod.rs` | 增量 ≤ 60 行/文件 | 导出、error 变体 |
| `muda/Cargo.toml` / `tray-icon/Cargo.toml` | 仅目标段 | D2 |

单函数 ≤ 150 行；平均文件 ≤ 600 行；单文件上限 2000 行（硬约束 ≤ 1000 行/文件为设计目标，超限必须拆分）。

实现备注：`tray-icon/src/lib.rs` 增量约 100 行（D10 要求的公开文档重写 + `set_ohos_app -> Result<()>`/`statusbar_client`/`last_bridge_error` 导出 + `#[derive(Default)]` 修正），超过本表 ≤60 行目标，但文件总行数 <1000 硬上限；其余文件均在预算内（tray platform mod 711 ≤800、event 205 ≤250、icon 65 ≤80、muda platform mod 949 ≤1000、tray ohos_pure 非 test 段 626 ≤950、muda ohos_pure 非 test 段 384 ≤900）。

## Risks & Trade-offs

1. **host 无法执行平台分支**：`platform_impl/ohos` 的 bridge 调用无法在 host 运行；缓解：逻辑全量下沉到 `ohos_pure`（host UT 覆盖），平台层只做调用与错误映射；OHOS target `cargo check` 编译门控；真机验证留 p5。
2. **插件错误文案耦合**：`BridgeUnavailable` 依赖插件错误字符串（`"MenuBridgePlugin is not registered..."`、`"StatusBarBridgePlugin is not registered..."`、`"…session has been closed"`）；缓解：`set_ohos_app` 在 `new` 失败时统一映射 `BridgeUnavailable`（文案保留插件原文），`menu_client()`/`statusbar_client()` 用 `is_active()` 判定而非解析字符串。
3. **错误枚举变更影响 p2**：muda `OhosBridgeError(String)` → `Ohos(OhosError)`；tray-icon `OhosError(String)`/`Unsupported(String)` → `Ohos(TrayOhosError)`。p2 尚未消费 fork OHOS API（桌面 target 用 crates.io 版本），影响限于 p2 新代码按本设计编写。
4. **`set_ohos_app` 签名变更**（tray-icon `()` → `Result<()>`，muda 新增）：p2 调用需 `?` 传播；设计已在 D7 明确。
5. **`MenuClient::is_active()` 在 AbilityDestroyed 后**：重建时若 `app` 已切换新会话，`MenuClient::new(&app)` 绑定新 session；事件线程 sender 指向的 channel 不变，旧事件丢弃（sender 被新 client 替换）。若重建发生在旧事件线程未退出时，旧 sender 的 `send` 返回 `Err`（channel 仍存活，不会 panic）。
6. **`MenuClient`/`StatusBarClient` 在 worker 线程 `block_on` 可能死锁主线程**：沿用既有规则——桥调用只在 worker/事件线程执行，绝不在 ArkTS/NAPI 回调主线程 `block_on`；注释与文档保留该警告。
7. **companion 同步漂移**：`deps-eulogize` 与 `deps-tauri3` 两份拷贝；缓解：同步为 tasks.md 独立任务 + `diff -r` 门控 + 设计固定「唯一真源」；commit pin 同步后回填。
8. **`png` 在 host 可用**：两 crate 的 `[dependencies]` 直接包含 `png = "0.18"`（与既有 macOS/OHOS target 段同版本合并），`ohos_pure` 无条件编译与 host UT 均可用；若版本解析冲突，固定 `0.18`。
9. **`status_bar_icon_from_rgba` 内存开销**：256×256×4 = 256 KiB ×2（模板双图）/×1（非模板共享）；沿用既有上限。
10. **`menu_groups` 保存原始 id 版本**：`rebuild_menu_with_checked` 需按原始 id 匹配后再重映射；若不慎保存重映射后的 groups，check 点击无法匹配 → 测试断言 `flat_ids` 与重建后 `menu_code` 一致。
11. **`MenuChild` 仅 OHOS cfg**：纯层不引用 `MenuChild`，以 `OhosItemSpec`/`OhosMenuItem` 为边界；`to_ohos_items` 在平台层实现，host 不可测（由纯层 `build_menu_item` UT 覆盖映射规则，平台层仅字段搬运）。
12. **重复菜单 id**：转换不改 id、不报错；`flat_ids` 按序保留重复项，`translate_menu_code` 按序号回查，首次匹配即用；文档说明调用方应保证 id 唯一（与 muda 桌面语义一致）。

## Test Design

### 测试策略

- 纯转换层 host UT（`ohos_pure.rs` 内 `#[cfg(test)] mod tests`）覆盖：字段映射、常量集、校验边界、图标编解码往返、菜单分组/重映射/助记符/元数据/预定义分类、事件映射、错误分类、`build_add_request`/`build_icon_update` 规则。
- 平台层通过 `cargo check --target aarch64-unknown-linux-ohos`（muda、tray-icon）与 clippy `-D warnings` 验证编译与 lint；不写 host 不可运行测试。
- 静态守卫（无 panic 面、无 JSON/base64、Cargo 依赖形状）与同步 `diff -r` 作为门控。
- 测试命名描述场景（如 `predefined_about_attaches_metadata`、`hover_tips_129_utf16_units_rejected`），不使用 `test_xxx` 前缀。

### Spec → Test 映射表

| Spec Scenario | Test（文件::函数） | 具体期望值（含来源） |
|---|---|---|
| menu/初始化/首次调用绑定活跃客户端并注入事件 sender | 平台层代码审查 + `cargo check --target aarch64-unknown-linux-ohos` | `set_ohos_app` 返回 `Result<()>`；`MenuClient::new(&app)` 成功后调用 `set_click_sender`/`set_open_sender` 注入 `CLICK_CHANNEL`/`OPEN_CHANNEL` sender 并存入 `MENU_CLIENT`；`menu_client()` 返回 `Ok`；无 `register_plugin` 调用（grep 守卫 0 命中） |
| menu/初始化/活跃会话内重复调用幂等 | 平台层代码审查（`set_ohos_app` 分支）+ `cargo check` | 已有 client 且 `is_active()==true` 时 `log::warn!` 后 `return Ok(())`；不再调用 `MenuClient::new`/`set_click_sender`/`set_open_sender`（审查断言） |
| menu/初始化/会话关闭后重新调用重建客户端 | 平台层代码审查 + `cargo check` | `is_active()==false` 时走 `MenuClient::new(&new_app)` → 重新注入 click/open sender → 覆盖 `MENU_CLIENT`；`menu_client()` 返回新 client（审查断言） |
| menu/初始化/插件未注册时返回分类错误且不 panic | 平台层代码审查 + `cargo check` | `MenuClient::new` 失败映射 `Err(Error::Ohos(OhosError::BridgeUnavailable(e.to_string())))`，不写入 `MENU_CLIENT`，`menu_client()` 仍返回 `BridgeUnavailable`，无 `unwrap`/`expect`/`panic!`（来源：plugin-menu `MenuClient::new` 错误文案 `"MenuBridgePlugin is not registered on this OpenHarmonyApp"` / `"Menu bridge session has been closed"`） |
| menu/菜单项映射/普通菜单项字段映射 | `ohos_pure.rs::regular_item_maps_all_base_fields` | `build_menu_item(OhosItemSpec{ id:"open", kind:Item, text:"Open", enabled:true, accelerator:Some("Ctrl+O"), .. })` → `id=="open"`、`item_type=="item"`、`text==Some("Open")`、`enabled==Some(true)`、`accelerator==Some("Ctrl+O")`、`accelerator_display_only==None`、`predefined_type==None`、`checked==None`、`icon==None`、`native_icon==None`、`submenu_items==None`、`about_metadata==None`（来源：旧 `to_menu_item_data` + D3） |
| menu/菜单项映射/勾选项映射 checked | `ohos_pure.rs::check_item_maps_checked_state` | `kind:Check, checked:Some(true)` → `item_type=="check"`、`checked==Some(true)`；`checked:None` → `checked==Some(false)`；非 Check 传 `checked:Some(true)` → `checked==None`（来源：旧 `self.checked.as_ref().map(...)` + D3 守卫） |
| menu/菜单项映射/子菜单递归映射 | `ohos_pure.rs::submenu_maps_children_recursively` | `kind:Submenu, submenu_items:Some(vec![child])` → `item_type=="submenu"`、`submenu_items.len()==1`、`submenu_items[0].id=="child"`、`submenu_items[0].item_type=="item"`（来源：旧 `submenu_items` 映射） |
| menu/菜单项映射/预定义项映射全部 19 种类型字符串 | `ohos_pure.rs::predefined_type_as_str_covers_all_19` | 逐项断言：`Separator→"separator"`、`Copy→"copy"`、`Cut→"cut"`、`Paste→"paste"`、`SelectAll→"selectAll"`、`Undo→"undo"`、`Redo→"redo"`、`Minimize→"minimize"`、`Maximize→"maximize"`、`Fullscreen→"fullscreen"`、`Hide→"hide"`、`HideOthers→"hideOthers"`、`ShowAll→"showAll"`、`CloseWindow→"close"`、`Quit→"quit"`、`About→"about"`、`Services→"services"`、`BringAllToFront→"bringAllToFront"`、`None→"none"`（来源：旧 `to_menu_item_data` 映射表） |
| menu/菜单项映射/图标项编码为 PNG 原始字节 | `ohos_pure.rs::icon_item_encodes_rgba_to_png_bytes` | 2×2 RGBA `[255,0,0,255, 0,255,0,255, 0,0,255,255, 255,255,255,255]` → `icon` 为 `Some(bytes)`，`bytes[..8] == [0x89,0x50,0x4E,0x47,0x0D,0x0A,0x1A,0x0A]`，长度 > 8；`kind:Icon` 时 `item_type=="icon"`（来源：D3 `encode_icon_png`；PNG 签名常量） |
| menu/菜单项映射/about 元数据仅附加到 about 预定义项 | `ohos_pure.rs::about_metadata_maps_fields_and_is_about_only` | `AboutMetadata{ name:Some("App"), version:Some("1.2"), short_version:Some("1.2"), authors:Some(vec!["A"]), comments:Some("c"), copyright:Some("(c)"), license:Some("MIT"), website:Some("https://x"), website_label:Some("L"), credits:Some("cr"), icon:None }` + `kind:Predefined, predefined:Some(About)` → `about_metadata == Some(OhosAboutMetadata{ name:Some("App"), version:Some("1.2"), short_version:Some("1.2"), authors:Some(vec!["A"]), comments:Some("c"), copyright:Some("(c)"), license:Some("MIT"), website:Some("https://x") })`（`website_label`/`credits` 被丢弃）；`predefined:Some(Copy)` 传 about → `about_metadata==None`（来源：`AboutMetadataData` 字段 + D3） |
| menu/菜单项映射/accelerator_display_only 默认 None | `ohos_pure.rs::accelerator_display_only_is_always_none` | `accelerator_display_only(Some("Ctrl+O"))==None`、`accelerator_display_only(Some("F5"))==None`、`accelerator_display_only(None)==None`（来源：`accelerator_matcher.ets` `acceleratorDisplayOnly !== true` + D3） |
| menu/菜单操作/popup 空菜单不派发 | 平台层代码审查（`Menu::popup` 空 items 分支）+ `cargo check` | `Menu::popup` 在 `to_ohos_items()` 返回空列表时提前 `return Ok(())`，不调用 `dispatch_menu_bridge_call`（来源：D4） |
| menu/菜单操作/window_id 校验 | `ohos_pure.rs::validate_window_id_accepts_main_and_numeric_rejects_others` | `"main"`/`"0"`/`"42"` → `Ok(())`；`""`/`"abc"`/`"-1"`/`"1.5"`/`"main2"`/`" "` → `Err(InvalidArgument)`（来源：ArkTS `resolveWindow`：`"main"`/`"0"` 主窗，否则 `Number(windowId)` 数值，非数值抛错；D3 收窄为 `"main"` 或纯 ASCII 数字） |
| menu/菜单操作/弹窗坐标校验 | `ohos_pure.rs::validate_popup_position_rejects_non_finite` | `(Some(0.0), Some(0.0))`/`(None, None)`/`(Some(1.5), None)` → `Ok(())`；`(Some(f64::NAN), None)`、`(None, Some(f64::INFINITY))`、`(Some(f64::NEG_INFINITY), Some(0.0))` → `Err(InvalidArgument)`（来源：ArkTS `popup-items` x/y 默认 0 必须 finite；D3） |
| menu/菜单操作/刷新 menubar 空列表允许清空 | 平台层代码审查 + `cargo check` | `Menu::refresh_menubar` 不因空 items 提前返回，派发 `set_menubar(MenuSetMenubarRequest { items: vec![], window_id })`（来源：ArkTS `set-menubar-items` 允许空数组并清空 `has_content = !items.is_empty()`；D4） |
| menu/菜单操作/菜单修改后需重新 popup 或 refresh_menubar 生效 | 文档审查 + 平台层代码审查 | `Menu::popup`/`Menu::refresh_menubar`/`MenuChild::popup` 与 crate 文档注释含「快照语义：修改后需再次调用」说明；`to_ohos_items` 每次从 `self.children` 重新构造、无缓存菜单树字段（来源：D4 快照语义） |
| menu/菜单操作/未初始化客户端时菜单操作返回 BridgeUnavailable | 平台层代码审查 + `cargo check` | `require_client("popup"|"set_menubar"|"set_menubar_visible")` 在 `MENU_CLIENT` 为 `None` 或 `!is_active()` 时返回 `Err(Error::Ohos(OhosError::BridgeUnavailable(...)))`，且发生在 `validate_*` 与 `dispatch` 之前（来源：D4/D8） |
| menu/图标校验/非法 RGBA 返回 InvalidIcon 且不派发 | `ohos_pure.rs::validate_icon_rgba_rejects_mismatch_and_zero_dims` | `(vec![0;16], 2, 2)` → `Ok`；`(vec![0;15], 2, 2)` → `Err(InvalidIcon)`；`(vec![0;16], 0, 2)` → `Err(InvalidIcon)`；`(vec![0;16], 2, 0)` → `Err(InvalidIcon)`；`(vec![0;4], u32::MAX, u32::MAX)` → `Err(InvalidIcon)`（checked_mul 溢出）；`build_menu_item` 传非法图标 → `Err(InvalidIcon)` 且不返回 `OhosMenuItem`（来源：旧 `from_rgba` 校验 + D3） |
| menu/图标校验/PNG 编码往返 | `ohos_pure.rs::encode_icon_png_roundtrips_rgba` | 3×2 RGBA 数据 → `encode_icon_png` 成功，字节以 PNG 签名开头；用 `png::Decoder` 解码回 `(rgba, w, h)` 与输入一致，`w==3,h==2`（来源：D3；`png` 为常规依赖） |
| menu/事件/点击事件触发 MenuEvent 并翻转已注册勾选项 | 平台层代码审查（`emit_menu_click`）+ `ohos_pure.rs::menu_open_event_constructs`（纯层类型可构造） | `emit_menu_click` 对 `CHECK_ITEMS` 中已注册 id 只调用 `toggle_check_item`（其内部翻转 `AtomicBool` 并 `MenuEvent::send` 一次），未注册 id 调用 `MenuEvent::send(MenuEvent { id: MenuId::new(id) })` 一次（来源：D4） |
| menu/事件/菜单打开事件派发给已注册 handler | 平台层代码审查（`MENU_OPEN_HANDLER` 存 `Arc<dyn Fn(MenuOpenEvent) + Send + Sync>`，事件线程克隆 Arc 后释放锁再调用） | handler 被调用 1 次且参数 `window_id == "main"`（输入事件 `MenuOpenEvent { window_id: "main" }`）；`cargo check` 通过（来源：D4） |
| menu/事件/无 handler 时忽略打开事件 | 平台层代码审查 + `cargo check` | `MENU_OPEN_HANDLER` 为 `None`（或 `set_menu_open_handler(None)` 清除后）收到 `MenuOpenEvent` 只记录 `log::debug!`，不调用用户代码、不 panic（来源：D4） |
| menu/错误分类/错误变体与 Display 前缀 | `ohos_pure.rs::ohos_error_variants_display_prefixes` | 6 个变体 Display 分别含 `"operation not supported on OpenHarmony: "`、`"invalid icon: "`、`"invalid argument: "`、`"menu bridge unavailable: "`、`"menu bridge call failed: "`、`"menu bridge channel closed: "`（来源：D3 `#[error(...)]`） |
| tray/初始化/首次调用绑定活跃客户端并注入事件 sender | 平台层代码审查 + `cargo check --target aarch64-unknown-linux-ohos` | `StatusBarClient::new(&app)` 成功 → 事件线程启动/复用 → `set_event_sender(EVENT_CHANNEL.0.clone())` → 存 `STATUSBAR_CLIENT`；`statusbar_client()` 返回 `Ok`（来源：D6） |
| tray/初始化/活跃会话内重复调用幂等 | 平台层代码审查 + `cargo check` | 已有 client 且 `is_active()==true` 时 `log::warn!` + `return Ok(())`；不重建、不重复 `set_event_sender`（审查断言） |
| tray/初始化/会话关闭后重新调用重建客户端 | 平台层代码审查 + `cargo check` | `is_active()==false` 时 `StatusBarClient::new(&new_app)` → 重新 `set_event_sender` → 覆盖 `STATUSBAR_CLIENT`；`statusbar_client()` 返回新 client（审查断言） |
| tray/初始化/插件未注册返回 BridgeUnavailable | 平台层代码审查 + `cargo check` | `StatusBarClient::new` 失败映射 `Err(Error::Ohos(TrayOhosError::BridgeUnavailable(e.to_string())))`，不 panic（来源：plugin-statusbar `"StatusBarBridgePlugin is not registered on this OpenHarmonyApp"` / `"Status bar bridge session has been closed"`） |
| tray/初始化/不注册插件且不创建 MenuClient | 静态守卫（grep `tray-icon/src/platform_impl/ohos`） | `register_plugin`、`MenuClient::new`、`muda::set_ohos_app` 在 tray-icon OHOS 平台层 0 命中（来源：D6/D7） |
| tray/图标/模板图标生成白色/黑色单色双图 | `tray-icon/src/ohos_pure.rs::template_icon_maps_white_and_black_monochrome` | 2×2 RGBA `[255,0,0,255, 0,255,0,128, 0,0,255,127, 0,0,0,0]`，`is_template=true` → `size==2`，`white==Some(vec![255,255,255,255, 255,255,255,255, 0,0,0,0, 0,0,0,0])`，`black==Some(vec![0,0,0,255, 0,0,0,255, 0,0,0,0, 0,0,0,0])`（来源：旧 `icon_to_status_bar_icon`/`to_monochrome`，`ALPHA_THRESHOLD=128`；alpha 128 不透明、127 透明） |
| tray/图标/非模板图标 white/black 相同 | `tray-icon/src/ohos_pure.rs::non_template_icon_maps_same_rgba_to_both` | 2×2 RGBA，`is_template=false` → `white==Some(rgba.clone())`、`black==Some(rgba.clone())`、`white==black`、`size==2`（来源：旧实现非模板分支） |
| tray/图标/尺寸取最短边并封顶 256 最近邻缩放 | `tray-icon/src/ohos_pure.rs::icon_size_is_min_edge_capped_at_256` | 300×300 全 255 → `size==256`、`white.len()==256*256*4`；48×32 → `size==32`、`white.len()==32*32*4`；4×2 非方形缩放（两行均为 `[10,10,10,255, 20,20,20,255, 30,30,30,255, 40,40,40,255]`）→ `size==2`、输出 2×2 `[10,10,10,255, 30,30,30,255, 10,10,10,255, 30,30,30,255]`（最近邻 `src_x = dst_x*4/2 ∈ {0,2}`、`src_y = dst_y*2/2 ∈ {0,1}`；来源：D5 `size = min(width,height,256)` + 旧 `scale_rgba`/`MAX_STATUS_BAR_ICON_EDGE=256`） |
| tray/图标/非法 RGBA 返回 InvalidIcon | `tray-icon/src/ohos_pure.rs::invalid_rgba_rejected_as_invalid_icon` | `status_bar_icon_from_rgba(&[0;15], 2, 2, false)` → `Err(InvalidIcon)`；`(&[0;16], 0, 2, false)` → `Err(InvalidIcon)`；`(&[0;16], 2, 0, true)` → `Err(InvalidIcon)`（来源：D5 校验） |
| tray/图标/set_icon(None) 返回 NotSupported 且保留现有图标 | 平台层代码审查 + `cargo check`；纯层 `build_add_request` 拒绝空图标 | 平台层：`set_icon(None)` 返回 `Err(Error::Ohos(TrayOhosError::NotSupported(_)))`，不派发 `update_icon`，`attrs.icon`/`attrs.icon_is_template` 不变（审查断言）；纯层：`build_add_request(&PureStatusBarIcon{white:None,black:None,size:24}, ..)` → `Err(InvalidIcon("add: no valid icon data provided"))`；`white:Some(vec![]), black:None` → `Err(InvalidIcon)`；`size:0` → `Err(InvalidIcon)`（来源：ArkTS `add-items`/`update-icon` 抛错文案；D5/D6） |
| tray/菜单/分隔符拆组 | `tray-icon/src/ohos_pure.rs::split_menu_groups_splits_at_separators` | items `[item a, predefined separator, item b, item c, predefined separator, item d]` → `groups.len()==3`，组内 id `["a"]`、`["b","c"]`、`["d"]`；首/尾/连续分隔符不产生空组；空输入 → `groups.is_empty()`（来源：旧 `split_items_into_groups` + 旧 UT） |
| tray/菜单/菜单码重映射为顺序序号 | `tray-icon/src/ohos_pure.rs::remap_menu_codes_assigns_sequential_indices` | 单组 3 项 id `a,b,c` → `flat_ids==["a","b","c"]`，`menu_code` 依次 `Some("0")`,`Some("1")`,`Some("2")`，`menu_action.menu_code` 同值；含子菜单：父 `"0"`，子项 `"1"`,`"2"`；空 groups → `flat_ids.is_empty()`（来源：旧 `remap_menu_codes_to_indices` + 旧 UT） |
| tray/菜单/助记符剥离 | `tray-icon/src/ohos_pure.rs::strip_mnemonics_handles_single_and_double_ampersand` | `"&File"→"File"`、`"Save && Exit"→"Save & Exit"`、`"Open"→"Open"`、`"&&"→"&"`、`"A & B"→"A  B"`（单个 `&` 仅丢弃自身、后续字符保留；`&&` 折叠为单个 `&`；来源：旧 `strip_mnemonics` 实现） |
| tray/菜单/嵌套子菜单降级为叶子 | `tray-icon/src/ohos_pure.rs::nested_submenu_degrades_to_leaf` | 顶层 submenu `"Outer"` 含 submenu child `"Inner"`（含 item `"deep"`）→ 生成的 `PureStatusBarMenuItem` `sub_menu` 中 `"Inner"` 的 `sub_title=="Inner"`、`menu_code==Some("inner")`、`menu_action.menu_code==Some("inner")`、`options==None`，无 `"deep"`；`menu_has_nested_submenu(items)==true`，普通菜单为 `false`（来源：旧 `menu_json_item_to_status_bar_item` + `StatusBarSubMenuItem` 无嵌套字段） |
| tray/菜单/禁用项被检测并告警一次 | `tray-icon/src/ohos_pure.rs::disabled_items_detected` | `[item enabled:Some(false)]` → `menu_has_disabled_items==true`；仅分隔符 `enabled:Some(false)` → `false`；全 enabled → `false`（来源：旧 `collect_metadata_from_items` 过滤条件 `item.enabled == Some(false) && !is_separator`） |
| tray/菜单/子项 PNG 图标解码为 RGBA options | `tray-icon/src/ohos_pure.rs::submenu_icon_png_decodes_to_rgba_options` | 子项 `item_type:"icon"`, `icon:Some(png_bytes)`（由 `png` encoder 生成的 2×2 RGB 或 RGBA）→ `options == Some(PureStatusBarMenuItemOptions{ selected:None, icon_rgba:Some(rgba), icon_width:Some(2), icon_height:Some(2) })`；RGB PNG → RGBA（每像素 alpha 255）；非法 PNG 字节 → `options==None` 且不 panic（来源：旧 `decode_png_to_rgba`/`build_item_options` + D5） |
| tray/菜单/预定义项收集为元数据映射 | `tray-icon/src/ohos_pure.rs::collect_menu_metadata_maps_predefined_and_about` | items：`[predefined id="q" predefined_type:"quit", predefined id="s" predefined_type:"separator", predefined id="a" predefined_type:"about" about_metadata:Some(meta), submenu 含 predefined id="c" predefined_type:"copy"]` → `predefined_map == {"q":"quit","a":"about","c":"copy"}`（无 `"s"`）；`about_map == {"a": meta}`（来源：旧 `collect_metadata_from_items`） |
| tray/菜单/set_menu(None) 清空菜单 | 平台层代码审查 + `cargo check` | `set_menu(None)` 派发 `update_menu` 且 `menu_groups == vec![]`；`MENU_METADATA` 四字段（`predefined_map`/`about_metadata`/`flat_ids`/`menu_groups`）清空（审查断言） |
| tray/菜单/空菜单不产生分组 | `tray-icon/src/ohos_pure.rs::split_menu_groups_empty_and_only_separators` | `split_menu_groups(vec![])` → 空；`[separator, separator]` → 空（来源：旧 `split_items_into_groups` 旧 UT） |
| tray/hover tips/UTF-16 128 单元允许、129 拒绝 | `tray-icon/src/ohos_pure.rs::hover_tips_utf16_boundary` | 128 个 `'a'` → `Ok(())`；129 个 `'a'` → `Err(InvalidArgument)`；64 个 `'😀'`（每个 2 UTF-16 单元）→ `Ok(())`；65 个 `'😀'` → `Err(InvalidArgument)`；空串 → `Ok(())`（调用方归一为 `None`）（来源：ArkTS `hoverTips.length > 128`；D5） |
| tray/事件/图标点击映射按钮与默认值 | `tray-icon/src/ohos_pure.rs::icon_click_maps_right_and_defaults_left` | `icon_click_button("leftClick")==MouseButton::Left`、`icon_click_button("rightClick")==MouseButton::Right`、`icon_click_button("middleClick")==MouseButton::Left`、`icon_click_button("")==MouseButton::Left`；`tray_click_event(TrayIconId::new("main"), MouseButton::Right)` → `TrayIconEvent::Click { id, position: (0.0,0.0), rect: Rect::default(), button: Right, button_state: MouseButtonState::Up }`（来源：旧 `convert_icon_click` + 旧 UT；`TrayIconEvent::Click` 字段） |
| tray/事件/菜单码回查原始 id | `tray-icon/src/ohos_pure.rs::translate_menu_code_maps_index_or_falls_back` | `flat_ids==["a","b"]`：`"0"→"a"`、`"1"→"b"`、`"2"→"2"`、`"x"→"x"`；空 `flat_ids`：`"0"→"0"`（来源：旧 `translate_menu_code`） |
| tray/事件/预定义动作分类执行/告警/忽略 | `tray-icon/src/ohos_pure.rs::predefined_action_kind_covers_all_strings` | `Execute`：`minimize, hide, maximize, close, fullscreen, about, quit, copy, cut, paste, selectAll, undo, redo, showAll, bringAllToFront`（15）；`WarnNoOp`：`hideOthers, services`（2）；`Ignore`：`separator, none, unknown`（来源：旧 `execute_predefined_action` match） |
| tray/事件/check 项点击结构化重建菜单 | `tray-icon/src/ohos_pure.rs::set_checked_in_groups_updates_matching_item` + 平台层代码审查（`rebuild_menu_with_checked`） | 纯层：原始 groups `[check id="a", check id="b"]`，`set_checked_in_groups(&mut g, "a", true)` 返回 `true`、`a.options.selected==Some(true)`、`b` 不变；未知 id `"x"` 返回 `false`；子项 id 命中同理；平台层：克隆 `MENU_METADATA.menu_groups`（原始 id）→ `set_checked_in_groups` → `remap_menu_codes_to_indices` 更新 `flat_ids` → dispatch `update_menu`（无 JSON/`serde_json`；来源：D6） |
| tray/单托盘守卫/第二个托盘创建返回 NotSupported | 平台层代码审查 + `cargo check` | `TrayIcon::new` 中 `TRAY_VISIBLE.load(Acquire)==true` → `Err(Error::Ohos(TrayOhosError::NotSupported("only one statusbar tray per ability".to_string())))`，不创建托盘、不改 `TRAY_VISIBLE`（来源：旧守卫文案 + D6） |
| tray/错误分类/错误变体与 Display 前缀 | `tray-icon/src/ohos_pure.rs::tray_ohos_error_variants_display_prefixes` | 6 个变体 Display 分别含 `"operation not supported on OpenHarmony: "`、`"invalid icon: "`、`"invalid argument: "`、`"status bar bridge unavailable: "`、`"status bar bridge call failed: "`、`"status bar bridge channel closed: "`（来源：D5 `#[error(...)]`） |
| tray/快速操作与 add 请求 | `tray-icon/src/ohos_pure.rs::build_add_request_maps_quick_operation_and_tips` | `config=None, title=Some("MyApp")` → `PureQuickOperation{ ability_name:"", title:"MyApp", height:200, module_name:None, loading_status:None }`；`config=Some(title:"", height:300, ability_name:"Ext", module_name:Some("entry"), loading_status:Some(true)), title=Some("Fallback")` → `title=="Fallback"`、`height==300`、`ability_name=="Ext"`、`module_name==Some("entry")`、`loading_status==Some(true)`；`hover_tips=Some("")` → 请求 `hover_tips==None`；`hover_tips=Some("hi")` → `Some("hi")`（来源：旧 `build_item_from_attrs` + 旧 UT + D5） |
| packaging/Cargo/muda OHOS 依赖仅本地 path | 静态守卫（grep `muda/Cargo.toml`） | OHOS target 段含 `path = "../openharmony-ability/crates/ability"`、`path = "../openharmony-ability/crates/plugin-menu"`、`futures-executor`、`png`、`log`；无 `git =`、`serde_json`、`base64`（来源：D2） |
| packaging/Cargo/tray-icon 的 muda 依赖为同仓 path | 静态守卫（grep `tray-icon/Cargo.toml`） | `muda = { path = "../muda", version = "0.19.1", default-features = false }`；OHOS target 段含 path 形式 `openharmony-ability`/`plugin-statusbar`/`plugin-menu` + `futures-executor`/`png`/`log`；无 `git =`、`serde_json`、`base64`、`serde`（来源：D2） |
| packaging/Cargo/feature 语义在 OHOS 保持 | 静态守卫 + `cargo check --target aarch64-unknown-linux-ohos`（默认 feature 与 `--no-default-features` 各一次） | `[features]` 含 `default = ["libxdo", "gtk"]`、`libxdo = ["dep:libxdo"]`、`gtk = ["dep:gtk"]`、`common-controls-v6 = []`、`serde = ["dep:serde", "dpi/serde", "keyboard-types/serde"]`；OHOS 依赖图无 `gtk`/`libxdo`（`cargo tree --target aarch64-unknown-linux-ohos` 无这两个 crate）（来源：D2） |
| packaging/Cargo/png 为常规依赖支持 host UT | 静态守卫（grep 两 crate `Cargo.toml`） | 两 crate `[dependencies]` 均含 `png = "0.18"`；`cargo check`（host 非测试）通过（来源：D2） |
| packaging/host 可编译、测试与 lint 通过/host 测试通过 | `cargo test -p muda`、`cargo test -p tray-icon`（`deps-tauri3/{muda,tray-icon}`） | 全部通过，0 failed（来源：D9） |
| packaging/host 可编译、测试与 lint 通过/OHOS target check 通过 | `cargo check -p muda --target aarch64-unknown-linux-ohos`、`cargo check -p tray-icon --target aarch64-unknown-linux-ohos` | 编译通过，无错误（env.ps1 + `DIOXUS_OHOS_ABILITY_SRC`）（来源：D9） |
| packaging/host 可编译、测试与 lint 通过/clippy 严格通过 | `cargo clippy -p muda --all-targets -- -D warnings`、`cargo clippy -p tray-icon --all-targets -- -D warnings` | 通过，0 warnings（来源：D9） |
| packaging/companion 同步与 pin/companion 目录与源码真源一致 | `diff -r`（排除 `target/`、`Cargo.lock`） | 两目录逐文件一致；`deps-tauri3/{muda,tray-icon}` 存在；`deps-tauri3/{tao,wry,openharmony-ability}` 未改动（来源：D1） |
| packaging/companion 同步与 pin/设计记录版本与路径 pin | 设计审查（D1 Pin 表） | D1 记录 muda `0.19.1` → `muda/`、tray-icon `0.24.0` → `tray-icon/`、companion 仓 `ljy9812/dioxus-ohos-deps`、commit 字段（同步后回填）（来源：D1） |
| packaging/生产 OHOS 代码无 panic 面/生产 OHOS 代码无 unwrap/expect/panic | 静态扫描脚本 | 生产段（`#[cfg(test)]` 模块除外）`.unwrap(`/`.expect(`/`panic!(`/`todo!(`/`unimplemented!(` 0 命中（来源：D4/D5/D9） |

### 测试基础设施

- host 测试依赖：`png = "0.18"` 已为两 crate 常规依赖（D2），host 测试直接可用；`cargo test -p muda` / `cargo test -p tray-icon` 在 `deps-tauri3/{muda,tray-icon}` 目录执行（同仓 path 依赖可解析）。
- OHOS 编译门控：`. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；`$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；`cargo check --target aarch64-unknown-linux-ohos`。
- 覆盖率：基线 `0ad02b914`；对 `muda`、`tray-icon` host 测试运行覆盖率工具（`cargo llvm-cov` 或等价），统计 `src/ohos_pure.rs` 与 `src/error.rs` 增量行 ≥80%；报告记录在实现注记中。
- 静态守卫：无 panic 面扫描、Cargo 依赖扫描、`diff -r` 同步检查（脚本或命令写入 tasks.md 门控组）。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
