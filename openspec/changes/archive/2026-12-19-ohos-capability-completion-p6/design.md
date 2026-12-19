# Design — ohos-capability-completion-p6

## Context

本 change 依赖 p3（Tauri 3.0 ability 栈，tag `ohos-baseline-p3`），并基于 p4 完成后的
代码树（tag `ohos-baseline-p4`）。P6 对应 master roadmap 的 Phase 6（差距 #8/#9/#16/#17/#25），
覆盖窗口操作、多窗口/子窗口、输入复验与 WebView 能力验证。Roadmap 预估文件写
`window.rs`/`config.rs`/`app.rs`/`webview.rs`/`lib.rs`、08-apis example、runner、manual 归档；
当前代码树没有 `window.rs`（窗口结构在 `desktop_context.rs`），因此新增
`window_ops.rs` 承担窗口操作与子窗口配置映射，并在 `desktop_context.rs` 补 OHOS API 文档
（范围偏差依据：`packages/desktop/src/` 无 `window.rs`，窗口字段位于 `DesktopService`）。
当前状态：

- `packages/desktop/src/desktop_context.rs`：`DesktopService` 持有 `pub window: Arc<Window>`、
  `pub webview: WebView`，`new_window(&self, dom: VirtualDom, cfg: Config) -> PendingDesktopContext`
  （`:141`）只是把 `PendingWebview` 压入 `shared.pending_webviews` 并
  `proxy.send_event(NewWindow)`；`PendingDesktopContext::try_resolve`（`:370`）返回
  `Result<DesktopContext, Canceled>`，`close()`（`:182`）/`close_window(id)`（`:190`）走
  `UserWindowEvent::CloseWindow`。
- `packages/desktop/src/webview.rs`：`WebviewInstance::new(mut cfg: Config, mut dom: VirtualDom,
  shared: Rc<SharedContext>) -> WebviewInstance`（`:217-221`）直接
  `cfg.window.build(&shared.target).unwrap_or_else(panic)` 与 webview build
  `unwrap_or_else(panic)`；OHOS cfg block（`:413-417`）只调用 `.with_window_id(...)` 与
  `.with_bridge_runtime(...)`；`disable_file_drop_handler` 分支（`:426`）只调用
  `with_drag_drop_handler`，未启用 OHOS `with_drag_drop_overlay(true)`；背景色走
  `if let Some(color) = cfg.background_color { webview = webview.with_background_color(color); }`
  （`:430-432`，`cfg.background_color: Option<(u8,u8,u8,u8)>`）；`PendingWebview`
  （`:669`）只有一个 `create_window(self, shared: &Rc<SharedContext>) -> WebviewInstance`
  （`:683`，内部调 `WebviewInstance::new(self.cfg, self.dom, shared.clone())`）。
- `packages/desktop/src/app.rs`：`handle_new_window`（`:210`）直接 `create_window`；
  `handle_close_requested`（`:219`）按 `WindowCloseBehaviour` 分支（WindowHides →
  `set_visible(false)`；WindowCloses → 移除 + `exit_on_last_window_close` 判断）；
  `handle_start_cause_init`（`:271`）在非 Linux 上先 `with_visible(false)` 并记录
  `self.is_visible_before_start = cfg.window.window.visible`（`:282`），
  `handle_initialize_msg`（`:314`）在非 Linux 上
  `set_visible(self.is_visible_before_start)`（`app 级单字段`，子窗会误显示）；
  `handle_loop_destroyed`（`:514`）/ `persist_window_state`（`:520`）写
  `session_cache_dir/window-state.json`；`resume_from_state`（`:572`）对 ohos 已早退。
- `packages/desktop/src/config.rs`：`Config` 字段全部 `pub(crate)`（`:55-88`）；`Config::new`
  （`:98`）在 debug 构建中默认 `window.with_always_on_top(always_on_top)`（`:103-106`）；
  `WindowCloseBehaviour`（`:30`）无 OHOS 语义说明；无 OHOS 窗口 label/kind 配置字段。
- `packages/desktop/src/lib.rs`：`#![deny(missing_docs)]`；`pub mod` 模块列表见 `:11-43`；
  无 `window_ops`。
- tao OHOS：`src/platform/ohos.rs:52` `WindowExtOpenHarmony { content_rect, config, window_id, window_kind,
  bridge_runtime, close }`；`:153/169/172` `WindowBuilderExtOpenHarmony { with_label(&str),
  with_window_kind(OHOSWindowKind), ohos_window_kind() }`；`platform_impl/ohos/window.rs:65`
  `OHOSWindowKind { UIAbility, SubWindow }`；`:946-947` 首窗（无显式 kind 且
  `FIRST_WINDOW_CREATED` 未置位）→ UIAbility，否则 SubWindow；显式后续 UIAbility 走
  `create_os_window(independent:true)` 并要求 `is_desktop_form()`、非空 label/title、
  `el.app.module_name()`；显式首窗 SubWindow Err 并回滚；默认 size (800,600)、position
  (100,100)，scale 来自 `el.app.scale()`；`window_id()` 主窗 `Some(0)`、子窗非 0（`:2941`）；
  `close()`（`:2039`）仅非 id0 可执行（destroyWindow），id0 由 ArkTS 拒绝；
  `set_visible(false)` 对 UIAbility 记 error 无操作、对 SubWindow 走 mirror + minimize 原语；
  `set_minimized` 受 FLAG_MINIMIZABLE guard、`set_maximized` 受 FLAG_MAXIMIZABLE guard；
  `set_always_on_bottom` warn no-op；`set_cursor_position` Err(NotSupported)；`always_on_top`
  映射 `set_window_topmost`（需 WINDOW_TOPMOST，子窗报错）；`rgba_to_ohos_color`：
  transparent true → `Some(0x00000000)`，否则 `bg.map(|(r,g,b,a)| (a<<24)|(r<<16)|(g<<8)|b)`；
  创建属性 `seed_creation_attrs` 不消费 `visible`。
- wry OHOS（`deps-tauri3/wry/src/lib.rs` / `src/ohos/mod.rs`）：`with_transparent(bool)`
  （lib.rs:1014）、`with_background_color(RGBA)`（lib.rs:1035，`RGBA=(u8,u8,u8,u8)`）、
  `print()`（lib.rs:2375/ohos/mod.rs:2166，page_loaded gate）、`cookies_for_url`（lib.rs:2380/
  ohos/mod.rs:2484）、`set_cookie(&Cookie)`（lib.rs:2407/ohos/mod.rs:2438，Domain 存在→
  `https://<domain trimmed leading .>`，异步 `dispatch_or_queue`）、`delete_cookie` OHOS
  no-op、`open_devtools`/`close_devtools`/`is_devtools_open`
  （`cfg(any(debug_assertions, feature="devtools"))`，lib.rs:2438）；`WebViewExtOhos`
  （lib.rs:3000）`create_pdf(&self, path: &str, config: Option<PdfConfig>, callback:
  Box<dyn Fn(bool)+Send+'static>) -> Result<()>`（lib.rs:3017/ohos/mod.rs:2592，page_loaded
  gate，默认 A4 8.27×11.69in）；`WebViewBuilderExtOhos` 含 `with_drag_drop_overlay(bool)`。
- `packages/desktop/src/launch_ohos.rs:47-199`：`setup_ohos_runtime` 幂等注册
  Webview/Window/AppControl/Resource/Notification 及 p4 六插件；`WindowBridgePlugin` 已注册。
  三注册面已核实：`packages/cli/src/build/request.rs` 的 `OHOS_ABILITY_PACKAGES` 已含
  `plugin_window`；`EntryAbility.ets.hbs` 已有 `WindowPlugin` 工厂；`packages/desktop/Cargo.toml`
  OHOS target 已有 `plugin-window` 依赖。**P6 不改三注册面与 Cargo 依赖。**
- `examples/ohos/example-ohos-runner`：现有 18 条用例（`tests/{core,window,notification,
  files,clipboard,system}.rs`；`window.title`、`window.inner_size` 为 SideEffect）；harness
  `Category { Auto, SideEffect, Manual }`、`TestOutcome`、`timeout::with_timeout`
  （futures-timer）、`report_dir() = <base>/ohos-autotest`；构建 `--features "mobile autotest"`；
  OHOS 下 `dioxus::mobile` = dioxus-desktop；既有测试用 `#[cfg(target_env = "ohos")]` /
  `not(target_env = "ohos")` 分块（参见 `tests/clipboard.rs`）。
- `examples/08-apis/multiwindow.rs`：现为 `fn main(){ dioxus::launch(app); } fn app() -> Element`，
  点击调 `dioxus::desktop::window().new_window(VirtualDom::new(popup), Default::default())`；
  `popup` 内为局部 `use_signal` 计数。
- `notes/manual-tests-ohos.md`：9 列模板；§1.4 已归档 一–六，并注明“后续 phase 将追加：
  七、Shortcut（全局快捷键，p5）；八、Window / Input（多窗口与输入，p6）”；现有 `## 七、统计`
  （:143，14 行，T0=8/T1=6）与 `## 八、执行记录`（:161，3 条）；9.2 记录签名 profile
  `allowed-acls: []` 与 p4 临时无 permissions 构建 waiver。

约束（master roadmap 跨 phase 架构约束 + 会话约束）：OHOS 专属行为限
`#[cfg(target_env = "ohos")]`，非 OHOS 行为不变；无 tokio（异步用 futures-timer/futures）；
测试钩子只在 `autotest + ohos` 且走真实事件入口，未实现/不适用必须 Skip；报告 schema
三通道不变；`examples/08-apis` 只允许 `pub fn app` + `#[cfg(target_env = "ohos")]` 两类改动
形式（OHOS 分支内平台必需适配如多窗口唯一 label 逐条记录、非 OHOS 行为不变）；不修改签名
材料/不新增 ACL；不引入 muda/rfd/global-hotkey OHOS 分支。

