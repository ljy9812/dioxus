# Design — ohos-adaptation-fixes-p1

## Context

Phase 1 修复 OHOS 运行时启动链与桌面 API（审计报告 §1、§2、§3 asset-resolver 部分、§8
运行时侧死代码）。关键事实：

- `#[ability]` derive 生成 `LazyLock<OpenHarmonyApp>` + `OnceLock<()>` 只调用一次用户函数；
  每次 NAPI `init` 会刷新 init context/resource manager 与 lifecycle handle，但当前无全局
  当前 app API。
- tao OHOS `EventLoop::new`（`../deps-tauri3/tao/src/platform_impl/ohos/event_loop.rs:514`）
  对 `attributes.openharmony_app` 使用 `expect`；`EventLoop::run` 注册回调后立即返回，是
  `#[ability]` init 返回 `ApplicationLifecycle` 的前提。
- 默认 `Config.event_loop = None`；`launch_ohos::setup_ohos_runtime` 提前 return 跳过全部
  初始化。13 个插件顺序：WebviewBridge、WindowBridge、AppControlBridge、ResourceBridge、
  NotificationBridge、FilesBridge、ClipboardBridge、UrlBridge、DeepLinkBridge、
  AutostartBridge、PermissionBridge、MenuBridge、StatusBarBridge；wry 另注册
  `WebviewSyncBridgePlugin`。
- `packages/dioxus` 的 `desktop` feature 经 `dioxus-desktop/default` 带入
  `tokio_runtime`；`webview.rs:371,520,531` 与 `file_upload.rs` 使用 tokio。
- asset-resolver `read_asset_bytes` 使用 `spawn_blocking`；`get_asset_root`/路径解析有
  `unwrap`，`cfg!(target_os="linux")` 在 OHOS 编入 Linux lib 扫描；`PROVIDER` 为 `OnceLock`。
- 快捷键 `unregister` 先删本地表再注销、`unregister_all` 首错早退、`remove_all` 先 drain；
  插件回调只发 Pressed（现有 `ohos-global-shortcut` spec 已规定）。
- `OHOS_APP`、menubar `CLIENT`/sender、trayicon `CLIENT`、notification `CLIENT`、
  wry `SYNC_APP` 为 `OnceLock`；剪贴板无静态 client，每次 `ohos_app()` 取 app。
- `menu_model::menu_event_from_click` / `menu_event_from_open` 已是普通 pub 函数（无
  `cfg(test)`），只是生产转发线程未调用；`simulate_click_error` 为
  `cfg(any(all(autotest, ohos), test))`。

## Goals / Non-Goals

Goals:
- 默认 `dioxus::launch(App)` / `LaunchBuilder::new().launch(App)` 在 OHOS 不 panic，完成
  完整 setup（含 `event_loop=None`）。
- OHOS 运行路径不使用 tokio runtime，`dioxus/desktop` 不启用 `tokio_runtime`，tokio API
  在 OHOS 编译排除。
- 句柄可刷新、init 失败复位、菜单写入无竞态；桌面 API 缺陷与死代码清理；所有新行为有
  host UT 或明确的 cfg/静态检查，真机项记录 manual tests。

Non-Goals:
- 不改 CLI/模板/脚本（p2）与 manganis FFI/subsecond（p3）。
- 平台无 API 项（主窗口 `WindowHides`、`AlwaysOnBottom`、`SetCursorPosition`、
  `StatePersistence`、non-decorated title、`ctrl++`、`Config::with_icon` 无图标语义）
  保持显式 `Unsupported`/`Err`/不生效并记录，不伪造成功。
- `Config::with_menu` 的 `not(ios/android)` cfg 对 OHOS 是有效路径（OHOS 菜单插件已实现），
  仅把 cfg 写法和文档说明清楚，不改变 OHOS 菜单可用性。
- §9 无法判定项不做代码改动；D10 的 SC8 返回类型例外需 PM 确认（见 Risks）。
- 不提交 `signing/`、`.mcp.json`、`.cargo/config.toml`、`deps-tauri3` 源码。

## Decisions

### D1. 当前 Ability 句柄与默认 EventLoop 启动链（SC1）

deps-tauri3（`../deps-tauri3`，不进本仓 git）：

1. `openharmony-ability/crates/ability/src/app/mod.rs`：新增
   `static CURRENT_APP: RwLock<Option<OpenHarmonyApp>>`、`set_current_app(OpenHarmonyApp)`
   覆盖写、`current_app() -> Option<OpenHarmonyApp>` clone；`OpenHarmonyApp::new()` 末尾
   `set_current_app(self.clone())`。
2. derive `init`：每次 NAPI init 早期调用
   `openharmony_ability::set_current_app((*APP).clone())`，保留 `APP_CONFIGURED` 只调用
   一次用户函数。
3. tao `platform_impl/ohos/event_loop.rs:514`：
   `attributes.openharmony_app.clone().or_else(openharmony_ability::current_app).expect(...)`
   （显式 `with_openharmony_app` 优先）。
