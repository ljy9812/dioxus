# Upstreaming audit: `target_env = "ohos"` in the Tauri 3 stack

Scope: this document audits the read-only sibling snapshot `../deps-tauri3`
(tao `f667d9d3` / wry `2abf093` / openharmony-ability `2a74f81d`) for
upstreaming the Dioxus OHOS delta. **Do not modify `../deps-tauri3` from this
repository**; all changes listed below are proposals for the upstream repos.

The OHOS target is Rust target `*-unknown-linux-ohos`: `target_os = "linux"`,
`target_env = "ohos"`. Every `target_os = "linux"` / `unix` condition therefore
matches OHOS as well and must either explicitly opt OHOS in or exclude it with
`not(target_env = "ohos")`. Prefer a positive `#[cfg(target_env = "ohos")]`
branch and exclude OHOS from desktop-linux/`unix` branches that cannot work on
OHOS.

## Standard `target_env = "ohos"` cfg audit

Audit command (run from the sibling tree root):

```powershell
Select-String -Path .\tao\src\**\*.rs, .\wry\src\**\*.rs -Pattern 'target_os = "linux"|unix'
```

Items already carrying an explicit OHOS condition (keep as-is during
upstreaming):

- `tao/src/platform_impl/mod.rs:8-19` — desktop Linux backend is gated with
  `not(target_env = "ohos")`; `:29-31` selects `ohos/mod.rs` on
  `target_env = "ohos"`.
- `tao/src/platform/linux.rs:5` — `all(target_os = "linux", not(target_env = "ohos"))`.
- `tao/src/platform/unix.rs:13` — desktop Unix extension excluded on OHOS.
- `tao/src/platform/run_return.rs:12` — desktop helper excluded on OHOS.
- `tao/src/event.rs:886,910` — desktop vs Android/iOS/OHOS event split.
- `tao/src/event_loop.rs:215-225,371,391,416` — OHOS-specific platform fields
  and branches.
- `tao/src/window.rs:1328,1404,1897` — OHOS excluded from desktop-only window
  operations.
- `wry/Cargo.toml:54` — Linux GTK/WebKit dependencies excluded with
  `not(target_env = "ohos")`; `:205-208` adds OHOS bridge crates.

Remaining audit points to harden when upstreaming (currently compile because
OHOS either uses a compatible signature or an explicit OHOS arm elsewhere):

| File | Current condition | Issue across OHOS | Proposed upstream change | Verify |
| --- | --- | --- | --- | --- |
| `tao/src/event_loop.rs:113-122` | `allow(clippy::unnecessary_mut_passed)` lists only desktop Linux/BSD/macOS-like targets | OHOS is `target_os = "linux"` here, so the lint allow does not cover OHOS builds; clippy can flag `&mut self.platform_specific` | Add `all(target_os = "linux", target_env = "ohos")` (or `target_env = "ohos"`) to the `allow` list | `cargo clippy --target aarch64-unknown-linux-ohos -p tao -- -D warnings` |
| `tao/src/window.rs:1367-1378` | `set_theme` cfg lists desktop Linux but not `target_env = "ohos"` (the `EventLoop` facade at `event_loop.rs:383-393` does include OHOS) | Window-level `set_theme` is a silent no-op on OHOS while the event-loop facade calls `set_theme` | Add `target_env = "ohos"` to the `Window::set_theme` cfg (and route to the OHOS impl) | `cargo check --target aarch64-unknown-linux-ohos -p tao` |
| `tao/src/window.rs:1317-1331` | `set_progress_bar` excludes OHOS via `not(target_env = "ohos")` | Intentional: OHOS has no taskbar progress | Keep exclusion; add the comment/documentation marker and a compile test | `cargo check --target aarch64-unknown-linux-ohos -p tao` |
| `tao/src/window.rs:1394-1407` | `set_visible_on_all_workspaces` excludes OHOS | Intentional: OHOS has no workspaces | Keep exclusion | `cargo check --target aarch64-unknown-linux-ohos -p tao` |
| `tao/src/window.rs:1328,1404` | `set_progress_bar` window-level cfg excludes OHOS | Already handled | Keep exclusion | `cargo check --target aarch64-unknown-linux-ohos -p tao` |
| `tao/src/platform_impl/linux/event_loop.rs:1225` | `#[cfg(target_os = "linux")]` with no `not(target_env = "ohos")` | Whole module is compiled out on OHOS on Linux, but the cfg is misleading for future refactors | Change to `#[cfg(all(target_os = "linux", not(target_env = "ohos")))]` | `cargo check --target aarch64-unknown-linux-ohos -p tao` |
| `wry/src/lib.rs:350-361` | `custom_protocol_workaround` includes `target_env = "ohos"`; `util` includes OHOS | Correctly enabled; verify `custom_protocol_workaround.rs` OHOS intercept path stays in sync with `ohos/mod.rs` | Keep; add OHOS to CI check target list | `cargo check --target aarch64-unknown-linux-ohos -p wry` |

