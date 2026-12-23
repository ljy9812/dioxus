# Spec Delta: ohos-launch-bootstrap

## MODIFIED Requirements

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

## ADDED Requirements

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
