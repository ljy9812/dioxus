# Upstream Version Matrix

| Upstream version | Status | Series directory | Notes |
| --- | --- | --- | --- |
| v0.7.11 | supported | `patches/v0.7.11/` | Current baseline. Upstream tag `v0.7.11` resolves to `0527dab1d1a1da1a34a8eee08499d05ba737cd3b`; series is generated from `v0.7.11..<sourceCommit>` restricted to `includedPaths`. |
| v0.7.10 | unsupported | — | No corresponding verification baseline; no series directory is created. |
| v0.8.x (including v0.8.0) | unsupported (replay required) | — | Must replay `patches/v0.7.11/` onto the new upstream tag, revalidate host + OHOS builds, then regenerate a new series per `patches/README.md`. |

## Version relationship

The Dioxus workspace version in the root `Cargo.toml` is `0.7.10` while the
`dioxus-cli` (`dx`) crate is `0.7.11`. The patch baseline is the upstream tag
`v0.7.11` (`0527dab1d1a1da1a34a8eee08499d05ba737cd3b`); the series is recorded
against that tag in `patches/manifest.json` and replayed there by
`scripts/ohos/validate-patches.ps1`. The workspace/CLI version difference is
historical and does not change the upstream tag used for replay.

`unsupportedFeatures` is fixed to `["rwh_04", "rwh_05"]`; see
`upstream/rwh-04-05.md`. `rwh_06` (default) is supported on OHOS.

## Dependency contract (r6 Route A)

| Component | Version | Companion path | Files | Content pin (sha256) |
| --- | --- | --- | --- | --- |
| muda (OHOS fork) | `0.19.1` | `muda/` | 65 | `235744ebd8c67cc59980adc9b56259ca9772f3d92d95335911d12de5bc1d9f6f` |
| tray-icon (OHOS fork) | `0.24.0` | `tray-icon/` | 37 | `b8a6f9757c81651d84caff71a3769190b312b8a46baa053006f60d8a8e73b0c1` |
| muda + tray-icon | — | `muda/` + `tray-icon/` | 102 | `4f5efeeaead975a60d000f998e8e2bbc795d7713441e8bcd197fd8fc29165081` |

Source of the pin table: `openspec/changes/ohos-adaptation-fixes-r6-p1/design.md`
(D1 Pin table; hashes exclude `target/`, `.botgate-gate/`, `Cargo.lock`, `*.swp`).

The companion repository `ljy9812/dioxus-ohos-deps` mirrors the `deps-tauri3`
layout with top-level `muda/`, `tray-icon/`, `tao/`, `wry/` and
`openharmony-ability/`. On the Dioxus side `packages/desktop/Cargo.toml` uses
the renamed OHOS path dependencies `muda_ohos` and `tray_icon_ohos`
(`default-features = false`), and the root `Cargo.toml` has no
`[patch.crates-io]` (see `openspec/changes/ohos-adaptation-fixes-r6-p2/design.md`
D15). Companion commit: `e9f5969d4f6e0fefe2e6fcb5fcd8f0651fe54540`
(PM synced `muda/`, `tray-icon/`, `tao/`, `wry/` and `openharmony-ability/`
from `deps-tauri3` on 2026-12-24; suitable for `OHOS_DEPS_REF`).

## r6 phase summary (p1–p4)

- **p1 (`ohos-adaptation-fixes-r6-p1`)**: rewrote the `muda` 0.19.1 /
  `tray-icon` 0.24.0 OHOS backends from the legacy JSON/free-function API to the
  local structured `plugin-menu`/`plugin-statusbar` API, added host-testable
  `ohos_pure` conversion layers, and mirrored `muda/` + `tray-icon/` into the
  companion layout.
- **p2 (`ohos-adaptation-fixes-r6-p2`)**: wired `dioxus-desktop` to Route A
  (`muda_ohos`/`tray_icon_ohos` renamed path deps, `default-features = false`,
  shared menu/tray hooks and examples, no root `[patch.crates-io]`).
- **p3 (`ohos-adaptation-fixes-r6-p3`)**: hardened tao/wry/openharmony-ability
  OHOS runtime behavior (app-control main window hide/show/close, runtime deep
  links, notification `is_enabled`/`request_enable`, topmost/window ops,
  protocol/plugin fixes); companion file list is the p3 design D15 list:
  - `tao/src/ohos_pure.rs`, `tao/src/platform/ohos.rs`, `tao/src/window.rs`,
    `tao/src/platform_impl/ohos/{event_loop.rs,window.rs}`
  - `wry/src/ohos_pure.rs`, `wry/src/custom_protocol_workaround.rs`,
    `wry/src/ohos/mod.rs`, `wry/src/lib.rs` (docs only)
  - `openharmony-ability/crates/ability/src/{app/mod.rs,app/geometry.rs,lifecycle.rs,event.rs}`,
    `crates/plugin-webview/src/protocol.rs`, `crates/plugin-resource/src/lib.rs`,
    `crates/plugin-autostart/src/lib.rs`, `crates/plugin-clipboard/src/mime.rs`,
    `crates/plugin-accessibility/src/lib.rs`, `crates/plugin-notification/src/lib.rs`
  - `openharmony-ability/native_ability/src/main/ets/ability/NativeWindowAbility.ets`,
    `native_ability/src/main/ets/window/{WindowManager.ets,WindowEventObserver.ets}`,
    `native_ability/src/test/LocalUnit.test.ets`,
    `plugins/{app-control,window,resource,autostart,accessibility,notification,clipboard}/src/main/ets/*.ets`
  - does not touch `muda/`/`tray-icon/` or `tao/src/platform_impl/ohos/mod.rs`.
- **p4 (`ohos-adaptation-fixes-r6-p4`)**: desktop runtime/API hardening
  (panic-free edits/launch paths, MIME/dialog coverage, config/shortcut/
  notification/autostart docs and gates), asset-resolver/devtools/native fixes,
  and runner/example mounts and documentation.

## Companion sync checklist (PM executes clone/copy/commit/push)

1. Clone `ljy9812/dioxus-ohos-deps` into the `deps-tauri3` layout (or use the
   PM's existing working copy).
2. Copy the p1 Pin table `deps-tauri3/muda` and `deps-tauri3/tray-icon`
   (102 files; verify the content sha256 values above).
3. Copy the p3 D15 `tao/`, `wry/`, `openharmony-ability/` file list above; do
   not touch `deps-tauri3/{muda,tray-icon}` and do not add
   `tao/src/platform_impl/ohos/mod.rs`.
4. Commit and push the companion repository (**PM only**); then backfill the
   companion commit SHA into the p1 Pin table and this file ("同步后回填").

Companion sync status in this repository: **已同步** — companion commit
`e9f5969d4f6e0fefe2e6fcb5fcd8f0651fe54540` (full source mirror of
`deps-tauri3/{tao,wry,openharmony-ability,muda,tray-icon}`, excluding build
artifacts; includes the `plugin-menu`/`plugin-statusbar` Rust+ArkTS updates
required by the Route A forks).
