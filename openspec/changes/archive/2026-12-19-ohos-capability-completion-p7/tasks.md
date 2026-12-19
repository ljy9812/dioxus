# Tasks — ohos-capability-completion-p7

## 1. `dx init` OHOS scaffold、路径冲突与 `--dioxus-path`

- [x] 1.1 Add failing unit tests in `create.rs` covering scaffold snapshot (cdylib/mobile/OHOS deps/build-dep/`pub fn App`/`lib.rs`/`build.rs`/README), idempotence, missing-`App` `compile_error!`, `check_init_path` (file / empty / VCS-only / non-empty with sorted entries / hidden file), `--dioxus-path` (valid canonicalize, non-dioxus crate, missing/file, string dependency conversion, missing dep insertion, features/default-features preserved, version removed), sibling ability path vs git fallback, and unchanged template dependency without `--dioxus-path` (keep `adapt_ohos_scaffold_adds_required_files_and_dependencies`) — anchor: packages/cli/src/cli/create.rs::tests
- [x] 1.2 Implement `INIT_ALLOWED_VCS_ENTRIES` and `check_init_path` with the D1 error messages (file vs non-empty with sorted conflict entries, no `--force`), propagating `read_dir` errors — anchor: packages/cli/src/cli/create.rs::check_init_path
- [x] 1.3 Implement `resolve_dioxus_path` (dunce canonicalize, is_dir, `package.name == "dioxus"`, error mentions `--dioxus-path` and `package.name = "dioxus"`), `OhosScaffoldOptions`, `AbilityCrates`, `find_sibling_ability_crates`, and `toml_path_string` (`dunce` + forward-slash TOML path) — anchor: packages/cli/src/cli/create.rs::resolve_dioxus_path,::find_sibling_ability_crates,::toml_path_string
- [x] 1.4 Implement `rewrite_dioxus_dependency`, extend `update_ohos_cargo_toml` for options (dioxus path dep, sibling ability path vs `OHOS_ABILITY_REPO` git fallback), add `adapt_ohos_scaffold_with_options`, keep `adapt_ohos_scaffold` delegating to default options — anchor: packages/cli/src/cli/create.rs::rewrite_dioxus_dependency,::update_ohos_cargo_toml,::adapt_ohos_scaffold_with_options,::adapt_ohos_scaffold
- [x] 1.5 Add `--dioxus-path` to `Init` and `Create`; change `post_create(path, vcs, &OhosScaffoldOptions)` signature — anchor: packages/cli/src/cli/init.rs::Init, packages/cli/src/cli/create.rs::Create, packages/cli/src/cli/create.rs::post_create
- [x] 1.6 Wire `Init::init` order (validate dioxus path → `check_init_path` → connectivity/template → `create_dir_all` → generate → `post_create(...)?`) and `Create::create` (validate dioxus path before `check_path`/create; `post_create(...)?`), removing both `_ = post_create(...)` discards — anchor: packages/cli/src/cli/init.rs::Init::init, packages/cli/src/cli/create.rs::Create::create

## 2. `scripts/ohos-init-smoke.ps1`

- [x] 2.1 Create the script with parameters (`-DioxusPath`, `-OutDir` default `<repo>\ohos-autotest\<timestamp>-init-smoke`, `-Dx`, `-Keep`), env/SDK/ability-source prerequisite failure (no skip), fixed local minimal template (`dioxus = { version = "0.7.0", features = ["launch"] }` + `fn App() -> Element`), log capture and `summary.json` writer — anchor: ../scripts/ohos-init-smoke.ps1::New-SmokeTemplate
- [x] 2.2 Implement `Invoke-DxInit`, `Assert-ScaffoldFiles` (dioxus path == `toml_path_string(canonical)`, features `["launch"]`, no `version`, OHOS scaffold markers), conflict rerun (non-zero exit, `conflicting entries`/`Cargo.toml`, file hash unchanged), and `Assert-HapProduced` (`entry-default-signed.hap` or `entry-default-unsigned.hap`), with exit 0 only when every check passes and exit 1 with failing stage otherwise — anchor: ../scripts/ohos-init-smoke.ps1::Invoke-DxInit,::Assert-ScaffoldFiles,::Assert-HapProduced
- [x] 2.3 PowerShell syntax-parse the script and static-review summary fields (`generated`, `conflictRejected`, `filesUnchanged`, `hapBuilt`, `hapPath`, `result`, `log`) and no-fake-pass branches — anchor: ../scripts/ohos-init-smoke.ps1::Assert-HapProduced

