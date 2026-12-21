# Spec Delta

## ADDED Requirements

### Requirement: Runner 默认构建 skip 原因与文案准确

Runner 的 `menu.simulate_click` 与 `tray.add` 在未启用 `autotest` feature 的 OHOS 构建中 SHALL
返回明确说明需要 `autotest` feature 的 skip 原因，非 OHOS 构建 SHALL 说明需要 OHOS；
`menu.visible` 的真实实现以 `target_env = "ohos"` 门控（无 `autotest` 门控），仅非 OHOS 构建
SHALL 返回需要 OHOS 的 skip 原因；release 安全门控 MUST 保留（不得在默认构建暴露相关符号或
`autotest` feature）；Manual 面板与通知示例 SHALL 区分「非 OHOS」与「OHOS 缺少平台 feature」
两种不可用原因。

#### Scenario: menu/tray skip 原因区分平台与 feature

- **WHEN** 调用 `menu_simulate_click_skip_reason` 与 `tray_add_skip_reason` 的 `(is_ohos, autotest)` 组合 `(false, false)`、`(true, false)`、`(true, true)`，并调用 `menu_visible_skip_reason(is_ohos)` 的 `false` 与 `true`
- **THEN** `menu.simulate_click` 依次为 `menu.simulate_click requires OHOS`、`menu.simulate_click requires the autotest feature`、空字符串；`tray.add` 依次为 `tray.add requires OHOS`、`tray.add requires the autotest feature`、空字符串；`menu.visible` 依次为 `menu.visible requires OHOS`、空字符串；真实实现门控保留（menu/tray hook 为 `cfg(all(target_env = "ohos", feature = "autotest"))`）

#### Scenario: Manual 面板不可用文案

- **WHEN** 调用 `manual_panel_unavailable_message` 传入非 OHOS 与 OHOS 缺平台 feature
- **THEN** 非 OHOS 文案为 `Manual panel is only available on OHOS device builds.`；OHOS 缺 feature 文案包含 `unavailable`、`mobile`、`desktop`，不出现「非 OHOS 构建」误导；OHOS 且启用平台 feature 时返回空字符串

#### Scenario: 通知示例不可用文案

- **WHEN** 调用 `notification_unavailable_message` 传入非 OHOS 与 OHOS
- **THEN** 非 OHOS 文案为 `System notifications are only available on OpenHarmony.`；OHOS 文案包含 `unavailable`、`mobile` 与 `desktop`
