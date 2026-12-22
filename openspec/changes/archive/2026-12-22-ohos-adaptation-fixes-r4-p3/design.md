# Design: ohos-adaptation-fixes-r4-p3

## Context

- 主仓基线：tag `ohos-baseline-p10`（`acd0995a5`），工作区干净（仅未跟踪 r4 openspec 目录）。
- 已同步依赖树：`D:\xuqiu\dioxus-ohos\deps-tauri3`（新 ohdev：tao `f667d9d3`、wry `2abf093`、
  openharmony-ability `2a74f81d`；保留 round3 本地补丁；基线快照
  `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`）。companion 仓
  `ljy9812/dioxus-ohos-deps` 待同步（沿用既有授权，经 `gh` API）。
- 仓外脚本/记录：`D:\xuqiu\dioxus-ohos\scripts\{env.ps1,host-check.ps1}`、
  `D:\xuqiu\dioxus-ohos\notes\{ohos-setup.md,manual-tests-ohos.md}`（manual-tests 当前最后一章为
  `## 十八、...`，新章为十九）。
- 已核实源码事实（以同步后源码为准）：
  - tao `window.rs:3166-3177` `drag_window` 记录 debug 后 `Ok(())`；`tao/src/window.rs:1489-1494`
    文档只列 iOS/Android 返回 `NotSupported`。`ExternalError::NotSupported(NotSupportedError)`
    的 `Display` 为 `the requested operation is not supported by Tao`（`tao/src/error.rs:80-83`）。
  - tao `window.rs:2968-2970` `set_window_icon` 仅 `log::warn!`；`seed_creation_attrs`
    （1639-1790）用 `ohos_pure::CreationInput.window_icon: Option<()>` 与
    `CreationPlan.icon_ignored` 记录忽略；`tao/src/platform_impl/ohos/mod.rs:71`
    `PlatformIcon = NoIcon`。`tao/src/icon.rs`：`RgbaIcon { rgba, width, height }` 字段
    `pub(crate)`，`Icon { inner: PlatformIcon }` 为 `Clone`，`Icon::from_rgba` 已校验
    非零/长度/像素数。
  - plugin-window `WindowIconRequest { window_id: i64, rgba: Vec<u8>, size: u32 }`（`Clone`，
    `validate`：`window_id >= 0`、`size <= 1024`、`rgba.len() == size*size*4`），
    `WindowClient::set_window_icon(request)` 发 `"set-window-icon"`。ArkTS
    `WindowPlugin.ets:728-743` 对非 UIAbility 窗口抛 `"Window icons require a UIAbility window"`；
    `WindowIcon.ets` 对 `sdkApiVersion < 22` 或 `deviceType` 非 `2in1`/`pc` 抛
    `"Runtime window icons require API 22+ on PC/2in1"`，`size === 0` 读取
    `abilityInfo.iconId || applicationInfo.iconId` 恢复默认图标，否则 `setMissionWindowIcon`。
    Rust 侧已有 `openharmony_ability::sdk_api_version() -> i32` 与
    `openharmony_ability::is_desktop_form() -> bool`。
  - tao `window.rs:2864-2903` `set_always_on_top` 先写 `always_on_top` 位再派发
    `set_window_topmost`；`is_ui_ability_window()`（2580）覆盖 id 0 主窗与独立
    `NativeWindowAbility` 实例；`set_minimizable/set_maximizable/set_closable`（2579-2620）
    已以 `is_ui_ability_window()` 早退并记录日志。ArkTS `set-topmost` 调用
    `setWindowTopmostForWindow`，子窗口由 ArkTS 抛错。`seed_creation_attrs` 在
    `plan.always_on_top` 时调用 `set_always_on_top(true)`。
  - wry `ohos/mod.rs:3130-3133` `delete_cookie`、`3374-3388` `focus_parent` 均 warn 后
    `Ok(())`；`wry/src/error.rs` 的 `OpenHarmonyWebviewError(String)` 仅
    `#[cfg(target_env = "ohos")]`，host 侧不能构造该枚举值；`wry/src/ohos_pure.rs` 以
    `#[cfg(any(target_env = "ohos", test))]` 编译，已有 `#[cfg_attr(not(test), allow(dead_code))]`
    的纯 helper 先例。`wry/src/lib.rs:2470-2496` 与 `2768-2780` 文档仍写 no-op。
  - 根 `Cargo.toml`：13 个 08-apis 示例声明 `required-features`（12 个 `["desktop"]`，
    `wgpu_child_window` 为 `["gpu", "desktop"]`，行 956-1068）；package `dioxus-examples`
    的 features：`default = ["desktop"]`、`desktop = ["dioxus/desktop"]`、
    `mobile = ["dioxus/mobile"]`、`gpu = ["dep:ouroboros", "dep:wgpu"]`。dx OHOS 始终
    `--no-default-features --features mobile`（p1 不改变该策略）。
  - 5 个 OHOS 可用示例：`custom_menu.rs`（`#[cfg(not(target_env="ohos"))]` 用 desktop/muda，
    `#[cfg(target_env="ohos")]` 用 `dioxus::mobile` 与 `LaunchBuilder::mobile()`）、
    `multiwindow.rs`（`dioxus::launch(app)`；OHOS `AtomicUsize` 递增 label
    `multiwindow-N` + `pending.resolve().await` + `dioxus::logger::tracing::warn!`）、
    `multiwindow_with_tray_icon.rs`（#9：69-78 行 `new_window(..., Default::default())` 丢弃
    pending、无 label）、`notification.rs`（`all(target_env="ohos", any(feature="mobile",
    feature="desktop"))` 分支 + fallback + `#[cfg(test)]` UT）、`shortcut.rs`（
    `dioxus::desktop`/`dioxus::mobile` 平台别名 + 各自 `main`）。8 个 desktop-only 示例
    顶层无条件 `use dioxus::desktop::...`。
  - 8 个 desktop-only 示例：`window_popup`、`custom_html`、`window_event`、`overlay`、
    `video_stream`、`window_focus`、`window_zoom`、`wgpu_child_window`。
  - runner：`examples/ohos/example-ohos-runner/src/harness/report.rs:22-26`
    `ReportWriter::start()` 用 `let _ = fs::write(dir.join(NDJSON_FILE), "");`；`append`/
    `finish` 已用 `hilog::warn`；`hilog::warn` 在 host 打印到 stdout；`harness::mod.rs`
    测试已有 `set_base_path` + `ReportWriter::start()` 用法。
  - 3 个 `examples/ohos/*/Cargo.toml` 在 `[target.'cfg(target_env = "ohos")'.dependencies]`
    使用 `../../../../deps-tauri3/...`；`examples/ohos/` 下无 README。根
    `[workspace.dependencies]` 已有 `wry`/`tao` 的 `../deps-tauri3/...` 条目（p3 不改
    workspace.dependencies）。
