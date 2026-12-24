# ohos-fork-menu Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 菜单后端初始化与幂等

muda OHOS 后端 SHALL 通过 `muda::set_ohos_app(app)` 从 `OpenHarmonyApp` 构造 `MenuClient`、注入菜单点击/打开事件 sender 并启动事件线程；同一活跃会话内重复调用 MUST 幂等（返回成功、不重建、不 panic）；会话关闭后再次调用 MUST 重建客户端；插件未注册或无活跃会话时 MUST 返回 `BridgeUnavailable` 分类错误且不写入初始化状态。muda MUST NOT 自行注册 bridge plugin，MUST NOT 创建第二个 `MenuClient`（通过 `muda::menu_client()` 共享克隆）。

#### Scenario: 首次调用绑定活跃客户端并注入事件 sender
- **WHEN** 调用方在 `MenuBridgePlugin` 已注册且 bridge 会话活跃后首次调用 `muda::set_ohos_app(app)`
- **THEN** 返回 `Ok(())`，`muda::menu_client()` 返回活跃客户端，菜单点击/打开事件被转发到 muda 事件线程

#### Scenario: 活跃会话内重复调用幂等
- **WHEN** 在已绑定活跃客户端的会话内再次调用 `muda::set_ohos_app(app)`
- **THEN** 记录告警并返回 `Ok(())`，既有客户端保持权威，不重建客户端、不重复注入 sender、不 panic

#### Scenario: 会话关闭后重新调用重建客户端
- **WHEN** bridge 会话因 `AbilityDestroyed` 关闭（`is_active() == false`）后再次调用 `muda::set_ohos_app(new_app)`
- **THEN** 返回 `Ok(())`，`muda::menu_client()` 返回绑定新会话的活跃客户端，事件 sender 重新注入

#### Scenario: 插件未注册时返回分类错误且不 panic
- **WHEN** `MenuBridgePlugin` 未注册或 bridge 会话未激活时调用 `muda::set_ohos_app(app)`
- **THEN** 返回 `Err(muda::Error::Ohos(OhosError::BridgeUnavailable(_)))`，不 panic，`muda::menu_client()` 仍返回 `BridgeUnavailable`

### Requirement: 菜单项映射到结构化 MenuItemData

muda SHALL 把菜单树映射为结构化 `MenuItemData`，包含 `id`、`item_type`（`item`/`submenu`/`predefined`/`check`/`icon`）、`text`、`enabled`、`accelerator`、`accelerator_display_only`、`predefined_type`（19 种字符串）、`checked`、`icon`（PNG 原始字节）、`native_icon`、`submenu_items`、`about_metadata` 全部字段；映射 MUST NOT 使用 JSON/base64。

#### Scenario: 普通菜单项字段映射
- **WHEN** 构造 `item` 类型菜单项（id `open`、文本 `Open`、启用、accelerator `Ctrl+O`）并转换为 `MenuItemData`
- **THEN** `id == "open"`、`item_type == "item"`、`text == Some("Open")`、`enabled == Some(true)`、`accelerator == Some("Ctrl+O")`、`accelerator_display_only == None`、`predefined_type == None`、`checked == None`、`icon == None`、`native_icon == None`、`submenu_items == None`、`about_metadata == None`

#### Scenario: 勾选项映射 checked
- **WHEN** 构造 `check` 类型菜单项并转换，分别传入 `checked = Some(true)`、`checked = None`，以及非 check 类型传入 `checked = Some(true)`
- **THEN** check 项分别得到 `item_type == "check"` 与 `checked == Some(true)` / `checked == Some(false)`；非 check 项 `checked == None`

#### Scenario: 子菜单递归映射
- **WHEN** 构造 `submenu` 项并携带一个 `item` 子项
- **THEN** `item_type == "submenu"`，`submenu_items` 含该子项且子项字段按规则映射

#### Scenario: 预定义项映射全部 19 种类型字符串
- **WHEN** 遍历全部 19 种预定义类型并转换
- **THEN** `predefined_type` 依次为 `separator`、`copy`、`cut`、`paste`、`selectAll`、`undo`、`redo`、`minimize`、`maximize`、`fullscreen`、`hide`、`hideOthers`、`showAll`、`close`、`quit`、`about`、`services`、`bringAllToFront`、`none`

#### Scenario: 图标项编码为 PNG 原始字节
- **WHEN** 构造携带 2×2 RGBA 图标的 `icon` 菜单项并转换
- **THEN** `item_type == "icon"`，`icon == Some(bytes)` 且 `bytes` 以 PNG 签名 `89 50 4E 47 0D 0A 1A 0A` 开头

#### Scenario: about 元数据仅附加到 about 预定义项
- **WHEN** 构造携带完整 `AboutMetadata`（含 `website_label`、`credits`）的 `about` 预定义项，以及携带 `AboutMetadata` 的 `copy` 预定义项
- **THEN** about 项的 `about_metadata` 含 `name`/`version`/`short_version`/`authors`/`comments`/`copyright`/`license`/`website` 且不含 `website_label`/`credits`；copy 项 `about_metadata == None`

#### Scenario: accelerator_display_only 默认 None
- **WHEN** 以任意 accelerator（`Ctrl+O`、`F5` 或 `None`）构造菜单项
- **THEN** `accelerator_display_only == None`（由插件侧执行加速键匹配）