## Goals

- 窗口操作（minimize/maximize/restore/show/hide/close）在 dioxus 层有明确、可单测的映射：
  支持项调用 tao 窗口 setter/`WindowExtOpenHarmony::close()`，不支持项返回结构化
  `WindowOpError`，不再静默 no-op。
- 多窗口/子窗口：`DesktopService::new_window` 的 OHOS 路径完善（配置规范化、可恢复失败、
  per-window 初始可见性），子窗口配置映射含 label/title 与 size/DPI 换算、校验与默认值；
  “首个窗口必须 UIAbility”及显式 UIAbility 前置条件写入 API 文档。
- 输入复验：按“能 eval 就 eval、原生就钩子、其余 manual”分流并给出明确结论；点击走
  `eval.click_roundtrip`（Auto），外部文件拖入接 `with_drag_drop_overlay` + manual，键盘/
  IME/软键盘 manual。
- devtools/cookie/print/PDF 逐项验证（cookie + PDF 走 runner SideEffect；devtools/print/PDF
  可视验证 manual），结果入档 `notes/manual-tests-ohos.md` 新章节“七、Window / Input”。
- UT 覆盖窗口配置映射（child window、size/DPI 换算）与窗口状态枚举转换；host check 矩阵与
  aarch64 check 通过；runner 新增用例明确 Auto/SideEffect/Manual 类别。

## Non-Goals

- 不修改签名材料、不新增 ACL 权限（`Dioxus.toml` 保留 p4 的权限声明现状；设备运行沿用
  9.2 的临时无 permissions waiver 或由验证阶段记录）。
- 不修复/覆盖 tao、wry、openharmony-ability 外仓实现；只消费其现有 API。
- 不实现原生渲染、不实现 `always_on_bottom` / `set_cursor_position` / 窗口状态持久化，
  只标记不支持并文档化。
- 不新增“合成输入”测试钩子（如 `simulate_key`/`simulate_click`）；点击用 DOM
  `element.click()` 经真实事件路径，其余走 manual。
- 不新增 `plugin-window` 的三注册面改动，不改 desktop Cargo 依赖。
- 不实现 `delete_cookie` 的设备级删除验证（OHOS 为 no-op，只文档化）；不验证 devtools
  完整 CDP；不做 p5（快捷键）、p7（dx 工具链）、p8（发布工程）。
- 不修改报告 schema（NDJSON/JSON/hilog `DioxusRunner`）。

## Decisions

### D1 新增模块 `window_ops`、公开面与错误 Display

新增 `packages/desktop/src/window_ops.rs`，`lib.rs` 加 `/// OHOS window operation mapping and window state conversion.` doc + `pub mod window_ops;`
并显式 re-export 公开项（沿用 p4 模块声明风格，同时满足“公共 API 从 lib.rs re-export”）：

```rust
pub mod window_ops;
pub use window_ops::{
    background_color_argb, feature_support, operation_support, restore_action,
    state_from_flags, title_support, FeatureSupport, RestoreAction, WindowFeature,
    WindowKind, WindowOp, WindowOpError, WindowOpSupport, WindowState,
};
```

