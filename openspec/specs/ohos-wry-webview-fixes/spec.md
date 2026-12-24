# ohos-wry-webview-fixes Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p3. Update Purpose after archive.

## Requirements

### Requirement: HTTPS 拦截未处理响应统一为 404
`plugin-webview` 的 HTTPS 拦截处理中，命中已注册 `<protocol>.localhost` 主机的请求在 handler 未处理（返回 `Err` 或未接管）时 SHALL 统一 `respond(not_found_response())` 并结束请求，无论请求是否带 body；MUST NOT 在无 body 分支返回 `false` passthrough 到网络。异步自定义协议路径未处理同样返回 404。

#### Scenario: 有 body 未处理返回 404
- **WHEN** 对带请求体的 HTTPS 拦截请求，handler 返回未处理
- **THEN** responder 收到 404 响应且请求被标记已处理

#### Scenario: 无 body 未处理返回 404
- **WHEN** 对无请求体的 HTTPS 拦截请求，handler 返回未处理
- **THEN** responder 收到 404 响应（不再是 passthrough `return false`）

#### Scenario: 无 passthrough 残留
- **WHEN** 检查 `protocol.rs` HTTPS 拦截分支源码
- **THEN** 不存在未处理路径的 `return false`，均调用 `not_found_response()`

### Requirement: https_protocol_for_url 对 IPv6 安全拒绝
`https_protocol_for_url` SHALL 保持现有语义：对 IPv6 字面量 host（含带端口、带 userinfo、未闭合括号）返回 `None` 且 MUST NOT panic；对 `<label>.localhost` 合法 URL SHALL 返回协议标签；端口非数字/越界、空 host、含非法字符时返回 `None`。p3 补充未闭合括号测试与"IPv6 字面量无法编码为 `<label>.localhost`"拒绝原因注释，不改变既有合法路径结果。

#### Scenario: IPv6 字面量拒绝
- **WHEN** 调用 `https_protocol_for_url("https://[::1]/")`、`("https://[::1]:8443/")`、`("https://[::1/x")`、`("https://user@[::1]:80/")`
- **THEN** 均返回 `None` 且不 panic（既有 `[::1]`/`[::1]:8443`/userinfo 用例保持通过）

#### Scenario: 合法 localhost 协议提取
- **WHEN** 调用 `https_protocol_for_url("https://tauri.localhost/index.html")`
- **THEN** 返回 `Some("tauri")`（既有 UT 保持通过）

### Requirement: scheme 重复注册语义明确并测试
`WebviewProtocol::register` SHALL 保持：相同 scheme 且相同 options 重复注册为幂等 `Ok`；相同 scheme 不同 options 返回 `Err`（消息含 `already registered with different options`）；引擎已初始化/密封/已 flush 后注册返回 `Err`。`register` 文档注释 SHALL 说明幂等与冲突语义，并有对应 UT。

#### Scenario: 幂等重复注册
- **WHEN** 以相同 scheme 与 options 注册两次
- **THEN** 第二次 `scheme_registration_needed` 返回 `Ok(false)`，注册表仅一项

#### Scenario: 冲突 options 报错
- **WHEN** 以相同 scheme 不同 options 注册
- **THEN** 返回 `Err`，消息含 `already registered with different options`

#### Scenario: 初始化后注册报错
- **WHEN** `mark_engine_initialized` 后注册新 scheme
- **THEN** 返回 `Err`

