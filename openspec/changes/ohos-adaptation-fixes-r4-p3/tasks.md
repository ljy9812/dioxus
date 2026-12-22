# Tasks — ohos-adaptation-fixes-r4-p3

> 约定：每组先写测试/契约检查，再实现，实现后运行对应宿主测试。路径相对
> `D:\xuqiu\dioxus-ohos\dioxus`；`../deps-tauri3` 为工作区外路径依赖目录（非 git 仓），
> `../notes` 与 `../scripts` 为工作区外文档/脚本目录，不纳入本仓提交。
> `[device]` 任务必须真机执行并记录到 `../notes/manual-tests-ohos.md` 第十九章，
> 不可伪造 PASS，状态标注「待真机验证」。
> 环境：Windows，无 pwsh，使用 `powershell -NoProfile -ExecutionPolicy Bypass -File ...`；
> OHOS target 命令前先 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；deps host 测试先
> `$env:LIB = "D:\xuqiu\dioxus-ohos\p3-host-stubs\target\host-stub-libs;$env:LIB"` 并按 crate
> `cargo test -p <crate> --lib`。
> 并发约束：任何 cargo/dx 命令前先确认无并发 cargo 进程，同一 agent 任何时刻只运行一条 cargo/dx。
> 安全约束：`D:\xuqiu\dioxus-ohos\signing\` 私钥与加密密码仅限本地调试，不得提交/外发；
> 不入库个人绝对路径；仅本地 git 提交，不 push（companion 仓同步沿用既有授权，经 `gh` API）。
> 覆盖率口径：宿主可插桩新增/修改生产行（排除 `#[cfg(test)]` 模块与测试文件）目标 ≥80%，
> `tao/src/platform_impl/ohos/**`、`wry/src/ohos/mod.rs` 与设备 UT 为平台不可达分支，在报告中列明。
> 实现期注意：`ohos_pure` 中 helper 默认 `pub(crate)`；wry/tao `ohos` 模块在宿主不编译，只做参数转换与调用；
> 不新增 `unwrap()/expect()` panic 面。

## 1. tao OHOS 显式降级与窗口图标（#16/#18/#25）

- [x] 1.1 在 `../deps-tauri3/tao/src/ohos_pure.rs` 先写 UT：`drag_window_result_is_not_supported`（`Err(ExternalError::NotSupported(_))`，`Display == "the requested operation is not supported by Tao"`）、`window_icon_plan_dispatches_square_rgba`（window_id=Some(0)/UIAbility/api=22/desktop/2x2 16 字节 → `Request { window_id: 0, size: 2, rgba.len() == 16 }`）、`window_icon_plan_none_restores_default`（`size: 0, rgba: []`）、`window_icon_plan_skips_sub_window`、`window_icon_plan_skips_old_api_or_non_desktop`、`window_icon_plan_skips_non_square_or_oversized`、`window_icon_plan_skips_missing_window_id`、`always_on_top_plan_dispatches_uiability`、`always_on_top_plan_skips_sub_window`、`always_on_top_plan_skips_missing_window_id`；验证 `cargo test -p tao --lib ohos_pure` 先失败（红灯） — anchor: ../deps-tauri3/tao/src/ohos_pure.rs::window_icon_plan, ../deps-tauri3/tao/src/ohos_pure.rs::always_on_top_plan, ../deps-tauri3/tao/src/ohos_pure.rs::drag_window_result
- [x] 1.2 实现 1.1 对应纯 helper（`IconPixels`、`WindowIconPlan` 与原因常量、`window_icon_plan`、`AlwaysOnTopPlan`、`always_on_top_plan`、`drag_window_result`），移除 `CreationInput.window_icon`、`CreationPlan.icon_ignored` 与旧 UT `creation_plan_records_icon_ignore`；验证 `cargo test -p tao --lib` 全绿 — anchor: ../deps-tauri3/tao/src/ohos_pure.rs::creation_plan, ../deps-tauri3/tao/src/ohos_pure.rs::window_icon_plan
- [x] 1.3 接入 `../deps-tauri3/tao/src/platform_impl/ohos/{mod.rs,window.rs}`：`PlatformIcon = RgbaIcon`；`icon_pixels`/`dispatch_window_icon` 与 `set_window_icon` 经 `spawn_or_queue_deferred("set_window_icon", ...)` 调用 `client.set_window_icon(WindowIconRequest)`；`seed_creation_attrs` 改为对 `attrs.window_icon` 调用 `dispatch_window_icon`；`drag_window` 返回 `ohos_pure::drag_window_result()`；`set_always_on_top` 按 `always_on_top_plan` 对 SubWindow 记 `error!` 并跳过（不写意图位、不派发），UIAbility 保持既有派发；验证 `cargo check -p tao --lib --target aarch64-unknown-linux-ohos` + `cargo clippy -p tao --all-targets -- -D warnings` — anchor: ../deps-tauri3/tao/src/platform_impl/ohos/window.rs::set_window_icon, ../deps-tauri3/tao/src/platform_impl/ohos/window.rs::seed_creation_attrs, ../deps-tauri3/tao/src/platform_impl/ohos/window.rs::set_always_on_top, ../deps-tauri3/tao/src/platform_impl/ohos/window.rs::drag_window
- [x] 1.4 更新 `../deps-tauri3/tao/src/window.rs` 文档：`drag_window` 增加 OpenHarmony 始终返回 `NotSupported`；`with_window_icon`/`set_window_icon` 说明 API 22+ PC/2in1 UIAbility 窗口经 `setMissionWindowIcon` 生效、`None` 恢复打包 Ability 图标、不满足条件跳过并 warn；`set_always_on_top` 说明 SubWindow 记 error 且不改变 `is_always_on_top()`；验证 grep 文档关键字 — anchor: ../deps-tauri3/tao/src/window.rs::Window::drag_window, ../deps-tauri3/tao/src/window.rs::Window::set_window_icon, ../deps-tauri3/tao/src/window.rs::Window::set_always_on_top
- [x] 1.5 `[device]` 在 `../deps-tauri3/tao/src/platform_impl/ohos/window.rs` 增加 OHOS 设备 UT（`ut_set_window_icon_skips_sub_window`、`ut_always_on_top_skips_sub_window`、`ut_drag_window_returns_not_supported`，审查修复补充 `ut_seed_creation_window_icon_skips_sub_window`、`ut_seed_creation_window_icon_handles_spawned_uiability`），真机验证 API 22+ PC/2in1 图标生效、SubWindow 置顶跳过、`drag_window` 返回错误；记录到 `../notes/manual-tests-ohos.md` 第十九章「待真机验证」 — anchor: ../deps-tauri3/tao/src/platform_impl/ohos/window.rs::set_window_icon, ../notes/manual-tests-ohos.md

