# ohos-menu-tray-shortcut-verification Specification

## Purpose
TBD - created by archiving change ohos-capability-completion-p5. Update Purpose after archive.

## Requirements

### Requirement: CLI 三注册面与依赖守卫

CLI SHALL 将 `plugin-menu` 与 `plugin-statusbar` 纳入 `OHOS_ABILITY_PACKAGES`、`OHOS_PLUGIN_FACTORIES` 与 `EntryAbility.ets.hbs` 模板，并在 vendoring 时重写 menu 与 statusbar 的 `workspace:*` 依赖（`@ohos-rs/ability`→`file:../../native_ability`，statusbar 的 `@ohos-rs/ability-plugin-menu`→`file:../menu`）；桌面 crate 的 OHOS 依赖 MUST 包含两个插件 crate（`../../../deps-tauri3/openharmony-ability/crates/plugin-*`）、`ohos-multi-modal-input-binding`（`0.1.3`，`api-14`）与 `crossbeam-channel`；守卫测试 MUST 校验 13 个 vendored 插件与依赖列表。

#### Scenario: 包注册表与模板工厂

- **WHEN** 检查 `OHOS_ABILITY_PACKAGES`、`OHOS_PLUGIN_FACTORIES` 与生成的 `EntryAbility.ets.hbs`
- **THEN** 包表包含 `plugins/menu`/`plugins/statusbar`（共 14 项，13 插件，版本 `1.0.0-beta.10`）；工厂包含 `MenuPlugin`/`StatusbarPlugin`；模板导入并按 menu 先于 statusbar 的顺序注册 `LazyPlugin`；包名唯一性测试通过

#### Scenario: 桌面依赖与 CLI 守卫测试

- **WHEN** 运行 `every_bridge_crate_is_a_desktop_ohos_dependency` 与 vendored 权限守卫测试
- **THEN** 桌面 OHOS 依赖包含两个插件 crate、`ohos-multi-modal-input-binding = 0.1.3`（feature `api-14`）与 `crossbeam-channel`；vendored 插件 manifest 无 `requestPermissions` 且计数为 13

#### Scenario: vendored workspace 重写与 prune

- **WHEN** 处理 menu 与 statusbar 的 `oh-package.json5`（两者均含 `@ohos-rs/ability: workspace:*`，statusbar 另含 `@ohos-rs/ability-plugin-menu: workspace:*`），并执行 vendor prune
- **THEN** menu 的 ability 依赖与 statusbar 的 ability 依赖均重写为 `file:../../native_ability`，statusbar 的 menu 依赖重写为 `file:../menu`；menu 与 statusbar 目录均被保留

### Requirement: Runner 自动/副作用/手动用例与示例

Runner SHALL 注册 OHOS `menu.simulate_click`（Auto）、`menu.visible`（SideEffect）、`shortcut.register`（Auto，环境不支持或冲突时 Skip）、`tray.add`（SideEffect，不支持或低 API 时 Skip）以及 Manual `menu.runtime`、`tray.statusbar`、`shortcut.manual`；Manual 面板 SHALL 提供菜单/托盘/快捷键控件；08-apis 的三个示例 MUST 适配 OHOS 并挂载到 runner 目录。

#### Scenario: menu.simulate_click 用例

- **WHEN** 在 OHOS 上运行 `menu.simulate_click`
- **THEN** 安装含 `runner-menu-click` 的自定义菜单、断言 `query_menu_items` 含该 id、经 `simulate_menu_click` 注入后 `window().create_wry_event_handler` 捕获对应 `ItemClick` 并返回 Pass；非 OHOS 返回 Skip；超时或错误返回 Fail 并尽量恢复默认菜单

#### Scenario: menu.visible 用例

- **WHEN** 在 OHOS 上运行 `menu.visible`
- **THEN** 断言可见性依次为 true/false/true 且 `popup_menu` 非有限坐标返回 `InvalidPosition`，成功为 Pass；非 OHOS Skip；状态不符为 Fail

#### Scenario: shortcut.register 用例

- **WHEN** 在 OHOS 上运行 `shortcut.register`
- **THEN** 注册 `ctrl+shift+f12` 成功并移除返回 Pass；`Unsupported` 或 `Conflict` 返回 `Skip` 并携带错误消息；非法或其他错误返回 Fail；非 OHOS Skip

#### Scenario: tray.add 用例

- **WHEN** 在 OHOS 上运行 `tray.add`
- **THEN** 添加 fixture 托盘项后 `query_statusbar_items` 返回一致项，移除后为空并返回 Pass；`Unsupported` 或 `ApiTooLow` 返回 `Skip` 并尽量移除；其他错误或断言失败返回 Fail；非 OHOS Skip

#### Scenario: Manual 用例注册与面板

- **WHEN** 枚举 runner 用例列表和 Manual 面板
- **THEN** `menu.runtime`、`tray.statusbar`、`shortcut.manual` 均为 Manual 且 `shortcut.manual` 已注册；Manual 面板在 OHOS 提供菜单安装/显隐/弹窗、托盘添加/移除/更新与快捷键注册控件并追加操作日志

#### Scenario: 三个示例的 patch 与挂载

- **WHEN** 构建并挂载 `custom_menu`、`shortcut`、`multiwindow_with_tray_icon` 示例
- **THEN** 三者均导出 `pub fn app` 且 OHOS 分支使用 OHOS 菜单/快捷键/托盘 API；runner 的示例列表、视图分发与 catalog 均包含三者；`notes/ohos-example-patches.md` 记录三者条目

### Requirement: Manual 归档与回归门控

Manual 归档文档 SHALL 新增 Shortcut 章节并更新 Menu/Tray 行、统计与执行记录编号；验证 MUST 保证非 OHOS 行为与测试不变、范围不引入已删除插件或 tokio。

#### Scenario: 手动归档章节与统计

- **WHEN** 审阅 `notes/manual-tests-ohos.md`
- **THEN** 存在 `## 八、Shortcut（全局快捷键）` 章节及 `shortcut.manual` 行；统计表新增 Shortcut 1 行，合计 T0=15、T1=15、总 30 行（对应 runner Manual 14 条）；后续章节编号为九（统计）与十（执行记录）；§1.4 已更新

#### Scenario: 回归与范围门控

- **WHEN** 运行非 OHOS 单元测试与 CLI OHOS 测试
- **THEN** 既有非 OHOS 测试全部通过；代码库无 `plugin-global-shortcut` 依赖、无 tokio OHOS 依赖；OHOS 专属代码均由 `#[cfg(target_env = "ohos")]` 隔离；release 构建不包含测试钩子