- **#54 已由上游同步解决（仅记录，不修代码）**：新 wry 在 `ohos/mod.rs:1994/2008/2010/2537`
  读取并传递 `drag_drop_overlay` 到 `create_req.drag_drop_overlay`，ArkTS
  `WebviewBuilder.ets:827-842,900` 与 `WebviewContracts.ets:164` 已实现 overlay Stack 与
  拖拽事件处理；主仓 `packages/desktop/src/webview.rs:526-531` 的
  `with_drag_drop_overlay(true)` 调用无需改动（p3 不碰 `packages/**`）。
- **§6 核实结论（记录到 notes 第十九章）**：
  1. #53 根窗口 `headless=true`：按设计（根窗先隐藏、WebView init 后显示），不修。
  2. #54 drag-drop overlay：上游已实现，不修。
  3. #55 `window_id().unwrap_or(0)`：tao 所有创建路径均赋 `Some(id)`，回退不可达；主仓卫生项由 p2 处理。
  4. #56 subsecond OHOS 沙箱 dlopen：需真机验证，记录计划，无设备证据不改代码。
  5. #57 `/data/local/tmp/dx/` 可写性：真机 `ls -ld` 为 `drwxrwx--x shell shell`；app 沙箱
     独立 uid 仅可遍历/读，由 p2 增加探测/可配置化。
  6. `@ohos-rs/ability*@beta.11` 二进制内容：仅 vendored 源码可反证，记录不修。
  7. #8 示例 `required-features`：已实跑确认报错 `target 'custom_menu' in package
     'dioxus-examples' requires the features: 'desktop'`，确为真 bug，本 phase 修复。
  8. `wry/transparent`、`wry/devtools` OHOS 行为：新 wry 已有实现，记录不修。
- 编译/测试边界：`tao/src/ohos_pure.rs` 与 `wry/src/ohos_pure.rs` 仅依赖 `std` 与 crate
  本地类型，host `cargo test -p tao --lib` / `cargo test -p wry --lib` 可覆盖纯 helper；
  `platform_impl/ohos/**` 与 `wry/src/ohos/mod.rs` 仅 OHOS target 编译，其接入逻辑通过
  OHOS-target `cargo check` 与 `#[cfg(all(test, target_env = "ohos"))]` 设备 UT 覆盖。
  deps host 测试需 `$env:LIB = "D:\xuqiu\dioxus-ohos\p3-host-stubs\target\host-stub-libs;$env:LIB"`
  且按 crate 执行 `cargo test -p <crate> --lib`。
- PB 查询：`⚠️ PB-A unavailable`、`⚠️ PB-C unavailable`（本会话无可用 bot-brain 图谱；
  设计以同步后源码核实为准）。

## Goals / Non-Goals

**Goals**
- #16/#17/#18/#25：tao/wry 降级 API 显式化或实现，签名保持兼容，host UT 覆盖决策逻辑。
- #8：13 个 08-apis 示例在 OHOS `--no-default-features --features mobile` 下全部
  `cargo check` 通过，桌面默认构建与示例运行时行为不变。
- #9：`multiwindow_with_tray_icon.rs` 与 `multiwindow.rs` 对齐 label 与 pending 消费。
- #68：`examples/ohos/*` 路径依赖布局有可复核说明；#92：报告清空失败可观测。
- companion 仓同步、pin 更新、notes 第十九章与 `patches/upstream` 记录完成。

**Non-Goals**
- 不修改主仓 `packages/**`（p1/p2 负责）；不改变 dx OHOS feature 注入策略。
- 不为 #17 实现 cookie 单条删除或 parent-focus 的替代语义（平台无对应 API，按显式错误降级）。
- 不修改 `deps-tauri3` 的公开函数签名（`set_window_icon`/`set_always_on_top` 保持 `()`，
  `drag_window`/`delete_cookie`/`focus_parent` 保持 `Result` 返回类型）。
- 不处理 #54（已由上游解决）；不执行 #56 真机测试（只写计划并标注「待真机验证」）。
- 不重生成 patch series（PM 在全部 phase 提交后执行 `generate-patches.ps1` /
  `validate-patches.ps1`）。

## Decisions

### D1（#16）tao `drag_window` 显式返回 `NotSupported`
- 在 `tao/src/ohos_pure.rs` 增加纯 helper：
  `pub(crate) fn drag_window_result() -> Result<(), crate::error::ExternalError>`，实现为
  `Err(ExternalError::NotSupported(NotSupportedError::new()))`（同 crate 可构造
  `pub(crate)` 的 `NotSupportedError::new()`）。
- `tao/src/platform_impl/ohos/window.rs::drag_window` 保留说明性 `log::debug!`（说明
  `startMoving` 只能在 ArkTS `onTouch` 中调用）并返回 `ohos_pure::drag_window_result()`。
- `tao/src/window.rs::drag_window` 文档平台差异增加 OpenHarmony 始终返回
  `ExternalError::NotSupported`。
- host UT：`drag_window_result_is_not_supported` 断言 `matches!(..., Err(ExternalError::NotSupported(_)))`
  且 `err.to_string() == "the requested operation is not supported by Tao"`。

### D2（#17）wry `delete_cookie`/`focus_parent` 显式返回 `OpenHarmonyWebviewError`
- 在 `wry/src/ohos_pure.rs` 增加 `#[cfg_attr(not(test), allow(dead_code))]` 的固定消息 helper：
  - `pub(crate) fn delete_cookie_unsupported_message() -> &'static str` →
    `"delete_cookie is not supported on OHOS: the platform exposes no single-cookie deletion API"`
  - `pub(crate) fn focus_parent_unsupported_message() -> &'static str` →
    `"focus_parent is not supported on OHOS: the bridge exposes no blur or parent-focus operation"`
- `wry/src/ohos/mod.rs`：
  - `delete_cookie`：`log::warn!("[wry] {}", msg)` 后返回
    `Err(Error::OpenHarmonyWebviewError(msg.to_owned()))`。
  - `focus_parent`：替换原 no-op 注释为显式错误说明，`log::warn!` 后返回
    `Err(Error::OpenHarmonyWebviewError(msg.to_owned()))`；不派发 `PendingOp::Focus`。
- `wry/src/lib.rs` 两方法文档更新为「OpenHarmony：返回 `Error::OpenHarmonyWebviewError`」，
  删除「no-op 返回 `Ok(())`」表述；`delete_cookie` 仍说明不做 bulk clear 回退。
- host UT：`delete_cookie_error_message_is_stable`、`focus_parent_error_message_is_stable`
  断言精确字符串且非空。OHOS 设备 UT：`ut_delete_cookie_returns_webview_error`、
  `ut_focus_parent_returns_webview_error`（`#[cfg(all(test, target_env = "ohos"))]`，断言
  `Err(Error::OpenHarmonyWebviewError(m))` 且 `m` 等于上述常量）。

### D3（#18）tao 窗口图标实现与显式跳过
- `tao/src/platform_impl/ohos/mod.rs:71` 改为
  `pub(crate) use crate::icon::RgbaIcon as PlatformIcon;`（OHOS `Icon::from_rgba` 保留真实
  RGBA 数据）。
- `tao/src/ohos_pure.rs` 增加（不依赖 `openharmony-ability`/plugin 类型）：
  - `pub(crate) struct IconPixels { pub rgba: Vec<u8>, pub width: u32, pub height: u32 }`
  - `pub(crate) enum WindowIconPlan { Request { window_id: i64, rgba: Vec<u8>, size: u32 }, Skip(&'static str) }`
  - 常量：`WINDOW_ICON_MAX_SIZE: u32 = 1024`；
    `WINDOW_ICON_NO_WINDOW_ID_REASON = "set_window_icon: no window id"`；
    `WINDOW_ICON_SUBWINDOW_REASON = "Window icons require a UIAbility window"`；
    `WINDOW_ICON_API_REASON = "Runtime window icons require API 22+ on PC/2in1"`；
    `WINDOW_ICON_SQUARE_REASON = "Window icon requires square RGBA pixels"`；
    `WINDOW_ICON_SIZE_REASON = "Window icon requires square RGBA pixels up to 1024"`。
  - `pub(crate) fn window_icon_plan(window_id: Option<i64>, is_ui_ability_window: bool, api: i32, is_desktop_form: bool, icon: Option<IconPixels>) -> WindowIconPlan`，判定顺序：
    1. `window_id == None` → `Skip(NO_WINDOW_ID_REASON)`；
    2. `!is_ui_ability_window` → `Skip(SUBWINDOW_REASON)`；
    3. `api < 22 || !is_desktop_form` → `Skip(API_REASON)`；
    4. `icon == None` → `Request { window_id, rgba: Vec::new(), size: 0 }`（恢复打包 Ability 图标）；
    5. `Some(p)`：`p.width != p.height` → `Skip(SQUARE_REASON)`；`p.width == 0 || p.width > WINDOW_ICON_MAX_SIZE` → `Skip(SIZE_REASON)`；`p.rgba.len() != (p.width as usize) * (p.width as usize) * 4` → `Skip(SQUARE_REASON)`；否则
       `Request { window_id, rgba: p.rgba, size: p.width }`。
- `tao/src/platform_impl/ohos/window.rs`：
  - 私有 `fn icon_pixels(icon: &crate::icon::Icon) -> ohos_pure::IconPixels` 读取
    `icon.inner.{rgba.clone(), width, height}`。
  - 私有 `fn dispatch_window_icon(&self, icon: Option<ohos_pure::IconPixels>)`：调用
    `window_icon_plan(self.window_id, self.is_ui_ability_window(), openharmony_ability::sdk_api_version(), openharmony_ability::is_desktop_form(), icon)`；
    `Skip(reason)` → `log::warn!("[tao-ohos] set_window_icon skipped (window_id={:?}): {}", self.window_id, reason)`；
    `Request { window_id, rgba, size }` → 构造
    `openharmony_ability_plugin_window::WindowIconRequest { window_id, rgba, size }`，经
    `self.spawn_or_queue_deferred("set_window_icon", move |client| async move { if let Err(e) = client.set_window_icon(request).await { log::warn!("[tao-ohos] set_window_icon failed for window {}: {:?}", window_id, e); } })` 派发（bridge 未就绪时排队，就绪后重放；API 22+ 但设备不支持/权限失败时由 ArkTS 返回错误，tao 记 warn 不 panic）。
  - `pub fn set_window_icon(&self, window_icon: Option<crate::icon::Icon>)` 改为
    `self.dispatch_window_icon(window_icon.as_ref().map(icon_pixels))`。
  - `seed_creation_attrs`：删除 `CreationInput.window_icon` 与 `icon_ignored` 分支，改为
    `if attrs.window_icon.is_some() { self.dispatch_window_icon(attrs.window_icon.as_ref().map(icon_pixels)); }`
    （位于 `seed_creation_attrs` 顶层、`if self.window_id == Some(0)` 块之外；首窗、spawned UIAbility 与子窗口统一走同一路径，不满足条件的窗口由 plan 跳过并告警）。
- `tao/src/ohos_pure.rs`：移除 `CreationInput.window_icon`、`CreationPlan.icon_ignored` 与
  旧 UT `creation_plan_records_icon_ignore`；新增 UT：
  `window_icon_plan_dispatches_square_rgba`（2x2/16 字节 → `Request { window_id: 0, rgba: 16 字节, size: 2 }`）、
  `window_icon_plan_none_restores_default`（`size: 0`, `rgba: []`）、
  `window_icon_plan_skips_sub_window`（`Skip(SUBWINDOW_REASON)`）、
  `window_icon_plan_skips_old_api_or_non_desktop`（api 21 / desktop false → `Skip(API_REASON)`）、
  `window_icon_plan_skips_non_square_or_oversized`（2x1、1025x1025、2048x2048、长度不匹配 → 对应 `Skip`）、
  `window_icon_plan_skips_missing_window_id`（`Skip(NO_WINDOW_ID_REASON)`）。
- `tao/src/window.rs` 文档：`WindowBuilder::with_window_icon` 与 `Window::set_window_icon`
  更新 OHOS 行为（API 22+ PC/2in1 UIAbility 窗口经 `setMissionWindowIcon` 生效；`None` 恢复
  打包 Ability 图标；SubWindow-kind/旧 API/非 PC 形态/非方形或超 1024 图标跳过并 warn）。
- 与 p2 交接：p2 `webview.rs` 的 `with_window_icon(crate::default_icon().ok())` 调用保持兼容；
  默认图标 460x460 为方形，满足 `WindowIconRequest` 约束。

### D4（#25）tao `set_always_on_top` 子窗口显式降级
- `tao/src/ohos_pure.rs` 增加：
  - `pub(crate) enum AlwaysOnTopPlan { Dispatch, SkipNoWindowId, SkipSubWindow }`
  - 常量 `ALWAYS_ON_TOP_NO_WINDOW_ID_REASON = "set_always_on_top: no window id"`、
    `ALWAYS_ON_TOP_SUBWINDOW_REASON = "setWindowTopmostForWindow requires a UIAbility window on OHOS (SubWindow-kind windows have no topmost control)"`
  - `pub(crate) fn always_on_top_plan(window_id: Option<i64>, is_ui_ability_window: bool) -> AlwaysOnTopPlan`：`(None, _) => SkipNoWindowId`、`(Some(_), true) => Dispatch`、`(Some(_), false) => SkipSubWindow`。
- `tao/src/platform_impl/ohos/window.rs::set_always_on_top`：
  - 先匹配 plan：`SkipSubWindow` → `log::error!("[tao-ohos] {}", ALWAYS_ON_TOP_SUBWINDOW_REASON)` 并直接返回（**不写** `always_on_top` 意图位、不派发）；`SkipNoWindowId` → `log::debug!("[tao-ohos] {}", ALWAYS_ON_TOP_NO_WINDOW_ID_REASON)` 并返回（不写位、不派发）；`Dispatch` → 写入意图位并保留既有 `bridge_client`/`spawn_or_queue_deferred`/`spawn_or_queue` 派发与失败 warn。
  - 更新函数内注释与 `tao/src/window.rs::set_always_on_top` 文档：UIAbility-kind 窗口记录意图并派发（API 14+、需 `ohos.permission.WINDOW_TOPMOST`）；SubWindow-kind 窗口记录 error 且不改变 `is_always_on_top()`。
- host UT：`always_on_top_plan_dispatches_uiability`、`always_on_top_plan_skips_sub_window`、
  `always_on_top_plan_skips_missing_window_id`。

### D5（#8）示例 `required-features` 与 feature 门控
- 根 `Cargo.toml`：删除 13 个 08-apis `[[example]]` 的 `required-features` 行（不改
  `features`、`[workspace.dependencies]` 或其他示例，如 `causal`/`sqlite` 的
  `required-features` 保留）。
- 5 个 OHOS 可用示例：保持现有 `#[cfg(target_env = "ohos")]` / `#[cfg(not(target_env = "ohos"))]`
  分支（`custom_menu`、`multiwindow`、`multiwindow_with_tray_icon`、`notification`、
  `shortcut`），仅验证其在 OHOS 仅 `mobile` feature 下编译；不新增 desktop-only 依赖引用。
  `custom_menu` 的 `dioxus::mobile` 使用集中在 `target_env = "ohos"` 分支；`shortcut` 的
  `platform` 别名在 OHOS 下为 `dioxus::mobile`；`notification` 的 OHOS 分支已带
  `any(feature = "mobile", feature = "desktop")` 门控。
- 8 个 desktop-only 示例（`window_popup`、`custom_html`、`window_event`、`overlay`、
  `video_stream`、`window_focus`、`window_zoom`、`wgpu_child_window`）：
  - 将现有顶层 `use dioxus::desktop::...` 与全部实现包入
    `#[cfg(feature = "desktop")] mod desktop_app { ... }`（`wgpu_child_window` 用
    `#[cfg(all(feature = "desktop", feature = "gpu"))]`），模块内提供 `pub(super) fn run()`；
  - 顶层：
    ```rust
    #[cfg(feature = "desktop")]
    fn main() { desktop_app::run(); }
    #[cfg(not(feature = "desktop"))]
    fn main() {
        eprintln!("<name> example requires the `desktop` feature (cargo run --example <name> --features desktop)");
    }
    ```
    `wgpu_child_window` 的 fallback 消息同时提及 `desktop` 与 `gpu`，门控为
    `not(all(feature = "desktop", feature = "gpu"))`；其 `run()` 内 `main` 原逻辑保留。
  - 不改变启用 feature 时的运行时行为；`video_stream` 的 tokio/reqwest 等仅随 `desktop`
    feature 编译（`Cargo.toml` 依赖不变）。
- 验证命令（实现阶段串行执行）：
  - 13 个示例逐一（OHOS）：`cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos`（先 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1`）；
  - 桌面：12 个示例 `cargo check --example <name>`，`wgpu_child_window` 用
    `cargo check --features gpu --example wgpu_child_window`；
  - 回退提示 host 检查：`cargo run --no-default-features --example window_popup` 退出码 0，
    stderr 含 `requires the \`desktop\` feature`；
  - `scripts/host-check.ps1`（含 runner OHOS target）保持 PASS。

### D6（#9）`multiwindow_with_tray_icon.rs` 对齐 `multiwindow.rs`
- 将按钮 `onclick` 改为与 `multiwindow.rs` 同构：
  - OHOS：`static NEXT_WINDOW: AtomicUsize = AtomicUsize::new(1)`，label 为
    `format!("multiwindow-tray-{}", NEXT_WINDOW.fetch_add(1, Ordering::Relaxed))`，
    `dioxus::mobile::Config::new().with_ohos_window_label(label)`；
  - 非 OHOS：`Default::default()`；
  - `let pending = window.new_window(VirtualDom::new(popup), cfg);` 后在 `spawn(async move { ... })` 中 `if let Err(err) = pending.resolve().await { dioxus::logger::tracing::warn!("failed to create popup window: {err}"); }`。
- 保留既有 OHOS 托盘初始化与 `main` 分支；不改 `popup()`。

### D7（#68）`examples/ohos` 路径依赖布局说明
- 在 3 个 `examples/ohos/*/Cargo.toml` 的 `[target.'cfg(target_env = "ohos")'.dependencies]`
  上方各加注释块：说明 `../../../../deps-tauri3/...` 要求 `deps-tauri3` 与 `dioxus` 仓库根
  同级（4 级上跳），禁止改为个人绝对路径；根 `Cargo.toml` 的 `tao`/`wry` 使用同一同级约定。
- 新增 `examples/ohos/README.md`（简短）：目录布局要求（`<parent>/dioxus` 与
  `<parent>/deps-tauri3` 同级）、3 个 crate 的相对路径、`[patch]`/path override 覆盖方式、
  构建前置（`DIOXUS_OHOS_ABILITY_SRC`、签名材料仅本地调试且不入库）；不得含个人绝对路径或
  引用 `signing/` 具体文件。

### D8（#92）`ReportWriter::start` 清空失败告警
- `examples/ohos/example-ohos-runner/src/harness/report.rs` 抽出私有 helper
  `fn clear_ndjson(path: &Path)`：
  ```rust
  if let Err(error) = fs::write(path, "") {
      hilog::warn(&format!("clear {} failed: {error}", path.display()));
  }
  ```
  `ReportWriter::start()` 调用 `clear_ndjson(&dir.join(NDJSON_FILE))`；`ensure_dir()` 逻辑不变。
- host UT（`#[cfg(test)] mod tests`）：
  - `clear_ndjson_success_truncates`：在临时目录预写内容后调用 `clear_ndjson`，文件存在且为空；
  - `clear_ndjson_failure_logs_warn`：在目标路径创建同名目录使 `fs::write` 失败，调用
    `clear_ndjson`，函数不 panic 且 stdout 含 `clear ` 与 ` failed: `（`hilog::warn` host 打印）。
  不新增 `unwrap/expect` 于生产代码。

