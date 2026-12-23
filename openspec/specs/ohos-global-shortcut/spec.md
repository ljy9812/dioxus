# ohos-global-shortcut Specification

## Purpose
TBD - created by archiving change ohos-capability-completion-p5. Update Purpose after archive.

## Requirements

### Requirement: 加速键解析与 OHOS 快捷键模型

OHOS 快捷键 SHALL 提供全平台纯加速键解析器：大小写不敏感地解析修饰键与键名别名，按固定顺序规范化为 `ctrl+shift+alt+super+<key>` 串，拒绝空串、缺失 key、空段、重复修饰与未知 token；`HotKey` MUST 仅接受 1–2 个修饰键，提供稳定的 `id` 公式，并将 `AcceleratorKey` 映射为 OHOS InputKit keycode 与有序 `pre_keys`（`Del` 对应 FORWARD_DEL，`Backspace` 对应 DEL）。

#### Scenario: 加速键规范化与别名

- **WHEN** 解析 `"shift+ctrl+pgdn"`、`"control+option+escape"`、`"cmd+return"` 等别名组合
- **THEN** 结果规范化输出分别为 `"ctrl+shift+pagedown"`、`"ctrl+alt+esc"`、`"super+enter"`，修饰键顺序固定为 ctrl、shift、alt、super

#### Scenario: 非法加速键错误

- **WHEN** 解析 `""`、`"ctrl+"`、`"ctrl+shift"`、`"ctrl+ctrl+a"`、`"ctrl+bogus"` 或含空段的字符串
- **THEN** 分别返回 Display 为 `empty accelerator`、`missing key`、`missing key`、`duplicate modifier 'ctrl'`、`unsupported key 'bogus'`、`empty modifier segment` 的错误

#### Scenario: HotKey 修饰键数量与 id

- **WHEN** 解析无修饰键或 3 个及以上修饰键的快捷键，以及分别解析具有相同 chord 与不同 chord 的快捷键
- **THEN** 前者返回 `shortcut requires at least 1 modifier` 或 `shortcut supports at most 2 modifiers`；后者同 chord 具有相同 `id`，不同 chord（含仅 `Del` 与 `Backspace` 之差）的 `id` 不同

#### Scenario: OHOS keycode 与 pre_keys

- **WHEN** 将每个 `AcceleratorKey` 映射为 OHOS keycode，并将各修饰键组合映射为 `HotkeySpecData`
- **THEN** keycode 精确匹配 InputKit 常量表（如 `A→2017`、`Z→2042`、`Digit0→2000`、`F12→2101`、`Esc→2070`、`PageUp→2068`、`Backspace→2055`、`Del→2071`）；`pre_keys` 按 `[ctrl 2072, shift 2047, alt 2045, super 2076]` 顺序包含启用修饰键；`repeat == false`；`final_key` 为 key 对应 keycode

### Requirement: 基于 InputKit 的全局快捷键注册与事件

OHOS 快捷键运行时 SHALL 通过与桌面同签名的 `GlobalHotKeyManager::new/register/unregister/unregister_all`（`register(&self, HotKey) -> Result<(), HotkeyError>`、`unregister(&self, HotKey) -> Result<(), HotkeyError>`、`unregister_all(&self, &[HotKey]) -> Result<(), HotkeyError>`）使用 `ohos-multi-modal-input-binding` 注册 1–2 修饰键 chord；回调 MUST 仅产生 `HotKeyState::Pressed` 事件并经全局 handler 转发；InputKit 错误码 MUST 转译为稳定错误；`IntoAccelerator for &str` MUST 对非法输入返回错误而非 panic。

#### Scenario: 注册仅 Pressed 与注销

- **WHEN** 注册合法快捷键并触发回调，随后注销该快捷键
- **THEN** 全局事件 handler 收到 `GlobalHotKeyEvent{id, state: HotKeyState::Pressed}` 且从不收到 `Released`；注销后不再收到事件

#### Scenario: 重复与未注册错误