4. wry `ohos/mod.rs`：`SYNC_APP` 改 `RwLock<Option<OpenHarmonyApp>>`，`set_ohos_app`
   覆盖写入并确保 sync bridge plugin 已注册；读取经 `sync_app() -> Option<OpenHarmonyApp>`。
5. companion repo `ljy9812/dioxus-ohos-deps` 同步 ability/derive、tao、wry 的新 rev；更新
   `../notes/ohos-setup.md` 与 `patches/README.md`。`patches/manifest.json` 的
   `includedPaths` 仍只含 dioxus 路径，不加入 deps 源码；p1 的 `packages/**`/`examples/**`
   改动在提交后必须重生成 patch series 并校验（见 D12）。

`packages/desktop/src/launch_ohos.rs` 与 `util.rs`：

- `util.rs`（host/OHOS 均编译）：`RefreshableSlot<T>`（`RwLock<Option<T>>`），提供
  `replace(T)`、`clear()`、`with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R>`、
  `get_cloned(&self) -> Option<T> where T: Clone`（非 Clone 类型使用 `with`，生产与测试共用
  同一类型），以及
  `enum PluginProbe { Registered, Unregistered, ProbeFailed }`、
  `fn classify_plugin_probe<T>(result: Result<Option<T>, impl Display>) -> PluginProbe`
  （`Ok(Some)=>Registered`、`Ok(None)=>Unregistered`、`Err=>ProbeFailed`）。host UT 直接
  编译并测试这两个项。
- `launch_ohos.rs`：`static OHOS_APP: RefreshableSlot<OpenHarmonyApp>`；
  `pub(crate) fn ohos_app() -> Option<OpenHarmonyApp>` 用 `get_cloned`。`setup_ohos_runtime
  (&mut Config)`：若 `event_loop` 为 `None`，通过
  `EventLoopBuilder::<UserWindowEvent>::with_user_event().build()` 创建并写回
  `config.event_loop`；取 `event_loop.openharmony_app().clone()`；`OHOS_APP.replace(...)`；
  对 13 个插件 `match classify_plugin_probe(ohos_app.registered_plugin::<P>())`：
  `Registered` 跳过、`Unregistered` 调 `register_plugin`（失败记 error）、`ProbeFailed(e)`
  记 error 且不注册；`wry::set_ohos_app(ohos_app.clone())`；`menubar/trayicon/
  notification::init`；provider 闭包
  `Box::new(|| crate::launch::ohos_app().and_then(|app| app.resource_manager()))` 动态读取。

### D2. OHOS 不启用 `tokio_runtime`（SC2）

- `packages/dioxus/Cargo.toml`：`desktop = ["dep:dioxus-desktop",
  "dioxus-desktop/transparent", "dioxus-desktop/devtools",
  "dioxus-config-macro/desktop"]`；target-specific optional dep：
  - `cfg(target_env="ohos")`: `default-features = false`（无 tokio_runtime）；
  - `cfg(not(target_env="ohos"))`: `default-features = false, features =
    ["tokio_runtime"]`。
    若 Cargo 不允许同名 target optional dep，则改为新增专用 feature 并在非 OHOS target dep
    中开启，禁止 `desktop` 引用 `dioxus-desktop/default`。
- `packages/desktop/src/webview.rs` 三处与 `file_upload.rs` import 的 tokio gates 改为
  `#[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]`。
- `packages/desktop/Cargo.toml` 的 `default` 保留 `tokio_runtime` 以兼容非 OHOS 直接依赖；
  明确 facade 路径（`dioxus/desktop`）为 OHOS 推荐路径，即使外部直接启用该 feature，
  OHOS 运行路径也因上述 cfg 门控不调用 tokio API（host check 用 `cargo tree --target
  aarch64-unknown-linux-ohos -p dioxus -e features` 与源码 grep 断言）。

### D3. 外部 URL 统一与路径校验（SC3, SC8）

- `url.rs`：保留 `validate_url`；新增 `pub async fn open_url(url) -> anyhow::Result<()>`
  （OHOS 调插件；非 OHOS 调 `webbrowser::open`）与
  `pub fn open_url_detached(url) -> Result<(), String>`（先校验；OHOS 在命名线程
  `dioxus-open-url` 中 `futures::executor::block_on(open_url(...))` 并记错；非 OHOS 同步
  打开）。`app.rs::handle_browser_open` 与 `webview.rs` 导航统一调用 detached 入口，
  删除直接 `webbrowser::open`。
- `validate_reveal_path`：拒绝空/全空白、NUL/ASCII 控制字符、非 `/` 开头、`..` 组件；
  合法 `/storage/...` 通过。`reveal_in_dir` 先校验。
- `ohos` `app()` 使用 `ohos_app()` clone。

### D4. `disable_dma_buf` 平台门控（SC5）

`app.rs` 的 `disable_dma_buf` 定义与 `App::new` 调用改为
`#[cfg(all(target_os = "linux", not(target_env = "ohos")))]`，移除 `cfg!` 运行期判断与
OHOS 编译路径。

### D5. asset-resolver（SC4, SC7）

