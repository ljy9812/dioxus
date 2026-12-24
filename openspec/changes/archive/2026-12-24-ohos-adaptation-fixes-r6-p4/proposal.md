# Proposal — ohos-adaptation-fixes-r6-p4

## Why

r6 只读代码审计（`notes/ohos-adaptation-code-audit-2026-12-23.md` §1–§3）在 r5 同步后的基线上仍列出
p4 归属的桌面运行时、其余包、示例与 runner 的文档漂移、panic 面与代码卫生问题：

- `packages/desktop/src/config.rs` 的 `debug_always_on_top` 测试在 OHOS 上编译失败（测试无条件调用
  被 `#[cfg(not(target_env = "ohos"))]` 门控的 helper）；`with_windows_browser_args`/
  `with_disable_dma_buf_on_wayland` 缺 OHOS no-op 文档；`with_menu` 的 `#[allow(unused)]` 实际
  对应 iOS/Android 未用参数；`with_menu` 的 `DioxusMenu` 与 p2 类型别名需对齐（只读消费 p2 别名）。
- `packages/desktop/src/edits.rs` 生产路径存在 `TcpListener::bind(...).expect`、
  `websocket.send(...).unwrap()`、`queued_message.take().expect`、锁 `.unwrap()`、`Response::builder()
  .unwrap()` 等 panic 面；`accept_loop` 重启失败路径直接 `start_server()` 再 panic。
- `packages/desktop/src/webview.rs` 根窗口背景色直接用 RGBA `cfg.background_color`，与子窗口经
  `window_ops::background_color_argb`→`argb_to_rgba` 的 ARGB 归一化不一致；存在过期
  `#[allow(unused)]` 与未文档化的 devtools/自定义协议约束。
- `file_dialog.rs` 的 `accept_to_filters` 扩展名表覆盖不全、media URI 拒绝与目录多选 API<26 边界
  未文档化；`file_upload.rs` 缺 `last_modified` 缺失降级测试；`protocol.rs` 的 edits 注入未考虑
  edits 禁用态、错误可观测不足；`desktop/src/launch.rs::launch_virtual_dom` 含 `unwrap`/
  `unreachable!`/`assert_ne!` 且 tokio 分支未排除 OHOS。
- `shortcut.rs` 非 OHOS `IntoAccelerator for &str` 使用 `HotKey::from_str(self).unwrap()`；`autostart.rs`
  将插件错误原因压成字符串；`notification.rs` 缺自动订阅评估结论与 p3 D13 交接；`clipboard.rs` 缺
  HTML 读语义文档；多个文件残留无依据 `allow(dead_code)`（`ffi_ohos.rs`、`mobile_shortcut.rs`、
  `url.rs`、`file_dialog.rs`、`protocol.rs`、`file_upload.rs`、`shortcut.rs`）。
- `packages/asset-resolver`：`mod web` 与 `read_asset_bytes` 的 web 分支缺 `target_arch = "wasm32"`
  门控（web feature 泄漏到 OHOS/native）；`web.rs` 存在 `unwrap()`/`unreachable!`；OHOS rawfile MIME
  推断以 `text/html` 兜底且与 `infer` 路径不一致；调试覆盖存在性判定（`exists` vs `is_file`）不一致。
- `packages/dioxus/src/launch.rs` 的 launch 优先级文档与实现相反；`lib.rs` 的 `dioxus::mobile`
  gating 缺文档；`packages/devtools` 连接失败静默；`native`/`subsecond`/`manganis` 已修复项缺回归
  守卫与平台限制记录。
- `examples/08-apis` 中 6 个可跨平台 UI 示例未挂载到 runner（`fn app` 非 `pub`）；`shortcut.rs`/
  `multiwindow.rs` 等缺平台支持说明与约定 OHOS 编译命令；`ssr` 与 8 个 desktop-only 示例未挂载
  原因未记录。
- `examples/ohos/example-ohos-runner`：`BASE_PATH`/`DEVICE` 用 `OnceLock` 无法在同一进程刷新；
  `report.rs::append` 序列化失败静默丢弃；`pdf_export` 的 `create_dir_all` 错误被忽略；多处无依据
  `allow(dead_code)`。