### D9 记录、pin 与 companion 同步
- `patches/upstream/tao-wry-ability.md`：
  - 开头 scope 行的 pin 更新为 tao `f667d9d3` / wry `2abf093` / openharmony-ability `2a74f81d`；
  - 末尾新增 `## r4 p3（ohos-adaptation-fixes-r4-p3）pin 与修复记录` 小节：新 pin、#54 已由
    上游解决（引用 wry/ArkTS 路径）、#16/#17/#18/#25 修复摘要、companion commit、验证命令与
    实测结果（deps 各 crate host 测试、clippy `-D warnings`、OHOS-target `cargo check`、
    `host-check.ps1`、增量覆盖率）。
- `notes/ohos-setup.md` 末尾新增 `## P3 companion deps-tauri3 同步（r4，<日期>）`：列出相对
  `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4` 的改动文件清单、pins、companion 仓
  40 位 commit hash（父 commit）与推送说明；排除本地构建产物（`tao/Cargo.lock`、
  `wry/Cargo.lock`、`.botgate-gate/`）。
- `notes/manual-tests-ohos.md` 新增第十九章：
  `## 十九、P3 deps-tauri3 剩余修复与示例（ohos-adaptation-fixes-r4-p3）手动用例`；
  包含 #54 已解决记录、§6 八项核实结论、#56 subsecond dlopen 真机验证计划（步骤、预期、
  记录字段，结论「待真机验证」）、#16/#17/#18/#25/#8/#9 真机/设备项（均标注「待真机验证」，
  不伪造 PASS）。
