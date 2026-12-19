# Tasks — ohos-adaptation-fixes-p1

> 约定：每组先写测试/契约检查，再实现；实现后运行对应 host 测试。所有路径相对
> `D:\xuqiu\dioxus-ohos\dioxus`；`../deps-tauri3` 与 `../notes` 为工作区外参考/文档目录，
> 不纳入本仓提交。`[device]` 任务必须真机执行并记录到
> `../notes/manual-tests-ohos.md`，不可伪造 PASS。

## 1. Ability 当前句柄与默认 EventLoop 启动链（SC1）

- [ ] 1.1 在 host 可编译 `util.rs` 先写插件探测分类与可刷新槽位 UT（`Ok(Some)` 跳过、`Ok(None)` 注册、`Err` 失败，覆盖写/clear/with） — anchor: packages/desktop/src/util.rs::classify_plugin_probe, packages/desktop/src/util.rs::RefreshableSlot
- [ ] 1.2 在 deps-tauri3 ability 新增可刷新 `CURRENT_APP` 全局槽 (`set_current_app`/`current_app`) 并在 `OpenHarmonyApp::new` 写入；derive 生成的每次 init 刷新当前 app — anchor: ../deps-tauri3/openharmony-ability/crates/ability/src/app/mod.rs::current_app, ../deps-tauri3/openharmony-ability/crates/derive/src/lib.rs::ability
- [ ] 1.3 修改 tao OHOS `EventLoop::new` 回退 `current_app()`（显式 `with_openharmony_app` 优先） — anchor: ../deps-tauri3/tao/src/platform_impl/ohos/event_loop.rs::new
- [ ] 1.4 实现 `util.rs` helper；`launch_ohos` 用可刷新 `OHOS_APP`、`setup_ohos_runtime(&mut Config)` 在 `event_loop=None` 时构建事件循环并写回、无早退，13 个插件按探测分类注册（菜单先于状态栏），安装动态读取 `ohos_app()` 的 provider — anchor: packages/desktop/src/launch_ohos.rs::setup_ohos_runtime, packages/desktop/src/launch_ohos.rs::ohos_app, packages/desktop/src/util.rs::classify_plugin_probe
- [ ] 1.5 编译/静态核对默认 `LaunchBuilder::new().launch(App)` 路径无需显式 event_loop，并更新 runner/hello 示例如需 — anchor: examples/ohos/example-ohos-runner/src/lib.rs::openharmony, examples/ohos/hello-ohos/src/lib.rs::openharmony
- [ ] 1.6 companion 三处 deps-tauri3 改动（ability/derive、tao、wry）做 diff 审查，确认显式 app 优先与二次 init 刷新逻辑，记录审查证据 — anchor: ../deps-tauri3/wry/src/ohos/mod.rs::set_ohos_app
- [ ] 1.7 `[device]` 运行 `cargo check --target aarch64-unknown-linux-ohos -p dioxus-desktop`（需 `DIOXUS_OHOS_ABILITY_SRC`/SDK，缺环境记录跳过，不得当通过）；真机运行默认与显式 config 的 hello-ohos/runner smoke，断言取得 current_app、显式 app 优先、无 panic，记录 manual tests — anchor: ../notes/manual-tests-ohos.md

## 2. OHOS tokio runtime 隔离（SC2）

- [ ] 2.1 添加 feature/依赖门控：确保 `dioxus/desktop` 在 OHOS 不解析 `dioxus-desktop/tokio_runtime`，非 OHOS 桌面保留 tokio runtime；记录直接依赖 `dioxus-desktop(default)` 的 cfg 保护说明 — anchor: packages/dioxus/Cargo.toml, packages/desktop/Cargo.toml
- [ ] 2.2 调整 `packages/dioxus/Cargo.toml` target-specific `dioxus-desktop` 依赖并移除对 `dioxus-desktop/default` 的引用（冲突时采用设计回退 feature 方案） — anchor: packages/dioxus/Cargo.toml
- [ ] 2.3 将 `webview.rs` 三处 tokio runtime 使用及 `file_upload.rs` tokio import 收紧为 `all(feature = "tokio_runtime", not(target_env = "ohos"))` — anchor: packages/desktop/src/webview.rs::new, packages/desktop/src/file_upload.rs::FileDialogRequest
- [ ] 2.4 全仓静态核对 OHOS 路径无未门控 `Handle::current`/`tokio::spawn`/`spawn_blocking`，执行 `cargo tree --target aarch64-unknown-linux-ohos -p dioxus -e features` 并记录输出与 grep 证据 — anchor: packages/desktop/src/lib.rs