- `asset-resolver/src/util.rs`（host/OHOS 均编译）：与 D1 相同的 `RefreshableSlot<T>`
  (`replace`/`clear`/`with`/`get_cloned`)，host UT 覆盖覆盖写、clear、闭包访问非 Clone
  provider（`Box<dyn Fn() -> Option<Manager>>` 型 test double 使用 `with`）。
- `lib.rs::read_asset_bytes`：native 分支同步调用 `native::resolve_native_asset(&path)`
  并 `map_err(AssetResolveError::Native)`；删除 `JoinError`；从 `native` feature/依赖移除
  tokio；dev 依赖 `futures = { workspace = true }`。host UT 用 `futures::executor::block_on`
  读取 temp 文件成功、缺失路径 `IoError(NotFound)`。
- `native.rs`：`get_asset_root() -> Option<PathBuf>`（`current_exe().ok()?.parent()?`，
  macos `and_then` 无 unwrap）；Linux lib 扫描块改为
  `#[cfg(all(target_os = "linux", not(target_env = "ohos")))]`；percent decode 失败返回
  `None`；`strip_prefix('/')` 用 `unwrap_or(&uri_path)`。
- OHOS `ohos_resource`：`static PROVIDER: RwLock<Option<ResourceManagerProvider>>`（语义与
  `RefreshableSlot` 一致，但直接用 `RwLock` 以 `with` 调用闭包）；`set_provider` 覆盖；
  `read_rawfile` 在 provider 读锁内取 manager 后释放 provider 锁，再持 `READ_LOCK` 读取。
  `set_ohos_resource_manager_provider` 文档改为后续调用替换旧 provider。

### D6. 快捷键与键映射（SC6）

- 纯状态模块（`#[cfg(any(test, target_env = "ohos"))]`）：
  - `trait HotkeyBackend { fn register(&mut self, id: u32, hotkey: &HotKey) ->
    Result<(), HotkeyError>; fn release(&mut self, id: u32) -> Result<(), HotkeyError>; }`;
  - `struct HotkeyTable<B> { active: HashMap<u32, HotKey>, backend: B }`；
    `register` 成功后插入，失败不插入；`unregister` 先 `backend.release` 成功才移除，失败
    保留；`unregister_all` 逐项处理不早退，收集首个错误，成功移除/失败缺失保留后返回首错；
    `contains(id)` 供 registry 判定。
  - OHOS `MonitorBackend`：register 调 `HotkeyMonitor::register` 回调只发 Pressed；
    release 仅在 `monitor.unregister()` 成功后移除 map 项，失败保留。`GlobalHotKeyManager`
    方法签名不变，持有 `Mutex<HotkeyTable<MonitorBackend>>`。
  - `ShortcutRegistry::remove_shortcut`：移除 callback 后若为空先 `manager.unregister`，
    成功才删 shortcut 条目；失败保留空 callbacks 条目并记 error。`remove_all`：不 drain，
    调用 `manager.unregister_all` 后仅移除 `!manager.contains(id)` 的条目，失败项保留并
    清空 callbacks + 记 error。
- `key_from_dioxus` 移至纯 helper（`cfg(any(test, target_env = "ohos"))`，不依赖 tao/OHOS
  crate，仅依赖 `dioxus_html` 与 `AcceleratorKey`）；新增映射：
  `Numpad0..=Numpad9 -> Numpad0..=Numpad9`、`Pause -> Pause`、
  `CapsLock -> CapsLock`、`Clear -> Clear`；保留 `Num0..9 -> Digit0..9`。
- `AcceleratorKey` 新增 `Numpad0..=Numpad9`、`Pause`、`CapsLock`、`Clear`；
  `ACCELERATOR_KEY_INFO` 新增（wire 名 / OHOS KeyCode，来源
  `@ohos.multimodalInput.keyCode.d.ts`）：
  `numpad0..numpad9` / 2103..2112、`pause` / 2080 (`KEYCODE_BREAK`)、
  `capslock` / 2074 (`KEYCODE_CAPS_LOCK`)、`clear` / 2108 (`KEYCODE_NUMPAD_5`；
  OHOS 无独立 Clear 键码，NumLock 关闭时数字键盘 5 语义为 Clear，因此
  `Clear` 与 `Numpad5` 有意共享 2108，仅 `Clear` 为文档化近似)。既有键码不变；
  host UT 断言精确映射、wire 名全部唯一且非零、keycode 非零且唯一（允许
  `Clear`/`Numpad5` 这一处文档化重复），并覆盖重复/未知 token 负例。
- `HotKeyState::Released`：插件只提供触发回调，OHOS 后端只发 `Pressed`，永不伪造
  `Released`；在枚举/事件文档标注 OHOS 不产生该状态；遵守现有
  `openspec/specs/ohos-global-shortcut/spec.md` 的 Pressed-only 要求（本 change 不重复
  ADDED 该需求）。host UT 断言模拟触发只投递 Pressed，手动构造的 Released 经 dispatch
  不被改写。`ctrl++` 保持拒绝。

### D7. 进程级句柄可刷新与菜单写入协调（SC7）

- 所有 OHOS 会话对象使用 `RefreshableSlot`/`RwLock<Option<Arc<T>>>`，读取 clone 或 `with`，
  写入覆盖；`init` 失败必须复位为空（不保留旧客户端/旧托盘项）。
