# Proposal — ohos-capability-completion-p5

## Why

Phase 5 对应 master roadmap 的“菜单、托盘、全局快捷键”，范围差距 #18、#19、#20。
p3/p4 已完成 OHOS 运行时底座与能力桥接，p6 已完成窗口/多窗口/输入/WebView 复验，但：

- `packages/desktop/src/menubar.rs` 在 OHOS 仍是 `DioxusMenu = ()`、`init_menu_bar` 为 no-op、
  `default_menu_bar` 返回空，`webview.rs` 的菜单分支显式排除 OHOS；`Config::with_menu`
  在 OHOS 上实际不生效。
- `packages/desktop/src/trayicon.rs` 没有 OHOS 版本（`lib.rs` 的 `pub mod trayicon` 只在桌面
  cfg 下编译），没有状态栏托盘模型/运行时/事件。
- `packages/desktop/src/shortcut.rs` 在 OHOS 走 `mobile_shortcut.rs` 的 no-op 存根：
  `GlobalHotKeyManager::register` 返回 `Ok(HotKey)` 但不注册任何快捷键，`HotKey::from_str`
  永远成功，也没有快捷键事件；`use_global_shortcut` 静默无效。
- `app.rs`/`launch_ohos.rs` 跳过 OHOS 的 menubar/tray/hotkey 事件，`UserWindowEvent` 没有
  OHOS 变体；`launch_ohos.rs` 未注册 `MenuBridgePlugin`/`StatusBarBridgePlugin`。
- CLI 的三注册面（`OHOS_ABILITY_PACKAGES`、`EntryAbility.ets.hbs`、desktop OHOS 依赖）没有
  `plugin-menu`/`plugin-statusbar`；08-apis 的 `custom_menu.rs`/`shortcut.rs`/
  `multiwindow_with_tray_icon.rs` 未适配/挂载；manual 归档的 Menu/Tray 两行仍是 p5 占位，
  缺少 Shortcut 章节。

**重要事实（SC3 重新决策）**：上游 #140 已删除 `plugin-global-shortcut` 与
`openharmony-ability-plugin-global-shortcut`，当前 `openharmony-ability` 仓库不存在该插件。
OHOS 全局快捷键改用 Rust crate `ohos-multi-modal-input-binding` 0.1.3（`HotkeySpec`/
`HotkeyMonitor`/`system_hotkeys()`，`api-14` feature 直接链接 InputKit 符号）实现；菜单/托盘
分别映射现有 `plugin-menu` 与 `plugin-statusbar`（statusbar ArkTS 包依赖 menu 包）。

## What Changes

- **菜单（`plugin-menu` / `ohos.menu`）**
  - 新增 `packages/desktop/src/menu_model.rs`（全平台纯模型/转换/错误/事件）：`Menu`、
    `MenuEntry`、`MenuItem`、`CheckMenuItem`、`Submenu`、`PredefinedMenuItem`、
    `PredefinedType`（22 值）、`AboutMetadata`、`MenuItemData`（与插件 wire 同构的纯数据）、
    `MenuError`、`MenuEvent`；菜单树 → `MenuItemData`（嵌套子菜单、check、icon、predefined、
    加速键规范化、preorder 合成 id）；`default_menu(debug)` 与 `window_key`、
    `classify_menu_error` 纯逻辑。
  - `menubar.rs` 增加 `#[cfg(target_env = "ohos")]` 运行时：`set_menubar`、`popup_menu`、
    `set_menubar_visible`、`menubar_visible`、`execute_predefined`；`init` 创建 `MenuClient`、
    通过 `register_menu_event_sender` 设置插件 click/open sender 并转发 `MenuEvent` 到事件循环；
    `simulate_menu_click`/`query_menu_items` 测试钩子（仅 `autotest + ohos`）。
  - `config.rs`/`webview.rs`：OHOS 的 `DioxusMenu = menu_model::Menu`，`Config::with_menu`
    生效；`default_menu_bar` 生成与桌面同构的 Window/Edit/debug Help；`init_menu_bar` 在
    工作线程用 futures executor 调用 `set_menubar`，不阻塞主线程。