## 3. 外部 URL 统一与路径校验（SC3, SC8）

- [ ] 3.1 先写 URL/路径 host UT：合法 scheme、非法 URL、增强后的 reveal path 拒绝/通过用例 — anchor: packages/desktop/src/url.rs::validate_url, packages/desktop/src/url.rs::validate_reveal_path
- [ ] 3.2 实现统一 `url::open_url` 与 `open_url_detached`：OHOS 经插件（后台命名线程 + `futures::executor::block_on`），非 OHOS 经 `webbrowser`；强化 `validate_reveal_path`（空/控制字符/非绝对/`..`） — anchor: packages/desktop/src/url.rs::open_url, packages/desktop/src/url.rs::open_url_detached, packages/desktop/src/url.rs::validate_reveal_path
- [ ] 3.3 移除 `app.rs` 与 `webview.rs` 的直接 `webbrowser::open`，统一调用 `url::open_url_detached` — anchor: packages/desktop/src/app.rs::handle_browser_open, packages/desktop/src/webview.rs::new

## 4. DMA Buffer 与 asset-resolver 修复（SC4, SC5, SC7）

- [ ] 4.1 先写 asset-resolver host UT：无 tokio runtime 读取临时文件成功、缺失资产返回 IoError、无效路径/无父目录无 panic、`util.rs` 非 Clone provider 槽位覆盖 — anchor: packages/asset-resolver/src/lib.rs::read_asset_bytes, packages/asset-resolver/src/native.rs::get_asset_root, packages/asset-resolver/src/util.rs::RefreshableSlot
- [ ] 4.2 `disable_dma_buf` 及其调用改为 `cfg(all(target_os = "linux", not(target_env = "ohos")))`，移除 OHOS 编译路径 — anchor: packages/desktop/src/app.rs::disable_dma_buf, packages/desktop/src/app.rs::new
- [ ] 4.3 asset-resolver 移除 `read_asset_bytes` 的 `spawn_blocking` 与 `JoinError`/tokio 依赖，直接同步读取；`get_asset_root`/路径解析去 unwrap，Linux lib 扫描仅非 OHOS Linux 编译；新增 `src/util.rs` 槽位 — anchor: packages/asset-resolver/src/lib.rs::read_asset_bytes, packages/asset-resolver/src/native.rs::resolve_asset_path_from_filesystem, packages/asset-resolver/src/native.rs::get_asset_root, packages/asset-resolver/src/util.rs::RefreshableSlot
- [ ] 4.4 asset-resolver OHOS `PROVIDER` 改为可覆盖 `RwLock<Option<...>>`（`with` 语义与 util 一致），`read_rawfile` 使用最新 provider 并保持读取串行化、更新 provider 文档 — anchor: packages/asset-resolver/src/native.rs::set_provider, packages/asset-resolver/src/native.rs::read_rawfile

## 5. 快捷键生命周期、键映射（SC6）

- [ ] 5.1 先写 MockBackend host UT：register 失败不写表、unregister 失败保留、unregister_all 中途失败继续、remove_shortcut/remove_all 失败保留且表-monitor 一致、触发只产生 Pressed — anchor: packages/desktop/src/shortcut.rs::HotkeyTable, packages/desktop/src/shortcut.rs::HotkeyBackend
- [ ] 5.2 实现纯 `HotkeyTable<B>`/`HotkeyBackend` 与 OHOS `MonitorBackend`，修复 `GlobalHotKeyManager` 与 `ShortcutRegistry::remove_shortcut/remove_all` 泄漏/回滚/一致性问题 — anchor: packages/desktop/src/shortcut.rs::unregister, packages/desktop/src/shortcut.rs::unregister_all, packages/desktop/src/shortcut.rs::remove_all
- [ ] 5.3 先写 `AcceleratorKey`/`key_from_dioxus` host UT：新增键精确映射（`numpad0..9`=2103..2112、`pause`=2080、`capslock`=2074、`clear`=2108）、wire/keycode 唯一非零、既有映射与 `ctrl++` 拒绝保持 — anchor: packages/desktop/src/accelerator.rs::ACCELERATOR_KEY_INFO, packages/desktop/src/shortcut.rs::key_from_dioxus
- [ ] 5.4 增加 `AcceleratorKey` 变体与 OHOS KeyCode 元数据（SDK 来源注释、Clear 使用 NumLock-off 数字键盘 5=2108 并注释近似），补齐映射并移入 host 可测 helper；文档标注 `HotKeyState::Released` OHOS 不产生（遵守现有 ohos-global-shortcut Pressed-only spec） — anchor: packages/desktop/src/accelerator.rs::AcceleratorKey, packages/desktop/src/shortcut.rs::key_from_dioxus, packages/desktop/src/shortcut.rs::HotKeyState

