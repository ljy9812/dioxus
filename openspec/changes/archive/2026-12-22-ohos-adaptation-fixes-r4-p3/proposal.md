# Proposal

## Why

`ohos-adaptation-gap-audit.md` 在 r4 同步后的基线上仍列出 Phase 3 归属的缺口：`deps-tauri3`
中 tao/wry 的 4 条降级 API 仍静默 no-op 或仅 warn（#16/#17/#18/#25）；根 `Cargo.toml` 的
`required-features = ["desktop"]` 与 dx OHOS 的 `--no-default-features --features mobile` 冲突，
导致示例在 OHOS 构建失败（#8）；`multiwindow_with_tray_icon` 未对齐多窗口示例的 label/等待
语义（#9）；`examples/ohos/*/Cargo.toml` 的仓外路径依赖缺少布局说明（#68）；runner 报告清空
错误被吞（#92）。同时 r4 上游同步已解决 #54，需把新 pin 与同步结果落入 companion 仓和记录
文档。

## What Changes

- **tao OHOS（#16/#18/#25）**：`drag_window` 返回显式 `Err(NotSupported)`；`set_window_icon`
  与创建期 `window_icon` 经 plugin-window 的 `set-window-icon` 下发 `WindowIconRequest`
  （API 22+ PC/2in1 UIAbility 窗口，`None` 恢复打包 Ability 图标），不满足条件时跳过并
  记录明确告警；`set_always_on_top` 对 SubWindow-kind 窗口记录 `error` 并跳过派发且不修改
  意图位（UIAbility 窗口保持既有派发）。
- **wry OHOS（#17）**：`delete_cookie` 与 `focus_parent` 返回带固定消息的
  `Error::OpenHarmonyWebviewError`，不再 no-op 返回 `Ok(())`；同步更新 `wry/src/lib.rs` 文档。
- **示例（#8/#9）**：移除根 `Cargo.toml` 中 13 个 08-apis 示例的 `required-features`；8 个
  desktop-only 示例用 feature 门控 + 明确提示的 fallback `main`，5 个 OHOS 可用示例保持
  OHOS/desktop 分支；`multiwindow_with_tray_icon.rs` 对齐 `multiwindow.rs` 的递增 label 与
  `pending.resolve().await`。
- **examples 卫生（#68/#92）**：`examples/ohos/*/Cargo.toml` 与 `examples/ohos/README.md`
  说明 `deps-tauri3` 同级布局；`ReportWriter::start` 清空 NDJSON 失败通过 `hilog::warn` 记录。
- **同步与记录**：把同步后并含本轮修复的 `deps-tauri3` 推送到 companion 仓
  `ljy9812/dioxus-ohos-deps`；更新 `patches/upstream/tao-wry-ability.md` 的 pin（tao
  `f667d9d3` / wry `2abf093` / openharmony-ability `2a74f81d`）；`notes/ohos-setup.md` 记录
  companion commit；`notes/manual-tests-ohos.md` 新增第十九章记录 #54 已解决、§6 核实结论、
  #56 真机验证计划（标注「待真机验证」）与 p3 真机项。

## Capabilities

### New Capabilities
- `ohos-examples-feature-gating`: 08-apis 示例在无 `desktop` feature 的 OHOS mobile 构建下的
  编译门控、fallback 行为与桌面构建保持。
- `ohos-example-runner-report`: `example-ohos-runner` 报告文件清空失败的可观测告警语义。

### Modified Capabilities
- `ohos-deps-tao-windowing`: #16 `drag_window` 显式 NotSupported、#18 窗口图标下发/跳过规则、
  #25 子窗口置顶显式降级。
- `ohos-deps-webview`: #17 `delete_cookie`/`focus_parent` 显式错误。
- `ohos-webview-capabilities`: `delete_cookie` 不再是 no-op，改为明确错误且不纳入设备自动验证。
- `ohos-multi-window`: `multiwindow_with_tray_icon` 示例消费 `PendingDesktopContext` 与递增 label。
- `ohos-workspace-docs`: `examples/ohos/*` 仓外 `deps-tauri3` 路径依赖布局说明。
- `ohos-deps-sync-records`: r4 p3 的 pin/companion/手动测试章节记录要求。

## Impact

- 代码范围：`deps-tauri3/{tao,wry}/src/**`（含 `ohos_pure.rs` 与文档注释）、
  `examples/08-apis/*.rs`（13 个示例）、根 `Cargo.toml`（仅 `[[example]]` 声明）、
  `examples/ohos/*/Cargo.toml` 与 `examples/ohos/README.md`、
  `examples/ohos/example-ohos-runner/src/harness/report.rs`、`patches/upstream/tao-wry-ability.md`；
  仓外 `notes/{ohos-setup.md,manual-tests-ohos.md}` 与 companion 仓 `ljy9812/dioxus-ohos-deps`。
- 不改主仓 `packages/**`；保持 `deps-tauri3` 公开签名兼容（`set_window_icon` 与
  `set_always_on_top` 签名仍为 `()`，`drag_window` 仍返回 `Result<(), ExternalError>`，
  wry `delete_cookie`/`focus_parent` 仍返回 `Result<()>`）；主仓 `scripts/host-check.ps1`
  与 deps 各 crate host 测试为验收门。
- 真机/平台限制项（API 22+ PC/2in1 图标、API 14+ 置顶、#56 subsecond dlopen）如实标注
  「待真机验证」，不伪造 PASS。