- **托盘（`plugin-statusbar` / `ohos.statusbar`）**
  - `trayicon.rs` 增加 `#[cfg(target_env = "ohos")]` 模型与运行时：`TrayIconImage`、
    `TrayQuickOperation`、`TrayMenuAction`、`TrayMenuItemOptions`、`TraySubMenuItem`、
    `TrayMenuItem`、`TrayItem`、`TrayAddPayload`、`TrayIconEvent`、`TrayMenuEvent`、
    `TrayError`；`add`/`remove`/`update_icon`/`update_menu`/`update_tips`/
    `execute_predefined`；`init` 创建 `StatusBarClient` 并 `subscribe_events()` 转发点击事件；
    `query_statusbar_items` 测试钩子（仅 `autotest + ohos`）；纯校验与
    `classify_statusbar_error` 错误分类。
- **全局快捷键（`ohos-multi-modal-input-binding`）**
  - 新增 `packages/desktop/src/accelerator.rs`（全平台纯逻辑）：加速键字符串解析与规范化为
    plugin-menu wire 串（`ctrl+shift+alt+super+key`）、键名集合、OHOS keycode 映射、
    `HotkeySpecData`、`HotKey` id 公式、InputKit 错误码映射（801/4200002/4200003/401）。
  - `shortcut.rs` 增加 OHOS 自有 `HotKey`/`Code`/`GlobalHotKeyManager`/`GlobalHotKeyEvent`/
    `HotkeyError`（`register`/`unregister`/`unregister_all` 与桌面签名一致）；`add_shortcut`
    映射错误、`call_handlers` 扩展到 OHOS；`ShortcutRegistryError` 新增 `Unsupported`/
    `Conflict` 并实现 `Display`/`Error`；删除 `mobile_shortcut.rs` 的 OHOS 分支（保留
    ios/android stub）。
- **事件接线（`ipc.rs`/`app.rs`/`launch_ohos.rs`/`hooks.rs`）**
  - `UserWindowEvent` 新增 OHOS 变体 `OhosMenuEvent(MenuEvent)`、
    `OhosTrayIconEvent(TrayIconEvent)`、`OhosTrayMenuEvent(TrayMenuEvent)`、
    `OhosHotKey(GlobalHotKeyEvent)`；`launch_ohos.rs` 分发到新的 `app.rs` handler；
    `setup_ohos_runtime` 幂等注册 `MenuBridgePlugin`、`StatusBarBridgePlugin`（menu 先于
    statusbar）并初始化事件转发。
  - 新增 OHOS hooks `use_menu_event_handler`、`use_tray_icon_event_handler`、
    `use_tray_menu_event_handler`（桌面同名 hook 保持不变）；OHOS 内置菜单 id
    `dioxus-toggle-dev-tools`/`dioxus-float-top` 与桌面一致处理；托盘左键在
    `tray_icon_show_window_on_click` 时显示/聚焦所有窗口。
- **CLI 与三注册面**
  - `OHOS_ABILITY_PACKAGES` 增加 `plugins/menu`（`@ohos-rs/ability-plugin-menu`，beta.10）与
    `plugins/statusbar`（`@ohos-rs/ability-plugin-statusbar`，beta.10）；
    `OHOS_PLUGIN_FACTORIES` 增加 `MenuPlugin`/`StatusbarPlugin`；`EntryAbility.ets.hbs` 导入
    并按 menu→statusbar 顺序注册；`rewrite_ohos_workspace_spec` 同时重写 statusbar 对
    `@ohos-rs/ability-plugin-menu` 的 `workspace:*` 为 `file:../menu`；
    `packages/desktop/Cargo.toml` OHOS target 增加两个插件 crate、
    `ohos-multi-modal-input-binding = { version = "0.1.3", features = ["api-14"] }` 与
    `crossbeam-channel = "0.15"`；更新 CLI 守卫测试（vendored 插件数 13、依赖列表等）。
