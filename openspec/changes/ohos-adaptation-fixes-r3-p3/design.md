# Design: ohos-adaptation-fixes-r3-p3

## Context

本 phase 修复检视报告 `D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit-round3.md` §5 中 wry / tao / openharmony-ability 的全部可判定条目，并对 §8 归属 p3 的无法判定项仅核实记录（见 proposal.md）。文件归属：`deps-tauri3/{wry,tao,openharmony-ability}/**` + 主仓 `patches/upstream/{tao-wry-ability.md,rwh-04-05.md}` + `notes/**`；不触碰主仓 `packages/**`、`examples/**`。

### 编译与测试边界（决定测试策略的关键事实）

1. **wry**：`wry/src/lib.rs` 仅在 `#[cfg(target_env = "ohos")]` 下声明 `mod ohos`；`ohos` 模块及其 UT 在宿主 `cargo test` 中完全不编译。`wry/Cargo.toml` 的 `tokio`、`openharmony-ability*` 均为 `[target.'cfg(target_env = "ohos")'.dependencies]`。
2. **tao**：`tao/src/platform_impl/mod.rs` 仅在 `target_env = "ohos"` 选择 OHOS 实现；`tao/src/platform_impl/ohos/{event_loop,window,monitor,keycodes}.rs` 在宿主不编译；`tao/Cargo.toml` 的 `openharmony-ability*` 与 `tokio` 同样目标专属。
3. **openharmony-ability**：所有 crate 在宿主可编译、可测；`protocol.rs`、`js_proxy.rs`、`cookies.rs`、`callbacks.rs`、`events.rs`、`clipboard`、`accessibility`、`geometry`、`display_layout`、`resource`、`window.rs`、`event_loop.rs`、`lib.rs`、`ability/input/mod.rs` 已有 `#[cfg(test)]` 模块；`WebviewSessionState::default()` 可在宿主构造（`js_proxy.rs` 既有测试已使用），因此大量注册/回滚状态机可直接宿主测试。
4. 既有先例：`wry/src/inject_initialization_scripts.rs` 以 `#[cfg(any(android, test))]` 在宿主编译纯 helper 并测试；本设计沿用该模式新增 `wry/src/ohos_pure.rs` 与 `tao/src/ohos_pure.rs`（`#[cfg(any(target_env = "ohos", test))]`，仅依赖 std 与 crate 自身公开类型，不依赖 tokio/ability），由 OHOS 模块调用并在宿主 `#[cfg(test)] mod tests` 中覆盖，作为 llvm-cov 宿主可插桩增量行的主要来源。
5. `scripts/host-check.ps1` 位于 `D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`（仓外），包含 OHOS target check；本设计只引用不修改。

### 跨 phase 接口约束

- 保持公开接口兼容：`tao::window::WindowBuilder::with_background_color` 签名与语义不变（p2 `window_ops.rs` 依赖）；`wry::WebViewBuilderExtOhos` 既有方法不变，仅做加法；`ResourceExt::resource_manager()` 仍返回 `Option<ResourceManager>`；`tao::event_loop::EventLoop::new()` 仍返回 `EventLoop<()>`。
- 主仓已 grep 确认无 `openharmony_ability::Event::WindowResize` 消费方、无 `WebviewHttpsInterceptRequest`/`WebviewNewWindowRequest` 字面量构造方、无 `ClipboardContent` 字面量构造方、无 `WindowClient::request_user_attention` 调用方。因此对 `Event::WindowResize` 增加 `source` 字段、`WebviewHttpsInterceptRequest` 增加 `body` 字段、`WebviewNewWindowRequest` 增加可选几何字段、`ClipboardContent` 增加 `html` 字段、`WindowClient::request_user_attention` 增加 `kind` 参数均为 deps-tauri3 内部契约演进，不会破坏主仓编译；`deps-tauri3` 内唯一字面量构造方（`callbacks.rs:999` 测试）随本 phase 更新。
- p2 的 `window_ops.rs` 将 `set_cursor_position` 映射为 `FeatureSupport::Unsupported("set_cursor_position is not supported on OHOS")`，p3 保持 `NotSupported` 返回，语义一致。

### §8 归属 p3 的无法判定项核实结论（仅记录，不改代码）

| 条目 | 核实结论 | 处置 |
|------|----------|------|
| 无痕模式 / HTTP 认证清理 | `WebviewDefaultStoreClient::clear_resource_cache` / `clear_http_auth` 对 `incognito=true` 显式返回 `Err`；wry `incognito` 透传到 `create` 请求 | 保留现状；manual-tests 记录待真机确认 |
| `native-event` controller 校验 | `events.rs` `"native-event"` 分支无 `is_current_controller` 校验，而 `"native-key-event"` 有；ArkTS 侧按 controller 过滤 | 保留现状；manual-tests 记录多 webview 场景 |
| `create_pdf` 回调语义 | 失败路径同时 `callback(false)` 并返回 `Err`；JS Promise 只 settle 一次（第二次调用为 no-op） | 保留现状；manual-tests 记录失败打印场景 |
| RGBA 格式 | `rgba_to_argb_hex` 输出 `#AARRGGBB`，`contracts.rs` 注释写 `#RRGGBB`；ArkWeb `setBackgroundColor` 接受 `#AARRGGBB` | 保留行为；不修改注释（§8 记录-only），notes 记录注释失实 |
| `run_return` 返回值 | OHOS `run_return` 固定返回 0，无退出码通道 | 保留现状；manual-tests 记录 |
| composite 缩放口径 | `content_rect`（vp）与 `scale()`（density）分离；`inner_rect_for` 组合 outer+drawable 偏移 | 保留现状；manual-tests 记录高密度屏缩放 |
| `clear_all_browsing_data` 范围 | 清理 cookies/cache 的范围由 ArkTS 实现决定 | 保留现状；manual-tests 记录 |
| `ensure_engine` | `ensure_web_engine_initialized` 仅在 create 路径调用一次 | 保留现状；notes 记录 |

## Goals / Non-Goals

**Goals:**

- §5.1 / §5.2 / §5.3 全部可判定条目落地，且每项行为在宿主可测部分有确定性 UT（新增/修改生产行 llvm-cov 增量覆盖率 ≥80%）。
- wry/tao/ability 公开接口只做向后兼容的加法或已确认无主仓消费方的字段/参数扩展；panic 面（`expect`/`unreachable!`/`unwrap`）按报告逐项消除或降级为可观测错误/告警。
- 新增/变更的 ArkTS 契约字段（`WebviewDebuggingAccessRequest`、`WindowUserAttentionRequest`、`WebviewHttpsInterceptRequest.body`、`WebviewNewWindowRequest` 可选几何、`requestUserAttention(kind)`）在 `deps-tauri3` 的 ArkTS 源码内同步。
- 文档与同步闭环：pin 记录、rwh 文档、manual-tests 第十八章、companion 同步步骤与 commit 记录、§8 结论。

**Non-Goals:**

- 不修复 §8 无法判定项（不改代码，仅记录）。
- 不修改主仓 `packages/**`、`examples/**`；不重新生成 patch series（由 PM 在全部 phase 后执行）。
- 不新增 `tao::event::WindowEvent::Ime` 公开变体（会改变 trait/枚举层级与跨 crate 语义，超出 phase 授权）；IME 预览/选择以「已提交文本 + 合成按键 + 调试日志」表达，并在 manual-tests 记录限制。
- 不修复 OHOS 平台物理限制（拖拽 enter 无路径、ArkTS `onNewWindow` 不传几何、API<14 置顶/API<21 自启动不可用）——以显式告警/错误/文档化降级表达。

## Decisions

### D1 wry：创建属性显式消费与 builder 扩展

- `new_inner`（`wry/src/ohos/mod.rs::new_inner`）由 `let WebViewAttributes { .. } = attrs` 的 `..` 改为显式解构全部字段。已消费字段保持现有接线：`id`、`url`、`html`、`headers`、`incognito`、`initialization_scripts`、`ipc_handler`、`devtools`、`custom_protocols`、`background_color`、`transparent`、`visible`、`autoplay`、`user_agent`、`javascript_disabled`、`navigation_handler`、`document_title_changed_handler`、`on_page_load_handler`、`new_window_req_handler`、`download_started_handler`、`download_completed_handler`、`bounds`、`clipboard`、`zoom_hotkeys_enabled`、`drag_drop_handler`。新增消费 `focused`：创建成功后按现有 `PendingOp::Focus` 队列调用 `handle.focus()`（`InnerWebView` 无 `set_focus`；现有 focus 调用点为 `ohos/mod.rs` 的 `handle.focus().await`）。`WebViewAttributes` 无 `title` 字段（WebView 无标题属性；窗口标题由 tao `WindowBuilder` 负责）。
- 显式忽略并文档化 6 个字段：`context`、`proxy_config`、`background_throttling`、`general_autofill_enabled`、`accept_first_mouse`、`back_forward_navigation_gestures`（在 `WebViewAttributes` 对应字段注释与 `ohos` 模块顶部说明「OHOS 不支持，忽略」）。纯 helper `ohos_pure::unsupported_attr_names() -> &'static [&'static str]` 返回按字典序的 6 项：`["accept_first_mouse", "background_throttling", "context", "general_autofill_enabled", "proxy_config", "back_forward_navigation_gestures"]`；`focused` 不在其中（已消费）。
- `PlatformSpecificWebViewAttributes` 增加 `parent_handle: Option<u32>`、`dom_storage_access: Option<bool>`、`underlay: Option<bool>`、`native_keyboard: Option<bool>`；`WebViewBuilderExtOhos` 增加 `with_parent_handle(handle: u32)`、`with_dom_storage_access(bool)`、`with_underlay(bool)`、`with_native_keyboard(bool)`（加法）。契约 `WebviewCreateRequest` 的字段为 `parent_handle: Option<u32>`（builder `parent_node(u32)`）、`dom_storage_access/underlay/native_keyboard: Option<bool>`；纯 helper `ohos_pure::creation_plan` 映射后填入。
- 备选：把不支持的字段全部 `unimplemented!`——否决（会破坏现有主仓使用方）；把 `WebViewAttributes` 改为非 `#[non_exhaustive]` 结构——否决（上游 API 兼容性）。

