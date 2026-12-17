# Design — ohos-capability-completion-p5

## Context

- 依赖：相位 p3（OHOS 运行时/能力桥接）；p4/p6 既有插件注册模式、事件循环接线与 runner 测试框架。
- 当前 OHOS：
  - `menubar.rs`：`DioxusMenu = ()`，`init_menu_bar`/`default_menu_bar` no-op；`webview.rs` 菜单分支显式排除 OHOS；`config.rs` `with_menu` 在 OHOS 上无效果。
  - `trayicon.rs`：无 OHOS 版本（`lib.rs` 中 `pub mod trayicon` 仅 `cfg(all(any(windows,linux,macos), not(target_env="ohos")))`）。
  - `shortcut.rs`：OHOS 走 `mobile_shortcut.rs` no-op 存根；`HotKey::from_str` 恒成功；`GlobalHotKeyManager::register` 返回 `Ok(HotKey)` 且不注册；`use_global_shortcut` 静默无效；`call_handlers` 仅桌面 cfg。桌面真实签名：`GlobalHotKeyManager::register(&self, HotKey) -> Result<(), HotkeyError>`、`unregister(&self, HotKey) -> Result<(), HotkeyError>`、`unregister_all(&self, &[HotKey]) -> Result<(), HotkeyError>`（与 global-hotkey 0.7 一致，按值传 HotKey）。
  - `app.rs`/`launch_ohos.rs`：事件分发仅桌面四类（GlobalHotKey/MudaMenu/TrayIcon/TrayMenu）；`UserWindowEvent` 无 OHOS 变体；`setup_ohos_runtime` 只注册 p3/p4 插件，模式为 `ohos_app.registered_plugin::<T>()` + `ohos_app.register_plugin(T::new())`。
  - CLI 三注册面不含 `plugin-menu`/`plugin-statusbar`；`packages/desktop/Cargo.toml` OHOS 依赖不含两插件、`ohos-multi-modal-input-binding`、`crossbeam-channel`。
- 插件源码事实（已核实 `deps-tauri3/openharmony-ability`）：
  - `plugin-menu`（crate `crates/plugin-menu`，ArkTS 包 `plugins/menu`）：`MenuBridgePlugin::new()`（id `ohos.menu`，AsyncBridge，REQUIRED_CONTEXTS `[UiContext]`），`MenuClient`：`set_menubar(MenuSetMenubarRequest{items,window_id})`、`popup(MenuPopupRequest{items,x,y,window_id})`、`set_menubar_visible(MenuSetVisibleRequest{visible,window_id})`、`is_menubar_visible(&str)`、`execute_predefined(MenuPredefinedRequest{action,window_id})`、`set_click_sender(Option<Sender<MenuClickEvent>>)`、`set_open_sender(Option<Sender<MenuOpenEvent>>)`。`MenuItemData{id,item_type,text,enabled,accelerator,accelerator_display_only,predefined_type,checked,icon,native_icon,submenu_items,about_metadata}`（wire 名 `type`/`predefinedType`/`acceleratorDisplayOnly`/`submenuItems`/`aboutMetadata`）。默认 Help ids `dioxus-toggle-dev-tools`、`dioxus-float-top`。ArkTS 校验/错误见 D4/D5。**插件本身无 `register_menu_event_sender`，由 dioxus 侧实现。**
  - `plugin-statusbar`（crate `crates/plugin-statusbar`，ArkTS 包 `plugins/statusbar`，`oh-package.json5` 版本均 `1.0.0-beta.10`，两者都依赖 `@ohos-rs/ability: workspace:*`，statusbar 另依赖 `@ohos-rs/ability-plugin-menu: workspace:*`）：`StatusBarBridgePlugin::new()`（id `ohos.statusbar`，REQUIRED_CONTEXTS `[Ability]`），`StatusBarClient::new`/`subscribe_events()`/`set_event_sender`。类型逐字段：`StatusBarIcon{white:Option<Vec<u8>>,black:Option<Vec<u8>>,size:u32}`；`QuickOperation{ability_name:String,title:String,height:u32,module_name:Option<String>,loading_status:Option<bool>}`（Default：`"EntryAbility"`,`"App"`,200,`Some("entry")`,`None`）；`StatusBarMenuAction{ability_name:String,module_name:Option<String>,menu_code:Option<String>,notify_only:Option<bool>}`；`StatusBarMenuItemOptions{selected:Option<bool>,icon_rgba:Option<Vec<u8>>,icon_width:Option<u32>,icon_height:Option<u32>}`；`StatusBarSubMenuItem{sub_title:String,menu_code:Option<String>,menu_action:StatusBarMenuAction,options:Option<StatusBarMenuItemOptions>}`；`StatusBarMenuItem{title:String,menu_code:Option<String>,sub_menu:Option<Vec<StatusBarSubMenuItem>>,menu_action:Option<StatusBarMenuAction>,options:Option<StatusBarMenuItemOptions>}`。请求：`StatusBarAddRequest{white_icon,black_icon,icon_size,ability_name,title,height,module_name,loading_status:Option<bool>,menu_groups:Option<Vec<Vec<StatusBarMenuItem>>>,hover_tips:Option<String>}`、`StatusBarRemoveRequest{}`、`StatusBarUpdateIconRequest{white_icon,black_icon,icon_size}`、`StatusBarUpdateMenuRequest{menu_groups}`、`StatusBarUpdateTipsRequest{tips}`、`StatusBarPredefinedRequest{action,about_metadata:Option<AboutMetadataData>}`；事件 `StatusBarClickEvent::{IconClick{click_type},MenuClick{menu_code}}`。ArkTS 错误：API<14 `"${action} requires API level 14+ on OpenHarmony (current: ${sdkApiVersion})"`；能力不支持 `"Status bar capability is not supported in the current device state"`；ownership `"Cannot remove statusbar registration owned by another plugin instance"`、`"Statusbar action '${action}' requires active statusbar ownership"`；session 系列 `"Statusbar bridge session ended during ..."`/`"Statusbar bridge session is no longer active"`/`"StatusBar session has been destroyed"`/`"StatusBar bridge session generation is invalid"`；校验 `"add-items.iconSize must be a positive integer"`、`"update-icon.iconSize must be a positive integer"`、`"add: no valid icon data provided"`、`"update-icon: no valid icon data provided"`、`"add-items.whiteIcon must be a Uint8Array"`、`"Menu item title must be a string"`、`"Submenu item requires subTitle and menuAction"`、`"menu item options.iconRgba must be a Uint8Array"`、`"submenu item options.iconRgba must be a Uint8Array"`、`"execute-predefined.action must be a non-empty string"`；hover tips 仅非空且 UTF-16 length <=128 传给 opts；菜单 options 图标 RGBA 期望 `width*height*4`，width/height 默认 24；插件 `prepareStatusBarMenuGroups` 填充空 abilityName/moduleName。
  - `ohos-multi-modal-input-binding 0.1.3`（features `["api-14"]`）：`HotkeySpec{pre_keys:Vec<i32>,final_key:i32,repeat:bool}`（`new(pre_keys,final_key)` repeat=false；`with_repeat`），支持 1 或 2 个修饰键；`HotkeyMonitor::register(&spec, callback: Fn(&HotkeySpec)+Send+Sync+'static) -> Result<Self>`（`#[must_use]`，drop 注销；内部 `HOTKEY_HUB` 引用计数，同 chord 共享 native monitor）；`unregister(self) -> Result<()>`；`system_hotkeys()`；回调来自 native 线程并被 `catch_unwind` 包装；无 release 事件；`InputError::{InternalError(u32),CommonError(String)}`，`code() -> Option<u32>`，Display 为 `"InputKit API failed with error code {code}"` / `"Common error: {msg}"`。错误码 201 PERMISSION_DENIED、202 NOT_SYSTEM_APPLICATION、401 PARAMETER_ERROR、801 DEVICE_NOT_SUPPORTED、3800001 SERVICE_EXCEPTION、4200001 REPEAT_INTERCEPTOR、4200002 OCCUPIED_BY_SYSTEM、4200003 OCCUPIED_BY_OTHER、3900002 KEYBOARD_DEVICE_NOT_EXIST、26500001 INVALID_WINDOWID。
  - OHOS keycodes：0-9=2000-2009；A-Z=2017-2042；UP=2012、DOWN=2013、LEFT=2014、RIGHT=2015；COMMA=2043、PERIOD=2044、ALT_LEFT=2045、SHIFT_LEFT=2047、TAB=2049、SPACE=2050、ENTER=2054、DEL=2055、GRAVE=2056、MINUS=2057、EQUALS=2058、LEFT_BRACKET=2059、RIGHT_BRACKET=2060、BACKSLASH=2061、SEMICOLON=2062、APOSTROPHE=2063、SLASH=2064、PLUS=2066、PAGE_UP=2068、PAGE_DOWN=2069、ESCAPE=2070、FORWARD_DEL=2071、CTRL=2072、META=2076、MOVE_HOME=2081、MOVE_END=2082、INSERT=2083、F1=2090..F12=2101。pre_keys 典型 CTRL=2072、SHIFT=2047、ALT=2045、SUPER=2076。InputKit 语义：DEL=2055 是 Backspace，FORWARD_DEL=2071 是 Delete；plugin-menu ArkTS accelerator_matcher 将 FORWARD_DEL 映射为 `del`、DEL 映射为 `backspace`。
  - 上游 #140 已删除 `plugin-global-shortcut` 与 `openharmony-ability-plugin-global-shortcut`：不引用、不恢复。

### 范围偏差与 SC3 重新决策（需 PM/用户在 phase 门禁确认更新 roadmap）

- roadmap Phase p5 的“预估文件”未列出 `accelerator.rs`、`menu_model.rs`、`packages/cli/src/build/{request.rs,ohos_manifest.rs}`、`EntryAbility.ets.hbs`、`notes/manual-tests-ohos.md` 与 runner 目录，但 SC1–SC6（菜单/托盘/快捷键/事件接线/测试钩子/runner+manual）本身要求这些文件；本设计按 SC 需要纳入，建议 PM 在合并时同步更新 roadmap Phase Details 与范围清单（Designer 不写 roadmap）。
- SC3 原文假设 `plugin-global-shortcut` 插件；上游 #140 已删除该插件与对应 ArkTS 包。重新决策：使用 Rust crate `ohos-multi-modal-input-binding 0.1.3`（`api-14` feature，`HotkeySpec`/`HotkeyMonitor`/`system_hotkeys()`）实现 1–2 修饰键全局快捷键，保留 SC3 可观察需求（1–2 修饰键、仅 Pressed、801/4200002/4200003/401 转译为稳定错误）。同步建议 roadmap/notes 纠正旧描述。

