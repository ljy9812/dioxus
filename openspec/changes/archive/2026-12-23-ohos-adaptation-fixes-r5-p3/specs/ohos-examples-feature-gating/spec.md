# Spec Delta: ohos-examples-feature-gating

## ADDED Requirements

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