### D2 wry：NewWindowFeatures、拖拽、脚本合并、打印文件名

- `NewWindowFeatures`：`WebviewNewWindowRequest`（`plugin-webview/src/contracts.rs`，`#[napi(object)] #[derive(Clone, Debug)]`）增加可选字段 `width/height/x/y: Option<f64>`；napi Option 字段在 ArkTS 未提供时为 `None`（在 `contracts.rs`/`callbacks.rs` 测试中验证缺省反序列化），ArkTS 当前不发送几何 → 平台受限，文档化；wry 用 `ohos_pure::new_window_features_from_parts(Option<f64>, Option<f64>, Option<f64>, Option<f64>)` 映射为 `NewWindowFeatures { size, position, .. }`；`NewWindowResponse::Create => false` 在 `ohos` 模块注释说明（当前平台无法真正新建窗口，记录告警）。`callbacks.rs:999` 现有测试字面量随新增字段更新（显式 `None`）。
- 拖拽 enter：`ohos_pure::drag_enter_payload(x: f64, y: f64) -> DragEnterPayload` 保留坐标，`paths: Vec<String>` 恒为空；`ohos` 模块与 `contracts.rs` 注释说明原因（`onDrop` 才可 `getData`）。不加虚假路径。
- 脚本合并：`ohos_pure::merge_initialization_scripts(&[String]) -> Option<String>`：空 → `None`；单个 → 原文；多个 → `join(";\n")`。`ohos/mod.rs` 脚本注入调用它，保持单脚本零改动、多脚本顺序与分隔稳定。
- 打印临时文件名：`ohos_pure::print_temp_file_name(pid: u32, seq: u64) -> String` = `format!("wry_print_{pid}_{seq}.pdf")`；`ohos` 模块用进程级 `AtomicU64` 生成 `seq`（替代 `millis`），`schedule_print_temp_cleanup` 路径解析不变。
- 备选：用时间戳+随机数——否决（需额外 RNG 依赖且仍可能碰撞）；用 `tempfile` crate——否决（新增依赖、改动清理逻辑）。

### D3 wry：devtools、cookie、响应头

- `close_devtools`：`ohos_pure::devtools_state_after_close(success: bool, current: bool) -> bool`（成功 `false`，失败保持 `current`）；`set_web_debugging_access(false)` 成功后才 `devtools_open.store(false)`；handle 未就绪时入队 `PendingOp::ClearDevtools(Arc<AtomicBool>)`，replay 时同样按成功与否更新。`DEVTOOLS_ENABLED` 进程意图沿用既有 `devtools_close_intent`。
- `set_cookie`：`ohos_pure::cookie_target_url(domain: &str, path: Option<&str>) -> Option<String>`：
  - 对 domain 先 `trim()`，再 `trim_start_matches('.')`（保留现有 `.example.com` 语义）；结果为空 → `None`（调用方回退当前 URL）。
  - path：`None` 或空串 → `"/"`；以 `'/'` 开头 → 原样；否则补前导 `'/'`（如 `"app"` → `"/app"`）。
  - 结果 `format!("https://{host}{path}")`。
  - 边界测试：`(".example.com", Some("/app")) → "https://example.com/app"`；`("example.com", Some("app")) → "https://example.com/app"`；`("example.com", Some("")) → "https://example.com/"`；`("example.com", None) → "https://example.com/"`；`("", None) → None`；`("  ", Some("/x")) → None`；`(".", Some("/x")) → None`。
- cookie 读取：wry `cookies_for_url` 传 `include_http_only = true`；ability `WebviewHandle::cookies_with_url` 同步改为 `true`；`cookies::fetch_cookies_for_url_with` 使用注入 seam 可测。
- 响应头：`ohos_pure::header_value_lossy(&[u8]) -> String`（`String::from_utf8_lossy`，非 UTF-8 时记录一次 `warn!`）；`headers_to_btree` 不再用 `to_str().unwrap_or("")` 丢弃值，多值仍逗号合并，空值保留。
- 备选：非 UTF-8 头直接丢弃——否决（报告要求保留可读部分且告警）；`headers_to_btree` 改为多值不合并——否决（改变 `HeaderMap` 语义面）。

### D4 wry：HTTPS 拦截请求体与长度头

- 契约：`WebviewHttpsInterceptRequest` 增加 `pub body: Option<Vec<u8>>`（`#[derive(Default)]` 已存在，字段默认 `None`）。ability `install_https_declaration`：`request.http_body_stream()` 为 `Some` 时 `read_to_end` 后异步回调内构造请求（`body: Some(bytes)`），再调用 `https_intercept_decision` 并 `https_intercept_response`；为 `None` 时保持同步路径（`body: None`）。纯 helper `protocol::https_request_parts` 构造结构体（宿主测试 body 字段）。
- wry 侧：`ohos_pure::apply_https_intercept_body(headers: BTreeMap<String, String>, body: Option<&[u8]>) -> (BTreeMap<String, String>, Option<Vec<u8>>)`：
  - `body = Some(bytes)`：删除 `transfer-encoding`（`read_to_end` 已去分块）；`content-length` 存在则保留，缺失则写入 `bytes.len()`；body 原样转发。
  - `body = None`：删除 `content-length` 与 `transfer-encoding`（现有行为，避免与空 body 不一致）。
- 备选：把 body 塞进 header——否决；在 wry 侧保留 `transfer-encoding`——否决（已解块，保留会令对端挂起）。
- 真机验证：ArkTS `onRequestStart` 的 `http_body_stream` 行为记录到 manual-tests 第十八章「待真机验证」。

### D5 wry：JS 求值错误、BridgeExecutor 错误传播、dispose_child

- `eval_callback_payload` 改为 `E: Display`：`Err(e)` → `{"error":"<JSON 转义后的 e>"}`。新增 `ohos_pure::json_error_payload(msg: &str) -> String`（手写转义 `"`、`\`、`\n`、`\r`、`\t` 及 `< 0x20` 的 `\u00XX`，不引入 `serde_json`）。同步更新 `wry/src/lib.rs::evaluate_script_with_callback` 文档注释（原写「exception → null」）。备选：保留 `"null"`——否决（报告要求错误可传播且仍 settle Promise）。
- `BridgeExecutor`：
  - `ohos_pure::bridge_init_error(stage: &str, detail: impl Display) -> String` 生成统一错误文本 `"wry bridge runtime initialization failed ({stage}): {detail}"`。
  - `new_exclusive() -> Result<Self, String>`：`Builder::build().map_err(|e| bridge_init_error("create runtime", e))?`；线程 spawn 同理（`"spawn thread"`）；`new() -> Result<Self, String>`；`shared() -> Result<Self, String>` 用 `OnceLock<Result<BridgeExecutor, String>>`（`ohos_pure::shared_init_result` 可测：首次失败后重复调用返回同一错误且初始化只执行一次）。
  - `BridgeExecutor::inert()`：`handle: Option<Handle>`，`spawn` 在 `None` 时 `warn!` 并丢弃（不 panic）；用于初始化失败后保持结构可构造。
  - wry `InnerWebView` 创建路径将 `shared()?` 的错误映射为 `Error::OpenHarmonyInitError` 返回给调用方（不 panic）。`pump_thread_alive()` 对 inert 返回 `false`。
- `dispose_child`：`dispatch_or_queue_op(...)` 返回 `Err` 时 `log::warn!("[wry] dispose_child dispatch failed: {e}")`（不再忽略）。
- 备选：`BridgeExecutor` 继续 `expect`——否决（报告明确 panic 面）；把 tokio 提为宿主依赖以便测试——否决（会改变 wry/tao 的宿主依赖面）。

### D6 plugin-webview：scheme 注册覆盖/回滚、clear、URL 解析、响应头

- `record_declaration_and_reserve` 由 `.or_insert(declaration)` 改为 `insert`，返回 `(Option<String> install_target, Option<ProtocolDeclaration> previous)`；`bind_custom_protocol_async_in_session` 在 `install_and_record` 返回 `Err` 时用 `restore_declaration_entry` 恢复 `previous`（`Some` 放回、`None` 删除）。动态查找 `resolve_protocol_callback` 已按 `state.declarations` 实时查找，因此重复注册无需重新安装即可切换回调；已安装场景返回 `install_target = None`。
- 纯 helper（`protocol.rs`，对 `BTreeMap<String, BTreeMap<String, D>>` 泛型）：`record_declaration_entry`、`restore_declaration_entry`、`remove_declaration_entry`，宿主测试用 `D = u32` 覆盖覆盖/恢复/删除语义。
- `clear_tag_scheme_handlers(native_tag) -> Result<()>`：OHOS 下 `Web::new(tag).clear_scheme_handlers().map_err(...)`；`clear_attached` / `clear_all` 聚合结果，失败返回 `Err`；纯 helper `clear_tag_scheme_handlers_with(clear_fn)` 注入测试。非 OHOS 返回 `Ok(())`。
- `https_protocol_for_url` 重写为：去 `https://` 前缀；取 authority 到 `/ ? #`；`rsplit('@').next()` 去 userinfo；以 `[` 开头 → `None`（IPv6）；`rsplit_once(':')` 若有端口则要求非空且全 ASCII 数字且 `u16` 可解析，否则 `None`；host 以 `.localhost` 结尾（**大小写敏感**，与现有实现一致，`.LOCALHOST` 返回 `None`）、label 非空且不含 `.` → `Some(label)`；否则 `None`。备选：引入 `url` crate 解析——否决（ability 插件无 `url` 依赖，且规则简单可测）。
- 响应头：`deliver_response` 中 header value 与 `content-type` 用 `protocol::header_value_str(bytes) -> Option<&str>`（`std::str::from_utf8`），非法值跳过并 `warn!`；`content-type` 非法则回退默认 `application/octet-stream`。纯 helper `response_headers_checked` 供宿主测试。

