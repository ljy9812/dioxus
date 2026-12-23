# Design: ohos-adaptation-fixes-r6-p3

## Context

本设计基于对以下源码的逐条核对（2026-12-23，本地 `deps-tauri3` 为非 git 快照，路径相对 `D:\xuqiu\dioxus-ohos\`）：

- **实际路径与 roadmap 预估路径的差异（以实际为准）**：
  - `deps-tauri3/tao/src/ohos_pure.rs`（纯函数层）
  - `deps-tauri3/tao/src/platform_impl/ohos/{event_loop.rs,window.rs,mod.rs,monitor.rs}`
  - `deps-tauri3/tao/src/platform/ohos.rs`（`WindowExtOpenHarmony` trait）、`deps-tauri3/tao/src/window.rs`（公开 `Window`）
  - `deps-tauri3/wry/src/ohos/mod.rs`、`deps-tauri3/wry/src/ohos_pure.rs`、`deps-tauri3/wry/src/custom_protocol_workaround.rs`
  - `deps-tauri3/openharmony-ability/crates/{ability,plugin-webview,plugin-app-control,plugin-window,plugin-resource,plugin-autostart,plugin-clipboard,plugin-accessibility,plugin-notification,plugin-statusbar,plugin-menu}/**`
  - `deps-tauri3/openharmony-ability/native_ability/src/main/ets/{ability/NativeAbility.ets,ability/NativeWindowAbility.ets,window/WindowManager.ets,window/WindowEventObserver.ets}`（`NativeWindowAbility.ets` 不在 `plugins/**` 下）
  - `deps-tauri3/openharmony-ability/plugins/*/src/main/ets/*.ets`
  - `packages/desktop/src/{app.rs,window_ops.rs,desktop_context.rs,deep_link.rs,deep_link_model.rs,ohos_boot.rs,ipc.rs}`
  - 只读：`packages/desktop/src/launch_ohos.rs`（p2 拥有）
- **关键已核实事实**：
  - `OpenHarmonyApp` 不暴露 `&Env` 获取器；tao 通过 `tao::platform::ohos::{set_ohos_main_thread_env, clear_ohos_main_thread_env}` 发布/清除 N-API 主线程 Env，tao 内部经 `platform_impl::ohos::ohos_main_thread_env() -> Option<Env>` 读取。
  - `AppControlExt::{terminate(&self, env, code), hide_ability(&self, env), show_ability(&self, env)}` 已实现（`plugin-app-control/src/lib.rs`），内部走 `with_main_thread_bridge(env, |b| b.call_sync::<AppControlBridgePlugin, _, _>(...))`；`BridgeMainThread::call_sync` 要求当前 Env 与 endpoint owner Env 相同，仅可在 N-API 主线程调用；`BridgeRuntime::call_sync_from_worker` 在主线程会死锁。
  - `AppControlBridgePlugin` 为 `MainThreadSyncBridge`（`ID = "ohos.app-control"`，`REQUIRED_CONTEXTS = &[Ability]`）；`launch_ohos.rs:147-152` 已注册，p3 不修改。
  - `AppControlPlugin.ets`：`terminate` 用 `setTimeout(() => ctx.terminateSelf(), 0)` 异步执行并立即 `ack(true)`（退出码仅 advisory 日志）；`hide-ability` 调 `ctx.hideAbility()`、`show-ability` 调 `ctx.startAbility(want)`，catch 仅 hilog；`restart` 检查 `typeof applicationContext.restartApp !== "function"`（API12+）。
  - tao `event_loop.rs`：`run` 调 `let _ = self.run_return(event_handler);`；`run_return` 在 OHOS 上注册回调后立即返回 0（初始化错误分支当前返回 0）；事件闭包只检查 `control_flow == ControlFlow::Exit`（`ExitWithCode(n)` 被丢弃）；退出检查硬编码 `app.terminate(&env, 0)`；`handle_new_want` 调 `ohos_pure::newwant_uris`（空 URI 返回 `Some(Vec::new())`，当前注释声明 OHOS 有意在空 urls 时也发 `Event::Opened`）。
  - `launch_ohos.rs` 事件闭包对每个事件先调 `app.tick(&window_event)`，随后 match（`Event::Opened` 落入 `_ => {}`），闭包末尾 `*control_flow = app.control_flow`；tao 在本次 `MainEvent` 结束的退出检查读取退出码并 `terminate`。`App::tick` 开头把 `control_flow` 重置为 `Wait`（`launch_ohos` 在 match 后复制，兼容）。
  - `WindowStateMirror::new` 默认 `visible = true`；`Window::set_visible(false)` 对所有 `is_ui_ability_window()`（含 id > 0）仅 `log::error!` 并 return，无 minimize 路径；`Window::close()` 对所有窗口调用 `destroy_window(window_id)`（ArkTS `WindowPlugin.ets:1068-1069` 拒绝 id 0）。
  - `platform_impl::ohos::Window` 的字段私有，`WindowExtOpenHarmony` 的 impl 位于 `platform/ohos.rs` 可访问内部；公开 `tao::window::Window` 以 `#[cfg(target_env = "ohos")]` 固有方法暴露 OHOS 扩展（`set_visible_checked`/`request_close`/`try_bridge_runtime`）；`WindowExtOpenHarmony::bridge_runtime` impl 原先使用 `.expect("BridgeRuntime not available — EventLoop not initialized")`（`tao/src/platform/ohos.rs`），唯一外部调用者为 `packages/desktop/src/webview.rs`（p4 拥有）。协调结果：p4 已改用 `try_bridge_runtime`（webview.rs:606），p3 已移除旧 `bridge_runtime` trait/固有方法与 expect。
  - `ability/src/app/geometry.rs` 的 `window_rect_for/inner_rect_for/outer_rect_for` 按 `window_id` 在 `HashMap` 中查找（每窗口独立）；`window.rs` 中 "mirrored rects track main window" 注释失实。
  - `event_loop.rs` 的 `MainEvent` match 无 `SubWindowClosed` 分支（落入 `unknown => trace!`）；ArkTS `WindowEventObserver.onClosed` 仅对 `windowId > 0` 调 `onSubWindowClosed`。
  - `lifecycle.rs:267` 的锁是 `avoid_area_change_app.inner.write().unwrap()`（不是 `avoid_areas` 字段）。
  - `plugin-webview/src/protocol.rs` HTTPS 拦截：有 body 未处理 `respond(not_found_response())`；无 body 未处理 `return false`（passthrough）。`https_protocol_for_url` 对 `[` 开头 host 返回 `None`，既有 UT 覆盖 `[::1]`/`[::1]:8443`/userinfo。
  - `wry/src/custom_protocol_workaround.rs` 的 `is_work_around_uri` 仅按前缀匹配，`https://tauri.com/` 命中协议 `tauri`（现有测试记录该上游行为）。
  - `wry/src/ohos/mod.rs` 的 `zoom_transition`/`clamp_zoom_target` 在 `ohos/mod.rs`（`ohos_pure.rs` 无此函数）；既有 UT `ut_clamp_zoom_target_passthrough_class_is_not_clamped` 断言 `clamp_zoom_target(0/NaN/inf)` 原样透传。
  - `window_ops.rs` 的 `WindowKind` 只有 `UiAbility`/`SubWindow`（2×7=14 组合）；`(UiAbility, Hide/Close)` 当前 `Unsupported`；`app.rs` 主窗 `WindowHides` 仅 `tracing::warn!`，主窗 `WindowCloses` 设 `ControlFlow::Exit` 且不调 `window.close()`。
  - `desktop_context.rs::set_fullscreen` 在 `current_monitor()` 为 `None` 时静默 no-op；`app.rs::resize_window` 与 `set_ohos_global_hotkey_handler` 用 `_ =` 丢弃错误。
  - `deep_link.rs` 的 `capture_startup_event()` 位于 `deep_link.rs:80-102`（由 `launch_ohos.rs:282` 调用），`ohos_boot.rs` 只有 `extract_want_args` 等；`deep_link.rs` 函数为 `#[cfg(target_env = "ohos")]`。`ipc.rs` 测试 `ut_deep_link_startup_only_docs_source` 断言 startup-only 文档。
  - `plugin-notification` Rust client（`crates/plugin-notification/src/lib.rs`）仅有 `set_badge`/`show`/`parse_response`/`dismiss_all`/`dismiss`，无授权请求/状态查询方法；ArkTS `NotificationPlugin.ets:223-228` 已使用 `notificationManager.isNotificationEnabled()` 与 `requestEnableNotification(context.abilityContext)`；`AsyncPluginBase` 带 `requires: ["ability"]` 与 `context.abilityContext`。
  - ArkTS 无 host 编译器；`native_ability/src/test/LocalUnit.test.ets` 可参考。

## Goals / Non-Goals

### Goals

1. 主窗 hide/show/close 经 app-control 生效，`window_ops` 支持矩阵、`perform`、`feature_support`、`WindowState`/`RestoreAction` 语义一致；非主窗路径不回归；无 Env、API 版本不满足或平台拒绝时显式失败/错误日志，不 panic、不伪造成功。
2. `ControlFlow::ExitWithCode(code)` 退出码传递到 `AppControlExt::terminate(env, code)`；`run` 显式检查 `run_return` 注册结果。
3. 深链运行期推送：tao `Event::Opened { urls }` → desktop `OhosDeepLink`；空 URI 不派发；启动期 `take_pending_event` 与运行期去重；`deep_link.rs`/`ipc.rs` 文档同步。
4. tao/wry/plugin-webview/ability 逐项修复有 host UT（纯函数抽到 `*_pure.rs`）或 OHOS target 编译检查 + ArkTS 静态核对；错误不再静默吞；平台限制注释准确；无新增 panic 面；不引入 tokio。
5. 三项评估项（`delete_cookie` 过期覆盖、`persist_window_state`/`resume_from_state`、notification 自动订阅）给出结论并写入注释/文档/交接；`plugin-notification` 新增显式授权请求/状态查询 bridge 方法（`is_enabled`/`request_enable`）作为 p3→p4 交接。
6. `openspec validate --strict` 通过；设计含 Test Design（逐 Scenario 映射）与 Task Signals；任务可按函数级锚点实现。

### Non-Goals

- 不实现 `delete_cookie`、窗口状态持久化/恢复、notification 自动订阅（保持显式 Unsupported/Err 并文档化；notification 仅提供显式授权 API 供 p4 调用）。
- 不修改 `launch_ohos.rs`、`menubar.rs`、`trayicon.rs`、`hooks.rs`、`menu_model.rs`、`lib.rs`、`default_icon.rs`、`webview.rs`、`packages/desktop/Cargo.toml`、根 `Cargo.toml`、`examples/**`、`packages/cli/**`、`patches/**`、`deps-eulogize/**`、`deps-tauri3/{muda,tray-icon}`、notes、`notification.rs`。
- 不引入 tokio 或 ylong_runtime；不批量替换 tao/wry 既有 `Mutex::lock().unwrap()`（见 D14）。
- 不新增 `tao/src/platform_impl/ohos/mod.rs` 改动（该文件不在 p3 改动与 companion 清单中）。
- 不做 ArkTS 真机验证（由 p5/验证阶段承担）；p3 提供静态核对清单与 LocalUnit 建议。

## Decisions

### D1 主窗 app-control 调用契约（tao + desktop + ArkTS）

**Env 获取路径**：tao 内部使用 `platform_impl::ohos::ohos_main_thread_env()`（`OHOS_MAIN_THREAD_ENV: AtomicPtr<c_void>`，由 `set_ohos_main_thread_env` 设置、`clear_ohos_main_thread_env` 在 terminate 成功后清除）。`OpenHarmonyApp` 不新增 `env` 获取器（不改 ability 公共 API 面）。desktop 不直接获取 `&Env`，只调用 tao 暴露的 fallible 方法。

**主线程 vs worker**：`AppControlExt::{terminate,hide_ability,show_ability}` 只能在 N-API 主线程调用（`BridgeMainThread::call_sync` 要求当前 Env 与 endpoint owner Env 相同；`call_sync_from_worker` 在主线程会死锁）。OHOS 事件循环回调、desktop `App::tick`/窗口操作均在主线程，主线程直接调用是唯一可行路径。`AppControlClient`（worker 安全 async）当前只有 `restart`/`set_color_mode`，p3 不为其新增 terminate/hide/show 方法。

**方法分层（可编译的可行路径）**：

- 在 `tao/src/platform_impl/ohos/window.rs` 的 `Window` 上新增 `pub(crate)` 的 `set_visible_checked(&self, visible: bool) -> Result<(), String>` 与 `request_close(&self) -> Result<(), String>`（实现逻辑，可访问 `self.app` 与私有字段）。
- 在公开 `tao/src/window.rs` 的 `Window` 上新增 `#[cfg(target_env = "ohos")]` 固有方法 `set_visible_checked(&self, visible: bool) -> Result<(), String>` 与 `request_close(&self) -> Result<(), String>`，委托 `self.window.set_visible_checked(visible)` / `self.window.request_close()`（与 `try_bridge_runtime` 固有方法同一模式）。
- `WindowExtOpenHarmony` trait 只声明其必需方法；**不**为 `set_visible_checked`/`request_close` 提供默认实现（trait 默认方法无法访问 `tao::window::Window` 私有字段 `window`）。
- 既有 `Window::set_visible(bool)` 委托 `set_visible_checked` 并 `log::error!` 失败；`close()` 对主窗委托 `request_close()` 并 `log::error!` 失败；非主窗保持现有 `destroy_window(window_id)` 路径。

**`set_visible_checked` 状态机**（`platform_impl::ohos::Window`）：

- **主 UIAbility 窗口（UIAbility 且 `window_id == Some(0)`）**：
  - hide：镜像 `visible == false` 直接 `Ok(())`；否则取 `ohos_main_thread_env()`：`None` → `log::error!` 并返回 `Err("main-thread Env unavailable")`，镜像不变；`Some(env)` → `self.app.hide_ability(&env)`，成功置镜像 `false`，失败记录 error 并返回 `Err(format!("hide_ability failed: {e}"))`，镜像不变。
  - show：镜像 `visible == true` 直接 `Ok(())`（不调 `show_ability`，避免启动期 root init 的 `set_visible(true)` 触发 `startAbility` 循环；`WindowStateMirror::new` 默认 `visible=true` 保证启动期 no-op）；镜像 `false` 时取 env：`None` → 显式 `Err`，镜像不变；`Some(env)` → `self.app.show_ability(&env)`，成功置镜像 `true`，失败返回 `Err`，镜像不变。
- **独立 UIAbility 窗口（UIAbility 且 `window_id > 0`）**：hide/show 均返回显式 `Err("hide/show is not supported for non-main UIAbility windows")` 并 `log::error!`，MUST NOT 调用 `hide_ability`/`show_ability`（保持现有"无 hide API"语义但升级为 `Err` 可观测）。
- **SubWindow**：保持现有 `minimize_window`/restore/show 路径（含乐观镜像与回滚），返回 `Ok(())` 表示已派发，不调用 app-control。
- **平台限制**：OHOS PC/2in1 上 `hideAbility()` 可能不可用；`AppControlPlugin.ets` 增加同步能力检查：`typeof ctx.hideAbility !== "function"` → `throw new Error("hideAbility is not available on this device")`；`typeof ctx.startAbility !== "function"` → `throw new Error("startAbility is not available on this device")`（使 `call_sync` 立即得到 `Err`，不伪造成功）；异步 promise 拒绝在 catch 中 `hilog.error` 记录（`ack(true)` 仅表示 ArkTS 已接受请求，不是 OS 成功）。`terminate` 保留 `setTimeout` 异步 `terminateSelf()` + catch `hilog.error`；退出码作为 advisory 日志记录（`terminateSelf()` 无 code 参数）。

**主窗 close 路由**：

- `request_close()`（主窗）：取 env → `self.app.terminate(&env, 0)`；成功 `Ok(())`；无 env/失败显式 `Err`；不调用 `destroy_window(0)`。`request_close()` 成功后进程将由 `terminateSelf` 结束（tao 标记 `terminated`/清 env 的既有退出路径不再重复调用）。
- desktop `handle_close_requested` 主窗 `WindowCloses`：移除 webview 并设 `self.control_flow = ControlFlow::ExitWithCode(0)`，**不**调用 `window.close()`；`launch_ohos.rs` 事件闭包末尾把 `app.control_flow` 复制到 tao `control_flow`，tao 在本次 `MainEvent` 结束的退出检查读取 `exit_code` 并调用 `app.terminate(&env, code)`（见 D2）。子窗/独立 UIAbility 窗口（id > 0）仍调用 `window.close()`（window 插件 destroy），保持不回归。
- ArkTS `WindowPlugin.ets` 的 `destroy-window` 对 `windowId === 0` 保持拒绝，错误文案改为 `"Cannot destroy the main Ability window (id 0); use the app-control terminate action instead"`；id > 0 仍可 destroy。

**`WindowExtOpenHarmony::bridge_runtime` panic 修复（协调结果：旧方法已移除）**：

- p3 实现期按 PM fallback 裁决新增 `try_bridge_runtime` 并保留 deprecated 旧方法；p4 落盘后 `packages/desktop/src/webview.rs:606` 已改用 `window.try_bridge_runtime().map_err(...)?`，旧 `bridge_runtime` 已无生产调用方。
- 协调收尾：移除 `WindowExtOpenHarmony::bridge_runtime` trait 方法、impl 与公开 `tao::window::Window` 固有 `bridge_runtime` 方法及对应 `expect`；仅保留 `try_bridge_runtime(&self) -> openharmony_ability::napi_ohos::Result<BridgeRuntime>`（trait + 公开 `Window` 固有方法，impl 返回 `self.window.bridge_runtime()`，内部 `platform_impl` 方法不变）。
- 源断言 `tao/src/ohos_pure.rs::bridge_runtime_has_no_expect` 更新为：`platform/ohos.rs` 与 `window.rs` 生产段无 `fn bridge_runtime(` / `#[deprecated` / `expect("BridgeRuntime`；`try_bridge_runtime` 返回 `Result` 且无 `expect`。
- 剩余交接项：p4 `notification.rs` 对 `NotificationClient::{is_enabled, request_enable} -> Result<bool>` 的薄封装（p4 不得自动订阅、未授权须显式错误）。

### D2 ExitWithCode 与退出码传递（tao）

- `ohos_pure.rs` 新增 `pub(crate) fn exit_code_from_control_flow(control_flow: &ControlFlow) -> Option<i32>`：`ExitWithCode(code) => Some(code)`（`ControlFlow::Exit` 即 `ExitWithCode(0)`），`Wait`/`Poll` => `None`。
- `EventLoopWindowTarget` 增加 `exit_code: Cell<i32>`（默认 0）；`run_return` 事件闭包中 `if let Some(code) = exit_code_from_control_flow(&control_flow) { target.p.exit_code.set(code); target.p.exit.set(true); }`。
- 退出检查：`app.terminate(&env, window_target.p.exit_code.get())`；失败保留 env 与 code 重试；成功后 `terminated=true`、`clear_ohos_main_thread_env()`；无 env 记录 error 并标记 terminated（不 panic）。
- `run`：改为 `let code = self.run_return(event_handler); if code != 0 { log::error!("[tao-ohos] event loop did not start (code {code})"); }`。`run_return` 初始化错误分支返回 `1`（行为变更：原返回 0），文档说明 `0` = 已注册、`1` = 初始化失败；进程退出码由 `terminate(code)` 传递。
- 事件闭包时序：`launch_ohos.rs` 在 match 末尾复制 `app.control_flow`；tao 在本次 `MainEvent` 结束的退出检查读取退出码并 terminate。`App::tick` 开头重置 `control_flow = Wait` 依赖 `launch_ohos.rs` 在 match 后复制（已核对，兼容，不改 `launch_ohos.rs`）。
- `PrepareToTerminate` 被 `prevent_exit` 时 `answer.prevent()` 不退出；未阻止时系统终止 Ability（`Destroy` → `LoopDestroyed`），退出码不参与（文档说明）。

### D3 深链运行期推送与去重（tao + desktop）

- **tao 空 URI**：`ohos_pure::newwant_uris(uri)`：`uri.trim().is_empty()` → `None`；`url::Url::parse` 失败 → `None`；成功 → `Some(vec![url.to_string()])`。更新注释（不再保留 empty yields `Some(vec![])`）。`handle_new_want` 在 `None` 或解析结果为空时 `log::warn!` 且不派发。删除 `event_loop.rs` 中"OHOS intentionally emits Event::Opened even when urls is empty"旧注释，改为说明：单实例暖启动无 URI 不再发 `Opened`，`want.parameters` 仍由 ability `store_want_parameters` 存储（可经 `take_want_parameters()`/`latest_uri()` 读取）；deep-link 插件 OHOS 分支本就忽略空 urls，行为无回归。
- **UT 变更**：`newwant_empty_uri_emits_empty_opened` 改为 `newwant_empty_uri_is_none`（`""`、`"   "`）；保留非法 URI `None` 与合法 URI `Some(vec![...])`；新增 `newwant_normalizes_url`（`https://a.example` → `https://a.example/`）。
- **desktop 运行期入口（唯一实现）**：`App::tick`（`app.rs`）在 OHOS 分支匹配 `tao::event::Event::Opened { urls }`：空 urls 忽略；非空构造 `DeepLinkEvent::from_runtime_urls(&urls, deep_link::take_want_parameters().unwrap_or_default())`，再调用 `deep_link::note_runtime_opened(&event)`；返回 `true` 时 `handle_ohos_deep_link(event)` → `proxy.send_event(UserWindowEvent::OhosDeepLink(event))`（失败 warn）。`launch_ohos.rs` 的 `OhosDeepLink(_) => {}` 臂不变（`app.tick` 已先行 `apply_event` 分发）。
- **去重（单一实现，无重复路径）**：`deep_link_model::dedupe_runtime_event(pending: Option<DeepLinkEvent>, runtime: &DeepLinkEvent) -> (Option<DeepLinkEvent>, bool)` 纯函数：若 pending 与 runtime 的 `uri` 与 `parameters` 完全相同 → `(None, false)`（清空 pending，运行期不派发）；否则 `(pending, true)`。`deep_link::note_runtime_opened(event)` 在 `STARTUP_DEEP_LINK` 互斥锁内调用该纯函数：结果 `None` 时写回 `None`（清空）并返回 `false`；否则保留写回并返回 `true`。`App::tick` 不自行比较，仅依据返回值派发。
- **`deep_link.rs` cfg**：`STARTUP_DEEP_LINK` 与 `note_runtime_opened`/`take_pending_event` 等改为 `#[cfg(any(target_env = "ohos", test))]`（允许 host UT）；非 OHOS 非 test 不编译。
- **冷启动不重复**：`onAbilityCreateWithWant` 只存初始 want（不发 `NewWant`，见 D8）；冷启动仅由 `Init` 的 `take_pending_event` 派发；运行期仅 `onNewWant` → `MainEvent::NewWant` → `Event::Opened`。
- **`deep_link_model.rs`**：新增 `DeepLinkEvent::from_runtime_urls<U: AsRef<str>>(urls: &[U], parameters: Vec<WantParameter>) -> Option<DeepLinkEvent>`（空 urls → None；取首个 URL 字符串；参数同步）；泛型 `AsRef<str>` 直接接受 tao `Event::Opened` 的 `url::Url`（`Url: AsRef<str>`），避免在 `packages/desktop/Cargo.toml`（p3 范围外）新增 `url` 直接依赖；UT 覆盖空/多 URL/参数透传。`deep_link_event_from_startup` 行为与既有 UT 不变。
- **文档**：`deep_link.rs` 模块注释与 `ipc.rs::UserWindowEvent::OhosDeepLink` 注释改为 "startup (initial want via `take_pending_event`) + runtime (tao `Event::Opened` pushed through `App::tick`)"；`latest_uri()` 轮询保留兼容并注释。`ipc.rs` 测试 `ut_deep_link_startup_only_docs_source` 更新为断言文档含 `startup` 与 `runtime`/`Opened`，并断言 `deep_link.rs` 文档含 `latest_uri` 兼容说明；`launch_ohos.rs` 源断言（`app.tick`/`apply_event`）保持通过。
- **`capture_startup_event` 位置**：位于 `deep_link.rs:80-102`（不是 `ohos_boot.rs`）；在 `deep_link.rs` 补源断言 `capture_startup_event` 调用 `take_initial_uri` 与 `take_want_parameters`；`ohos_boot.rs` 仅保留 `extract_want_args` 等既有 UT。

### D4 window_ops 支持矩阵、运行期错误与 desktop 路由

- `window_ops.rs`：
  - `WindowKind` 只有 `UiAbility`/`SubWindow`（2×7=14 组合）；`operation_support` 全部返回 `Supported`；`WindowOpSupport` 枚举保留。
  - 新增 `WindowOpError::Runtime { op: WindowOp, kind: WindowKind, reason: String }`；`Display` 格式 `"window operation {op:?} on {kind:?} failed: {reason}"`；`WindowOpError` 去掉 `Copy`（保留 `Clone`/`PartialEq`；grep 确认 p3 文件无 `Copy` 依赖，handoff 告知 p4）。
  - `perform`：`Show`/`Hide` → `window.set_visible_checked(true/false).map_err(|reason| WindowOpError::Runtime { op, kind, reason })`（主窗走 app-control；SubWindow 走既有实现；独立 UIAbility id > 0 返回显式 Err）；`Close`：主窗（UiAbility 且 id 0）`window.request_close()`，SubWindow 与 UIAbility id > 0 `window.close()` 返回 `Ok(())`；其余 op 保持调用 tao setter。
  - `feature_support`：保持 `AlwaysOnBottom`/`SetCursorPosition`/`StatePersistence` 均为 `Unsupported`（D11/D12）；`WindowState`/`RestoreAction` 语义文档：`WindowState` 只反映 minimized/maximized/fullscreen，可见性由 `Show`/`Hide` 表达；`Hide` 成功后主窗 `is_visible()==false`，`Show` 调 `show_ability`。
- `app.rs`：
  - 主窗 `WindowHides`：`perform(tao_window, WindowOp::Hide)`；`Err` 时 `tracing::error!`（不再仅 warn）；SubWindow 保持 `perform(Hide)` + error 日志。
  - 主窗 `WindowCloses`：移除 webview 并 `self.control_flow = ControlFlow::ExitWithCode(0)`，不调 `window.close()`；子窗/独立窗口保持 `window.close()`；`exit_on_last_window_close && webviews.is_empty()` → `ExitWithCode(0)`。
  - `resize_window` 的 `set_bounds` 失败 `tracing::warn!`；`set_ohos_global_hotkey_handler` 的 `send_event` 失败 `tracing::warn!`；`handle_ohos_tray_icon_event` 的 `set_visible(true)` 用 `set_visible_checked` 并失败 warn。
  - `persist_window_state`/`resume_from_state`：保持非 OHOS/debug cfg；OHOS 文档说明禁用状态持久化（D12）。
  - `handle_ohos_deep_link`：`send_event` 失败 warn；`tick` 的 `Event::Opened` 分支见 D3。
- `desktop_context.rs`：
  - `set_fullscreen`：`let monitor = self.window.current_monitor(); self.window.set_fullscreen(fullscreen.then_some(WryFullscreen::Borderless(monitor)))`（`None` monitor 回退 `Borderless(None)`，不再静默 no-op）；纯函数 `fullscreen_target(fullscreen: bool, monitor: Option<MonitorHandle>) -> Option<WryFullscreen>` + UT。
  - `DesktopService` 文档更新 OHOS 平台限制（delete_cookie/focus_parent 显式 Err、always_on_top 失败可观测、set_fullscreen 回退主屏、主窗关闭经 terminate）。

### D5 tao 窗口 setter、几何、事件与平台限制

- **bridge 未就绪 setter 静默丢弃修复**：`platform_impl::ohos::window.rs` 中 `let Some(client) = self.bridge_client(op) else { return; };` 的 eager 路径统一改为 `spawn_or_queue_deferred(op, move |client| async move { if let Err(e) = client.<op>(...).await { log::warn!(...); } })`（捕获参数值，重放时重新解析 client），覆盖 `set_inner_size`、`set_outer_position`、`set_title`（先写缓存）、`set_decorations`、`set_ime_position`、`set_focus`、`set_focusable`、`set_resizable`、`set_maximized`、`set_minimized`、`set_background_color`、`set_cursor_icon`、`request_user_attention`、`set_cursor_visible`、`set_ignore_cursor_events`、`set_cursor_grab`、`set_content_protection`。
- **`drag_resize_window(direction)`**：`drag_resize_plan(api_version) -> DragResizePlan { SkipLowApi, Dispatch }`：`sdk_api_version() < 20` → `SkipLowApi`（warn 跳过）；否则 Dispatch，`direction` 不映射（debug 日志），走 deferred + 失败 warn。
- **`set_always_on_top`**：`topmost_plan(kind, api_version, window_id) -> TopmostPlan { SkipSubWindow, SkipLowApi, SkipNoWindowId, Dispatch }`：SubWindow → `SkipSubWindow`（error 日志）；`api_version < 14` → `SkipLowApi`（warn，不改镜像）；`window_id == None` → `SkipNoWindowId`（debug）；否则 Dispatch，先写镜像，异步 Err 回滚镜像并 `log::error!`。ArkTS `WindowManager.setWindowTopmostForWindow`：API < 14 抛 `new Error("setWindowTopmost requires API 14+ (current N)")`（不再 no-op），catch 记录后 rethrow。
- **`set_window_icon`**：保持 `window_icon_plan` 条件与 warn 日志；异步 Err 升级为 `log::warn!`。
- **`set_cursor_grab`/`set_ignore_cursor_events`/`set_content_protection`**：可同步判定的前置条件立即返回 `Err`（grab API<22、ignore 无 window_id，保持）；`set_content_protection` API<15 warn 并 return（void API，文档记录）；异步平台拒绝统一 `log::error!`（content protection 无镜像），文档明确"异步平台拒绝经日志可观测，tao 签名不返回它"。
- **背景色 alpha**：`CreationInput.background_color` 与 `CreationPlan.background_color` 改为 `Option<u32>`（`0xAARRGGBB`）；创建路径传 `rgba_to_ohos_color(self.transparent, attrs.background_color)`；删除 `format!("#{r:02X}{g:02X}{b:02X}")`；`set_background_color` 保持同一编码。UT：`creation_plan_preserves_alpha`（`(0x80,0xFF,0,0)`→`Some(0x80FF0000)`；transparent→`Some(0)`；None→`None`）；更新既有 UT `creation_plan_applies_geometry_and_background` 期望 `Some(0xFFFF0000)`。
- **title 缓存一致性**：`set_title` 先写 `self.title` 再派发 deferred；`title()` 返回缓存（默认 `""`）；文档说明缓存是最后请求值；源断言（缓存写入在 `spawn_or_queue_deferred` 之前）。
- **几何 getter**：按 `window_id` 调 `inner_rect_for/outer_rect_for`（per-window HashMap）；修正 `window.rs` 失实注释；`outer_size` 的 `content_rect()` 回退仅当 `window_id == Some(0)` 且窗口 rect 为零时保留，子窗回退自身 inner rect/零并 debug 日志；ability `geometry.rs` 补 per-window host UT。
- **`WindowResize` 回归**：源断言 `MainEvent::WindowResize` → `handle_window_resize` → `Event::WindowEvent::Resized`；`resize_dispatch_*` UT 保持。
- **IME**：`ime_mapping(ImeHide)` → `ImeMapping::LogOnly("ime-hide")`（不合成 Enter）；UT 更新；`ImeShow` 等 LogOnly 注释记录 tao 无对应事件。
- **keycode/scancode 与鼠标 back/forward**：保持现有映射并补注释/UT（重复别名取最小 scancode；`Other(4/5)` 降级记录）。
- **未消费 `MainEvent`**：显式增加 `MainEvent::SaveState { .. } => Self::handle_save_state()`（debug 日志）、`MainEvent::LowMemory`/`MainEvent::AvoidAreaChange`（log info/debug）、`MainEvent::SubWindowClosed(window_id) => Self::handle_window_closed(&event_loop_cell, window_id)`（新增 `handle_window_closed`：清理 pinch/focus 并派发 `Event::WindowEvent::Destroyed`，不重复派发 `CloseRequested`）；`unknown` 保留 `trace!` 并注释列出未消费变体。源断言 `event_loop_sub_window_closed_handled`、`event_loop_save_state_handled`、`event_loop_window_resize_wired`。
- **文档项**：`set_cursor_position`/`drag_window` 保持 NotSupported；`set_cursor_visible` 全局指针；`is_focused` app 级近似；`always_on_bottom` warn no-op；`request_redraw` no-op；`set_fullscreen` 忽略 monitor（单屏 Borderless）、`fullscreen()` 返回 `Borderless(None)`。

### D6 wry / plugin-webview 协议与网络语义

- **HTTPS 拦截未处理语义统一**：`protocol.rs` 有 body 与无 body 两个分支在 handler 未处理（`Err` 或未接管）时均 `responder.respond(not_found_response())` 并 `return true`（删除无 body 的 `return false` passthrough）。UT：`https_intercept_unhandled_body_responds_404`、`https_intercept_unhandled_no_body_responds_404`、源断言无 `return false` 残留。
- **`https_protocol_for_url` IPv6**：现有实现对 `[` 开头 host 返回 `None` 且已有 `[::1]`/`[::1]:8443`/userinfo UT；p3 保持该 `None` 语义，补充未闭合括号 `https://[::1/x` 的测试与"IPv6 字面量无法编码为 `<label>.localhost`"拒绝原因注释；不改变合法 `<label>.localhost` 的提取结果；不 panic。
- **scheme 重复注册**：保留现有语义（同 scheme 同 options 幂等；不同 options `Err` 含 `already registered with different options`；engine_initialized/sealed/flushed `Err`）；`register` 文档说明，补 UT。
- **cookie target URL**：`cookie_target_url(domain, path)` 保持 `https://` 源（文档说明原因）；规范化：`domain.trim()`、去全部前导 `.`、转小写；拒绝空 host 或含空白/`;`/`/`/`?`/`#`/`@`/`\` 的 host；支持 `host:port`（端口须为 `1..=65535` 的十进制数字，拒绝 0、非数字、越界）与 `[IPv6]`（保留括号，端口校验）；`path` `None`/空 → `/`，非 `/` 开头补 `/`，去尾部 `/`（根路径除外）。UT 逐值覆盖：大小写、端口 8443/65535、端口 0/65536/99999/abc、每个非法字符、IPv6、尾斜杠。
- **`custom_protocol_workaround`**：`is_work_around_uri(uri, scheme, protocol)` 仅匹配 host 段严格等于 `<protocol>.localhost` 的 `https://`/`http://` URL（后随 `/`、`?`、`#`、`:` 或结束）；`https://tauri.com/`、`https://tauri.localhost.evil.com/`、`https://user@tauri.localhost/` → false；`apply`/`revert` 使用 `strip_prefix` 单次替换（不用全局 `str::replace`）；更新测试（原测试记录上游误匹配行为改为断言修正后拒绝）+ roundtrip/query/fragment 测试；注释说明跨平台 bug 修复。
- **download `temp_path`**：`download_temp_path(path) -> Option<String>`：空路径 → `None`；有效路径 `to_str` 成功用原文，非 UTF-8 用 `to_string_lossy` + warn；`ohos/mod.rs` 使用该 helper。
- **IPC URL parse 回退**：`ipc_uri_or_fallback(url) -> http::Uri`：空/非法 → `about:blank` + warn；`ohos/mod.rs` 使用。
- **异步 HTTPS handler 一致性**：HTTPS 拦截为同步回调，异步自定义协议走 `bind_custom_protocol_async`（`None` 响应即 404）；文档明确两者未处理均 404，核对无 `return false` 残留。

### D7 wry WebView 行为、错误与清理

- **bounds 缓存与主 WebView bounds**：`new_inner` 中 `if is_child && bounds.is_some()` 改为 `if bounds.is_some()`（主/子 WebView 均应用 `with_bounds` 初始 rect）；仅实际写入 create style 时播种缓存；`bounds()`/`set_bounds()` 文档更新；UT：主窗 with_bounds 写 style + cache、无 bounds 不播种、`i32::MIN` 不入缓存。
- **`print`/`create_pdf` `page_loaded` 时序**：新增 `print_gate(page_loaded) -> PrintGate { Proceed, ProceedWithWarn }`；`false` 时 `ProceedWithWarn`（派发 `PendingOp::Print`/`CreatePdf` + warn），不再硬错误；`create_pdf` 的 `callback(false)` 仅在派发失败时调用。
- **zoom 边界校验**：`WebView::zoom(level)` 在 clamp 前调用 `ohos_pure::validate_zoom_level(level: f64) -> Result<f64, String>`：`!level.is_finite() || level <= 0.0` → `Err("zoom level must be a positive finite number")`；正值保持 `clamp_zoom_target` 语义 clamp 到 `[1.0, 4.0]`；既有 UT `ut_clamp_zoom_target_passthrough_class_is_not_clamped` 不改（`clamp_zoom_target` 透传语义保留）。UT：0、-1、NaN、inf → Err；0.5 → 1.0；5.0 → 4.0；1.0/4.0 边界。
- **window_id 常量**：`ohos_pure.rs` 新增 `pub(crate) const OHOS_MAIN_WINDOW_ID: i64 = 0;`；`pl_attrs.window_id.unwrap_or(OHOS_MAIN_WINDOW_ID)` 替换字面量并注释与 tao `WindowId(0)`/`MAIN_WINDOW_ID` 对齐。
- **cookies worker send 错误**：`if tx.send(...).await.is_err() { log::warn!(...); }`。
- **devtools close 错误**：`if devtools_close_intent() { log::debug!(...); }`；`DEVTOOLS_ENABLED` 进程级 latch 文档。
- **`unsupported_attr_names` 死代码**：`new_inner` 调用 `log::debug!("[wry] ignored WebView attributes on OHOS: {:?}", crate::ohos_pure::unsupported_attr_names())` 并移除 `allow(dead_code)`；`ohos_pure.rs` 文档列出被忽略属性（`context`、`accept_first_mouse`、`back_forward_navigation_gestures`、`proxy_config`、`background_throttling`、`general_autofill_enabled`）。
- **eval 注释与无 tokio**：修正 `ohos/mod.rs:1350-1355` 注释（经 `eval_callback_payload` 返回 JSON 对象错误）；源断言 wry OHOS 生产代码（`ohos/mod.rs` 排除既有 `BridgeExecutor` 段，D14 复用不新增 tokio）不含 `tokio::` 且 eval 注释含 `eval_callback_payload`。
- **拖拽/drop**：plugin-webview 回调无返回值、ArkTS `onDragEnter/onDragMove/onDragLeave` 为 `void`，wry `drag_drop_handler` 的 `bool` 无法传播；`lib.rs` 的 `with_drag_drop_handler` 文档与 `ohos/mod.rs` 派发处注释说明 OHOS 忽略返回值；`drag_enter_payload` 文档说明 `paths` 为空（`onDragDrop` 才提供路径）；UT 保持 `paths` 为空断言。
- **`NewWindowFeatures`/`NewWindowOpener` 占位、无 page-close 回调、scale debug-only**：补文档/源断言。
- **`focus_parent`**：保持显式 `Err`；`delete_cookie`：保持显式 `Err`（D11）。
- **锁纪律**：p3 不批量替换 wry/tao 既有 `Mutex::lock().unwrap()`（不在本 phase 范围，记录为后续 phase 已知项）；p3 新增/直接修改的锁（ability `avoid_area_change_app.inner`、新增 helper）使用 poison 恢复或显式错误；不新增 `unwrap`/`expect`/`panic!`。

### D8 openharmony-ability Rust 生命周期与解析

- `lifecycle.rs`：新增 `dispatch_plugin_lifecycle_logged(app, event, site)`（`Err` → `warn!`）替换全部 7 处 `let _ = dispatch_plugin_lifecycle`；`avoid_area_change_app.inner.write()` 使用 `unwrap_or_else(|p| { warn!(...); p.into_inner() })`（源断言不含 `inner.write().unwrap()` 且含 `inner.write().unwrap_or_else`）；`window_rect_change` 的 drawable 解析失败 warn、`windowId` 用 `?` 传播；`on_window_stage_destroy` 缺 windowId warn + 0；`on_new_want` 的 uri 缺失 warn + 空串，continuation/parameters/isContinuation 解析失败 warn；`on_ability_create` restored state 失败 warn + 空串；`float_registered` 失败 warn + false；`on_ability_create_with_want` 保持仅存储（`store_initial_want_uri`）不发 `Event::NewWant` 并加顺序注释；`event.rs` 注释列出变体消费者。
- `ability/src/app/mod.rs`：`AbilityInitContext::from_object_with_resources` 的 `NativeResourceManager::from_napi_value` 失败 warn（保持 `resource_manager = None`）。
- `plugin-resource/src/lib.rs`：poison/注册错误 warn（已有）；保持 `resource_manager()`/`ResourceExt::resource_manager` 现状；**不**新增 `try_resource_manager`（无消费者，记录为后续需求）。
- `plugin-clipboard/mime.rs`：`read_entry` 表示读取失败 warn 并继续收集其它表示；补 host UT（一个表示失败仍返回其它表示）。
- `plugin-accessibility/src/lib.rs`：`unsubscribe_with` 失败恢复旧 slot 的 UT 补齐。
- `plugin-autostart`：`ensure_autostart_supported(api)` 保持 API21 检查；ArkTS 抛带原因错误（D9），Rust 侧错误消息保留原因；UT/文档更新。
- `plugin-notification`：新增授权请求/状态查询 bridge 方法（见 D13），Rust 侧错误 `?` 透传、无 panic、无 tokio；ArkTS 侧 `is-enabled`/`request-enable` 同步能力检查 + 错误传播（见 D9/D13）。

### D9 ArkTS 插件与 Ability 修复（静态核对项）

无法 host 编译；修改保持类型显式、无新增 `any`；核对方法见 D15。

- `NativeWindowAbility.ets`：`onWindowStageDestroy` 非 destroying 先 `notifyWindowCloseRequested`，随后 `manager.removeWindow(windowId, stageMainWindow, stage)`；`restoreApplication`/`attachAbilityWindow` 失败 catch 记录 `hilog.error`；不改事件契约。
- `WindowManager.ets`：`setWindowTopmostForWindow` API<14 `throw new Error("setWindowTopmost requires API 14+ (current N)")`，catch 记录后 rethrow；`clearWindowState` 注释说明主窗（id 0）关闭由 Ability 生命周期 `onWindowStageDestroy` → Rust `WindowDestroy` 通知，仅 `wid > 0 && hadKind` 发 `emitWindowClosed`。
- `WindowEventObserver.ets`：`detach()` 空 catch 改 `hilog.warn`；`onClosed` 的 `onSubWindowClosed` 调用包裹 try/catch + `hilog.warn`。
- `WindowPlugin.ets`：`destroy-window` id 0 文案指向 app-control terminate（仍抛错）；`set-draggable` API20 检查保持。
- `ResourcePlugin.ets`：`onInstall` 中 `invokeNativeSync` 返回拒绝（`accepted === false` 或布尔 false）时 `throw new Error("Resource manager ready notification was rejected")`。
- `AutostartPlugin.ets`：非 PC/2in1 抛错含 `PC/2in1`、API<21 抛错含 `API 21`（替代 `ack(false)`）；`queryAutostartStatus` 保持返回 false。
- `AccessibilityPlugin.ets`：`removeMotionHandler` 以 try/catch 包裹 `offAnimationReduceStateChange`，失败记录并 rethrow 且不置空 `motionHandler`；`removeScreenReaderHandler` 保持。
- `NotificationPlugin.ets`：
  - publish 在 `requestEnableNotification` 后复检 `await notificationManager.isNotificationEnabled()`，false 抛 `new Error("Notification permission was not granted")`；查询失败抛可读错误。
  - 新增 action `is-enabled`：校验 `typeof notificationManager.isNotificationEnabled === "function"`（缺失抛 `"isNotificationEnabled is not available on this device"`），调用并返回 `NotificationEnabledResponse { enabled }`，会话失活抛错。
  - 新增 action `request-enable`：校验 `typeof notificationManager.requestEnableNotification === "function"`（缺失抛 `"requestEnableNotification is not available on this device"`）与 `isNotificationEnabled` 存在；`await notificationManager.requestEnableNotification(context.abilityContext)` 后复检 `isNotificationEnabled()` 并返回 `{ enabled }`；拒绝/失败直接抛出，不吞错；不硬编码 API 版本号（因 API 9/12 重载签名差异，以函数存在性检查为准，注释说明）。
- `ClipboardPlugin.ets`：保持所有 action 显式 throw unsupported 并注释。
- `AppControlPlugin.ets`：`hide-ability`/`show-ability` 同步能力检查（`typeof ctx.hideAbility`/`typeof ctx.startAbility` 缺失抛错）；catch 升级 `hilog.error`；`terminate` 保留异步 `terminateSelf` + catch `hilog.error` + advisory 退出码日志；`restart` API12 检查保持。

### D10 desktop_context 与 app.rs 错误可观测

见 D4；额外：`try_set_zoom_level` 错误消息不变；`DesktopService` 文档更新 OHOS 平台限制；`handle_ohos_menu_event` 的 `dioxus-float-top` 保持（tao 侧可观测）；`persist_window_state`/`resume_from_state` OHOS 文档化；`disable_dma_buf` OHOS 文档化。

### D11 评估结论：`delete_cookie` 过期 cookie 覆盖模拟

- **结论**：不实现，保持 `WebView::delete_cookie` 显式 `Err(unsupported_webview_error(delete_cookie_unsupported_message()))`，注释/文档记录评估。
- **理由**：ArkWeb `CookieManager` 无单条删除 API；过期 cookie 覆盖依赖 `configCookieSync` 删除语义且未真机验证；删除需精确匹配 Domain/Path/Secure/HttpOnly 等属性，`wry::Cookie` 调用方未必完整提供，覆盖失败静默留下原 cookie 属假成功；HttpOnly 无法可靠覆盖；失败不可观测。显式 `Err` 更安全。
- **安全边界**：`cookies_for_url` 可读回 cookie 列表；`clear_all_browsing_data` 仍可用；注释记录替代方案与未来验证前提。

### D12 评估结论：`persist_window_state` / `resume_from_state`

- **结论**：OHOS 保持禁用（`feature_support(StatePersistence) = Unsupported("window state persistence is disabled on OHOS")`），不实现文件/preferences 持久化。
- **理由**：OHOS 窗口位置/尺寸/全屏由系统多窗口管理（分屏、悬浮、旋转、显示配置），应用侧强设初始 geometry 与系统恢复策略冲突；桌面 `persist_window_state` 依赖 monitor 名称与桌面坐标；现有实现仅 `debug_assertions && not(target_env="ohos")` 编译；`pref_path` 方案无跨版本/多窗口/权限模型验证。
- **安全边界**：`WindowState`/`RestoreAction` 仅运行期 minimized/maximized/fullscreen；`Show`/`Hide` 表达可见性；不读写磁盘；源断言固定 OHOS cfg 隔离与文案一致。

### D13 评估结论：notification 自动订阅（交接 p4）+ 显式授权 bridge 方法

- **结论**：OHOS 不支持静默自动订阅；p3 不修改 `packages/desktop/src/notification.rs`。为使 p4 能实现显式授权请求/状态查询，p3 在 `plugin-notification`（Rust client + ArkTS，均属 p3 文件）新增以下 bridge 方法作为 p3→p4 交接：
  - **ArkTS**（`NotificationPlugin.ets`）：
    - `ENABLED_RESPONSE_TYPE = "ohos.notification.EnabledResponse"`，`interface NotificationEnabledResponse { enabled: boolean }`。
    - action `"is-enabled"`：请求 `NotificationEmptyRequest`；`typeof notificationManager.isNotificationEnabled !== "function"` → 抛可读错误；`await notificationManager.isNotificationEnabled()`；返回 `{ enabled }`；会话失活抛错。
    - action `"request-enable"`：请求 `NotificationEmptyRequest`；检查 `requestEnableNotification`/`isNotificationEnabled` 函数存在性；`await notificationManager.requestEnableNotification(context.abilityContext)`（需 Ability 上下文，`requires: ["ability"]` 已有）；随后复检 `isNotificationEnabled()` 并返回 `{ enabled }`；`BusinessError`/拒绝直接抛出，不吞错（用户拒绝时 `enabled=false`，不是异常）。
  - **Rust**（`plugin-notification/src/lib.rs`）：
    - `#[napi(object)] pub struct NotificationEnabledResponse { pub enabled: bool }`，`impl_bridge_napi_type!(NotificationEnabledResponse, "ohos.notification.EnabledResponse")`。
    - `impl NotificationClient`：
      - `pub async fn is_enabled(&self) -> Result<bool>` → `call_async::<NotificationBridgePlugin, NotificationEmptyRequest, NotificationEnabledResponse>("is-enabled", NotificationEmptyRequest {}, BridgeCallOptions::default()).await?.enabled`
      - `pub async fn request_enable(&self) -> Result<bool>` → 同 action `"request-enable"`，`BridgeCallOptions::default().with_timeout_ms(120_000)`（等待用户弹窗），返回 `.enabled`；错误经 `?` 透传。
    - 两者走既有 `AsyncBridge`（worker 可调用 `call_async`），不引入 tokio、不 panic；`NotificationExt::notification()` 不变；`notification_contracts_are_named` 补 `NotificationEnabledResponse::TYPE_NAME` 断言。
  - **p3→p4 交接签名**：`NotificationClient::{is_enabled, request_enable} -> openharmony_ability::napi_ohos::Result<bool>`；p4 `notification.rs` 薄封装：授权状态查询调 `is_enabled()`；显式授权请求调 `request_enable()`；`false` 映射为显式授权未授予错误（不静默继续、不自动订阅）；`Err` 透传带上下文；p4 不得在 `show` 前静默自动请求。
- **安全边界**：无静默订阅；授权请求只在调用方显式调用 `request_enable()` 时弹出系统弹窗；未授权时 `show` 仍按既有路径请求（p4 可先 `is_enabled` 检查并显式报错）；API 版本以函数存在性检查而非硬编码版本号；错误不吞。
- **理由**：OHOS 通知授权由用户弹窗决定（可被拒绝或弹窗失败）；当前 ArkTS 在请求后未复检 `isNotificationEnabled()` 即继续 publish；p4 需要显式 API 而非自动订阅。

### D14 异步、无 tokio 与 panic 面纪律

- OHOS 无 tokio runtime；p3 不新增 tokio 使用（仅复用既有 `BridgeExecutor` 后台线程）；新增/改写异步用 `std::thread` + `block_on`/`futures-timer` 或既有 `spawn_or_queue_deferred`；`plugin-notification` 新方法走既有 `BridgeRuntime::call_async`（worker 线程）。
- 不新增 `unwrap`/`expect`/`panic!`；审计列出的 `expect`（`bridge_runtime`）、`unwrap`（`avoid_area_change_app.inner`）、空 catch/`let _ =` 按 D1/D5/D6/D7/D8/D9/D13 消除或降级。
- p3 不批量替换 wry/tao 既有 `Mutex::lock().unwrap()`（范围外，记录为后续 phase 已知项）；p3 新增/直接修改的锁使用 poison 恢复。
- 纯函数集中放 `tao/src/ohos_pure.rs`、`wry/src/ohos_pure.rs`、`plugin-webview/src/protocol.rs` 测试模块、`ability/src/app/geometry.rs`、`plugin-notification/src/lib.rs` 测试模块等 host 可测位置。

### D15 ArkTS 静态验证方法与 companion 同步清单

- **ArkTS 验证**（无 host 编译器）：
  1. 逐文件 diff 核对：类型注解完整、无 `any`、无未使用导入、错误路径 `throw new Error(...)` 或 `hilog.error/warn`、API 版本检查用 `deviceInfo.sdkApiVersion`（能力存在性检查用 `typeof`）、try/catch 不吞错。
  2. 参考 `native_ability/src/test/LocalUnit.test.ets` 为可测逻辑（Observer detach、AppControl 能力检查、Notification 复检、WindowManager topmost 抛错）补测试用例（若 ArkTS 构建脚本可用则验证阶段执行，否则记录建议）。
  3. 静态检索脚本（验证阶段）：`plugins/**/src/main/ets` 与 `native_ability/src/main/ets` 不再有 `WindowEventObserver.detach` 空 catch、`ack(false)`（Autostart）、`setWindowTopmostForWindow` API<14 no-op、旧主窗 destroy 文案、`requestEnableNotification` 后无 `isNotificationEnabled` 复检；含 `is-enabled`/`request-enable` action 与 `EnabledResponse` 类型名；`native_ability` 编译检查（`hvigor`/`ets` 若环境提供）。
  4. `deps-tauri3/openharmony-ability` Rust 侧仅做字符串契约（错误消息/常量/类型名）核对与 host UT。
- **companion 仓同步清单**（`ljy9812/dioxus-ohos-deps`，CI `OHOS_DEPS_REPO/REF/ARCHIVE_URL`；p5 同步/重生成 `patches/**`）：
  - `tao/src/ohos_pure.rs`、`tao/src/platform/ohos.rs`、`tao/src/window.rs`、`tao/src/platform_impl/ohos/{event_loop.rs,window.rs}`
  - `wry/src/ohos_pure.rs`、`wry/src/custom_protocol_workaround.rs`、`wry/src/ohos/mod.rs`、`wry/src/lib.rs`（仅文档）
  - `openharmony-ability/crates/ability/src/{app/mod.rs,app/geometry.rs,lifecycle.rs,event.rs}`
  - `openharmony-ability/crates/plugin-webview/src/protocol.rs`、`plugin-resource/src/lib.rs`、`plugin-autostart/src/lib.rs`、`plugin-clipboard/src/mime.rs`、`plugin-accessibility/src/lib.rs`、`plugin-notification/src/lib.rs`
  - `openharmony-ability/native_ability/src/main/ets/ability/NativeWindowAbility.ets`、`native_ability/src/main/ets/window/{WindowManager.ets,WindowEventObserver.ets}`、`native_ability/src/test/LocalUnit.test.ets`（如补测试）
  - `openharmony-ability/plugins/{app-control,window,resource,autostart,accessibility,notification,clipboard}/src/main/ets/*.ets`
  - 不触碰 `deps-tauri3/{muda,tray-icon}`（p1 负责）；不包含 `tao/src/platform_impl/ohos/mod.rs`（无改动）。

### D16 测试与验证策略

- 逐 crate host UT（tao/wry/openharmony-ability 各 crate、dioxus-desktop）；OHOS target `cargo check`；`cargo clippy --all-targets -- -D warnings`。
- 纯函数优先：空 URI、exit code、IME、背景色 ARGB、topmost/drag_resize plan、cookie URL、custom protocol 匹配、download temp_path、IPC URI、print gate、validate_zoom_level、HTTPS protocol URL、scheme 重复、dedupe_runtime_event、note_runtime_opened、fullscreen_target、window_ops 矩阵、notification 类型契约。
- 源断言测试（`include_str!` 取 `split("#[cfg(test)]").next()` 生产段）固定结构约束：`launch_ohos.rs` 契约、旧 `bridge_runtime` 已移除 + `try_bridge_runtime` 无 expect、wry 无 tokio、`WindowResize` 接线、`SubWindowClosed`/`SaveState` 分支、`avoid_area_change_app.inner.write().unwrap()` 移除、注释与实现一致、`ipc.rs` 文档更新、OHOS cfg 隔离、`deep_link.rs` 的 `capture_startup_event` 断言。
- 对抗性用例：空/空白/非法/多 URI、`ExitWithCode(0)/(7)/Wait/Poll`、IPv6 闭合/未闭合/端口、`https://tauri.com` 与 `https://tauri.localhost.evil.com`、query 含协议串 roundtrip、body 空/非空/读失败/超时、bounds 主窗/子窗/零值/哨兵、bridge 未就绪各 setter、hide/show 幂等与失败镜像不变、env 缺失、API 14/20/21/22 边界、`NewWant` 与 `Init` 深链去重、cookie URL 大小写/端口 0/65535/65536/非法字符、zoom `NaN`/`inf`/`0`/负值/边界、download 空/非 UTF-8 路径、notification 授权拒绝/能力缺失。
- 文件粒度：单文件 ≤1000 行、函数 ≤150 行；大文件（`event_loop.rs`/`window.rs`/`ohos/mod.rs`/`NotificationPlugin.ets`）保持局部小函数，不整体重排；不机械拆分。

### D17 文件范围、跨 phase 依赖与兼容性说明

- p3 修改范围：`deps-tauri3/{tao,wry,openharmony-ability}/**` 与 `packages/desktop/src/{app.rs,window_ops.rs,desktop_context.rs,deep_link.rs,deep_link_model.rs,ohos_boot.rs,ipc.rs}`。
- 明确不改：`launch_ohos.rs`（p2）、`webview.rs`/`notification.rs`/`config.rs`/`shortcut.rs`（p4）、`menubar.rs`/`trayicon.rs`/`hooks.rs`/`menu_model.rs`/`lib.rs`/`default_icon.rs`、Cargo.toml、examples、cli、patches、notes、muda/tray-icon、`tao/src/platform_impl/ohos/mod.rs`。
- **跨文件依赖（已协调完成）**：p4 `packages/desktop/src/webview.rs:606` 已改用 `window.try_bridge_runtime().map_err(...)?`，旧 `WindowExtOpenHarmony::bridge_runtime`（trait/impl/固有方法 + expect）已由 p3 协调收尾移除；剩余交接项：p4 `notification.rs` 薄封装（`NotificationClient::{is_enabled, request_enable} -> Result<bool>`，不得自动订阅/未授权显式错误）。决策与交接见 `## Open Questions`。
- **协调收尾（p2/p4 落盘后）**：`ipc.rs`/`app.rs` 的 OHOS tray 事件类型改为 `crate::trayicon::legacy::{TrayIconEvent, TrayMenuEvent, TrayClickAction, builtin_tray_click_action}`（p2 `trayicon::legacy`）；`ohos_boot.rs` 的 `menu_event_sender_init_error`/`statusbar_subscribe_error`/`menu_bar_spawn_error` 仅测试使用，改为 `#[cfg(test)]` 门控以消除 OHOS dead_code；`hooks.rs` 等 p2 文件无需改动。
- **兼容性 / 迁移说明**：
  - 旧 `bridge_runtime`（panic 版）已删除；统一使用 `try_bridge_runtime` 返回 `Result<BridgeRuntime>`。
  - `WindowOpError` 去 `Copy`（`Runtime` 含 `String`）；p3 调用方不受影响，p4 若有 `Copy` 依赖需改 `clone()`。
  - `newwant_uris("")` 由 `Some(vec![])` 改为 `None`（空 Opened 不再派发；want 参数仍可读）。
  - HTTPS 拦截未处理由无 body passthrough 改为 404。
  - 主窗 `hide`/`show`/`close` 由 error log/no-op 改为 app-control 显式 `Result`；`ExitWithCode(code)` 退出码传给 `terminate(code)`。
  - `run_return` 初始化错误返回 1（原 0）；`run` 记录 error。
  - `WindowManager.setWindowTopmostForWindow` API<14 由 no-op 改为抛错；`WindowPlugin` id 0 文案变更（仍抛错）。
  - `CreationPlan.background_color` 类型 `Option<String>` → `Option<u32>`（tao 内部 API）。
  - `plugin-notification` 新增 `NotificationClient::{is_enabled, request_enable}` 与 `ohos.notification.EnabledResponse` 类型（新增 API，无删除）。
  - 无外部公共 API 删除；无 tokio 引入；无新 panic。

## Risks / Trade-offs

1. **主窗 hide/show/close 改变 UIAbility 生命周期**：`hide_ability` 在 PC/2in1 可能不可用（ArkTS 同步检查 + 显式 Err）；`show_ability` 用 `startAbility` 可能触发 `onNewWant`/重新前台，需避免启动期 `set_visible(true)` 调用（镜像默认 `visible=true` + 幂等）。设备行为差异无法 host 验证 → 同步能力检查、显式错误与文档限制缓解。
2. **空 URI 不再发 `Event::Opened`**：可能影响依赖"空 Opened 作单实例信号"的消费者；deep-link 插件本就忽略空 urls，want 参数仍可取；在 spec 与注释记录行为变更。
3. **HTTPS 拦截未处理改 404**：原来 passthrough 到网络的请求将得到 404；符合拦截协议域语义；测试更新并在 spec 记录。
4. **`custom_protocol_workaround` 跨平台收紧**：Windows/Android 上 `https://<protocol>.<other>` 不再命中，属 bug 修复；测试覆盖 roundtrip。
5. **`bridge_runtime` 签名变化**：已协调完成 —— p3 先按 fallback 新增 `try_bridge_runtime`，p4 `webview.rs:606` 改用 `try_bridge_runtime` 后，p3 协调收尾已移除 deprecated 旧 `bridge_runtime` 与 expect；仅剩 p4 `notification.rs` 薄封装交接（见 Open Questions）。
6. **ArkTS 无法 host 编译**：依赖静态核对 + LocalUnit 建议 + 验证阶段检查；风险为运行时行为未验证（尤其 `hideAbility`/`terminateSelf`/`requestEnableNotification` 弹窗/`configCookie` 语义）。
7. **`request_enable` 等待用户弹窗**：超时设 120s 与 `show` 一致；用户拒绝返回 `enabled=false` 而非 Err，需 p4 映射为显式授权未授予错误；`requestEnableNotification` 在 API 9/12 存在签名重载差异 → 以 `typeof` 能力检查为准，不硬编码版本号。
8. **`WindowOpError` 去 `Copy`**：p4 若依赖 `Copy` 需调整；已 handoff。
9. **依赖本地 `deps-tauri3` 非 git 快照**：需 p5 同步 companion 仓并重生成 patches；文件清单见 D15。

## Open Questions

1. **`WindowExtOpenHarmony::bridge_runtime` 跨 phase 协调（已解决：旧方法已移除）**：
   - 文件/行号：`packages/desktop/src/webview.rs:606`（p4 拥有，已改用 `.try_bridge_runtime().map_err(...)?`）。
   - 过程：p3 先按 PM fallback 裁决保留 deprecated `bridge_runtime` 并新增 `try_bridge_runtime(&self) -> Result<BridgeRuntime>`；p4 落盘并切换调用后，旧方法无生产调用方。
   - 协调收尾：移除 `WindowExtOpenHarmony::bridge_runtime` trait 方法、impl 与公开 `tao::window::Window` 固有 `bridge_runtime` 方法及对应 `expect`；源断言改为「无旧 `bridge_runtime` / 无 `expect("BridgeRuntime` + `try_bridge_runtime` 返回 `Result`」。
   - 剩余交接项：p4 `notification.rs` 对 `NotificationClient::{is_enabled, request_enable} -> Result<bool>` 的薄封装；p4 不得自动订阅通知，未授权须显式错误。
   - 状态：**已解决（RESOLVED，旧方法已移除）**。

## Test Design

> 每条 `#### Scenario:` 对应一行；测试类型：`host UT`（纯函数/单元）、`源断言`（`include_str!` 生产段断言）、`静态检索`（ArkTS 文本检查，验证阶段）、`范围核对`。

### ohos-tao-runtime-fixes

| Scenario | 测试类型 | 用例 / 位置 | 期望值 |
|---|---|---|---|
| 空 URI 不派发 | host UT + 源断言 | `ohos_pure.rs::newwant_empty_uri_is_none`；`event_loop.rs` 源断言 | `""`/`"   "` → `None`；`handle_new_want` 含 warn 且不派发 `Opened` |
| 非法 URI 不派发 | host UT | `ohos_pure.rs::newwant_invalid_uri_is_none` | `"::bad"`、`"not a url"` → `None` |
| 合法 URI 规范化 | host UT | `ohos_pure.rs::newwant_normalizes_url` | `"https://a.example"` → `Some(vec!["https://a.example/"])` |
| 退出码映射 | host UT | `ohos_pure.rs::exit_code_from_control_flow_*` | `Exit`→`Some(0)`；`ExitWithCode(7)`→`Some(7)`；`Wait`/`Poll`→`None` |
| terminate 使用存储的退出码 | 源断言 + OHOS check | `event_loop.rs::event_loop_terminate_uses_stored_exit_code` | 含 `terminate(&env, ...exit_code...)`；无硬编码 `terminate(&env, 0)` |
| run 检查 run_return | 源断言 | `event_loop.rs::event_loop_run_checks_run_return` | 无 `let _ = self.run_return`；含非 0 error 日志；init 错误分支返回 1 |
| 方法存在且无 panic | 源断言 | `window.rs` / `platform_impl/ohos/window.rs` / `platform/ohos.rs` 源断言 | 公开 `Window` 固有方法与内部方法返回 `Result<(), String>`；`WindowExtOpenHarmony` 无默认实现；`set_visible`/`close` 委托 + `log::error!` |
| 主窗 hide 成功与幂等 | 源断言 + OHOS check | `window.rs::main_window_set_visible_uses_app_control` | 含 `hide_ability`；镜像 `false` 幂等早退 |
| 主窗 hide 无 Env 显式失败 | 源断言 | `window.rs` 源断言 | `ohos_main_thread_env()` 为 `None` → `Err("main-thread Env unavailable")`，镜像不变 |
| 启动期 show 为 no-op | 源断言 | `window.rs` 源断言 | `mirror.visible == true` 早退 `Ok(())`，不调 `show_ability` |
| 主窗 hide 后 show 往返 | 源断言 | `window.rs` 源断言 | show 分支含 `show_ability` 并置镜像 `true` |
| 子窗可见性不回归 | 源断言 | `window.rs` 源断言 | SubWindow 分支走既有 minimize/restore，不调 `hide_ability`/`show_ability` |
| 独立 UIAbility 窗口 hide/show 显式 Err | 源断言 | `window.rs` 源断言 | id > 0 UIAbility 返回 `Err` 含 `hide/show is not supported for non-main UIAbility windows`，不调 `hide_ability`/`show_ability` |
| 主窗 close 不调用 destroy_window(0) | 源断言 | `window.rs::main_window_request_close_uses_terminate` | 含 `terminate(&env, 0)`；主窗路径无 `destroy_window` |
| 非主窗 close 保持 window 插件路径 | 源断言 | `window.rs::sub_window_close_keeps_window_plugin` | id > 0 调用 `destroy_window(window_id)` |
| ArkTS 主窗 destroy 拒绝文案对齐 | 静态检索 | `WindowPlugin.ets` | id 0 抛错文案含 `app-control terminate` |
| 无 expect 源断言 | 源断言 | `tao/src/ohos_pure.rs::bridge_runtime_has_no_expect` | 旧 `bridge_runtime` 已移除（无 `fn bridge_runtime(`/`#[deprecated`）；`try_bridge_runtime` 返回 `Result` 且无 `expect("BridgeRuntime` |
| IME Hide 映射 | host UT | `ohos_pure.rs::ime_text_backspace_enter_and_visibility_map` | `ImeHide`→`LogOnly("ime-hide")`；`ImeShow`→`LogOnly("ime-show")` |
| 半透明背景色 | host UT | `ohos_pure.rs::creation_plan_preserves_alpha`；更新 `creation_plan_applies_geometry_and_background` | `(0x80,FF,0,0)`→`Some(0x80FF0000)`；transparent→`Some(0)`；None→`None`；既有 UT→`Some(0xFFFF0000)` |
| topmost API 边界 | host UT | `ohos_pure.rs::topmost_plan_*` | `(SubWindow,14,Some(1))`→`SkipSubWindow`；`(UiAbility,13,Some(0))`→`SkipLowApi`；`(UiAbility,14,Some(0))`→`Dispatch`；`None`→`SkipNoWindowId` |
| drag_resize API 边界 | host UT | `ohos_pure.rs::drag_resize_plan_*` | `19`→`SkipLowApi`；`20`→`Dispatch` |
| ArkTS topmost API<14 抛错 | 静态检索 | `WindowManager.ets` | API<14 分支含 `throw new Error` 与 `API 14`；无 warn+no-op |
| 两窗口 rect 独立 | host UT | `ability/src/app/geometry.rs` UT | window 0/1 各自查询等于各自写入值 |
| WindowResize 接线源断言 | 源断言 | `event_loop.rs::event_loop_window_resize_wired` | 含 `MainEvent::WindowResize` → `handle_window_resize` |
| SubWindowClosed 分支 | 源断言 | `event_loop.rs::event_loop_sub_window_closed_handled` | 含 `MainEvent::SubWindowClosed` → `handle_window_closed`；函数体含 `WindowEvent::Destroyed` |
| SaveState 分支 | 源断言 | `event_loop.rs::event_loop_save_state_handled` | 含 `MainEvent::SaveState` → `handle_save_state` |
| bridge 未就绪 setter 排队 | 源断言 | `window.rs::bridge_not_ready_setters_deferred` | 无 `let Some(client) = self.bridge_client(...) else { return; }`；含 `spawn_or_queue_deferred` |

### ohos-wry-webview-fixes

| Scenario | 测试类型 | 用例 / 位置 | 期望值 |
|---|---|---|---|
| 有 body 未处理返回 404 | host UT | `protocol.rs::https_intercept_unhandled_body_responds_404` | responder 收到 404，请求 handled=true |
| 无 body 未处理返回 404 | host UT | `protocol.rs::https_intercept_unhandled_no_body_responds_404` | responder 收到 404，handled=true（无 `return false`） |
| 无 passthrough 残留 | 源断言 | `protocol.rs` 源断言 | 未处理路径无 `return false`，均 `not_found_response()` |
| IPv6 字面量拒绝 | host UT | `protocol.rs::https_protocol_for_url_handles_userinfo_and_ipv6` 扩充 | `[::1]`/`[::1]:8443`/`[::1/x`/`user@[::1]:80` → `None` 不 panic |
| 合法 localhost 协议提取 | host UT | 既有 `https_protocol_for_url_*` | `https://tauri.localhost/index.html` → `Some("tauri")` |
| 幂等重复注册 | host UT | `protocol.rs::scheme_registration_needed_*` | 同 options 第二次 `Ok(false)`，注册表 1 项 |
| 冲突 options 报错 | host UT | 同上 | `Err` 含 `already registered with different options` |
| 初始化后注册报错 | host UT | 同上 | sealed/engine_initialized → `Err` |
| 大小写与端口规范化 | host UT | `ohos_pure.rs::cookie_target_url_*` | `("Example.COM","foo/")`→`Some("https://example.com/foo")`；`("example.com:8443","/bar")`→`Some("https://example.com:8443/bar")` |
| 非法 host 拒绝 | host UT | 同上 | `exa mple.com`/`exa;mple.com`/`exa/mple.com`/`exa?mple.com`/`exa#mple.com`/`exa@mple.com`/`exa\mple.com`/`""`/`example.com:0`/`example.com:65536`/`example.com:99999`/`example.com:abc` → `None` |
| IPv6 与尾斜杠 | host UT | 同上 | `("[::1]",None)`→`Some("https://[::1]/")`；`("example.com","a/b/")`→`Some("https://example.com/a/b")` |
| 非 localhost 前缀不命中 | host UT | `custom_protocol_workaround.rs` 测试 | `https://tauri.com/`、`https://tauri.localhost.evil.com/`、`https://user@tauri.localhost/` → `false` |
| 合法 localhost 命中与往返 | host UT | 同上 | 命中 `true`；apply→revert 等于原串；query 中同串未被二次替换 |
| download 空路径 | host UT | `ohos_pure.rs::download_temp_path_*` | `""`→`None`；`"/data/x"`→`Some("/data/x")` |
| IPC URI 回退 | host UT | `ohos_pure.rs::ipc_uri_or_fallback_*` | `""`/`"not a uri"`→`about:blank` + warn；合法→原 URI |
| print 时序 | host UT | `ohos_pure.rs::print_gate_*` | `false`→`ProceedWithWarn`；`true`→`Proceed` |
| zoom 边界 | host UT | `ohos_pure.rs::validate_zoom_level_*`（既有 `ut_clamp_zoom_target_passthrough_class_is_not_clamped` 不改） | `0`/`-1`/`NaN`/`inf`→`Err` 含 `positive finite`；`0.5`→`1.0`；`5.0`→`4.0`；`1.0`/`4.0` 不变 |
| 常量与日志源断言 | 源断言 | `wry/src/ohos/mod.rs` | 用 `OHOS_MAIN_WINDOW_ID`；cookies send 失败 `log::warn!`；devtools close debug 日志 |
| 无 tokio 与注释一致源断言 | 源断言 | `wry_ohos_no_tokio_source`、`wry_eval_comment_mentions_payload`、`wry_unsupported_attrs_used` | 生产段除既有 `BridgeExecutor` 段（D14 复用）外无 `tokio::`；含 `unsupported_attr_names`；eval 注释含 `eval_callback_payload` |
| 主窗 bounds 写入与缓存 | host UT + 源断言 | `ohos_pure.rs::bounds_seed_*` | 主窗 `with_bounds` 写 style 且 cache 含 rect |
| 无 bounds 不播种 | host UT | 同上 | `bounds=None` → cache 空 |
| delete_cookie 显式错误 | host UT + 源断言 | 既有 UT + `ohos_pure.rs` 源断言 | `Err` 文案不变；注释含评估结论关键词 |
| 文档化源断言 | 源断言 | `wry_drag_return_doc_source` | `lib.rs`/`ohos/mod.rs` 含 OHOS 忽略返回值与 `paths` 为空说明 |

### ohos-ability-lifecycle-fixes

| Scenario | 测试类型 | 用例 / 位置 | 期望值 |
|---|---|---|---|
| 无静默丢弃源断言 | 源断言 | `lifecycle.rs::lifecycle_no_let_underscore_dispatch` | 无 `let _ = dispatch_plugin_lifecycle`；含 `dispatch_plugin_lifecycle_logged` |
| AvoidArea 锁毒化恢复 | 源断言 | `lifecycle.rs::lifecycle_inner_lock_recovers` | 无 `inner.write().unwrap()`；含 `inner.write().unwrap_or_else` 与 `into_inner` |
| drawable 解析失败 | 源断言 | `lifecycle.rs` | drawable 解析失败含 `warn!`；`windowId` 用 `?` |
| NewWant 字段缺失不 panic | 源断言 | `lifecycle.rs` | uri 缺失 warn + 空串，不派发 `Event::NewWant`；参数解析失败 warn |
| restored state 失败回退 | 源断言 | `lifecycle.rs` | restored state 失败 warn + 空串；`float_registered` 失败 warn + false |
| 资源管理器失败受控降级 | 源断言 | `app/mod.rs` | `from_napi_value` 失败含 `warn!`；`resource_manager` 保持 `None` |
| 冷启动只存不发 | 源断言 | `lifecycle.rs` | `on_ability_create_with_want` 不含 `Event::NewWant` 且含 `store_initial_want_uri`；`on_ability_create` 不清空 |
| 独立窗口关闭链路 | 静态检索 + 源断言 | `NativeWindowAbility.ets`/`WindowManager.ets`/`WindowEventObserver.ets`；`session.rs` 源断言 | `removeWindow`→`clearWindowState`（wid>0）→`emitWindowClosed`→`onSubWindowClosed`→`SubWindowClosed` |
| 主窗关闭不重复发子窗事件 | 静态检索 + 源断言 | `WindowManager.ets` 注释；`lifecycle.rs` 源断言 | wid==0 不发 `emitWindowClosed`；主窗经 `WindowDestroy{0}` |
| Observer 空 catch 移除 | 静态检索 | `WindowEventObserver.ets` | `detach()` 无空 `catch {}`，均 `hilog.warn`；`onClosed` 在 try/catch 内 |
| hide-ability 能力检查 | 静态检索 | `AppControlPlugin.ets` | 含 `typeof ctx.hideAbility` 与 `typeof ctx.startAbility` 检查并抛错；catch 含 `hilog.error` |
| topmost API 版本抛错 | 静态检索 | `WindowManager.ets` | API<14 含 `throw new Error` 与 `API 14`；catch rethrow |
| WindowPlugin 主窗拒绝 | 静态检索 | `WindowPlugin.ets` | id 0 抛错文案含 `app-control terminate`；`set-draggable` API20 抛错保留 |
| 资源管理器通知被拒绝 | 静态检索 | `ResourcePlugin.ets` | `invokeNativeSync` 拒绝时 throw 含 `Resource manager ready notification was rejected` |
| Autostart 原因保留 | 静态检索 + host UT | `AutostartPlugin.ets`；`plugin-autostart` UT | 非 PC/2in1 抛错含 `PC/2in1`；API<21 含 `API 21`；Rust 错误保留原因 |
| Accessibility 取消失败不丢 handler | 静态检索 | `AccessibilityPlugin.ets` | `offAnimationReduceStateChange` 抛错时 rethrow 且不置空 `motionHandler` |
| Rust 取消恢复旧 slot | host UT | `plugin-accessibility` `unsubscribe_with` UT | 底层 Err 后旧 slot 恢复 |
| Notification 授权复检 | 静态检索 | `NotificationPlugin.ets` | `requestEnableNotification` 后调用 `isNotificationEnabled`；false 抛 `Notification permission was not granted` |
| is-enabled 与 request-enable bridge 契约 | host UT + 静态检索 | `plugin-notification/src/lib.rs::notification_contracts_are_named`；`NotificationPlugin.ets` | 含 `is_enabled`/`request_enable`、`ohos.notification.EnabledResponse`、`is-enabled`/`request-enable` action、`typeof ... === "function"` 检查，无 `catch {}` 吞错 |
| request-enable 未授予返回 false | 静态检索 | `NotificationPlugin.ets` + `plugin-notification/src/lib.rs` | 复检 false 返回 `{ enabled: false }`；`request_enable()` 返回 `Ok(false)`；`with_timeout_ms(120_000)` |
| p3→p4 交接签名 | 范围核对 | 交接说明与 tasks.md | 记录 `NotificationClient::{is_enabled, request_enable} -> Result<bool>` 与 "p4 不得自动订阅/未授权显式错误" |
| 表示读取失败仍收集其它表示 | host UT | `plugin-clipboard` mime UT | 返回成功表示集合且记录 warn |
| 静态检索检查 | 静态检索 | D15 脚本 | 无空 catch、`ack(false)`、旧文案、无复检；含新 action；无新增 `any` |

### ohos-desktop-window-routing

| Scenario | 测试类型 | 用例 / 位置 | 期望值 |
|---|---|---|---|
| 矩阵全 Supported | host UT | `window_ops.rs::ut_operation_support_matrix` | `UiAbility`/`SubWindow` × 7 `WindowOp` = 14 组合全 `Supported` |
| Runtime 错误 Display | host UT | `window_ops.rs::ut_window_op_error_runtime_display` | 含 `Hide`、`UiAbility`、`main-thread Env unavailable` |
| perform 路由源断言 | 源断言 | `window_ops.rs::ut_window_ops_close_support_consistency_source` | Show/Hide 调 `set_visible_checked`；主窗 Close 调 `request_close`；子窗调 `window.close()` |
| feature_support 不变 | host UT | `window_ops.rs::ut_feature_support_messages` | 三 feature 均 `Unsupported`，文案与既有 UT 一致 |
| 可见性语义文档 | 源断言 | `window_ops.rs::ut_window_state_visibility_semantics_source` | 文档含可见性由 `Show`/`Hide` 表达 |
| 主窗 hide 走 perform | 源断言 | `app.rs::app_main_window_hides_uses_perform` | 调 `perform(..., WindowOp::Hide)` + error 日志 |
| 主窗 close 不调 window.close | 源断言 | `app.rs::app_main_window_closes_sets_exit_with_code` | 设 `ExitWithCode(0)`，不调主窗 `window.close()` |
| 错误不再吞 | 源断言 | `app.rs::app_errors_not_swallowed_source` | 无 `_ = ...set_bounds`、`_ = proxy.send_event(...OhosHotKey)`；含 warn 日志 |
| OHOS 状态持久化隔离 | 源断言 | `app.rs::app_state_persistence_ohos_documented_source` | `persist_window_state` 非 OHOS cfg 隔离；文案不变；文档含评估结论 |
| 空 urls 不派发 | host UT | `deep_link_model.rs::ut_from_runtime_urls_empty_is_none` | `from_runtime_urls(&[], vec![])` → `None` |
| 非空取首个 URL | host UT | `deep_link_model.rs::ut_from_runtime_urls_uses_first_and_parameters` | `uri = Some(url1)`，`parameters` 透传 |
| 运行期与启动期相同去重 | host UT | `deep_link_model.rs::ut_dedupe_runtime_event_equal`；`deep_link.rs::note_runtime_opened_*` | `(None, false)`；pending 清空；返回 `false` |
| 运行期与启动期不同均派发 | host UT | `ut_dedupe_runtime_event_different`；`note_runtime_opened` | `(Some(pending), true)`；返回 `true`，运行期派发 |
| tick 处理 Event::Opened 源断言 | 源断言 | `app.rs::app_tick_handles_opened_source` | 含 `Event::Opened { urls }` → `handle_ohos_deep_link` |
| 文档更新与测试同步 | 源断言 | 更新 `ipc.rs::ut_deep_link_startup_only_docs_source` | 文档含 `startup` 与 `runtime`/`Opened`；`deep_link.rs` 含 `latest_uri` 兼容说明 |
| 无 monitor 进入全屏 | host UT | `desktop_context.rs::fullscreen_target_*` | `(true, None)` → `Some(Borderless(None))` |
| 有 monitor 与退出 | host UT | 同上 | `(true, Some(m))` → `Some(Borderless(Some(m)))`；`(false, Some(m))` → `None` |
| notification.rs 未修改 | 范围核对 | p3 变更文件列表 | 不含 `notification.rs`；handoff 含 `is_enabled`/`request_enable` 签名与"不得自动订阅/未授权显式错误" |

## Task Signals

tags: [ohos, async, c-ffi]
routed_skills: [rust-ohos, rust-async, rust-ffi]
note: `async` 仅涉及既有 OHOS bridge 异步边界（`spawn_or_queue_deferred`、worker send、deferred 重放、`NotificationClient::call_async`），p3 不引入 tokio 或新异步运行时。
