# ohos-launch-bootstrap

## ADDED Requirements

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
调试 `.env` 加载 SHALL 解析 `KEY=VALUE` 行、跳过空行与 `#` 注释、反转义 p1 写入的 `\\`、`\n`、`\r`，并对缺失 `=`、非法 key、非法转义返回错误；读取或解析失败 SHALL 以 warn 日志记录并跳过应用，文件不存在 SHALL 静默。

#### Scenario: 反转义与跳过
- **WHEN** 解析内容 `"# c\nA=a\\\\b\\nc\\rd\n\nB=2"`
- **THEN** 得到 `[("A", "a\\b\nc\rd"), ("B", "2")]`
- **AND** 不包含注释与空行条目

#### Scenario: 非法行与转义
- **WHEN** 解析 `"NO_EQUALS"`、`"1BAD=x"` 或 `"A=\\q"`
- **THEN** 分别返回包含 `"missing '='"`、`"invalid .env key"`、`"invalid escape sequence"` 的错误
- **AND** 调用方记录 warn 并跳过应用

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
OHOS `launch`/`launch_virtual_dom`/`launch_virtual_dom_blocking` SHALL 不再声明显式 `-> ()` 返回类型并保留文档说明其立即返回语义。

#### Scenario: 返回类型漂移消除
- **WHEN** 编译 OHOS 与 host 目标
- **THEN** OHOS launch 函数返回类型与 `()` 等价且无显式 `-> ()` 声明
- **AND** 非 OHOS 的 `launch`/`launch_virtual_dom` 保持 `-> !`
