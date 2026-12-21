## Why
round3 检视报告在桌面运行时、资源解析、subsecond、ArkTS FFI 与示例/测试载体中确认了一批错误路径静默吞错、panic 面、功能未实现与零消费方代码：`QueryResult` 解析失败直接丢弃、快捷键注销失败丢失条目、`events.rs` 21 处 downcast `unwrap`、目录多选被 `validate()` 拒绝、MIME-only 过滤器丢失、`url` 双重校验且 detached 错误不可返回、`launch_ohos` 泄漏 `App`、`Shutdown` OHOS 死代码、FFI 仅支持字符串、asset-resolver 为存在性检查读取整个文件、subsecond 在 OHOS 查询不存在的 `main` 符号、runner menu/tray 默认构建恒 Skip 且文案失实、多窗口示例丢弃 `PendingDesktopContext` 等。不修复这些问题，OHOS 桌面 API 在异常输入下会 panic 或静默失败，FFI 无法表达常用类型，示例与文档误导使用者。

## What Changes
- `packages/desktop/src/query.rs` + `app.rs`：`QueryResult` 反序列化失败时按 query id 向等待方返回 `Err`（提取失败则记录 warn），不再静默丢弃。
- `packages/desktop/src/shortcut.rs`：`MonitorBackend::release` 在 `unregister` 失败时恢复已注册状态与表项一致（含回滚失败的受控日志），避免本地表与 monitor 失配。
- `packages/desktop/src/default_icon.rs`：托盘/菜单/Icon 的 `path` 加载真正按请求尺寸缩放（`image` crate 既有依赖），尺寸非法或读取失败返回错误。
- `packages/desktop/src/events.rs`：21 个 `SerializedHtmlEventConverter` 方法去掉 downcast `.unwrap()`，失败时返回受控默认事件并记录 warn。
- `packages/desktop/src/file_dialog.rs` + `file_upload.rs`：允许 `OpenFolder` + `allow_many`（由 files 插件按 API 版本决定多选/降级）；MIME 过滤器映射到扩展名（未知 MIME 受控降级）；移除 `show` 中冗余的父窗口 ID 复检；修正过时测试。
- `packages/desktop/src/url.rs` + `app.rs`/`webview.rs`：OHOS 只校验一次；`open_url_detached` 返回可等待的 `DetachedUrlTask`（错误可返回，fire-and-forget 调用方兼容），OHOS 线程通过 oneshot 回传结果。
- `packages/desktop/src/{launch_ohos.rs,ipc.rs,launch.rs}` + `Cargo.toml`：移除 `Box::leak(Box::new(app))`，把 `App` move 进 `EventLoop::run` 闭包；`UserWindowEvent::Shutdown` 仅在非 OHOS 编译，删除 OHOS 死分支；`signal-hook` 依赖收窄到非 OHOS 桌面平台。
- `packages/desktop/src/{webview.rs,document.rs,element.rs,protocol.rs,desktop_context.rs}`：消除窗口/webview 升级与错误响应/HTML 注入的 `expect`/`unwrap`，返回受控错误或记录日志；`new_window` 与关闭事件处理 `send_event` 结果。
- `packages/desktop/src/{window_ops.rs,webview.rs}`：`normalize_ohos_child_config` 把映射后的 ARGB 背景色转为 RGBA 并调用 tao `WindowBuilder::with_background_color`（对 deps-tauri3 只读依赖）。
- `packages/desktop/src/{config.rs,file_upload.rs,lib.rs}`：**BREAKING** 删除零消费方 `Config::pre_rendered`/`resource_dir` 字段与 `with_resource_directory`/`with_prerendered` 方法、空 `DesktopDataTransfer` 结构体及其导出。
- `packages/asset-resolver/src/native.rs`：OHOS rawfile 存在性检查使用 `raw_dir.files` 元数据（`contains_key`），不再为 `is_some()` 读取整个文件内容；实际读取仍走完整读取路径。
- `packages/subsecond/subsecond/src/lib.rs`：OHOS 锚点解析不再查询 `main` 符号，通过惰性 helper 保证 OHOS 不调用 `main` 查找；host 可测选择逻辑。
- `packages/manganis/manganis-macro/src/{ffi.rs,ffi/ohos.rs}`、`packages/manganis/manganis/src/{ohos.rs,lib.rs}`、`packages/cli/assets/ohos/ffi/{ffi_registry.ets,ManganisFfiPlugin.ets,plugins.ets}`、`packages/cli/src/build/ohos_ffi.rs`：ArkTS FFI 类型扩展为 Bool/整数/浮点/String/&str/Option（标量与字符串）/Result（Ok 为受支持类型、Err 为 String）参数与返回值，保持 `std.string` 传输与 JSON 字符串数组参数契约向后兼容；模板补充类型契约注释与契约测试。
- `examples/ohos/example-ohos-runner/src/{tests/menu.rs,tests/tray.rs,views/manual.rs}`、`examples/08-apis/{multiwindow.rs,notification.rs}`、`packages/cli-config/src/lib.rs`、`README`/文档：menu/tray 默认构建保留 release 安全门控但 skip 原因明确区分“需要 autotest feature”，修正 manual/notification 误导文案，多窗口示例消费 `PendingDesktopContext`，治理悬空 `notes/manual-tests-ohos.md` 引用，说明仓外 `deps-tauri3` 路径依赖与可选覆盖方式。

