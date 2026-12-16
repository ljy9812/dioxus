# Tasks — ohos-capability-completion-p6

## 1. `window_ops` 纯逻辑与宿主机 UT

- [x] 1.1 Write host unit tests for state truth table, restore actions, support matrix, title support, feature support, background color, error Display, and child-window config mapping/validation (including boundary values: NaN, ±∞, 0, negative scale; `(true, None)` background) — anchor: packages/desktop/src/window_ops.rs::window_kind_labels_are_stable,::window_op_error_display_is_stable,::state_from_flags_covers_all_combinations,::restore_action_maps_every_state,::operation_support_matrix_is_exact,::title_support_requires_decorations,::feature_support_marks_noop_apis_unsupported,::child_window_config_maps_logical_size_at_scale,::child_window_config_keeps_physical_size,::child_window_config_defaults_match_tao,::child_window_config_uses_label_then_title,::child_window_config_rejects_empty_name,::child_window_config_rejects_non_positive_dimensions,::child_window_config_rejects_invalid_scale,::child_window_config_maps_background_color_and_transparency,::child_window_config_preserves_flags
- [x] 1.2 Implement `WindowKind`, `WindowState`, `RestoreAction`, `WindowOp`, `WindowOpSupport`, `WindowOpError` (with fixed `Display`/`Error`), `WindowFeature`, `FeatureSupport` and the pure conversion/support/title/feature/background functions — anchor: packages/desktop/src/window_ops.rs::WindowKind::as_str,::state_from_flags,::restore_action,::operation_support,::title_support,::feature_support,::background_color_argb
- [x] 1.3 Implement `SubWindowConfig` and `map_child_window_config` with the fixed validation order and error messages (`pub(crate)`) — anchor: packages/desktop/src/window_ops.rs::map_child_window_config
- [x] 1.4 Declare `pub mod window_ops;` and explicit re-exports with docs in lib.rs — anchor: packages/desktop/src/lib.rs

## 2. OHOS 窗口操作运行时映射

- [x] 2.1 Write the OHOS-only runner test bodies and registrations first (`window.minimize_restore`, `window.visible`, `window.title` OHOS assertions, with non-OHOS Skip stubs) — anchor: examples/ohos/example-ohos-runner/src/tests/window.rs, examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 2.2 Implement OHOS `kind_of`/`state_of`/`perform`/`set_title`/`to_ohos_window_kind` over tao `WindowExtOpenHarmony` and existing window setters, including main-window close error and unsupported-op rejection — anchor: packages/desktop/src/window_ops.rs::kind_of,::state_of,::perform,::set_title,::to_ohos_window_kind
- [x] 2.3 Verify all OHOS-only code is behind `#[cfg(target_env = "ohos")]` and non-OHOS paths are untouched — anchor: packages/desktop/src/window_ops.rs

## 3. OHOS 窗口配置、`new_window` 路径与 API 文档

- [x] 3.1 Extend the runner assertions (written before implementation) for Config label/kind getters, blank-label `Err(Canceled)`, `visible=false` retention, main-window close error, undecorated title error, and add source/compile-check assertions for persist/always_on_top gating and doc substrings — anchor: examples/ohos/example-ohos-runner/src/tests/window.rs
- [x] 3.2 Add `pub(crate)` OHOS label/kind fields, builder methods (`with_ohos_window_label`/`with_ohos_window_kind`), getters, OHOS debug `always_on_top` gating, and `WindowCloseBehaviour` OHOS docs to `Config` — anchor: packages/desktop/src/config.rs::Config::new,::with_ohos_window_label,::with_ohos_window_kind,::ohos_window_label,::ohos_window_kind
- [x] 3.3 Add fallible `WebviewInstance::try_new(cfg, dom, shared, is_root)` with OHOS non-root config normalization (D3/D5), label/kind/size/position/visibility, `PendingWebview::try_create_window` that drops the sender on failure, and keep root panic semantics — anchor: packages/desktop/src/webview.rs::WebviewInstance::new,::WebviewInstance::try_new,::PendingWebview::try_create_window
- [x] 3.4 Track per-window `visibility_after_init` and hide non-root SubWindow after build when `visible=false`, so it stays hidden after WebView initialize — anchor: packages/desktop/src/webview.rs::WebviewInstance::try_new
- [x] 3.5 Wire OHOS `handle_new_window` to the fallible path, branch `handle_close_requested` (subwindow hide/close, main window warn/exit), use per-window visibility in `handle_initialize_msg`, and set root `visibility_after_init` in `handle_start_cause_init` — anchor: packages/desktop/src/app.rs::handle_new_window,::handle_close_requested,::handle_initialize_msg,::handle_start_cause_init
- [x] 3.6 Disable OHOS window-state persistence writes (`handle_loop_destroyed`/`persist_window_state` and call site gated off OHOS) — anchor: packages/desktop/src/app.rs::handle_loop_destroyed,::persist_window_state
- [x] 3.7 Document OHOS semantics on `DesktopService::new_window`/`close`/`close_window` — anchor: packages/desktop/src/desktop_context.rs::DesktopService::new_window,::DesktopService::close,::DesktopService::close_window

