# Spec Delta: ohos-multi-window

## ADDED Requirements

### Requirement: 托盘多窗口示例消费 PendingDesktopContext
`examples/08-apis/multiwindow_with_tray_icon.rs` 在 OHOS 上创建弹出窗口 SHALL 为每次新建窗口分配递增唯一 label（`with_ohos_window_label`，形如 `multiwindow-tray-N`，N 从 1 开始），并 SHALL 等待 `PendingDesktopContext::resolve().await`、失败记录 `warn`，MUST NOT 直接丢弃返回值；非 OHOS 行为 SHALL 保持不变。

#### Scenario: OHOS 递增 label
- **WHEN** 在 OHOS 上连续点击 New Window 两次
- **THEN** 两次配置的窗口 label 分别为 `multiwindow-tray-1` 与 `multiwindow-tray-2`

#### Scenario: 示例等待窗口创建结果
- **WHEN** 检查示例的 `new_window` 调用并执行 OHOS 构建
- **THEN** 返回值经 `resolve().await` 处理，`Err` 路径记录 `warn`；示例在 OHOS `--no-default-features --features mobile` 下 `cargo check` 通过
