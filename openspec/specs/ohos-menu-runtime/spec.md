# ohos-menu-runtime Specification

## Purpose
TBD - created by archiving change ohos-capability-completion-p5. Update Purpose after archive.

## Requirements

### Requirement: 菜单模型到插件数据的映射

OHOS 菜单模型 SHALL 将菜单树转换为 `MenuItemData` 列表：嵌套子菜单、勾选项、图标项、预定义项、分隔符、加速键与 `AboutMetadata` 均按插件 wire 结构映射；无显式 id 的节点 MUST 使用 preorder ordinal 生成确定性的合成 id；菜单加速键 MUST 解析并归一化为 `ctrl+shift+alt+super+<key>` 形式。

#### Scenario: 嵌套子菜单与合成 id 映射

- **WHEN** 菜单包含一个文本为 `"File"` 的 `Submenu`，其下有两个条目（显式 id `"open"` 与无 id 子菜单）
- **THEN** 转换结果首项 `item_type` 为 `"submenu"`、`text` 为 `Some("File")`、`submenu_items` 包含两个子项，顶层子菜单 id 为 `__dioxus_submenu_0`，无 id 子菜单按 preorder ordinal 获得 `__dioxus_submenu_<ordinal>`

#### Scenario: 勾选/图标/加速键转换

- **WHEN** 将 `CheckMenuItem::with_id("autosave","Auto Save",true,true,Some("shift+ctrl+s"))` 与带 `with_icon(..)` 的 `MenuItem` 转换为 `MenuItemData`
- **THEN** 勾选项 `item_type == "check"` 且 `checked == Some(true)`；普通项无图标时 `item_type == "item"`、有图标时 `item_type == "icon"`；加速键字符串规范化为 `"ctrl+shift+s"`

#### Scenario: 预定义动作映射

- **WHEN** 分别转换每个 `PredefinedType` 变体构造的 `PredefinedMenuItem`
- **THEN** `PredefinedType::as_str()` 返回精确的插件字符串（`separator,copy,cut,paste,selectAll,undo,redo,minimize,maximize,fullscreen,recover,restore,destroyWindow,close,quit,about,hide,hideOthers,showAll,services,bringAllToFront,none`）；`Separator` 生成 `item_type == "separator"`，其他生成 `item_type == "predefined"` 且 `predefined_type` 对应；仅 `About` 且提供元数据时携带 `about_metadata`

### Requirement: OHOS 菜单运行时操作

OHOS 菜单运行时 SHALL 提供 `set_menubar`、`popup_menu`、`set_menubar_visible`、`menubar_visible`、`execute_predefined`，并在缺失桥接时返回 `BridgeUnavailable`、非法坐标返回 `InvalidPosition`；菜单事件 MUST 通过发送器转发到事件循环，测试钩子 MUST 仅在 `autotest + ohos` 下可用。

#### Scenario: 菜单栏设置与查询

- **WHEN** 在已挂载的 OHOS 窗口上调用 `set_menubar(&menu, &window)` 成功后在 `autotest` 构建调用 `query_menu_items()`
- **THEN** `query_menu_items()` 返回包含已设置菜单条目的 `Vec<MenuItemData>`，其 id 与菜单定义一致

#### Scenario: 弹窗坐标校验

- **WHEN** 以 `NaN` 或无穷大作为坐标调用 `popup_menu`
- **THEN** 返回 `Err(MenuError::InvalidPosition)`，且不向插件发送请求

#### Scenario: 菜单栏可见性

- **WHEN** 依次调用 `menubar_visible`、`set_menubar_visible(false)`、`menubar_visible`、`set_menubar_visible(true)`、`menubar_visible`
- **THEN** 结果为 `Ok(true)`、设置成功、`Ok(false)`、设置成功、`Ok(true)`

#### Scenario: 执行预定义动作

- **WHEN** 调用 `execute_predefined(PredefinedType::Undo, &window)`
- **THEN** 向插件发送 `action == "undo"` 且 `window_id` 为窗口 key 的预定义请求；失败时错误按分类映射

#### Scenario: 菜单错误分类

- **WHEN** 插件返回包含 `MenuBridgePlugin is not registered`、`No menu window '...'`、`Menu attachment was cancelled`、`Menu plugin rejected` 等文本的错误
- **THEN** 分别映射为 `MenuError::BridgeUnavailable`、`WindowUnavailable`、`NotReady`、`Plugin`，且各变体 Display 文案固定为设计约定字符串

#### Scenario: 模拟菜单点击事件到达

- **WHEN** 在 `autotest + ohos` 构建注册菜单事件处理器并调用 `simulate_menu_click("item")`
- **THEN** 事件循环收到 `UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick { menu_id: "item", .. })`，与真实插件点击共用同一转发通道

#### Scenario: 未注册时模拟点击报错

- **WHEN** 在菜单事件发送器尚未注册时调用 `simulate_menu_click`
- **THEN** 返回 `Err("menu event sender is not registered")`；通道断开时返回 `Err("menu event sender is disconnected")`

#### Scenario: 菜单钩子仅 autotest 存在

- **WHEN** 以不含 `autotest` feature 的 OHOS 目标编译桌面 crate
- **THEN** `simulate_menu_click`、`query_menu_items` 不存在于公共 API；`use_menu_event_handler` 仍可用

#### Scenario: 默认菜单与 Config 菜单覆盖

- **WHEN** 未配置菜单时读取默认菜单，或在 OHOS 上通过 `Config::with_menu` 提供自定义菜单
- **THEN** 默认菜单包含 Window 与 Edit 子菜单，debug 构建另含 `dioxus-toggle-dev-tools` 与 `dioxus-float-top` Help 项；自定义菜单在窗口创建时通过菜单栏初始化生效并替换默认菜单
