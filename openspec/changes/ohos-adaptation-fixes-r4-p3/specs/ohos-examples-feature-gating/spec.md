# Spec Delta: ohos-examples-feature-gating

## Purpose

约束 `examples/08-apis` 示例在 OHOS `--no-default-features --features mobile` 构建下的编译门控与 fallback，使 13 个示例均可被 dx OHOS 构建，同时保持桌面默认构建与示例运行时行为不变。

## ADDED Requirements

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