## 3. dx / dioxus 版本兼容校验

- [x] 3.1 Add `#[cfg(test)] mod tests` in `workspace.rs` with `dioxus_version_compat_accepts_cli_patch_ahead`, `dioxus_version_compat_accepts_exact`, `dioxus_version_compat_rejects_newer_dioxus`, `dioxus_version_compat_rejects_major_minor_mismatch`, `dioxus_version_compat_requires_matching_prerelease`, `dioxus_version_compat_rejects_older_minor_prerelease_handling`, `dioxus_versions_compat_rejects_any_incompatible`, `dioxus_versions_compat_empty_is_ok` — anchor: packages/cli/src/workspace.rs::tests
- [x] 3.2 Implement `dioxus_version_is_compatible` / `dioxus_versions_are_compatible` (same major/minor, `dioxus <= dx`, identical pre, empty list true) and switch `check_dioxus_version_against_cli` to the helper while preserving the existing `tracing::error!` message and diagnostics — anchor: packages/cli/src/workspace.rs::dioxus_version_is_compatible,::dioxus_versions_are_compatible,::check_dioxus_version_against_cli
- [x] 3.3 Document the version policy (keep upstream 0.7.10/0.7.11, compatibility rule, non-silent error requirement, trade-off) in `notes/dioxus-ohos-implementation.md` — anchor: ../notes/dioxus-ohos-implementation.md

## 4. `dx bundle` OHOS 明确拒绝

- [x] 4.1 Add failing unit tests `ensure_bundle_supported_rejects_ohos_with_build_guidance`, `ensure_bundle_supported_accepts_other_formats`, `ensure_bundle_supported_error_mentions_all_guidance_tokens`, and `ohos_has_no_bundle_package_types` in `bundle.rs` — anchor: packages/cli/src/cli/bundle.rs::tests
- [x] 4.2 Add `BUNDLE_UNSUPPORTED_OHOS` and `ensure_bundle_supported`; call it in `Bundle::bundle` after `into_targets` and before `AppBuilder::started` for client (and server if `Some`), leaving default package types/validator and non-OHOS flows unchanged — anchor: packages/cli/src/cli/bundle.rs::BUNDLE_UNSUPPORTED_OHOS,::ensure_bundle_supported,::Bundle::bundle

## 5. `--hot-patch` 拒绝、OHOS 启动卫生与日志

- [x] 5.1 Add failing unit tests `validate_hotpatch_support_rejects_ohos_when_enabled`, `validate_hotpatch_support_allows_ohos_when_disabled`, `validate_hotpatch_support_allows_other_formats`, `validate_hotpatch_support_error_is_exact` in `runner.rs` — anchor: packages/cli/src/serve/runner.rs::tests
- [x] 5.2 Add failing unit tests `ohos_force_stop_args_target_bundle`, `ohos_launch_log_messages_are_stable` in `builder.rs` — anchor: packages/cli/src/build/builder.rs::tests
- [x] 5.3 Implement `HOTPATCH_UNSUPPORTED_OHOS`, `validate_hotpatch_support`; call in `AppServer::new` after `use_hotpatch_engine` and before `AppBuilder::new` for client+server, and in `HotpatchTip::run` after request selection and before stdin read — anchor: packages/cli/src/serve/runner.rs::validate_hotpatch_support,::AppServer::new, packages/cli/src/cli/hotpatch.rs::HotpatchTip::run
- [x] 5.4 Implement `ohos_force_stop_args`/`ohos_launched_log`/`ohos_launch_failed_log` and update `open_ohos`: pre-install `hdc shell aa force-stop <bundle>` (same implicit device, no `-t`) tolerant of failure (debug log), success `OpenHarmony app launched` info log, failure `Failed to launch OpenHarmony app` error log surfaced through the spawn task and returned as `Err` — anchor: packages/cli/src/build/builder.rs::ohos_force_stop_args,::ohos_launched_log,::ohos_launch_failed_log,::open_ohos
- [x] 5.5 Add `tracing::info!("Devtools client connected: id={}, pid={:?}", id.0, pid)` to the `ServeUpdate::NewConnection` arm in `serve_all` — anchor: packages/cli/src/serve/mod.rs::serve_all
- [x] 5.6 Document release-build HMR limitation (debug + devtools required) in `notes/ohos-setup.md` / manual Toolchain notes — anchor: ../notes/ohos-setup.md