- **WHEN** 重复注册同一快捷键，或注销未注册的快捷键
- **THEN** 分别返回 `HotkeyError::AlreadyRegistered(id)` 与 `NotRegistered(id)`，Display 为 `"global shortcut is already registered (id {id})"` 与 `"global shortcut is not registered (id {id})"`

#### Scenario: InputKit 错误码转译

- **WHEN** InputKit 返回错误码 801、4200002、4200003、401、其他内部错误码或无错误码的公共错误
- **THEN** 分别映射为 `HotkeyError::Unsupported("global shortcut is not supported by the current keyboard device (error 801)")`、`Conflict("global shortcut is occupied by the system (error 4200002)")`、`Conflict("global shortcut is occupied by another application (error 4200003)")`、`Invalid("global shortcut arguments were rejected (error 401)")`、`Backend{code:Some(code), message:"InputKit API failed with error code {code}"}`、`Backend{code:None, message:"Common error: {msg}"}`（`msg` 为原始错误消息，只加一次前缀）

#### Scenario: 快捷键错误 Display

- **WHEN** 格式化 `ShortcutRegistryError` 的 `InvalidShortcut`、`Unsupported`、`Conflict`、`Other` 变体
- **THEN** Display 分别为 `"invalid shortcut: {s}"`、`"global shortcut unsupported: {s}"`、`"global shortcut conflict: {s}"`、`"{e}"`

#### Scenario: 原生回调到快捷键事件

- **WHEN** native 线程触发已注册快捷键回调
- **THEN** 事件经全局 handler 以 `UserWindowEvent::OhosHotKey` 送入事件循环，再由 `ShortcutRegistry::call_handlers` 分发给对应 id 的已注册回调

#### Scenario: use_global_shortcut 非法输入不 panic

- **WHEN** 组件调用 `use_global_shortcut("not a shortcut", ..)` 或通过 `IntoAccelerator for &str` 传递非法字符串
- **THEN** 返回 `Err(ShortcutRegistryError::InvalidShortcut(_))`，不 panic；cleanup 仅在成功注册时移除对应快捷键

### Requirement: Clear 与 Numpad5 键码不再冲突
OHOS 快捷键实现 SHALL 为每个 `AcceleratorKey` 维护唯一 InputKit 键码或显式标记无键码；`Clear` SHALL 不借用 `Numpad5` 键码，注册包含 `Clear` 的快捷键 SHALL 返回显式错误而不是产生冲突的 `hotkey_id`。

#### Scenario: Clear 与 Numpad5 具有不同结果
- **WHEN** 在 OHOS 上分别构造 `AcceleratorKey::Numpad5` 与 `AcceleratorKey::Clear`
- **THEN** `Numpad5` 的 `ohos_keycode` 为 `Some(2108)`，`Clear` 为 `None`
- **AND** `Clear` 的 `try_hotkey_id()` 为 `None`，`hotkey_id()` 为 `0`（无键码哨兵），不与 `Numpad5` 的 `2108` 相等

#### Scenario: 注册 Clear 快捷键被显式拒绝
- **WHEN** 在 OHOS 上调用 `HotKey::validate()` 校验包含 `AcceleratorKey::Clear` 的快捷键
- **THEN** 返回 `HotkeyError::Unsupported`，消息包含 `"Clear"` 与 `"2108"`
- **AND** `HotKey::id()` 返回 `0`
- **AND** 解析层 `HotKey::from_str("clear")` 仍可成功解析（由注册校验拒绝）

### Requirement: 完整键映射表
OHOS 快捷键实现 SHALL 将 dioxus `KeyCode` 的 `Shift`、`Control`、`Alt`、`NumLock`、`ScrollLock`、`NumpadMultiply`、`NumpadAdd`、`NumpadDecimal`、`NumpadDivide`、`NumpadSubtract` 映射到对应 `AcceleratorKey` 与 InputKit 键码；`Subtract` SHALL 不再映射到 `Minus`。

