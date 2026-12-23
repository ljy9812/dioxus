# ohos-launch-bootstrap Specification

## Purpose
Define how an OpenHarmony Dioxus application bootstraps the runtime when launched with default or explicit configuration, including Ability discovery, bridge plugin registration, tokio feature isolation, external URL handling, platform cfg gating, and the callback-based launch model.

## Requirements

### Requirement: 默认启动无需显式 EventLoop 与Ability
OHOS 应用使用 `dioxus::launch` 或 `LaunchBuilder::new().launch` 且未显式配置 `event_loop` 时，启动链 SHALL 自动取得当前 Ability 的 `OpenHarmonyApp`，创建事件循环并完成运行时初始化，不得 panic 或提前返回跳过初始化。

#### Scenario: 默认 Launch 自动取得 Ability
- **WHEN** OHOS 应用调用 `dioxus::launch(App)` 或 `LaunchBuilder::new().launch(App)` 且 `Config.event_loop` 为 `None`
- **THEN** 启动链通过当前 Ability 句柄创建事件循环，并继续执行插件注册、`menubar/trayicon/notification::init` 与资源 provider 安装

#### Scenario: 显式事件循环优先
- **WHEN** 应用通过 `with_openharmony_app(app)` 与 `Config::with_event_loop` 显式传入事件循环
- **THEN** 运行时使用该事件循环及其 Ability 句柄，且不因缺少显式配置而回退失败

### Requirement: 运行时插件探测与注册
OHOS 运行时 SHALL 对 13 个自有桥插件逐一探测并注册：仅探测结果为未注册（`Ok(None)`）时注册；已注册时跳过；探测失败时记录错误且不注册。菜单桥插件 MUST 在状态栏桥插件之前注册。

#### Scenario: 未注册插件被注册
- **WHEN** 某桥插件的探测返回 `Ok(None)`
- **THEN** 运行时调用该插件的注册接口，注册失败仅记录错误而不终止启动

#### Scenario: 已注册插件跳过且探测失败不注册
- **WHEN** 探测返回 `Ok(Some(plugin))` 或 `Err(message)`
- **THEN** 前者跳过注册，后者记录错误且不调用注册接口

### Requirement: OHOS 不启用 tokio runtime 路径
在 OHOS 目标上，`dioxus/desktop` feature SHALL NOT 启用 `dioxus-desktop` 的 `tokio_runtime` feature；所有 `tokio::runtime::Handle::current()`、`tokio::spawn`、`tokio::task::spawn_blocking` 路径 MUST 在 OHOS 编译时被 cfg 排除。

#### Scenario: OHOS Desktop Feature 无 tokio runtime
- **WHEN** 为 OHOS 目标启用 `dioxus/desktop` 并解析依赖 feature
- **THEN** 依赖图中不包含 `dioxus-desktop/tokio_runtime`，且 `webview.rs` 与文件上传代码的 tokio 路径不参与 OHOS 编译

#### Scenario: 非 OHOS 桌面保留 tokio runtime
- **WHEN** 为非 OHOS 桌面目标启用 `dioxus/desktop`
- **THEN** `dioxus-desktop/tokio_runtime` 仍启用，原有桌面异步协议行为保持不变

### Requirement: 外部 URL 统一打开入口
桌面应用的外部 URL 打开（应用事件与 WebView 导航）SHALL 统一经 `url::open_url` 逻辑校验并分派；OHOS MUST NOT 直接调用 `webbrowser::open`，非法 URL MUST 在分派前返回错误。

#### Scenario: 合法 URL 按平台分派
- **WHEN** 应用事件或 WebView 外部导航请求打开合法 `https://`、`mailto:` 或自定义 scheme URL
- **THEN** OHOS 经 URL 桥插件打开，非 OHOS 经系统 `webbrowser` 打开

#### Scenario: 非法 URL 被拒绝
- **WHEN** 请求打开缺少 scheme、scheme 非法、空 remainder 或含空白的 URL
- **THEN** 统一入口返回错误且不触发任何平台打开调用

