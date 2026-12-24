# Spec Delta: ohos-examples-feature-gating

## ADDED Requirements

### Requirement: 08-apis 示例平台支持说明与约定编译命令
`examples/08-apis` 的 `shortcut.rs`、`multiwindow.rs`、`notification.rs`、`ssr.rs` 与 6 个新挂载示例
SHALL 在 `//!` 文档说明桌面/OHOS/mobile 分支与 `dioxus::mobile` 差异，并写明约定 OHOS 编译命令
`cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example <name>`；
未挂载示例 SHALL 记录原因。

#### Scenario: 平台支持文档
- **WHEN** 检查 `shortcut.rs`、`multiwindow.rs`、`notification.rs`、`ssr.rs`、`file_upload.rs`、`logging.rs`、`on_visible.rs`、`read_size.rs`、`control_focus.rs`、`on_resize.rs` 的 `//!` 文档
- **THEN** 每个文件含 `OpenHarmony`（或 `OHOS`）、`--no-default-features --features mobile` 与 `aarch64-unknown-linux-ohos`

#### Scenario: 未挂载原因记录
- **WHEN** 检查 runner 文档/注释
- **THEN** 记录 `ssr`（非 UI）与 8 个 desktop-only 示例（`custom_html`、`window_event`、`window_focus`、`window_popup`、`window_zoom`、`overlay`、`video_stream`、`wgpu_child_window`）未挂载原因（`non-UI`/`desktop-only`）

### Requirement: 6 个可跨平台示例可被 runner 挂载
`file_upload.rs`、`logging.rs`、`on_visible.rs`、`read_size.rs`、`control_focus.rs`、`on_resize.rs`
SHALL 导出 `pub fn app`；runner SHALL 增加 `dioxus-html` workspace 依赖并挂载 6 示例模块与视图。

#### Scenario: 示例导出与挂载
- **WHEN** 运行 `ut_p4_examples_are_adapted_and_mounted`
- **THEN** 6 个模块可被 runner 引用、`catalog` 含对应项、`pub fn app` 存在；`ut_runner_has_34_unique_cases` 仍为 34

#### Scenario: OHOS 示例检查
- **WHEN** 以约定命令对 6 示例执行 OHOS target `cargo check`
- **THEN** 6 条命令均退出码 0
