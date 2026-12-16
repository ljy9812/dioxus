# Proposal — ohos-capability-completion-p6

## Why

Phase 6 对应 master roadmap 的“窗口、多窗口与输入复验”，范围差距 #8、#9、#16、#17、#25。
当前 dioxus-desktop 在 OHOS 上只打通了“创建主窗口并显示 WebView”一条路径：

- tao/wry 与 `plugin-window` 已具备窗口最小化/最大化/恢复/关闭、子窗口（SubWindow）、
  cookie、print/PDF、devtools 的底座能力，但 dioxus 层没有把它们映射成可调用、可测试的
  窗口操作 API；`DesktopService::new_window` 没有 OHOS 路径说明，也没有子窗口配置映射。
- 多窗口的“首个窗口必须 UIAbility、后续默认 SubWindow、显式 UIAbility 需 desktop form”
  约束只存在于 tao 源码，没有写入 dioxus API 文档；子窗口尺寸/DPI 换算、背景色、标题、
  可见性初始化都依赖 tao 内部默认，缺少可单测的纯映射。
- 窗口状态持久化（`app.rs` 写 `/data/local/tmp/dx`）在 OHOS 上无效且 `resume_from_state`
  已早退；`set_visible`/无装饰标题、`always_on_bottom`、`set_cursor_position` 等 tao OHOS
  空实现或受限路径没有明确标记“不支持”。
- 输入（点击/键盘/IME/文件拖入）、devtools、cookie、print/PDF 属于“已实现未验证”：
  runner 没有相应自动/副作用用例，`with_drag_drop_overlay` 未接线，manual 测试归档缺
  “Window / Input” 章节。

## What Changes

- 新增 `packages/desktop/src/window_ops.rs`（当前代码树没有 roadmap 预估的 `window.rs`，
  新模块承担窗口操作映射与子窗口配置映射；`desktop_context.rs` 只补 OHOS API 文档）：
  - 纯逻辑（全平台编译、宿主机 UT）：窗口种类/状态枚举、Restore 动作映射、窗口操作支持
    矩阵、无装饰标题支持判断、不支持特性清单、子窗口配置映射（label/title 规则、逻辑/
    物理尺寸与 DPI 换算、默认 800×600/(100,100)、背景色 ARGB 与 transparency、flags 透传、
    校验错误消息）。
  - `#[cfg(target_env = "ohos")]` 运行时胶水：`kind_of` / `state_of` / `perform` / `set_title`，
    调用 tao 的 `WindowExtOpenHarmony` 与现有窗口 setter。
- `config.rs`：OHOS 窗口 label/kind 配置字段（`pub(crate)`）与 builder/getter 方法；OHOS
  debug 不再默认 `always_on_top(true)`（避免无 `WINDOW_TOPMOST` 权限/子窗报错）；
  `WindowCloseBehaviour` 文档补充 OHOS 语义。
- `webview.rs`：OHOS 子窗构建规范化（label/kind/物理尺寸/位置/可见性），把子窗的窗口/
  webview 构建失败转为可恢复错误（根窗口保持既有 panic 语义）；`PendingWebview::
  try_create_window`；per-window 初始可见性修复（子窗 `visible=false` 不被 Initialize 后的
  set_visible 误显示）；启用 wry `with_drag_drop_overlay(true)` 接收外部文件拖入；wry
  背景色继续走既有 `cfg.background_color: Option<RGBA>`；保持非 OHOS 行为不变。
- `app.rs`：OHOS `handle_new_window` 走可失败路径；窗口关闭/隐藏映射（子窗关闭 destroy、
  主窗关闭退出应用、主窗隐藏明确不支持、子窗隐藏走最小化原语）；OHOS 禁用窗口状态持久化
  （`persist_window_state` 不编译/不调用）。
- `desktop_context.rs` / `lib.rs`：`new_window`/`close`/`close_window` 的 OHOS 约束文档；
  导出并显式 re-export `window_ops` 公开 API。
- `example-ohos-runner`：新增 runner 用例
  `window.minimize_restore`（SideEffect）、`window.visible`（SideEffect）、
  `eval.click_roundtrip`（Auto）、`webview.cookie_roundtrip`（SideEffect）、
  `webview.pdf_export`（SideEffect）、6 个 Manual 用例；`window.title`/`window.inner_size`
  保持回归（`window.title` 扩展覆盖 `window_ops::set_title` 与无装饰窗口）；TestsPage 增加
  DOM 点击目标；Manual 面板增加窗口操作/devtools/print/IME 输入控件；挂载 08-apis
  `multiwindow.rs` example。
- 08-apis `multiwindow.rs`：仅 `fn app` → `pub fn app` + `#[cfg(target_env = "ohos")]`
  分支使用 `dioxus::mobile::window()`，并记录到 `notes/ohos-example-patches.md`。
- 文档归档：`notes/manual-tests-ohos.md` 增补“七、Window / Input” 章节（9 列模板，15 行，
  T0=6 / T1=9），重排统计/执行记录章节与统计表；设备验证后追加 P6 执行记录。

## Capabilities

### New Capabilities

- `ohos-window-operations`: OHOS 窗口操作（最小化/最大化/恢复/显示/隐藏/关闭）、状态转换、
  无装饰标题与明确不支持项的语义。
- `ohos-multi-window`: OHOS 多窗口/子窗口配置映射、`new_window` 约束与失败语义、初始
  可见性与多窗口 example。
- `ohos-input-verification`: 输入链路验证分流：DOM 点击往返回归（Auto）、外部文件拖入
  overlay 接线、键盘/IME/拖拽 manual 归档。
- `ohos-webview-capabilities`: OHOS WebView 的 cookie、PDF 导出、devtools、print 验证与限制。

### Modified Capabilities

- 无（前序 p4 能力不修改行为；`window.title`/`window.inner_size` 仅作为回归保留）。

## Impact

- 代码：`packages/desktop/src/{window_ops.rs,config.rs,webview.rs,app.rs,desktop_context.rs,lib.rs}`；
  `examples/ohos/example-ohos-runner/src/{tests/*,views/*,catalog.rs,examples/mod.rs}`。
- 示例：`examples/08-apis/multiwindow.rs`（2 类 patch，写入 notes 记录）。
- 文档：`notes/manual-tests-ohos.md`、`notes/ohos-example-patches.md`。
- 三注册面（CLI `OHOS_ABILITY_PACKAGES`、`EntryAbility.ets.hbs`、desktop Cargo OHOS
  依赖）：**P6 不改动**。已核实 `plugin-window` 在 CLI `OHOS_ABILITY_PACKAGES`
  （`packages/cli/src/build/request.rs`）、`EntryAbility.ets.hbs` 工厂与
  `packages/desktop/Cargo.toml` OHOS target 依赖中均已注册；P6 仅消费现有
  `plugin-window`/tao/wry API，`WindowBridgePlugin` 已由 `launch_ohos.rs` 注册。
- 非 OHOS 平台：`window_ops` 纯逻辑对全平台可编译但不接入任何非 OHOS 运行时路径；
  所有 OHOS 专属行为在 `#[cfg(target_env = "ohos")]` 下；报告 schema 三通道不变；无 tokio
  依赖（异步等待用 `futures-timer`）；不修改签名材料、不新增 ACL。