## Goals

1. 菜单：OHOS 上 `Config::with_menu`/菜单模型/`use_menu_event_handler`/`set_menubar`/弹窗/可见性/预定义动作/菜单事件/默认菜单完全接线。
2. 托盘：OHOS 状态栏图标/菜单/快捷操作/提示的 add/remove/update/预定义动作、图标与菜单点击事件、左键显示窗口。
3. 全局快捷键：1–2 修饰键 chord 通过 InputKit 注册/注销，Pressed 事件到应用，801/4200002/4200003/401 映射为稳定错误，非法输入不 panic。
4. 事件接线与插件注册：`launch_ohos` 幂等注册 menu/statusbar 并初始化转发；`UserWindowEvent` 分发到 app；OHOS hooks 仅分发 OHOS 事件。
5. 验证面：CLI 三注册面、runner Auto/SideEffect/Manual 用例、Manual 面板、08-apis 三示例、manual notes 归档。

## Non-Goals

- 不实现/不恢复 `plugin-global-shortcut`；不实现 OHOS 的 muda/tray-icon/global-hotkey 原 crate 平台分支。
- 不新增权限/ACL/签名材料变更；不引入 tokio 或新后台 runtime；不修改桌面/移动（macOS/Windows/Linux/iOS/Android）行为与错误文案。
- 不做菜单栏外观定制/拖拽重排/托盘全量系统能力（仅映射插件现有接口与错误）。
- 不发布 release 测试钩子（`simulate_menu_click`/`query_menu_items`/`query_statusbar_items` 仅 `autotest + ohos`）。
- 不包含阶段 p1/p2/p3/p4/p6 的改动；共享文件（`lib.rs`/`Cargo.toml`/`app.rs`）由 PM 合并。

## Decisions

### D1 模块与公开面

- 新增 `packages/desktop/src/accelerator.rs`（纯逻辑，无平台依赖）与 `packages/desktop/src/menu_model.rs`（纯菜单模型/转换/错误/事件，无平台依赖）。`lib.rs`：
  - `#[cfg(any(target_env = "ohos", test))] mod accelerator;` 与 `#[cfg(any(target_env = "ohos", test))] mod menu_model;`（非 OHOS 非测试构建不编译，避免 dead_code 与桌面名称冲突；host `cargo test` 可跑纯逻辑 UT）。
  - `#[cfg(target_env = "ohos")] pub mod menubar;`、`#[cfg(not(target_env = "ohos"))] mod menubar;`（桌面保持私有）。OHOS 的 `menubar.rs` 内 `pub use crate::menu_model::*;` 暴露菜单模型（`menu_model` 本身保持私有）；桌面 `menubar.rs` 的 `use muda::*` 不与之共享命名空间。
  - `trayicon`：`#[cfg(all(any(target_os = "windows", target_os = "linux", target_os = "macos"), not(target_env = "ohos")))] pub mod trayicon;`（与现状完全一致）与 `#[cfg(target_env = "ohos")] pub mod trayicon;`；`trayicon.rs` 内桌面代码保持原 cfg，OHOS 代码 `#[cfg(target_env = "ohos")]`。iOS/Android 导出不变。
  - `shortcut` 保持私有；root (`lib.rs`) 始终 re-export `HotKeyState, ShortcutHandle, ShortcutRegistryError`。OHOS 额外 re-export：`menubar` 公共模型；`trayicon` 公共类型；`accelerator::{Code, Accelerator, AcceleratorKey, AcceleratorModifiers, AcceleratorError, HotkeySpecData, ShortcutFailure}`（`pub type Code = AcceleratorKey` 定义在 `accelerator.rs`）；`shortcut::{HotKey, HotkeyError, GlobalHotKeyManager, GlobalHotKeyEvent}`（`shortcut.rs` 内 `pub use crate::accelerator::Code;` 以便单路径导入）。
  - `mobile_shortcut` 仅 `#[cfg(any(target_os = "ios", target_os = "android"))]`。
  - `#[cfg(target_env = "ohos")]` 的事件 variants 与 hooks 在 `ipc.rs`/`hooks.rs`/`app.rs`。
  - 所有新 public 项必须有文档注释（workspace `#![deny(missing_docs)]`）。

### D2 Accelerator 纯逻辑（`accelerator.rs`）

- 类型：`AcceleratorModifiers{ctrl,shift,alt,super_key}`（`Default`）；`AcceleratorKey` 枚举（`A`–`Z`、`Digit0`–`Digit9`、`F1`–`F12`、`Left/Right/Up/Down`、`PageUp/PageDown`、`Tab/Esc/Del/Backspace/Enter/Space/Home/End/Insert`、`Minus/Equal/LeftBracket/RightBracket/Slash/Backslash/Semicolon/Apostrophe/Comma/Period/Backquote`）；`Accelerator{modifiers,key}`；`AcceleratorError`；`HotkeySpecData{pre_keys:Vec<i32>,final_key:i32,repeat:bool}`；`ShortcutFailure::{Unsupported(String),Conflict(String),Invalid(String),Backend{code:Option<u32>,message:String}}`；`pub type Code = AcceleratorKey`。
- `Accelerator::parse(&str) -> Result<Accelerator, AcceleratorError>`：按 `+` 分割；允许 0–4 个修饰键 + 恰好 1 个 key（菜单加速键不限数量）；大小写不敏感；修饰键别名 `ctrl|control`→ctrl、`shift`→shift、`alt|option`→alt、`super|meta|cmd|command`→super；key 别名 `esc|escape`→Esc、`del|delete`→Del、`ins|insert`→Insert、`enter|return`→Enter、`pgup|pageup`→PageUp、`pgdn|pagedown`→PageDown、`space`、`tab`、`backspace`、`home`、`end`、`left/right/up/down`、`f1..f12`、`a..z`、`0..9`、可见字符 `- = [ ] / \ ; ' , . \``（`Backquote`）；`+` 不作为可解析的单独 key（`ctrl++` 不支持，避免歧义）。规范顺序固定 `ctrl,shift,alt,super`。规范 wire 串小写：`ctrl+shift+alt+super+<wire key>`；wire key 为 `a-z`、`0-9`、`f1..f12`、`left/right/up/down`、`pageup/pagedown`、`tab`、`esc`、`del`、`backspace`、`enter`、`space`、`home`、`end`、`ins` 或上述可见字符（与 plugin-menu ArkTS 匹配器完全一致；ArkTS `normalizeAccelerator` 将 `pgup/pgdn` 归一化为 `pageup/pagedown`）。
- 错误 Display 固定：`empty accelerator`、`missing key`、`empty modifier segment`、`duplicate modifier '{canonical}'`、`unsupported token '{token}'`、`unsupported key '{token}'`、`shortcut requires at least 1 modifier`、`shortcut supports at most 2 modifiers`。
- 键码：`ohos_keycode(AcceleratorKey) -> i32`：`Del`（Delete）→ `FORWARD_DEL 2071`；`Backspace` → `DEL 2055`；`Backquote`→GRAVE 2056、`Minus`→2057、`Equal`→2058、`LeftBracket`→2059、`RightBracket`→2060、`Backslash`→2061、`Semicolon`→2062、`Apostrophe`→2063、`Slash`→2064、`Comma`→2043、`Period`→2044、`Esc`→2070；其余见 Context keycode 表。
- `modifiers_to_pre_keys(m) -> Vec<i32>` 固定顺序：`[CTRL 2072, SHIFT 2047, ALT 2045, SUPER 2076]` 中为 true 的项；`HotkeySpecData::from_accelerator(&Accelerator) -> HotkeySpecData`：`pre_keys` 由修饰键生成，`final_key = ohos_keycode(key)`，`repeat = false`。
- `HotKey::id` 公式：`final_key as u32 | (mod_bits << 16)`，`mod_bits`: ctrl=1、shift=2、alt=4、super=8；invalid id=0；同 chord 同 id；不同 key 因 keycode 不同（含 Del 2071 与 Backspace 2055）而不同；keycode 均 < 65536。
- `classify_input_error_code(code: u32) -> ShortcutFailure`（纯）：
  - 801 → `Unsupported("global shortcut is not supported by the current keyboard device (error 801)")`
  - 4200002 → `Conflict("global shortcut is occupied by the system (error 4200002)")`
  - 4200003 → `Conflict("global shortcut is occupied by another application (error 4200003)")`
  - 401 → `Invalid("global shortcut arguments were rejected (error 401)")`
  - 其他 → `Backend{code:Some(code), message: format!("InputKit API failed with error code {code}")}`。
- `classify_common_input_error(msg: &str) -> ShortcutFailure`（接收**原始** `msg`，不含前缀）→ `Backend{code:None, message: format!("Common error: {msg}")}`。`failure_from_input_error(err: InputError) -> ShortcutFailure` match `InternalError(code)` 调 `classify_input_error_code(code)`、`CommonError(msg)` 调 `classify_common_input_error(&msg)`，避免从 Display 文本二次加前缀。

### D3 全局快捷键运行时（`shortcut.rs`）