## tao OHOS integration surface

- File: `tao/src/platform/ohos.rs` (`#![cfg(target_env = "ohos")]`).
  - Current: `EventLoopExtOpenHarmony::openharmony_app(&self) -> &OpenHarmonyApp`
    (`:37-50`) is a local Dioxus addition used by `dioxus-desktop` to register
    bridge plugins and install the rawfile asset reader before the event loop
    starts. Also provides `WindowExtOpenHarmony::{content_rect, config,
    window_id, window_kind, bridge_runtime, ...}` (`:53-90`), with
    `bridge_runtime()` feeding wry's `with_bridge_runtime`.
  - Upstream action: propose `EventLoopExtOpenHarmony::openharmony_app`
    (or an equivalent accessor for plugins/assets) as a documented public
    extension API; keep the local addition in the OHOS patch series until
    accepted. Do not drop the `dioxus-desktop` callers.
  - Verify: `cargo check --target aarch64-unknown-linux-ohos -p tao`,
    `cargo test -p dioxus-desktop --lib --features mobile`, and a device
    launch via `example-ohos-runner`.

- `rwh_04` / `rwh_05` branches in tao (`tao/src/event_loop.rs:423-440`,
  `tao/src/window.rs:1590-1607`, `tao/src/lib.rs:151-154`) are not implemented
  for the OHOS backend; see [`rwh-04-05.md`](rwh-04-05.md). Upstream action:
  make the OHOS backend compile only with `rwh_06` (or keep the desktop-only
  impls behind `not(target_env = "ohos")`).

## wry OHOS integration surface

- Files: `wry/src/ohos/mod.rs` (gated `target_env = "ohos"`),
  `wry/src/lib.rs` (`WebViewBuilderExtOhos` at `:2127-2219`),
  `wry/Cargo.toml:205-208`.
  - `with_window_id(i64)` (`lib.rs:2140,2195-2198`): sets the OS window id
    (`0` = component/main window, `> 0` = WindowManager sub-window) so ArkTS
    mounts the webview into that window's component tree. Current field
    `PlatformSpecificWebViewAttributes::window_id` (`:2110-2111`).
    Upstream action: propose as part of a documented OHOS WebView extension
    trait (or move window identity into builder attributes in a generic way);
    keep API stable for Dioxus/taui embedders.
  - `with_bridge_runtime(BridgeRuntime)` (`lib.rs:2178,2210-2213`): supplies
    the live ability bridge runtime used by `WebviewClient::from_plugin`
    (`ohos/mod.rs:1605-1618`); `build()` requires `set_ohos_app` and a
    registered webview plugin. Upstream action: document the required
    registration order (`set_ohos_app` → plugin registered on active session →
    `with_bridge_runtime` → `build()`), and return a clear error instead of
    an opaque failure when the plugin is absent.
  - ArkTS plugin registration: `set_ohos_app` (`ohos/mod.rs:190-216`) registers
    `WebviewSyncBridgePlugin` (`ohos.webview-sync`) and caches the app handle;
    the host Ability must list `WebviewSyncPlugin` in `bridgePlugins`.
    `WebviewBridgePlugin` is re-exported from
    `openharmony_ability_plugin_webview` (`ohos/mod.rs:22-25`). Upstream
    action: document `bridgePlugins` requirement in wry's OHOS README and
    keep `set_ohos_app` idempotent (first call wins, already implemented).
  - `webview-cookie`: cookie access goes through ArkWeb `CookieManager`
    (`ohos/mod.rs:1200-1202`, `2616-2631`) via
    `fetch_cookies_sync`/`set_cookie`; `delete_cookie` documents that ArkWeb
    has no single-cookie delete API (`lib.rs:2401-2413`) and returns an
    explicit error. Upstream action: keep this documented limitation and
    ensure a single-cookie delete failure is treated as an explicit error, not
    a silent success.
  - Verify: `cargo check --target aarch64-unknown-linux-ohos -p wry`,
    `cargo test -p wry --lib --target aarch64-unknown-linux-ohos` (device-gated
    tests stay gated), and `example-ohos-runner` webview smoke on device.