### Requirement: 菜单操作校验与快照语义

muda SHALL 在派发前同步校验 `window_id` 与弹窗坐标、校验并编码图标；菜单 SHALL 采用快照语义：`popup` 与 `refresh_menubar` 每次发送当前菜单树快照，菜单修改后 MUST 重新调用才在界面生效。空菜单 `popup` MUST 不派发并返回成功；`refresh_menubar` MUST 允许空列表以清空 menubar；未初始化客户端时 MUST 返回 `BridgeUnavailable`。

#### Scenario: popup 空菜单不派发
- **WHEN** 对空 `Menu` 调用 `Menu::popup(x, y, window_id)`
- **THEN** 返回 `Ok(())`，不向 worker 派发 popup 请求

#### Scenario: window_id 校验
- **WHEN** 以 `window_id` 为 `"main"`、`"0"`、`"42"` 或 `""`、`"abc"`、`"-1"`、`"1.5"`、`"main2"` 调用 `popup`/`refresh_menubar`/`set_menubar_visible`
- **THEN** 合法值通过校验；非法值返回 `Err(Error::Ohos(OhosError::InvalidArgument(_)))` 且不派发

#### Scenario: 弹窗坐标校验
- **WHEN** 以 `x`/`y` 为 `Some(0.0)`、`None`、`Some(1.5)` 或 `NaN`、`Infinity`、`-Infinity` 调用 `Menu::popup`
- **THEN** 有限值与 `None` 通过校验；非有限值返回 `Err(Error::Ohos(OhosError::InvalidArgument(_)))` 且不派发

#### Scenario: 刷新 menubar 空列表允许清空
- **WHEN** 对空 `Menu` 调用 `Menu::refresh_menubar(window_id)`
- **THEN** 派发 `set_menubar` 请求且 `items` 为空列表（清空 menubar）

#### Scenario: 菜单修改后需重新 popup 或 refresh_menubar 生效
- **WHEN** 修改菜单项文本/启用/勾选/图标或增删项后未再次调用 `popup`/`refresh_menubar`
- **THEN** 界面不更新；再次调用后新快照被派发（快照语义在文档注释中明示）

#### Scenario: 未初始化客户端时菜单操作返回 BridgeUnavailable
- **WHEN** 在 `set_ohos_app` 成功之前或会话关闭后调用 `Menu::popup`/`Menu::refresh_menubar`/`set_menubar_visible`
- **THEN** 返回 `Err(Error::Ohos(OhosError::BridgeUnavailable(_)))`

### Requirement: 图标字节校验

muda SHALL 校验图标 RGBA 维度与字节长度并把图标编码为 PNG 原始字节；非法输入 MUST 返回 `InvalidIcon` 且不派发。

#### Scenario: 非法 RGBA 返回 InvalidIcon 且不派发
- **WHEN** 以长度 15 字节的 `2×2` 图标、零宽/零高图标或尺寸乘法溢出的图标调用菜单转换/`popup`
- **THEN** 返回 `Err(Error::Ohos(OhosError::InvalidIcon(_)))`，不向 worker 派发

#### Scenario: PNG 编码往返
- **WHEN** 以合法 3×2 RGBA 数据调用 `encode_icon_png`
- **THEN** 返回以 PNG 签名开头的字节，且 PNG 解码回 `(rgba, 3, 2)` 与输入一致

### Requirement: 菜单事件与预定义动作

muda SHALL 把插件 `MenuClickEvent` 转为 `MenuEvent`（已注册勾选项先翻转共享状态），并把 `MenuOpenEvent` 派发给 `set_menu_open_handler` 注册的 handler；无 handler 时 MUST 忽略打开事件。

#### Scenario: 点击事件触发 MenuEvent 并翻转已注册勾选项
- **WHEN** 收到 `MenuClickEvent { menu_id }`，其中 `menu_id` 为已注册勾选项
- **THEN** 该勾选项共享 `AtomicBool` 翻转一次，`MenuEvent` 只发送一次且 `id == MenuId::new(menu_id)`

#### Scenario: 菜单打开事件派发给已注册 handler
- **WHEN** 通过 `set_menu_open_handler(Some(handler))` 注册 handler 后收到 `MenuOpenEvent { window_id }`
- **THEN** handler 被调用一次且参数 `window_id` 与事件一致

#### Scenario: 无 handler 时忽略打开事件
- **WHEN** 未注册 handler（或注册 `None` 清除）时收到 `MenuOpenEvent`
- **THEN** 不调用任何用户代码，仅记录 debug 日志，不 panic

### Requirement: 菜单错误分类

muda OHOS 错误 MUST 归入 `OhosError` 的六类变体（`NotSupported`、`InvalidIcon`、`InvalidArgument`、`BridgeUnavailable`、`BridgeCallFailed`、`ChannelClosed`），且 `crate::Error::Ohos` 透明承载。

#### Scenario: 错误变体与 Display 前缀
- **WHEN** 构造每个 `OhosError` 变体并格式化
- **THEN** 显示文本分别包含 `operation not supported on OpenHarmony: `、`invalid icon: `、`invalid argument: `、`menu bridge unavailable: `、`menu bridge call failed: `、`menu bridge channel closed: ` 前缀