- OHOS `HotKey`：`pub struct HotKey { modifiers: AcceleratorModifiers, key: AcceleratorKey, invalid: Option<String> }`；`new(modifiers,key)`；`parse(&str) -> Result<Self, HotkeyError>`（`Accelerator::parse` + 1–2 修饰键检查）；`FromStr`；`validate(&self) -> Result<(), HotkeyError>`；`id(&self) -> u32`；内部 `invalid(msg)` 构造无效 carrier（供 `IntoAccelerator for &str` 不 panic）。
- `IntoAccelerator for &str`：OHOS 不 panic；解析失败返回 invalid carrier，`add_shortcut` 返回 `ShortcutRegistryError::InvalidShortcut`。`IntoAccelerator for (Code, AcceleratorModifiers)` 和 `(Code, ModifiersState)` 等 OHOS 支持经 keycode 映射，不支持键生成 invalid；桌面 `IntoKeyCode` impl 保持 cfg 隔离。
- `HotKeyState::{Pressed,Released}`（与桌面一致）；`HotkeyError::{HotKeyParseError(String), Unsupported(String), Conflict(String), Invalid(String), AlreadyRegistered(u32), NotRegistered(u32), Backend{code:Option<u32>, message:String}}`，Display：parse/Unsupported/Conflict/Invalid 原样消息、`AlreadyRegistered` = `"global shortcut is already registered (id {id})"`、`NotRegistered` = `"global shortcut is not registered (id {id})"`、`Backend` = message。
- `GlobalHotKeyManager { monitors: Mutex<HashMap<u32, HotkeyMonitor>> }`（与桌面同签名的 OHOS 实现）：
  - `pub fn new() -> Result<Self, HotkeyError>`（Ok）
  - `pub fn register(&self, hotkey: HotKey) -> Result<(), HotkeyError>`：validate、id 查重→`AlreadyRegistered(id)`、`HotkeySpecData`→`HotkeySpec::new(pre_keys, final_key)`、`HotkeyMonitor::register(&spec, move |_spec| { /* 静态 handler 发 GlobalHotKeyEvent{id, state: Pressed} */ })`；`InputError` 经 `failure_from_input_error` 转 `HotkeyError`（`Unsupported`/`Conflict`/`Invalid`/`Backend`）；成功将 monitor 存入 map（`#[must_use]` 必须保存）。
  - `pub fn unregister(&self, hotkey: HotKey) -> Result<(), HotkeyError>`：取 id，移除 map entry 后 `monitor.unregister()`，缺失→`NotRegistered(id)`（按值传参，与桌面一致）。
  - `pub fn unregister_all(&self, hotkeys: &[HotKey]) -> Result<(), HotkeyError>`：逐个按值移除/注销，返回首个错误。
  - manager drop 时 map drop 触发 monitor drop 注销。
- `GlobalHotKeyEvent { pub id: u32, pub state: HotKeyState }`（Debug, Clone, Copy, PartialEq, Eq）；`set_event_handler(Option<Box<dyn Fn(GlobalHotKeyEvent) + Send + Sync>>)` 静态存储（`Mutex<Option<Arc<...>>>`）；回调来自 native 线程：仅发 `HotKeyState::Pressed`（无 release 事件，Released 永不发出）。
- `ShortcutRegistry`：`call_handlers` cfg 扩展到 `desktop || ohos`；`add_shortcut` OHOS 校验并映射：`HotKeyParseError -> InvalidShortcut`、`Unsupported -> Unsupported`、`Conflict -> Conflict`、`Invalid -> InvalidShortcut`、`AlreadyRegistered/NotRegistered/Backend -> Other(Rc::new(err))`；桌面现有映射不变；`ShortcutRegistryError` 全平台新增 `Unsupported(String)`、`Conflict(String)`，实现 `Display`/`Error`：`InvalidShortcut(s)`=`"invalid shortcut: {s}"`、`Unsupported(s)`=`"global shortcut unsupported: {s}"`、`Conflict(s)`=`"global shortcut conflict: {s}"`、`Other(e)`=`"{e}"`。
- `use_global_shortcut` 保持现有 `use_hook_with_cleanup` + `window().create_shortcut` 路径，OHOS 直接工作；非法字符串返回 `Err(InvalidShortcut)` 不 panic；cleanup 移除注册。`mobile_shortcut.rs` 删除 OHOS cfg（仅 ios/android stub）。

### D4 菜单纯模型（`menu_model.rs`）

- 模型：`Menu { entries: Vec<MenuEntry> }`（`new`、`append`、`append_items`、`items`、`to_menu_item_data() -> Vec<MenuItemData>`，Debug/Clone/PartialEq/Eq）；`MenuEntry::{Item, Check, Separator, Submenu, Predefined}` 与 `From<...>` 实现。
- `MenuItem{id:String,text:String,enabled:bool,accelerator:Option<Accelerator>,icon:Option<Vec<u8>>,native_icon:Option<String>}`：`with_id(id,text,enabled,Option<Accelerator>)`、`with_icon(Vec<u8>)`、`with_native_icon`。`CheckMenuItem::with_id(id,text,enabled,checked,Option<Accelerator>)`。`Submenu::new(text,enabled)` + `append`/`append_items`。`PredefinedMenuItem{kind:PredefinedType,text:Option<String>,about:Option<AboutMetadata>}`：`new(kind,Option<String>)`、`separator()`、`about(metadata)`，常用别名 `undo/redo/cut/copy/paste/select_all/fullscreen/hide/hide_others/show_all/minimize/maximize/close_window/quit`。
- `PredefinedType` 22 值 + `as_str()` 精确字符串：`separator,copy,cut,paste,selectAll,undo,redo,minimize,maximize,fullscreen,recover,restore,destroyWindow,close,quit,about,hide,hideOthers,showAll,services,bringAllToFront,none`。`AboutMetadata` 字段与插件 `AboutMetadataData` 一致（`name,version,short_version,authors:Option<Vec<String>>,comments,copyright,license,website`）。
- `MenuItemData` 纯结构（wire 同构）：`id,item_type,text,enabled,accelerator,accelerator_display_only,predefined_type,checked,icon,native_icon,submenu_items,about_metadata`。OHOS `to_plugin_menu_item` 转为 plugin-menu 的 `MenuItemData`（`#[cfg(target_env = "ohos")]`）。
- 转换规则：preorder ordinal 从 0，每个节点（含显式 id 节点）占一个 ordinal；合成 id：`Submenu` → `__dioxus_submenu_{ordinal}`、`MenuEntry::Separator`（及 `PredefinedMenuItem` 且 `kind == Separator`）→ `__dioxus_separator_{ordinal}`、其他 `Predefined` → `__dioxus_predefined_{ordinal}`；`Item` 无 icon/native_icon → `item_type = "item"`，有 icon 或 native_icon → `"icon"`，`text: Some`、`enabled: Some`、`accelerator: Some(canonical string)`、`accelerator_display_only: None`；`Check` → `"check"`、`checked: Some`；`Separator` → `"separator"`、`text: None`；`Submenu` → `"submenu"`、`text: Some`、`enabled: Some`、`submenu_items: Some(children)`；`Predefined(kind==Separator)` → `"separator"`、`text: None`；其他 `Predefined` → `"predefined"`、`predefined_type: Some(kind.as_str())`、`enabled: Some(true)`、`text` 原值、`about_metadata`（仅 `About` 且 `Some`；其他 kind 的 `about` 忽略）。
- `default_menu(debug: bool) -> Menu` 与桌面同构：Window（Fullscreen、Separator、Hide、HideOthers、ShowAll、Maximize、Minimize、Close、Separator、Quit）、Edit（Undo、Redo、Separator、Cut、Copy、Paste、Separator、SelectAll）、`debug` 时 Help（`MenuItem::with_id("dioxus-toggle-dev-tools","Toggle Developer Tools",true,None)`、`MenuItem::with_id("dioxus-float-top","Float on Top (dev mode only)",true,None)`）。
- `MenuError::{WindowUnavailable, InvalidPosition, BridgeUnavailable, NotReady(String), Plugin(String)}`，Display 固定：`"the target window is unavailable for menu operations"`、`"menu coordinates must be finite"`、`"the OHOS menu bridge is not initialized"`、`"the OHOS menu is not ready: {msg}"`、`"menu plugin error: {msg}"`。
- `window_key(Option<i64>) -> Result<String, MenuError>`：`Some(0)` → `"main"`；`Some(n>0)` → `n.to_string()`；其他（None 或负）→ `Err(WindowUnavailable)`。
- `classify_menu_error(msg: &str) -> MenuError` 纯优先级：含 `"MenuBridgePlugin is not registered"`/`"Menu bridge session has been closed"`/`"Menu bridge session is no longer active"`/`"Menu session has been destroyed"` → `BridgeUnavailable`；含 `"No menu window '"` → `WindowUnavailable`；含 `"Menu attachment was cancelled"`/`"Menu ownership changed before attachment"` → `NotReady(msg)`；其余（含 `"Menu plugin rejected the requested operation"`）→ `Plugin(msg)`。
- `MenuEvent::{ItemClick{menu_id:String, window_id:Option<String>}, WillOpen{window_id:String}}`（Debug/Clone/PartialEq/Eq）。

### D5 菜单运行时、Config 与 hooks

- `menubar.rs` OHOS：
  - 静态：`static CLIENT: OnceLock<MenuClient>`、snapshot `Mutex<HashMap<String, Vec<MenuItemData>>>`、`static MENU_CLICK_SENDER: OnceLock<crossbeam_channel::Sender<MenuClickEvent>>`。
  - `pub(crate) fn init(app: &OpenHarmonyApp, proxy: EventLoopProxy<UserWindowEvent>)`：`MenuClient::new(app)`；`register_menu_event_sender(&client, proxy)`；失败记录 tracing error 且不存 client。
  - `pub fn register_menu_event_sender(client: &MenuClient, proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), MenuError>`：已注册则 no-op；创建 unbounded click/open channels；`client.set_click_sender(Some(tx.clone()))`、`client.set_open_sender(Some(open_tx))`（`map_err(classify_menu_error)`）；保存 click sender 到 `MENU_CLICK_SENDER`；spawn 线程 `"dioxus-menu-events"` 循环 `crossbeam_channel::select!`：click → `MenuEvent::ItemClick`、open → `MenuEvent::WillOpen` → `proxy.send_event(UserWindowEvent::OhosMenuEvent(...))`，断开或发送失败退出。
  - 公开 async API（`WindowExtOpenHarmony::window_id()` 取 `Option<i64>` 再 `window_key`）：
    - `pub async fn set_menubar(menu: &Menu, window: &Window) -> Result<(), MenuError>`：内部 `set_menubar_key(menu: Menu, key: String)`；成功更新 snapshot（key → `menu.to_menu_item_data()`）。
    - `pub async fn popup_menu(menu: &Menu, window: &Window, x: f64, y: f64) -> Result<(), MenuError>`：非 finite `x`/`y` → `Err(InvalidPosition)`；`MenuPopupRequest{items, x:Some(x), y:Some(y), window_id:key}`。
    - `pub async fn set_menubar_visible(visible: bool, window: &Window) -> Result<(), MenuError>`：`MenuSetVisibleRequest{visible, window_id:key}`。
    - `pub fn menubar_visible(window: &Window) -> Result<bool, MenuError>`：同步调用 `client.is_menubar_visible(&key)`（client 未初始化 → `BridgeUnavailable`）。
    - `pub async fn execute_predefined(kind: PredefinedType, window: &Window) -> Result<(), MenuError>`：`MenuPredefinedRequest{action: kind.as_str().to_string(), window_id: Some(key)}`。
    - 所有 plugin 错误经 `classify_menu_error`；client 未初始化 → `BridgeUnavailable`。
  - 测试钩子（`#[cfg(all(feature = "autotest", target_env = "ohos"))]`）：
    - `pub fn simulate_menu_click(item_id: &str) -> Result<(), String>`：经 `MENU_CLICK_SENDER` 发送 `MenuClickEvent{menu_id:item_id.to_owned(), window_id:Some("main".into())}`，未注册 → `Err("menu event sender is not registered")`，断连 → `Err("menu event sender is disconnected")`。
    - `pub fn query_menu_items() -> Result<Vec<MenuItemData>, String>`：client 未初始化 → `Err("the OHOS menu bridge is not initialized")`；snapshot 无 `"main"` → `Ok(vec![])`；有则返回 clone。
  - `DioxusMenu` OHOS = `menu_model::Menu`；`DioxusMenuIcon` OHOS 不导出；`default_menu_bar()` OHOS → `menu_model::default_menu(cfg!(debug_assertions))`；`init_menu_bar(menu: &DioxusMenu, window: &Window)` OHOS：spawn 线程 `"dioxus-menu-init"` 执行 `futures::executor::block_on(set_menubar_key(menu.clone(), key))`，失败仅 tracing log（无 tokio）。