## openharmony-ability pin `d723ff89`

The sibling `openharmony-ability` is pinned at `d723ff89` (Rust crates
`1.0.0-beta.9…beta.12`, ArkTS packages `1.0.0-beta.11`, webview beta.12),
re-exported from the Tauri 3 `ohdev` branch after the `#164` / `#150` /
`#157` / `#160` changes. Differences relative to the Tauri 3 beta baseline
that must be carried upstream or tracked:

- **Notification dismiss idempotency** (`local Dioxus patch`):
  `plugins/notification/src/main/ets/NotificationPlugin.ets:380` treats
  `notificationManager.cancel` error `1600007` ("notification does not exist")
  as success, and `dismiss_all` maps to `cancelAll`. File:
  `openharmony-ability/plugins/notification/src/main/ets/NotificationPlugin.ets`
  (plus the corresponding `crates/plugin-notification` facade). Current:
  local patch on top of the pinned snapshot; without it Dioxus
  `notification.dismiss` fails on a never-posted/already-cancelled tag. Action:
  upstream the idempotent cancel semantics (return success for missing tag).
  Verify: host `cargo test -p dioxus-desktop --lib`, device notification
  dismiss smoke, and `cargo check --target aarch64-unknown-linux-ohos`.
- **ArkTS plugin version lock**: `ohpm-workspace.yaml` / `package.json` lock
  the ArkTS plugin packages to the versions paired with ability `d723ff89`
  (webview beta.12, others beta.11). Current: pinned together with the Rust
  crates in `deps-tauri3`. Action: upstream a single compatibility table
  (Rust crate version ↔ ArkTS plugin version) so embedders cannot mix mismatched
  versions; keep the lock in `../notes/ohos-setup.md` pins. Verify:
  `ohpm install` in the OHOS ability template and a device build.
- **Ability session scoping**: `WebviewBridgePlugin` lookup is per active
  bridge session (`wry/src/ohos/mod.rs:1597-1618`), and `BridgeRuntime` is
  obtained via `WindowExtOpenHarmony::bridge_runtime` (tao `ohos.rs:70-72`).
  Current: Dioxus descriptor passes the runtime through
  `with_bridge_runtime`. Action: document session lifetime in ability and keep
  the `OPENHARMONY_ABILITY_SRC` override behavior (`packages/cli/src/build/
  request.rs`) aligned with the pinned crate set. Verify: `cargo test -p
  dioxus-cli --bin dx ohos_` and device smoke.
- **Desktop Dioxus dependencies**: `../deps-tauri3` is a plain snapshot with no
  `.git`; action is to upstream the changes above into the respective repos
  (tao, wry, openharmony-ability) and re-pin `ff4bd4ea`/`22b3af7`/`d723ff89`
  (or newer) in `../notes/ohos-setup.md`.

## round3 修复 pin 记录（2026-12-21，`ohos-adaptation-fixes-r3-p3`）