### D7 plugin-webview：js_proxy/client 回滚、cookie、debugging 契约

- `js_proxy::build_in_session` 拆为 `build_in_session_with(self, session, install_fn)`：每条 declaration 生成进程唯一 `id: u64`（`NEXT_DECLARATION_ID` 原子计数），先把 declaration push 进 `state.declarations`，安装失败时按 `existing.id == declaration.id` 用 `rposition` 精确移除该次 push 的条目再返回 `Err`（并发同名同方法声明不会误删）；生产路径传 `install`。宿主测试注入 `Err` closure 断言 declarations 为空，并覆盖同名同方法并发追加时失败仅移除自身声明。
- `client::create` / `create_native`：把「record_https_intercept + options_for + call」抽为 `create_with_call(request, call_fn)`：`call_fn` 返回 `Err` 时调用 `self.rollback_registrations(&id)`（二次失败仅 `warn!`），再返回原始 `Err`；`Ok` 原样返回。`rollback_registrations` 已覆盖 callbacks、js_proxy、protocol（含 https_intercepts）。宿主测试用注入 `call_fn = Err` + 默认 `WebviewSessionState` 断言拦截与回调登记被清除。
- `WebviewHandle::cookies_with_url` → `cookies::fetch_cookies_for_url(&url, incognito)`（`include_http_only = true`）；`cookies.rs` 新增 `fetch_cookies_for_url_with(url, incognito, fetch: impl FnOnce(&str, bool, bool) -> Result<String>)`，宿主测试捕获 `include_http_only == true`。
- `set_web_debugging_access`：新增 `WebviewDebuggingAccessRequest { id: String, enabled: bool }`（`impl_bridge_napi_type!("ohos.webview.DebuggingAccessRequest")`），`handle.rs` 改用它；ArkTS `plugins/webview/src/main/ets/WebviewPlugin.ets` 的 `"set-web-debugging-access"` 分支读取 `req.enabled`；`plugin-webview/src/lib.rs` 的 `check!` 增加类型名校验。备选：继续复用 `WebviewControllerRequest.visible`——否决（语义混淆，报告要求专用契约）。

### D8 tao：窗口创建属性、标题缓存

- `Window::new` 首个 UIAbility 窗口（无 cached client）走 `seed_creation_attrs`：几何（inner_size/outer_position）与背景色通过 `spawn_or_queue` / `spawn_or_queue_deferred` 排队，创建完成后 replay；id 0 的就绪判定为「创建握手就绪且 `app.window()` 可解析」（`ohos_pure::window_ops_ready`），桥未就绪时排队而非丢弃，`bridge_client` 成功解析或事件循环 drain 时回放；`set_focus` 在 client 缺失时同样走延迟队列。`preferred_theme` 创建期记录 `APP_THEME_OVERRIDE` 并取得单调代际 `APP_THEME_GENERATION`（`record_theme_override` 返回 `(mode, generation)`，更新在 `THEME_OVERRIDE_LOCK` 内串行化），随后排队一个只下发捕获 mode 的 seed；重放前与 `spawn_theme_mode` 持锁检查时均校验 `theme_override_is_current(generation)`，若期间已有更晚的显式 `set_theme` 则跳过 seed（不覆盖新意图、不派发旧 mode）；异步 `setColorMode` 失败仅在该代际仍为当前时回滚 FOLLOW。新增纯 helper `ohos_pure::creation_plan`（tao 版）汇总 `focused/focusable/visible/preferred_theme/window_icon` 的决策：`focused` → 创建后 `set_focus`；`focusable` → `set_focusable`；`visible == false` → `set_visible(false)`（UIAbility 窗口按既有契约记录错误并保持不动）；`preferred_theme` → 代际守卫的 `spawn_seed_app_theme`；`window_icon` → 记录告警（OHOS 不支持设置窗口图标）并忽略。
- `set_window_icon`：`log::warn!("[tao ohos] set_window_icon is not supported on OHOS; icon ignored")`，不 panic、不静默。
- 标题缓存：`Window` 构造时以 builder `title` 初始化 `title: Mutex<Option<String>>`（`Some(title)`，未设置时 `None`），并更新 `window.rs` 中「NOT seeded from the builder title」注释为「seeded from builder title」；`set_title` 与 `title()` 用 `ohos_pure::lock_or_recover(&self.title)`（`unwrap_or_else(|p| p.into_inner())`）替代 `expect`/`unwrap`。备选：删缓存改为查询 ArkTS——否决（异步桥无同步 getter）。

### D9 tao：异步 setter 队列一致性、子窗口可见性回滚

- `set_cursor_grab`、`set_ignore_cursor_events`、`set_cursor_visible`、`set_content_protection`：当 `window_id` 为 `None` 时返回 `NotSupported`；当 client 尚未就绪时统一走 `spawn_or_queue_deferred`（替换 `set_cursor_visible` 的直接 `runtime.spawn` 与其余三处的「仅 warn」），就绪后 replay。纯 helper `ohos_pure::deferred_setter_outcome(has_client: bool, window_id: Option<i64>) -> DeferredOutcome::{Dispatch, Queue, NotSupported}`。
- 子窗口 `set_visible(false)` / `set_visible(true)`：调用前快照镜像位 `VisibilityMirror { visible, minimized }`；hide 异步结果 `Err` 时通过 `ohos_pure::rollback_visibility(before, result)` 恢复镜像并 `warn!`；show 在 spawn 前写入 `visible=true`（minimized 时同时写 `minimized=false`）作为意图镜像；两条路径都走 `spawn_or_queue_deferred_with_fallback`，延迟队列在 replay 时仍无法解析 bridge client 而丢弃该 op 时恢复 `before` 快照，避免镜像卡在隐藏/显示不一致态。UIAbility 窗口仍按既有日志降级（无子窗口可见性语义）。

### D10 tao + ability：`WindowResize` 派发（四段协同）

根因：`lifecycle.rs` 的 `windowSizeChange` 发 `Event::WindowResize` 到窗口 id，`xcomponent.rs on_surface_changed` 也发同名事件但可能带 owner 的 `DefaultXComponent` 窗口 id 0；tao 侧 `MainEvent::WindowResize` 直接丢弃；装饰-only 变化时 `inner_rect` 缓存陈旧。

1. **ability `xcomponent.rs::on_surface_changed`**：发事件前用 `app.render_window_id(&owner).unwrap_or(window_id)` 解析实际窗口 id（纯 helper `resolve_resize_window_id(owner_window_id, registered)`）；消除 DefaultXComponent 误路由到 0。
2. **ability `Event::WindowResize`**：增加 `source: ResizeSource`（`pub enum ResizeSource { Window, Surface }`，`Copy`，定义于 `event.rs`，经 `pub mod event` 公开为 `openharmony_ability::event::ResizeSource`）；`lifecycle.rs` 的 `window_size_change` 发 `Window`，`xcomponent.rs` 发 `Surface`。`Event` 非 `#[non_exhaustive]`，属结构体式枚举变体字段加法；主仓无消费方（已确认），notes 记录。
3. **ability ArkTS `WindowManager.ets`**：新增公共 `notifyWindowRectLayout(windowId: number)`：对 main UIAbility 窗口与受管窗口调用 `readWindowRectSnapshot` → 构造 `WindowRectEventWrap` 经 `events.rectChange` 分发（驱动 `WindowEventObserver` → `onWindowRectChange`）→ `BridgeHostRegistry.refreshComponentWindowRect`；`setDecorationsForWindow` 主窗口路径调用它（修复装饰-only 变化缓存陈旧）；`WebviewSurface` 的 `onAreaChange`（`handleWebviewAreaChange`）在 debounce 前调用 `WindowManager.getInstance().notifyWindowRectLayout(data.windowId ?? 0)` 合成 rect 变化。float 路径保留既有 `notifyFloatTitleBarLayout`。
4. **tao `MainEvent::WindowResize { window_id, size, source }`**：
   - `source == Surface`：`app.set_inner_rect_size(window_id, size.width, size.height)`（新增 `OpenHarmonyApp::set_inner_rect_size`，见 D14）→ 读 `app.inner_rect_for(window_id)` → 经 `ohos_pure::resize_dispatch(source, inner_rect, last)` 与 `LAST_DISPATCHED_RECTS` 去重 → 派发 `WindowEvent::Resized(PhysicalSize)`。
   - `source == Window`：仅更新 outer rect 尺寸缓存（`app.set_window_rects` 只改 outer 尺寸），不直接派发 `Resized`（紧邻的 `ContentRectChange` 携带 drawable 度量并派发 `Moved/Resized`）；若后续 `ContentRectChange` 被去重（几何未变）则无事件，符合「外框-only 变化不改变内容区」。
- 备选：tao 侧收到任何 `WindowResize` 都直接派发 `Resized`——否决（Surface 与 Window 两个来源会重复派发，且外框变化不等于内容区变化）；只在 ArkTS 合成 rect 变化——否决（XComponent 尺寸变化本身仍需要派发，且默认 XComponent 路由到 0 的问题在 ability 层更易统一修复）。

### D11 tao：IME、按键 Action、scancode