## 6. `scripts/ohos-serve-hmr-smoke.ps1`

- [x] 6.1 Create the script with parameters (`-Device`, `-OutDir` default `<repo>\ohos-autotest\<timestamp>-hmr-smoke`, `-TimeoutSec`, `-KeepApp`, `-Dx`, `-SigningDir`), device/`dx` resolution, `env.ps1` + `ohos-signing.ps1` dot-sourcing, behavior-preserving signature pre-seed (build → `Set-OhosSigningConfig` → re-build if unsigned → assert signed HAP) — anchor: ../scripts/ohos-serve-hmr-smoke.ps1::Wait-LogContains,::Get-LogCount
- [x] 6.2 Implement serve process launch with `NO_COLOR`/`CLICOLOR=0` and merged log redirection to `serve.log`, `home.rs` backup, Stage 0 `OpenHarmony app launched` + `Devtools client connected`, Stage 1 RSX h1 text replacement asserting `Hotreloading:` + `home.rs` and unchanged launched/connected counts, Stage 2 non-RSX const append asserting each count +1 — anchor: ../scripts/ohos-serve-hmr-smoke.ps1::Wait-LogContains,::Get-LogCount
- [x] 6.3 Implement `Write-HmrSummary` (`rsxHotReload`, `fullRebuild`, `launchedCount`, `connectedCount`, `visualRsx`, `visualRebuild`, `result`, `log`, `artifactsDir`), `Restore-Backup`, and `finally` ordering (stop serve process tree → restore `home.rs` → uninstall unless `-KeepApp`), exit 0/1 with failure logs retained — anchor: ../scripts/ohos-serve-hmr-smoke.ps1::Write-HmrSummary,::Restore-Backup
- [x] 6.4 PowerShell syntax-parse and static-review the script (no fake PASS, `visual*` pending manual, signing directory only read) — anchor: ../scripts/ohos-serve-hmr-smoke.ps1::Write-HmrSummary

## 7. `build/request.rs` 纯函数 UT（bundle id 与签名配置合并）

- [x] 7.1 Add failing unit tests in `request.rs`: `bundle_identifier_default_ohos_is_lowercase_underscored`, `bundle_identifier_default_non_ohos_is_pascal_case`, `bundle_identifier_prefers_valid_override`, `bundle_identifier_ignores_invalid_override`, `merge_signing_configs_keeps_rendered_when_previous_missing`, `merge_signing_configs_keeps_rendered_when_previous_empty_array`, `merge_signing_configs_replaces_rendered_array`, `merge_signing_configs_handles_escaped_strings_and_nested_brackets`, `merge_signing_configs_requires_field_in_both` — anchor: packages/cli/src/build/request.rs::tests
- [x] 7.2 Extract `valid_bundle_identifier` and `resolve_bundle_identifier(override_id: Option<&str>, bundle, executable_name)` with existing override validation/error log and default formats; rewire `bundle_identifier()` using `config.resolved_identifier(platform)` (`Option<&str>`) without behavior change (keep `ohos_module_name`) — anchor: packages/cli/src/build/request.rs::valid_bundle_identifier,::resolve_bundle_identifier,::bundle_identifier
- [x] 7.3 Confirm `merge_ohos_signing_configs` / `extract_json_array_span` / `extract_json_array_field` logic is unchanged and covered by the new tests (no OHOS output behavior change) — anchor: packages/cli/src/build/request.rs::merge_ohos_signing_configs,::extract_json_array_span