### Requirement: cookie target URL 规范化
`ohos_pure::cookie_target_url(domain, path)` SHALL 输出 `https://` 源（文档说明原因）；SHALL 去除 domain 首尾空白与全部前导 `.`、转小写；拒绝空 host 或含空白/`;`/`/`/`?`/`#`/`@`/`\` 的 host；支持 `host:port`（端口须为 `1..=65535` 的十进制数字，拒绝 0、非数字、越界）与 `[IPv6]` 字面量；`path` 为 `None`/空时输出 `/`，非 `/` 开头时补 `/`，去除尾部 `/`（根路径除外）。

#### Scenario: 大小写与端口规范化
- **WHEN** 调用 `cookie_target_url("Example.COM", "foo/")` 与 `cookie_target_url("example.com:8443", "/bar")`
- **THEN** 分别返回 `Some("https://example.com/foo")` 与 `Some("https://example.com:8443/bar")`

#### Scenario: 非法 host 拒绝
- **WHEN** 对下列 host 调用 `cookie_target_url(host, "/")`：`""`、`"exa mple.com"`、`"exa;mple.com"`、`"exa/mple.com"`、`"exa?mple.com"`、`"exa#mple.com"`、`"exa@mple.com"`、`"exa\\mple.com"`、`"example.com:0"`、`"example.com:65536"`、`"example.com:99999"`、`"example.com:abc"`
- **THEN** 均返回 `None`

#### Scenario: IPv6 与尾斜杠
- **WHEN** 调用 `cookie_target_url("[::1]", None)` 与 `cookie_target_url("example.com", "a/b/")`
- **THEN** 分别返回 `Some("https://[::1]/")` 与 `Some("https://example.com/a/b")`

### Requirement: custom_protocol_workaround 严格匹配 localhost 且单次替换
`is_work_around_uri(uri, scheme, protocol)` SHALL 仅匹配 host 段严格等于 `<protocol>.localhost` 的 `https://`/`http://` URL（允许后随 `/`、`?`、`#`、`:` 或结束）；`https://tauri.com/`、`https://tauri.localhost.evil.com/`、`https://user@tauri.localhost/` SHALL 返回 `false`。`apply_uri_work_around` 与 `revert_uri_work_around` SHALL 仅替换/剥离一次前缀，MUST NOT 使用全局 `str::replace`。

#### Scenario: 非 localhost 前缀不命中
- **WHEN** 调用 `is_work_around_uri("https://tauri.com/", "https", "tauri")`、`("https://tauri.localhost.evil.com/", "https", "tauri")`、`("https://user@tauri.localhost/", "https", "tauri")`
- **THEN** 均返回 `false`

#### Scenario: 合法 localhost 命中与往返
- **WHEN** 对 `"https://tauri.localhost/a?x=https://tauri.localhost/&y=1"` 依次 `apply_uri_work_around` 与 `revert_uri_work_around`
- **THEN** 命中判定为 `true`，往返后字符串与原值一致，query 中同串未被二次替换

### Requirement: download 与 IPC URI 辅助函数边界
`download_temp_path(path)` SHALL 对空路径返回 `None`，对非 UTF-8 路径使用 `to_string_lossy` 并记录 warn。`ipc_uri_or_fallback(url)` SHALL 对空或非法 URI 返回 `about:blank` 并记录 warn，对合法 URI 返回解析结果。

#### Scenario: download 空路径
- **WHEN** 调用 `download_temp_path(Path::new(""))`
- **THEN** 返回 `None`；对 `Path::new("/data/x")` 返回 `Some("/data/x")`

#### Scenario: IPC URI 回退
- **WHEN** 调用 `ipc_uri_or_fallback("")` 与 `ipc_uri_or_fallback("not a uri")`
- **THEN** 返回 `about:blank` 且记录 warn；`ipc_uri_or_fallback("https://a.localhost/x")` 返回原 URI

### Requirement: print 时序与 zoom 边界校验
`print_gate(page_loaded)` SHALL 在 `page_loaded == false` 时返回 `ProceedWithWarn`（派发并 warn），不再因未加载而硬错误。`ohos_pure::validate_zoom_level(level: f64) -> Result<f64, String>` SHALL 对非有限值或 `<= 0` 返回 `Err`（消息含 `positive finite`），对正值 clamp 到 `[1.0, 4.0]`；`WebView::zoom` SHALL 调用该函数。既有 `clamp_zoom_target` 的透传语义与其 UT（`ut_clamp_zoom_target_passthrough_class_is_not_clamped`）MUST 保持不变。

#### Scenario: print 时序
- **WHEN** 调用 `print_gate(false)` 与 `print_gate(true)`
- **THEN** 分别返回 `ProceedWithWarn` 与 `Proceed`

#### Scenario: zoom 边界
- **WHEN** 调用 `validate_zoom_level(0.0)`、`validate_zoom_level(-1.0)`、`validate_zoom_level(f64::NAN)`、`validate_zoom_level(f64::INFINITY)`、`validate_zoom_level(0.5)`、`validate_zoom_level(5.0)`
- **THEN** 前四个返回 `Err`（含 `positive finite`），后两个分别 clamp 为 `Ok(1.0)` 与 `Ok(4.0)`；`1.0`/`4.0` 边界不变；既有 `clamp_zoom_target` UT 保持通过