- 按键：`Action::Down` → `Pressed`、`Action::Up` → `Released`，其余 `Action` 不再误判为 `Released`，改为 `debug!` 并跳过（不更新 `PRESSED_KEYS`/修饰键）。纯 helper `ohos_pure::key_state_for_action(down: bool, up: bool) -> Option<ElementState>`。
- IME：tao 0.35 无 `WindowEvent::Ime`/preedit；`ohos_pure` 定义本地纯枚举（不依赖 ability/`ohos_ime_binding`）：
  `enum ImeEventKind { Text, Backspace, Enter, ImeHide, ImeShow, DeleteForward, MoveCursorUp, MoveCursorDown, MoveCursorLeft, MoveCursorRight, Preview, FinishPreview, Selection, ExtendAction }`；
  `enum SyntheticKey { Backspace, Enter, Delete, ArrowUp, ArrowDown, ArrowLeft, ArrowRight }`；
  `enum ImeMapping { ReceivedText, Synthetic(SyntheticKey), LogOnly(&'static str) }`。
  `ohos_pure::ime_mapping(kind: ImeEventKind) -> ImeMapping`：`Text` → `ReceivedText`；`Backspace` → `Synthetic(Backspace)`；`Enter` → `Synthetic(Enter)`；`ImeHide` → `Synthetic(Enter)`；`ImeShow` → `LogOnly("ime-show")`；`DeleteForward` → `Synthetic(Delete)`；`MoveCursorUp/Down/Left/Right` → `Synthetic(ArrowUp/ArrowDown/ArrowLeft/ArrowRight)`；`Preview`/`FinishPreview`/`Selection`/`ExtendAction` → `LogOnly("ime-preview" | "ime-finish-preview" | "ime-selection" | "ime-extend-action")`。`event_loop.rs` 的调用点把 `openharmony_ability::event::ImeEvent`（含 `ImeStatusEvent(KeyboardStatus::Hide)` 等）穷举转换为 `ImeEventKind` 后调用 `ime_mapping`；`Text` 仍发 `ReceivedImeText`，`Synthetic` 走既有 `emit_synthetic_key`（`Delete` 用 `Key::Delete`/`KeyCode::Delete`，方向键用对应 `Key`/`KeyCode`），`LogOnly` 记 `debug!`。限制写入 manual-tests 与 `event_loop.rs` 注释。
- scancode：`keycodes.rs` 新增 `keycode_to_scancode(code: KeyCode) -> Option<u32>`：`KeyCode::Unidentified(NativeKeyCode::Ohos(raw))` 直接 `u32::try_from(raw).ok()`；否则查 `OnceLock<HashMap<KeyCode, u32>>`，表由 `ohos_pure::build_reverse_scancode_table(to_physical, MAX_OHOS_SCANCODE = 4096)` 扫描 `0..=4096` 跳过 `Unidentified` 条目构建（首值优先）。`keycode_from_scancode(scancode)` 用 `ohos_pure::keycode_from_scancode_with(scancode, |raw| to_physical(Keycode::from(raw)))`：结果 `Unidentified` → `Unidentified(NativeKeyCode::Ohos(scancode as i32))`，其余保留。备选：手写反向大表——否决（易与 `to_physical` 漂移）。

### D12 tao：EventLoop 初始化、run、NewWant、Pause/SaveState

- `BridgeExecutor::new() -> Result<Self, String>`（错误经 `ohos_pure::bridge_init_error`），新增 `BridgeExecutor::inert()`（`handle: Option<Handle>`，`spawn` 在 `None` 时 `warn!`）。`EventLoop` 持有 `init_error: Option<String>`；`EventLoop::new(attributes)` 签名与返回类型不变（`EventLoop<T>`）：`openharmony_app` 取 `attributes.openharmony_app.or_else(current_app)`，缺失时用 `OpenHarmonyApp::default()` 并记录 `init_error = Some(ohos_pure::event_loop_init_error(...))`，`log::error!`；bridge 失败同样记录 `init_error` 并改用 `inert()`。`run_return` 开头若 `init_error.is_some()` 则记录并直接返回 `0`（不注册 handler）。
- `run(mut self, event_handler)` 改为直接调用 `self.run_return(event_handler)` 后返回（移除 `Box::leak(Box::new(self))`）。保活机制：`run_return` 把 handler 存入 `self.event_loop`（`Arc<RefCell<Option<Box<dyn FnMut(...)>>>>`），并把 `event_loop_cell`、`user_events_receiver`、`window_target`、`openharmony_app` 的 `'static` 克隆捕获进注册到 `OpenHarmonyApp::run_loop` 的闭包（该闭包由 `OpenHarmonyApp` 持有直至 ability 结束），因此 `self` 在 `run` 返回时 drop 后 handler 与事件通道仍存活；`user_events_sender` 随 `self` drop，但 `EventLoopProxy` 持有其克隆（消费者在 `run` 前创建 proxy），无 proxy 时本就无法发送事件，通道关闭后 `try_recv` 返回 `Disconnected` 被现有 `while let Ok(..)` 忽略。备选：把 `EventLoop::new` 改为 `Result`——否决（公开 API 破坏）；继续 `expect`/`Box::leak`——否决（报告要求消除 panic 面与泄漏）。
- 测试构造点：`window.rs` 内约 9 处 `BridgeExecutor::new()` 改为 `test_executor()`（`#[cfg(test)]` helper，`BridgeExecutor::new().unwrap_or_else(|e| panic!("test bridge runtime: {e}"))`），panic 仅在测试模块内。
- NewWant：纯 helper `ohos_pure::newwant_uris(uri: &str) -> Option<Vec<String>>`：空串 → `Some(vec![])`（保留热启动信号）；`url::Url::parse` 失败 → `None`；成功 → `Some(vec![url])`。`MainEvent::NewWant` 在 `None` 时记录 error 并**不**派发 `Opened`；`Some` 时派发 `Opened { urls }`。备选：解析失败也派发空 URLs——否决（报告 SC 明确「NewWant 解析失败不派发空 URLs」）。
- `MainEvent::Pause` → 派发 `Event::Suspended`（替换仅 debug 日志）；`MainEvent::SaveState` 保持 debug 日志（tao `Event` 无对应变体，文档化）。备选：为 SaveState 新增公开事件变体——否决（API 扩张）。

### D13 tao + window 插件：request_user_attention 类型与取消、rwh_04/05、monitor

- `UserAttentionType` 变体为 `Critical` 与 `Informational`（`tao/src/window.rs`）。纯 helper `ohos_pure::attention_kind_str(Option<UserAttentionType>) -> &'static str`：`None` → `"cancel"`；`Some(Informational)` → `"information"`；`Some(Critical)` → `"critical"`。
- 契约：`WindowUserAttentionRequest { window_id: i64, kind: String }`（`impl_bridge_napi_type!("ohos.window.UserAttentionRequest")`）；`WindowClient::request_user_attention(&self, window_id: i64, kind: Option<&str>)`（原仅 `window_id`，主仓无调用方）：`normalize_attention_kind(kind) -> Result<&'static str, Error>`：`None` → `Ok("cancel")`，`Some("information")` → `Ok("information")`，`Some("critical")` → `Ok("critical")`，其他 → `Err`（消息含 `"attention"`）；通过 `self.call::<WindowUserAttentionRequest, WindowAcknowledgement>("request-user-attention", ...)` 派发。tao `window.rs::request_user_attention` 调用 `client.request_user_attention(window_id, Some(attention_kind_str(request_type)))`（`None` 时传 `None` → 取消）。
- ArkTS `WindowPlugin.ets` 的 `request-user-attention` 分支用 `parseUserAttentionRequest(payload)` 读取 `windowId` 与 `kind`，调用 `requestUserAttention(windowId, context, kind)`；`WindowPlatformActions.ets`：
  - 新增 `const attentionNotifIds = new Map<number, number>()`（按窗口记录通知 id）。
  - `kind === "cancel"`：查 `attentionNotifIds.get(windowId)`，存在则 `notificationManager.cancel(id)`（失败 `hilog.warn`）并删除映射；无记录则 no-op。
  - `information` / `critical`：先取消该窗口既有通知（若有）；发布新通知；`information` 使用 `NOTIFICATION_CONTENT_BASIC_TEXT` 默认文案；`critical` 使用 `notificationSlotType: notificationManager.SlotType.SOCIAL_COMMUNICATION` 与更高优先级文案（平台行为待真机验证）；`publish` 成功后写入 `attentionNotifIds.set(windowId, notifId)`；1600004 重试路径保留。
- rwh_04/05：`tao/src/platform_impl/ohos/window.rs` 的 `raw_display_handle_rwh_05` / `rwh_04` / `display_handle` 中 `unreachable!` 删除；在 OHOS 平台实现顶部对 `#[cfg(all(target_env = "ohos", any(feature = "rwh_04", feature = "rwh_05")))]` 加 `compile_error!("rwh_04/rwh_05 are not supported on OpenHarmony; enable rwh_06 (default) instead")`。同步 `patches/upstream/rwh-04-05.md`（补充编译期拒绝与验证命令）。备选：运行时返回 `Err`——否决（trait 方法签名无 `Result` 返回通道；编译期消息最清晰）。
- monitor：`ohos_pure::display_name_or_fallback(id: u32, name: Option<&str>) -> String`（`None` 或空串 → `format!("Display {id}")`）；`ohos_pure::sanitize_scale(f64) -> f64`（非有限或 `<= 0.0` → `1.0`）；`sanitize_size(w: u32, h: u32) -> (u32, u32)`（单边 0 → 该边取 1；双 0 → `(1, 1)`）。`monitor.rs` 的 `name()`/`scale_factor()`/`size()` 使用之；`bit_depth: 32` 保持并文档化。

### D14 ability：几何、布局、软键盘

