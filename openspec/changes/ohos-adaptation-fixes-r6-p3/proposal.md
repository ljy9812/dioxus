# Proposal: ohos-adaptation-fixes-r6-p3

## Why

R6 审计（`notes/ohos-adaptation-code-audit-2026-12-23.md` §3 与 §1）在 deps 栈（tao / wry / openharmony-ability）与 desktop 的 OHOS 适配层中发现一批"静默失败 / 假成功 / 注释失实 / 平台限制未文档化"问题，且主窗关闭与隐藏仍走已废弃的拒绝路径、深链只在启动期可见、退出码被硬编码为 0。这些问题让上层无法可靠判断窗口/WebView 操作是否生效，也使 OHOS 行为与 tao/wry 上游契约产生偏差。

本 phase 在不改动 `launch_ohos.rs`（p2 拥有）与 p4 文件的前提下，修复 deps 栈与 desktop p3 文件的运行时行为、错误可观测性与平台限制文档，补齐主窗 app-control 路由与深链运行期推送，并对三项评估项给出可落地的设计结论。

## What

- **tao**（`../deps-tauri3/tao`）：
  - 空 `NewWant` URI 不派发 `Event::Opened`；`ExitWithCode(code)` 退出码传递到 `AppControlExt::terminate(env, code)`；`run_return` 返回值语义明确。
  - 主窗 `set_visible(false/true)` 经 app-control `hide_ability`/`show_ability`；主窗 `close()` 经 app-control `terminate`（子窗/独立 UIAbility 窗口仍走 window 插件 `destroy_window`；独立 UIAbility 窗口 hide/show 显式 `Err`）。
  - 修复 `ImeHide` 误合成 Enter、创建期背景色 alpha 丢失、bridge 未就绪 setter 静默丢弃、`always_on_top`/topmost API14 错误不可观测、`drag_resize_window` API20 与 direction 处理、`bridge_runtime` 的 `expect` panic；补齐几何 getter、`WindowResize` 回归断言与未消费 `MainEvent` 记录。
- **wry / plugin-webview**：
  - 统一 HTTPS 拦截有 body / 无 body 的未处理响应语义（404），修正 `https_protocol_for_url` IPv6 处理，记录/拒绝冲突 scheme 重复注册。
  - 修正 `custom_protocol_workaround` 前缀误匹配（`https://tauri.com` 不再命中 `tauri` 协议）、cookie target URL 规范化、download `temp_path` 丢失、IPC URL 解析回退可观测、bounds 缓存与主 WebView bounds、`print`/`create_pdf` 的 `page_loaded` 时序、zoom 边界校验、worker send / devtools close 错误吞、死代码与失实注释。
  - `delete_cookie` 保持显式 `Err`（评估结论见 design.md D11）；拖拽/drop 返回值不可传播与 `paths` 为空文档化。
- **openharmony-ability**：
  - Rust：生命周期回调错误日志化、AvoidArea 锁毒化恢复、drawable 解析/windowId 字段/NewWant 字段/restored state/`float_registered` 显式错误与日志、`SubWindowClosed` 在 tao 侧消费、未消费事件记录；`plugin-notification` 新增显式授权请求/状态查询 bridge 方法（`is_enabled`/`request_enable`，供 p4 薄封装）。
  - ArkTS：独立窗口 Ability destroy 通知、`WindowPlugin` 主窗 destroy 拒绝文案对齐 app-control、`WindowManager` topmost API14 显式错误、`WindowEventObserver` 空 catch 修复、`ResourcePlugin`/resource 初始化/`AutostartPlugin`/`AccessibilityPlugin`/`NotificationPlugin` 授权复检与错误处理及 `is-enabled`/`request-enable` action。
- **desktop p3 文件**：
  - `window_ops.rs` 主窗 `Hide`/`Close`/`Show` 支持矩阵与 `perform` 路由对齐 app-control，新增运行期错误变体；`app.rs` 主窗 `WindowHides`/`WindowCloses` 走 app-control + `ExitWithCode`；`desktop_context.rs` `set_fullscreen` 无 monitor 回退；`resize_window`/hotkey 错误不再吞；`deep_link.rs`/`deep_link_model.rs`/`ipc.rs`/`ohos_boot.rs` 支持运行期 `Event::Opened` 推送并与启动期去重。

## Capabilities

- `ohos-tao-runtime-fixes`：tao OHOS 运行时、窗口操作、退出码与事件映射的可观测修复。
- `ohos-wry-webview-fixes`：wry OHOS WebView / 协议 / cookie / bounds / 生命周期修复。
- `ohos-ability-lifecycle-fixes`：openharmony-ability Rust 生命周期与 ArkTS 插件错误处理修复。
- `ohos-desktop-window-routing`：desktop 主窗 app-control 路由与深链运行期推送。

## Impact

- **行为变更**：
  - 空 `NewWant` URI 不再产生 `Event::Opened`（暖启动无 URI 的单实例信号语义变更，参数仍由 ability 存储）。
  - 主窗 `hide`/`close` 经 app-control（`hideAbility`/`terminateSelf`）；`ExitWithCode(code)` 退出码传递给 `terminate(code)`（ArkTS 侧为 advisory 日志，`terminateSelf` 无退出码参数）。
  - HTTPS 拦截未处理请求统一返回 404（不再 passthrough 到网络）。
  - `custom_protocol_workaround` 仅匹配 `<protocol>.localhost`（拒绝 `https://tauri.com`）。
  - `plugin-notification` 新增 `is-enabled`/`request-enable` action 与 `NotificationClient::{is_enabled, request_enable}`（p3→p4 交接）。
- **文件范围**：`../deps-tauri3/{tao,wry,openharmony-ability}/**` 与 `packages/desktop/src/{app.rs,window_ops.rs,desktop_context.rs,deep_link.rs,deep_link_model.rs,ohos_boot.rs,ipc.rs}`；不修改 `launch_ohos.rs` 等 p2/p4 文件。PM 裁决采用 fallback：`WindowExtOpenHarmony::bridge_runtime` 旧签名保留 deprecated，新增 `try_bridge_runtime` 返回 `Result`，p4 拥有的 `packages/desktop/src/webview.rs:574-581` 不改即可编译；旧 expect 消除与 `webview.rs` 适配及 p4 `notification.rs` 薄封装列为交接项（见 design.md D1/D17 与 Open Questions 章节）。
- **非目标**：不实现 `delete_cookie`、窗口状态持久化、notification 自动订阅（评估结论见 design.md D11/D12/D13）；不改 p1 的 muda/tray-icon；不引入 tokio；不新增 panic 面。