- `config.rs`：`MenuBuilderState`/`with_menu` 已对 OHOS 生效；`webview.rs` 菜单分支条件改为 `cfg!(not(any(android, ios)))`（包含 OHOS），调用 `init_menu_bar` 并保存 `_menu`。
- `app.rs` 内置处理 `handle_ohos_menu_event(&mut self, event: MenuEvent)`：`ItemClick` 且 `menu_id == "dioxus-float-top"` → 对所有窗口 `set_always_on_top(self.float_all)` 并翻转 `float_all`；`menu_id == "dioxus-toggle-dev-tools"` → 与桌面一致切换 devtools；其他忽略；`WillOpen` 仅记录 log。
- hooks OHOS：`use_menu_event_handler(mut handler: impl FnMut(&MenuEvent) + 'static) -> WryEventHandler`，通过 `use_wry_event_handler` 过滤 `UserWindowEvent::OhosMenuEvent`（桌面菜单 hook 为 `use_muda_event_handler`，保持不变）。

### D6 托盘模型与校验（`trayicon.rs` OHOS）

- 类型（字段与 plugin-statusbar 对齐，避免转换歧义）：
  - `TrayIconImage{white:Option<Vec<u8>>,black:Option<Vec<u8>>,size:u32}`（`new(size)`、`with_white`、`with_black`、`validate`）。
  - `TrayQuickOperation{ability_name:String,title:String,height:u32,module_name:Option<String>,loading_status:Option<bool>}`（`Default`: `"EntryAbility"`,`"App"`,200,`Some("entry")`,`None`）。
  - `TrayMenuAction{ability_name:String,module_name:Option<String>,menu_code:Option<String>,notify_only:Option<bool>}`。
  - `TrayMenuItemOptions{selected:Option<bool>,icon_rgba:Option<Vec<u8>>,icon_width:Option<u32>,icon_height:Option<u32>}`。
  - `TraySubMenuItem{sub_title:String,menu_code:Option<String>,action:TrayMenuAction,options:Option<TrayMenuItemOptions>}`。
  - `TrayMenuItem{title:String,menu_code:Option<String>,action:Option<TrayMenuAction>,submenu:Option<Vec<TraySubMenuItem>>,options:Option<TrayMenuItemOptions>}`。
  - `TrayItem{icon:TrayIconImage,quick_operation:TrayQuickOperation,menu_groups:Option<Vec<Vec<TrayMenuItem>>>,hover_tips:Option<String>}`（`new(TrayIconImage)` + `with_quick_operation`/`with_menu_groups`/`with_hover_tips`/`validate`/`to_add_payload`）。
  - `TrayAddPayload{white_icon:Option<Vec<u8>>,black_icon:Option<Vec<u8>>,icon_size:u32,ability_name:String,title:String,height:u32,module_name:Option<String>,loading_status:Option<bool>,menu_groups:Option<Vec<Vec<StatusBarMenuItem>>>,hover_tips:Option<String>}`（OHOS cfg 下直接包含插件结构或纯等价模型）。
  - `TrayIconEvent::{LeftClick,RightClick}`；`TrayMenuEvent{menu_code:String}`；`TrayError::{InvalidInput(String),ApiTooLow{current:Option<u32>},Unsupported(String),Ownership(String),Session(String),BridgeUnavailable,Plugin(String)}`。
- 逐字段映射（OHOS cfg）：
  - `TrayQuickOperation.{ability_name,title,height,module_name,loading_status}` → `StatusBarAddRequest` 同名同类型字段（`loading_status: Option<bool>`）。
  - `TrayMenuAction → StatusBarMenuAction`：`ability_name→ability_name`、`module_name→module_name`、`menu_code→menu_code`、`notify_only→notify_only`。
  - `TrayMenuItemOptions → StatusBarMenuItemOptions`：`selected→selected`（`Option<bool>`）、`icon_rgba→icon_rgba`、`icon_width→icon_width`、`icon_height→icon_height`。
  - `TraySubMenuItem → StatusBarSubMenuItem`：`sub_title→sub_title`、`menu_code→menu_code`、`action→menu_action`、`options→options`。
  - `TrayMenuItem → StatusBarMenuItem`：`title→title`、`menu_code→menu_code`、`submenu→sub_menu`、`action→menu_action`、`options→options`。
  - `TrayItem → StatusBarAddRequest`：`icon.{white,black,size}→{white_icon,black_icon,icon_size}`，其余同名；`hover_tips` 空串规范化为 `None`，非空原样。
- 校验（固定顺序/文案）：
  - `icon.size == 0` → `InvalidInput("tray icon size must be positive")`
  - white/black 均为 None → `InvalidInput("tray icon requires white or black RGBA data")`
  - white 或 black 的 `len as u64 != size as u64 * size as u64 * 4`（checked/溢出安全）→ `InvalidInput("tray icon RGBA length must equal size * size * 4")`
  - hover tips `encode_utf16().count() > 128` → `InvalidInput("tray hover tips must be at most 128 UTF-16 code units")`（空串允许）
  - 菜单 item/submenu options `icon_rgba` 若 Some：`width = icon_width.unwrap_or(24)`、`height = icon_height.unwrap_or(24)`；`width == 0 || height == 0 || len != width*height*4` → `InvalidInput("tray menu item icon RGBA length must equal width * height * 4")`
  - 所有校验在调用插件前完成（避免发送已知非法请求）。
- `TrayError` Display 固定：`InvalidInput(m)`=`"invalid tray item: {m}"`；`ApiTooLow{Some(n)}`=`"status bar requires API level 14+ (current: {n})"`；`ApiTooLow{None}`=`"status bar requires API level 14+"`；`Unsupported(m)`=`"status bar is not supported: {m}"`；`Ownership(m)`=`"status bar ownership error: {m}"`；`Session(m)`=`"status bar bridge session error: {m}"`；`BridgeUnavailable`=`"the OHOS status bar bridge is not initialized"`；`Plugin(m)`=`"status bar plugin error: {m}"`。
- `classify_statusbar_error(msg: &str) -> TrayError` 纯优先级：含 `"requires API level 14+"` → 解析 `(current: N)` 的 N 为 `Some(N)`，否则 None → `ApiTooLow`；含 `"Status bar capability is not supported in the current device state"` → `Unsupported`；含 `"Cannot remove statusbar registration owned by another plugin instance"` 或 `"requires active statusbar ownership"` → `Ownership`；含 `"Statusbar bridge session"`/`"StatusBar bridge session"`/`"session has been destroyed"`/`"session generation is invalid"` → `Session`；其余（含 `"StatusBar plugin rejected the requested operation"`）→ `Plugin`。

### D7 托盘运行时与 hooks

- 静态：`static CLIENT: OnceLock<StatusBarClient>`、`static ITEM: Mutex<Option<TrayItem>>`。
- `pub(crate) fn init(app: &OpenHarmonyApp, proxy: EventLoopProxy<UserWindowEvent>)`：`StatusBarClient::new(app)`；`client.subscribe_events()`（失败 tracing log 不存 client）；spawn 线程 `"dioxus-statusbar-events"` 循环 recv `StatusBarClickEvent`：`IconClick{click_type}` 中 `"leftClick"` → `TrayIconEvent::LeftClick`、`"rightClick"` → `TrayIconEvent::RightClick`、其他 tracing warn 丢弃，发送 `UserWindowEvent::OhosTrayIconEvent`；`MenuClick{menu_code}` → `TrayMenuEvent`，发送 `UserWindowEvent::OhosTrayMenuEvent`；接收断开或发送失败退出；保存 CLIENT。
- 公开 async API（client 未初始化 → `Err(BridgeUnavailable)`；插件错误经 `classify_statusbar_error`）：
  - `add(item: TrayItem)`：`item.validate()?`、`payload = item.to_add_payload()`、`StatusBarAddRequest`；成功保存规范化 item（hover_tips 空串→None）。
  - `remove()`：`StatusBarRemoveRequest{}`；成功 `ITEM = None`。
  - `update_icon(icon: TrayIconImage)`：validate → `StatusBarUpdateIconRequest{white_icon,black_icon,icon_size:size}`；成功更新 shadow icon（若已存在）。
  - `update_menu(menu_groups: Vec<Vec<TrayMenuItem>>)`：校验 options 图标等 → `StatusBarUpdateMenuRequest{menu_groups}`；成功时若 `ITEM` 存在则更新其 `menu_groups = Some(menu_groups)`，不存在则不改 shadow（请求仍发送）。
  - `update_tips(tips: impl Into<String>)`：UTF-16 长度 <=128（否则 `InvalidInput`）；空串允许清除；`StatusBarUpdateTipsRequest{tips}`；成功 shadow `hover_tips = if empty { None } else { Some(tips) }`。
  - `execute_predefined(kind: PredefinedType, about: Option<AboutMetadata>)`：`StatusBarPredefinedRequest{action: kind.as_str().to_string(), about_metadata: about.map(convert)}`。
  - 测试钩子（`#[cfg(all(feature = "autotest", target_env = "ohos"))]`）：`pub fn query_statusbar_items() -> Result<Vec<TrayItem>, String>`：client 未初始化 → `Err("the OHOS status bar bridge is not initialized")`；ITEM Some → `Ok(vec![item.clone()])`；None → `Ok(vec![])`。
