# ohos-desktop-runtime-fixes Specification

## Purpose
Define correct runtime behavior for OpenHarmony desktop APIs: global shortcut registration lifecycle and key coverage, non-panicking window/file context APIs, capability-checked title handling, stronger path validation, file dialog parent window propagation, tray defaults, and cleanup of OHOS-dead desktop branches.

## Requirements

### Requirement: 全局快捷键注销无泄漏且状态一致
OHOS 快捷键管理器与注册表 SHALL 保证本地注册表与底层 monitor 状态一致：注销失败时 MUST 保留可重试条目；批量注销 MUST 尝试所有项并返回首个错误；移除全部快捷键 MUST NOT 丢失失败项。

#### Scenario: 单项注销失败保留条目
- **WHEN** 底层 monitor 注销某快捷键返回错误
- **THEN** 本地注册表仍保留该快捷键，monitor 仍受管理，后续可重试注销

#### Scenario: 批量注销遇到中间失败继续处理
- **WHEN** `unregister_all([a,b,c])` 中 b 注销失败
- **THEN** a 与 c 被成功注销，b 保留，返回 b 的首个错误

#### Scenario: remove_all 保留失败项
- **WHEN** 应用调用 `ShortcutRegistry::remove_all` 且部分插件注销失败
- **THEN** 成功项从表移除，失败项保留（无回调）以保持与 monitor 一致，并记录错误

### Requirement: 快捷键映射覆盖数字键盘与扩展键
`key_from_dioxus` 与 `AcceleratorKey` SHALL 支持 `Numpad0..9`、`Pause`、`CapsLock`、`Clear`，并提供唯一 wire 名与有效 OHOS KeyCode；原有 `Num0..9` 到主键盘数字的映射保持不变。

#### Scenario: 新增按键正确映射
- **WHEN** 将 Dioxus `KeyCode::Numpad0..=Numpad9`、`Pause`、`CapsLock`、`Clear` 转为加速键
- **THEN** 分别得到对应 `AcceleratorKey` 变体：wire 名为 `numpad0`..`numpad9`/`pause`/`capslock`/`clear`，OHOS KeyCode 为 2103..2112/2080/2074/2108，全部唯一且非零

#### Scenario: 不支持组合仍被拒绝
- **WHEN** 解析 `ctrl++` 加速键字符串
- **THEN** 返回显式解析/校验错误，不伪造成功

### Requirement: 桌面文件数据名称不 panic
`DesktopFileData::name()` SHALL 返回非 panic 的名称：有 `file_name` 时返回其 lossy 字符串，否则回退到完整路径的 lossy 字符串。

#### Scenario: 根路径或空文件名
- **WHEN** 对 `file_name()` 为 `None` 的路径（如根目录）调用 `name()`
- **THEN** 返回完整路径字符串，不 panic

### Requirement: 待解析窗口上下文不 panic
`PendingDesktopContext::resolve()` 与 `IntoFuture` SHALL 在窗口创建被取消时返回 `Err(Canceled)`，不得 panic；成功时返回 `Ok(DesktopContext)`。

#### Scenario: 窗口创建取消
- **WHEN** 等待一个 sender 已丢弃的 `PendingDesktopContext`
- **THEN** `resolve().await` 与 `.await` 返回 `Err(Canceled)`，不 panic

#### Scenario: 窗口创建成功
- **WHEN** 后台窗口创建发送 `DesktopContext`
- **THEN** `resolve().await` 返回 `Ok(context)`

### Requirement: 窗口标题遵循 OHOS 能力矩阵
OHOS 的 `DesktopDocument::set_title` SHALL 经窗口能力矩阵检查标题支持；无装饰窗口 MUST 被拒绝并记录，不得经 `Deref` 直接绕过矩阵调用 tao；非 OHOS 行为保持不变。

#### Scenario: OHOS 无装饰窗口设置标题
- **WHEN** OHOS 无装饰窗口的文档调用 `set_title("新标题")`
- **THEN** 能力矩阵返回 `UnsupportedTitle`，不调用底层 `window.set_title`