### Requirement: DMA Buffer 规避仅 Linux 桌面生效
`disable_dma_buf` 的环境变量修改 SHALL 仅在 `cfg(all(target_os = "linux", not(target_env = "ohos")))` 下编译和调用；OHOS MUST NOT 编译或执行该路径。

#### Scenario: OHOS 不包含 DMA Buffer 规避代码
- **WHEN** 以 OHOS 目标编译桌面 crate
- **THEN** `disable_dma_buf` 方法及其调用不存在于编译产物中

#### Scenario: Linux 桌面保留规避逻辑
- **WHEN** 以非 OHOS 的 Linux 桌面目标编译并启用 `disable_dma_buf_on_wayland`
- **THEN** 在 Wayland 会话下设置 `WEBKIT_DISABLE_DMABUF_RENDERER=1` 与 `GDK_BACKEND=x11` 的行为保持不变

### Requirement: OHOS 启动入口采用回调返回模型
OHOS 的启动入口 SHALL 在向 tao 事件循环注册回调后返回到 Ability 初始化函数，不得永久阻塞或 panic；其返回类型 MAY 与阻塞式桌面入口不同，但该差异 MUST 在文档与设计记录中显式说明。

#### Scenario: 启动后返回 Ability 初始化
- **WHEN** `#[ability]` 用户函数调用 `LaunchBuilder::new().launch(App)` 且未显式配置事件循环
- **THEN** 启动完成初始化并返回，Ability 初始化可以继续返回生命周期句柄

#### Scenario: 不伪造永不返回语义
- **WHEN** 审查 OHOS 启动入口返回类型
- **THEN** 实现不通过永久阻塞、panic 或 exit 伪装阻塞式返回类型，并在设计/手册中记录与桌面 `!` 的差异

### Requirement: OHOS 启动入口拥有 App 不泄漏

OHOS `launch_virtual_dom_blocking` SHALL 将 `App` 值 move 进事件循环闭包持有，MUST NOT 使用
`Box::leak` 泄漏 `App`；事件循环结束时 `App` 随闭包释放；非 OHOS 启动路径保持返回 `!` 与既有
事件处理行为。

#### Scenario: OHOS 启动不泄漏 App

- **WHEN** 检查 `packages/desktop/src/launch_ohos.rs`
- **THEN** 不存在 `Box::leak`；`App::new` 产出的 `app` 以可变绑定 move 进 `EventLoop::run` 闭包并调用其 `tick` 等方法

#### Scenario: 非 OHOS 启动路径不变

- **WHEN** 在 host 目标编译 `launch.rs` 并运行既有启动相关测试
- **THEN** `launch_virtual_dom_blocking` 仍返回 `!`，`Shutdown` 分支保留，测试通过

### Requirement: 桥插件注册失败向上传播
OHOS 运行时初始化 SHALL 在任一桥插件注册或探测失败时返回包含插件名与原因的错误，并在创建 `App` 与根窗口之前终止启动，不再记录日志后继续。

#### Scenario: 插件注册失败带插件名
- **WHEN** 注册标签为 `menu` 的桥插件失败并返回错误 `"boom"`
- **THEN** 错误消息为 `"failed to register the OHOS menu bridge plugin: boom"`
- **AND** 探测失败消息为 `"failed to probe the OHOS ffi bridge plugin: detail"`

#### Scenario: 初始化失败阻止根窗口创建
- **WHEN** `setup_ohos_runtime` 返回 `Err(err)`
- **THEN** `launch_virtual_dom_blocking` 记录 `"failed to initialize the OHOS runtime: {err}"` 并直接返回
- **AND** 不创建根窗口、不触发 panic

### Requirement: 菜单/托盘/通知客户端初始化失败可观测
OHOS 菜单、托盘、通知模块的 `init` SHALL 返回 `Result<(), String>`，失败消息分别以 `"failed to create the OHOS menu client: "`、`"failed to create the OHOS status bar client: "`、`"failed to subscribe to OHOS status bar events: "`、`"failed to spawn the OHOS status bar event thread: "`、`"failed to create the OHOS notification client: "` 为前缀；启动流程 SHALL 传播这些错误。