## 2. wry OHOS 显式错误（#17）

- [x] 2.1 在 `../deps-tauri3/wry/src/ohos_pure.rs` 先写 UT：`delete_cookie_error_message_is_stable`（精确等于 `delete_cookie is not supported on OHOS: the platform exposes no single-cookie deletion API`）与 `focus_parent_error_message_is_stable`（精确等于 `focus_parent is not supported on OHOS: the bridge exposes no blur or parent-focus operation`）；验证 `cargo test -p wry --lib ohos_pure` 先失败（红灯） — anchor: ../deps-tauri3/wry/src/ohos_pure.rs::delete_cookie_unsupported_message, ../deps-tauri3/wry/src/ohos_pure.rs::focus_parent_unsupported_message
- [x] 2.2 实现消息 helper 并接入 `../deps-tauri3/wry/src/ohos/mod.rs`：`delete_cookie` 与 `focus_parent` 记录 `warn!` 后返回 `Err(Error::OpenHarmonyWebviewError(msg.to_owned()))`，`focus_parent` 不派发 `Focus`；验证 `cargo test -p wry --lib` 全绿 + `cargo check -p wry --lib --target aarch64-unknown-linux-ohos` + `cargo clippy -p wry --all-targets -- -D warnings` — anchor: ../deps-tauri3/wry/src/ohos/mod.rs::delete_cookie, ../deps-tauri3/wry/src/ohos/mod.rs::focus_parent
- [x] 2.3 更新 `../deps-tauri3/wry/src/lib.rs` 的 `delete_cookie` 与 `focus_parent` 文档为「OpenHarmony 返回 `OpenHarmonyWebviewError`」，删除 no-op 返回 `Ok(())` 表述（`delete_cookie` 仍说明不做 bulk clear 回退）；验证 grep 文档关键字 — anchor: ../deps-tauri3/wry/src/lib.rs::WebView::delete_cookie, ../deps-tauri3/wry/src/lib.rs::WebView::focus_parent
- [x] 2.4 `[device]` 在 `../deps-tauri3/wry/src/ohos/mod.rs` 增加设备 UT（`ut_delete_cookie_returns_webview_error`、`ut_focus_parent_returns_webview_error`）并真机确认返回错误且不清理 cookie、不移动焦点；记录到 `../notes/manual-tests-ohos.md` 第十九章「待真机验证」 — anchor: ../deps-tauri3/wry/src/ohos/mod.rs::delete_cookie, ../notes/manual-tests-ohos.md

## 3. 08-apis 示例 feature 门控与多窗口对齐（#8/#9）