#### Scenario: 修饰键与数字键盘键映射
- **WHEN** 通过 `HotKey::key_from_dioxus` 转换上述 10 个 `KeyCode`
- **THEN** 分别得到 `Shift`、`Control`、`Alt`、`NumLock`、`ScrollLock`、`NumpadMultiply`、`NumpadAdd`、`NumpadDecimal`、`NumpadDivide`、`NumpadSubtract`
- **AND** 对应 InputKit 键码依次为 2047、2072、2045、2102、2075、2114、2116、2117、2113、2115
- **AND** `KeyCode::Subtract` 映射结果不等于 `AcceleratorKey::Minus`

### Requirement: repeat 可配置并透传
OHOS `HotKey` SHALL 提供 `repeat: bool`（默认 `false`）及 `with_repeat(bool)`/`repeat()`；注册时 SHALL 将 `repeat` 透传到 `HotkeySpec::with_repeat`。

#### Scenario: 默认与显式 repeat
- **WHEN** 使用 `HotKey::new`/`from_parts`/`parse` 构造快捷键
- **THEN** `repeat()` 为 `false`
- **AND** 调用 `with_repeat(true)` 后 `repeat()` 为 `true`
- **AND** 注册生成的 `HotkeySpec` 的 `repeat` 字段与 `HotKey::repeat()` 一致

### Requirement: Released 状态派发与能力查询
OHOS 快捷键 SHALL 允许 `GlobalHotKeyEvent::dispatch` 将 `HotKeyState::Released` 投递给已注册的事件处理器；SHALL 提供 `supports_key_release() -> bool` 返回 `false` 并记录平台不合成释放事件的限制。

#### Scenario: 手动派发 Released
- **WHEN** 注册事件处理器后派发 `HotKeyState::Released`（含具体 id）
- **THEN** 处理器收到该事件且 id 与派发值一致
- **AND** `supports_key_release()` 返回 `false`

### Requirement: 快捷键错误与构造卫生
OHOS 快捷键实现 SHALL 在 `IntoAccelerator for &str` 解析失败时保留解析错误消息并通过 `HotkeyError::HotKeyParseError` 暴露；`GlobalHotKeyManager::new()` SHALL 不可失败且不包含 `unwrap()`。

#### Scenario: 非法字符串保留错误
- **WHEN** 对 `"ctrl+notakey"` 或 `"ctrl+shift+alt+a"` 调用 `HotKey::from_str` 后 `validate()`
- **THEN** 错误分别为 `"unsupported key 'notakey'"` 与 `"shortcut supports at most 2 modifiers"`
- **AND** `HotKey::id()` 为 `0`

#### Scenario: Manager 不可失败构造
- **WHEN** 调用 `GlobalHotKeyManager::new()`
- **THEN** 直接返回管理器实例且不 panic

### Requirement: 无效快捷键 id 哨兵与校验先于注册
OHOS 快捷键 SHALL 以 `INVALID_HOTKEY_ID = 0` 作为无效 id 哨兵；`Accelerator::hotkey_id()` 与 `HotKey::id()` MUST 返回该哨兵而非字面量；`HotKey::try_id()` SHALL 仅在 `validate()` 通过且有键码时返回 `Some`；注册、注销与 `ShortcutRegistry::add_shortcut` MUST 先校验再取 id，非法快捷键 MUST NOT 以 id `0` 注册或查表；`unregister_all` SHALL 跳过无效项继续处理并返回输入顺序的首个错误；`parse_or_invalid` SHALL 收窄为 `pub(crate)` 并文档说明延迟校验。

