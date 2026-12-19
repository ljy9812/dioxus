# Tasks — ohos-capability-completion-p8

## 1. Release profile 与体积测量

- [x] 1.1 Write script tests for profile settings and HAP entry measurement — anchor: scripts/ohos/measure-size.ps1::Test-ReleaseProfileSettings, scripts/ohos/measure-size.ps1::Measure-HapEntries
- [x] 1.2 Add `ohos-release`, `ohos-release-fat`, `ohos-release-abort` profiles — anchor: Cargo.toml
- [x] 1.3 Implement measure-size.ps1 (`Test-ReleaseProfileSettings`, `Measure-HapEntries`, `Write-SizeSummary`, `Invoke-SizeMeasurement`, `-SelfTest`) — anchor: scripts/ohos/measure-size.ps1::Invoke-SizeMeasurement
- [x] 1.4 Record profile combination evaluation and size baseline in release notes — anchor: ../notes/release-ohos.md

## 2. rustls 替换与 OHOS OpenSSL 移除

- [x] 2.1 Write Cargo contract UTs and TLS matrix self-tests — anchor: packages/cli/src/build/ohos.rs::ohos_cargo_target_uses_rustls_without_native_tls, packages/cli/src/build/ohos.rs::devtools_cargo_target_uses_rustls, packages/cli/src/build/ohos.rs::ohos_openssl_prebuilt_asset_removed, scripts/ohos/check-tls-matrix.ps1::Test-TreeFeatureExpectations
- [x] 2.2 Update OHOS target dependencies in `packages/desktop/Cargo.toml` and `packages/devtools/Cargo.toml` — anchor: packages/desktop/Cargo.toml
- [x] 2.3 Remove OhosTools OpenSSL helpers and prebuilt archive; remove OHOS OpenSSL branches/env injection in request.rs (keep Android) — anchor: packages/cli/src/build/ohos.rs::get_ohos_tools, packages/cli/src/build/request.rs::prepare, packages/cli/src/build/request.rs::write_frameworks, packages/cli/src/build/request.rs::bundle_openssl_lib_dir
- [x] 2.4 Implement check-tls-matrix.ps1 — anchor: scripts/ohos/check-tls-matrix.ps1::Test-TreeFeatureExpectations, scripts/ohos/check-tls-matrix.ps1::Invoke-TlsMatrix
- [x] 2.5 Remove OpenSSL prebuilt env blocks from workspace scripts and update setup/implementation docs — anchor: ../scripts/host-check.ps1
- [x] 2.6 Verify TLS cargo tree matrix and contract UTs — anchor: scripts/ohos/check-tls-matrix.ps1::Invoke-TlsMatrix

## 3. 多架构 build-only 冒烟

- [x] 3.1 Write multiarch script tests for prereqs, ABI/ELF checks and signing-material isolation — anchor: scripts/ohos/build-multiarch.ps1::Test-MultiarchPrereqs, scripts/ohos/build-multiarch.ps1::Test-HapAbiEntries, scripts/ohos/build-multiarch.ps1::Test-SigningMaterialUntouched
- [x] 3.2 Implement build-multiarch.ps1 (`Test-MultiarchPrereqs`, `Invoke-ArchBuild`, `Test-HapAbiEntries`, `Test-SigningMaterialUntouched`, `Write-MultiarchSummary`, `-SelfTest`) — anchor: scripts/ohos/build-multiarch.ps1::Invoke-ArchBuild
- [x] 3.3 Run armv7/x86_64 build-only and record results and arm64-only device exemption — anchor: ../notes/release-ohos.md

## 4. Release 钩子门控与泄漏扫描

- [x] 4.1 Write hook scan self-tests and static-tree checks — anchor: scripts/ohos/scan-release-hooks.ps1::Get-RunnerResolvedFeatures, scripts/ohos/scan-release-hooks.ps1::Find-ForbiddenStrings, scripts/ohos/scan-release-hooks.ps1::Test-ReleaseArtifacts
- [x] 4.2 Gate simulate_click_error under autotest+OHOS (or test) — anchor: packages/desktop/src/menu_model.rs::simulate_click_error
- [x] 4.3 Implement scan-release-hooks.ps1 — anchor: scripts/ohos/scan-release-hooks.ps1::Invoke-HookScan
- [x] 4.4 Verify static hook scan and desktop lib tests — anchor: scripts/ohos/scan-release-hooks.ps1::Get-RunnerResolvedFeatures

## 5. Runner 首帧、release 冒烟与性能基线

- [x] 5.1 Write tests for first-frame formatting and perf parsers — anchor: examples/ohos/example-ohos-runner/src/lib.rs::first_frame_message_formats_ms, scripts/ohos/perf-baseline.ps1::Read-FirstFrameMs, scripts/ohos/perf-baseline.ps1::Read-IpcRoundtripMs, scripts/ohos/perf-baseline.ps1::Read-AssetBatchMs
- [x] 5.2 Implement runner boot marker and first-frame log — anchor: examples/ohos/example-ohos-runner/src/lib.rs::mark_boot, examples/ohos/example-ohos-runner/src/lib.rs::boot_elapsed_ms, examples/ohos/example-ohos-runner/src/lib.rs::first_frame_message, examples/ohos/example-ohos-runner/src/main.rs::App
- [x] 5.3 Implement release-smoke.ps1 — anchor: scripts/ohos/release-smoke.ps1::Invoke-ReleaseInstallSmoke
- [x] 5.4 Implement perf-baseline.ps1 — anchor: scripts/ohos/perf-baseline.ps1::Write-PerfSummary
- [x] 5.5 Add Release chapter and renumber/update stats/execution record in manual tests — anchor: ../notes/manual-tests-ohos.md
- [x] 5.6 Add p8 decision summary to implementation notes — anchor: ../notes/dioxus-ohos-implementation.md