- 审计中 `resource_dir`/`pre_rendered`/`DesktopDataTransfer` 在 HEAD 的 `packages/desktop/src/**`
  已无定义（grep 0 命中），属过时报告项，本 phase 仅记录不新增代码/文档。

## What Changes

- **desktop 其余文件**：
  - `config.rs`：`debug_always_on_top` 测试拆分源码守卫（全目标）与真值表（`#[cfg(not(target_env =
    "ohos"))]`，保持 HEAD 真值表：未设 env 返回 `Some(true)`）；`with_windows_browser_args`/
    `with_disable_dma_buf_on_wayland` OHOS no-op 文档；`with_menu` 的 `allow(unused)` 改为
    `#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(unused_variables))]`；`DioxusMenu`
    只读消费 p2 别名并在注释中标注 p2 交接。
  - `edits.rs`：新增 `start_server_on(addr) -> io::Result<...>`、`start_on(addr) -> Self`、
    `EditWebsocket::is_enabled()`、`WryQueue::is_enabled()`/`edits_script() -> Option<String>`；
    `EditWebsocket::start()` 签名不变（`app.rs:92` 与 `webview.rs:971` 调用点不动）；bind 失败记录
    `tracing::error!` 并进入禁用态（`ServerLocation.port == 0`、零 key、不启动线程）；`WryQueue::
    edits_path()`/`required_server_key()` 禁用时返回空串；`WryQueue::send_edits()` 禁用时立即完成
    oneshot；`accept_loop` 重启失败记录并转禁用态后退出；移除生产路径全部 `unwrap`/`expect`，锁中毒
    容错。
  - `webview.rs`：新增 `ohos_webview_background_rgba(transparent: bool, background_color:
    Option<(u8,u8,u8,u8)>) -> Option<(u8,u8,u8,u8)>`（只读复用 `window_ops::background_color_argb`
    + `argb_to_rgba`），仅 `#[cfg(target_env = "ohos")]` 下根 tao/根 wry/子窗口 wry 使用该 helper；
    移除过期 `#[allow(unused)]`；补 devtools 远程调试无 UI、自定义协议无 tokio 文档。
  - `file_dialog.rs`：`accept_to_filters` 扩展 MIME-only 表（常见 image/audio/video/text/pdf/zip
    等）并加精确向量测试；保持固定过滤器名 `Files`；目录多选结论注释/测试（`validate` 已允许
    OpenFolder + `allow_many`，仅 SaveFile 拒绝；API<26 系统单选目录边界记录）；media URI 拒绝平台
    限制文档；清理无依据 `allow(dead_code)` 为精确 cfg。
  - `file_upload.rs`：`last_modified() -> u64` 缺失→0 测试与文档；`mime_to_extensions` 表补全
    （avif/tiff/aac/flac/m4a/mov/avi/mpg/tar/7z/rar/markdown/wasm 等）并精确向量测试；allow 卫生
    守卫保持。
  - `shortcut.rs`：非 OHOS `IntoAccelerator for &str` 去 `unwrap`，非法串 `tracing::warn!` 并回退
    哨兵 `HotKey::new(None, Code::Unidentified)`；Pressed-only 与 `supports_key_release() == false`
    文档/测试保持；OHOS 模型保留。
  - `desktop/src/launch.rs`：`launch_virtual_dom` 去 `unwrap`/`unreachable!`/`assert_ne!`，tokio
    分支门控为 `all(feature = "tokio_runtime", not(target_env = "ohos"))`，runtime 构建失败记录错误
    并回退 `launch_virtual_dom_blocking`。
  - `accelerator.rs`：`Clear` 无 keycode 拒绝文档/测试核实（已存在则仅补源码守卫）。
  - `autostart.rs`：插件错误以 `anyhow::Error::new(error).context(...)` 保留原因链（`napi_ohos::Error`
    已核实 `Send + Sync + Error`）；API<21 与 `supports_programmatic_toggle() == false` 文档/测试。
  - `notification.rs`：引用 p3 设计 D13 结论（不支持静默自动订阅），不实现自动订阅；显式授权请求/
    状态查询 API 因 deps-tauri3 `plugin-notification` 未暴露且属 p3 文件，作为 PM 交接项声明。
  - `clipboard.rs`：HTML 读语义（可能返回纯文本/省略 HTML）文档与源码守卫；`revision()` API 18+
    文档保持。
  - `protocol.rs`：edits 禁用时跳过 `waitForRequest` 注入；错误/缺失参数日志可观测；移除过期
    `#[allow(unused_variables)]`。
  - 死代码/allow 清理：`ffi_ohos.rs`/`mobile_shortcut.rs`/`url.rs`/`util.rs` 等改为精确 cfg 或删除；
    `resource_dir`/`pre_rendered`/`DesktopDataTransfer` 在 HEAD 无定义，作为过时报告项记录。
