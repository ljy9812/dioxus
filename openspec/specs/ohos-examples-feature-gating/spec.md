# ohos-examples-feature-gating Specification

## Purpose
约束 `examples/08-apis` 示例在 OHOS `--no-default-features --features mobile` 构建下的编译门控与 fallback，使 13 个示例均可被 dx OHOS 构建，同时保持桌面默认构建与示例运行时行为不变。

## Requirements

### Requirement: 示例 feature 声明与门控
根 `Cargo.toml` 的 08-apis 示例 MUST NOT 使用 `required-features = ["desktop"]` 或 `["gpu", "desktop"]`；仅需 desktop 能力的示例 SHALL 用 crate feature `desktop`（`wgpu_child_window` 用 `all(feature = "desktop", feature = "gpu")`）门控其实现，并在未启用时提供打印明确提示的 fallback `main`。

#### Scenario: 根声明无 required-features
- **WHEN** 检查根 `Cargo.toml` 的 13 个 08-apis 示例声明
- **THEN** 均不含 `required-features`，其他示例声明保持不变

#### Scenario: OHOS mobile 构建全部示例
- **WHEN** 对 13 个示例逐一执行 `cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos`
- **THEN** 13/13 成功

#### Scenario: 桌面默认构建保持
- **WHEN** 执行 12 个示例的 `cargo check --example <name>` 与 `cargo check --features gpu --example wgpu_child_window`
- **THEN** 13/13 成功

### Requirement: OHOS 可用示例的 mobile 分支
`custom_menu`、`multiwindow`、`multiwindow_with_tray_icon`、`notification`、`shortcut` SHALL 在 `target_env = "ohos"` 且仅启用 `mobile` feature 时编译并使用 `dioxus::mobile` 平台分支；非 OHOS 分支行为 SHALL 保持不变。

#### Scenario: custom_menu OHOS mobile
- **WHEN** 在 OHOS 目标以仅 `mobile` feature 编译 `custom_menu`
- **THEN** 编译成功且入口使用 `LaunchBuilder::mobile()`

#### Scenario: 其余 OHOS 可用示例
- **WHEN** 在 OHOS 目标以仅 `mobile` feature 编译 `multiwindow`、`multiwindow_with_tray_icon`、`notification`、`shortcut`
- **THEN** 4 个示例均编译成功

### Requirement: desktop-only 示例 fallback
8 个仅桌面示例在未启用所需 feature 时 SHALL 编译为 fallback `main`，向 stderr 打印含示例名与所需 feature 的提示后返回，MUST NOT 编译失败或 panic；启用 feature 时 SHALL 保持既有桌面实现。

#### Scenario: 无 desktop feature 编译 fallback
- **WHEN** 在 OHOS 目标以仅 `mobile` feature 编译 8 个 desktop-only 示例
- **THEN** 8 个示例均编译成功且不引用 `dioxus::desktop`

#### Scenario: fallback 提示内容
- **WHEN** 运行未启用 feature 的 fallback 二进制（如 `cargo run --no-default-features --example window_popup`）
- **THEN** 退出码为 0，stderr 含示例名与 `requires the \`desktop\` feature`；`wgpu_child_window` 的提示同时含 `desktop` 与 `gpu`

### Requirement: 08-apis 配置漂移说明与占位示例文档
根 `Cargo.toml` SHALL 以注释说明 08-apis 示例不设 `required-features` 的原因、`default = ["desktop"]` 下裸 cargo 的回落风险与 OHOS 正确命令；8 个 desktop-only 占位示例 SHALL 在模块文档说明仅桌面可用、非桌面构建打印 fallback 提示且未挂载到 `example-ohos-runner`；示例行为与 feature 声明 MUST NOT 改变。

#### Scenario: 根 Cargo.toml 注释说明配置漂移
- **WHEN** 检查根 `Cargo.toml` 中 `[features]` 上方新增的连续 `#` 注释块与 08-apis `[[example]]` 段首新增的连续 `#` 注释块，并执行 `cargo metadata --no-deps`
- **THEN** 两处新增注释块合起来含 `default = ["desktop"]`、`--no-default-features --features mobile`、`required-features` 与 `裸 cargo`；26 个 08-apis 示例仍不含 `required-features`；`cargo metadata` 成功

#### Scenario: 占位示例模块文档说明平台支持
- **WHEN** 检查 `examples/08-apis/{custom_html,window_event,window_focus,window_popup,window_zoom,overlay,video_stream,wgpu_child_window}.rs` 的 `//!` 文档
- **THEN** 每个文件文档含 `desktop`、`OpenHarmony`（或 `OHOS`）与 `example-ohos-runner` 说明；`wgpu_child_window` 同时含 `gpu`

#### Scenario: 占位行为与 fallback 提示不变
- **WHEN** 运行 `cargo run --no-default-features --example window_popup` 并执行 `cargo check --no-default-features --features mobile --example wgpu_child_window --target aarch64-unknown-linux-ohos`
- **THEN** 运行退出码为 0 且 stderr 仍含 ``window_popup example requires the `desktop` feature``，OHOS 目标检查成功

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