本次修复仍以路径依赖方式使用 `D:\xuqiu\dioxus-ohos\deps-tauri3`
（tao / wry / openharmony-ability 三个快照目录，非 git 仓）；相对 pin 基线
（tao `ff4bd4ea` / wry `22b3af7` / ability `d723ff89`）的改动已由 companion 仓
`ljy9812/dioxus-ohos-deps` 同步，最新 commit `4e10b501f729c50c6c74e46da140a44b376ce567`
（父 `b09e796a04cf04b8f584f0abbaf38e89596eb108`，第二轮审查修复收敛 3 文件增量），此前
`b09e796a04cf04b8f584f0abbaf38e89596eb108`（父 `7d8426ae8913854e4f403c0918852ffd592b6fec`，
审查修复 3 文件增量）与 `7d8426ae8913854e4f403c0918852ffd592b6fec`
（父 `22534b5bc83cb32af015daca8a2bc51ad7bd456a`，审查修复 9 文件增量），首个 p3 同步 commit 为
`22534b5bc83cb32af015daca8a2bc51ad7bd456a`（父 `b010335210c275331be60c32387bb0064154a875`）；
总 delta 43 文件（41 修改 + 2 新增，排除 `Cargo.lock` 与本地 `.botgate-gate/`），清单与记录见
`../notes/ohos-setup.md`「P3 companion deps-tauri3 同步」。

关键修复摘要：

- **wry**：新增 `wry/src/ohos_pure.rs` 宿主可测纯 helper（创建属性计划、不支持的
  `WebViewAttributes` 6 字段清单、NewWindowFeatures 几何、拖拽 enter 空路径、
  初始化脚本合并、打印临时文件名、devtools 关闭状态、cookie 目标 URL、lossy
  响应头、HTTPS 拦截 body/长度头、JS 求值错误载荷、bridge 初始化错误）；`ohos`
  模块接入 `WebViewBuilderExtOhos` 加法扩展（`with_parent_handle` /
  `with_dom_storage_access` / `with_underlay` / `with_native_keyboard`）、显式
  消费 `focused`、`close_devtools` 仅成功后清状态、cookie 读取包含 HttpOnly、
  `BridgeExecutor::new* -> Result` + `inert()`、`dispose_child` 告警、HTTPS
  拦截请求体转发；设备 UT 覆盖 devtools/bridge/dispose 路径。
- **tao**：新增 `tao/src/ohos_pure.rs` 纯 helper（创建计划、标题缓存恢复、延迟
  setter 决策、子窗口可见性回滚、`Resized` 去重派发、按键 Action、IME 合成键
  映射、反向 scancode 表、attention 类型、EventLoop 初始化错误、NewWant URI、
  monitor 回退）；窗口创建 seed 几何/背景/焦点/主题，标题缓存与锁中毒恢复，
  子窗口隐藏失败回滚镜像，`WindowResize` 按 `Source` 分支派发 `Resized` 并去重，
  IME 删除/光标移动合成按键与预览日志，`EventLoop::new` 缺失 app/bridge 失败
  记录 `init_error` 不 panic、`run` 去 `Box::leak` 转调 `run_return`、`run_return`
  遇 `init_error` 返回 0，`NewWant` 解析失败不派发空 `Opened`，`Pause` 派发
  `Suspended`，`SaveState` 仅 debug，`request_user_attention` 传类型字符串，
  monitor 名称/缩放/尺寸回退；OHOS 实现以 `compile_error!` 编译期拒绝
  `rwh_04`/`rwh_05`（见 `rwh-04-05.md`）。
- **openharmony-ability**：`Event::WindowResize` 增加 `ResizeSource`（`Window` /
  `Surface`）与 `resolve_resize_window_id`、`set_inner_rect_size` 保留 drawable
  偏移；`WebviewHttpsInterceptRequest.body` 与异步 `http_body_stream` 读取；
  `WebviewNewWindowRequest` 可选几何字段；`WebviewDebuggingAccessRequest` 契约与
  ArkTS `req.enabled`；`WindowUserAttentionRequest` 契约与 `normalize_attention_kind`
  （`information`/`critical`/`cancel`）、API<14 置顶不支持、API<21 autostart
  不支持；协议注册覆盖/回滚与 `https_protocol_for_url` 解析加固、响应头非 UTF-8
  跳过、`js_proxy`/`client` 失败回滚；剪贴板 HTML 条目与图片解码错误分类；
  accessibility 退订失败恢复；resource 锁中毒返回错误；软键盘失败记录最近错误；
  ArkTS `WindowManager.notifyWindowRectLayout` 与 `WebviewBuilder.handleWebviewAreaChange`
  触发合成 rect 刷新；`WindowPlugin`/`WindowPlatformActions` 接入 attention 类型
  与通知取消；各 crate 新增宿主 UT，wry/tao 新增 OHOS-target 设备 UT。

