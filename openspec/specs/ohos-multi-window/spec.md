# ohos-multi-window Specification

## Purpose
让 OpenHarmony 应用通过 `DesktopService::new_window` 创建并配置子窗口：明确首窗必须为
UIAbility 的约束、子窗口配置映射与校验、失败不崩溃的异步解析语义，以及多窗口视觉验证。

## Requirements

### Requirement: 首个窗口与多窗口约束

OHOS 首个窗口 SHALL 为 UIAbility；后续通过 `new_window` 创建的窗口在未显式指定种类时 SHALL
默认为 SubWindow。显式创建 UIAbility 窗口的前置条件（desktop form、非空 label/title、
module_name）SHALL 写入 `Config` 与 `DesktopService::new_window` 的 API 文档。

#### Scenario: 首窗默认 UIAbility
- **WHEN** 应用启动创建第一个窗口且未显式指定窗口种类
- **THEN** 窗口种类为 `UiAbility`，窗口 id 为 0

#### Scenario: 后续默认 SubWindow
- **WHEN** 首窗已创建后通过 `new_window` 创建第二个窗口且未指定种类
- **THEN** 新窗口种类为 `SubWindow`，窗口 id 非 0

#### Scenario: 显式 UIAbility 前置条件文档化
- **WHEN** 阅读 `with_ohos_window_kind`、`with_ohos_window_label` 与 `new_window` 的 API 文档
- **THEN** 文档写明首窗必须 UIAbility、后续默认 SubWindow、显式 UIAbility 需要 desktop form、非空 label/title 与 module_name

### Requirement: 子窗口配置映射

OHOS 创建子窗口时 SHALL 将窗口属性映射为子窗口配置：名称优先取显式 label（去首尾空白），
否则取 title（去首尾空白）；尺寸/位置为逻辑单位时按缩放因子换算为物理整数，物理单位
原样保留；未指定时尺寸默认为 800×600、位置默认为 (100,100)；背景色按透明优先规则映射；
装饰/透明/可缩放/可见/最大化/全屏标志原样透传。

#### Scenario: 逻辑尺寸按 DPI 换算
- **WHEN** 以逻辑尺寸 `320×240`、缩放因子 `2.0` 映射；再以逻辑尺寸 `200×100`、缩放因子 `1.5` 映射
- **THEN** 依次得到物理尺寸 `640×480`、`300×150`

#### Scenario: 物理尺寸透传
- **WHEN** 以物理尺寸 `1280×720`、缩放因子 `2.0` 映射
- **THEN** 得到 `1280×720`

#### Scenario: 默认尺寸与位置
- **WHEN** 窗口属性未设置尺寸与位置时进行映射
- **THEN** 得到尺寸 `(800, 600)`、位置 `(100, 100)`

#### Scenario: 名称取 label 否则 title
- **WHEN** 显式 label 为 `" popup "` 时映射；另一组 label 为 `None` 且 title 为 `"My Window"` 时映射
- **THEN** 名称分别为 `"popup"`、`"My Window"`

#### Scenario: 背景色与透明映射
- **WHEN** 属性为 `transparent = true` 且背景色为某 RGBA 时映射；另一组 `transparent = false` 且背景色为 `(255,128,0,200)` 时映射
- **THEN** 依次得到 `Some(0x00000000)`、`Some(0xC8FF8000)`

#### Scenario: flags 透传
- **WHEN** 设置 decorations/transparent/resizable/visible/maximized/fullscreen 的不同组合后映射
- **THEN** 映射结果逐字段等于输入属性（fullscreen 由是否存在转为布尔值）

### Requirement: 子窗口配置校验

空白窗口名称、非正宽高与非法缩放因子 SHALL 被配置映射拒绝并返回固定错误消息；显式空白
label SHALL 直接拒绝而不回退 title。

#### Scenario: 空白名称拒绝
- **WHEN** 显式 label 为空白字符串（如 `"   "`），或 label 为 `None` 且 title 为空白时映射
- **THEN** 返回错误 `"window name must not be empty"`，不尝试回退其他字段

#### Scenario: 非正尺寸拒绝
- **WHEN** 映射得到的宽或高小于等于 0
- **THEN** 返回错误 `"window width and height must be positive"`

#### Scenario: 非法缩放因子拒绝
- **WHEN** 缩放因子为 NaN、0 或负数时映射
- **THEN** 返回错误 `"scale factor must be positive and finite"`

### Requirement: OHOS 窗口配置 API

`Config` SHALL 在 OHOS 上提供 `with_ohos_window_label` 与 `with_ohos_window_kind` 配置窗口
label 与种类，并提供只读 getter `ohos_window_label` / `ohos_window_kind` 返回当前值；默认两者均为
`None`。

#### Scenario: Config 携带 OHOS label/kind
- **WHEN** 使用 `with_ohos_window_label("runner-minimize")` 与 `with_ohos_window_kind(WindowKind::SubWindow)` 构造配置并创建窗口
- **THEN** `ohos_window_label()` 返回 `Some("runner-minimize")`、`ohos_window_kind()` 返回 `Some(WindowKind::SubWindow)`，且创建后的窗口种类为 `SubWindow`

### Requirement: new_window 失败语义

OHOS 上通过 `new_window` 创建窗口遇到非法配置或窗口/webview 构建失败时 SHALL 返回可恢复
错误，不使应用崩溃；该窗口的 `PendingDesktopContext::try_resolve()` SHALL 在超时前返回
`Err(Canceled)`，应用继续运行并可创建后续窗口。