- companion 同步步骤（沿用既有授权，PM 执行）：
  1. 以 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4` 为基线比对
     `deps-tauri3/{tao,wry,openharmony-ability}`，生成改动文件清单（排除 `Cargo.lock`、
     `target/`、`.botgate-gate/`）；
  2. 经 `gh api` 读取 `ljy9812/dioxus-ohos-deps` 当前 `main` 的 ref/commit 与各文件 blob，
     按文件创建/更新（base64 content）并以单 commit 推送（不改写历史、不 force push）；
  3. 记录新 commit 40 位 hash 到 `notes/ohos-setup.md` 与 `patches/upstream/tao-wry-ability.md`；
  4. 校验：对每个改动文件比对本地与远端内容一致，且未推送任何本地构建产物或 `signing/` 材料。
- patch series 重生成与 `validate-patches.ps1` 由 PM 在全部 phase 提交后执行（不在本 phase）。

### D10 兼容与交接
- `deps-tauri3` 公开接口保持：`tao::window::Window::{set_window_icon,set_always_on_top,drag_window}`
  签名不变；`wry::WebView::{delete_cookie,focus_parent}` 签名不变；p2 的
  `DesktopContext::drag()` 错误日志与 `webview.rs` 默认图标调用无需改动即可消费新行为。
- p1 的 `OHOS_ABILITY_REV` 与 companion 同步后 ability commit 对齐（notes 记录最终值）。
- 文件粒度：单文件新增/修改不超过 ~1000 行；新增函数 ≤150 行；`ohos_pure.rs` 新增 helper
  独立成段，不改变既有 helper 语义。

## Risks / Trade-offs

- **图标能力受限**：OHOS 窗口图标仅 API 22+ PC/2in1 生效；手机/平板仍为跳过并 warn。设计以
  ArkTS 平台限制为准，不伪造成功；真机项标注待验证。
- **`set_always_on_top` 不写意图位**：SubWindow-kind 窗口 `is_always_on_top()` 不再反映
  调用值（与 `set_minimizable` 的「不写位」一致），避免查询假成功；如调用方依赖旧位语义，
  需在 p2 文档/测试中确认（p2 不依赖旧静默行为）。
- **#8 fallback 改变无 feature 时的行为**：`cargo check --example wgpu_child_window`（无
  `gpu`）此前报 feature 错误，现在编译 fallback；以 `--features gpu` 验证真实实现，并在
  spec/README 说明。
- **companion 大文件/二进制**：同步走 GitHub API 逐文件 base64，需处理 100MB 限制与速率；
  仅同步源码文件（无二进制）。
- **平台专属行不可 host 插桩**：`platform_impl/ohos/window.rs`、`wry/src/ohos/mod.rs` 的
  接入分支在 host 不可覆盖，靠 OHOS-target `cargo check` 与设备 UT 保证；覆盖率报告需列明。

## Test Design

### 测试策略
- deps 纯逻辑：host UT（`cargo test -p tao --lib` / `cargo test -p wry --lib`，需 `LIB` 指向
  host-stub-libs）；OHOS 接入：`cargo check --target aarch64-unknown-linux-ohos` +
  `#[cfg(all(test, target_env = "ohos"))]` 设备 UT（标注待真机执行）。