## 8. `ohos-autotest.ps1` 多设备矩阵

- [x] 8.1 Change parameters to `[string[]]$Device` and add `[switch]$AllDevices`; implement `Get-ConnectedDevices` and `Resolve-TargetDevices` (comma split, trim, dedupe preserving order, conflict error, unknown serial error listing connected devices, no-arg 0/1/>1 behavior, `-AllDevices` empty error) invoked before any build — anchor: ../scripts/ohos-autotest.ps1::Resolve-TargetDevices,::Get-ConnectedDevices
- [x] 8.2 Add `Get-DeviceDirName` (sanitize `[^A-Za-z0-9._-]` to `_`) and refactor per-device work into `Invoke-DeviceRun` with explicit `hdc -t <serial>` for install/uninstall/hilog/force-stop/start/mkdir/file send/recv/faultlog, output dir = `$OutDir` when single else `<OutDir>\<sanitized serial>`, install retry, explicit `result` classification (`passed`: TEST SUMMARY with `failed==0`; `timeout`: wait exceeds `-TimeoutSec`; `failed`: install/start/report failure, no valid summary, `failed>0`, or exception) and lowercase summary keys `total/passed/failed/skipped/durationMs` (or `$null`), per-device try/catch so failures do not abort the matrix — anchor: ../scripts/ohos-autotest.ps1::Get-DeviceDirName,::Invoke-DeviceRun
- [x] 8.3 Add `Write-MatrixSummary` and top-level aggregation: always write `<OutDir>\summary.json` with `generatedAt`, `bundle`, `devices[] { serial, result, exitCode, artifactsDir, summary, faultlog }`; keep single-device flat layout; exit 0 only if all devices passed, else 1 after all devices complete — anchor: ../scripts/ohos-autotest.ps1::Write-MatrixSummary
- [x] 8.4 Verify signing reuse remains read-only (`Set-OhosSigningConfig` reads `signing/example-ohos-runner/signing-config.json5`; no script write to `$SigningDir`) and update parameter help/examples (multi-device / `-AllDevices`) — anchor: ../scripts/ohos-autotest.ps1::Enable-RunnerSigning
- [x] 8.5 PowerShell syntax-parse and static-review the matrix flow; run single-device regression and multi-device run when two devices are attached (otherwise record Gate 2 exemption), archive results — anchor: ../scripts/ohos-autotest.ps1::Invoke-DeviceRun

## 9. CI host 工作流