#### Scenario: 客户端创建失败前缀
- **WHEN** 菜单/托盘/通知客户端初始化返回错误 `"e"`
- **THEN** 错误文本以上述对应前缀开头并以 `e` 结尾

### Requirement: `.env` 解析反转义与可观测
调试 `.env` 加载 SHALL 解析 `KEY=VALUE` 行、跳过空行与 `#` 注释、反转义 p1 写入的 `\\`、`\n`、`\r`，并对缺失 `=`、非法 key、非法转义返回错误；读取或解析失败 SHALL 以 warn 日志记录文件路径与原因（不记录值）并跳过应用，文件不存在 SHALL 静默；会话缓存目录不可用 SHALL 记录 debug 日志并跳过。

#### Scenario: 反转义与跳过
- **WHEN** 解析内容 `"# c\nA=a\\\\b\\nc\\rd\n\nB=2"`
- **THEN** 得到 `[("A", "a\\b\nc\rd"), ("B", "2")]`
- **AND** 不包含注释与空行条目

#### Scenario: 非法行与转义
- **WHEN** 解析 `"NO_EQUALS"`、`"1BAD=x"` 或 `"A=\\q"`
- **THEN** 分别返回包含 `"missing '='"`、`"invalid .env key"`、`"invalid escape sequence"` 的错误
- **AND** 调用方记录 warn 并跳过应用

#### Scenario: 读取与解析失败带路径且不记录值
- **WHEN** 对不可读或非法 UTF-8 的临时文件调用 `read_env_file`，或调用 `parse_env_file_error(Path::new("/tmp/.env"), "bad")`
- **THEN** `read_env_file` 返回包含 `"failed to read the debug .env file '"` 与完整路径的 `Err`
- **AND** `parse_env_file_error` 返回 `"failed to parse the debug .env file '/tmp/.env': bad"`
- **AND** `load_debug_env_file` 源码使用上述 helper 且日志不包含 `.env` 值

#### Scenario: 文件缺失与会话目录不可用静默降级
- **WHEN** 对不存在路径调用 `read_env_file`，并检查 `load_debug_env_file` 源码
- **THEN** `read_env_file` 返回 `Ok(None)`；合法临时文件返回 `Ok(Some(content))`
- **AND** `load_debug_env_file` 对 `Ok(None)` 分支不记录 warn，对会话目录 `None` 记录 debug 日志，对 `Err(err)` 记录 `tracing::warn!("{err}")`

### Requirement: 设备侧 want args 解码
OHOS 启动流程 SHALL 读取 `dioxus.args` want 参数并按 p1 契约（重复 `"{len}:{hex}"`）解码为 `Vec<String>`，提供 `want_args()` 访问器；非法编码或非字符串值 SHALL 记录 warn 并忽略。

#### Scenario: 合法编码契约
- **WHEN** 解码 `""`、`"0:"`、`"1:61"`、`"6:2d2d666c616711:68656c6c6f20776f726c64"`、`"3:613a62"`、`"6:e4bda0e5a5bd"`
- **THEN** 分别得到 `[]`、`[""]`、`["a"]`、`["--flag","hello world"]`、`["a:b"]`、`["你好"]`

#### Scenario: 非法编码被拒绝
- **WHEN** 解码 `"abc"`、`"1:"`、`"1:6g"`、`"2:61"`、`"1:ff"`、`"-1:61"`
- **THEN** 均返回 `Err` 且不 panic

#### Scenario: 非字符串 want 参数
- **WHEN** want 参数列表中存在键为 `"dioxus.args"` 但无字符串值
- **THEN** 返回 `Err("dioxus.args want parameter must be a string")`
- **AND** 键不存在时返回 `Ok(None)`