#### Scenario: OHOS 有装饰窗口设置标题
- **WHEN** OHOS 有装饰窗口的文档调用 `set_title("新标题")`
- **THEN** 经能力矩阵调用底层标题设置

### Requirement: 揭示路径校验增强
`url::validate_reveal_path` SHALL 拒绝空/全空白、包含 NUL 或 ASCII 控制字符、非以 `/` 开头的相对路径以及包含 `..` 路径组件的路径，并允许合法绝对目录路径。

#### Scenario: 非法揭示路径被拒绝
- **WHEN** 传入 `""`、`"   "`、`"relative/dir"`、`"/a/../b"` 或含 `\0` 的路径
- **THEN** 返回校验错误

#### Scenario: 合法绝对路径通过
- **WHEN** 传入 `"/storage/Users/currentUser/Documents"`
- **THEN** 校验通过

### Requirement: 文件对话框父窗口 ID 透传
OHOS `file_dialog::show` SHALL 在完成选项校验后把非负 `parent_window_id` 传给插件 `PluginOptions`；负值 MUST 在校验阶段被拒绝。

#### Scenario: 正父窗口 ID 透传
- **WHEN** 以 `parent_window_id = 42` 调用 OHOS 文件对话框
- **THEN** 构造的插件选项包含 `parent_window_id = Some(42)`

#### Scenario: 负父窗口 ID 被拒绝
- **WHEN** 以 `parent_window_id = -1` 调用选项校验
- **THEN** 校验返回错误且不调用插件

### Requirement: 托盘默认快捷操作与右键契约
`TrayQuickOperation` 默认 `ability_name` SHALL 为空字符串，表示不请求快捷操作面板，与示例契约一致；右键点击 MUST 交付给用户事件 hook 但不触发内置窗口显示或聚焦动作；托盘初始化线程失败 MUST 复位全局状态。

#### Scenario: 默认载荷不请求快捷操作
- **WHEN** 以 `TrayItem::new(valid_icon)` 且未显式设置快捷操作构建载荷
- **THEN** `ability_name == ""`，其余默认字段保持不变

#### Scenario: 右键无内置窗口动作
- **WHEN** 应用收到托盘 `RightClick` 且 `use_tray_icon_event_handler` 已注册
- **THEN** 用户 hook 收到事件，内置路径不改变窗口可见性或焦点

#### Scenario: 托盘事件线程启动失败
- **WHEN** 托盘事件转发线程创建失败
- **THEN** 全局托盘客户端与托盘项状态为空，后续调用返回 `TrayError::BridgeUnavailable`

### Requirement: 拖动窗口失败可见
`DesktopService::drag()` SHALL 在窗口拖动请求返回错误时记录日志而非静默丢弃。

#### Scenario: 拖动窗口返回错误
- **WHEN** 全屏检查通过但底层 `drag_window()` 返回错误
- **THEN** 该错误被记录到日志，不 panic

### Requirement: OHOS 桌面死代码清理
OHOS 运行时 SHALL NOT 编译仅属于桌面 Windows/Linux/macOS 的事件匹配分支；`WindowsDrag*` 事件及其生产/消费路径 MUST 仅在 Windows 目标编译；菜单事件转换函数 SHALL 被生产转发线程实际使用而非无消费者。

#### Scenario: OHOS 编译不含桌面事件分支
- **WHEN** 以 OHOS 目标编译 desktop crate
- **THEN** `launch_ohos` 不含 `GlobalHotKey/MudaMenu/TrayMenu/TrayIcon` 桌面匹配分支，`WindowsDrag*` 变体与分支不参与编译

#### Scenario: 菜单纯转换有生产消费者
- **WHEN** OHOS 菜单转发线程收到插件点击或打开事件
- **THEN** 通过 `menu_event_from_click`/`menu_event_from_open` 生成 `ItemClick`/`WillOpen` 事件并发送到事件循环