#### Scenario: try_id 与 id 哨兵矩阵
- **WHEN** 对 `"ctrl+a"`、`Clear`、`parse_or_invalid("ctrl+notakey")`、0 修饰键与 3 修饰键的 `HotKey` 调用 `try_id()`、`id()` 与 `validate()`
- **THEN** `"ctrl+a"` 的 `try_id()` 为 `Some(id)` 且 `id != 0`、`id() == id`
- **AND** `Clear`、非法载体、0 修饰与 3 修饰的 `try_id()` 均为 `None`、`id()` 均为 `0`
- **AND** `parse_or_invalid("ctrl+notakey")` 的 `validate()` 为 `Err(HotKeyParseError("unsupported key 'notakey'"))`；0 修饰含 `"shortcut requires at least 1 modifier"`；3 修饰含 `"shortcut supports at most 2 modifiers"`

#### Scenario: 加速键 hotkey_id 哨兵常量
- **WHEN** 查询 `INVALID_HOTKEY_ID`；对 `Clear` 与零修饰结构体字面量 `Accelerator { modifiers: AcceleratorModifiers::default(), key: AcceleratorKey::Numpad5 }` 调用 `try_hotkey_id()` 与 `hotkey_id()`；并以 `Accelerator::parse("ctrl+numpad5")` 调用二者
- **THEN** `INVALID_HOTKEY_ID == 0`
- **AND** `Clear` 的 `try_hotkey_id()` 为 `None`、`hotkey_id()` 为 `0`
- **AND** 零修饰 `Numpad5` 的 `try_hotkey_id()` 为 `Some(2108)`、`hotkey_id()` 为 `2108`
- **AND** `parse("ctrl+numpad5")` 的 `try_hotkey_id()` 为 `Some(2108 | (1 << 16))`、`hotkey_id()` 为 `2108 | (1 << 16)`，与既有 `ut_clear_and_numpad5_do_not_share_hotkey_id` 断言共存

#### Scenario: 无效快捷键注册/注销被拒绝
- **WHEN** 以 `Clear` 调用 `validated_shortcut_id`、`HotkeyTable::register` 与 `HotkeyTable::unregister_hotkey`
- **THEN** `validated_shortcut_id` 返回 `Err(Unsupported)`，消息包含 `"Clear"` 与 `"2108"`；非法载体返回 `Err(HotKeyParseError)`
- **AND** `register(Clear)` 返回 `Err(Unsupported)`，mock backend 的 `register` 调用 0 次且 `contains(0) == false`
- **AND** `unregister_hotkey(&Clear)` 返回 `Err(Unsupported)`，backend 的 `release` 调用 0 次

#### Scenario: unregister_all 跳过无效项继续并返回首个错误
- **WHEN** 注册 `ctrl+a`、`ctrl+b` 后以 `[ctrl+a, Clear, ctrl+b]` 调用 `unregister_all_hotkeys`，或以含未注册项/非法载体的列表调用
- **THEN** 两合法项均被 release 并移除（release 调用 2 次），返回 `Err(Unsupported)` 且消息包含 `Clear`
- **AND** `[未注册合法快捷键, Clear]` 返回首个错误 `NotRegistered(id)`；`[Clear, 非法载体]` 返回首个错误 `Unsupported` 且消息包含 `Clear`

#### Scenario: add_shortcut 校验先于 id 查找
- **WHEN** 检查 `shortcut.rs` 中 `ShortcutRegistry::add_shortcut` 与 `GlobalHotKeyManager::unregister_all` 生产源码
- **THEN** OHOS 分支在 `shortcuts.get_mut` 之前调用 `validated_shortcut_id(&hotkey)`
- **AND** `GlobalHotKeyManager::unregister_all` 调用 `unregister_all_hotkeys` 且不再 `map(HotKey::id)`

#### Scenario: parse_or_invalid 延迟校验与可见性
- **WHEN** 调用 `parse_or_invalid("ctrl+notakey")` 与 `parse_or_invalid("ctrl+a")`，并检查函数声明
- **THEN** 前者返回可构造的 `HotKey`，其 `validate()` 为 `Err` 含 `"unsupported key 'notakey'"`、`try_id() == None`、`id() == 0`
- **AND** 后者 `validate() == Ok(())`
- **AND** 源码中 `fn parse_or_invalid` 为 `pub(crate)`