- `app/geometry.rs`：新增 `OpenHarmonyApp::set_inner_rect_size(window_id, width, height) -> bool`：读 `self.inner` 中 `inner_rects.get(&window_id)` 的 drawable 快照，保留其窗口相对 `left`/`top`（无快照时取 `(0, 0)`），仅更新 `width`/`height` 后写回 `inner_rects`；**不**把 outer 原点写入 drawable rect（`inner_rect_for` 负责 `outer.left + drawable.left` 组合，避免双重偏移）；outer rect 不变。新增 `try_window_rect_for(window_id) -> Option<Rect>`、`try_content_rect_for(window_id) -> Option<Rect>`；`window_rect_for` 改为 `try_window_rect_for(window_id).unwrap_or_default()`，`content_rect_for(window_id)` 改为 `try_content_rect_for(window_id).unwrap_or_default()`（既有回退语义不变，新增 Option 版本有生产消费者）。
- `display_layout.rs`：`virtual_pixel_ratio()` 查询失败 `warn!` 后回退 `1.0`（`FALLBACK_VIRTUAL_PIXEL_RATIO`）；新增 `fallback_display_name(id: u32) -> String` = `format!("Display {id}")`；`default_display_fallback(id)` 名称用 `fallback_display_name(id)`，scale 查询失败回退 `1.0`（不再 `unwrap_or(0.0)`）。
- `surfaces.rs`：`show_keyboard_for` 失败日志由 `warn!` 升为 `error!` 并记录 `last_keyboard_error: Mutex<Option<String>>`；新增 `OpenHarmonyApp::last_keyboard_error() -> Option<String>` 与 `show_keyboard_for_with(window_id, show_fn)` 注入 seam（`show_keyboard_for` 调用之）。

### D15 ability：服务插件（window / autostart / clipboard / accessibility / resource）

- **window**：`client.rs` 的 `set_window_topmost` 前 `ensure_topmost_supported(sdk_api_version())`：`< 14` 返回 `Err`（「window topmost requires API 14」），`>= 14` 正常派发；`normalize_attention_kind(Option<&str>) -> Result<&'static str, Error>` 接受 `None`（→ `"cancel"`）、`Some("information")`、`Some("critical")`，其他返回 Err。纯 helper 接受 `api: u32` 便于宿主测试。
- **autostart**：`ensure_autostart_supported(api)`：`< 21` → `Err`；`is_enabled` 改为先 gate，返回 `Err` 而非 `Ok(false)`；模块文档注明 `enable` 进入系统自启动设置页（同页不跳转）为平台限制。
- **clipboard**：`ClipboardContent` 增加 `pub html: Option<String>`；`read_content` 增加 `"text/html" if content.html.is_none() => content.html = Some(utf8(bytes, "text/html")?)`；抽出 `collect_content_entries(entries)` 纯 helper（宿主测试 HTML 与非 UTF-8 错误）。`decode_image_to_pixel_map` 改为 `Result<PixelMap, PixelMapDecodeError>`（`InvalidImage` / `UnsupportedDimensions` / `BudgetExceeded` / `DecodeFailed`），`write_native` 对 `Err` 记录 `warn!` 并跳过该图片条目（不再静默 `None`）；纯 helper `decode_image_checked(bytes, budget, decode_fn)` 注入解码闭包测试四类错误与预算恢复。
- **accessibility**：`unsubscribe_state_change` 先取走 handler；bridge 调用失败或 `!accepted` 时，若槽位仍空则回插原 handler（`unsubscribe_with(slot, call_fn)` 泛型 helper 宿主测试）。
- **resource**：新增 `resource_manager_result(&self) -> Result<Option<ResourceManager>, Error>`（读锁中毒 → `Err`）；`resource_manager()` 调它并在 `Err` 时 `warn!` 返回 `None`（签名兼容）。测试通过 `std::thread` 中 panic 毒化锁。

### D16 纯 helper 模块与宿主测试布局

- 新增 `deps-tauri3/wry/src/ohos_pure.rs`（`#[cfg(any(target_env = "ohos", test))]`，在 `wry/src/lib.rs` 声明）：`unsupported_attr_names`、`CreationInput/CreationPlan/creation_plan`、`new_window_features_from_parts`、`merge_initialization_scripts`、`print_temp_file_name`、`drag_enter_payload`、`devtools_state_after_close`、`cookie_target_url`、`header_value_lossy`、`apply_https_intercept_body`、`json_error_payload`、`bridge_init_error`、`shared_init_result`。仅 std + `http`/crate 类型，不依赖 tokio/ability。所有 helper 与测试 seam 默认 `pub(crate)`（仅 crate 内使用）；模块私有。
- 新增 `deps-tauri3/tao/src/ohos_pure.rs`（同 cfg，在 `tao/src/lib.rs` 声明）：`creation_plan`、`initial_title_cache`、`lock_or_recover`、`deferred_setter_outcome`、`rollback_visibility`、`cursor_position_result`、`resize_dispatch`、`key_state_for_action`、`ImeEventKind`/`SyntheticKey`/`ImeMapping`/`ime_mapping`、`build_reverse_scancode_table`、`find_scancode_for_keycode`、`keycode_from_scancode_with`、`attention_kind_str`、`event_loop_init_error`、`newwant_uris`、`display_name_or_fallback`、`sanitize_scale`、`sanitize_size`。所有 helper 为 `pub(crate)`。
- ability 侧纯 helper 直接放在既有模块的 `pub(crate)` 函数中（可宿主编译），测试 seam 使用 `pub(crate)`（如 `record_declaration_entry`、`restore_declaration_entry`、`clear_tag_scheme_handlers_with`、`https_request_parts`、`header_value_str`、`response_headers_checked`、`fetch_cookies_for_url_with`、`build_in_session_with`、`create_with_call`、`decode_image_checked`、`unsubscribe_with`、`resource_manager_result`、`show_keyboard_for_with`、`set_inner_rect_size`、`resolve_resize_window_id`、`ensure_topmost_supported`、`normalize_attention_kind`、`ensure_autostart_supported`、`fallback_display_name`、`last_keyboard_error`、`try_window_rect_for`、`try_content_rect_for`），并在既有 `#[cfg(test)] mod tests` 或新增 `mod tests` 内测试。
- 设备专属测试（`#[cfg(all(test, target_env = "ohos"))]`，位于 `ohos` 模块内）：wry devtools 排队、dispose_child 告警、bridge 失败路径；tao 首个窗口 seed、WindowResize 派发、IME 合成按键、EventLoop 缺 app、NewWant、Pause。宿主不可达，列明于覆盖率报告。
- 文件粒度：`ohos/mod.rs` 已 ~3700 行，禁止继续堆叠；wry 新增逻辑优先放 `ohos_pure.rs` 或按需拆 `ohos/{https,cookie,devtools}.rs`（每文件 ≤600 行、每函数 ≤150 行）；tao 的 `event_loop.rs` 拆分 `ohos/input.rs`（IME/按键/scancode 调用）与 `ohos/resize.rs`（WindowResize/ContentRectChange 去重）时保持现有函数体迁移不改行为；ability `protocol.rs` 的 URL/响应头 helper 可移至新 `https.rs`。

### D17 文档、§8、pin 与 companion 同步

- `notes/manual-tests-ohos.md` 新增 `## 十八、P3 deps-tauri3（wry/tao/ability）修复（ohos-adaptation-fixes-r3-p3）手动用例`，覆盖：HTTPS 拦截请求体转发、cookie HttpOnly、devtools 开关状态、JS 求值错误载荷、首个 UIAbility 窗口属性、标题设置、子窗口可见性回滚、WindowResize/Resized 与装饰-only 变化、IME 删除/光标移动/预览限制、NewWant 热启动、attention 类型与取消、rwh_04/05 编译拒绝、§8 各条核实项；状态统一标注「待真机验证」。ArkTS 侧改动无编译门控（仅 grep/静态检查），全部 ArkTS 行为项列入真机验证清单。
- `patches/upstream/tao-wry-ability.md`：追加「round3 修复 pin 记录」段落（日期、deps-tauri3 相对路径依赖、tao/wry/ability 关键修复摘要、验证命令）。
- `patches/upstream/rwh-04-05.md`：补充 OHOS 编译期拒绝说明与验证命令（`cargo check -p tao --features rwh_04 --target aarch64-unknown-linux-ohos` 预期失败信息）。
- companion 同步步骤（实现阶段执行）：`deps-tauri3` 非 git 仓，无本地 commit；实现完成后列出相对 pin 基线的改动文件清单（tao `ff4bd4ea` / wry `22b3af7` / ability `d723ff89`），由 PM 通过 GitHub API 推送到 `ljy9812/dioxus-ohos-deps` main，得到新 commit hash 写入 `D:\xuqiu\dioxus-ohos\notes\ohos-setup.md`（沿用 p1 记录格式）。patch series 重生成与 `validate-patches.ps1` 由 PM 在全部 phase 后执行。
- §8 结论写入本 design Context 表 + manual-tests 第十八章「§8 核实记录」小节，不产生代码改动。

## Risks / Trade-offs

- [ability `Event::WindowResize` 新增 `source` 字段、`ClipboardContent` 新增 `html`、`WindowClient::request_user_attention` 新增 `kind` 参数对 Rust 消费方是变更] → 主仓已 grep 无消费方；proposal Impact 与 notes 明确列出；`WebviewNewWindowRequest` 新增字段同步更新 `callbacks.rs:999` 字面量；companion 仓内 ArkTS 同步更新。
- [ArkTS `WindowManager.notifyWindowRectLayout` 与 `requestUserAttention` 取消/`critical` 分支依赖现有内部接口与通知槽类型，真机行为未验证] → 仅调用已存在的内部函数/公开 `notificationManager` API；manual-tests 第十八章覆盖主窗口/WebView/装饰变化、attention 三态场景，标注待真机验证。
- [HTTPS 拦截请求体异步读取依赖 ArkTS `http_body_stream` 回调时机] → 失败/无流时回退 `body: None` 且仍响应；manual-tests 覆盖 POST 表单/JSON 与无 body 请求。
- [rwh_04/05 编译期 `compile_error!` 可能被误判为编译环境问题] → 错误信息含明确指引（启用 rwh_06）与文档 `patches/upstream/rwh-04-05.md`。
- [新增/变更契约需 ArkTS 同步，漏改会导致字段反序列化为默认/缺失] → 同一 phase 内同时修改 `deps-tauri3` 的 Rust 契约与 ArkTS `WebviewPlugin.ets`/`WindowPlugin.ets`/`WindowPlatformActions.ets`/`WindowManager.ets`/`WebviewBuilder.ets`，并在 `lib.rs` `check!` 类型名测试中固定契约名；`WebviewNewWindowRequest` 的 Option 缺省反序列化在宿主契约测试验证。
- [wry/tao OHOS 模块宿主不可编译，纯 helper 与真实调用点可能漂移] → OHOS 模块只做参数转换与调用，逻辑集中在 `ohos_pure`；OHOS-target `cargo check`/`clippy -D warnings` 作为门控；设备 UT 覆盖调用点。
- [宿主覆盖率无法覆盖 wry/tao OHOS 模块与部分设备路径] → 覆盖率报告列明平台不可达文件/分支清单；宿主可插桩增量行目标 ≥80%。
- [deps-tauri3 非 git 仓，改动无版本记录] → 依赖 companion 同步与 pin 文档；实现阶段输出改动文件清单，PM 推送并记录 commit hash。
- [并发约束：本机有其他 cargo 构建] → 设计与实现阶段任何 cargo/dx 命令前检查 `Get-Process cargo,rustc,link` 空闲，串行执行单条命令。