- hooks OHOS：`use_tray_icon_event_handler(impl FnMut(&TrayIconEvent)) -> WryEventHandler`（过滤 `UserWindowEvent::OhosTrayIconEvent`）；`use_tray_menu_event_handler(impl FnMut(&TrayMenuEvent)) -> WryEventHandler`（过滤 `UserWindowEvent::OhosTrayMenuEvent`）；与桌面同名 hook 按 cfg 互斥（桌面实现保持）。
- `app.rs`：`handle_ohos_tray_icon_event`: `LeftClick` 且 `tray_icon_show_window_on_click` → 对所有 webview `set_visible(true)` + `set_focus()`；`RightClick` no-op；`handle_ohos_tray_menu_event`: no-op（hook 通过 tick 接收）。

### D8 事件接线

- `ipc.rs` `UserWindowEvent` 新增 `#[cfg(target_env = "ohos")]` variants：`OhosMenuEvent(crate::menubar::MenuEvent)`、`OhosTrayIconEvent(crate::trayicon::TrayIconEvent)`、`OhosTrayMenuEvent(crate::trayicon::TrayMenuEvent)`、`OhosHotKey(crate::shortcut::GlobalHotKeyEvent)`。
- `launch_ohos.rs` event loop 分发增加 OHOS arms：调用 `app.handle_ohos_menu_event(e)`、`handle_ohos_tray_icon_event(e)`、`handle_ohos_tray_menu_event(e)`、`handle_ohos_hotkey(e)`。
- `App`：`handle_ohos_hotkey(&self, event: GlobalHotKeyEvent)` → `self.shared.shortcut_manager.call_handlers(event)`（仅 Pressed 会到达）。`App::new` OHOS：`set_ohos_global_hotkey_handler(proxy.clone())` → `GlobalHotKeyEvent::set_event_handler(Some(move |e| { let _ = proxy.send_event(UserWindowEvent::OhosHotKey(e)); }))`。
- `setup_ohos_runtime(&Config)`：沿用现有模式，`if matches!(ohos_app.registered_plugin::<openharmony_ability_plugin_menu::MenuBridgePlugin>(), Ok(None)) { ohos_app.register_plugin(openharmony_ability_plugin_menu::MenuBridgePlugin::new()) ... }`，随后同样注册 `openharmony_ability_plugin_statusbar::StatusBarBridgePlugin::new()`（menu 先于 statusbar）；`let proxy = event_loop.create_proxy();` 调 `menubar::init(&ohos_app, proxy.clone())` 与 `trayicon::init(&ohos_app, proxy)`；初始化失败仅 tracing error（不 panic，保持应用可启动）。
- `tick` 现有逻辑先 `event_handlers.apply_event` 再分发，使 `use_*_event_handler` 收到事件；无需改 tick。
- 无 tokio：`init_menu_bar` 用 `futures::executor::block_on` 于工作线程；事件线程为标准 `std::thread` + crossbeam channel；`async fn` 由 Dioxus spawn 执行。

### D9 CLI / Cargo 三注册面

- `packages/cli/src/build/request.rs`：`OHOS_ABILITY_PACKAGES` 增两项（共 14 项，插件 13，版本已核实为 `1.0.0-beta.10`）：
  `("plugins/menu", "@ohos-rs/ability-plugin-menu", "plugin_menu", "1.0.0-beta.10")`、
  `("plugins/statusbar", "@ohos-rs/ability-plugin-statusbar", "plugin_statusbar", "1.0.0-beta.10")`。
- `OHOS_PLUGIN_FACTORIES` 增 `("@ohos-rs/ability-plugin-menu", "new MenuPlugin()")`、`("@ohos-rs/ability-plugin-statusbar", "new StatusbarPlugin()")`。
- `EntryAbility.ets.hbs`：import `MenuPlugin`、`StatusbarPlugin`（来自对应包），`bridgePlugins` 中 `new LazyPlugin(() => new MenuPlugin())` 位于 `new LazyPlugin(() => new StatusbarPlugin())` 之前。
- `rewrite_ohos_workspace_spec`：现有 `"@ohos-rs/ability": "workspace:*"` → `"file:../../native_ability"`（对 `vendor/plugins/menu` 与 `vendor/plugins/statusbar` 均正确）；新增 `"@ohos-rs/ability-plugin-menu": "workspace:*"` → `"file:../menu"`（用于 `vendor/plugins/statusbar`）。menu 自身也含 `@ohos-rs/ability` workspace spec，需要重写并纳入测试。
- `prune_ohos_vendor` 保留已知 relative（来自 `OHOS_ABILITY_PACKAGES`，需测试确认 menu/statusbar 不被 prune）。
- `packages/desktop/Cargo.toml` `[target.'cfg(target_env = "ohos")'.dependencies]` 增加（路径沿用现有 `../../../deps-tauri3/openharmony-ability/crates/...` 模式）：
  `openharmony-ability-plugin-menu = { path = "../../../deps-tauri3/openharmony-ability/crates/plugin-menu" }`、
  `openharmony-ability-plugin-statusbar = { path = "../../../deps-tauri3/openharmony-ability/crates/plugin-statusbar" }`、
  `ohos-multi-modal-input-binding = { version = "0.1.3", features = ["api-14"] }`、
  `crossbeam-channel = "0.5"`。
- 测试更新：`ohos_manifest.rs` `vendored_plugins_do_not_declare_request_permissions` 的 `checked` 期望 13；`request.rs` 的 `every_bridge_crate_is_a_desktop_ohos_dependency` 增加 menu/statusbar + 检查 `ohos-multi-modal-input-binding` 与 `crossbeam-channel`；`workspace_specs_are_rewritten_for_vendored_plugins` 覆盖 menu manifest（`@ohos-rs/ability`）与 statusbar manifest（`@ohos-rs/ability` + `@ohos-rs/ability-plugin-menu`）；`every_bridge_factory_is_registered`、`ohos_ability_package_names_are_unique` 自动覆盖新项。

### D10 08-apis 示例与 runner 挂载

- `examples/08-apis/custom_menu.rs`：`pub fn app`；非 OHOS 保留上游 muda/`use_muda_event_handler`/`Config::with_menu(menu)` 路径；OHOS 分支使用 `dioxus::mobile::menubar::{Menu, Submenu, PredefinedMenuItem, MenuItem, MenuEvent, use_menu_event_handler}`：在 `app` 内 `use_hook`/`spawn` 安装自定义菜单（Edit + `switch-text`），handler 匹配 `MenuEvent::ItemClick{menu_id,..} if menu_id=="switch-text"` 切换文本；`main` 在 OHOS 用 `LaunchBuilder::mobile().launch(app)`。
- `examples/08-apis/shortcut.rs`：`pub fn app`；非 OHOS 保持 `dioxus::desktop::{HotKeyState, use_global_shortcut}` 与 `LaunchBuilder::desktop()`；OHOS 分支导入 `dioxus::mobile::{HotKeyState, use_global_shortcut}`，在 `app` 注册 `"ctrl+s"`，`main` OHOS 用 `LaunchBuilder::mobile().launch(app)`。
- `examples/08-apis/multiwindow_with_tray_icon.rs`：`pub fn app`；非 OHOS 保持桌面路径；OHOS 分支导入 `dioxus::mobile::{WindowCloseBehaviour, window, trayicon::{TrayIconImage, TrayItem, TrayQuickOperation}}`，`use_hook` 设 `window().set_close_behavior(WindowHides)` 并异步 `trayicon::add(TrayItem::new(TrayIconImage::new(1).with_white(vec![255;4]).with_black(vec![0;4])).with_quick_operation(TrayQuickOperation { ability_name: String::new(), ..TrayQuickOperation::default() }).with_hover_tips("Dioxus tray"))`，保留 New Window 使用 mobile `window().new_window`。
- `examples/ohos/example-ohos-runner/src/`：`examples/mod.rs` 通过 `example_view!` 挂载 `custom_menu`、`shortcut`、`multiwindow_with_tray_icon`；`views/example.rs` 的 `id` match 增加三分支；`catalog.rs` `EXAMPLES` 增加三条（cfg `any(ohos, desktop)`）。
- `notes/ohos-example-patches.md` 追加三示例的 patch 说明与原因。

### D11 Runner 测试