- 示例：#8 逐示例 OHOS/桌面 `cargo check` + fallback `cargo run` 输出断言；#9/#68/#92 host
  检查与 UT；runner 既有测试全量回归。
- 记录/同步：文件内容与 commit hash 检查（脚本或人工复核）。
- 覆盖率口径：排除 `#[cfg(test)]` 与测试文件，仅统计 host 可插桩新增/修改生产行，目标
  ≥80%；OHOS-only 分支与平台不可达行列明。

### Spec → Test 映射表

| 测试 ID | 规格场景 | 类型 | 位置 / 命令 | 预期值（可追溯） |
|---|---|---|---|---|
| T1 | tao: 首个 UIAbility 窗口应用几何与背景色 | Host UT | `tao/src/ohos_pure.rs` `creation_plan_applies_geometry_and_background` | `bounds = Some((10, 20, 800, 600))`、`background_color = Some("#FF0000")` |
| T2 | tao: focused/focusable/visible/preferred_theme 在创建后应用 | Host UT | `tao/src/ohos_pure.rs` `creation_plan_applies_focus_and_theme` | 字段依次 `true/false/true/Some("dark")` |
| T3 | tao: window_icon 请求记录告警且不 panic / window_icon 创建期走图标下发路径 | Host UT + OHOS check | `window_icon_plan_dispatches_square_rgba`；`seed_creation_attrs` 接入 `cargo check --target aarch64-unknown-linux-ohos` | 512x512 图标 → `WindowIconPlan::Request { size: 512, rgba.len() == 512*512*4 }`；不满足条件 → `Skip` 且 warn |
| T4 | tao: drag_window 返回 NotSupported | Host UT | `tao/src/ohos_pure.rs` `drag_window_result_is_not_supported` | `Err(ExternalError::NotSupported(_))`；`Display == "the requested operation is not supported by Tao"` |
| T5 | tao: drag_window 文档标注 | 文档检查 | `tao/src/window.rs` `drag_window` | 平台差异含 `OpenHarmony` 与 `NotSupported` |
| T6 | tao: 方形图标派发 WindowIconRequest | Host UT | `window_icon_plan_dispatches_square_rgba` | `Request { window_id: 0, size: 2, rgba.len() == 16 }` |
| T7 | tao: None 图标恢复默认 | Host UT | `window_icon_plan_none_restores_default` | `Request { window_id, size: 0, rgba: [] }` |
| T8 | tao: 非 UIAbility 窗口跳过 | Host UT | `window_icon_plan_skips_sub_window` | `Skip("Window icons require a UIAbility window")` |
| T9 | tao: API/形态不满足跳过 | Host UT | `window_icon_plan_skips_old_api_or_non_desktop` | api=21 → `Skip("Runtime window icons require API 22+ on PC/2in1")`；desktop=false 同 |
| T10 | tao: 非方形或超尺寸跳过 | Host UT | `window_icon_plan_skips_non_square_or_oversized` | 2x1 → `Skip(SQUARE_REASON)`；1025x1025/2048x2048 → `Skip(SIZE_REASON)`；不 panic |
| T11 | tao: 无窗口 id 跳过 | Host UT | `window_icon_plan_skips_missing_window_id` | `Skip("set_window_icon: no window id")` |
| T12 | tao: UIAbility 窗口派发置顶 | Host UT | `always_on_top_plan_dispatches_uiability` | `(Some(0), true)` → `Dispatch` |
| T13 | tao: 子窗口跳过并保持意图位 | Host UT + OHOS check | `always_on_top_plan_skips_sub_window`；`set_always_on_top` 接入 | `(Some(3), false)` → `SkipSubWindow`；SubWindow 不写位、不派发、`is_always_on_top() == false` |
| T14 | tao: 无窗口 id 跳过 | Host UT | `always_on_top_plan_skips_missing_window_id` | `(None, true/false)` → `SkipNoWindowId` |
| T15 | wry: delete_cookie 返回显式错误 | Host UT + OHOS UT | `delete_cookie_error_message_is_stable`；`ut_delete_cookie_returns_webview_error` | 消息 == `delete_cookie is not supported on OHOS: the platform exposes no single-cookie deletion API` |
| T16 | wry: focus_parent 返回显式错误 | Host UT + OHOS UT | `focus_parent_error_message_is_stable`；`ut_focus_parent_returns_webview_error` | 消息 == `focus_parent is not supported on OHOS: the bridge exposes no blur or parent-focus operation`；无 `Focus` 派发 |
| T17 | wry: 文档同步 | 文档检查 | `wry/src/lib.rs` `delete_cookie`/`focus_parent` | 两处含 `OpenHarmonyWebviewError`，无 `no-op` 返回 `Ok(())` |
| T18 | webview-capabilities: Domain cookie 读回 | 既有设备 UT | `example-ohos-runner` `webview.cookie_roundtrip` | 既有实现不变，设备项标注待真机验证 |
| T19 | webview-capabilities: cookie 失败判 Fail | 既有设备 UT | 同上 | 既有实现不变，失败/超时判 `Fail` |
| T20 | webview-capabilities: delete_cookie OHOS 明确错误 | 文档检查 + Host UT | 第十九章 + T15 | 文档写 `OpenHarmonyWebviewError` 且不纳入设备自动验证 |
| T21 | multi-window: OHOS 递增 label | 代码检查 | `examples/08-apis/multiwindow_with_tray_icon.rs` | `AtomicUsize::new(1)`，label `multiwindow-tray-1`、`multiwindow-tray-2` |
| T22 | multi-window: 示例等待窗口创建结果 | 代码检查 + OHOS check | 同文件 + `cargo check --no-default-features --features mobile --example multiwindow_with_tray_icon --target aarch64-unknown-linux-ohos` | 含 `pending.resolve().await` 与 `warn!`，无丢弃返回值；编译成功 |
| T23 | workspace-docs: Cargo.toml 注释说明布局 | 文件检查 | 3 个 `examples/ohos/*/Cargo.toml` | 均含 `../../../../deps-tauri3` 与同级布局说明 |
| T24 | workspace-docs: README 说明布局与覆盖 | 文件检查 | `examples/ohos/README.md` | 含同级布局、`[patch]`/path override；无 `D:\`、`C:\Users`、`/home/`、`signing/` |
| T25 | examples-feature-gating: 根声明无 required-features | 文件检查 | 根 `Cargo.toml` 13 个示例 | 均无 `required-features`；其他示例声明不变 |
| T26 | examples-feature-gating: OHOS mobile 构建全部示例 | 命令验证 | 13 条 `cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos` | 13/13 exit 0 |
| T27 | examples-feature-gating: 桌面默认构建保持 | 命令验证 | 12 条 `cargo check --example <name>` + `cargo check --features gpu --example wgpu_child_window` | 13/13 exit 0 |
| T28 | examples-feature-gating: custom_menu OHOS mobile | 命令验证 | `cargo check --no-default-features --features mobile --example custom_menu --target aarch64-unknown-linux-ohos` | exit 0；入口 `LaunchBuilder::mobile()` |
| T29 | examples-feature-gating: 其余 OHOS 可用示例 | 命令验证 | 同 T26 中 multiwindow/multiwindow_with_tray_icon/notification/shortcut | 4/4 exit 0 |
| T30 | examples-feature-gating: 无 desktop feature 编译 fallback | 命令验证 | 8 条 OHOS `--no-default-features --features mobile --example <name>` | 8/8 exit 0，未引用 `dioxus::desktop` |
| T31 | examples-feature-gating: fallback 提示内容 | Host 运行 | `cargo run --no-default-features --example window_popup`；`wgpu_child_window` 同理 | exit 0；stderr 含 `requires the \`desktop\` feature`（wgpu 含 `desktop` 与 `gpu`） |
| T32 | example-runner-report: 清空失败记录告警 | Host UT | `report.rs` `clear_ndjson_failure_logs_warn` | stdout 含 `clear ` 与 ` failed: `；不 panic |
| T33 | example-runner-report: 清空成功保持既有语义 | Host UT | `report.rs` `clear_ndjson_success_truncates` + `cargo test -p example-ohos-runner --lib` | NDJSON 存在且为空；`dir()` 等于报告目录 |
| T34 | example-runner-report: 既有测试保持 | Host UT | `cargo test -p example-ohos-runner --lib` | 全部通过（含既有 `result_serializes_with_stable_fields`、`ndjson_line_is_a_single_json_object`） |
| T35 | sync-records: pin 文档含 r4 记录 | 文件检查 | `patches/upstream/tao-wry-ability.md` | 含 `f667d9d3`、`2abf093`、`2a74f81d`、#54 说明、#16/#17/#18/#25 摘要与验证命令 |
| T36 | sync-records: 第十九章记录核实结论 | 文件检查 | `notes/manual-tests-ohos.md` | 存在第十九章标题；含 #54 已解决、§6 结论、#56 计划；「待真机验证」≥5 次 |
| T37 | sync-records: companion 同步与 commit 记录 | 文件检查 + gh 校验 | `notes/ohos-setup.md`；`gh api repos/ljy9812/dioxus-ohos-deps` | 含 40 位 commit hash、改动文件清单、三 pin；远端内容与本地一致 |
| T38 | sync-records: companion 内容一致 | 校验脚本 | 对比本地改动文件与远端 blob | 一致；无 `Cargo.lock`/`.botgate-gate/` 被推送 |

### 测试基础设施与命令
```powershell
# deps host 测试（串行；先设置 LIB 指向 host-stub-libs）
$env:LIB = "D:\xuqiu\dioxus-ohos\p3-host-stubs\target\host-stub-libs;$env:LIB"
cargo test -p tao --lib
cargo test -p wry --lib
cargo clippy -p tao -p wry --all-targets -- -D warnings
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
cargo check -p tao -p wry --lib --target aarch64-unknown-linux-ohos
# 主仓与示例
D:\xuqiu\dioxus-ohos\scripts\host-check.ps1
cargo test -p example-ohos-runner --lib
cargo check --no-default-features --features mobile --example custom_menu --target aarch64-unknown-linux-ohos
cargo check --example multiwindow
cargo run --no-default-features --example window_popup
```

## Task Signals

tags: [ohos, ffi, async]
routed_skills: [rust-ohos, rust-ffi, rust-async]