## 6. 进程级句柄刷新与 init 失败复位（SC7）

- [ ] 6.1 先写 `RefreshableSlot` host UT 与 init 状态纯逻辑 UT（成功替换、失败复位、清空读取、精确未初始化错误串） — anchor: packages/desktop/src/util.rs::RefreshableSlot
- [ ] 6.2 实现 menubar `CLIENT`/sender 可刷新、事件转发线程重建；trayicon `CLIENT`/`ITEM` 可刷新与线程停止、spawn 失败清空；notification `CLIENT` 可刷新、init 失败置 None — anchor: packages/desktop/src/menubar.rs::init, packages/desktop/src/trayicon.rs::init, packages/desktop/src/notification.rs::init
- [ ] 6.3 deps-tauri3 wry `SYNC_APP` 改可覆盖刷新并更新读取路径；同步 companion repo `ljy9812/dioxus-ohos-deps` rev 与 `../notes/ohos-setup.md`、`patches/README.md` 契约（不将 deps 源码纳入 `patches/manifest.json`），记录 diff 与同步证据 — anchor: ../deps-tauri3/wry/src/ohos/mod.rs::set_ohos_app, ../notes/ohos-setup.md

## 7. 菜单竞态与 autotest 窗口键（SC7, SC8）

- [ ] 7.1 在 host 可编译模块先写 `MenuWriteCoordinator` 与 `MenuWindowRegistry` UT：默认/用户先后交错、用户失败不补写、窗口键 0/正/缺失精确错误、事件转换纯函数 — anchor: packages/desktop/src/menu_model.rs::MenuWriteCoordinator, packages/desktop/src/menu_model.rs::MenuWindowRegistry, packages/desktop/src/menu_model.rs::window_key
- [ ] 7.2 实现菜单写锁与序号协调器、snapshot 仅在成功后更新、默认初始化跳过被覆盖项；记录实际窗口键并让 `simulate_menu_click`/`query_menu_items` 使用它（缺失精确错误 `"menu window is not initialized"`） — anchor: packages/desktop/src/menubar.rs::set_menubar_key, packages/desktop/src/menubar.rs::init_menu_bar, packages/desktop/src/menubar.rs::simulate_menu_click, packages/desktop/src/menubar.rs::query_menu_items
- [ ] 7.3 让转发线程实际调用已公开的 `menu_event_from_click`/`menu_event_from_open` 消除无消费者死代码（二者本就是普通 pub 函数，无 test-only cfg，保持现状）；更新 runner menu 测试断言 — anchor: packages/desktop/src/menu_model.rs::menu_event_from_click, packages/desktop/src/menu_model.rs::menu_event_from_open, examples/ohos/example-ohos-runner/src/tests/menu.rs::menu_runtime

## 8. 桌面 API 缺陷与剪贴板/托盘规范（SC8）

- [ ] 8.1 先写 host UT：`DesktopFileData::name` 根路径、`PendingDesktopContext::resolve` canceled/成功、`window_ops::title_support`、`plugin_parent_window_id`、托盘点击内置动作 helper、托盘默认 `ability_name == ""`、剪贴板权限分类 downcast 正/负例 — anchor: packages/desktop/src/file_upload.rs::DesktopFileData::name, packages/desktop/src/desktop_context.rs::PendingDesktopContext::resolve, packages/desktop/src/file_dialog.rs::plugin_parent_window_id, packages/desktop/src/trayicon.rs::builtin_tray_click_action, packages/desktop/src/trayicon.rs::TrayQuickOperation, packages/desktop/src/clipboard.rs::clipboard_read_error
- [ ] 8.2 修复 `DesktopFileData::name`、`PendingDesktopContext::resolve`/IntoFuture 返回 Result、`drag` 错误日志（含 UT）、更新文档示例 — anchor: packages/desktop/src/file_upload.rs::DesktopFileData::name, packages/desktop/src/desktop_context.rs::resolve, packages/desktop/src/desktop_context.rs::drag
- [ ] 8.3 OHOS `DesktopDocument::set_title` 经 `window_ops::set_title` 能力矩阵并消费无装饰拒绝；非 OHOS 保持原行为 — anchor: packages/desktop/src/document.rs::set_title, packages/desktop/src/window_ops.rs::set_title
- [ ] 8.4 `file_dialog::show` 校验后透传 `PluginOptions::parent_window_id` 并更新文档；记录 `file_upload` 无窗口上下文时 parent=0 等字段 disposition — anchor: packages/desktop/src/file_dialog.rs::show, packages/desktop/src/file_upload.rs::FileDialogRequest
- [ ] 8.5 托盘默认 `ability_name` 置空、右键内置路径 helper/文档化、trayicon init 失败复位；剪贴板权限被拒返回 `ClipboardPermissionDenied` 并提供 `is_permission_denied`，更新模块文档与 runner/clipboard 测试断言 — anchor: packages/desktop/src/trayicon.rs::TrayQuickOperation, packages/desktop/src/app.rs::handle_ohos_tray_icon_event, packages/desktop/src/clipboard.rs::ClipboardPermissionDenied, packages/desktop/src/clipboard.rs::is_permission_denied, examples/ohos/example-ohos-runner/src/tests/clipboard.rs