- **asset-resolver**：`mod web` 与 `read_asset_bytes` web 分支补 `all(feature = "web", target_arch =
  "wasm32")`；`web.rs` 去 `unwrap()`/`unreachable!`；`native.rs` OHOS MIME 表统一（文本类保留 HEAD
  charset、新增 png/jpg/gif/webp/bmp/avif/txt/xml/pdf/mp3/wav/webm/wasm 映射、未知 `Some(_)` 由
  `text/html; charset=utf-8` 改为 `application/octet-stream`，完整 before/after 见 design D11）；
  `get_mime_from_path` 带扩展名与 `get_mime_from_ext` 一致、无扩展名按 `infer` 嗅探；调试覆盖判定
  统一 `is_file()` 并对存在非文件告警回落；rawfile 不可表示路径/`get_asset_root` 文档；`asset_path`
  cfg 回归测试。
- **dioxus / devtools**：`launch.rs` 优先级文档改为 `native > desktop > mobile > web > server >
  liveview` 并加源码守卫；`lib.rs` `dioxus::mobile` gating 文档；`devtools` 的 `connect`/
  `connect_subsecond`/`connect_at` 缺 endpoint/连接失败加 `tracing::debug!` 可观测（`apply_changes`
  公开 API 保持 `.unwrap()` 契约并文档化；不改变 OHOS mobile 路径）。
- **native / subsecond / manganis**：核实 r5 已修复项（hot-reload cfg、OHOS anchor、FNV-1a/错误
  文案），仅补源码守卫回归测试、Cargo 注释与平台限制记录（`dx serve --hot-patch` 仅 64-bit、设备
  `dlopen` 待真机验证；生成模块 `allow(unused_imports, dead_code, non_snake_case)` 与路径拼接双斜杠
  记为已论证卫生项）。
- **示例与 runner**：6 个可跨平台示例改 `pub fn app` 并挂载到 runner（`file_upload`、`logging`、
  `on_visible`、`read_size`、`control_focus`、`on_resize`），runner 增加 `dioxus-html` workspace
  依赖；`shortcut.rs`/`multiwindow.rs`/`notification.rs`/`ssr.rs` 与 6 个挂载示例补平台支持说明与
  约定 OHOS 编译命令；记录 `ssr`（非 UI）与 8 个 desktop-only 示例未挂载原因；runner 修复
  `BASE_PATH`/`DEVICE` 可刷新（`RwLock` 替换语义）、`report::append` 序列化失败告警、`pdf_export`
  目录创建失败返回 Fail、清理无依据 `allow(dead_code)`；保持 34 个 runner 用例不变。

## Capabilities

### New Capabilities
（无新增顶层 capability；均在既有 capability 下以 ADDED Requirements 扩展。）

### Modified Capabilities
- `ohos-desktop-hygiene`：config 测试 cfg、edits panic 面降级、webview 背景色一致性与文档、
  file_upload metadata/MIME、protocol 可观测与 edits 禁用跳过、launch 无 panic、死代码/allow 清理、
  过时符号记录。
- `ohos-file-dialog`：MIME-only 扩展名表补全与精确向量、目录多选结论（API<26 边界）、media URI
  平台限制文档。
- `ohos-system-integration`：shortcut 非 OHOS 去 unwrap、autostart 错误原因透传、notification 自动
  订阅结论与 PM 交接、clipboard HTML 读语义、accelerator Clear 守卫。
- `ohos-asset-resolution`：wasm32 门控、`web.rs` 无 panic、OHOS rawfile MIME 一致性（含完整
  before/after）、debug 覆盖判定统一、文档与回归测试。