- OHOS_APP/provider 见 D1/D5；clipboard 每次从 `ohos_app()` 取 app（无静态）。
- menubar：`CLIENT: RefreshableSlot<Arc<MenuClient>>`、`SNAPSHOT: Mutex<...>`、
  sender 槽 `Mutex<Option<...>>`；`init` 成功覆盖 client、清空/重建 snapshot、每次创建新
  channel 并安装 sender（不再因旧 sender 存在而 no-op）、旧转发线程因旧 channel 断开
  退出；失败不写入新 client。`client() -> Result<Arc<MenuClient>, MenuError>`。
- trayicon：`CLIENT: RefreshableSlot<Arc<StatusBarClient>>`、`ITEM:
  Mutex<Option<TrayItem>>`；`init` 开始清空状态并停止旧转发线程（shutdown channel/epoch），
  创建 client/subscribe/spawn；spawn 失败复位为空并记 error，成功才写入。
- notification：`CLIENT: RefreshableSlot<Arc<NotificationClient>>`；`init` 覆盖或失败置空；
  `client()` 返回 Arc clone，错误串保持
  `"the OHOS notification bridge is not initialized"`。
- 菜单默认初始化竞态：`MenuWriteCoordinator`（host 可编译纯状态）按 window key 记录单调
  序号与 `last_user_seq`：`schedule_default(key) -> token`、`schedule_user(key) -> token`、
  `should_apply(token) -> bool`（默认仅当 token.seq > last_user_seq[key]；用户总是可写）。
  `init_menu_bar` 在工作线程捕获默认 token，获取写锁后检查 `should_apply` 再写；
  `set_menubar`/`set_menubar_key` 先 `schedule_user` 再持写锁写入并更新 snapshot；写锁用
  `futures::lock::Mutex<()>`（若 async/Send 约束不可行则用 crossbeam 串行化，语义不变）。
- autotest 菜单：`LAST_WINDOW_KEY: Mutex<Option<String>>` 由 `window_key_for`/
  `init_menu_bar` 从实际 `Window::window_id()` 经 `window_key` 记录；
  `simulate_menu_click`/`query_menu_items` 读取它；未记录时返回精确常量
  `"menu window is not initialized"`，不发送硬编码 `"main"`。纯 `MenuWindowRegistry`
  `record/resolve` host UT 覆盖 `Some(0) -> "main"`、`Some(id>0) -> id`、未记录 -> 该错误。

### D8. 桌面 API 缺陷（SC8）

- `DesktopFileData::name()`：`file_name().map(lossy).unwrap_or_else(|| full_path.lossy)`
  不 panic；UT 覆盖普通文件与根路径。
- `PendingDesktopContext::resolve(self) -> Result<DesktopContext,
  futures_channel::oneshot::Canceled>`（`self.receiver.await`）；`IntoFuture::Output =
  Result<DesktopContext, Canceled>`；文档示例更新为 Result；host UT dropped sender 返回
  `Err(Canceled)`。
- `DesktopService::drag`：`if let Err(err) = drag_window() { tracing::debug!("...") }`，UT 覆盖
  错误日志路径的 helper/行为不 panic。
- `DesktopDocument::set_title`：OHOS 分支调用 `window_ops::set_title(&ctx.window, &title)`，
  `Err(UnsupportedTitle)` 记 warn 且不绕行；非 OHOS 保持 `ctx.set_title`。
- `file_dialog::show`：validate 后 `request = request.parent_window_id(
  i64::from(options.parent_window_id))`；纯 `plugin_parent_window_id(options) ->
  Option<i64>` host UT 覆盖 0/42/-1（-1 先被 validate 拒绝）。
- 托盘：`TrayQuickOperation::default().ability_name = String::new()`；`builtin_tray_click_action
  (event, show_on_click) -> Option<TrayClickAction>` host UT 覆盖 LeftClick+true -> ShowAll、
  LeftClick+false -> None、RightClick -> None；右键仅用户 hook 可达；更新 spec/测试。
- 剪贴板：公开 `ClipboardPermissionDenied { message }`；`read_error_degrades` 保留；
  `clipboard_read_error(message) -> anyhow::Error` 在权限类消息返回上述错误类型，其余返回
  普通 anyhow 错误；`degrade_or_err` 改为返回 Err（不再 Ok(None)）；新增
  `is_permission_denied(&anyhow::Error) -> bool`；模块文档更新；host UT downcast 正/负例。
- 其他审计项 disposition：`Config::with_icon` 在 OHOS 无图标 API，保持字段设置但不生效并
  在文档记录（平台无 API，不伪造）；`Config::with_menu` OHOS 有效路径，仅补注释；直接依赖
  `dioxus-desktop` 的 OHOS 默认 feature 见 D2（运行路径 cfg 门控，facade 为推荐入口）；
  `file_upload.rs` 的 OHOS `FileDialogOptions` 无窗口上下文故 `parent_window_id=0`、
  HTML `open` 无建议名/默认目录，保持显式值并记录（不改变拒绝组合语义）。