- [x] 3.1 复现并固定示例验证矩阵：实跑 `cargo check --no-default-features --features mobile --example custom_menu --target aarch64-unknown-linux-ohos` 记录当前 `requires the features: 'desktop'` 错误，并列出 13 个示例清单（5 个 OHOS 可用 + 8 个 desktop-only）与逐示例验证命令 — anchor: Cargo.toml
- [x] 3.2 改造 8 个 desktop-only 示例（`window_popup`、`custom_html`、`window_event`、`overlay`、`video_stream`、`window_focus`、`window_zoom`、`wgpu_child_window`）：实现包入 `#[cfg(feature = "desktop")] mod desktop_app`（`wgpu_child_window` 用 `all(feature = "desktop", feature = "gpu")`）并提供 `run()`；未启用 feature 时 fallback `main` 打印含示例名与 `requires the \`desktop\` feature`（wgpu 同时含 `desktop` 与 `gpu`）后返回；验证 host `cargo run --no-default-features --example window_popup` 退出码 0 且 stderr 含提示 — anchor: examples/08-apis/window_popup.rs, examples/08-apis/custom_html.rs, examples/08-apis/window_event.rs, examples/08-apis/overlay.rs, examples/08-apis/video_stream.rs, examples/08-apis/window_focus.rs, examples/08-apis/window_zoom.rs, examples/08-apis/wgpu_child_window.rs
- [x] 3.3 移除根 `Cargo.toml` 中 13 个 08-apis `[[example]]` 的 `required-features` 行（保留其他示例如 `causal`/`sqlite` 的声明），核对 5 个 OHOS 可用示例（`custom_menu`、`multiwindow`、`multiwindow_with_tray_icon`、`notification`、`shortcut`）在 `target_env = "ohos"` 仅 `mobile` feature 下的分支只使用 `dioxus::mobile`/`dioxus::launch`；验证 grep 无 `required-features` 残留 — anchor: Cargo.toml
- [x] 3.4 修改 `examples/08-apis/multiwindow_with_tray_icon.rs`：OHOS 分支用 `AtomicUsize`（初值 1）生成 `multiwindow-tray-N` 并传 `dioxus::mobile::Config::new().with_ohos_window_label(label)`，非 OHOS 用 `Default::default()`；`pending = window.new_window(...)` 后在 `spawn` 中 `pending.resolve().await`，`Err` 记录 `dioxus::logger::tracing::warn!`；验证代码检查 label 递增与 pending 消费 — anchor: examples/08-apis/multiwindow_with_tray_icon.rs::app
- [x] 3.5 运行示例验证矩阵：13 条 `cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos` 全部通过；12 条 `cargo check --example <name>` 与 `cargo check --features gpu --example wgpu_child_window` 全部通过；`cargo run --no-default-features --example window_popup` 输出提示；`D:\xuqiu\dioxus-ohos\scripts\host-check.ps1` PASS — anchor: examples/08-apis/

## 4. examples/ohos 布局说明与 runner 报告（#68/#92）

- [x] 4.1 在 `examples/ohos/example-ohos-runner/src/harness/report.rs` 先写 UT：`clear_ndjson_success_truncates`（预写内容后清空，文件存在且为空）、`clear_ndjson_failure_logs_warn`（在 NDJSON 路径创建同名目录使 `fs::write` 失败，不 panic 且 stdout 含 `clear ` 与 ` failed: `）；验证 `cargo test -p example-ohos-runner --lib report` 先失败（红灯） — anchor: examples/ohos/example-ohos-runner/src/harness/report.rs::clear_ndjson
- [x] 4.2 实现 `clear_ndjson(path: &Path)`（失败调用 `hilog::warn(&format!("clear {} failed: {error}", path.display()))`）并让 `ReportWriter::start` 调用它；验证 `cargo test -p example-ohos-runner --lib` 全绿（含既有报告 UT） — anchor: examples/ohos/example-ohos-runner/src/harness/report.rs::ReportWriter::start, examples/ohos/example-ohos-runner/src/harness/report.rs::clear_ndjson
- [x] 4.3 在 `examples/ohos/{hello-ohos,example-ohos-runner,ohos-ffi-demo}/Cargo.toml` 的 `[target.'cfg(target_env = "ohos")'.dependencies]` 上方添加注释说明 `../../../../deps-tauri3/...` 要求 `deps-tauri3` 与 `dioxus` 仓库根同级且禁止个人绝对路径；新增 `examples/ohos/README.md` 说明同级布局、相对路径层级、`[patch]`/path override 覆盖方式与构建前置（不含个人绝对路径、不引用 `signing/`）；验证文件内容检查 — anchor: examples/ohos/hello-ohos/Cargo.toml, examples/ohos/example-ohos-runner/Cargo.toml, examples/ohos/ohos-ffi-demo/Cargo.toml, examples/ohos/README.md

## 5. companion 同步、pin 与记录文档

