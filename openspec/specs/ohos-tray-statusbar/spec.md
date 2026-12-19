# ohos-tray-statusbar Specification

## Purpose
TBD - created by archiving change ohos-capability-completion-p5. Update Purpose after archive.

## Requirements

### Requirement: 状态栏托盘模型与校验

OHOS 托盘 SHALL 提供图标、快捷操作、菜单动作、菜单项/子菜单项、选项、托盘项与添加载荷模型，其字段类型 MUST 与 plugin-statusbar 结构一致（`TrayQuickOperation.loading_status: Option<bool>`、`TrayMenuItemOptions.selected: Option<bool>`、`TrayMenuItem.menu_code: Option<String>`、`TrayMenuItem.action: Option<TrayMenuAction>`、`TraySubMenuItem.sub_title: String`/`menu_code: Option<String>`/`action: TrayMenuAction`）；在调用插件前 MUST 完成图标尺寸/RGBA 长度、UTF-16 提示长度与菜单图标 RGBA 校验，并以固定文案返回 `TrayError::InvalidInput`；错误分类 MUST 将插件错误映射为稳定的 `TrayError` 变体。

#### Scenario: 图标校验与固定错误

- **WHEN** 使用 `size == 0`、白黑 RGBA 均为空、或 RGBA 长度不等于 `size * size * 4` 的 `TrayIconImage` 执行校验
- **THEN** 分别返回 `InvalidInput("tray icon size must be positive")`、`InvalidInput("tray icon requires white or black RGBA data")`、`InvalidInput("tray icon RGBA length must equal size * size * 4")`

#### Scenario: 悬停提示 UTF-16 限制

- **WHEN** 设置 128 个 UTF-16 码元、129 个 UTF-16 码元或空字符串的 `hover_tips` 并校验/构建载荷
- **THEN** 128 码元通过；129 码元返回 `InvalidInput("tray hover tips must be at most 128 UTF-16 code units")`；空字符串通过校验且载荷中 `hover_tips` 为 `None`

#### Scenario: 添加载荷与默认快捷操作

- **WHEN** 以 `TrayItem::new(valid_icon)` 构建载荷（未显式设置快捷操作）
- **THEN** 载荷中 `ability_name == "EntryAbility"`、`title == "App"`、`height == 200`、`module_name == Some("entry")`、`loading_status == None`（`Option<bool>`），菜单项到插件字段的映射为 `title→title`、`menu_code→menu_code`、`submenu→sub_menu`、`action→menu_action`、`options→options`、`sub_title→sub_title`

#### Scenario: 菜单图标选项校验

- **WHEN** 菜单项或子菜单项的 `icon_rgba` 提供数据且未指定宽高或指定宽高不匹配 `width * height * 4`
- **THEN** 宽高默认 24，不匹配时返回 `InvalidInput("tray menu item icon RGBA length must equal width * height * 4")`；`selected: Option<bool>` 原样映射

#### Scenario: 添加查询移除

- **WHEN** 在 `autotest + ohos` 构建且设备支持时调用 `trayicon::add(item)`、`query_statusbar_items()`、`trayicon::remove()`、再次查询
- **THEN** 首次查询返回 1 项且图标/尺寸/提示与输入一致，移除后查询返回空列表

#### Scenario: 更新图标菜单提示与预定义动作

- **WHEN** 调用 `update_icon`、`update_menu`、`update_tips`、`execute_predefined`
- **THEN** 请求字段分别映射为插件的 `update-icon`、`update-menu-items`、`update-tips`、`execute-predefined` 载荷；空提示清除 shadow 提示；预定义动作 `action` 为对应 `PredefinedType::as_str()`，失败错误按分类返回

#### Scenario: 状态栏错误分类

- **WHEN** 插件返回包含 `requires API level 14+ (current: <n>)`、能力不支持文本、ownership 文本、session 文本或拒绝操作文本的错误
- **THEN** 分别映射为 `ApiTooLow{current:Some(n)}`、`Unsupported`、`Ownership`、`Session`、`Plugin`，解析不到当前 API 时为 `ApiTooLow{current:None}`

#### Scenario: 插件拒绝错误展示

- **WHEN** 格式化每个 `TrayError` 变体
- **THEN** Display 输出精确等于设计的固定文案（如 `"invalid tray item: {msg}"`、`"status bar requires API level 14+ (current: {n})"`、`"the OHOS status bar bridge is not initialized"` 等）

### Requirement: 状态栏托盘事件与窗口行为

OHOS 托盘运行时 SHALL 订阅状态栏事件并将图标/菜单点击转换为 `TrayIconEvent`/`TrayMenuEvent` 后经事件循环分发；SHALL 提供 `use_tray_icon_event_handler`/`use_tray_menu_event_handler`；左键在 `tray_icon_show_window_on_click` 为真时 MUST 显示并聚焦所有窗口。

#### Scenario: 图标点击事件映射

- **WHEN** 状态栏事件订阅收到 `IconClick{click_type:"leftClick"}`、`"rightClick"` 或未知类型
- **THEN** 分别转换为 `TrayIconEvent::LeftClick`、`RightClick` 并发送 `UserWindowEvent::OhosTrayIconEvent`；未知类型仅记录日志并丢弃

#### Scenario: 菜单点击事件映射

- **WHEN** 状态栏事件订阅收到 `MenuClick{menu_code:"actions"}`
- **THEN** 转换为 `TrayMenuEvent{menu_code:"actions"}` 并发送 `UserWindowEvent::OhosTrayMenuEvent`

#### Scenario: 托盘左键显示窗口

- **WHEN** 应用收到 `TrayIconEvent::LeftClick` 且 `tray_icon_show_window_on_click` 为真（或收到 `RightClick`）
- **THEN** 前者对所有窗口调用 `set_visible(true)` 与 `set_focus()`；后者不改变窗口状态

#### Scenario: 托盘事件钩子分发

- **WHEN** 组件注册 `use_tray_icon_event_handler` 与 `use_tray_menu_event_handler` 后分别产生图标与菜单事件
- **THEN** 对应 handler 仅收到各自类型的事件，事件在各 tick 中交付