验证命令（串行执行，运行前确认无并发 cargo 进程；OHOS target 命令前
`. D:\xuqiu\dioxus-ohos\scripts\env.ps1`）：

```powershell
# 宿主测试（deps-tauri3 各 crate）
cargo test -p wry --lib
cargo test -p tao --lib
cargo test -p openharmony-ability --lib
cargo test -p openharmony-ability-plugin-webview --lib
cargo test -p openharmony-ability-plugin-window --lib
cargo test -p openharmony-ability-plugin-clipboard --lib
cargo test -p openharmony-ability-plugin-accessibility --lib
cargo test -p openharmony-ability-plugin-resource --lib
cargo test -p openharmony-ability-plugin-autostart --lib
# clippy 与 OHOS-target 编译检查
cargo clippy --all-targets -- -D warnings
cargo check --lib --target aarch64-unknown-linux-ohos
cargo check --lib --tests --target aarch64-unknown-linux-ohos
# rwh_04/05 预期编译失败并含 compile_error 消息
cargo check -p tao --features rwh_04 --target aarch64-unknown-linux-ohos
# 主仓 host 检查（含 OHOS target）
D:\xuqiu\dioxus-ohos\scripts\host-check.ps1
```

预期：宿主测试全部通过；clippy `-D warnings` 无告警；OHOS-target `cargo check`
通过；`rwh_04` 构建失败且 stderr 含
`rwh_04/rwh_05 are not supported on OpenHarmony; enable rwh_06 (default) instead`。
真机/ArkTS 行为项见 `../notes/manual-tests-ohos.md` 第十八章（均标注「待真机验证」）。

本轮实测（2026-12-21，含审查修复后复跑）：宿主单测 wry 39 / tao 27 / openharmony-ability 144 /
plugin-webview 68 / plugin-window 26 / plugin-clipboard 19 /
plugin-accessibility 15 / plugin-resource 4 / plugin-autostart 6 全绿（共 348）；
各 crate clippy `-D warnings` 清洁；OHOS-target `cargo check --lib --tests`（tao）与
`cargo check --lib`（其余）通过；`host-check.ps1`
`PASS: host check matrix`；`bot-gate` clippy/test 全通过，metric 仅报既有基线债务
（无本 phase 新增规则，按既有基线豁免记录）；增量覆盖率宿主可插桩 429/601
（71.4%），扣除 169 行平台/桥接不可达后 429/432（99.3%）。

## r4 p3（`ohos-adaptation-fixes-r4-p3`）pin 与修复记录

本轮以路径依赖方式使用 `../deps-tauri3`（tao / wry / openharmony-ability 三个快照目录，
非 git 仓），已在同步上游 ohdev 之后以新 pin 为基线：

- tao `f667d9d3` / wry `2abf093` / openharmony-ability `2a74f81d`（含 round3 本地补丁）。
- 相对基线快照 `target/deps-tauri3-baseline-r4` 的 p3 改动共 8 个源码文件
  （tao 5：`src/ohos_pure.rs`、`src/platform_impl/ohos/{mod.rs,window.rs,event_loop.rs}`、
  `src/window.rs`；wry 3：`src/lib.rs`、`src/ohos/mod.rs`、`src/ohos_pure.rs`），已通过
  GitHub API 推送到 companion 仓 `ljy9812/dioxus-ohos-deps` main：初始同步 commit
  `5790802a2aa4420a0fd5c54e5c08b1833457c4ea`（父 `4e10b501f729c50c6c74e46da140a44b376ce567`，
  7 文件），`cargo fmt` 后格式化增量 commit
  `11ea0debc3c55fd8106ab725e49f214380a8c0a7`（父 `5790802a2aa4420a0fd5c54e5c08b1833457c4ea`，
  3 文件：`tao/src/ohos_pure.rs`、`tao/src/platform_impl/ohos/{window.rs,event_loop.rs}`，
  仅格式化），审查修复 commit
  `13cda3c07636d189f83af436f7ddfd99b2741edd`（父 `11ea0debc3c55fd8106ab725e49f214380a8c0a7`，
  2 文件：`tao/src/platform_impl/ohos/window.rs`、`tao/src/window.rs`），均不改写历史、
  不 force push；排除 `Cargo.lock`、`target/`、`.botgate-gate/`，未推送任何构建产物或签名材料。