## 4. 输入链路接线

- [x] 4.1 Register the `input.file_drop_manual` case first and record the compile-check criteria for overlay wiring (non-disabled branch calls `with_drag_drop_overlay(true)` + handler; disabled branch calls neither) — anchor: examples/ohos/example-ohos-runner/src/tests/input.rs, examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 4.2 Enable wry `with_drag_drop_overlay(true)` on OHOS only inside the `!cfg.disable_file_drop_handler` branch; leave disabled path and non-OHOS behavior unchanged — anchor: packages/desktop/src/webview.rs::WebviewInstance::try_new
- [x] 4.3 Confirm no synthetic input test hooks are added (input path uses real DOM event entry; remaining cases are manual) — anchor: packages/desktop/src/window_ops.rs

## 5. Runner Auto 点击用例与页面

- [x] 5.1 Write and register `eval.click_roundtrip` first with concrete polling (50ms × 100), failure conditions, and OHOS/other cfg blocks — anchor: examples/ohos/example-ohos-runner/src/tests/core.rs, examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 5.2 Add the DOM click target/state (`#runner-click-target`, `#runner-click-state`) to TestsPage — anchor: examples/ohos/example-ohos-runner/src/views/tests.rs

## 6. Runner WebView Auto / SideEffect 用例

- [x] 6.1 Write and register `webview.cookie_roundtrip` (Domain cookie write, 100ms × 50 poll of `cookies_for_url`, Fail on error/timeout) and `webview.pdf_export` (250ms × 20 retry on page gate, verify `%PDF-`, size > 0), with OHOS-only imports inside cfg blocks and non-OHOS Skip — anchor: examples/ohos/example-ohos-runner/src/tests/webview.rs, examples/ohos/example-ohos-runner/src/tests/mod.rs

## 7. Runner Manual 用例与手动面板

- [x] 7.1 Register the six manual cases with reasons: `window.operations_manual`, `window.multiwindow_manual`, `input.ime_manual`, `input.file_drop_manual`, `webview.devtools_manual`, `webview.print_pdf_manual` (run returns `Skip("manual: <reason>")`) — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 7.2 Extend the OHOS manual panel with window operation buttons, status refresh, devtools open/close (debug only), print, and the IME input field — anchor: examples/ohos/example-ohos-runner/src/views/manual.rs

## 8. Multiwindow example 挂载与 patch 记录

- [x] 8.1 Apply the multiwindow example patch (`pub fn app`, `#[cfg(target_env = "ohos")]` window handle selection, and OHOS-only unique `with_ohos_window_label("multiwindow-N")` adaptation for OpenHarmony subwindow name uniqueness; non-OHOS `Default::default()` unchanged) — anchor: examples/08-apis/multiwindow.rs
- [x] 8.2 Mount the example in runner (`examples/mod.rs`, `views/example.rs` match, `catalog.rs` entry gated by `cfg(any(target_env = "ohos", feature = "desktop"))`) — anchor: examples/ohos/example-ohos-runner/src/examples/mod.rs, examples/ohos/example-ohos-runner/src/views/example.rs, examples/ohos/example-ohos-runner/src/catalog.rs
- [x] 8.3 Record the multiwindow patch and update the cfg-branch note in the example patches document — anchor: ../notes/ohos-example-patches.md

## 9. 手动归档与文档

- [x] 9.1 Add “七、Window / Input” (9-column template, the 15 rows from design D11, T0=6/T1=9), renumber Statistics/Execution Record to 八/九, update §1.4 and the stats table totals (14/15/29, 13 manual ids) — anchor: ../notes/manual-tests-ohos.md

