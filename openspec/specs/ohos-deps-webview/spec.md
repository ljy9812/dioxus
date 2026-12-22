# ohos-deps-webview Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r3-p3. Update Purpose after archive.

## Requirements

### Requirement: OHOS WebView 创建属性显式消费
OHOS WebView 创建路径 SHALL 显式消费 `WebViewAttributes` 中平台支持的字段（`focused`、`visible`、`transparent`、`background_color`、`url`、`html`、`initialization_scripts`、拖拽与新建窗口 handler 等）；不支持的字段 SHALL 被显式忽略且文档化，MUST NOT 引起 panic。`focused` SHALL 在创建后通过 focus 操作应用。

#### Scenario: focused 与几何创建字段进入创建流程
- **WHEN** 使用 `focused = true`、`transparent = true`、`background_color = Some("#FF0000")` 构建 WebView
- **THEN** 创建计划携带 `focused = true`、`transparent = true`、`background_color = Some("#FF0000")`

#### Scenario: parent_handle/dom_storage_access/underlay/native_keyboard 进入创建请求
- **WHEN** 调用 `WebViewBuilderExtOhos` 的 `with_parent_handle(7)`、`with_dom_storage_access(true)`、`with_underlay(true)`、`with_native_keyboard(true)` 后构建 WebView
- **THEN** 创建计划携带 `parent_handle = Some(7)`（`Option<u32>`）、`dom_storage_access = Some(true)`、`underlay = Some(true)`、`native_keyboard = Some(true)`（均为 `Option<bool>`）

#### Scenario: 不支持的 WebViewAttributes 字段被显式忽略且不产生 panic
- **WHEN** 检查 OHOS 忽略属性清单并用默认属性构建创建计划
- **THEN** 忽略清单恰为 `["accept_first_mouse", "background_throttling", "context", "general_autofill_enabled", "proxy_config", "back_forward_navigation_gestures"]`（长度 6，逐值相等），清单不含 `focused` 与 `bounds`，且创建计划构建不 panic

### Requirement: 新窗口请求几何映射
`WebviewNewWindowRequest` 契约 SHALL 提供可选几何字段 `width`、`height`、`x`、`y`（`Option<f64>`，缺省为 `None`）；平台提供几何字段时 `NewWindowFeatures` SHALL 填充对应 `Option` 值，字段缺省时 SHALL 为 `None`。

#### Scenario: 新窗口请求几何字段映射到 NewWindowFeatures
- **WHEN** 新窗口请求携带 `width = 800`、`height = 600`、`x = 10`、`y = 20`
- **THEN** `NewWindowFeatures` 四个字段均为对应 `Some` 值；四字段全缺省时四个字段均为 `None`；`WebviewNewWindowRequest` 缺省构造不设置几何字段时为 `None`

### Requirement: 拖拽 enter 路径显式为空
拖拽进入事件 SHALL 保留坐标且路径列表 SHALL 为空，MUST NOT 伪造文件路径（平台仅在 drop 时提供数据）。

#### Scenario: 拖拽 enter 事件路径为空且不伪造路径
- **WHEN** 构造坐标为 `(12.0, 34.0)` 或 `(0.0, 0.0)` 的拖拽 enter 事件
- **THEN** 坐标保留原值，路径列表为空且不含任何伪造路径

### Requirement: 初始化脚本合并
多个初始化脚本 SHALL 按原始顺序合并为单个脚本项并以换行分隔；单个脚本 SHALL 保持原文；空列表 SHALL 不产生脚本项。

#### Scenario: 多个初始化脚本按序合并并以换行分隔
- **WHEN** 初始化脚本为 `["a()", "b()"]`、`["x()"]`、`[]`
- **THEN** 合并结果分别为 `Some("a();\nb()")`、`Some("x()")`、`None`

### Requirement: 打印临时文件名唯一
同一进程内连续发起的打印任务 SHALL 生成互不相同的临时 PDF 文件名，文件名 SHALL 包含进程标识与单调序号并以 `.pdf` 结尾。