### Requirement: window_id 常量、worker send 与 devtools 可观测
`window_id` 缺省值 SHALL 使用常量 `OHOS_MAIN_WINDOW_ID = 0` 并注释与 tao `WindowId(0)` 对齐。cookies worker 响应发送失败 SHALL 记录 warn；devtools close intent 消费 SHALL 记录 debug 日志；`DEVTOOLS_ENABLED` 进程级 latch 语义 SHALL 文档化。

#### Scenario: 常量与日志源断言
- **WHEN** 检查 `wry/src/ohos/mod.rs` 与 `ohos_pure.rs` 生产段
- **THEN** 使用 `OHOS_MAIN_WINDOW_ID`（不再字面量 `unwrap_or(0)`），cookies 发送失败含 `log::warn!`，devtools close 含 debug 日志

### Requirement: 死代码与失实注释清理
`unsupported_attr_names` SHALL 被 `new_inner` 用于 debug 日志（不再 dead code）；被忽略属性 SHALL 文档化。`eval` 注释 SHALL 准确描述 `eval_callback_payload` 行为；wry OHOS 生产代码除既有 `BridgeExecutor` 后台运行时（设计 D14 复用，不新增 tokio）外 MUST NOT 引用 `tokio::`。

#### Scenario: 无 tokio 与注释一致源断言
- **WHEN** 检查 `wry/src/ohos/mod.rs` 与 `wry/src/ohos_pure.rs` 生产段（`ohos/mod.rs` 排除既有 `BridgeExecutor` 段）
- **THEN** 除 `BridgeExecutor` 段外不含 `tokio::`，含 `unsupported_attr_names` 调用，eval 注释含 `eval_callback_payload`

### Requirement: 主 WebView bounds 应用与缓存一致
`new_inner` 对带 `bounds` 的创建请求 SHALL 将初始 bounds 写入 create style（主 WebView 与子 WebView 均适用），且仅在 style 实际写入时把 bounds 播种到缓存；未提供 bounds 时 MUST NOT 播种缓存；`i32::MIN` 哨兵 MUST NOT 入缓存。`bounds()`/`set_bounds()` 文档 SHALL 说明该语义。

#### Scenario: 主窗 bounds 写入与缓存
- **WHEN** 主 WebView 以 `bounds = Some(rect)` 创建
- **THEN** create style 含 bounds 字段，缓存含该 rect

#### Scenario: 无 bounds 不播种
- **WHEN** WebView 以 `bounds = None` 创建
- **THEN** 缓存为空（不出现 requested-but-never-applied rect）

### Requirement: 评估结论：delete_cookie 保持显式 Err
`WebView::delete_cookie` SHALL 继续返回 `Err(unsupported_webview_error(delete_cookie_unsupported_message()))`；文案 MUST 保持不变；`ohos_pure.rs`/`ohos/mod.rs` 注释 SHALL 记录评估结论（ArkWeb 无单条删除 API、过期覆盖未验证且属性匹配不可靠，显式错误优于假成功）与替代方案（`cookies_for_url` 读回、`clear_all_browsing_data`）。

#### Scenario: delete_cookie 显式错误
- **WHEN** 调用 `WebView::delete_cookie` 或 `ohos_pure::delete_cookie_unsupported_message()`
- **THEN** 返回 `Err`，消息与既有 UT 断言一致，文档注释含评估结论关键词

### Requirement: 拖拽返回值不可传播文档化
`wry/src/lib.rs` 的 `with_drag_drop_handler` 文档与 `ohos/mod.rs` 拖拽派发处 SHALL 说明 OHOS 忽略 handler 的 `bool` 返回值（plugin-webview 与 ArkTS 回调无返回值）；`drag_enter_payload` 文档 SHALL 说明 ArkWeb drag-enter 无路径列表（`paths` 为空，`onDragDrop` 才提供路径）。

#### Scenario: 文档化源断言
- **WHEN** 检查 `wry/src/lib.rs` 与 `wry/src/ohos/mod.rs` 生产段
- **THEN** 含 OHOS 忽略返回值的说明与 `paths` 为空的说明