## Test Design

### 策略

- **宿主 UT（主覆盖率来源）**：`wry/src/ohos_pure.rs`、`tao/src/ohos_pure.rs` 与 openharmony-ability 各 crate 的纯 helper/状态机测试；命令：`cargo test -p wry --lib`、`cargo test -p tao --lib`、`cargo test -p openharmony-ability --lib`、`cargo test -p openharmony-ability-plugin-webview --lib`、`-plugin-window`、`-plugin-clipboard`、`-plugin-accessibility`、`-plugin-resource`、`-plugin-autostart`。
- **设备 UT（OHOS target，宿主不编译）**：wry/tao `ohos` 模块内 `#[cfg(all(test, target_env = "ohos"))]` 测试，由真机/模拟器或 OHOS-target 测试流程执行；覆盖率报告中列为平台不可达。
- **静态/编译门控**：`cargo clippy` 各 crate `-D warnings`；OHOS target `cargo check`/`clippy`；`rwh_04/05` 预期编译失败检查；`rg "Box::leak"` 检查；`scripts/host-check.ps1`。
- **文档检查**：对 `patches/upstream/*.md`、`notes/manual-tests-ohos.md`、`notes/ohos-setup.md` 的章节/关键字 grep。
- **真机手动测试**：`notes/manual-tests-ohos.md` 第十八章，全部标注「待真机验证」。

### Spec→Test 映射表