- [x] 9.1 Add `.github/workflows/ohos-host.yml` with triggers (`push` main/gate/**/ours/**, `pull_request`, `workflow_dispatch`), `permissions: contents: read`, concurrency, `ubuntu-latest` matrix `fmt|check|clippy|test`, checkout to `ws/dioxus`, sibling `deps-tauri3` materialization (vars repo/ref or archive URL), required `Cargo.toml` validation with `::error::` fast fail and no skip — anchor: .github/workflows/ohos-host.yml
- [x] 9.2 Add Ubuntu apt dependencies via `awalsh128/cache-apt-pkgs-action@latest`, `dtolnay/rust-toolchain@1.94.0` (rustfmt, clippy), `Swatinem/rust-cache@v2` (`workspaces: ws/dioxus -> target`), and matrix commands exactly as D10 (no `hdc`/SDK/device steps) — anchor: .github/workflows/ohos-host.yml
- [x] 9.3 Validate workflow YAML shape/fields and run local equivalents of all matrix commands (`cargo fmt --all -- --check`; CLI+runner+dioxus checks; clippy `-D warnings`; `cargo test -p dioxus-cli --bin dx` and `cargo test -p dioxus-desktop --lib`); confirm `main.yml` unchanged and `.botgate-gate/` untracked/uncommitted — anchor: .github/workflows/ohos-host.yml
- [x] 9.4 Document CI prerequisites and boundaries in `notes/ohos-setup.md`: companion repo/archive variables, `deps-tauri3` layout and pinned revisions, Ubuntu-only rationale, local host-check/bot-gate vs remote CI vs Gate 2 — anchor: ../notes/ohos-setup.md

## 10. 手动归档与 notes

- [x] 10.1 Update `notes/manual-tests-ohos.md`: insert `## 九、Toolchain（dx 工具链与设备自动化）手动用例` with the D11 6 rows (T0=3/T1=3: `toolchain.init_scaffold`, `toolchain.hmr_rsx`, `toolchain.hmr_rebuild`, `toolchain.hotpatch_rejected`, `toolchain.bundle_error`, `toolchain.version_compat`), renumber Stats to 十 and Execution Record to 十一, append `| Toolchain | 3 | 3 | **6** |`, update total to `18/18/36` and the stats note (6 scripted CLI rows + existing 14 runner Manual ids), add the §1.2 exception note (Toolchain rows are scripted CLI/toolchain checks, not runner Manual ids and not registered in `src/tests/mod.rs`), update §1.4 — anchor: ../notes/manual-tests-ohos.md
- [x] 10.2 Update `notes/ohos-setup.md`: multi-device autotest usage/summary/exit-code/signing-reuse, Gate 2 no hosted device job, HMR release limitation, CI host prerequisites/Ubuntu-only — anchor: ../notes/ohos-setup.md
- [x] 10.3 Update `notes/dioxus-ohos-implementation.md`: version compatibility policy and p7 decision summary (scaffold/`--dioxus-path`, hotpatch rejection, bundle rejection, multi-device, CI) — anchor: ../notes/dioxus-ohos-implementation.md

## 11. 验证与注册面

- [x] 11.1 Run host tests and checks: `cargo test -p dioxus-cli --bin dx` (all new UT), `scripts/host-check.ps1` (runner default/mobile/desktop/autotest, `dioxus --features desktop`), `cargo check -p dioxus-cli --bin dx`, and the CI clippy/test commands locally — anchor: packages/cli/src/cli/create.rs::tests, packages/cli/src/workspace.rs::tests
- [x] 11.2 Confirm untouched registration/output surfaces and repo hygiene: no signing files changed, no `deps-tauri3` changes, no `.botgate-gate/`, `.mcp.json`, `.cargo/config.toml` committed, `main.yml`/`merge.yml`/`publish.yml` unchanged, runner cases/report schema unchanged, scripts/notes written at workspace root — anchor: .github/workflows/ohos-host.yml
- [x] 11.3 After implementation, run device/Gate 2 items on available hardware (init smoke, HMR smoke with manual visual observation, multi-device if two devices attached; single-device autotest regression) and record results or explicit exemptions in `notes/manual-tests-ohos.md` execution record and Toolchain row notes (no fake PASS) — anchor: ../notes/manual-tests-ohos.md
- [x] 11.4 Review the full diff for scope discipline, style consistency with p5/p6, and absence of unrelated refactors; verify tasks' anchors exist and requested naming is kept — anchor: packages/cli/src/cli/bundle.rs::ensure_bundle_supported

## Device-run exemption note

P7 adds no ACL permissions and does not modify signing material (`signing/example-ohos-runner`
is read-only input for `ohos-autotest.ps1` and `ohos-serve-hmr-smoke.ps1`). Host UT, host check
matrix, script syntax checks, and local equivalents of the CI matrix commands do not require a
device and must pass during implementation. Device-dependent checks (`ohos-init-smoke.ps1`
build/HAP step, `ohos-serve-hmr-smoke.ps1` HMR assertions plus manual visual observation,
multi-device `ohos-autotest.ps1` matrix, single-device autotest regression) require the OHOS
SDK/device/signing environment; any check that cannot be executed is recorded as an explicit
exemption with reason and evidence path in `notes/manual-tests-ohos.md` and never as a fake
PASS. Remote GitHub Actions execution requires a push and repository variables
(`OHOS_DEPS_REPO`/`OHOS_DEPS_REF` or `OHOS_DEPS_ARCHIVE_URL`); it is not run from the local
design/implementation session, so `ohos-host.yml` is validated statically and with locally
equivalent commands, with the first remote run left to the maintainer.

### P7 final device and verification status

- Date: 2026-12-17; device: `3QC0124C11000038` (API 26, only connected device;
  multi-device matrix is a Gate 2 exemption).
- Init smoke (`ohos-init-smoke.ps1 -Keep`):
  `ohos-autotest\20261217-init-smoke-final3\summary.json` ->
  `generated=true`, `conflictRejected=true`, `filesUnchanged=true`,
  `hapBuilt=true`, `result=passed`, `hapPath=...\app\target\dx\app\debug\ohos\entry\build\default\outputs\default\entry-default-unsigned.hap`.
- HMR smoke (`ohos-serve-hmr-smoke.ps1`):
  `ohos-autotest\20261217-hmr-smoke-p7b\summary.json` ->
  `rsxHotReload=true`, `fullRebuild=true`, `launchedCount=2`,
  `connectedCount=2`, `visualRsx=pending-manual`, `visualRebuild=pending-manual`,
  `result=passed`; manual visual confirmation was not performed; `home.rs`
  restored and app uninstalled by the script.
- Autotest single-device regression:
  `ohos-autotest\20261217-autotest-p7d\summary.json` ->
  `devices[0].result=passed`, `exitCode=0`,
  `summary.total=34/passed=19/failed=0/skipped=15/durationMs=1909`;
  `20261217-autotest-p7c` (`-NoBuild`) also pulled `test-report.json`/`ndjson`.
  Multi-device run not executed (only one connected device): documented
  exemption in `notes/manual-tests-ohos.md`.
- CLI checks: `dx bundle --platform ohos`, `dx serve --platform ohos
  --hot-patch`, and `dx tools hotpatch --aslr-reference 0 --ohos` fail before
  build with the designed errors (`ohos-autotest\20261217-cli-*.log`); no
  incompatible-version error in init/HMR/autotest logs.
- Host verification: `cargo test -p dioxus-cli --bin dx` 170 passed / 0
  failed; `cargo test -p dioxus-desktop --lib` 77 passed / 0 failed;
  `cargo check -p dioxus-cli --bin dx` OK; `scripts/host-check.ps1` PASS;
  clippy `-D warnings` (CLI + runner) OK; local CI matrix equivalents run.
  Local `cargo fmt --all -- --check` (rustfmt 1.95) reports only pre-existing
  diffs in unrelated files; no P7 file is affected, and the workflow pins
  Rust 1.94.0 matching upstream `main.yml`.
- `bot-gate run clippy test metric --project . -p dioxus-cli --out-dir
  .botgate-gate --clippy-profile custom --clippy-arg=-D
  --clippy-arg=warnings`: clippy step passed with `-D warnings`, test step
  passed with 170 testCases; metric step failed only on 15 pre-existing
  baseline findings (BM001/BM003/BM004/BM005; same finding set as the prior
  baseline in `target/botgate-cli-metric.json`, no new finding type —
  only the existing `request.rs` BM003 line count 2985→3204 and BM005 average
  5.49→5.47 changed), recorded as an existing-debt exemption per the master
  roadmap P4/P6 precedent.
- Remote CI: pending maintainer push and repository variables
  (`OHOS_DEPS_REPO`/`OHOS_DEPS_REF` or `OHOS_DEPS_ARCHIVE_URL`).
- Hygiene: no signing/`deps-tauri3`/`main.yml`/`merge.yml`/`publish.yml`/
  runner-case/report-schema changes; scripts and notes live at workspace root;
  `.botgate-gate/` is untracked, deleted before each gate run, and not
  committed.