- r4 同步引入的 ArkTS 编译错误修复增量 commit：
  `0d57bdab65cc129eaceb3a477e388d7b158cfc95`（父
  `13cda3c07636d189f83af436f7ddfd99b2741edd`，2 文件）：
  `openharmony-ability/plugins/webview/src/main/ets/WebviewContracts.ets`（`ControllerPayload`
  增加 `enabled?: boolean | null`，修复 `set-web-debugging-access` 读取 `req.enabled` 的编译错误）
  与 `openharmony-ability/plugins/window/src/main/ets/WindowPlatformActions.ets`
  （`request-user-attention` 通知改用 `notificationSlotType` 并显式标注
  `notificationManager.SlotType`，修复 `SlotType` 枚举不匹配的编译错误）。修复后
  `dx build --platform ohos --package example-ohos-runner --features autotest` exit 0，
  hvigor ArkTS 编译通过并产出签名 HAP；真机执行项仍待真机验证（见
  `../notes/manual-tests-ohos.md` §19.8）。

关键修复摘要（#16/#17/#18/#25）：

- **#16（tao `drag_window`）**：`platform_impl/ohos/window.rs::drag_window` 记录说明性
  `debug!` 后返回 `ohos_pure::drag_window_result()`（`ExternalError::NotSupported`，
  Display 为 `the requested operation is not supported by Tao`）；`tao/src/window.rs`
  文档标注 OpenHarmony 始终返回 `NotSupported`（`startMoving` 只能从 ArkTS 触摸回调调用）。
- **#18（tao `set_window_icon` / `with_window_icon`）**：`PlatformIcon` 改为 `RgbaIcon`；
  `ohos_pure::window_icon_plan` 判定 API 22+、PC/2in1、UIAbility 窗口、正方形 RGBA 且
  ≤1024，满足时经 `spawn_or_queue_deferred("set_window_icon", ...)` 调用
  `client.set_window_icon(WindowIconRequest { window_id, rgba, size })`（ArkTS
  `setMissionWindowIcon`）；`None` 以 `size: 0` 恢复打包 Ability 图标；SubWindow、旧 API、
  非桌面形态、非正方形/超限/缺 window_id 跳过并 warn；`seed_creation_attrs` 对创建期
  `window_icon` 统一走同一路径（首窗、spawned UIAbility 与 SubWindow 均经 plan 判定）。
- **#25（tao `set_always_on_top`）**：`ohos_pure::always_on_top_plan` 区分
  UIAbility（记录意图位并派发 `setWindowTopmost`，API 14+、需
  `ohos.permission.WINDOW_TOPMOST`，仅 freeform 生效）与 SubWindow（记 `error!` 并跳过，
  不写意图位、不派发）；`tao/src/window.rs` 文档同步。
- **#17（wry `delete_cookie` / `focus_parent`）**：新增 `ohos_pure` 稳定消息
  `delete_cookie_unsupported_message` / `focus_parent_unsupported_message`；
  `wry/src/ohos/mod.rs` 经共享 `unsupported_webview_error` 记录 `warn!` 后返回
  `Err(Error::OpenHarmonyWebviewError(msg.to_owned()))`（`focus_parent` 不再派发
  `Focus`）；`wry/src/lib.rs` 文档改为返回 `OpenHarmonyWebviewError`，删除 no-op 表述
  （`delete_cookie` 仍说明不做 bulk clear 回退）。