### D9. 死代码与 cfg 清理（SC8）

- `ipc.rs`：`UserWindowEvent::WindowsDragDrop/Over/Leave` 加
  `#[cfg(target_os = "windows")]`；`launch.rs` 对应 match 分支加
  `#[cfg(target_os = "windows")]`；`launch_ohos.rs` 删除 WindowsDrag 分支与
  `GlobalHotKey/MudaMenu/TrayMenu/TrayIcon` 等非 OHOS cfg 分支，保留 OHOS 分支、
  Poll/NewWindow/Close/Shutdown、HotReload 与必要 Ipc。
- `webview.rs::file_drop_handler`：`cfg!(not(windows))` 改为 `#[cfg(target_os = "windows")]`
  与 `#[cfg(not(target_os = "windows"))]` 两个分支体。
- `menu_model.rs`：`menu_event_from_click`/`menu_event_from_open` 本就是公开普通函数
  （无 test-only cfg），让 menubar 转发线程实际调用它们以消除无消费者死代码；
  `simulate_click_error` 保持现有 cfg。
- `window_ops::set_title`/`title_support` 由 `document::set_title` 消费；平台无 API 的
  `operation_support`/`feature_support` 显式 Unsupported 不变。`mobile_shortcut.rs`、
  `android_sync_lock.rs` 不改；p2 模板/脚本死代码不在本 phase。

### D10. `launch_virtual_dom_blocking` 返回类型：正式偏离记录（SC8 例外）

审计 §9.5 无法判断 OHOS `-> ()` 是否刻意；SC8 要求对齐 `launch.rs` 的 `!`。设计确认：
OHOS tao `EventLoop::run` 注册回调后立即返回，derive NAPI `init` 必须返回
`ApplicationLifecycle`；改为 `!` 只能 panic、`exit` 或永久阻塞，导致应用无法启动/冻结。
本 change 的正式处理：

- 保留 OHOS 启动入口返回 `()`（`launch_virtual_dom_blocking`/`launch_virtual_dom`/
  `launch`），不添加 panic/exit/阻塞伪装；
- 在 design 的本节与 `## Risks`、`../notes/manual-tests-ohos.md`、tasks 9.3 验收项中记录
  该平台例外及原因；
- 由 PM 在 apply 前确认并修订 roadmap SC8 文本（将“对齐 `!`”改为“明确记录 OHOS 回调模型
  与桌面阻塞模型的返回差异”）；若 PM 拒绝例外，则需架构级重设计 Ability 生命周期，不在
  p1 范围。该交流在最终 `<return>` concerns/questions 中显式提出。
- **PM 裁决（2026-12-19）**：确认 D10 例外，OHOS 启动入口保留返回 `()`；本 change 在
  design/本节、`../notes/manual-tests-ohos.md` 与 tasks 9.3 记录该例外，roadmap SC8
  文本修订仍待 PM 办理（在最终 `<return>` questions 中跟踪）。

### D11. companion 验证、补丁契约与文档

- companion 三处改动（ability/derive current_app、tao fallback、wry SYNC_APP）在实现时
  提供 diff 审查项；host 无法直接编译 OHOS deps 时，在具备 `DIOXUS_OHOS_ABILITY_SRC`/
  SDK 的机器上运行 `cargo check --target aarch64-unknown-linux-ohos -p dioxus-desktop`
  等目标编译门控，并用真机断言：默认 launch 取得 current_app、显式
  `with_openharmony_app` 优先、二次 setup 后 `OHOS_APP`/wry sync app 指向新对象。
- `patches/manifest.json` 不纳入 deps 源码；p1 修改 `packages/**`/`examples/**` 后，提交后
  必须运行 `pwsh scripts/ohos/generate-patches.ps1` 重生成 patch series，再运行
  `pwsh scripts/ohos/validate-patches.ps1`（或由 PM 明确记录本 phase 暂不重生成的例外）。
- `../notes/manual-tests-ohos.md`：p1 真机 smoke、托盘默认值/右键、OHOS 目标构建门控记录。
- `../notes/ohos-setup.md`：companion rev、setup 契约、patch series 状态。
- 归档后 `ohos-clipboard` 主 spec Purpose 仍写“读权限缺失安全降级为空”，本 change 按
  “现有 specs 只读”不直接改它；在 delta 的 REMOVED/ADDED 说明与本设计记录该 Purpose 需要
  在归档/PM 允许时更新（或归档工具同步）。

### D12. §9 无法判定项记录（不做代码改动）

ArkWeb 回调线程身份；Ability 销毁/重建真实设备生命周期（本设计提供可刷新 API 与重复
setup host UT，真机二次 setup 行为仍记录待验证）；沙箱路径可见性；subsecond dlopen（p3）；
`--device` 语义（p2）；签名配置/hvigor 占位；旧 HAP mtime；ArkTS 插件契约（托盘默认值按
SC/示例改为空是显式契约修正）；perf-baseline 正则（p2）。

## Test Design

