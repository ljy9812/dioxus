# ohos-adaptation-fixes-r4-p2 — 主仓桌面/运行时能力与卫生修复

## Why

`ohos-adaptation-fixes-r4-master` 的 Phase 2 负责主仓桌面/运行时链（`packages/desktop`、`packages/dioxus`、`packages/asset-resolver`、`packages/manganis`、`packages/subsecond`、`packages/cli-config`）。审计报告 `D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 在基线 `acd0995a5`（tag `ohos-baseline-p10`）上确认以下缺口仍成立，且同步上游 `ohdev` 后主仓未改动：

- P0 缺陷：#2 快捷键 `Clear` 与 `Numpad5` 共用 keycode 2108 导致 `hotkey_id` 冲突；#3 子窗口隐藏失败仅 debug 日志；#4 桥插件注册失败被吞后根窗口 panic；#5 文件对话框请求解析失败不消费 responder；#6 资源覆盖路径未拒绝 `..` 穿越；#7 `#[manganis::ffi]` 固定 `mod __ffi_ohos` 同模块多块 E0428。
- P1 能力与可观测性：#12–#15 启动/菜单/通知/新建窗口/`.env` 失败不可见；#16–#25 桌面 API 静默 `Ok`/warn 降级需主仓侧显式传播或降级；#26–#29 全局快捷键 Released/repeat/键映射/`unwrap_or(0)` 卫生；#30–#44 文件对话框父窗口与错误区分、非阻塞 I/O、托盘/通知/深链/自启动/剪贴板/菜单对上游新能力与模型一致性的补齐；#45 设备侧 want args 解码；#53/#55/#56/#57 核实项与 `cli-config` 路径探测。
- P2 卫生：#58 `Shutdown` cfg 漂移；#59 `launch` 返回类型漂移；#60 文件级 `allow(unused)` 与死导入；#61 tokio 依赖未门控；#62 `HotKey::from_str` 延迟校验；#63 `GlobalHotKeyManager::new().unwrap()`；#64 `Platform::Ohos` 零消费方；#65 OHOS 专用类型 cfg 外溢；#66 asset-resolver 依赖非 optional；#67 subsecond wasm dead_code；#68 desktop `Cargo.toml` 路径布局说明。

上游同步新增的 plugin-deep-link `take_initial_uri`/`take_want_parameters`、plugin-clipboard `revision`/`read_mime`/`write_mime`/`read_records`/`write_records`/`write_uris`、plugin-menu `popup_commands`/`popup_menubar`、plugin-notification `actions/silent/group/sender_name/image/avatar/slot` 已在 `deps-tauri3` 中可用，主仓缺口由本 phase 消费。

## What Changes

按文件归属修复主仓桌面/运行时链全部 Phase 2 条目，不修改 `packages/cli/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`：

