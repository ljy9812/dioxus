# ohos-fork-tray Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 状态栏后端初始化与幂等

tray-icon OHOS 后端 SHALL 通过 `tray_icon::set_ohos_app(app) -> Result<()>` 从 `OpenHarmonyApp` 构造 `StatusBarClient`、注入状态栏事件 sender 并启动事件转发线程；同一活跃会话内重复调用 MUST 幂等（返回成功、不重建、不 panic）；会话关闭后再次调用 MUST 重建客户端；插件未注册时 MUST 返回 `BridgeUnavailable`。tray-icon MUST NOT 注册任何 bridge plugin，MUST NOT 创建 `MenuClient`（通过 `tray_icon::statusbar_client()` 共享克隆）。

#### Scenario: 首次调用绑定活跃客户端并注入事件 sender
- **WHEN** 调用方在 `StatusBarBridgePlugin` 已注册且 bridge 会话活跃后首次调用 `tray_icon::set_ohos_app(app)`
- **THEN** 返回 `Ok(())`，`tray_icon::statusbar_client()` 返回活跃客户端，状态栏点击事件被转发到 tray-icon 事件线程

#### Scenario: 活跃会话内重复调用幂等
- **WHEN** 在已绑定活跃客户端的会话内再次调用 `tray_icon::set_ohos_app(app)`
- **THEN** 记录告警并返回 `Ok(())`，既有客户端保持权威，不重建、不 panic

#### Scenario: 会话关闭后重新调用重建客户端
- **WHEN** bridge 会话因 `AbilityDestroyed` 关闭（`is_active() == false`）后再次调用 `tray_icon::set_ohos_app(new_app)`
- **THEN** 返回 `Ok(())`，`tray_icon::statusbar_client()` 返回绑定新会话的活跃客户端，事件 sender 重新注入

#### Scenario: 插件未注册返回 BridgeUnavailable
- **WHEN** `StatusBarBridgePlugin` 未注册或会话未激活时调用 `tray_icon::set_ohos_app(app)`
- **THEN** 返回 `Err(Error::Ohos(TrayOhosError::BridgeUnavailable(_)))`，不 panic

#### Scenario: 不注册插件且不创建 MenuClient
- **WHEN** 审查 `tray_icon::set_ohos_app` 实现
- **THEN** 实现中不调用 `register_plugin`、不调用 `MenuClient::new`、不调用 `muda::set_ohos_app`

### Requirement: 托盘图标 white/black 映射与尺寸

tray-icon SHALL 把 RGBA 图标映射为 `StatusBarIcon { white, black, size }`：模板模式生成白色/黑色单色双图（alpha 阈值 128），非模板模式 white 与 black 为同一缩放图；`size = min(width, height, 256)` 且按最近邻缩放；非法 RGBA MUST 返回 `InvalidIcon`；`set_icon(None)` MUST 返回 `NotSupported` 并保留现有图标与属性。

#### Scenario: 模板图标生成白色/黑色单色双图
- **WHEN** 以 `is_template = true` 转换 2×2 RGBA 图标（含 alpha 255、128、127、0 像素）
- **THEN** `size == 2`，`white` 中 alpha ≥ 128 的像素为 `[255,255,255,255]`、alpha < 128 为 `[0,0,0,0]`，`black` 中 alpha ≥ 128 为 `[0,0,0,255]`、alpha < 128 为 `[0,0,0,0]`，且 `white != black`

#### Scenario: 非模板图标 white/black 相同
- **WHEN** 以 `is_template = false` 转换 2×2 RGBA 图标
- **THEN** `white == black == Some(缩放后的 RGBA)`，`size == 2`

#### Scenario: 尺寸取最短边并封顶 256 最近邻缩放
- **WHEN** 转换 300×300 图标、48×32 图标、4×2 图标
- **THEN** 依次得到 `size == 256`（输出 `256*256*4` 字节）、`size == 32`（输出 `32*32*4` 字节）、`size == 2`（输出 `2*2*4` 字节，按最近邻 `src_x = dst_x * 4 / 2`、`src_y = dst_y * 2 / 2` 采样原第 0 与第 2 列，两行各取 `[p0, p2]`）