#### Scenario: 同一毫秒内连续打印生成唯一文件名
- **WHEN** 以 `pid = 1234` 生成序号 1 与 2 的打印临时文件名
- **THEN** 两个文件名不相等，均以 `wry_print_1234_` 开头并以 `.pdf` 结尾

### Requirement: 开发者工具关闭状态一致
关闭开发者工具 SHALL 仅在平台调用成功后清除打开状态；失败时 SHALL 保留原状态；handle 未就绪时关闭操作 SHALL 排队并在就绪后应用。

#### Scenario: 关闭开发者工具成功后清除打开状态
- **WHEN** `set_web_debugging_access(false)` 成功且当前打开状态为 `true`
- **THEN** 打开状态变为 `false`

#### Scenario: 关闭开发者工具失败时保留打开状态
- **WHEN** `set_web_debugging_access(false)` 失败且当前打开状态为 `true`
- **THEN** 打开状态保持 `true`

#### Scenario: handle 未就绪时关闭操作排队并在就绪后应用
- **WHEN** handle 尚未就绪时调用 `close_devtools`，随后创建完成
- **THEN** 关闭操作进入待处理队列，重放后打开状态为 `false`

### Requirement: cookie 配置 URL 上下文
设置 cookie 时配置 URL SHALL 由 cookie 的 domain 与 path 组成：domain 去前导 `.` 后作为 host，空或仅空白时回退当前页面 URL；path 缺省或为空串时使用 `/`，缺少前导 `/` 时补全。

#### Scenario: cookie 的 domain 与 path 组成配置 URL
- **WHEN** cookie domain 为 `example.com` 或 `.example.com`，path 为 `Some("/app")`、`Some("app")`、`Some("")` 或 `None`
- **THEN** 配置 URL 分别为 `https://example.com/app`（去前导 `.`）、`https://example.com/app`（补前导 `/`）、`https://example.com/`、`https://example.com/`

#### Scenario: cookie 缺少 domain 时使用当前页面 URL
- **WHEN** cookie domain 为空字符串、仅空白或仅 `.`
- **THEN** 不生成 domain 配置 URL（返回 `None`），调用方使用当前页面 URL

### Requirement: cookie 读取包含 HttpOnly
wry 与 ability 的按 URL 读取 cookie 接口 SHALL 请求包含 HttpOnly cookie 的结果。

#### Scenario: wry 与 ability 读取 cookie 时包含 HttpOnly 项
- **WHEN** 调用 `cookies_for_url` 或 `WebviewHandle::cookies_with_url`
- **THEN** 底层 cookie 读取以 `include_http_only = true` 且透传 `incognito` 调用

### Requirement: 响应头非 UTF-8 值有损保留
响应头值转换 SHALL 对非 UTF-8 字节采用有损 UTF-8 转换并记录告警，MUST NOT 丢弃整个值；多值仍以逗号合并。

#### Scenario: 响应头非 UTF-8 值有损保留并告警
- **WHEN** 响应头值字节为 `[0x66, 0xff, 0x6f]`
- **THEN** 转换结果为 `"f\u{FFFD}o"`（非空且含替换字符）

### Requirement: HTTPS 拦截保留请求体与长度头
HTTPS 拦截转发给回调的请求 SHALL 携带请求体；存在请求体时转发请求 SHALL 保留 `content-length`（缺失时补写为请求体长度）并移除 `transfer-encoding`；无请求体时 SHALL 不携带 `content-length` 与 `transfer-encoding`。

#### Scenario: 拦截请求转发请求体并保留 content-length
- **WHEN** 拦截请求头含 `content-length = "3"` 与 `transfer-encoding = "chunked"`，请求体为 `b"abc"`
- **THEN** 转发请求体为 `Some(b"abc")`，头保留 `content-length = "3"` 且不含 `transfer-encoding`；缺失 `content-length` 时补写为 `"3"`

#### Scenario: 拦截请求无请求体时不携带长度头
- **WHEN** 拦截请求头含 `content-length` 与 `transfer-encoding`，请求体为 `None`
- **THEN** 转发请求体为 `None`，且两个头均被移除