## 10. 验证

- [x] 10.1 Run host unit tests for `window_ops` and the host check matrix (runner default/mobile/desktop/autotest, `dioxus --features desktop`) — anchor: packages/desktop/src/window_ops.rs
- [x] 10.2 Run the aarch64 OHOS cargo check for runner with `--features "mobile autotest"` — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs
- [x] 10.3 Build and run the device runner, perform manual checks, and append the P6 execution record (`total=29`) and manual results to the archive — anchor: examples/ohos/example-ohos-runner/src/tests/mod.rs, ../notes/manual-tests-ohos.md

## 11. 注册面与权威源对照

- [x] 11.1 Confirm no changes to the three registration surfaces (`OHOS_ABILITY_PACKAGES`, `EntryAbility.ets.hbs` factories, desktop Cargo OHOS deps) — all already include `plugin-window` — anchor: packages/cli/src/build/request.rs, packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs, packages/desktop/Cargo.toml
- [x] 11.2 Verify consumed tao/wry/plugin-window behaviors (window kind/close/destroy rules, overlay, cookie Domain resolution, PDF page gate, devtools cfg) against the dependency sources — anchor: packages/desktop/src/window_ops.rs, packages/desktop/src/webview.rs

## Device-run exemption note

P6 adds no ACL permissions and does not modify signing material. Runner `Dioxus.toml` currently
keeps `READ_PASTEBOARD` (added by p4) while the fixed debug signing profile has
`allowed-acls: []`; if that remains true at validation time, the device run uses the same
temporary config-without-permissions waiver as p4 §9.2 and records it in the P6 execution
record. Cases/checks that cannot run without a device are recorded as exemptions, never as
fake Pass.

### P6 final device run and manual verification status (2026-12-16, 3QC0124C11000038)

Final runner build artifact: `../notes` archive `ohos-autotest\20261216-p6e\`
(`total=29 passed=15 failed=0 skipped=14`, 13 Manual expected-Skip, `clipboard.write_read_text`
degraded Skip under the temporary config-without-permissions waiver; `webview-export.pdf`
89655 bytes, `%PDF-1.4`). Manual checks were performed with `uitest` on p6d/p6e builds and are
recorded row-by-row with `[2026-12-16 3QC0124C11000038 ...]` markers in
`../notes/manual-tests-ohos.md` §七. Verified: minimize/restore/maximize/restore/status,
main-window close exits app, Hide unsupported and window remains visible, undecorated
`set_title` returns `UnsupportedTitle` (`window.visible`), subwindow create/drag/resize/close,
two simultaneous subwindows with independent counters (`multiwindow-1` Count 3 vs
`multiwindow-2` Count 2; OHOS example uses unique `with_ohos_window_label` labels recorded in
`../notes/ohos-example-patches.md`), injected `inputText` (`ab`, logs `input: "a"`/`"ab"`),
devtools open/close state `true`/`false`, PDF artifact opened programmatically (pypdf extracts
the Tests page text).

Explicit waivers/limitations (never recorded as fake PASS):
- `webview.print_pdf_manual` print dialog: FAIL under P6 permission non-goal — `print()` logs
  `print: ok` but hilog shows `WebviewPrint: printPdf: PRINT permission denied` and no system
  print dialog because the runner HAP does not declare `ohos.permission.PRINT`; requires
  permission declaration/profile update in a later change to re-verify.
- `webview.devtools_manual` UI visibility: partial PASS/platform-difference waiver — OHOS wry
  maps `open_devtools`/`close_devtools` to ArkWeb `setWebDebuggingAccess(true/false)` (remote
  debugging); `is_devtools_open()` true/false verified, no on-device devtools UI window;
  full CDP is a P6 non-goal.
- Chinese IME compose/commit/backspace/cursor: unverified/waiver (`uitest` cannot drive IME
  candidates); soft keyboard and `set_ime_position`: waived on 2in1/HAD-W24 form factor (no
  soft keyboard popped); external OS drag-drop: unverified/waiver (`uitest` cannot trigger
  cross-app OS drag; overlay wiring is covered by source checks); mouse wheel and real
  physical keyboard: wheel not verifiable with `uitest` (no wheel command), keyboard path
  covered by `inputText` injection.