#### Scenario: 非法 RGBA 返回 InvalidIcon
- **WHEN** 以长度不匹配（15 字节对 2×2）、零宽或零高调用图标转换或 `build_add_request`
- **THEN** 返回 `Err(TrayOhosError::InvalidIcon(_))`

#### Scenario: set_icon(None) 返回 NotSupported 且保留现有图标
- **WHEN** 调用 `TrayIcon::set_icon(None)`
- **THEN** 返回 `Err(Error::Ohos(TrayOhosError::NotSupported(_)))`，不派发 `update_icon`，`attrs.icon` 与 `attrs.icon_is_template` 保持不变

### Requirement: 托盘菜单转换为结构化 StatusBarMenuItem

tray-icon SHALL 把菜单树转换为结构化分组 `StatusBarMenuItem`（不使用 JSON）：分隔符拆组、菜单码按访问顺序重映射为 `"0","1",...` 并返回 `flat_ids`、剥离助记符、子菜单降级为一级（嵌套子菜单变叶子并告警一次）、子项 PNG 图标解码为 RGBA options（失败告警并省略图标）、收集预定义与 about 元数据；禁用项被检测并告警一次；`set_menu(None)` 清空菜单。

#### Scenario: 分隔符拆组
- **WHEN** 转换 `[item a, separator, item b, item c, separator, item d]`
- **THEN** 得到 3 组，组内 id 依次为 `["a"]`、`["b","c"]`、`["d"]`；首尾或连续分隔符不产生空组

#### Scenario: 菜单码重映射为顺序序号
- **WHEN** 对含 3 个顶层项（id `a,b,c`）的组或含父项与两个子项的组调用 `remap_menu_codes_to_indices`
- **THEN** 顶层项 `menu_code` 与 `menu_action.menu_code` 依次为 `Some("0")`/`Some("1")`/`Some("2")`，`flat_ids == ["a","b","c"]`；含子项时按访问顺序（父、子、子）编号；空 groups 返回空 `flat_ids`

#### Scenario: 助记符剥离
- **WHEN** 对 `"&File"`、`"Save && Exit"`、`"Open"` 调用 `strip_mnemonics`
- **THEN** 分别得到 `"File"`、`"Save & Exit"`、`"Open"`

#### Scenario: 嵌套子菜单降级为叶子
- **WHEN** 转换含二级嵌套子菜单（`Outer` → `Inner` → `deep`）的菜单
- **THEN** `Inner` 成为 `PureStatusBarSubMenuItem` 叶子（`sub_title == "Inner"`、`menu_code == Some("inner")`、`menu_action.menu_code == Some("inner")`、`options == None`），`deep` 被丢弃，且 `menu_has_nested_submenu` 返回 `true`

#### Scenario: 禁用项被检测并告警一次
- **WHEN** 菜单含 `enabled = Some(false)` 的非分隔符项，或仅含 `enabled = Some(false)` 的分隔符
- **THEN** 前者 `menu_has_disabled_items == true`，后者 `false`

#### Scenario: 子项 PNG 图标解码为 RGBA options
- **WHEN** 转换携带合法 PNG 字节的 `icon` 子项，以及携带非法 PNG 字节的 `icon` 子项
- **THEN** 合法 PNG 得到 `options == Some(PureStatusBarMenuItemOptions { selected: None, icon_rgba: Some(rgba), icon_width: Some(w), icon_height: Some(h) })`（RGB PNG 每像素补 alpha 255）；非法 PNG 得到 `options == None` 并记录告警，不 panic

#### Scenario: 预定义项收集为元数据映射
- **WHEN** 对含 `quit`、`separator`、`about`（带 about_metadata）与子菜单内 `copy` 预定义项的菜单调用 `collect_menu_metadata`
- **THEN** `predefined_map` 为 `{"q":"quit","a":"about","c":"copy"}`（不含 separator），`about_metadata` 为 `{"a": meta}`

#### Scenario: set_menu(None) 清空菜单
- **WHEN** 调用 `TrayIcon::set_menu(None)`
- **THEN** 派发 `update_menu` 且 `menu_groups == vec![]`，元数据映射与 `flat_ids` 清空

#### Scenario: 空菜单不产生分组
- **WHEN** 对空列表或仅分隔符列表调用 `split_menu_groups`
- **THEN** 返回空 `Vec`