#### Scenario: 非法配置不崩溃
- **WHEN** 通过 `new_window` 提交空白 label 配置的子窗口并在超时内等待 `try_resolve()`
- **THEN** `try_resolve()` 返回 `Err(Canceled)`，应用不崩溃且仍可继续执行后续窗口操作

### Requirement: 子窗初始可见性

OHOS 子窗口请求 `visible = false` 时 SHALL 在创建及 WebView 初始化完成后保持隐藏，直到
显式 `Show`；不同窗口的初始可见性 SHALL 相互独立，不被主窗口可见性覆盖。

#### Scenario: 子窗 visible=false 保持隐藏
- **WHEN** 以 `visible = false` 创建子窗口，等待 WebView 初始化完成后查询可见性，再执行 `Show`
- **THEN** 初始化完成后 `is_visible()` 为 false；执行 `Show` 后为 true

### Requirement: 多窗口示例与文档

08-apis 多窗口示例 SHALL 在 runner 中可挂载运行。OHOS 分支适配限于 `pub fn app`、窗口句柄
取值，以及为满足 OpenHarmony 子窗名称唯一性（重复 name 报 `The subWindow has been created
and can not be created again`）而给每次新建窗口分配唯一 label 的配置（`with_ohos_window_label`，
如 `multiwindow-N`）；非 OHOS 行为 SHALL 不变。上述 patch 及 runner 挂载/catalog 条目的
`#[cfg(any(target_env = "ohos", feature = "desktop"))]` 门控 SHALL 记录到 example patch 文档；
`DesktopService` 的 `new_window`/`close`/`close_window` SHALL 文档化 OHOS 行为。

#### Scenario: 多次 new_window 各自独立
- **WHEN** 在 Multiwindow example 中点击 New Window 两次并分别操作两个子窗口的计数按钮
- **THEN** 出现两个子窗口，各自计数独立变化，不影响主窗口与其他子窗口

#### Scenario: new_window/close 文档
- **WHEN** 审阅 `DesktopService::new_window`、`close`、`close_window` 的文档注释
- **THEN** 写明 OHOS 首窗/默认 SubWindow 约束、非法配置的 `Err(Canceled)` 语义、主窗关闭退出应用、子窗关闭销毁与状态持久化禁用

### Requirement: 子窗口背景色透传到 WindowBuilder

OHOS 子窗口配置映射得到的 ARGB 背景色 SHALL 转换为 RGBA 元组并传给 tao
`WindowBuilder::with_background_color`；透明窗口 SHALL 映射为全零 RGBA；未设置背景色时
MUST NOT 调用该 setter；ARGB 转换 SHALL 为纯函数并可 host 测试。

#### Scenario: ARGB 转 RGBA 分量

- **WHEN** 对 `0xC8FF8000`、`0x00000000`、`0xFF112233` 调用 ARGB→RGBA 转换
- **THEN** 依次得到 `(255, 128, 0, 200)`、`(0, 0, 0, 0)`、`(17, 34, 51, 255)`

#### Scenario: 透明与未设置背景色

- **WHEN** 映射属性 `transparent = true` 与未设置背景色两组子窗口配置
- **THEN** 前者背景色 RGBA 为 `Some((0, 0, 0, 0))`；后者为 `None`，不调用 `with_background_color`

### Requirement: 新建窗口事件发送失败取消 pending

`new_window` 发送 `UserWindowEvent::NewWindow` 失败时 SHALL 记录错误并丢弃已创建窗口使
`PendingDesktopContext` 解析为 `Err(Canceled)`；成功时 SHALL 将窗口加入待处理队列并返回可
解析的上下文；`close`/`close_window` 发送失败 SHALL 记录错误且不 panic。

#### Scenario: 新建窗口事件发送失败

- **WHEN** 事件代理发送 `NewWindow` 返回错误
- **THEN** 返回的 `PendingDesktopContext` 解析为 `Err(Canceled)`，不 panic

#### Scenario: 关闭事件发送失败

- **WHEN** 关闭窗口时事件代理发送 `CloseWindow` 返回错误
- **THEN** 记录错误日志，调用不 panic

### Requirement: 多窗口示例消费 PendingDesktopContext

`examples/08-apis/multiwindow.rs` 创建弹出窗口时 SHALL 等待并消费返回的
`PendingDesktopContext`，解析失败 SHALL 记录告警，MUST NOT 直接丢弃返回值。

#### Scenario: 示例等待窗口创建结果

- **WHEN** 检查多窗口示例的 `new_window` 调用
- **THEN** 返回的 pending 经 `resolve().await` 处理，成功路径忽略、失败路径记录 `warn`；示例在 host `cargo check` 通过

### Requirement: 托盘多窗口示例消费 PendingDesktopContext
`examples/08-apis/multiwindow_with_tray_icon.rs` 在 OHOS 上创建弹出窗口 SHALL 为每次新建窗口分配递增唯一 label（`with_ohos_window_label`，形如 `multiwindow-tray-N`，N 从 1 开始），并 SHALL 等待 `PendingDesktopContext::resolve().await`、失败记录 `warn`，MUST NOT 直接丢弃返回值；非 OHOS 行为 SHALL 保持不变。

#### Scenario: OHOS 递增 label
- **WHEN** 在 OHOS 上连续点击 New Window 两次
- **THEN** 两次配置的窗口 label 分别为 `multiwindow-tray-1` 与 `multiwindow-tray-2`

#### Scenario: 示例等待窗口创建结果
- **WHEN** 检查示例的 `new_window` 调用并执行 OHOS 构建
- **THEN** 返回值经 `resolve().await` 处理，`Err` 路径记录 `warn`；示例在 OHOS `--no-default-features --features mobile` 下 `cargo check` 通过