公开面（`pub`，均有文档注释；`#![deny(missing_docs)]`）：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind { UiAbility, SubWindow }
impl WindowKind { pub fn as_str(self) -> &'static str; } // "UIAbility" / "SubWindow"

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState { Normal, Minimized, Maximized, Fullscreen }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreAction { None, RestoreMinimized, RestoreMaximized, ExitFullscreen }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOp { Minimize, Maximize, Restore, Show, Hide, ToggleMaximized, Close }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOpSupport { Supported, Unsupported(&'static str) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOpError {
    Unsupported { op: WindowOp, kind: WindowKind, reason: &'static str },
    UnsupportedTitle(&'static str),
    MainWindowCloseRequiresAppEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFeature { AlwaysOnBottom, SetCursorPosition, StatePersistence }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureSupport { Unsupported(&'static str) }

pub fn state_from_flags(minimized: bool, maximized: bool, fullscreen: bool) -> WindowState;
pub fn restore_action(state: WindowState) -> RestoreAction;
pub fn operation_support(kind: WindowKind, op: WindowOp) -> WindowOpSupport;
pub fn title_support(decorated: bool) -> WindowOpSupport;
pub fn feature_support(feature: WindowFeature) -> FeatureSupport;
pub fn background_color_argb(transparent: bool, bg: Option<(u8, u8, u8, u8)>) -> Option<u32>;
```

`Display`（与 `std::error::Error`）精确文案（供 `to_string()` 断言）：

- `Unsupported { op, kind, reason }` → `format!("unsupported window operation {op:?} on {:?}: {reason}", kind)`，
  例：`unsupported window operation Hide on UiAbility: the main UIAbility window has no window-level hide API`。
- `UnsupportedTitle(reason)` → `format!("window title operation is unsupported: {reason}")`，
  例：`window title operation is unsupported: window title is not displayed when decorations are disabled`。
- `MainWindowCloseRequiresAppEvent` → `"main window close must be routed through the app close event path"`。

`pub(crate)` 内部项（不外部暴露；属窗口创建内部配置）：

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubWindowConfig {
    pub name: String, pub width: i32, pub height: i32, pub x: i32, pub y: i32,
    pub decorations: bool, pub transparent: bool, pub background_color: Option<u32>,
    pub resizable: bool, pub visible: bool, pub maximized: bool, pub fullscreen: bool,
}
pub(crate) fn map_child_window_config(
    attrs: &tao::window::WindowAttributes, scale_factor: f64, label: Option<&str>,
) -> Result<SubWindowConfig, String>;

#[cfg(target_env = "ohos")]
pub fn kind_of(window: &tao::window::Window) -> WindowKind;
#[cfg(target_env = "ohos")]
pub fn state_of(window: &tao::window::Window) -> WindowState;
#[cfg(target_env = "ohos")]
pub fn perform(window: &tao::window::Window, op: WindowOp) -> Result<(), WindowOpError>;
#[cfg(target_env = "ohos")]
pub fn set_title(window: &tao::window::Window, title: &str) -> Result<(), WindowOpError>;
#[cfg(target_env = "ohos")]
pub(crate) fn to_ohos_window_kind(kind: WindowKind) -> tao::platform::ohos::OHOSWindowKind;
```

模块默认 private（内部辅助函数私有），仅上述项 `pub` / `pub(crate)`。

### D2 窗口状态真值表、支持矩阵、标题与不支持特性

`state_from_flags(minimized, maximized, fullscreen)` 逐值真值表（8 组合）：

| minimized | maximized | fullscreen | → WindowState |
|---|---|---|---|
| false | false | false | Normal |
| false | true | false | Maximized |
| true | false | false | Minimized |
| true | true | false | Minimized |
| false | false | true | Fullscreen |
| false | true | true | Fullscreen |
| true | false | true | Fullscreen |
| true | true | true | Fullscreen |

`restore_action`：`Normal→None`、`Minimized→RestoreMinimized`、`Maximized→RestoreMaximized`、
`Fullscreen→ExitFullscreen`。

`operation_support(kind, op)` 全 2×7 矩阵：

| op | UiAbility | SubWindow |
|---|---|---|
| Minimize | Supported | Supported |
| Maximize | Supported | Supported |
| Restore | Supported | Supported |
| Show | Supported | Supported |
| Hide | Unsupported("the main UIAbility window has no window-level hide API") | Supported |
| ToggleMaximized | Supported | Supported |
| Close | Supported（运行时 `perform` 返回 `MainWindowCloseRequiresAppEvent`） | Supported |

`title_support(decorated)`：`true→Supported`；`false→Unsupported("window title is not
displayed when decorations are disabled")`。

`feature_support(feature)`（逐值枚举）：

| feature | 结果 |
|---|---|
| AlwaysOnBottom | Unsupported("always_on_bottom is a no-op on OHOS") |
| SetCursorPosition | Unsupported("set_cursor_position is not supported on OHOS") |
| StatePersistence | Unsupported("window state persistence is disabled on OHOS") |

`background_color_argb(transparent, bg)` 逐值规则（复刻 tao `rgba_to_ohos_color`）：

| transparent | bg | 结果 |
|---|---|---|
| true | Some((255,128,0,200)) | Some(0x00000000) |
| true | None | Some(0x00000000) |
| false | Some((255,128,0,200)) | Some(0xC8FF8000) |
| false | None | None |

OHOS 运行时：

- `kind_of`：tao `WindowExtOpenHarmony::window_kind()`（`OHOSWindowKind::UIAbility→UiAbility`、
  `SubWindow→SubWindow`）。
- `state_of`：`state_from_flags(window.is_minimized(), window.is_maximized(),
  window.fullscreen().is_some())`。
- `perform(window, op)`：
  1. `kind = kind_of(window)`；`operation_support(kind, op)` 为 `Unsupported(reason)` →
     `Err(WindowOpError::Unsupported { op, kind, reason })`；
  2. `Minimize → window.set_minimized(true)`；`Maximize → window.set_maximized(true)`；
  3. `Restore`：按 `state_of(window)` + `restore_action`：`RestoreMinimized →
     set_minimized(false)`；`RestoreMaximized → set_maximized(false)`；`ExitFullscreen →
     set_fullscreen(None)`；`None` 无操作；
  4. `Show → window.set_visible(true)`；`Hide → window.set_visible(false)`；
  5. `ToggleMaximized → window.set_maximized(!window.is_maximized())`；
  6. `Close`：`window.window_id() == Some(0)` → `Err(MainWindowCloseRequiresAppEvent)`；
     否则调用 `WindowExtOpenHarmony::close()` 并返回 `Ok(())`（tao 内部失败只 warn）。
- `set_title(window, title)`：`title_support(window.is_decorated())` 不支持 →
  `Err(WindowOpError::UnsupportedTitle(reason))`；否则 `window.set_title(title)` → `Ok(())`。
- `to_ohos_window_kind`：`WindowKind::UiAbility → tao::platform::ohos::OHOSWindowKind::UIAbility`，
  `WindowKind::SubWindow → OHOSWindowKind::SubWindow`。

### D3 子窗口配置映射 `map_child_window_config`

仅对**非根窗口**调用（根窗口创建路径 `handle_start_cause_init` 不使用该映射，保持 tao
首窗 UIAbility 默认与既有可见性逻辑；根窗口创建失败保持既有 panic 语义）。校验与转换顺序
（错误消息固定）：

1. 缩放因子：`!scale_factor.is_finite() || scale_factor <= 0.0` →
   `Err("scale factor must be positive and finite")`（覆盖 NaN、+∞、-∞、0.0、负数）。
2. 名称：
   - `label = Some(l)`：`l.trim()` 非空取 trimmed 值；空 → `Err("window name must not be
     empty")`（**不回退 title**）。
   - `label = None`：`attrs.title.trim()` 非空取 trimmed 值；空同上 Err。
3. 尺寸：`attrs.inner_size` `None → (800, 600)`；`Some(size)` 用
   `size.to_physical::<i32>(scale_factor)`；若 `width <= 0 || height <= 0` →
   `Err("window width and height must be positive")`。
4. 位置：`attrs.position` `None → (100, 100)`；`Some(pos)` 用
   `pos.to_physical::<i32>(scale_factor)`。
5. 背景色：`background_color = background_color_argb(attrs.transparent, attrs.background_color)`。
6. flags 透传：`decorations = attrs.decorations`、`transparent = attrs.transparent`、
   `resizable = attrs.resizable`、`visible = attrs.visible`、`maximized = attrs.maximized`、
   `fullscreen = attrs.fullscreen.is_some()`。

scale 取值：`let scale = shared.target.primary_monitor().map(|m| m.scale_factor()).unwrap_or(1.0);`
（tao OHOS `MonitorHandle::scale_factor` 回退 `el.app.scale()`）。创建时把物理结果写回
`WindowBuilder`（见 D5），避免逻辑单位被重复缩放；设备实际 DPI 行为由 runner 用例与
manual 观察确认（见 Risks）。

`SubWindowConfig.background_color`（ARGB `Option<u32>`）只用于 tao/OHOS 创建映射与 UT；
wry 的背景色参数继续使用 `Config.background_color: Option<(u8,u8,u8,u8)>` 与
`WebViewBuilder::with_background_color(RGBA)`/`with_transparent` 既有路径，两者不混用。

### D4 `Config` OHOS 窗口字段与 debug 默认值

`packages/desktop/src/config.rs`：

- `Config` 新增 `#[cfg(target_env = "ohos")]` 字段（`pub(crate)`，与其余字段可见性一致）：
  - `pub(crate) ohos_window_label: Option<String>`
  - `pub(crate) ohos_window_kind: Option<crate::window_ops::WindowKind>`
- OHOS 方法：
  - `pub fn with_ohos_window_label(mut self, label: impl Into<String>) -> Self`
  - `pub fn with_ohos_window_kind(mut self, kind: crate::window_ops::WindowKind) -> Self`
  - `pub fn ohos_window_label(&self) -> Option<&str>`
  - `pub fn ohos_window_kind(&self) -> Option<crate::window_ops::WindowKind>`
  - 文档固定写明：首个窗口必须 UIAbility（显式 SubWindow 首窗在 tao 创建失败）；后续
    `window().new_window(VirtualDom::new(root), cfg)` 默认 SubWindow；显式创建 UIAbility 子窗口要求 desktop form、
    非空 label/title 与 module_name；空白 label 被拒绝并使
    `PendingDesktopContext::try_resolve()` 返回 `Err(Canceled)`。`Config::new()` 默认两者
    为 `None`。
- `Config::new()` 的 debug `always_on_top`（`:103-106`）用
  `#[cfg(not(target_env = "ohos"))]` 包裹，OHOS debug 不自动 `with_always_on_top(true)`
  （避免无 `WINDOW_TOPMOST` 权限/子窗报错）；非 OHOS 行为不变。
- `WindowCloseBehaviour` 文档补充 OHOS 语义（见 D6），类型不变。

### D5 `WebviewInstance` 构建路径、子窗规范化与可见性

`packages/desktop/src/webview.rs`：

- 新增私有 fallible 函数，签名与现状 `WebviewInstance::new` 参数一致并加 `is_root: bool`：

```rust
fn try_new(
    mut cfg: Config,
    mut dom: VirtualDom,
    shared: Rc<SharedContext>,
    is_root: bool,
) -> Result<WebviewInstance, String>
```

- `WebviewInstance::new(mut cfg: Config, mut dom: VirtualDom, shared: Rc<SharedContext>) ->
  WebviewInstance` 保留签名，实现改为 `Self::try_new(cfg, dom, shared, true).unwrap_or_else(|e|
  panic!("{e}"))`（根窗口 fail-fast，非 OHOS 行为不变）。
- `#[cfg(target_env = "ohos")]` `PendingWebview::try_create_window(self, shared: &Rc<SharedContext>)
  -> Result<WebviewInstance, String>`：调用
  `WebviewInstance::try_new(self.cfg, self.dom, shared.clone(), false)`；成功时取 root context
  `sender.send(cx)` 并返回 `Ok(window)`；失败时直接 `drop(self.sender)` 返回 `Err(e)`（调用方
  已消费 `self`；显式 `let Self { dom, cfg, sender } = self;` 失败路径 `drop(sender)`），使
  `PendingDesktopContext::try_resolve()` 得到 `Err(Canceled)`。非 OHOS 的
  `create_window(self, shared: &Rc<SharedContext>) -> WebviewInstance` 保留原有签名/行为
  （`WebviewInstance::new(self.cfg, self.dom, shared.clone())` 后 send）。
- OHOS 非根窗口构建规范化（在 `window.build` 之前执行，仅
  `#[cfg(target_env = "ohos")]` 且 `!is_root` 分支）：

```rust
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::platform::ohos::{OHOSWindowKind, WindowBuilderExtOpenHarmony};
let attrs = cfg.window.window.clone();
let scale = shared.target.primary_monitor().map(|m| m.scale_factor()).unwrap_or(1.0);
let mapped = map_child_window_config(&attrs, scale, cfg.ohos_window_label.as_deref())?;
let mut builder = cfg.window.clone();
builder = builder
    .with_label(&mapped.name)
    .with_inner_size(PhysicalSize::new(mapped.width, mapped.height))
    .with_position(PhysicalPosition::new(mapped.x, mapped.y))
    .with_visible(mapped.visible)
    .with_maximized(mapped.maximized)
    .with_resizable(mapped.resizable)
    .with_decorations(mapped.decorations)
    .with_transparent(mapped.transparent);
if let Some(fullscreen) = attrs.fullscreen.clone() {
    builder = builder.with_fullscreen(Some(fullscreen));
}
if let Some(kind) = cfg.ohos_window_kind {
    builder = builder.with_window_kind(to_ohos_window_kind(kind));
}
cfg.window = builder;
```

  说明：`with_label` 接收 `&str`（tao `platform/ohos.rs:153`）；`with_inner_size`/
  `with_position` 接收 `PhysicalSize`/`PhysicalPosition`（tao `window.rs:364,414`）；
  `Fullscreen` 来自 `WindowAttributes.fullscreen: Option<Fullscreen>`（tao `window.rs`）；
  未显式 `ohos_window_kind` 时不设 kind，交给 tao 默认（首窗 UIAbility、后续 SubWindow，
  `window.rs:946-947`）；`attrs.fullscreen` 为 `None` 时不调用 `with_fullscreen`。
- 根窗口（`is_root == true`）OHOS 路径不调用 `map_child_window_config`、不覆盖 label/kind/
  size/position；保持现状（tao 首窗 UIAbility、屏幕尺寸），创建失败走 `new()` 的 panic。
- `WebviewInstance` 新增 `#[cfg(target_env = "ohos")] pub(crate) visibility_after_init: bool`：
  - 非根窗口 = `mapped.visible`；根窗口 = `cfg.window.window.visible`（随后由
    `handle_start_cause_init` 覆盖为 `is_visible_before_start`）。
  - 窗口 build 后若 `!visibility_after_init`：对非根 SubWindow 调用
    `perform(&window, WindowOp::Hide)`（tao 不消费 creation visible，见 Context）；若为
    显式 UIAbility 子窗则记录 `tracing::debug!`（`Hide` 不支持，不视为失败）；根窗口维持
    既有 “非 Linux 先 with_visible(false) → Initialize 后 set_visible” 流程。
- 窗口/webview build 失败返回 `Err(format!("failed to build window: {e}"))` /
  `Err(format!("failed to build webview: {e}"))` 而不是 panic。
- 拖入 overlay 接线（cfg ohos）：现有分支改为
  `if !cfg.disable_file_drop_handler { #[cfg(target_env = "ohos")] { webview =
  webview.with_drag_drop_overlay(true); } webview = webview.with_drag_drop_handler(file_drop_handler); }`
  （`use wry::WebViewBuilderExtOhos as _` 置于 cfg ohos 块）。禁用 handler 时两者均不调用。
- 背景色/透明保持现状：`if let Some(color) = cfg.background_color { webview =
  webview.with_background_color(color); }` 与 `.with_transparent(cfg.window.window.transparent)`；
  不将 `SubWindowConfig.background_color` 传入 wry。

### D6 `app.rs` 的 OHOS new_window、关闭/可见性与持久化门控

- `handle_new_window` OHOS 分支：`let pw = self.shared.pending_webviews.borrow_mut().pop()`
  后 `match pw.try_create_window(&self.shared) { Ok(window) => { let id = window.window_id.…;
  // 与现状相同的 id 提取、webviews.insert、proxy.send_event(Poll(id)) } Err(err) => {
  tracing::error!("failed to create new window: {err}"); } }`（失败不崩溃、不影响已有窗口；
  sender 已在 `try_create_window` 失败路径 drop）。非 OHOS 保持 `create_window`。
- `handle_close_requested(id)` OHOS 分支：
  - `WindowHides`：读取 `kind_of(&window.desktop_context.window)`；`SubWindow` →
    `perform(&window.desktop_context.window, WindowOp::Hide)`（等价 `set_visible(false)`）；
    `UiAbility` → `tracing::warn!("WindowHides is not supported for the main UIAbility window")`，
    不改可见性、不退出。
  - `WindowCloses`：若 `window.desktop_context.window.window_id() == Some(0)`（主窗）→
    `self.webviews.remove(&id)` 并 `self.control_flow = ControlFlow::Exit`（主窗关闭即退出
    应用，不依赖 `exit_on_last_window_close`）；否则对非 id0 调用
    `window.desktop_context.window.close()`（`WindowExtOpenHarmony::close`），随后
    `self.webviews.remove(&id)`；若 `self.exit_on_last_window_close && self.webviews.is_empty()`
    → `ControlFlow::Exit`。OHOS 不调用 `persist_window_state`。非 OHOS 分支不变。
- 持久化门控：`handle_loop_destroyed` 与 `persist_window_state` 定义及 OHOS 不可编译，
  使用 `#[cfg(all(debug_assertions, not(target_env = "ohos")))]`；`handle_close_requested`
  里的 `persist_window_state()` 调用点同样加 `not(target_env = "ohos")` 条件（或通过外层
  cfg 保证）。`resume_from_state` 的 ohos 早退保留。
- 可见性：`handle_start_cause_init` 在 OHOS 创建根窗口后把
  `view.visibility_after_init = self.is_visible_before_start;`（保持主窗既有逻辑；
  `handle_start_cause_init` 仍令根窗口 `with_visible(false)` 再在 Initialize 后显示）；
  `handle_initialize_msg` 的 `set_visible` 调用：OHOS 用 `view.visibility_after_init`，非 OHOS
  保持 `self.is_visible_before_start`。子窗不走 `handle_start_cause_init`，其
  `visibility_after_init` 为 `mapped.visible`。

### D7 `DesktopService` API 文档

`packages/desktop/src/desktop_context.rs`：`new_window`（`:141`）、`close`（`:182`）、
`close_window`（`:190`）文档追加 OHOS 段落，固定包含：

- 首窗必须 UIAbility；后续 `new_window` 未显式指定 kind 时默认 SubWindow；
- 显式 UIAbility 子窗口要求 desktop form、非空 label/title、module_name；
- 非法配置/构建失败不崩溃，`PendingDesktopContext::try_resolve()` 返回 `Err(Canceled)`，
  `IntoFuture`/`resolve()` 会 panic（提示用 `try_resolve`）；
- 主窗 `close()` 退出应用；子窗 `close()` 调用 destroy-window；
- OHOS 状态持久化禁用、主窗不支持 hide、无装饰不显示标题。

签名不变。

### D8 输入复验分流与 runner 实现

分流结论：

| 输入路径 | 底座现状 | 结论 | 用例 |
|---|---|---|---|
| DOM 点击 | ArkWeb DOM 事件 → Dioxus onclick → IPC → rerender | 能 eval：`document::eval` 执行 `element.click()`，走真实 DOM 事件入口 | `eval.click_roundtrip`（Auto） |
| 物理键盘/软键盘/中文 IME | 设备点击复验不可靠；tao NDK 输入事件不进入 ArkWeb JS DOM 路径，无公开稳定模拟入口 | 其余 manual；不新增 `simulate_*` 输入钩子 | `input.ime_manual`（Manual） |
| 外部文件拖入 | wry `with_drag_drop_overlay(true)` 接收 ArkWeb 不冒泡的 OS 拖拽并转发 `drag_drop_handler`，dioxus 未启用 | 原生接线（D5）+ manual（OS 拖拽无法自动触发） | `input.file_drop_manual`（Manual） |
| 窗口状态 | tao mirror/插件映射 | 直接调真实 API（D2） | `window.minimize_restore`/`window.visible`（SideEffect） |

- TestsPage（`views/tests.rs`）增加 `let mut clicked = use_signal(|| 0u32);`、
  `<button id="runner-click-target" onclick=move |_| clicked += 1>runner click</button>`、
  `<span id="runner-click-state">{clicked}</span>`。
- `eval.click_roundtrip`（Auto）：由 `timeout::with_timeout` 包裹 10s 总超时；用
  `document::eval` 读取 `#runner-click-state` 文本并解析 u32（失败 → Fail("click state
  missing/invalid")）；再 eval `document.getElementById('runner-click-target').click()`；
  轮询 50ms × 100 次（5s 窗口，`futures_timer::Delay::new(Duration::from_millis(50))`）重新
  读取文本直到 `parsed != initial`；成功 Pass；5s 未变化 Fail("click state did not change
  from {initial}")；超时 Fail。不要求恰好 +1（避免重跑残留），不依赖 OS 合成输入。
- Manual 面板（`views/manual.rs`）：OHOS 面板增加按钮“窗口最小化/恢复”“窗口最大化/恢复”
  “尝试隐藏主窗”（调用 `window_ops::perform` 并记录结果/warn）、“状态刷新”、“devtools
  打开/关闭”（`#[cfg(debug_assertions)]`，记录 `is_devtools_open()`；release 显示提示）、
  “print”（`platform::window().webview.print()` 并记录结果）、输入框
  `id="manual-ime-input"`（`oninput` 记录值）。
- runner 测试文件 cfg 结构（每个新测试/扩展函数统一）：

```rust
#[cfg(target_env = "ohos")]
fn test_xxx() -> TestFuture {
    Box::pin(async move {
        use dioxus::mobile::window_ops::{self, WindowKind, WindowOp, WindowOpError};
        // OHOS-only imports（platform::wry::WebViewExtOhos / window_ops）写在此 cfg 块内
        // OHOS 断言与清理逻辑
    })
}
#[cfg(not(target_env = "ohos"))]
fn test_xxx() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}
```

  `use dioxus::mobile as platform;` 仅在 mobile feature 的测试文件/函数内；OHOS 专属
  trait/方法（`WebViewExtOhos`、`WindowBuilderExtOpenHarmony`、`window_ops::perform` 等）
  只在 `#[cfg(target_env = "ohos")]` 块内 import/调用，确保 host-check 的 runner desktop
  构建不解析 OHOS 符号。所有等待使用 `futures_timer::Delay`（无 tokio）。

### D9 WebView 能力验证策略与参数

- `webview.cookie_roundtrip`（SideEffect，总超时 10s）：OHOS 用
  `platform::wry::cookie::Cookie::build(("runner_cookie", "runner-value"))
  .domain("runner.invalid").path("/").build()`，`set_cookie(&cookie)` 返回 Err → Fail；轮询
  `cookies_for_url("https://runner.invalid/")` 每 100ms × 50 次（5s）直到列表中存在
  `name=="runner_cookie" && value=="runner-value"`；轮询错误立即 Fail（或记录最后错误并
  在 5s 失败后 Fail）；超时 Fail("cookie runner_cookie=runner-value not observed")；非 OHOS
  Skip("ohos only")。`delete_cookie` OHOS no-op 只文档化，不加断言。
- `webview.pdf_export`（SideEffect，总超时 30s）：`use platform::wry::WebViewExtOhos;`；
  路径 `harness::report_dir().join("webview-export.pdf")`；`std::sync::mpsc::channel::<bool>()`
  作为 callback 发送端；循环最多 20 次、每次间隔 250ms：若已收到回调直接跳出，否则
  `create_pdf(path_str, None, Box::new(move |ok| { let _ = tx.send(ok); }))` 返回 Err 则记录
  最后错误等待下次重试；成功回调 false → 视为失败并重试剩余次数；循环结束后无 true → Fail
  （附最后错误/回调值）。成功后校验路径存在、`metadata.len() > 0`、读取前 5 字节等于
  `b"%PDF-"`，否则 Fail；成功保留文件。非 OHOS Skip("ohos only")。
- devtools/print 手动：`webview.devtools_manual`（debug：打开后 `is_devtools_open()==true`、
  关闭后 false；OHOS wry 将 `open_devtools`/`close_devtools` 映射 ArkWeb
  `setWebDebuggingAccess(true/false)` 远程调试，无设备端独立 devtools UI；验证记录状态变化与
  平台差异豁免，完整 CDP 为 non-goal）、`webview.print_pdf_manual`（HAP 声明
  `ohos.permission.PRINT` 时 print 出现系统打印对话框；若 runner 按权限 non-goal 未声明该权限，
  hilog 记录 `printPdf: PRINT permission denied` 且无对话框，归档记为 FAIL/权限豁免并保存
  hilog 证据，不得伪造 PASS；拉取 `webview-export.pdf` 通过设备查看器目视或程序化打开（校验
  `%PDF-` 与页面内容）并记录方式）。
- 归档：`notes/manual-tests-ohos.md` 增加 `## 七、Window / Input（窗口、多窗口与输入）
  手动用例`（9 列模板 15 行，见 D11），原 `## 七、统计` → `## 八、统计`，原 `## 八、执行记录`
  → `## 九、执行记录`；§1.4 更新为已归档含“七、Window / Input”，并注明后续 p5 Shortcut
  接入后追加为八并重排统计/执行记录；统计表加 `| Window / Input | 6 | 9 | **15** |`，合计行
  改 `| **合计** | **14** | **15** | **29** |`，说明改“共 29 行，对应 runner Manual 13 条”
  并列出 13 个 id；设备执行后 §九追加 P6 行。逐行备注须含
  `[YYYY-MM-DD <设备序列号> PASS/FAIL]`；未验证/平台不适用项显式写 `未验证/豁免` + 原因，
  未验证项不得声明 PASS。

### D10 08-apis `multiwindow.rs` patch 与挂载

Patch 限两类改动形式（`pub fn app` 与 `#[cfg(target_env = "ohos")]` 分支；按
`notes/ohos-example-patches.md` 规则，OHOS 分支内平台必需适配逐条记录原因）：

1. `fn app` → `pub fn app`（供 runner `#[path]` 挂载）。
2. `onclick` 内窗口取值加 cfg：
   ```rust
   #[cfg(target_env = "ohos")]
   let window = dioxus::mobile::window();
   #[cfg(not(target_env = "ohos"))]
   let window = dioxus::desktop::window();
   ```
3. OHOS 子窗唯一 label 适配（窗口句柄 cfg 分支内）：OpenHarmony
   `windowStage.createSubWindowWithOptions(name, ...)` 同一 name 只能创建一个子窗（重复创建报
   `The subWindow has been created and can not be created again`），因此 OHOS 分支用静态
   `AtomicUsize` 生成 `format!("multiwindow-{N}")` 并
   `Config::new().with_ohos_window_label(label)`；非 OHOS 分支保持
   `window.new_window(VirtualDom::new(popup), Default::default())` 不变。该适配已记录于
   `../notes/ohos-example-patches.md`。

（OHOS 的 `dioxus::desktop` module 仅在 desktop feature；runner OHOS 构建用 `mobile` feature，
`dioxus::mobile` = dioxus-desktop。）

runner 挂载：`examples/mod.rs` 加 `#[path = "../../../../08-apis/multiwindow.rs"] pub mod
multiwindow;` 与 `example_view!(MultiwindowExample, multiwindow);`；`views/example.rs` 静态
match 加 `"multiwindow"`；`catalog.rs` 加条目并以
`#[cfg(any(target_env = "ohos", feature = "desktop"))]` 门控（与 08-apis 模块所用窗口 API 的
feature 边界一致）；`../notes/ohos-example-patches.md` 表格增加 multiwindow 行并更新说明
（当前表为 6 行且写“当前没有 example 需要 cfg 分支”，改为已含 multiwindow 的 cfg 分支、
唯一 label 适配及挂载门控）。

### D11 手动归档 15 行清单与统计

在 `notes/manual-tests-ohos.md` §六之后插入 `## 七、Window / Input（窗口、多窗口与输入）
手动用例`，表格列与 §1.1 一致（9 列），15 行逐条如下：

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---|---|---|---|---|---|---|---|---|
| core | window | 最小化/恢复 | `window.operations_manual` — 主窗最小化与恢复 | **T0** | runner 启动，进入 Manual 面板 | 1. 点“窗口最小化” 2. 从系统入口恢复 3. 点“状态刷新” | ① 窗口最小化 ② 恢复后窗口可见 ③ 状态显示 Normal | 主窗 UIAbility；子窗自动覆盖见 `window.minimize_restore` |
| core | window | 最大化/恢复 | `window.operations_manual` — 主窗最大化与恢复 | **T0** | 同上 | 1. 点“窗口最大化” 2. 点“恢复” 3. 点“状态刷新” | ① 窗口最大化 ② 恢复原尺寸 ③ 状态 Normal | 同上 |
| core | window | 关闭 | `window.operations_manual` — 主窗关闭退出应用 | T1 | 应用运行中 | 1. 点主窗关闭按钮或调用 `window().close()` 2. 查看进程/窗口 | ① 应用退出，无残留窗口/进程 | 主窗 `WindowCloses` 即退出 |
| core | window | 隐藏 | `window.operations_manual` — 主窗 Hide 预期不支持 | T1 | 应用运行中 | 1. 点“尝试隐藏主窗” 2. 查看日志与窗口 | ① 记录 warn/Unsupported ② 窗口仍可见，不伪装隐藏 | 对应 `(UiAbility, Hide)` 不支持 |
| core | window | 无装饰标题 | `window.operations_manual` — 无装饰窗口标题不可见/拒绝 | T1 | 创建 `decorations = false` 子窗 | 1. 调用 `set_title` 2. 观察窗口标题栏 | ① 返回 `UnsupportedTitle` ② 窗口无标题栏 | 有装饰标题由 `window.title` 回归 |
| core | multiwindow | 子窗创建 | `window.multiwindow_manual` — Multiwindow example 新建子窗 | **T0** | runner 首页 → Multiwindow | 1. 点 New Window | ① 出现第二个窗口并显示 popup 内容（h1/p/button） | 首窗仍为 UIAbility |
| core | multiwindow | 子窗操作 | `window.multiwindow_manual` — 子窗标题栏/拖动/缩放/关闭 | T1 | 已创建子窗 | 1. 拖动标题栏 2. 拖边缩放 3. 点关闭 | ① 窗口移动 ② 尺寸变化（API 20+ enableDrag）③ 子窗关闭且主窗仍在 | 低 API/设备不支持时如实记录 |
| core | multiwindow | 独立状态 | `window.multiwindow_manual` — 子窗计数独立 | **T0** | 创建两个子窗 | 1. 分别点击两个子窗内按钮多次 | ① 每个子窗仅自身计数递增，主窗与另一子窗不变 | popup 局部 signal |
| core | input | 物理输入 | `input.ime_manual` — 物理键盘/点击/滚轮 | **T0** | Manual 面板输入框可见，外设可用 | 1. 键盘输入 `ab` 2. 鼠标点击计数按钮 3. 滚轮滚动页面 | ① 输入框显示 `ab` ② 点击计数递增 ③ 页面滚动 | 记录设备外设形态 |
| core | input | 中文 IME | `input.ime_manual` — 中文 IME 组合/提交/退格/光标 | **T0** | 系统已启用中文输入法 | 1. 输入拼音 2. 选候选提交 3. 退格 4. 移动光标 | ① 组合文本可见 ② 提交文本为“你好” ③ 退格/光标位置符合预期 | 记录 IME 名称与 hilog |
| core | input | 软键盘 | `input.ime_manual` — 软键盘与 ime position | T1 | 触屏/手机形态 | 1. 聚焦输入框 2. 调用 `set_ime_position` | ① 软键盘弹出 ② 光标位置随 ime position 调整（不支持形态记录豁免） | 无法触发形态如实记录 |
| core | input | 外部文件拖入 | `input.file_drop_manual` — 外部应用拖入文件 | T1 | 2in1/PC 形态，文件管理器可用 | 1. 从文件管理器拖文件到 runner 窗口 | ① 拖入回调/提示触发；释放后进入选择流程；不支持形态记录不支持 | overlay 已接线，OS 拖拽无法自动触发 |
| core | webview | devtools | `webview.devtools_manual` — debug devtools 开关可视 | T1 | debug 构建 | 1. 点“devtools 打开” 2. 查看状态与界面 3. 点“devtools 关闭” | ① `is_devtools_open()` 为 true（OHOS 无设备端 devtools UI 时记录平台差异豁免） ② 关闭后为 false；release 记录禁用 | `cfg(any(debug_assertions, feature="devtools"))`；OHOS wry 映射 `setWebDebuggingAccess` 远程调试 |
| core | webview | print | `webview.print_pdf_manual` — 系统打印对话框 | T1 | 页面加载完成；HAP 声明 `ohos.permission.PRINT`（未声明时记录权限豁免） | 1. 点“print” | ① 系统打印对话框出现，可取消/确认；缺 PRINT 权限时 hilog `PRINT permission denied` 记 FAIL/权限豁免 | wry `print` page_loaded gate |
| core | webview | PDF 导出 | `webview.print_pdf_manual` — PDF 产物打开校验 | T1 | 已运行 `webview.pdf_export` | 1. hdc 拉取 `report_dir/webview-export.pdf` 2. 打开文件 | ① 大小 >0、以 `%PDF-` 开头、可打开且内容为当前页面（注明目视或程序化校验） | 产物保留在报告目录 |

统计：T0 行 = 1、2、6、8、9、10（6 行）；T1 行 = 3、4、5、7、11、12、13、14、15（9 行）。
统计表新增 `Window / Input`（6/9/15），合计 14 行 + 15 行 = 29 行，T0=8+6=14，T1=6+9=15；
Manual 用例 ID 7+6=13 条（新增 6 条：`window.operations_manual`、`window.multiwindow_manual`、
`input.ime_manual`、`input.file_drop_manual`、`webview.devtools_manual`、
`webview.print_pdf_manual`）。执行记录追加 P6 行格式：
`| 2026-12-16 | 3QC0124C03000791 | total=29 passed=<P> failed=<F> skipped=<S> | P6（窗口/多窗口/输入/WebView）：<说明> |`，
若无设备则按 Gate 记录豁免，不伪造通过。

### D12 文件粒度表

| 文件 | 改动 |
|---|---|
| `packages/desktop/src/window_ops.rs`（新） | D1/D2/D3 纯逻辑 + cfg ohos 运行时 + 宿主机 UT |
| `packages/desktop/src/lib.rs` | `pub mod window_ops;` + 显式 re-export + doc |
| `packages/desktop/src/config.rs` | OHOS label/kind `pub(crate)` 字段、builder/getter、debug always_on_top gating、WindowCloseBehaviour 文档 |
| `packages/desktop/src/webview.rs` | `try_new` fallible；OHOS 非根窗口规范化；per-window `visibility_after_init`；`try_create_window`；`with_drag_drop_overlay(true)` |
| `packages/desktop/src/app.rs` | `handle_new_window` 可失败；`handle_close_requested` OHOS 分支；`handle_initialize_msg` per-window visibility；persist cfg gating；OHOS 根窗口 `visibility_after_init` 设定 |
| `packages/desktop/src/desktop_context.rs` | `new_window`/`close`/`close_window` OHOS 文档 |
| `examples/ohos/example-ohos-runner/src/tests/{mod.rs,window.rs,core.rs,webview.rs,input.rs}`（新 `webview.rs`/`input.rs`） | 5 个 Auto/SideEffect + 6 个 Manual 用例注册与实现 |
| `examples/ohos/example-ohos-runner/src/views/{tests.rs,manual.rs}` | DOM 点击目标；OHOS 手动面板按钮/输入 |
| `examples/ohos/example-ohos-runner/src/{examples/mod.rs,views/example.rs,catalog.rs}` | 挂载 Multiwindow example |
| `examples/08-apis/multiwindow.rs` | `pub fn app` + cfg ohos window 取值 + OHOS 唯一 label（`with_ohos_window_label`）适配 |
| `../notes/ohos-example-patches.md` | 记录 multiwindow patch、唯一 label 适配与挂载 cfg 门控 |
| `../notes/manual-tests-ohos.md` | 七、Window / Input 章节 + 重排 + 统计 + P6 执行记录 |

## Risks and Trade-offs

- [Risk] 设备/tao OHOS 窗口创建在非 desktop form（手机形态）显式 UIAbility 会失败，runner
  `window.minimize_restore`/`window.visible` 主要走 SubWindow；API < 20 时 enableDrag 不可用，
  `set_maximized` 受 FLAG_MAXIMIZABLE guard → Mitigation：SideEffect 断言 mirror；drag 手动
  用例在归档/统计注明 API 20+ 前提；不支持形态记录 Skip/不支持而非伪装 Pass。
- [Risk] `WindowBuilder::with_label(&str)` 与 title 可能不一致 → Mitigation：D3 固定“label
  优先、空白 label 拒绝不回退”；runner 子窗显式 `with_ohos_window_label`。
- [Risk] `set_cookie` 异步 `dispatch_or_queue` → Mitigation：100ms×50 轮询 + 10s 超时，
  不依赖网络域。
- [Risk] `create_pdf` 受 page_loaded gate → Mitigation：250ms×20 重试 + 30s 超时；失败 Fail
  并记录报错。
- [Risk] `primary_monitor().scale_factor()` 与 tao 创建内部 `app.scale()` 可能不一致 →
  Mitigation：映射 UT 用显式 scale 参数；运行时以物理尺寸覆盖；设备行为由 runner/manual
  验证并在 Risk 记录（D3）。
- [Risk] 改动 `webview.rs`/`app.rs` 触碰 W4 共享文件（p4 已合并至 `b22bebf3c`）→ Mitigation：
  改动限 OHOS cfg 分支/新模块，host check 矩阵验证；由 PM 在 W4 merge 门控。
- [Risk] runner `Dioxus.toml` 含 `READ_PASTEBOARD` 而签名 `allowed-acls: []` → Mitigation：
  沿用 §9.2 waiver（临时无 permissions 构建并记录），不改签名/不加 ACL。
- [Risk] 输入类（中文 IME、外部拖入）受设备形态限制无法自动断言 → Mitigation：D8 分流为
  manual 并入档，不支持项如实记录。
- [Risk] `handle_new_window` 失败后 sender 必须及时 drop，否则 `try_resolve` 挂起 →
  Mitigation：`try_create_window` 失败路径显式 drop sender；runner 断言 2s 内返回
  `Err(Canceled)`。

## Migration Plan

- 无数据/配置迁移；无需修改用户代码即可编译。
- 新增 API 均为追加：`window_ops` 模块及其 re-export、`Config` 的 cfg ohos 方法（getter 未
  设置时返回 `None`）、`WebviewInstance` 私有结构调整。`WindowCloseBehaviour` 在 OHOS 的
  `WindowHides` 语义变为 warn（主窗）而不改变类型。
- OHOS debug 的 `always_on_top` 默认值变化仅影响 OHOS（不再自动置顶）。
- runner 与 manual 归档在实现后执行设备验证并填执行记录；无设备按 Gate 记录豁免。

## Open Questions

- 无。

## Test Design

### 测试策略

- **宿主机 UT**：`cargo test -p dioxus-desktop --lib window_ops`，全量覆盖 D1–D3 纯类型/
  映射/校验/错误文案；使用 `tao::window::WindowBuilder::new().with_title("t").with_inner_size(tao::dpi::LogicalSize::new(100.0, 100.0)).with_position(tao::dpi::LogicalPosition::new(10.0, 20.0)).window` 构造 `WindowAttributes`。
- **宿主机编译检查**：`scripts/host-check.ps1`（runner default/mobile/desktop/autotest、
  `dioxus --features desktop`）；runner desktop 构建必须不解析 OHOS-only 符号（D8 cfg 结构）。
- **aarch64 目标检查**：`cargo check -p example-ohos-runner --target
  aarch64-unknown-linux-ohos --features "mobile autotest"`。
- **设备 runner**（`--features "mobile autotest"`）：新增 5 个 Auto/SideEffect + 6 个 Manual，
  加既有 18 条回归（`window.title` 扩展）；报告 schema 三通道不变。Manual 返回
  `Skip("manual: <reason>")`。
- **Manual 归档**：D11 的 15 行在执行后填结果，备注含 `[YYYY-MM-DD 序列号 PASS/FAIL]`；
  环境/权限/设备形态限制项显式记录 `未验证/豁免` + 原因与可复核证据，不伪造 PASS；无设备按
  Gate 豁免。
- **源码审阅/编译校验项**：cfg 隔离、无 tokio、文档固定片段、overlay 接线、devtools cfg、
  persist/always_on_top gating。

### Runner 用例清单

| ID | 类别 | 文件 | 超时 | 关键断言/步骤 |
|---|---|---|---|---|
| `window.minimize_restore` | SideEffect | `tests/window.rs`（扩展） | 15s | Config getter（label/kind）；创建 SubWindow label `runner-minimize`，等待 `try_resolve` 5s；`kind_of==SubWindow`、id!=Some(0)；Minimize→is_minimized true/state Minimized，Restore→false/Normal；Maximize→is_maximized true/state Maximized，Restore→false/Normal；ToggleMaximized→true→false；Close→Ok |
| `window.visible` | SideEffect | `tests/window.rs`（扩展） | 15s | 主窗 `kind_of==UiAbility`、id==Some(0)；`perform(main, Hide)` Err(Unsupported)；`perform(main, Close)` Err(MainWindowCloseRequiresAppEvent)；创建 `visible=false` 子窗，resolve 后 Delay 1000ms，`is_visible()==false`，`perform(Show)` 后 Delay≤200ms `is_visible()==true`、`perform(Hide)` 后 false；空白 label 子窗 `try_resolve` 2s 内 Err(Canceled)；创建 `decorations=false` 子窗，`set_title` Err(UnsupportedTitle)；默认 kind（未显式 `with_ohos_window_kind`）子窗 `kind_of==SubWindow` 且 id!=Some(0)；清理 Close |
| `window.title` | SideEffect | `tests/window.rs`（扩展回归） | 10s | 主窗 `window_ops::set_title(&main, "runner-title-p6")` 返回 Ok 且 `window.title()=="runner-title-p6"` |
| `window.inner_size` | SideEffect | `tests/window.rs` | 不变 | 既有回归 |
| `eval.click_roundtrip` | Auto | `tests/core.rs` | 10s | D8：读初始值，DOM click，50ms×100 轮询状态变化 |
| `webview.cookie_roundtrip` | SideEffect | `tests/webview.rs`（新） | 10s | D9：Domain cookie 写入并 100ms×50 轮询读回 |
| `webview.pdf_export` | SideEffect | `tests/webview.rs`（新） | 30s | D9：250ms×20 重试导出，校验 `%PDF-` 与 size>0 |
| `window.operations_manual` | Manual | `tests/window.rs` | — | 最小化/恢复、最大化/恢复、主窗关闭退出、主窗隐藏不支持、无装饰标题 |
| `window.multiwindow_manual` | Manual | `tests/window.rs` | — | Multiwindow example 子窗创建/标题栏/拖动缩放/关闭/独立计数 |
| `input.ime_manual` | Manual | `tests/input.rs`（新） | — | 物理键盘/点击/滚轮、中文 IME、软键盘与 ime position |
| `input.file_drop_manual` | Manual | `tests/input.rs` | — | 外部文件拖入（2in1/PC；不支持形态记录） |
| `webview.devtools_manual` | Manual | `tests/webview.rs` | — | debug devtools 开关可视验证；release 禁用记录 |
| `webview.print_pdf_manual` | Manual | `tests/webview.rs` | — | 系统打印对话框 + PDF 产物打开 |

### Spec → Test 映射

| Scenario | Test Function | Type | 期望值（可判定） | 期望值来源 |
|---|---|---|---|---|
| ohos-window-operations / 子窗最小化与恢复 | `window.minimize_restore`；`window_ops::tests::state_from_flags_covers_all_combinations` | runner-side-effect + unit | Minimize 后 `is_minimized()==true`、`state_of==Minimized`；Restore 后 `false`、`Normal` | tao OHOS `set_minimized` mirror（`deps-tauri3/tao/src/platform_impl/ohos/window.rs`）＋ spec 窗口状态枚举转换 |
| ohos-window-operations / 子窗最大化与恢复 | `window.minimize_restore`；`restore_action_maps_every_state` | runner-side-effect + unit | Maximize 后 `is_maximized()==true`、`state_of==Maximized`；Restore 后 `false`、`Normal` | tao OHOS `set_maximized` mirror 与 FLAG_MAXIMIZABLE guard |
| ohos-window-operations / 最大化翻转 | `window.minimize_restore`；`operation_support_matrix_is_exact` | runner-side-effect + unit | Normal 上 Toggle 两次：`is_maximized()` true→false；`operation_support(SubWindow, ToggleMaximized)==Supported` | tao `is_maximized` mirror；spec 支持矩阵 |
| ohos-window-operations / 主窗隐藏不支持 | `window.visible`；`operation_support_matrix_is_exact` | runner-side-effect + unit | `operation_support(UiAbility, Hide)==Unsupported("the main UIAbility window has no window-level hide API")`；`perform(main, Hide)==Err(Unsupported{op:Hide,kind:UiAbility,reason:同串})`；主窗 `is_visible()` 仍 true | spec 窗口操作支持矩阵固定 reason |
| ohos-window-operations / 子窗隐藏与显示 | `window.visible` | runner-side-effect | `perform(SubWindow, Hide)` 后 `is_visible()==false`；`perform(Show)` 后 `true` | tao SubWindow `set_visible` mirror |
| ohos-window-operations / 子窗关闭销毁 | `window.minimize_restore`（Close 段） | runner-side-effect | `perform(sub, Close)==Ok(())`；`window_id()==Some(n)` 且 n!=0 | tao `Window::close` 非 id0 destroy-window；plugin-window 拒绝 destroy id0 |
| ohos-window-operations / 主窗关闭需应用事件 | `window.visible` | runner-side-effect | `perform(main, Close)==Err(MainWindowCloseRequiresAppEvent)`；`window_id()==Some(0)` 且窗口仍在 | spec 窗口操作支持矩阵＋tao window_id 主窗 0 |
| ohos-window-operations / 关闭请求按行为处理 | 源码审阅 `app.rs::handle_close_requested`；`window.operations_manual` | compile-check + manual | 主窗 `WindowCloses` → `ControlFlow::Exit`；主窗 `WindowHides` → `tracing::warn!` 且不调用 `set_visible(false)`；子窗 `WindowHides` → `set_visible(false)`；子窗 `WindowCloses` → `WindowExtOpenHarmony::close()` | `app.rs:219-244` 现有分支 + spec 窗口关闭请求映射 |
| ohos-window-operations / 状态优先级组合 | `state_from_flags_covers_all_combinations` | unit | `(min,max,fs)`：`000→Normal`、`010→Maximized`、`100→Minimized`、`110→Minimized`、`001/011/101/111→Fullscreen` | spec 窗口状态枚举转换＋D2 真值表（tao `fullscreen()`/`is_maximized()` mirror） |
| ohos-window-operations / 恢复动作映射 | `restore_action_maps_every_state` | unit | `Normal→None`、`Minimized→RestoreMinimized`、`Maximized→RestoreMaximized`、`Fullscreen→ExitFullscreen` | spec 窗口状态枚举转换＋tao setter 对应关系 |
| ohos-window-operations / 无装饰标题不支持 | `window.title`；`title_support_requires_decorations`；`window_op_error_display_is_stable` | runner-side-effect + unit | `title_support(false)==Unsupported("window title is not displayed when decorations are disabled")`；`set_title` 返回 `Err(UnsupportedTitle(同串))`；Display 为 `window title operation is unsupported: window title is not displayed when decorations are disabled` | spec 无装饰窗口标题固定 reason＋tao `is_decorated()` |
| ohos-window-operations / 有装饰标题成功 | `window.title` | runner-side-effect | `set_title(&main,"runner-title-p6")==Ok(())`；`main.title()=="runner-title-p6"` | tao OHOS `Window::set_title` intent mirror＋plugin-window set-title |
| ohos-window-operations / 不支持特性标记 | `feature_support_marks_noop_apis_unsupported` | unit | AlwaysOnBottom→`"always_on_bottom is a no-op on OHOS"`；SetCursorPosition→`"set_cursor_position is not supported on OHOS"`；StatePersistence→`"window state persistence is disabled on OHOS"` | tao OHOS `set_always_on_bottom` warn no-op、`set_cursor_position` Err(NotSupported)；app.rs `resume_from_state` ohos 早退 |
| ohos-window-operations / OHOS 禁用状态持久化 | 源码审阅 `app.rs` cfg + 目标构建符号检查 | compile-check | `handle_loop_destroyed`/`persist_window_state` 定义与调用点均受 `cfg(all(debug_assertions, not(target_env = "ohos")))`；OHOS 目标无 `persist_window_state` 调用、不生成 `window-state.json` | `app.rs:514-530` 现状＋OHOS `resume_from_state` 早退 |
| ohos-window-operations / OHOS debug 不默认置顶 | 源码审阅 `config.rs::Config::new` | compile-check | always_on_top 赋值块位于 `#[cfg(not(target_env = "ohos"))]`；OHOS debug 默认无 `always_on_top` | `config.rs:103-106` 现状＋tao `set_always_on_top` 需 WINDOW_TOPMOST/子窗报错 |
| ohos-window-operations / 背景色参数映射 | `child_window_config_maps_background_color_and_transparency`；`background_color_argb` 边界 UT | unit | `(true,Some((255,128,0,200)))→Some(0x00000000)`；`(true,None)→Some(0x00000000)`；`(false,Some((255,128,0,200)))→Some(0xC8FF8000)`；`(false,None)→None` | tao OHOS `rgba_to_ohos_color` 规则 |
| ohos-multi-window / 首窗默认 UIAbility | `window.visible` | runner-side-effect | `kind_of(&main_win)==WindowKind::UiAbility`；`window_id()==Some(0)` | tao `window.rs:946-947` 首窗默认 UIAbility＋主窗 id 0 |
| ohos-multi-window / 后续默认 SubWindow | `window.visible`；`window.minimize_restore`；`window.multiwindow_manual` | runner-side-effect + manual | 未指定 kind 的新窗 `kind_of(sub)==WindowKind::SubWindow` 且 `window_id()!=Some(0)`；显式 kind getter 断言同前 | tao `window.rs:946-947` 后续默认 SubWindow |
| ohos-multi-window / 显式 UIAbility 前置条件文档化 | 源码审阅 `Config::with_ohos_window_label`/`with_ohos_window_kind` 与 `DesktopService::new_window` 文档 | doc-review | 文档同时包含固定片段：`first window`、`UIAbility`、`SubWindow`、`desktop form`、`non-empty`、`module_name` | tao `platform/ohos.rs:153-172` trait 文档＋spec 首个窗口与多窗口约束 |
| ohos-multi-window / 逻辑尺寸按 DPI 换算 | `child_window_config_maps_logical_size_at_scale` | unit | 320×240@2.0→`(640,480)`；200×100@1.5→`(300,150)` | tao dpi `to_physical::<i32>(scale)` 换算规则 |
| ohos-multi-window / 物理尺寸透传 | `child_window_config_keeps_physical_size` | unit | PhysicalSize(1280,720)@2.0→`(1280,720)` | tao dpi `PhysicalSize` 不缩放 |
| ohos-multi-window / 默认尺寸与位置 | `child_window_config_defaults_match_tao` | unit | width=800,height=600,x=100,y=100 | tao OHOS 窗口默认 (800,600)/(100,100) |
| ohos-multi-window / 名称取 label 否则 title | `child_window_config_uses_label_then_title` | unit | label `" popup "`+title `"T"`→`"popup"`；label None+title `" My Window "`→`"My Window"` | spec 子窗口配置映射＋tao label 优先规则（`platform/ohos.rs:153`） |
| ohos-multi-window / 背景色与透明映射 | `child_window_config_maps_background_color_and_transparency` | unit | 同“背景色参数映射”；`transparent=true,bg Some` 字段 `transparent==true` | tao `rgba_to_ohos_color` 规则 |
| ohos-multi-window / flags 透传 | `child_window_config_preserves_flags` | unit | decorations/resizable/visible/maximized/fullscreen/transparent 逐一等于输入；fullscreen=Some→true、None→false | spec 子窗口配置映射 |
| ohos-multi-window / 空白名称拒绝 | `child_window_config_rejects_empty_name`；`window.visible` | unit + runner-side-effect | map 返回 `Err("window name must not be empty")`（label `"   "` 且 title `"T"` 不回退）；2s 内 `try_resolve()==Err(Canceled)` | spec 子窗口配置校验固定消息 |
| ohos-multi-window / 非正尺寸拒绝 | `child_window_config_rejects_non_positive_dimensions` | unit | width=0 / height=0 / 负数 → `Err("window width and height must be positive")` | spec 子窗口配置校验固定消息 |
| ohos-multi-window / 非法缩放因子拒绝 | `child_window_config_rejects_invalid_scale` | unit | NaN、+∞、-∞、0.0、-1.0 → `Err("scale factor must be positive and finite")` | spec 子窗口配置校验固定消息 |
| ohos-multi-window / Config 携带 OHOS label/kind | `window.minimize_restore`（创建前 getter 断言） | runner-side-effect | `cfg.ohos_window_label()==Some("runner-minimize")`；`cfg.ohos_window_kind()==Some(WindowKind::SubWindow)`；创建后 `kind_of==SubWindow` | spec OHOS 窗口配置 API＋tao `with_label`/`with_window_kind`（`platform/ohos.rs:176-188`） |
| ohos-multi-window / 非法配置不崩溃 | `window.visible`（空白 label 段） | runner-side-effect | 2s 内 `try_resolve()==Err(Canceled)`；应用存活，随后 `Show`/`Close` 断言仍通过 | spec new_window 失败语义＋futures-channel oneshot Canceled |
| ohos-multi-window / 子窗 visible=false 保持隐藏 | `window.visible` | runner-side-effect | resolve 后 Delay 1000ms `is_visible()==false`；`perform(Show)` 后 200ms 内 `is_visible()==true` | spec 子窗初始可见性＋tao `is_visible` mirror |
| ohos-multi-window / 多次 new_window 各自独立 | `window.multiwindow_manual`（D11 行 6–8） | manual | 两次 New Window 后 2 个子窗；各点按钮后两个子窗计数分别独立变化（各自显示 1/2），主窗与其他子窗不变；OHOS 示例用唯一 `with_ohos_window_label("multiwindow-N")` 通过子窗名唯一约束 | `examples/08-apis/multiwindow.rs` popup 局部 signal＋OHOS `createSubWindowWithOptions` 名称唯一约束 |
| ohos-multi-window / new_window/close 文档 | 源码审阅 `desktop_context.rs` 文档 | doc-review | 文档同时包含固定片段：`UIAbility`、`SubWindow`、`Canceled`、`exit`、`destroy`、`persistence` | tao 首窗/close 规则＋spec 多窗口示例与文档 |
| ohos-input-verification / 点击目标往返 | `eval.click_roundtrip` | runner-auto | 初始文本解析为 u32 n；点击后 50ms×100（5s，总 10s）内文本解析为 m 且 `m != n`；返回 `Pass` | TestsPage 点击信号初始 0、onclick +1 |
| ohos-input-verification / 点击失败判 Fail | `eval.click_roundtrip`（失败分支） | runner-auto | 目标缺失/文本解析失败/5s 未变化/超时 → `TestOutcome::Fail(msg)` 且 `msg` 非空 | harness `TestOutcome` + spec 点击失败判 Fail |
| ohos-input-verification / OHOS 启用 drag-drop overlay | 源码审阅 `webview.rs` + aarch64 check | compile-check | `!cfg.disable_file_drop_handler` 分支在 `cfg(target_env="ohos")` 下调用 `with_drag_drop_overlay(true)` 后再 `with_drag_drop_handler(file_drop_handler)` | wry `WebViewBuilderExtOhos::with_drag_drop_overlay`；spec 外部文件拖入接线 |
| ohos-input-verification / 禁用 handler 不启用 overlay | 源码审阅 `webview.rs` | compile-check | `disable_file_drop_handler == true` 分支中无 `with_drag_drop_overlay` 且无 `with_drag_drop_handler` 调用 | `webview.rs:426` 现有分支 |
| ohos-input-verification / 键盘与 IME 手动验证 | `input.ime_manual`（D11 行 9–11） | manual | `input.ime_manual` 在 runner 注册且 run 返回 `Skip("manual: <reason>")`；归档 3 行备注含 `[YYYY-MM-DD 序列号 PASS/FAIL]`，无法自动驱动/形态不适用项显式 `未验证/豁免` + 原因 | spec 输入复验分流结论＋manual 模板 §1.1/§1.2 |
| ohos-input-verification / 外部文件拖入手动验证 | `input.file_drop_manual`（D11 行 12） | manual | 用例已注册；归档行备注含 `[YYYY-MM-DD 序列号 PASS/FAIL]` 或显式“未验证/豁免”+原因 | spec 输入复验分流结论＋wry overlay |
| ohos-input-verification / 不新增合成输入钩子 | 源码审查 `rg "simulate_"`（`window_ops`/runner tests） | source-review | 命中数 0 个输入模拟函数；`window_ops` 无注入 API；点击用例使用 `document::eval` 的 `click()` | spec 输入复验分流结论 |
| ohos-input-verification / 手动记录归档 | 检查 `notes/manual-tests-ohos.md` | file-check | 存在 `## 七、Window / Input`；15 行表格；`## 八、统计` 含 `| Window / Input | 6 | 9 | **15** |` 与 `| **合计** | **14** | **15** | **29** |`；`## 九、执行记录` 存在；§1.4 列出七、Window / Input | `notes/manual-tests-ohos.md` 模板 §1.1/§1.4＋D11 清单 |
| ohos-webview-capabilities / Domain cookie 读回 | `webview.cookie_roundtrip` | runner-side-effect | `set_cookie` 返回 Ok；100ms×50（5s，总 10s）内 `cookies_for_url("https://runner.invalid/")` 返回列表中含 `name=="runner_cookie" && value=="runner-value"`；返回 Pass | wry `set_cookie`（lib.rs:2407/ohos/mod.rs:2438）与 `cookies_for_url`（lib.rs:2380/ohos/mod.rs:2484）Domain 解析规则 |
| ohos-webview-capabilities / cookie 失败判 Fail | `webview.cookie_roundtrip`（失败分支） | runner-side-effect | `set_cookie` Err、轮询 Err、或 5s 无匹配 → `TestOutcome::Fail(msg)` 且 `msg` 非空 | harness `TestOutcome`＋spec cookie 失败判 Fail |
| ohos-webview-capabilities / delete_cookie OHOS no-op 文档 | 源码/文档审阅（wry OHOS cookie 实现） | doc-review | 文档明确 OHOS `delete_cookie` 为空操作、无 runner 自动断言 | wry OHOS `delete_cookie` no-op 实现 |
| ohos-webview-capabilities / PDF 导出有效文件 | `webview.pdf_export` | runner-side-effect | callback==true；`report_dir()/webview-export.pdf` 存在；`len>0`；前 5 字节==`b"%PDF-"`；返回 Pass | wry `create_pdf`（lib.rs:3017/ohos/mod.rs:2592）＋PDF magic `%PDF-` |
| ohos-webview-capabilities / 页面未加载 PDF 拒绝 | `webview.pdf_export`（重试/失败分支） | runner-side-effect | 250ms×20（5s）内重试；若仍 Err 或 callback false → `Fail(msg)`，`msg` 含最后错误/回调值 | wry `create_pdf` page_loaded gate Err 文本 |
| ohos-webview-capabilities / debug devtools 开关 manual | `webview.devtools_manual`（D11 行 13） | manual | 面板打开后 `is_devtools_open()==true`，关闭后 false；OHOS 无设备端 devtools UI（wry 映射 ArkWeb `setWebDebuggingAccess` 远程调试）时记录状态变化与平台差异豁免；归档备注记录结果；release 记录禁用 | wry `open_devtools`/`is_devtools_open`（lib.rs:2438）＋`cfg(any(debug_assertions, feature="devtools"))` |
| ohos-webview-capabilities / release 禁 devtools | 源码审阅 devtools cfg + 构建检查 | compile-check | WebView devtools 方法受 `cfg(any(debug_assertions, feature = "devtools"))` 约束；默认 release 无 devtools 入口 | wry `src/lib.rs:2438` cfg 条件 |
| ohos-webview-capabilities / print 系统对话框 manual | `webview.print_pdf_manual`（D11 行 14–15） | manual | HAP 声明 `ohos.permission.PRINT` 时系统打印对话框可见；未声明时记录 hilog `printPdf: PRINT permission denied` 与 FAIL/权限豁免证据，不伪造 PASS；`report_dir()/webview-export.pdf` 可打开且以 `%PDF-` 开头（归档注明目视或程序化校验方式） | wry `print`（lib.rs:2375/ohos/mod.rs:2166）page_loaded gate＋spec print 验证 |
| ohos-webview-capabilities / 设备验证结果入档 | 检查 `notes/manual-tests-ohos.md` §九 + runner report | file-check + runner | §九 追加 P6 行含日期、设备序列号、`total=29` 且 passed+failed+skipped=29；`test-report.ndjson`/JSON/hilog `DioxusRunner` 字段与既有 schema 一致 | `notes/manual-tests-ohos.md` 执行记录模板＋harness 三通道 schema |

### 补充边界 UT（随所属组覆盖，无独立 Scenario）

- `window_kind_labels_are_stable`：`UiAbility.as_str()=="UIAbility"`、`SubWindow.as_str()=="SubWindow"`。
- `window_op_error_display_is_stable`：三类错误 `to_string()` 等于 D1 固定文案。
- `title_support_requires_decorations`：`title_support(true)==Supported`、`title_support(false)==Unsupported("window title is not displayed when decorations are disabled")`。
- `child_window_config_rejects_invalid_scale`：含 `f64::INFINITY`、`f64::NEG_INFINITY`、`f64::NAN`、`0.0`、`-1.0`。
- `child_window_config_maps_background_color_and_transparency`：含 `(true, None)→Some(0)` 与 `(false, None)→None`。

## Task Signals

tags: [async, ohos]
routed_skills: [rust-async, rust-ohos]
