# ohos-menu-tray Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p2. Update Purpose after archive.

## Requirements

### Requirement: 菜单暴露 popup_commands 与 popup_menubar
OHOS 菜单模块 SHALL 暴露 `popup_commands(window, items, x, y, restore_focus_id)` 与 `popup_menubar(window, menu_name, x, y, restore_focus_id)`，调用 plugin-menu 的 `popup_commands`/`popup_menubar` 并返回 `Result<(), MenuError>`；校验规则 SHALL 与 plugin 一致。

#### Scenario: 命令菜单校验
- **WHEN** 校验空 items、129 项、重复 id、空白 text、负坐标、NaN 坐标或空白 restore_focus_id
- **THEN** 所有非法输入均返回 `MenuError::Plugin("Invalid command menu window, items or position")`
- **AND** 合法输入返回 `Ok(())`

#### Scenario: 应用菜单校验
- **WHEN** 校验空 window_id、NaN 坐标或空白 restore_focus_id
- **THEN** 所有非法输入均返回 `MenuError::Plugin("Invalid application menu window, position or focus target")`
- **AND** 合法输入返回 `Ok(())`

### Requirement: 菜单模型与 muda 一致性
OHOS 菜单模型 SHALL 支持 `accelerator_display_only` 字段及 `with_accelerator_display_only`/`set_accelerator_display_only`，并提供 `set_text`/`set_enabled`/`set_accelerator`（`CheckMenuItem` 额外 `set_checked`，`Submenu` `set_text`/`set_enabled`）；`DioxusMenuIcon = ()` SHALL 文档化其占位语义。

#### Scenario: accelerator_display_only 传播
- **WHEN** `MenuItem::with_id(...)` 后查询 `accelerator_display_only`
- **THEN** 为 `None`
- **AND** `with_accelerator_display_only(true)` 后为 `Some(true)` 并传播到 `MenuItemData`
- **AND** setter 更新文本、启用状态、选中状态与 accelerator 字段

### Requirement: 托盘未知点击类型不静默丢弃
OHOS 托盘点击类型映射 SHALL 返回 `TrayIconEvent::Unknown(String)` 而不是 `None`，事件线程 SHALL 转发未知类型；`builtin_tray_click_action` 对 `Unknown` 返回 `None`；`DioxusTray`/`DioxusTrayIcon`/`DioxusTrayMenu` 占位类型 SHALL 文档化。

#### Scenario: 点击类型映射
- **WHEN** 映射 `"leftClick"`、`"rightClick"`、`"middleClick"`、`""`
- **THEN** 分别为 `LeftClick`、`RightClick`、`Unknown("middleClick")`、`Unknown("")`
- **AND** `builtin_tray_click_action(Unknown("middleClick"), true)` 返回 `None`