> 测试位置要求：desktop 的纯 helper 放在 `packages/desktop/src/util.rs`、
> `shortcut.rs`（cfg(any(test, ohos))）、`menu_model.rs`、`url.rs`、`menu`/`tray`/`clipboard`
> 纯函数或 `desktop_context.rs` 内 `#[cfg(test)]`；asset 的 `util.rs` 为 host 可编译模块。
> OHOS-only 行为用目标编译门控 + 真机任务补足。

| Spec / Scenario | Host UT / 检查 | 期望值 |
|---|---|---|
| launch: 默认 Launch 自动取得 Ability | `launch_ohos.rs` setup 静态检查 + `util.rs::classify_plugin_probe_*`；`[device]` hello/runner 默认启动 | setup 不 early-return，13 插件/init/provider 全部执行；真机首帧日志无 panic |
| launch: 显式事件循环优先 | `examples` 显式路径编译检查 + `[device]` 显式 config 启动 | 保留用户 event_loop/app，无 fallback 错误 |
| launch: 未注册插件被注册 | `util.rs::classify_plugin_probe_unregistered` | `Ok(None) -> PluginProbe::Unregistered`；注册失败只记 error |
| launch: 已注册跳过且探测失败不注册 | `util.rs::classify_plugin_probe_registered_and_failed` | `Ok(Some) -> Registered`；`Err("boom") -> ProbeFailed` 且不调用 register |
| launch: OHOS Desktop Feature 无 tokio runtime | `Cargo.toml` + `cargo tree --target aarch64-unknown-linux-ohos -p dioxus -e features` grep | 输出不含 `dioxus-desktop/tokio_runtime`；`webview.rs`/`file_upload.rs` tokio gates 含 `not(target_env="ohos")` |
| launch: 非 OHOS 桌面保留 tokio runtime | `cargo metadata`/feature 检查 | 非 OHOS target dep 含 `tokio_runtime` |
| launch: 合法 URL 按平台分派 | `url.rs::validate_url_*` + `open_url_detached` 校验路径 UT | 合法 URL `Ok(())`；OHOS 分支无 `webbrowser::open`（静态 grep）；非 OHOS 调 webbrowser |
| launch: 非法 URL 被拒绝 | `url.rs::url_without_scheme_is_rejected`、`url_with_whitespace_is_rejected` | 空/无 scheme/空白均返回 `Err`，不调用打开 |
| launch: OHOS 不包含 DMA Buffer 规避代码 | 静态 cargo check / grep `disable_dma_buf` cfg | OHOS 不留 `set_var("WEBKIT_DISABLE_DMABUF_RENDERER")`/`GDK_BACKEND` 路径 |
| launch: Linux 桌面保留规避逻辑 | 非 OHOS Linux `cargo check` cfg 检查 | 方法存在且 `disable_dma_buf_on_wayland` 分支保留 |
| launch: 启动后返回 Ability 初始化 | `[device]` hello/runner init 返回 lifecycle + 首帧 | Ability init 正常返回，无 panic/exit/永久阻塞 |
| launch: 不伪造永不返回语义 | 源码审查 `launch_ohos.rs` 返回类型 | 三个入口仍为 `()`；无 `panic!/exit/loop{}` 伪装 |
| handles: 重复 setup 刷新 Ability 句柄 | `util.rs::refreshable_slot_replace_clear` + `[device]` 二次 setup 断言 | 第二次 `ohos_app()` 返回新会话对象；旧对象不再被返回 |
| handles: 初始化失败不保留半初始化句柄 | trayicon 状态纯状态 UT + notification/menubar 失败路径单测 | 失败后 `client()` 分别为 `TrayError::BridgeUnavailable`/`"the OHOS notification bridge is not initialized"`/`MenuError::BridgeUnavailable`，ITEM 为空 |
| handles: 用户设置在默认写入之后到达 | `MenuWriteCoordinator` UT | 用户 token 总是 apply；最终 snapshot 为用户菜单 |
| handles: 默认写入晚于用户设置执行 | `MenuWriteCoordinator` UT | 默认 token `seq < last_user_seq` 时 `should_apply == false`；无默认写入 |
| handles: 用户写入失败不回写默认菜单 | 协调器/错误路径 UT | 用户失败后无默认 apply；snapshot 未变 |
| handles: 主窗口键从实际窗口解析 | `MenuWindowRegistry` UT | `Some(0) -> "main"`；`Some(7) -> "7"`；事件 window_id 等于记录键 |
| handles: 窗口未就绪返回错误 | `MenuWindowRegistry` UT | `None` 时返回精确 `"menu window is not initialized"` |
| handles: 重新初始化菜单客户端 | `RefreshableSlot`/sender epoch 纯状态 UT + `[device]` 重复 init | 新 client/sender 生效，旧线程退出（旧 proxy 不再收到事件） |
| assets: 无 tokio runtime 读取现有资产 | `asset-resolver` `read_asset_bytes_reads_temp_file_without_tokio_runtime` | 返回文件内容字节；无 tokio 启动 |
| assets: 资产不存在返回 IO 错误 | `read_asset_bytes_missing_returns_io_not_found` | `Err(NativeAssetResolveError::IoError(NotFound))`，非 JoinError |
| assets: 无效路径安全失败 | `native.rs` decode/root helper UT | 无效 UTF-8 percent path / 无父目录 -> `None`/NotFound，不 panic |
| assets: OHOS 不编入 Linux 桌面扫描 | cfg 源码检查 | Linux lib 扫描块仅在 `all(target_os="linux", not(target_env="ohos"))` |
| assets: 替换 provider 后使用新 provider | `asset-resolver/src/util.rs::refreshable_slot_non_clone_provider` | 第二次 provider 覆盖；`with` 调用得到新值 |
| assets: provider 缺失返回未找到 | `RefreshableSlot` UT `clear -> with == None` | 返回 `None`，不 panic |
| desktop: 单项注销失败保留条目 | `HotkeyTable` MockBackend UT | release Err 后 `contains(id)==true`；返回原错误 |
| desktop: 批量注销遇到中间失败继续处理 | `HotkeyTable` UT | a/c 已移除，b 保留；返回 b 的首个错误 |
| desktop: remove_all 保留失败项 | `ShortcutRegistry`/表 helper UT | 成功项移除，失败项保留空 callbacks，记录首个错误 |
| desktop: 新增按键正确映射 | `accelerator.rs`/`key_from_dioxus` UT | `Numpad0..9` wire `numpad0..9` keycode 2103..2112；`Pause` wire `pause` 2080；`CapsLock` `capslock` 2074；`Clear` `clear` 2108；wire 名全部唯一非零，keycode 非零；仅 `Clear`/`Numpad5` 有意共享 2108（文档化近似） |
| desktop: 不支持组合仍被拒绝 | 既有 `accelerator.rs` 测试 | `Accelerator::parse("ctrl++").is_err()` 且 `parse_token("+") == None` |
| desktop: 根路径或空文件名 | `file_upload.rs` DesktopFileData UT | 普通路径返回文件名；根路径返回完整路径，不 panic |
| desktop: 窗口创建取消 | `desktop_context.rs` dropped sender UT | `resolve().await` 与 `.await` 均 `Err(Canceled)` |
| desktop: 窗口创建成功 | `desktop_context.rs` sender UT | `resolve().await == Ok(context)` |
| desktop: OHOS 无装饰窗口设置标题 | `window_ops.rs` `title_support_requires_decorations` + cfg 静态检查 | `title_support(false) == Unsupported("window title is not displayed when decorations are disabled")`；document OHOS 分支不直接 `ctx.set_title` |
| desktop: OHOS 有装饰窗口设置标题 | `window_ops.rs` title_support UT + cfg 检查 | `title_support(true) == Supported`；OHOS document 分支经 `window_ops::set_title` |
| desktop: 非法揭示路径被拒绝 | `url.rs` UT | `""`/`"   "`/`"relative/dir"`/`"/a/../b"`/含 `\0` 均 `Err` |
| desktop: 合法绝对路径通过 | `url.rs` 既有 UT | `"/storage/Users/currentUser/Documents"` -> `Ok(())` |
| desktop: 正父窗口 ID 透传 | `file_dialog.rs::plugin_parent_window_id` UT | `parent_window_id=42 -> Some(42)`；show 调用 `.parent_window_id(42)` |
| desktop: 负父窗口 ID 被拒绝 | `file_dialog.rs::validate` UT | `-1` -> `Err("parent window id must not be negative")`（或既有精确文案），不调用插件 |
| desktop: 默认载荷不请求快捷操作 | `trayicon.rs` default payload UT | `ability_name == ""`、`title == "App"`、`height == 200`、`module_name == Some("entry")`、`loading_status == None` |
| desktop: 右键无内置窗口动作 | `trayicon.rs::builtin_tray_click_action` UT + app helper | `LeftClick + show_on_click=true -> Some(ShowAll)`；`RightClick -> None`；窗口状态不变 |
| desktop: 托盘事件线程启动失败 | tile/tray init 纯状态 UT | 失败后 CLIENT 与 ITEM 均空，`client()` 返回 `TrayError::BridgeUnavailable` |
| desktop: 拖动窗口返回错误 | `desktop_context.rs` helper UT（错误分支可注入） | 错误被记录，不 panic |
| desktop: OHOS 编译不含桌面事件分支 | `launch_ohos.rs`/`ipc.rs`/`webview.rs` cfg 审查 | OHOS 无 Muda/Tray/WindowsDrag 分支；`WindowsDrag*` cfg windows |
| desktop: 菜单纯转换有生产消费者 | `menu_model.rs` 转换 UT + `menubar.rs` 静态审查 | click -> `ItemClick{menu_id,window_id}`；open -> `WillOpen{window_id}`；转发线程调用这两个函数 |
| clipboard: 读权限缺失返回权限错误 | `clipboard.rs` classifier/downcast UT | `READ_PASTEBOARD`/authorization/`Permission denied`/独立 `201` -> `is_permission_denied == true` |
| clipboard: 空剪贴板返回 None | 既有插件空结果测试/真机记录 | 插件成功空结果 -> `Ok(None)`，`is_permission_denied` 不适用 |
| clipboard: 其他错误不被标记为权限错误 | `clipboard.rs` 既有负例 UT | `API 18`、`1..512 records`、`4201` -> `read_error_degrades == false` 且 `is_permission_denied == false` |
| tray spec: 图标校验与固定错误 | 既有 trayicon 校验 UT | 三个精确 `InvalidInput` 文案保持不变 |
| tray spec: 悬停提示 UTF-16 限制 | 既有 trayicon 校验 UT | 128 通过、129 精确错误、空通过且 `hover_tips == None` |
| tray spec: 添加载荷与默认快捷操作 | trayicon payload UT | `ability_name == ""` + 其余字段/映射为既有期望 |
| tray spec: 菜单图标选项校验 | 既有 trayicon UT | 默认 24、长度不匹配精确错误、selected 原样 |
| tray spec: 添加查询移除 | `[device]` manual tests / runner 既有记录 | 首次 1 项、移除后空；失败记豁免 |
| tray spec: 更新图标菜单提示与预定义动作 | 既有 trayicon UT + `[device]` | 请求映射字段精确；空提示清 shadow；预定义 action 为 `PredefinedType::as_str()` |
| tray spec: 状态栏错误分类 | 既有 trayicon error classifier UT | 精确映射 `ApiTooLow{Some(n)}`/`Unsupported`/`Ownership`/`Session`/`Plugin` |
| tray spec: 插件拒绝错误展示 | 既有 Display UT | 与设计固定文案逐字一致 |
| wiring: OHOS UserWindowEvent 分发 | `launch_ohos.rs` match 审查 + runner 既有测试 | 4 个 OHOS 变体分别调用对应 handle_* |
| wiring: 插件注册顺序与幂等 | `util.rs` probe UT + setup 静态检查 + `[device]` 重复 init | menu 先于 statusbar；仅 Ok(None) 注册；重复刷新客户端/sender；插件错误不 panic |
| wiring: 菜单事件发送器与转发 | sender epoch 纯状态 UT + 转发函数 UT + `[device]` | 每次 init 新 channel/线程；click/open 映射精确；旧线程退出；不因旧 sender no-op |
| wiring: 状态栏事件订阅与转发 | 转发纯函数 UT + `[device]` | IconClick -> `TrayIconEvent`，MenuClick -> `TrayMenuEvent`；订阅失败不保存 client；重复 init 替换 |
| wiring: 内置菜单动作与托盘左键/右键行为 | app handler 纯 helper UT + `[device]` | float-top 切换/翻转；devtools 切换；其他忽略；左键 ShowAll；右键不改窗口 |
| wiring: OHOS 事件钩子分发 | runner 既有 hook 测试/`[device]` | handler 在 tick apply_event 收到对应引用 |
| wiring: 钩子 cfg 隔离与非 OHOS 不变 | 非 OHOS `cargo check`/源码 cfg 检查 | OHOS 专属模块不参与非 OHOS；桌面路径不变；mobile_shortcut 仅 ios/android |
| wiring: 无线程阻塞与无 tokio | 静态 grep + 依赖检查 | OHOS 菜单/状态栏/快捷键路径无 tokio；主线程无 block_on；工作线程用 std thread/channel |