## 6. Fork CI、首跑失败修复与 companion 配置

- [x] 6.1 Write unit tests for OHOS harness skip helpers — anchor: packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_missing_sdk_is_reported, packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_detects_ohos_sdk_env, packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_autodetect_path, packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_ignores_incomplete_sdk, packages/cli/src/build/ohos.rs::resolve_ohos_native_root_prefers_env_over_autodetect
- [x] 6.2 Implement `resolve_ohos_native_root_with`, `ohos_harness_skip_reason_with`, `ohos_harness_skip_reason`, refactor `get_ohos_tools`, and add `skip_ohos_harness_if_unavailable` to test harnesses — anchor: packages/cli/src/build/ohos.rs::resolve_ohos_native_root_with, packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_with, packages/cli/src/build/ohos.rs::ohos_harness_skip_reason, packages/cli/src/test_harnesses.rs::skip_ohos_harness_if_unavailable
- [x] 6.3 Fix rustfmt on the 7 failing files (also `examples/08-apis/{custom_menu.rs,multiwindow_with_tray_icon.rs,notification.rs,shortcut.rs}`, `examples/ohos/example-ohos-runner/src/tests/notification.rs`, `examples/ohos/hello-ohos/src/lib.rs`, `packages/desktop/src/notification.rs`; no rustfmt config change) — anchor: examples/08-apis/custom_menu.rs
- [x] 6.4 Add `.github/workflows/ohos-release.yml` (hosted patch/static jobs + guarded self-hosted SDK job) — anchor: .github/workflows/ohos-release.yml
- [x] 6.5 Append `-- --nocapture` to ohos-host.yml test step only — anchor: .github/workflows/ohos-host.yml
- [x] 6.6 Document companion deps-tauri3 publish/variables, fork first-run facts and rerun checklist — anchor: ../notes/ohos-setup.md
- [x] 6.7 Verify fmt check and CLI tests with OHOS SDK env unset (Skip path) and with local SDK (assertions retained) — anchor: packages/cli/src/test_harnesses.rs::skip_ohos_harness_if_unavailable

## 7. Patches 脚本、上游化素材与版本矩阵

- [x] 7.1 Implement validate-patches.ps1 — anchor: scripts/ohos/validate-patches.ps1::Test-PatchManifest, scripts/ohos/validate-patches.ps1::Test-PatchFreshness, scripts/ohos/validate-patches.ps1::Test-PatchReplay, scripts/ohos/validate-patches.ps1::Invoke-PatchValidation
- [x] 7.2 Implement generate-patches.ps1 — anchor: scripts/ohos/generate-patches.ps1::New-PatchSeries, scripts/ohos/generate-patches.ps1::Write-PatchManifest, scripts/ohos/generate-patches.ps1::Invoke-PatchGeneration
- [x] 7.3 Write patches README, upstream version matrix and 0.8 replay flow — anchor: patches/README.md
- [x] 7.4 Write tao/wry/ability upstreaming checklist — anchor: patches/upstream/tao-wry-ability.md
- [x] 7.5 Write rwh_04/rwh_05 unsupported declaration — anchor: patches/upstream/rwh-04-05.md

## 8. 补丁生成与全量验证

- [x] 8.1 After all code changes are committed (commit by PM/implementation flow), generate patch series and manifest from the committed source; command fails on dirty includedPaths — anchor: scripts/ohos/generate-patches.ps1::Invoke-PatchGeneration
- [x] 8.2 Add manifest contract UT after manifest exists and run it — anchor: packages/cli/src/build/ohos.rs::ohos_patch_manifest_contract
- [x] 8.3 Run manifest/freshness/replay validation and fix any stale series — anchor: scripts/ohos/validate-patches.ps1::Invoke-PatchValidation
- [x] 8.4 Run release build artifact hook scan and record evidence — anchor: scripts/ohos/scan-release-hooks.ps1::Invoke-HookScan
- [x] 8.5 Run static TLS matrix + hook static scan + contract UTs; record results — anchor: scripts/ohos/check-tls-matrix.ps1::Invoke-TlsMatrix
- [x] 8.6 Run fmt/check/clippy/test locally (1.94.0 parity; Skip path visible) and record — anchor: packages/cli/src/build/ohos.rs::ohos_harness_skip_reason_missing_sdk_is_reported
- [x] 8.7 Run multiarch build-only on local/optional self-hosted and record — anchor: scripts/ohos/build-multiarch.ps1::Invoke-ArchBuild
- [x] 8.8 Run local release-smoke and perf-baseline; update manual execution record and release notes — anchor: scripts/ohos/release-smoke.ps1::Invoke-ReleaseInstallSmoke
- [x] 8.9 Request PM fork push/rerun and record actual four-job result only after the run — anchor: ../notes/ohos-setup.md