- `ohos-dioxus-facade`：launch 优先级文档一致、`dioxus::mobile` gating 文档、devtools 连接失败可观测。
- `ohos-native-hot-reload-gating`：已修复 cfg 的源码守卫回归测试与 Cargo 注释。
- `ohos-subsecond-anchor`：OHOS anchor 分支回归测试与 hot-patch 平台限制记录。
- `ohos-manganis-ffi`：FNV-1a/错误文案已修复项回归守卫与卫生项记录。
- `ohos-examples-feature-gating`：08-apis 示例平台支持说明、约定 OHOS 编译命令、6 示例挂载与未挂载
  原因记录。
- `ohos-example-runner-report`：BASE_PATH/DEVICE 可刷新、report 序列化失败告警、PDF 目录创建错误
  处理、allow 清理、34 例保持与 p4 示例挂载守卫。

## Impact

- 代码范围（仅 p4 归属）：
  - `packages/desktop/src/{config.rs,edits.rs,webview.rs,file_dialog.rs,file_upload.rs,shortcut.rs,
    accelerator.rs,autostart.rs,notification.rs,clipboard.rs,protocol.rs,launch.rs,ffi_ohos.rs,
    mobile_shortcut.rs,url.rs,util.rs,hot_reload.rs,query.rs,document.rs,element.rs,events.rs,
    event_handlers.rs,permission.rs,waker.rs,mobile.rs,assets.rs,ts/**}`（仅核实/注释/测试者按需
    最小改动）。
  - `packages/asset-resolver/src/{lib.rs,web.rs,native.rs,util.rs}`。
  - `packages/dioxus/src/{launch.rs,lib.rs}`、`packages/dioxus/Cargo.toml`（仅注释核实）。
  - `packages/devtools/src/lib.rs`。
  - `packages/native/src/**`（含 `Cargo.toml` 仅注释）、`packages/subsecond/subsecond/src/lib.rs`、
    `packages/manganis/**`（核实/回归测试/注释，无重复修复）。
  - `examples/08-apis/**`（除 p2 的 `custom_menu.rs`/`multiwindow_with_tray_icon.rs`）、
    `examples/ohos/example-ohos-runner/**`。
- 不修改：p2 文件（`lib.rs,menubar.rs,trayicon.rs,hooks.rs,menu_model.rs,launch_ohos.rs,
  default_icon.rs`、`custom_menu.rs`、`multiwindow_with_tray_icon.rs`）、p3 文件（`app.rs,window_ops.rs,
  desktop_context.rs,deep_link.rs,deep_link_model.rs,ohos_boot.rs,ipc.rs`）、`packages/cli/**`、
  `packages/cli-config/**`、根 `Cargo.toml`、`patches/**`、`.github/**`、`deps-tauri3/**`、
  `deps-eulogize/**`、notes 文档。
- 破坏性：无公开 API 签名破坏；`EditWebsocket::start()` 保持 `-> Self`；`edits.rs` 禁用态为新增
  内部可观察行为（port 0 / 空 `edits_path` / 立即就绪 oneshot）；`shortcut.rs` 非 OHOS 非法快捷键串
  由 panic 变为告警+哨兵；`asset-resolver::native::get_mime_from_ext` 为 `pub fn`，未知扩展/TLD
  兜底由 `text/html; charset=utf-8` 变为 `application/octet-stream` 且新增多个扩展映射（文本类
  charset 保持，完整 before/after 见 design D11；迁移：依赖未知扩展自动按 HTML 加载的调用方需显式
  使用 `.html`/`.htm` 扩展）。
- 依赖：无（与 p2/p3 并行；p2 菜单别名、p3 `window_ops` 只读 helper、p3 D13 notification 结论与
  显式授权 API 缺口仅设计期声明交接项，见 design.md D1/D3/D8）。
- 验收门：`scripts/host-check.ps1`；相关 crate `cargo test`（desktop host、asset-resolver、dioxus、
  devtools、manganis、subsecond、runner）；OHOS target 示例 check（约定命令）；`cargo clippy
  --all-targets -- -D warnings`；host 可插桩增量覆盖率 ≥80%（基线 `0ad02b914`）；对抗性审查；
  真机项如实标注「待真机验证」。