| # | Spec Scenario | 类型 | 测试名（位置） | 可追踪预期值 |
|---|---------------|------|----------------|--------------|
| W1 | focused 与几何创建字段进入创建流程 | 宿主 UT | `ohos_pure::tests::creation_plan_applies_focus_and_geometry`（wry/src/ohos_pure.rs） | 输入 focused=true, transparent=true, background_color=Some("#FF0000") → plan.focused=true、plan.transparent=true、plan.background_color=Some("#FF0000") |
| W2 | parent_handle/dom_storage_access/underlay/native_keyboard 进入创建请求 | 宿主 UT | `ohos_pure::tests::creation_plan_carries_ohos_builder_fields` | parent_handle=Some(7), dom_storage_access=Some(true), underlay=Some(true), native_keyboard=Some(true) → plan 对应字段相等（`WebviewCreateRequest.parent_handle: Option<u32>`、其余 `Option<bool>`） |
| W3 | 不支持的 WebViewAttributes 字段被显式忽略且不产生 panic | 宿主 UT | `ohos_pure::tests::unsupported_attrs_are_listed` | `unsupported_attr_names() == ["accept_first_mouse","background_throttling","context","general_autofill_enabled","proxy_config","back_forward_navigation_gestures"]`（长度 6，逐值相等）；负例：`unsupported_attr_names().contains(&"focused") == false` 且 `!contains(&"bounds")`；`creation_plan(&Default)` 不 panic |
| W4 | 新窗口请求几何字段映射到 NewWindowFeatures | 宿主 UT | `ohos_pure::tests::new_window_features_maps_optional_geometry` | (Some(800),Some(600),Some(10),Some(20)) → size=Some((800,600))、position=Some((10,20))；(None,None,None,None) → size=None、position=None |
| W5 | 多个初始化脚本按序合并并以换行分隔 | 宿主 UT | `ohos_pure::tests::initialization_scripts_merge_in_order` | ["a()","b()"] → Some("a();\nb()")；["x()"] → Some("x()")；[] → None |
| W6 | 同一毫秒内连续打印生成唯一文件名 | 宿主 UT | `ohos_pure::tests::print_temp_file_name_is_unique_per_sequence` | `print_temp_file_name(1234,1)` == "wry_print_1234_1.pdf" != `print_temp_file_name(1234,2)` == "wry_print_1234_2.pdf" |
| W7 | 关闭开发者工具成功后清除打开状态 | 宿主 UT + 设备 UT | `ohos_pure::tests::devtools_close_success_clears_state`；`ohos::mod::tests::ut_close_devtools_success_clears_flag` | `devtools_state_after_close(true,true)==false`；设备：`is_devtools_open()==false` |
| W8 | 关闭开发者工具失败时保留打开状态 | 宿主 UT | `ohos_pure::tests::devtools_close_failure_keeps_state` | `devtools_state_after_close(false,true)==true`、`(false,false)==false` |
| W9 | handle 未就绪时关闭操作排队并在就绪后应用 | 设备 UT | `ohos::mod::tests::ut_devtools_close_queues_clear_op`（OHOS target） | 队列长度 1，replay 后 `devtools_open==false`（宿主不可达，列明） |
| W10 | cookie 的 domain 与 path 组成配置 URL | 宿主 UT | `ohos_pure::tests::cookie_target_url_includes_path_and_dot` | ("example.com",Some("/app")) → Some("https://example.com/app")；(".example.com",Some("/app")) → Some("https://example.com/app")；("example.com",Some("app")) → Some("https://example.com/app")；("example.com",Some("")) → Some("https://example.com/")；("example.com",None) → Some("https://example.com/") |
| W11 | cookie 缺少 domain 时使用当前页面 URL | 宿主 UT | `ohos_pure::tests::cookie_target_url_without_domain_is_none` | ("",None) → None；("   ",Some("/x")) → None；(".",Some("/x")) → None |
| W12 | wry 与 ability 读取 cookie 时包含 HttpOnly 项 | 宿主 UT | `cookies::tests::fetch_cookies_for_url_requests_http_only`；`cookies::tests::fetch_cookies_for_url_forwards_incognito` | 注入闭包捕获 `(url, incognito=false, include_http_only=true)`；`incognito=true` 时捕获 `(url, true, true)` |
| W13 | 响应头非 UTF-8 值有损保留并告警 | 宿主 UT | `ohos_pure::tests::header_value_lossy_preserves_non_utf8` | `[0x66,0xff,0x6f]` → "f\u{FFFD}o"（非空且含替换字符）；`b"ok"` → "ok" |
| W14 | 拦截请求转发请求体并保留 content-length | 宿主 UT | `ohos_pure::tests::https_intercept_body_keeps_content_length`；`protocol::tests::https_intercept_request_includes_body` | headers {content-length:"3", transfer-encoding:"chunked"}, body=Some(b"abc") → body=Some(b"abc")、content-length=="3"、无 transfer-encoding；缺失 content-length 时补写 "3"；ability 结构体 body==Some(vec![1,2,3]) |
| W15 | 拦截请求无请求体时不携带长度头 | 宿主 UT | `ohos_pure::tests::https_intercept_without_body_drops_framing` | headers {content-length:"5", transfer-encoding:"chunked"}, body=None → 两 header 均不存在、body=None |
| W16 | https 拦截请求契约携带 body 字段 | 宿主 UT | `protocol::tests::https_intercept_request_contract_has_body_field` | `WebviewHttpsInterceptRequest { body: Some(vec![1,2,3]), ..Default::default() }.body == Some(vec![1,2,3])`；`WebviewHttpsInterceptRequest::default().body == None` |
| W17 | JS 求值失败回调返回 JSON 错误对象 | 宿主 UT | `ohos_pure::tests::eval_callback_payload_error_is_json_object` | Err("bridge gone") → `{"error":"bridge gone"}`；Err("a\"b\n") → `{"error":"a\"b\n"}`（引号/换行转义） |
| W18 | JS 求值成功回调保持原有载荷语义 | 宿主 UT | `ohos_pure::tests::eval_callback_payload_success_passthrough` | Ok(Some("42")) → "42"；Ok(None) → "" |
| W19 | bridge runtime 构建或线程启动失败返回初始化错误 | 宿主 UT + 设备 UT | `ohos_pure::tests::bridge_init_error_includes_stage_and_detail`；`ohos::mod::tests::ut_bridge_init_failure_returns_err` | `bridge_init_error("create runtime","os error 11")` == "wry bridge runtime initialization failed (create runtime): os error 11" |
| W20 | 共享 executor 失败不 panic 且可重复报告错误 | 宿主 UT | `ohos_pure::tests::shared_init_retries_return_same_error` | 首次 Err("boom") 后第二次仍 Err("boom")，初始化闭包调用计数 == 1 |
| W21 | dispose_child 派发失败记录告警 | 设备 UT | `ohos::mod::tests::ut_dispose_child_logs_dispatch_failure`（OHOS target） | 返回 Err 不 panic，告警包含 "dispose_child"（宿主不可达，列明） |
| W22 | 重复注册同一 scheme 覆盖旧声明与回调 | 宿主 UT | `protocol::tests::record_declaration_overwrites_previous` | 同 webview/scheme 先注册 "A" 再注册 "B" → 返回 previous==Some("A")，当前声明为 "B" |
| W23 | scheme 安装失败恢复先前声明 | 宿主 UT | `protocol::tests::install_failure_restores_previous_declaration`；`protocol::tests::restore_declaration_removes_new_entry` | previous=None 失败后无该 scheme；previous=Some("A") 失败后恢复 "A" |
| W24 | clear_scheme_handlers 结果可被调用方感知 | 宿主 UT | `protocol::tests::clear_tag_scheme_handlers_propagates_failure` | 注入 clearer 返回 Err("denied") → 结果 Err 含 "denied"；Ok → Ok(()) |
| W25 | IPv6 与用户信息 URL 正确判定 localhost 子域 | 宿主 UT | `protocol::tests::https_protocol_for_url_handles_userinfo_and_ipv6` | "https://user@asset.localhost:8443/x" → Some("asset")；"https://[::1]/" → None；"https://asset.localhost/" → Some("asset") |
| W26 | 非法端口与嵌套 localhost 不匹配 | 宿主 UT | `protocol::tests::https_protocol_for_url_rejects_bad_port_and_nested_labels` | "https://asset.localhost:abc/" → None；"https://a.localhost.localhost/" → None；"https://.localhost/" → None；"https://asset.LOCALHOST/" → None（大小写敏感） |
| W27 | 响应中非法 UTF-8 头被跳过并告警 | 宿主 UT | `protocol::tests::deliver_response_skips_non_utf8_header` | 头 [("X-Ok", b"1"), ("X-Bad", [0xff])] → 仅 "x-ok":"1"；非法 content-type → "application/octet-stream" |
| W28 | js_proxy 安装失败移除已登记声明 | 宿主 UT | `js_proxy::tests::build_in_session_install_failure_removes_declaration` | 注入 Err 安装闭包 → `session.proxies` 该 webview 的 declarations 为空，返回 Err |
| W29 | webview 创建失败回滚 https 拦截与回调登记 | 宿主 UT | `client::tests::create_failure_rolls_back_registrations`；`client::tests::create_success_keeps_registrations` | 注入 create 闭包 Err → `https_intercepts` 与 `callbacks` 中该 id 为空；Ok → 保留 |
| W30 | set_web_debugging_access 使用 enabled 字段契约 | 宿主 UT + 静态检查 | `lib.rs::tests::check_webview_debugging_access_request_contract`；ArkTS grep | 类型名 == "ohos.webview.DebuggingAccessRequest"；`WebviewDebuggingAccessRequest { enabled: true }` 序列化字段为 "enabled"；`WebviewPlugin.ets` 含 `req.enabled` |
| W31 | 拖拽 enter 事件路径为空且不伪造路径 | 宿主 UT | `ohos_pure::tests::drag_enter_payload_keeps_coords_and_empty_paths` | `drag_enter_payload(12.0, 34.0)` → x=12.0、y=34.0、paths 为空 Vec；空坐标 (0.0,0.0) 同样 paths 为空 |
| T1 | 首个 UIAbility 窗口应用几何与背景色 | 宿主 UT + 设备 UT | `ohos_pure::tests::creation_plan_applies_geometry_and_background`；`ohos::window::tests::ut_first_uiability_seeds_geometry` | plan.bounds==Some((10,20,800,600))、plan.background_color==Some("#FF0000")；设备：queued op 数 ≥2 |
| T2 | focused/focusable/visible/preferred_theme 在创建后应用 | 宿主 UT | `ohos_pure::tests::creation_plan_applies_focus_and_theme` | focused=true, focusable=false, visible=true, preferred_theme=Some("dark") → plan 对应字段相等 |
| T3 | window_icon 请求记录告警且不 panic | 宿主 UT | `ohos_pure::tests::creation_plan_records_icon_ignore` | window_icon=Some(...) → plan.icon_ignored==true；None → false |
| T4 | 标题缓存从 builder 标题初始化 | 宿主 UT | `ohos_pure::tests::title_cache_seeded_from_builder` | `initial_title_cache(Some("My App"))==Some("My App")`；`initial_title_cache(None)==None` |
| T5 | 标题锁中毒后仍可读写且不 panic | 宿主 UT | `ohos_pure::tests::title_cache_survives_poison` | 毒化 Mutex 后 `lock_or_recover` 返回 guard，写入 "ok" 后可读 "ok" |
| T6 | 客户端未就绪时异步 setter 排队并在就绪后应用 | 宿主 UT | `ohos_pure::tests::deferred_setter_queues_when_client_missing` | `deferred_setter_outcome(false, Some(1))==Queue`；`(true, Some(1))==Dispatch` |
| T7 | 无窗口 id 时异步 setter 返回 NotSupported | 宿主 UT | `ohos_pure::tests::deferred_setter_without_window_id_is_not_supported` | `(false, None)` 与 `(true, None)` 均 == NotSupported |
| T8 | set_cursor_position 保持 NotSupported | 宿主 UT | `ohos_pure::tests::cursor_position_remains_not_supported` | `cursor_position_result()` 为 Err，消息 == "set_cursor_position is not supported on OHOS" |
| T9 | 子窗口隐藏失败回滚镜像可见状态 | 宿主 UT | `ohos_pure::tests::subwindow_visibility_failure_restores_mirror` | before {visible:true,minimized:false}, Err → 恢复为 {true,false}；Ok → {false,true} |
| T10 | Surface 尺寸变化更新内区缓存并派发 Resized | 宿主 UT + 设备 UT | `ohos_pure::tests::surface_resize_emits_resized_and_updates_cache`；`ohos::event_loop::tests::ut_window_resize_dispatches_resized` | `resize_dispatch(Surface,(800,600),None)` → Resized(800x600) 且缓存更新为 (800,600) |
| T11 | 重复尺寸变化去重不重复派发 | 宿主 UT | `ohos_pure::tests::duplicate_resize_is_deduplicated` | `resize_dispatch(Surface,(800,600),Some((800,600)))` → Dedup |
| T12 | 外框尺寸变化仅更新外框缓存 | 宿主 UT | `ohos_pure::tests::window_source_resize_updates_outer_only` | `resize_dispatch(Window,(800,600),None)` → UpdateOuterOnly |
| T13 | DefaultXComponent 尺寸变化归属到实际窗口 | 宿主 UT | `app::geometry::tests::surface_resize_uses_registered_window_id` | `resolve_resize_window_id(0, Some(7))==7`；`resolve_resize_window_id(7, None)==7` |
| T14 | 删除后移与光标移动映射为合成按键 | 宿主 UT | `ohos_pure::tests::ime_delete_forward_and_cursor_move_map_to_synthetic_keys` | DeleteForward→Synthetic(Delete)；MoveCursorUp/Down/Left/Right→Synthetic(ArrowUp/Down/Left/Right) |
| T15 | 预览与选择事件不误发按键并记录调试日志 | 宿主 UT | `ohos_pure::tests::ime_preview_and_selection_are_log_only` | Preview/FinishPreview/Selection/ExtendAction → LogOnly 且标签分别为 "ime-preview"/"ime-finish-preview"/"ime-selection"/"ime-extend-action" |
| T16 | 未知按键 Action 不派发 Released | 宿主 UT | `ohos_pure::tests::unknown_key_action_is_ignored` | `key_state_for_action(true,false)==Some(Pressed)`；`(false,true)==Some(Released)`；`(false,false)==None` |
| T17 | 已知 KeyCode 映射为 scancode 并可逆向还原 | 宿主 UT | `ohos_pure::tests::keycode_scancode_roundtrip` | 注入 2017→KeyA、2018→KeyB：table[KeyA]==2017；find(KeyB)==Some(2018) |
| T18 | 未知 scancode 返回 Unidentified | 宿主 UT | `ohos_pure::tests::unknown_scancode_is_unidentified_ohos` | forward(9999)=Unidentified(Ohos(0)) → 结果 `Unidentified(NativeKeyCode::Ohos(9999))`；forward(2017)=KeyA → KeyA |
| T19 | request_user_attention 传递 information/critical 类型 | 宿主 UT + 静态检查 | `ohos_pure::tests::attention_kind_maps_information_and_critical`；ArkTS grep | `attention_kind_str(Some(Informational))=="information"`、`Some(Critical)=="critical"`；`WindowPlatformActions.ets` 接收 kind 参数并分支 "information"/"critical" |
| T20 | request_user_attention 取消类型清除请求 | 宿主 UT + 静态检查 | `ohos_pure::tests::attention_kind_none_cancels`；ArkTS grep | `attention_kind_str(None)=="cancel"`；`WindowPlatformActions.ets` 对 "cancel" 调用 `notificationManager.cancel(id)` 并删除 `attentionNotifIds` 映射 |
| T21 | 启用 rwh_04/rwh_05 时编译期明确拒绝 | 编译门控 | `cargo check -p tao --features rwh_04 --target aarch64-unknown-linux-ohos` | 编译失败且 stderr 含 "rwh_04/rwh_05 are not supported on OpenHarmony" |
| T22 | EventLoop 缺少 app 时记录初始化错误且 run 安全返回 | 宿主 UT + 设备 UT | `ohos_pure::tests::event_loop_init_error_message`；`event_loop::tests::ut_missing_app_run_returns_zero` | 消息 == "EventLoop requires an OpenHarmonyApp (pass one via with_openharmony_app or initialize the ability session)"; 设备：`run_return` 返回 0 且不调用 handler |
| T23 | EventLoop::new 返回类型保持兼容 | 编译门控 | `cargo check -p tao --target aarch64-unknown-linux-ohos` + `tao/src/lib.rs` doc 示例 | 编译通过；`let event_loop: EventLoop<()> = EventLoop::new();` 成立 |
| T24 | run 不泄漏事件循环内存 | 静态检查 + 设备 UT | `rg "Box::leak" tao/src/platform_impl/ohos/event_loop.rs`；`event_loop::tests::ut_run_does_not_leak` | grep 无匹配；设备测试 `run` 返回后 handler 仍可被生命周期回调调用且不 panic |
| T25 | NewWant 解析失败不派发空 Opened | 宿主 UT + 设备 UT | `ohos_pure::tests::newwant_parse_failure_yields_none`；`event_loop::tests::ut_newwant_bad_uri_no_opened` | `newwant_uris("::bad")==None`；设备：handler 未收到 Opened |
| T26 | NewWant 空 URI 仍派发 Opened | 宿主 UT | `ohos_pure::tests::newwant_empty_uri_emits_empty_opened` | `newwant_uris("")==Some(vec![])`；`newwant_uris("https://a.example/")` 为 Some 且长度 1 |
| T27 | Pause 派发 Suspended 事件 | 设备 UT | `event_loop::tests::ut_pause_dispatches_suspended`（OHOS target） | handler 收到 `Event::Suspended`（宿主不可达，列明） |
| T28 | SaveState 记录调试日志且不 panic | 设备 UT | `event_loop::tests::ut_savestate_logs_only`（OHOS target） | 不派发事件、不 panic（宿主不可达，列明） |
| T29 | 未命名显示器使用 Display {id} 命名 | 宿主 UT | `ohos_pure::tests::unnamed_display_uses_id_name` | (3,None)→"Display 3"；(3,Some(""))→"Display 3"；(3,Some("Built-in"))→"Built-in" |
| T30 | 缩放与尺寸回退有确定值 | 宿主 UT | `ohos_pure::tests::monitor_scale_and_size_fallbacks` | sanitize_scale(0.0)==1.0、(-1.0)==1.0、(f64::NAN)==1.0、(2.5)==2.5；sanitize_size(0,0)==(1,1)、(800,0)==(800,1)、(0,600)==(1,600) |
| A1 | API<14 时 set_window_topmost 返回不支持错误 | 宿主 UT | `client::tests::topmost_below_api14_is_unsupported`（plugin-window） | `ensure_topmost_supported(13)` 为 Err，消息含 "API 14"；`(0)` 同为 Err |
| A2 | API>=14 时 set_window_topmost 正常派发 | 宿主 UT | `client::tests::topmost_api14_is_supported` | `ensure_topmost_supported(14)==Ok(())`、`(20)==Ok(())` |
| A3 | window 插件传递合法 attention 类型 | 宿主 UT | `client::tests::attention_kind_accepts_information_and_critical` | Some("information")→Ok("information")；Some("critical")→Ok("critical")；None→Ok("cancel") |
| A4 | 非法 attention 类型返回参数错误 | 宿主 UT | `client::tests::attention_kind_rejects_unknown` | Some("bogus") 为 Err，消息含 "attention"；Some("") 同为 Err |
| A5 | API<21 时 is_enabled 返回不支持错误 | 宿主 UT | `tests::autostart_below_api21_is_unsupported`（plugin-autostart） | `ensure_autostart_supported(20)` 为 Err，消息含 "API 21"；`(0)` 同为 Err |
| A6 | API>=21 时 is_enabled 返回实际状态 | 宿主 UT | `tests::autostart_api21_is_supported` | `ensure_autostart_supported(21)==Ok(())`、`(22)==Ok(())` |
| A7 | 读取剪贴板返回 HTML 内容 | 宿主 UT | `tests::clipboard_read_includes_html_entry`（plugin-clipboard） | 条目 text/plain "a" + text/html "<b>x</b>" → text==Some("a")、html==Some("<b>x</b>")；无 HTML 条目时 html==None |
| A8 | 非法 UTF-8 HTML 返回 InvalidText 错误 | 宿主 UT | `tests::clipboard_invalid_utf8_html_is_invalid_text` | text/html bytes [0xff] → Err(InvalidText{mime:"text/html"}) |
| A9 | 非法图片字节返回解码错误 | 宿主 UT | `tests::clipboard_invalid_image_is_decode_error` | 注入 decode 闭包返回 None 且输入 b"not-an-image" → Err(InvalidImage)；尺寸 (0,10)/(MAX+1,1) → Err(UnsupportedDimensions)；预算 0 → Err(BudgetExceeded) 且预算不变；decode 闭包 Err → Err(DecodeFailed) 且预算恢复 |
| A10 | 退订失败恢复先前订阅处理器 | 宿主 UT | `tests::failed_unsubscribe_restores_previous_handler`（plugin-accessibility） | 注入 call 返回 Err → slot 仍为 Some(原 handler)；注入 !accepted → 同样恢复；成功 → None |
| A11 | 锁中毒时 resource_manager_result 返回错误且 resource_manager 返回 None | 宿主 UT | `tests::resource_manager_poison_is_error`（plugin-resource） | 毒化写锁后 `resource_manager_result()` 为 Err、`resource_manager()` 为 None |
| A12 | 窗口几何 Option 查询与旧回退接口并存 | 宿主 UT | `app::geometry::tests::try_window_rect_returns_none_for_unknown_window` | 未知 id：`try_window_rect_for`==None、`try_content_rect_for`==None、`window_rect_for`==Rect{left:0,top:0,width:0,height:0}、`content_rect_for`==同默认；已知 id：`try_window_rect_for`==`window_rect_for` 且 `try_content_rect_for`==`content_rect_for` |
| A13 | 布局缩放失败记录告警并回退 1.0 | 宿主 UT | `display_layout::tests::layout_scale_failure_warns_and_falls_back_to_one` | 注入 Err → 返回 1.0（FALLBACK_VIRTUAL_PIXEL_RATIO） |
| A14 | 未命名显示器回退使用 Display {id} | 宿主 UT | `display_layout::tests::display_fallback_name_uses_display_id` | `fallback_display_name(7)=="Display 7"`；scale 失败回退 1.0 |
| A15 | set_inner_rect_size 保留 drawable 偏移并更新尺寸 | 宿主 UT | `app::geometry::tests::inner_rect_size_update_preserves_drawable_offset` | outer Rect{left:100,top:200,width:400,height:300}、drawable Rect{left:10,top:20,width:300,height:250}；set_inner_rect_size(id,320,260) → drawable=={left:10,top:20,width:320,height:260}、inner_rect_for=={left:110,top:220,width:320,height:260}、outer 不变；无 drawable 快照时 drawable=={left:0,top:0,width:320,height:260} |
| A16 | 软键盘显示失败记录错误并可查询最近错误 | 宿主 UT | `app::surfaces::tests::keyboard_failure_records_last_error` | 注入 show 闭包 Err("no ime") → Err 且 `last_keyboard_error()`==Some("no ime")；成功 → 清空为 None |
| A17 | WindowResize 事件携带来源标识 | 宿主 UT | `app::geometry::tests::window_resize_event_carries_source`（或 `lifecycle` 纯 helper） | 构造 `Event::WindowResize { window_id: 7, size, source: ResizeSource::Window }` 与 `ResizeSource::Surface` 两者 source 字段可区分且相等比较成立 |
| A18 | 主窗口装饰或 WebView 区域变化触发合成 rect 刷新 | 静态检查 + 真机 | `rg "notifyWindowRectLayout" WindowManager.ets WebviewBuilder.ets`；manual-tests 第十八章 | `WindowManager.ets` 定义 `notifyWindowRectLayout` 且 `setDecorationsForWindow` 调用；`WebviewBuilder.ets` 的 `handleWebviewAreaChange` 调用 `notifyWindowRectLayout(data.windowId ?? 0)`；真机项标注待真机验证 |
| S1 | §8 条目结论记录且不修改代码 | 文档检查 | `rg "§8" notes/manual-tests-ohos.md` + design Context 表 | 第十八章含 8 个 §8 条目标题；`git status` 无 §8 相关代码改动 |
| S2 | pin 与 rwh 文档更新 | 文档检查 | `rg "round3\|pin" patches/upstream/tao-wry-ability.md`；`rg "编译期\|compile_error" patches/upstream/rwh-04-05.md` | 两文件含对应段落与验证命令 |
| S3 | 手动测试章节新增并标注待真机验证 | 文档检查 | `rg "^## 十八、" notes/manual-tests-ohos.md`；统计「待真机验证」 | 标题匹配且「待真机验证」出现 ≥10 次 |
| S4 | companion 同步与 commit 记录 | 文档检查 | `rg "dioxus-ohos-deps" notes/ohos-setup.md` | 新增段落含 40 位 commit hash 与改动文件清单 |
| S5 | 覆盖率报告达标并列出不可达分支 | 覆盖率门控 | `cargo llvm-cov` 增量报告 | 宿主可插桩增量行 ≥80%；报告列明 wry/tao `ohos` 模块与设备 UT 为平台不可达 |