- 新增 `tests/menu.rs`、`tests/tray.rs`、`tests/shortcut.rs`（在 `tests/mod.rs` 注册模块与用例）：
  - `menu.simulate_click`：Auto（10s）。非 OHOS `Skip("menu simulate click requires OHOS")`。构造含 `MenuItem::with_id("runner-menu-click","Runner Menu",true,None)` 的 `Menu`，`timeout::with_timeout(5s, menubar::set_menubar(&menu,&window()))`；`query_menu_items()` 校验包含 `"runner-menu-click"`；用 `window().create_wry_event_handler`（`DesktopContext::create_wry_event_handler`，公开 API）捕获 `tao::event::Event::UserEvent(UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick{menu_id,..}))` 写入共享 `Arc<Mutex<Option<String>>>`；调用 `simulate_menu_click("runner-menu-click")`；50ms×40 轮询；匹配 id → `Pass`；超时/set 失败/query 失败 → `Fail(msg)`；结束时移除 handler 并 best-effort 恢复默认菜单（`default_menu_bar()`，需通过 `menubar::set_menubar` 而非 main）。
  - `menu.visible`：SideEffect（10s）。非 OHOS Skip；安装自定义菜单；`menubar_visible(&window()) == Ok(true)`；`set_menubar_visible(false)` → `Ok(false)`；`set_menubar_visible(true)` → `Ok(true)`；`popup_menu(&menu,&window(),f64::NAN,0.0)` 应为 `Err(MenuError::InvalidPosition)`；任何不符/错误 → Fail；best-effort 恢复。
  - `shortcut.register`：Auto（10s）。非 OHOS Skip；`HotKey::from_str("ctrl+shift+f12")`；`window().create_shortcut(hotkey, |_state| {})`；`Ok(handle)` → `handle.remove()` → Pass；`Err(ShortcutRegistryError::Unsupported(_))` / `Err(ShortcutRegistryError::Conflict(_))` → `Skip(e.to_string())`；`InvalidShortcut`/`Other`/解析错误 → `Fail`。
  - `tray.add`：SideEffect（10s）。非 OHOS Skip；fixture `TrayIconImage::new(2).with_white(vec![0xFF;16]).with_black(vec![0x00;16])` + `TrayItem::new(icon).with_quick_operation(TrayQuickOperation { ability_name: String::new(), ..TrayQuickOperation::default() }).with_hover_tips("runner tray")`（API26 真机实测：`statusBarManager` 的 `StatusBarIcon.white/black` 均为必需（字段非可选），缺 black 时 `addToStatusBar` 报 401 "The icon is undefined or null"；空 `ability_name` 为 plugin-statusbar ArkTS legacy 契约：无 QuickOperation 面板、点击走 `statusBarIconClick`，默认 `"EntryAbility"` 指向主 UIAbility 单例，按插件注释同样会 16000078 → 401；模型默认载荷仍按 spec 保留 `"EntryAbility"`）；awaited `trayicon::add(item)`：`Ok` → `query_statusbar_items()` 长度 1、white 长度 16、black 长度 16、size 2、hover_tips Some("runner tray")；`remove()` → 查询长度 0 → Pass；`Err(TrayError::Unsupported(_))` 或 `ApiTooLow{..}` → best-effort remove → `Skip(e.to_string())`；其他错误/校验失败/remove 失败 → Fail。
  - Manual 保留 `menu.runtime`、`tray.statusbar`（可更新 reason 至 p5 已接线）；新增 `shortcut.manual`：Manual（5s），`run` 返回 `Skip("manual: press the registered system shortcut while focused and unfocused and verify the callback fires".into())`，`manual_reason` 同步。
  - 顺序追加到 `all()`；总数 29 → 34（新增 4 Auto/SideEffect + 1 Manual；Manual 共 14 条）。
- `views/manual.rs` OHOS 面板新增控件（非 OHOS 保持提示）：Menu（应用自定义菜单、隐藏/显示菜单栏、弹窗 (10,10)）、Tray（添加托盘保留/移除/更新菜单/更新提示/更新图标，fixture 使用 white+black RGBA、空 `ability_name` 的 `TrayQuickOperation` 与 menu groups）、Shortcut（注册 `ctrl+shift+f12` 记录结果，回调追加 log，handle 保留于 scope 状态）；均用 `spawn(async move { ... .await ... })` + `append(log, ...)` 模式。

### D12 Manual notes 与 setup notes

- `notes/manual-tests-ohos.md`：Menu/Tray 行更新为 p5 已接线（默认 Window/Edit/debug Help、点击事件、Manual 面板自定义菜单；托盘添加后下拉状态栏检查图标/菜单/点击/移除、API14/设备不支持明确错误）；新增 `## 八、Shortcut（全局快捷键）` 1 行 `shortcut.manual`（T0；打开 Shortcut example，前台/失焦按 `ctrl+s` 验证 toggle 与回调，记录 API14 前提/冲突错误码）；章节重排：`## 八、统计` → `## 九、统计`，新增 `| Shortcut | 1 | 0 | **1** |`，合计 T0=15/T1=15/总 30 行（说明总 30 行对应 runner Manual 14 条）；`## 九、执行记录` → `## 十、执行记录`；§1.4 更新。设备验证后追加 P5 行（total=34 等）。
- `notes/ohos-example-patches.md` 追加 D10 三示例条目。
- `notes/ohos-setup.md` 更新 p5 事实（menu/statusbar 不在默认 `OHOS_ABILITY_PACKAGES` 的历史描述修正；statusbar/menu workspace 重写；global-shortcut 已删除；multi-modal binding api-14 风险）。

## Risks and Trade-offs

- 菜单 UiContext 挂载：插件可能需要 UI 上下文；若 window 尚未 attach，错误归为 `NotReady`/`WindowUnavailable`/`BridgeUnavailable` 并由 manual 验证；自动用例 `menu.visible` 在 runner 已挂载窗口后执行。
- 状态栏设备形态：API<14 报 `ApiTooLow`、设备不支持报 `Unsupported`；自动用例 `tray.add` 对这些错误 Skip；API26 真机用于验证。ownership 错误归为 `Ownership` 并文档化。
- `ohos-multi-modal-input-binding` `api-14` feature 直接链接 InputKit 符号：低 API 设备可能加载失败；目标设备为 API 26（3QC0124C11000038），记录最低 API14 前提与风险，不新增运行时检测。
- 4200002/4200003 冲突：自动用例 `shortcut.register` 将 `Conflict` 判为 Skip，Manual 覆盖。
- 插件版本：menu/statusbar 已核实 `1.0.0-beta.10`；vendoring 的 workspace spec 重写由 CLI 保证（menu 与 statusbar 均需）。
- 无 tokio/主线程不可 block_on：`init_menu_bar` 与事件转发都在工作线程/标准线程；不引入异步 runtime。
- `#![deny(missing_docs)]`：所有新 public 项需文档；OHOS re-export 需保持桌面导出不缺失。
- release 不含测试钩子：`simulate_menu_click`/`query_*` 仅 `autotest + ohos`。
- 范围偏差：新增文件与 CLI/notes/runner 面需在 phase 门禁由 PM/用户确认更新 roadmap；SC3 已按上游删除 global-shortcut 事实重新决策。
- 共享文件（`lib.rs`/`Cargo.toml`/`app.rs`）由 PM 在 Wave 合并时处理冲突；不触碰签名与 `.mcp.json`/`.cargo/config.toml`/`.botgate-gate/`。

## Migration Plan

- 无持久数据迁移。
- 公开面追加：OHOS `menubar`/`trayicon` 公开模块与类型、`ShortcutRegistryError::{Unsupported,Conflict}`（`#[non_exhaustive]` 保持）、OHOS `HotKey`/`HotkeyError`/`GlobalHotKeyManager`/`GlobalHotKeyEvent`/`accelerator` 类型 re-export；桌面导出与 iOS/Android 导出保持不变（`trayicon` 仅桌面三平台 + OHOS）。
- OHOS `Config::with_menu` 从无效变为生效；`mobile_shortcut.rs` OHOS no-op 移除（行为从静默 Ok 变为真实注册/明确错误）。
- 回退：OHOS 专属代码均在 `#[cfg(target_env = "ohos")]`；非 OHOS 编译面不变。

## Open Questions

无（设计决策已收敛）；需门禁确认项见“范围偏差与 SC3 重新决策”。

## Test Design

### 测试策略

- 纯逻辑（`accelerator.rs`/`menu_model.rs` + `trayicon.rs` 校验/分类 + `shortcut.rs` 错误映射）用全平台单元测试（host `cfg(test)` 可编译），验证精确错误文案、映射、格式化与错误分类；不依赖设备。
- 运行时/接线用 runner 自动与副作用用例（仅 OHOS 执行，非 OHOS `Skip`），依赖设备能力不足时 `Skip` 且不 fail；Manual 面板与 manual notes 覆盖需人工确认的交互。
- 08-apis 三个示例在 runner 中挂载运行（验证编译/顶层渲染/无 panic），不额外断言示例内部 UI 文本。
- CLI 测试覆盖三注册面（包表/工厂/模板/workspace 重写/vendor prune/依赖守卫）；notes 更新通过人工审阅 + 结构自检。
- 运行命令：`cargo test -p dioxus-desktop --lib`（非 OHOS 纯逻辑）；OHOS 目标：`cargo test --target aarch64-unknown-linux-ohos --features autotest -p dioxus-desktop`（如 host 限制则 `cargo check` + 真机 runner `dx run` 执行 Auto/SideEffect 用例）；CLI：`cargo test -p dioxus-cli ohos`。

### Runner 用例清单

| 用例 ID | 类型 | 行为/断言 | Skip 条件 |
|---|---|---|---|
| `menu.simulate_click` | Auto | 安装含 `runner-menu-click` 的菜单 → `query_menu_items` 含该 id → 经 `window().create_wry_event_handler` 捕获 `UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick{menu_id:"runner-menu-click"})` | 非 OHOS |
| `menu.visible` | SideEffect | 安装菜单 → `menubar_visible == Ok(true)` → 隐 `false` → 显 `true` → `popup_menu(NaN,0.0)` 返回 `Err(InvalidPosition)` | 非 OHOS |
| `shortcut.register` | Auto | `HotKey::from_str("ctrl+shift+f12")` → `window().create_shortcut` 返回 `Ok(handle)` → `handle.remove()` | 非 OHOS；返回 `Unsupported`/`Conflict` 时 Skip |
| `tray.add` | SideEffect | fixture `size=2`、white 16 字节、tips `"runner tray"` `add` 成功 → `query_statusbar_items` 1 项匹配 → `remove` → 查询 0 项 | 非 OHOS；返回 `Unsupported`/`ApiTooLow` 时 Skip |
| `menu.runtime` | Manual | 手动验证默认/自定义菜单渲染与点击 | 保留 Manual |
| `tray.statusbar` | Manual | 手动验证状态栏图标/菜单点击 | 保留 Manual |
| `shortcut.manual` | Manual | 手动验证 `ctrl+s` 前台/失焦回调 | 新增 Manual |

### Spec → Test 映射表