## Capabilities
### New Capabilities
- `ohos-subsecond-anchor`: OHOS subsecond 锚点符号解析与 `main` 符号隔离语义。
- `ohos-workspace-docs`: 工作区文档引用与仓外路径依赖说明的可验证约定。

### Modified Capabilities
- `ohos-desktop-runtime-fixes`: 补充错误可观测、无 panic、生命周期与零消费方清理要求。
- `ohos-file-dialog`: 目录多选、MIME 过滤器映射与校验行为调整。
- `ohos-multi-window`: 子窗口背景色接线、`new_window` 错误处理与多窗口示例消费上下文。
- `ohos-desktop-event-wiring`: `Shutdown` 死分支清理与非 OHOS 事件变体门控。
- `ohos-launch-bootstrap`: OHOS 启动入口不再泄漏 `App`。
- `ohos-system-integration`: 外部 URL 单次校验与 detached 打开错误可返回。
- `ohos-asset-resolution`: OHOS rawfile 存在性检查不读整文件。
- `ohos-manganis-ffi`: ArkTS FFI 扩展类型集合、运行时编码/解码与模板契约。
- `ohos-menu-tray-shortcut-verification`: runner menu/tray 默认构建 skip 原因与 manual 文案一致性。
- `ohos-cli-serve-hmr`: subsecond OHOS anchor 符号与引用改为经 `aslr_reference_with` 惰性选择，替换已删除的 `aslr_reference_for`。

## Impact
- 受影响 crate：`dioxus-desktop`、`dioxus-asset-resolver`、`dioxus-subsecond`、`manganis-macro`、`manganis`、`dioxus-cli-config`、`dioxus-cli`（仅 `build/ohos_ffi.rs` 与 FFI 模板契约）、`example-ohos-runner`、`08-apis` 示例。
- 对 `deps-tauri3` 仅只读依赖：`tao::WindowBuilder::with_background_color`（`deps-tauri3/tao/src/window.rs:661`）与 wry JS 桥接口，不修改 `deps-tauri3/**`。
- 不修改 p1 文件（`packages/cli/src/build/{builder.rs,request.rs,ohos_deploy.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、`cli/ohos_scaffold.rs`、`serve/runner.rs`、`scripts/**`、`examples/ohos/hello-ohos/**`）。
- 公开 API 清理（**BREAKING**）：`Config` 两个零消费方方法/字段、`DesktopDataTransfer`、`url::open_url_detached` 返回类型、`UserWindowEvent::Shutdown` 在 OHOS 编译时不存在。
- 验证门控：`cargo test`（desktop/asset-resolver/subsecond/manganis `--lib --tests`/cli-config/example-ohos-runner）、`cargo clippy -D warnings`、llvm-cov 增量覆盖率 ≥80% host 可插桩新增/修改行。
- §8 无法判定项：`app.rs` hot-patch 同步锁与 `custom_menu.rs` eprintln 仅在 design.md 记录核实结论，不修改代码。