- **#54（已由上游解决，仅记录）**：新 pin 的 wry 已在
  `WebViewBuilderExtOhos::drag_drop_overlay` / `WebViewAttributes::drag_drop_overlay`
  透传（`wry/src/lib.rs`、`wry/src/ohos/mod.rs`），ArkTS
  `openharmony-ability/plugins/webview/src/main/ets/WebviewBuilder.ets` 实现 overlay 与
  拖拽事件桥接；本轮不再修改。

验证命令（串行执行；OHOS target 命令前
`. ../scripts/env.ps1`，并设
`$env:DIOXUS_OHOS_ABILITY_SRC` 指向 `deps-tauri3/openharmony-ability`；deps host 测试前
注入 `$env:LIB` 指向 `p3-host-stubs/target/host-stub-libs`，按 crate 分别执行）：

```powershell
# deps host 单测与 clippy（在各自 crate 目录）
cargo test -p tao --lib
cargo test -p wry --lib
cargo clippy -p tao --all-targets -- -D warnings
cargo clippy -p wry --all-targets -- -D warnings
# OHOS target 编译检查（从主仓目录带 manifest-path 以复用本地 .cargo 配置）
cargo check --manifest-path ../deps-tauri3/tao/Cargo.toml -p tao --lib --tests --target aarch64-unknown-linux-ohos
cargo check --manifest-path ../deps-tauri3/wry/Cargo.toml -p wry --lib --tests --target aarch64-unknown-linux-ohos
# 主仓 host 检查与 runner 测试
../scripts/host-check.ps1
cargo test -p example-ohos-runner --lib
```

本轮实测（2026-12-22）：宿主单测 tao 36 passed / wry 41 passed（0 failed）；tao 与 wry
clippy `-D warnings` 清洁；OHOS-target `cargo check --lib --tests`（tao 与 wry）通过；
`host-check.ps1` 输出 `PASS: host check matrix`；`example-ohos-runner --lib` 30 passed；
设备 UT（HAD-W32 / API 26 / 2in1）：tao `p3_device_tests` 5 passed（含
`ut_seed_creation_window_icon_skips_sub_window`、
`ut_seed_creation_window_icon_handles_spawned_uiability`），wry 2 passed；
增量覆盖率（基线 `target/deps-tauri3-baseline-r4`，排除 `#[cfg(test)]` 模块与测试文件）
宿主可插桩新增/修改生产行 60/60 = 100.0%（tao `ohos_pure.rs` 54/54，wry `ohos_pure.rs`
6/6）；平台不可达行列明：`tao/src/platform_impl/ohos/mod.rs` 1 行、
`tao/src/platform_impl/ohos/window.rs` 105 行、`tao/src/platform_impl/ohos/event_loop.rs` 4 行、
`wry/src/ohos/mod.rs` 20 行，另
`tao/src/window.rs` 18 行与 `wry/src/lib.rs` 8 行为文档注释（0 插桩行）。真机/ArkTS 项
见 `../notes/manual-tests-ohos.md` 第十九章（均标注「待真机验证」）。

## r6 p3/p4 companion 记录

r6 p3（`ohos-adaptation-fixes-r6-p3`）继续修改 `deps-tauri3/{tao,wry,openharmony-ability}`
的 OHOS 运行时行为（主窗 hide/show/close、运行期深链接、通知授权复检、窗口/协议修复），
文件清单见 `../UPSTREAM_MATRIX.md` 的「r6 phase summary」与 p3 design D15；companion 仓
commit 已同步为 `e9f5969d4f6e0fefe2e6fcb5fcd8f0651fe54540`（PM 执行 clone/copy/commit/push，同步 `deps-tauri3/{tao,wry,openharmony-ability,muda,tray-icon}` 全量源码）。
r6 p4（`ohos-adaptation-fixes-r6-p4`）不修改 `deps-tauri3`。`rwh_04`/`rwh_05` 限制与
`rwh_06` 支持不变，见 [`rwh-04-05.md`](rwh-04-05.md)。
