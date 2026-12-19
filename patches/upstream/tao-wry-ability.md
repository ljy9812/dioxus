# Upstreaming audit: `target_env = "ohos"` in the Tauri 3 stack

Scope: this document audits the read-only sibling snapshot `../deps-tauri3`
(tao `ff4bd4ea` / wry `22b3af7` / openharmony-ability `d723ff89`) for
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