| Scenario | Test Function | Type | 期望值（可判定） | 期望值来源 |
|---|---|---|---|---|
| 嵌套子菜单与合成 id 映射 | `menu_item_data_maps_nested_submenu` | UT | 顶层 `"File"` 项 `item_type=="submenu"`、`id=="__dioxus_submenu_0"`、`submenu_items.len()==2`；显式子项保持 `"open"`；无 id 子菜单 `id=="__dioxus_submenu_<n>"` 按 preorder 递增 | plugin-menu `MenuItemData` 结构 + design D4 合成 id 规则（spec 场景 1） |
| 勾选/图标/加速键转换 | `menu_item_data_maps_check_and_accelerator` | UT | Check：`item_type=="check"`、`checked==Some(true)`；无图标 Item：`item_type=="item"`；设 `icon` 的 Item：`item_type=="icon"`；`MenuItem::with_id(...,Some("shift+ctrl+s"))` 产出 `accelerator==Some("ctrl+shift+s")`、`accelerator_display_only==None` | plugin-menu ArkTS `accelerator_matcher` 规范串规则 + 2.6 字段名 |
| 预定义动作映射 | `menu_item_data_maps_predefined_types` | UT | 22 个 `PredefinedType::as_str()` 逐一等于 `separator,copy,cut,paste,selectAll,undo,redo,minimize,maximize,fullscreen,recover,restore,destroyWindow,close,quit,about,hide,hideOthers,showAll,services,bringAllToFront,none`；`kind==Separator` 产出 `item_type=="separator"`、`text==None`；其他产出 `item_type=="predefined"`、`predefined_type==Some(<str>)`；仅 About 且 metadata Some 时 `about_metadata.is_some()` | plugin-menu ArkTS `PredefinedType` 22 值定义 + wire 字段 |
| 菜单栏设置与查询 | `menu.simulate_click` + `menu.visible`（runner） | Auto/SideEffect | `query_menu_items()` 返回 Vec 含 `id=="runner-menu-click"`；`set_menubar` 返回 `Ok(())` | design D5（oracle：runner 真机执行结果；插件 `is_menubar_visible` 语义） |
| 弹窗坐标校验 | `menu.visible`（runner） | SideEffect | `popup_menu(&menu,&window(),f64::NAN,0.0).await == Err(MenuError::InvalidPosition)`；Display `"menu coordinates must be finite"` | spec 场景 + design D4 Display 表 |
| 菜单栏可见性 | `menu.visible`（runner） | SideEffect | 调用序列返回 `Ok(true)`、`Ok(false)`、`Ok(true)`（3 次 `menubar_visible` 读数分别为 true/false/true） | plugin-menu `is_menubar_visible` 缓存语义 |
| 执行预定义动作 | `predefined_request_uses_action_string` | UT | `execute_predefined(PredefinedType::Undo,..)` 构造 `MenuPredefinedRequest{action:"undo".into(), window_id:Some(<key>)}`；`Close` → `"close"`；`About` → `"about"` | plugin-menu `MenuPredefinedRequest` 字段 + `as_str()` 映射表 |
| 菜单错误分类 | `menu_error_classification_is_exact` | UT | `"MenuBridgePlugin is not registered..."`→`BridgeUnavailable`；`"No menu window 'main'"`→`WindowUnavailable`；`"Menu attachment was cancelled"`→`NotReady`；`"Menu plugin rejected the requested operation"`→`Plugin`；Display 分别等于 5 条固定字符串 | plugin-menu Rust/ArkTS 错误字面量（Context 已列） |
| 模拟菜单点击事件到达 | `menu.simulate_click`（runner） | Auto | `create_wry_event_handler` 捕获到的 `menu_id=="runner-menu-click"`，轮询窗口 40×50ms 内到达 | spec 场景 + design D5 同通道发送器 |
| 未注册时模拟点击报错 | `simulate_click_without_registration_errors` | UT（钩子逻辑）/Manual | `Err("menu event sender is not registered")`；断连 `Err("menu event sender is disconnected")` | design D5 钩子错误字符串 |
| 菜单钩子仅 autotest 存在 | `menu_test_hooks_are_gated` | 编译检查 | `cargo check`（无 autotest，OHOS）中 `simulate_menu_click`/`query_menu_items` 不可见；`use_menu_event_handler` 可见 | spec 场景 + design D5 cfg |
| 默认菜单与 Config 菜单覆盖 | `default_menu_matches_desktop_structure` | UT | Window 子菜单含 Fullscreen/Hide/HideOthers/ShowAll/Maximize/Minimize/Close/Quit 与 2 个 separator；Edit 含 Undo/Redo/Cut/Copy/Paste/SelectAll 与 2 个 separator；`debug=true` 时 Help 含 id `dioxus-toggle-dev-tools` 文本 `"Toggle Developer Tools"` 与 `dioxus-float-top` 文本 `"Float on Top (dev mode only)"` | desktop `menubar.rs` 默认菜单 + plugin-menu 默认 Help id |
| 图标校验与固定错误 | `tray_icon_validation_messages_are_exact` | UT | size=0 → `"tray icon size must be positive"`；white/black None → `"tray icon requires white or black RGBA data"`；size=2 且 white len=15 → `"tray icon RGBA length must equal size * size * 4"` | design D6 固定文案（依据 plugin-statusbar ArkTS 校验语义） |
| 悬停提示 UTF-16 限制 | `tray_hover_tips_limits_utf16_units` | UT | 128 个 ASCII 字符 `Ok`；129 个 `Err("tray hover tips must be at most 128 UTF-16 code units")`；`""` `Ok` 且 `to_add_payload().hover_tips==None`；64 个 emoji（128 UTF-16 码元）`Ok`，65 个（130）`Err` | plugin-statusbar ArkTS `hover_tips.length > 128` 语义 |
| 添加载荷与默认快捷操作 | `tray_add_payload_maps_defaults_and_tips` | UT | 默认 payload：`ability_name=="EntryAbility"`、`title=="App"`、`height==200`、`module_name==Some("entry")`、`loading_status==None`；hover_tips 空串→None，`"hi"`→Some("hi") | plugin-statusbar `QuickOperation::default()`（crates/plugin-statusbar/src/lib.rs） |
| 菜单图标选项校验 | `tray_menu_options_icon_validation` | UT | icon_rgba Some 且宽高 None、len=24*24*4 → `Ok`；len=10 → `Err("tray menu item icon RGBA length must equal width * height * 4")`；width=Some(0) → 同 Err；selected Some(true/false) 原样映射到 `StatusBarMenuItemOptions.selected` | plugin-statusbar ArkTS `createPixelMapFromRgbaWH`/默认 24 语义 |
| 添加查询移除 | `tray.add`（runner） | SideEffect | add Ok 后 `query_statusbar_items()` len==1、white.len()==16、black.len()==16、size==2、hover_tips==Some("runner tray")；remove Ok 后 len==0 | spec 场景 + design D7 shadow item 规则 |
| 更新图标菜单提示与预定义动作 | `tray_update_payloads_map_fields` | UT / Manual | `update_icon(size=1,white 4B)` → `StatusBarUpdateIconRequest{icon_size:1,white_icon:Some(4B),black_icon:None}`；`update_menu` 映射 `submenu→sub_menu`、`action→menu_action`、`selected→selected`；`update_tips("")` shadow `hover_tips==None`；`execute_predefined(Close)` action `"close"` | plugin-statusbar 请求类型字段（Context 已列）+ `PredefinedType::as_str()` |
| 状态栏错误分类 | `statusbar_error_classification_is_exact` | UT | `"... requires API level 14+ on OpenHarmony (current: 12)"`→`ApiTooLow{current:Some(12)}`；无 current→`ApiTooLow{None}`；能力不支持→`Unsupported`；ownership 两文案→`Ownership`；session 四类→`Session`；`"StatusBar plugin rejected the requested operation"`→`Plugin` | plugin-statusbar ArkTS/Rust 错误字面量（Context 已列） |
| 插件拒绝错误展示 | `tray_error_display_is_stable` | UT | 8 个 `TrayError` 的 Display 精确等于 D6 中 8 条模板（如 `InvalidInput("x")`→`"invalid tray item: x"`；`BridgeUnavailable`→`"the OHOS status bar bridge is not initialized"`） | design D6 Display 表 |
| 图标点击事件映射 | `statusbar_event_thread_maps_icon_click` / Manual | UT（逻辑）/Manual | `"leftClick"`→`LeftClick`；`"rightClick"`→`RightClick`；`"middleClick"` 丢弃且不发送事件 | plugin-statusbar ArkTS `click_type` 取值 + design D7 |
| 菜单点击事件映射 | `statusbar_event_thread_maps_menu_click` / Manual | UT（逻辑）/Manual | `MenuClick{menu_code:"actions"}` 发送 `TrayMenuEvent{menu_code:"actions"}` | plugin-statusbar `StatusBarClickEvent::MenuClick` |
| 托盘左键显示窗口 | `tray_left_click_shows_windows` / Manual | UT（app handler）/Manual | `LeftClick` 且 `tray_icon_show_window_on_click==true` → 所有 webview 调用后可见且聚焦；`RightClick` 或开关 false → 不调用 | desktop `handle_tray_icon_event` 行为对齐 |
| 托盘事件钩子分发 | `tray_hooks_dispatch_ohos_variants` / Manual | UT/Manual | icon handler 仅收到 `OhosTrayIconEvent`，menu handler 仅收到 `OhosTrayMenuEvent`；其它事件不触发 | design D7 hooks 过滤规则 |
| 加速键规范化与别名 | `accelerator_parses_canonical_order_and_aliases` | UT | `"shift+ctrl+pgdn"`→`"ctrl+shift+pagedown"`；`"control+option+escape"`→`"ctrl+alt+esc"`；`"cmd+return"`→`"super+enter"`；`"meta+f12"`→`"super+f12"` | plugin-menu ArkTS `normalizeAccelerator` + key 表 |
| 非法加速键错误 | `accelerator_rejects_invalid_tokens` | UT | `""`→`"empty accelerator"`；`"ctrl+"`→`"missing key"`；`"ctrl+shift"`→`"missing key"`；`"ctrl+ctrl+a"`→`"duplicate modifier 'ctrl'"`；`"ctrl+bogus"`→`"unsupported key 'bogus'"`；`"ctrl++a"`→`"empty modifier segment"`；`"foo+a"`→`"unsupported token 'foo'"` | design D2 错误表（spec 场景同步） |
| HotKey 修饰键数量与 id | `hotkey_spec_requires_one_or_two_modifiers` + `hotkey_id_is_stable_and_unique` | UT | `"a"`→Err `"shortcut requires at least 1 modifier"`；`"ctrl+shift+alt+a"`→Err `"shortcut supports at most 2 modifiers"`；`"ctrl+shift+a"` 两次解析 id 相等；`"ctrl+shift+a"` 与 `"ctrl+shift+b"` id 不等；`"ctrl+shift+a"` 与 `"ctrl+alt+a"` id 不等 | design D2/D3 id 公式 |
| OHOS keycode 与 pre_keys | `ohos_keycodes_match_inputkit` + `pre_keys_follow_modifier_order` | UT | `A→2017`、`Z→2042`、`Digit0→2000`、`F12→2101`、`Esc→2070`、`PageUp→2068`、`Backspace→2055`、`Del→2071`、`Left→2014`；`ctrl+shift+f12` pre_keys `[2072,2047]`、final 2101、repeat false；`super+a` pre_keys `[2076]` | InputKit keycode 常量表（Context）+ plugin-menu ArkTS `del/backspace` 映射 |
| 注册仅 Pressed 与注销 | `shortcut.register`（runner）+ `callback_emits_pressed_only` | Auto/UT | runner：`create_shortcut("ctrl+shift+f12")` Ok 且 remove 不 panic；UT：注册回调触发后状态轨迹只含 `[Pressed]`，无 `Released`；注销后 handler 计数不再增加 | `ohos-multi-modal-input-binding` 无 release 事件（Context） |
| 重复与未注册错误 | `duplicate_registration_is_rejected` | UT | 同 `HotKey` 第二次 `register`→`AlreadyRegistered(id)` Display `"global shortcut is already registered (id {id})"`；`unregister` 未注册→`NotRegistered(id)` Display `"global shortcut is not registered (id {id})"` | design D3 固定文案（同 desktop global-hotkey 语义） |
| InputKit 错误码转译 | `shortcut_error_classification_maps_inputkit_codes` | UT | 801→`Unsupported("global shortcut is not supported by the current keyboard device (error 801)")`；4200002→`Conflict("...occupied by the system (error 4200002)")`；4200003→`Conflict("...occupied by another application (error 4200003)")`；401→`Invalid("global shortcut arguments were rejected (error 401)")`；999→`Backend{code:Some(999),message:"InputKit API failed with error code 999"}`；`CommonError("bad")`→`Backend{code:None,message:"Common error: bad"}` | InputKit 错误码表（Context）+ `InputError::Display` |
| 快捷键错误 Display | `shortcut_registry_error_display_is_stable` | UT | `InvalidShortcut("x")`→`"invalid shortcut: x"`；`Unsupported("y")`→`"global shortcut unsupported: y"`；`Conflict("z")`→`"global shortcut conflict: z"`；`Other(e)`→`e.to_string()` | design D3 Display 表 |
| 原生回调到快捷键事件 | `native_callback_forwards_to_event_loop` | UT/Manual | 原生回调闭包产生 `GlobalHotKeyEvent{id, state:Pressed}`，事件循环分发 `OhosHotKey` 后 `call_handlers` 命中对应 id 的回调 1 次 | design D3/D8 |
| use_global_shortcut 非法输入不 panic | `invalid_shortcut_string_returns_error` | UT | `"not a shortcut"` 通过 `IntoAccelerator` 得到 invalid `HotKey`；`create_shortcut` 返回 `Err(ShortcutRegistryError::InvalidShortcut(_))`，无 panic | design D3 invalid carrier |
| OHOS UserWindowEvent 分发 | `launch_ohos_dispatches_ohos_events` | UT/编译检查 | match 的 4 个 OHOS arms 分别调用 `handle_ohos_menu_event`/`handle_ohos_tray_icon_event`/`handle_ohos_tray_menu_event`/`handle_ohos_hotkey`；无 wildcard 吞掉 OHOS 事件 | design D8 variants |
| 插件注册顺序与幂等 | `ohos_plugin_registration_order_is_idempotent` | UT/编译检查 | `setup_ohos_runtime` 中 `MenuBridgePlugin` 先于 `StatusBarBridgePlugin`，均用 `registered_plugin::<T>()` 判空；重复调用仅注册一次；错误仅 log | design D8 注册模式 + launch_ohos 现状 |
| 菜单事件发送器与转发 | `ut_menu_sender_error_strings_and_event_conversion` | UT | `simulate_click_error` 三种状态文案精确（未注册/已断开/正常）；click/open 事件分别转为 `OhosMenuEvent(ItemClick/WillOpen)` 对应的 `MenuEvent` | design D5 |
| 状态栏事件订阅与转发 | `statusbar_subscription_forwards_events` | UT/Manual | 订阅事件经线程转成 `OhosTrayIconEvent`/`OhosTrayMenuEvent`；`subscribe_events` 失败时不设置 `CLIENT` | design D7 |
| 内置菜单动作与托盘左键行为 | `builtin_menu_actions_and_tray_click` | UT/Manual | `dioxus-float-top` 后 `float_all` 翻转且每窗口 `set_always_on_top(new)`；`dioxus-toggle-dev-tools` 切换 devtools；其它 id 无变化；左键且开关 true 显示+聚焦所有窗口 | desktop `app.rs` `handle_menu_event`/`handle_tray_icon_event` + design D5/D7 |
| OHOS 事件钩子分发 | `ohos_event_hooks_dispatch` | UT/Manual | 各 handler 只在 `tick` 的 `apply_event` 阶段被调用一次；收到的引用类型为对应事件；非对应事件不调用 | design D5/D7 hooks |
| 钩子 cfg 隔离与非 OHOS 不变 | `ohos_event_code_is_cfg_gated` | UT/编译检查 | 非 OHOS 构建中无 `OhosMenuEvent`/`OhosTray*`/`OhosHotKey` variants 与 OHOS re-export；`trayicon` 仅 windows/linux/macos + OHOS；desktop muda/hook 测试全通过 | design D1/D8 + lib.rs 现状 |
| 无线程阻塞与无 tokio | `ohos_event_paths_avoid_tokio` | 代码审查/编译检查 | OHOS target 依赖无 `tokio`；`init_menu_bar` 在 `std::thread::spawn` 中执行 `futures::executor::block_on`；事件线程为 `std::thread` + crossbeam；主线程无 `block_on` | design D5/D7/D8 约束 |
| 包注册表与模板工厂 | `every_bridge_factory_is_registered` + `ohos_ability_package_names_are_unique` | CLI UT | `OHOS_ABILITY_PACKAGES.len()==14`（插件 13），含 menu/statusbar 两项且包名唯一；工厂含 `new MenuPlugin()`/`new StatusbarPlugin()`；模板包含两者 import 且 Menu 索引早于 Statusbar | plugin manifests（版本/名称）+ EntryAbility 模板 |
| 桌面依赖与 CLI 守卫测试 | `every_bridge_crate_is_a_desktop_ohos_dependency` + `every_bridge_crate_is_a_desktop_ohos_dependency` 扩展 | CLI UT | desktop OHOS 依赖含两插件 path、`ohos-multi-modal-input-binding` version 0.1.3 且 feature 含 `api-14`、`crossbeam-channel`；`vendored_plugins_do_not_declare_request_permissions` 断言 `checked==13` | packages/desktop/Cargo.toml + ohos_manifest.rs 现有测试 |
| vendored workspace 重写与 prune | `workspace_specs_are_rewritten_for_vendored_plugins` + vendor prune UT | CLI UT | menu 的 `@ohos-rs/ability: workspace:*`→`file:../../native_ability`；statusbar 的 ability→`file:../../native_ability`、menu→`file:../menu`；prune 结果保留 `vendor/plugins/menu` 与 `vendor/plugins/statusbar` | plugins/*/oh-package.json5 实际依赖 + request.rs rewrite 逻辑 |
| menu.simulate_click 用例 | runner 列表测试 | UT | `all()` 中 `id=="menu.simulate_click"`、`category=="Auto"`、`timeout==10s`、非 OHOS 返回 `Skip` | design D11 + spec 场景 |
| menu.visible 用例 | runner 列表测试 | UT | `id=="menu.visible"`、`category=="SideEffect"`、`timeout==10s`、非 OHOS `Skip` | design D11 + spec 场景 |
| shortcut.register 用例 | runner 列表测试 | UT | `id=="shortcut.register"`、`category=="Auto"`、`timeout==10s`；`Unsupported`/`Conflict` 返回 `Skip(消息)`；`Ok` 移除返回 Pass | design D11 + spec 场景 |
| tray.add 用例 | runner 列表测试 | UT | `id=="tray.add"`、`category=="SideEffect"`、`timeout==10s`；`Unsupported`/`ApiTooLow` 返回 `Skip(消息)`；成功 add/query/remove 返回 Pass | design D11 + spec 场景 |
| Manual 用例注册与面板 | runner 列表测试 + 手动 | UT/Manual | `all()` 含 Manual `menu.runtime`、`tray.statusbar`、`shortcut.manual`（各 5s）；Manual 面板含 3 组控件 | design D11 + manual notes |
| 三个示例的 patch 与挂载 | runner 示例挂载测试 / 编译 | UT/Manual | `catalog` 含 `custom_menu`/`shortcut`/`multiwindow_with_tray_icon`；`example_view!` 与 `views/example.rs` match 覆盖三 id；`notes/ohos-example-patches.md` 含三条目 | design D10/D12 + notes |
| 手动归档章节与统计 | 人工审阅 / 结构检查 | Manual | 存在 `## 八、Shortcut（全局快捷键）` 且 1 行；统计 Shortcut 1 行、合计 T0=15/T1=15/总 30；章节编号为九（统计）/十（执行记录）；§1.4 写明后续 phase Shortcut 已追加 | design D12 + manual-tests 现有结构 |
| 回归与范围门控 | `cargo test --lib` 非 OHOS + CLI 测试 | UT | 非 OHOS 既有测试全通过；`grep` 无 `plugin-global-shortcut` 引用；OHOS target 无 `tokio`；无 autotest 时测试钩子不可见 | design D1/D9 约束 |

### 补充边界 UT

- `synthetic_ids_use_preorder_ordinal`：混合 item/submenu/separator/predefined 的 preorder ordinal 与合成 id。
- `window_key_mapping_is_exact`：Some(0)→`"main"`；Some(5)→`"5"`；None/负数→`WindowUnavailable`。
- `menu_error_display_is_stable`：5 个 `MenuError` 变体 Display 固定文案。
- `accelerator_display_is_stable`：canonical 串 round-trip（parse → display → parse 相同）。
- `accelerator_key_alias_table_covers_menu_inputs`：所有别名解析到期望 `AcceleratorKey`；`+` 被拒绝。
- `about_metadata_only_attached_to_about_predefined`：非 About 预定义忽略 metadata。
- `tray_struct_field_types_match_plugin`：`TrayQuickOperation.loading_status` 为 `Option<bool>`、`TrayMenuItemOptions.selected` 为 `Option<bool>`、`TrayMenuItem.menu_code`/`action` 为 Option、`TraySubMenuItem.sub_title` 映射正确。
- `menu_event_variants_clone_eq` / `tray_event_variants_clone_eq`（事件类型 trait 约束）。

## Task Signals

tags: [async, ohos]
routed_skills: [rust-async, rust-ohos]