## Task Signals

tags: [ffi, concurrency, error-handling, cfg-gating, testing]
routed_skills: []

说明：运行时 cfg 门控、全局句柄刷新与 FFI/NAPI 边界变更；本环境无 `rb-knowledge-routing`
可用 skill（记录 `⚠️ PB-A/PB-C unavailable`），未追加 rust-* skill。

## Risks

- **SC8/D10 偏离待确认**：roadmap SC8 字面要求 OHOS `launch_virtual_dom_blocking` 对齐
  `!`；本设计选择保留 `()` 并记录平台例外（技术上唯一不破坏 `#[ability]` init 的方案）。
  需 PM 在 apply 前确认并修订 roadmap SC8 文本；若拒绝则升级为架构级重新设计，不在 p1。
- companion repo rev 未同步时本地会使用旧 tao/ability/wry，默认 launch 仍 panic；实现任务
  包含 diff 审查、`cargo check --target aarch64-unknown-linux-ohos` 目标门控（需
  `DIOXUS_OHOS_ABILITY_SRC`/SDK，缺环境时记录跳过）与真机断言。
- host-check `-SkipTarget` 或缺少 OHOS SDK 时目标静态检查可能被跳过；门控任务要求显式
  记录是否执行目标检查，不得把跳过当作通过。
- p1 修改 `packages/**`/`examples/**` 会使 `patches/manifest.json` 的 `sourceCommit`/sha256
  过期；提交后必须重生成并校验 patch series，或由 PM 明确记录例外。
- `futures::lock::Mutex` 在 worker `block_on` 中的 Send 约束若不可用，改用 crossbeam 串行化，
  行为与 UT 语义不变。
- 托盘/菜单事件线程刷新依赖 channel 断开/shutdown 信号；真机 Ability 重建是否触发二次
  setup 属 §9 记录项，需设备验证。
- clipboard 行为从 `Ok(None)` 改为 Err 是语义变更，调用方/示例需按新 `is_permission_denied`
  处理；归档时需同步主 spec Purpose（当前只读未改）。