### 新增测试基础设施

- `deps-tauri3/wry/src/ohos_pure.rs`（`#[cfg(any(target_env = "ohos", test))]`，`wry/src/lib.rs` 声明）与 `deps-tauri3/tao/src/ohos_pure.rs`（同 cfg，`tao/src/lib.rs` 声明）：纯 helper + `#[cfg(test)] mod tests`，宿主 `cargo test -p wry --lib` / `cargo test -p tao --lib` 运行。
- ability 侧纯 helper 与测试复用既有 `#[cfg(test)] mod tests`；新增 `plugin-window/src/client.rs`、`plugin-autostart/src/lib.rs`、`plugin-webview/src/client.rs`、`ability/src/app/surfaces.rs`、`ability/src/render/xcomponent.rs` 的 `mod tests`。
- 设备专属测试统一放各 `ohos` 模块的 `#[cfg(all(test, target_env = "ohos"))] mod tests`，命名 `ut_*`，在覆盖率报告中列为平台不可达。
- 覆盖率与门控命令（实现/验证阶段在确认无并发 cargo 进程后串行运行）：各 crate `cargo test --lib`、`cargo clippy --all-targets -- -D warnings`、OHOS target `cargo check`/`clippy`、`scripts/host-check.ps1`、`cargo llvm-cov` 增量报告。

## Task Signals

tags: [ohos, async, c-ffi]

routed_skills: [rust-ohos, rust-async, rust-ffi]