## 9. 运行时死代码与 D10 记录（SC8）

- [ ] 9.1 将 `WindowsDrag*` 事件变体及生产/消费分支仅在 Windows 编译，`webview.rs` 拖放回调改为 cfg 分支 — anchor: packages/desktop/src/ipc.rs::UserWindowEvent, packages/desktop/src/webview.rs::new, packages/desktop/src/launch.rs::launch_virtual_dom_blocking
- [ ] 9.2 删除 `launch_ohos.rs` 中非 OHOS 桌面事件匹配分支与 WindowsDrag OHOS 分支，清理空处理分支 — anchor: packages/desktop/src/launch_ohos.rs::launch_virtual_dom_blocking
- [ ] 9.3 确认 `window_ops::set_title`/`title_support` 与菜单转换函数有真实消费者，平台无 API 的 Unsupported 矩阵保持不变；记录 D10 OHOS 启动返回 `()` 例外（design + manual tests），并向 PM 确认 roadmap SC8 文本修订 — anchor: packages/desktop/src/window_ops.rs::title_support, packages/desktop/src/launch_ohos.rs::launch_virtual_dom_blocking, ../notes/manual-tests-ohos.md

## 10. 门控、补丁契约、覆盖率与真机验证（SC9）

- [ ] 10.1 运行 `../scripts/host-check.ps1`（含 OHOS 静态检查；若使用 `-SkipTarget` 或缺 OHOS SDK 必须记录跳过项，不得当作通过）并修复失败 — anchor: ../scripts/host-check.ps1
- [ ] 10.2 运行 `cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-desktop --lib`、`cargo test -p example-ohos-runner --all-targets` 并全绿，记录命令与结果 — anchor: packages/desktop/src/lib.rs, examples/ohos/example-ohos-runner/src/lib.rs
- [ ] 10.3 运行 `cargo clippy -p dioxus-cli --all-targets -- -D warnings`（及受影响 desktop/asset-resolver/runner 目标的 clippy 作为补充）并全绿 — anchor: packages/desktop/src/lib.rs, packages/asset-resolver/src/lib.rs
- [ ] 10.4 生成 llvm-cov 增量覆盖率报告并记录生产/UT 覆盖说明（覆盖本 phase 新增纯逻辑与修复分支） — anchor: ../notes/manual-tests-ohos.md
- [ ] 10.5 `[device]` 在真机运行 hello-ohos 与 example-ohos-runner smoke（默认/显式启动、菜单/托盘/快捷键/剪贴板/文件对话框/标题能力矩阵、二次 setup 刷新断言），记录结果或明确豁免到 manual tests；无法真机验证的项不得伪造 PASS — anchor: ../notes/manual-tests-ohos.md
- [ ] 10.6 代码提交后运行 `pwsh scripts/ohos/generate-patches.ps1` 重生成 patch series 与 manifest，再运行 `pwsh scripts/ohos/validate-patches.ps1` 校验（或由 PM 明确记录本 phase 暂不重生成的例外）；更新 notes 契约 — anchor: scripts/ohos/generate-patches.ps1::Invoke-PatchGeneration, scripts/ohos/validate-patches.ps1
- [ ] 10.7 更新 `../notes/manual-tests-ohos.md`（p1 smoke、托盘默认值与右键、§9 记录、D10 例外）与 `../notes/ohos-setup.md`（companion rev/契约），并在提交前确认未包含 `signing/`、`.mcp.json`、`.cargo/config.toml` 与 deps 源码 — anchor: ../notes/manual-tests-ohos.md, ../notes/ohos-setup.md