#### Scenario: https 拦截请求契约携带 body 字段
- **WHEN** 构造 `WebviewHttpsInterceptRequest` 并设置 `body = Some(vec![1, 2, 3])`
- **THEN** 结构体保留 `body == Some(vec![1, 2, 3])`，默认构造的 `body` 为 `None`

### Requirement: JS 求值失败返回可读错误载荷
脚本求值失败时回调载荷 SHALL 为 JSON 错误对象 `{"error":"<消息>"}`（正确转义），MUST NOT 使用字面量 `"null"`；求值成功时 SHALL 保持原有载荷语义（结果文本，`None` 为空串）。

#### Scenario: JS 求值失败回调返回 JSON 错误对象
- **WHEN** 求值结果为 `Err("bridge gone")` 或 `Err("a\"b\n")`
- **THEN** 载荷分别为 `{"error":"bridge gone"}` 与 `{"error":"a\"b\n"}`（引号与换行被转义）

#### Scenario: JS 求值成功回调保持原有载荷语义
- **WHEN** 求值结果为 `Ok(Some("42"))` 与 `Ok(None)`
- **THEN** 载荷分别为 `"42"` 与 `""`

### Requirement: bridge runtime 初始化错误可传播
bridge runtime 构建或驱动线程启动失败时 SHALL 返回可读初始化错误并记录失败阶段，MUST NOT panic；共享 executor 初始化失败后重复获取 SHALL 返回同一错误且不重复初始化。

#### Scenario: bridge runtime 构建或线程启动失败返回初始化错误
- **WHEN** 运行时构建阶段失败并携带 `"os error 11"`、阶段名 `"create runtime"`
- **THEN** 错误文本为 `"wry bridge runtime initialization failed (create runtime): os error 11"`，创建流程以错误返回

#### Scenario: 共享 executor 失败不 panic 且可重复报告错误
- **WHEN** 共享 executor 首次初始化返回 `Err("boom")`，随后再次获取
- **THEN** 两次均返回 `Err("boom")`，初始化闭包只执行一次

### Requirement: dispose_child 派发失败可观测
`dispose_child` 清理派发失败时 SHALL 记录包含 `dispose_child` 的告警，MUST NOT 静默忽略。

#### Scenario: dispose_child 派发失败记录告警
- **WHEN** 对已释放或桥不可用的子 WebView 调用 `dispose_child`
- **THEN** 不 panic，且日志记录包含 `dispose_child` 的告警

### Requirement: scheme handler 注册覆盖与回滚
重复注册同一 WebView 的同一 scheme SHALL 覆盖先前声明与回调；安装失败时 SHALL 恢复先前声明；清理 scheme handler 的结果 SHALL 可被调用方感知。

#### Scenario: 重复注册同一 scheme 覆盖旧声明与回调
- **WHEN** 同一 webview/scheme 先注册声明 `"A"` 再注册 `"B"`
- **THEN** 注册返回先前声明 `Some("A")`，当前生效声明为 `"B"`

#### Scenario: scheme 安装失败恢复先前声明
- **WHEN** 首次注册（无先前声明）安装失败，或覆盖注册（先前声明 `"A"`）安装失败
- **THEN** 前者移除该 scheme 声明，后者恢复声明 `"A"`

#### Scenario: clear_scheme_handlers 结果可被调用方感知
- **WHEN** 底层 `clear_scheme_handlers` 返回 `Err("denied")`
- **THEN** 清理函数返回包含 `"denied"` 的错误；底层成功时返回 `Ok(())`

### Requirement: https localhost 子域 URL 解析
`https_protocol_for_url` SHALL 正确解析带用户信息、端口与 IPv6 的 authority：仅 `<单标签>.localhost`（大小写敏感）且端口合法时返回子域标签；IPv6 字面量、非法端口、嵌套 localhost 标签、大写后缀 SHALL 返回 `None`。

#### Scenario: IPv6 与用户信息 URL 正确判定 localhost 子域
- **WHEN** URL 为 `https://user@asset.localhost:8443/x`、`https://[::1]/`、`https://asset.localhost/`
- **THEN** 结果分别为 `Some("asset")`、`None`、`Some("asset")`