- [x] 5.1 以 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4` 为基线比对 `../deps-tauri3/{tao,wry,openharmony-ability}`，生成改动文件清单（排除 `Cargo.lock`、`target/`、`.botgate-gate/`） — anchor: ../notes/ohos-setup.md
- [x] 5.2 经 `gh api` 将改动文件推送到 companion 仓 `ljy9812/dioxus-ohos-deps` 的 `main`（不改写历史、不 force push；含初始同步 commit `5790802a`、`cargo fmt` 增量 `11ea0deb` 与审查修复增量 `13cda3c0`），记录 commit 40 位 hash 与父 commit；验证远端改动文件与本地逐文件内容一致且无构建产物被推送 — anchor: ../notes/ohos-setup.md
- [x] 5.3 更新 `patches/upstream/tao-wry-ability.md`：scope 行 pin 更新为 tao `f667d9d3` / wry `2abf093` / openharmony-ability `2a74f81d`；末尾新增 r4 p3 小节记录新 pin、#54 已由上游解决（wry `drag_drop_overlay` 传递与 ArkTS `WebviewBuilder.ets` overlay）、#16/#17/#18/#25 修复摘要、companion commit、验证命令与实测结果；验证 grep 三 pin 与关键字 — anchor: patches/upstream/tao-wry-ability.md
- [x] 5.4 在 `../notes/ohos-setup.md` 末尾新增 `## P3 companion deps-tauri3 同步（r4，<日期>）`，记录 40 位 commit hash、改动文件清单、三个 pin 与排除项说明；验证 grep 40 位 hash 与文件清单 — anchor: ../notes/ohos-setup.md
- [x] 5.5 在 `../notes/manual-tests-ohos.md` 新增 `## 十九、P3 deps-tauri3 剩余修复与示例（ohos-adaptation-fixes-r4-p3）手动用例`：记录 #54 已解决、§6 八项核实结论、#56 subsecond dlopen 真机验证计划（步骤/预期/记录字段）、#16/#17/#18/#25/#8/#9 真机或设备项，全部标注「待真机验证」；验证章节标题存在且「待真机验证」出现不少于 5 次 — anchor: ../notes/manual-tests-ohos.md
- [x] 5.6 `[device]` 真机执行第十九章列出的 p3 项（#18 图标 API 22+ PC/2in1、#25 子窗口置顶、#16 drag_window、#17 delete_cookie/focus_parent、#8/#9 示例构建运行、#56 subsecond dlopen），回填设备型号/系统版本/日期/hilog 与结论，未执行项保持「待真机验证」，不得伪造 PASS — anchor: ../notes/manual-tests-ohos.md

## 6. 集成门控

- [x] 6.1 串行执行 deps 门控：`$env:LIB = "D:\xuqiu\dioxus-ohos\p3-host-stubs\target\host-stub-libs;$env:LIB"` 下 `cargo test -p tao --lib`、`cargo test -p wry --lib`；`cargo clippy -p tao -p wry --all-targets -- -D warnings`；`. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 后 `cargo check -p tao -p wry --lib --target aarch64-unknown-linux-ohos`；验证全部通过 — anchor: ../deps-tauri3/tao/src/ohos_pure.rs, ../deps-tauri3/wry/src/ohos_pure.rs
- [x] 6.2 执行主仓门控：`D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`（PASS: host check matrix）与 `cargo test -p example-ohos-runner --lib` 全绿；验证输出 — anchor: examples/ohos/example-ohos-runner/src/harness/report.rs
- [x] 6.3 产出增量覆盖率报告（deps 基线 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`）：宿主可插桩新增/修改生产行覆盖率 ≥80%，列明 `tao/src/platform_impl/ohos/**`、`wry/src/ohos/mod.rs`、设备 UT 与平台不可达分支；未达标则补 UT 或记录豁免理由 — anchor: ../deps-tauri3/tao/src/ohos_pure.rs, ../deps-tauri3/wry/src/ohos_pure.rs
- [x] 6.4 对照 design.md Test Design 表逐项确认 T1–T38 均有可追溯执行结果，确认无主仓 `packages/**` 改动与无个人绝对路径/签名材料进入仓库；验证 `git status`/`git diff --stat` — anchor: openspec/changes/ohos-adaptation-fixes-r4-p3/design.md

## Workflow follow-up

- PM 在 p1/p2/p3 全部提交后运行 `scripts/ohos/generate-patches.ps1` 重生成 patch series 并运行 `scripts/ohos/validate-patches.ps1` 全量校验（manifest + freshness + replay）。
- 确认 companion 仓 `ljy9812/dioxus-ohos-deps` 同步 commit 与 `notes/ohos-setup.md` 记录一致。
- 归档本 change 前确认全部 `[device]` 项状态如实（「待真机验证」不阻塞归档但需保留记录）。