1. 快捷键与 accelerator：`Clear` 显式拒绝且不再借用 `Numpad5` 键码；补齐 `Shift`/`Control`/`Alt`/`NumLock`/`ScrollLock`/`NumpadMultiply`/`NumpadAdd`/`NumpadDecimal`/`NumpadDivide`/`NumpadSubtract` 映射；`repeat` 可配置并透传；`HotKeyState::Released` 文档化并验证手动派发；消除 `unwrap_or(0)`；`HotKey::from_str` 保留解析错误消息；`GlobalHotKeyManager::new()` 不再 `unwrap`。
2. 启动引导：桥插件注册、菜单/托盘/通知客户端初始化返回 `Result` 并在创建根窗口前失败；`.env` 读取/解析失败 warn 且反转义 p1 转义；设备侧解码 `dioxus.args` want 参数并提供访问器；`launch` 返回类型与非 OHOS 对齐。
3. 窗口生命周期与桌面服务：子窗口隐藏失败向上传播；根窗口创建失败不 panic；默认图标按 tao 能力显式处理；`WindowHides` 主窗口/状态持久化/debug 置顶/标题/print/zoom/query 失败可观测；`PendingDesktopContext` 区分取消与创建失败；`drag`/`delete_cookie`/`focus_parent` 按 p3 接口显式错误；`Shutdown` 变体 cfg 统一。
4. 文件对话框与上传：responder 解析失败返回与取消一致的空结果；父窗口 ID 透传；不可读条目保持容错并测试；上传文件 I/O 非阻塞、`size` 失败不 panic、移除文件级 `allow(unused)` 与死导入。
5. 资源与 FFI/热重载：asset-resolver 拒绝 `..` 穿越、`plugin-resource` 改为 optional 门控；`cli-config` OHOS 路径探测与可配置；manganis FFI 模块名按插件唯一化并覆盖 Android/iOS 家族；`Platform::Ohos` 移除或获得生产消费方（本设计选择移除零消费方变体）；subsecond wasm dead_code 治理并记录 #56 真机验证计划。
6. 系统集成与菜单托盘：通知暴露 actions/silent/group/sender_name/image/avatar/slot；深链暴露 `take_initial_uri`/`take_want_parameters` 与事件推送；自启动记录平台限制；剪贴板收紧错误启发式并暴露 revision/MIME/records/uris；菜单暴露 `popup_commands`/`popup_menubar`、`accelerator_display_only` setter、muda API 一致性；托盘未知点击类型不静默丢弃。
7. 卫生：tokio 依赖按目标/feature 门控并移除 `edits.rs` 的 tokio 用法；OHOS 专用类型 cfg 收敛；#53/#54/#56 核实结论写入 design.md；#68 路径布局文档化。

## Capabilities

### New Capabilities

- `ohos-global-shortcut`：快捷键键码唯一性、键映射、repeat、Released 语义、错误与构造卫生。
- `ohos-launch-bootstrap`：桥插件/客户端初始化失败传播、`.env` 与 want args 解析、launch 返回类型。
- `ohos-window-lifecycle`：子/根窗口创建与可见性失败、新建窗口错误区分、图标/标题/置顶/持久化/print/zoom/query 可观测性。
- `ohos-desktop-service`：拖拽/剪贴板/焦点降级错误、`Shutdown` 变体一致性。
- `ohos-file-dialog-protocol`：文件对话框 responder 必消费、父窗口 ID、不可读条目容错。
- `ohos-file-upload`：非阻塞文件 I/O 与元数据失败处理、模块卫生。
- `ohos-asset-paths`：路径穿越拒绝、`plugin-resource` 依赖门控、OHOS 缓存路径探测/可配置。
- `ohos-manganis-ffi`：FFI 生成模块名唯一化、`Platform::Ohos` 消费/移除。
- `ohos-subsecond-anchor`：wasm dead_code 治理、#56 真机 dlopen 验证记录。
- `ohos-system-integration`：通知/深链/自启动/剪贴板上游能力与错误模型。
- `ohos-menu-tray`：菜单 popup commands/menubar、菜单模型一致性、托盘点击事件与占位类型文档化。
- `ohos-desktop-hygiene`：tokio 门控、OHOS 类型 cfg 收敛、Cargo 路径布局说明。

### Modified Capabilities

- 无既有已归档 spec 能力需要语义修改；本 change 新增主仓桌面/运行时链规格。

## Impact

- 影响 crate：`dioxus-desktop`、`dioxus`（Cargo.toml）、`dioxus-asset-resolver`、`manganis-macro`、`manganis-core`、`manganis`、`subsecond`、`dioxus-cli-config`。
- 不修改：`packages/cli/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`；只读消费 `deps-tauri3` 新 API（p3 保持签名兼容）。
- 交接：与 p1 共享 `dioxus.args` 编码格式（键 `"dioxus.args"`）与 `.env` 转义规则；与 p3 共享 #16/#17/#18/#25 显式错误语义；#53/#54/#56 结论与 #56 真机验证计划写入本 phase design.md，不改 `notes/manual-tests-ohos.md`。
- 安全约束：不触碰 `signing/`、`.mcp.json`、`.cargo/config.toml`；仅本地提交不 push。
- 验证：`scripts/host-check.ps1`、各 crate host `cargo test`、`cargo clippy -D warnings`、llvm-cov 增量覆盖率 ≥80%（host 可插桩生产行，平台专属分支列明）。