#### Scenario: 非法端口与嵌套 localhost 不匹配
- **WHEN** URL 为 `https://asset.localhost:abc/`、`https://a.localhost.localhost/`、`https://.localhost/`、`https://asset.LOCALHOST/`
- **THEN** 结果均为 `None`

### Requirement: 响应头与响应体非法 UTF-8 头处理
HTTPS 拦截响应中非法 UTF-8 的头值 SHALL 被跳过并记录告警；非法 `content-type` SHALL 回退为 `application/octet-stream`。

#### Scenario: 响应中非法 UTF-8 头被跳过并告警
- **WHEN** 响应头为 `[("X-Ok", b"1"), ("X-Bad", [0xff])]` 且 `content-type` 值非法
- **THEN** 仅保留 `x-ok: 1`，非法头被跳过，`content-type` 回退为 `application/octet-stream`

### Requirement: js_proxy 安装失败回滚
JS proxy 声明在已附着 WebView 上安装失败时 SHALL 从声明列表移除该次登记并返回错误。

#### Scenario: js_proxy 安装失败移除已登记声明
- **WHEN** 构建 JS proxy 且安装步骤返回错误
- **THEN** 返回 `Err`，该 WebView 的 proxy 声明列表恢复为空

### Requirement: WebView 创建失败回滚登记
WebView 创建调用失败时 SHALL 回滚本次为该 ID 登记的 HTTPS 拦截、回调、JS proxy 与 scheme 声明；创建成功时 SHALL 保留登记。

#### Scenario: webview 创建失败回滚 https 拦截与回调登记
- **WHEN** 创建请求携带 HTTPS 拦截协议且底层创建调用返回错误
- **THEN** 返回原始错误，该 ID 的 HTTPS 拦截与回调登记被清除；创建成功时登记保留

### Requirement: set_web_debugging_access 专用契约
`set_web_debugging_access` SHALL 使用专用请求契约 `WebviewDebuggingAccessRequest`，其类型名为 `ohos.webview.DebuggingAccessRequest` 且字段为 `id` 与 `enabled`；ArkTS 处理端 SHALL 读取 `enabled`。

#### Scenario: set_web_debugging_access 使用 enabled 字段契约
- **WHEN** 检查调试访问请求契约与 ArkTS 处理器
- **THEN** 类型名为 `ohos.webview.DebuggingAccessRequest`，序列化字段为 `enabled`，ArkTS 处理器读取 `req.enabled`

### Requirement: delete_cookie 与 focus_parent 显式不支持错误
OHOS 上 wry `WebView::delete_cookie` 与 `WebView::focus_parent` SHALL 返回 `Err(Error::OpenHarmonyWebviewError(_))` 且错误消息为固定文案，MUST NOT 返回 `Ok(())`；`focus_parent` 失败时 MUST NOT 将焦点移到 webview；`wry/src/lib.rs` 两方法文档 SHALL 同步为返回该错误。

#### Scenario: delete_cookie 返回显式错误
- **WHEN** 在 OHOS 上调用 `WebView::delete_cookie`
- **THEN** 返回 `Err(Error::OpenHarmonyWebviewError(msg))`，`msg` 等于 `delete_cookie is not supported on OHOS: the platform exposes no single-cookie deletion API`

#### Scenario: focus_parent 返回显式错误
- **WHEN** 在 OHOS 上调用 `WebView::focus_parent`
- **THEN** 返回 `Err(Error::OpenHarmonyWebviewError(msg))`，`msg` 等于 `focus_parent is not supported on OHOS: the bridge exposes no blur or parent-focus operation`，且不派发 Focus 操作

#### Scenario: 文档同步
- **WHEN** 审阅 `wry/src/lib.rs` 的 `delete_cookie` 与 `focus_parent` 文档
- **THEN** 两处均写明 OpenHarmony 返回 `OpenHarmonyWebviewError`，不再写「no-op 返回 `Ok(())`」