- **runner、examples、文档**
  - runner 新增 `tests/menu.rs`/`tests/tray.rs`/`tests/shortcut.rs`，注册
    `menu.simulate_click`（Auto）、`menu.visible`（SideEffect）、`shortcut.register`（Auto，
    不支持/被占用时 Skip）、`tray.add`（SideEffect），保留/更新 Manual `menu.runtime`、
    `tray.statusbar`，新增 Manual `shortcut.manual`；Manual 面板增加菜单/托盘/快捷键控件。
  - 08-apis `custom_menu.rs`/`shortcut.rs`/`multiwindow_with_tray_icon.rs` 按两类 patch 规则
    适配并挂载到 runner（`examples/mod.rs`、`views/example.rs`、`catalog.rs`），记录到
    `notes/ohos-example-patches.md`。
  - `notes/manual-tests-ohos.md` 新增“八、Shortcut”章节，更新 Menu/Tray 两行、重排统计/
    执行记录章节（九/十）与统计表（Shortcut 1 行，总 30 行，T0=15/T1=15，Manual 14 条），
    设备验证后补执行记录。

## Capabilities

### New Capabilities

- `ohos-menu-runtime`: OHOS 菜单模型→`MenuItemData` 映射、菜单栏/弹窗/可见性/预定义操作、
  菜单错误分类、菜单事件与测试钩子、Config 菜单应用。
- `ohos-tray-statusbar`: OHOS 状态栏托盘模型/校验/映射、add/remove/update、错误分类、
  图标/菜单事件与 hook、左键显示窗口行为。
- `ohos-global-shortcut`: 加速键解析/规范化/OHOS keycode、HotKey 校验与 id、
  InputKit-backed 全局快捷键注册/注销/事件、错误码转译、`use_global_shortcut` 行为。
- `ohos-desktop-event-wiring`: `UserWindowEvent` OHOS 变体、`launch_ohos`/`app.rs` 事件分发、
  bridge 插件注册与事件转发、内置菜单动作、OHOS hooks 与 cfg/无线程阻塞约束。
- `ohos-menu-tray-shortcut-verification`: 三注册面（CLI/EntryAbility/Cargo）、runner 自动/
  副作用/手动用例、08-apis 三个示例的 patch 与挂载、manual 归档与统计更新、非 OHOS 回归门控。

### Modified Capabilities

无。

## Impact

- 代码：`packages/desktop/src/{accelerator.rs(新),menu_model.rs(新),menubar.rs,trayicon.rs,
  shortcut.rs,mobile_shortcut.rs,config.rs,webview.rs,lib.rs,ipc.rs,app.rs,launch_ohos.rs,
  hooks.rs}`、`packages/desktop/Cargo.toml`、`packages/cli/src/build/{request.rs,
  ohos_manifest.rs}`、`packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/
  EntryAbility.ets.hbs`。
- 示例与 runner：`examples/08-apis/{custom_menu.rs,shortcut.rs,
  multiwindow_with_tray_icon.rs}`、`examples/ohos/example-ohos-runner/src/{tests/*,
  views/manual.rs,examples/mod.rs,views/example.rs,catalog.rs}`。
- 文档：`notes/manual-tests-ohos.md`、`notes/ohos-example-patches.md`（`notes/ohos-setup.md`
  同步 p5 插件/快捷键事实，若需要）。
- 非 OHOS：桌面/移动的 muda/tray-icon/global-hotkey 路径与行为不变；所有 OHOS 专属行为在
  `#[cfg(target_env = "ohos")]` 下；不恢复已删除的 global-shortcut 插件，不引入 tokio
  （异步等待用 futures/futures-timer），不修改签名材料/不新增 ACL。
- 共享文件：`lib.rs`/`Cargo.toml`/`app.rs` 等为跨 phase 共享文件，由 PM 在 Wave 合并时处理。