### Requirement: hover tips 校验

tray-icon SHALL 按 UTF-16 码元数校验 tooltip：≤128 允许，>128 MUST 返回 `InvalidArgument`；空串 MUST 归一为 `None` 且不派发 `update_tips`。

#### Scenario: UTF-16 128 单元允许、129 拒绝
- **WHEN** 以 128 个 `'a'`、129 个 `'a'`、64 个 `'😀'`、65 个 `'😀'`、空串调用 `validate_hover_tips`
- **THEN** 128 个 `'a'` 与 64 个 `'😀'` 返回 `Ok(())`；129 个 `'a'` 与 65 个 `'😀'` 返回 `Err(TrayOhosError::InvalidArgument(_))`；空串返回 `Ok(())` 且调用方不派发 `update_tips`

### Requirement: 托盘事件与预定义动作

tray-icon SHALL 把 `StatusBarClickEvent::IconClick` 转为 `TrayIconEvent::Click`（`rightClick` → `MouseButton::Right`，其他 → `Left`，坐标 `(0.0,0.0)`，`button_state = Up`）；把 `MenuClick` 菜单码回查原始 id 后分派：预定义项按 `Execute`/`WarnNoOp`/`Ignore` 分类，check 项翻转 muda 共享状态并结构化重建菜单，普通项发送 `MenuEvent`。

#### Scenario: 图标点击映射按钮与默认值
- **WHEN** 以 `leftClick`、`rightClick`、`middleClick`、空串调用图标点击映射
- **THEN** `rightClick` 得 `MouseButton::Right`，其余得 `MouseButton::Left`；事件为 `TrayIconEvent::Click { id, position: (0.0, 0.0), rect: Rect::default(), button, button_state: MouseButtonState::Up }`

#### Scenario: 菜单码回查原始 id
- **WHEN** `flat_ids == ["a","b"]` 时以 `"0"`、`"1"`、`"2"`、`"x"` 调用 `translate_menu_code`，以及 `flat_ids` 为空时以 `"0"` 调用
- **THEN** 分别得到 `"a"`、`"b"`、`"2"`、`"x"`，空映射得到 `"0"`

#### Scenario: 预定义动作分类执行/告警/忽略
- **WHEN** 对预定义类型字符串调用 `predefined_action_kind`
- **THEN** `minimize`、`hide`、`maximize`、`close`、`fullscreen`、`about`、`quit`、`copy`、`cut`、`paste`、`selectAll`、`undo`、`redo`、`showAll`、`bringAllToFront` 返回 `Execute`；`hideOthers`、`services` 返回 `WarnNoOp`；`separator`、`none`、未知值返回 `Ignore`

#### Scenario: check 项点击结构化重建菜单
- **WHEN** 状态栏菜单点击命中已注册 check 项
- **THEN** muda 共享状态翻转，tray-icon 用结构化菜单克隆把对应项 `options.selected` 置为新状态、重映射菜单码并派发 `update_menu`，不使用 JSON

### Requirement: 单托盘守卫

tray-icon SHALL 在已存在可见托盘时拒绝创建第二个托盘，返回 `NotSupported`。

#### Scenario: 第二个托盘创建返回 NotSupported
- **WHEN** 在第一个 `TrayIcon` 可见期间再次调用 `TrayIcon::new`
- **THEN** 返回 `Err(Error::Ohos(TrayOhosError::NotSupported("only one statusbar tray per ability")))`，不创建托盘、不改动 `TRAY_VISIBLE`

### Requirement: 状态栏错误分类

tray-icon OHOS 错误 MUST 归入 `TrayOhosError` 的六类变体（`NotSupported`、`InvalidIcon`、`InvalidArgument`、`BridgeUnavailable`、`BridgeCallFailed`、`ChannelClosed`），且 `crate::Error::Ohos` 透明承载。

#### Scenario: 错误变体与 Display 前缀
- **WHEN** 构造每个 `TrayOhosError` 变体并格式化
- **THEN** 显示文本分别包含 `operation not supported on OpenHarmony: `、`invalid icon: `、`invalid argument: `、`status bar bridge unavailable: `、`status bar bridge call failed: `、`status bar bridge channel closed: ` 前缀