### Requirement: launch 返回类型与非 OHOS 对齐
OHOS `launch`/`launch_virtual_dom`/`launch_virtual_dom_blocking` SHALL 不再声明显式 `-> ()` 返回类型并保留文档说明其立即返回语义；文档 SHALL 说明 NAPI `#[ability]` 初始化同步调用 ability 函数后创建生命周期句柄，因此 `launch` 返回 unit 且 MUST NOT 以永久阻塞、panic 或 exit 伪造 `-> !`；非 OHOS `launch`/`launch_virtual_dom` SHALL 保持 `-> !`。

#### Scenario: 返回类型漂移消除
- **WHEN** 编译 OHOS 与 host 目标
- **THEN** OHOS launch 函数返回类型与 `()` 等价且无显式 `-> ()` 声明，也无 `-> !`
- **AND** 非 OHOS 的 `launch`/`launch_virtual_dom`/`launch_virtual_dom_blocking` 保持 `-> !`

#### Scenario: NAPI 回调返回契约文档
- **WHEN** 检查 `launch_ohos.rs` 与 `packages/dioxus/src/launch.rs` 生产源码
- **THEN** `launch_ohos.rs` 不含 `design D12`，文档说明 NAPI 同步 init 后创建生命周期句柄（`create_lifecycle_handle`）且 `launch` 返回 unit
- **AND** `packages/dioxus/src/launch.rs` 的 `launch` 文档说明 OHOS 回调返回模型

### Requirement: 菜单栏初始化失败可传播
OHOS 与桌面菜单栏初始化 SHALL 返回 `Result<(), String>`：OHOS 窗口 key 解析失败 SHALL 返回 `"failed to initialize the OHOS menu bar: {err}"`，线程 spawn 失败 SHALL 返回 `"failed to spawn the OHOS menu init thread: {err}"`；桌面 Windows `init_for_hwnd` 失败 SHALL 返回 `"failed to initialize the Windows menu bar: {err}"`，Linux GTK 初始化失败 SHALL 返回 `"failed to initialize the GTK menu bar: {err}"` 而非 panic；窗口创建 SHALL 传播菜单栏初始化错误；OHOS 线程内异步设置失败 SHALL 保持 error 日志并在文档中说明非阻塞限制。

#### Scenario: OHOS 菜单栏初始化失败返回 Err
- **WHEN** 以 `"boom"` 调用 `menu_bar_window_error` 与 `menu_bar_spawn_error`，并检查 OHOS `init_menu_bar` 源码
- **THEN** 分别返回 `"failed to initialize the OHOS menu bar: boom"` 与 `"failed to spawn the OHOS menu init thread: boom"`
- **AND** OHOS `init_menu_bar` 返回 `Result<(), String>`，窗口 key 与 spawn 失败返回对应 `Err`

#### Scenario: 桌面菜单栏初始化失败返回 Err 不 panic
- **WHEN** 检查 `desktop_platforms::init_menu_bar` 生产源码
- **THEN** 返回 `Result<(), String>`；Windows 分支对 `init_for_hwnd` 使用 `map_err` 并返回 `"failed to initialize the Windows menu bar: {err}"`，Linux 分支对 `init_for_gtk_window` 使用 `map_err` 并返回 `"failed to initialize the GTK menu bar: {err}"`
- **AND** 不存在 `.unwrap()`；macOS 返回 `Ok(())`

#### Scenario: 窗口创建传播菜单栏错误
- **WHEN** 检查 `webview.rs::try_new` 生产源码
- **THEN** 以 `init_menu_bar(menu, &window)` 调用并以 `map_err`/`?` 传播，错误前缀为 `"failed to initialize the menu bar: "`
- **AND** 不再存在忽略返回值的裸调用

#### Scenario: 异步设置菜单栏失败仍记录日志
- **WHEN** 检查 OHOS `init_menu_bar` 线程闭包与函数文档
- **THEN** 闭包包含 `tracing::error!("failed to set the OHOS menu bar: {err}")`
- **AND** 文档说明非阻塞初始化无法向调用方传播异步失败
