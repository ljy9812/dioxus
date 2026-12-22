# ohos-global-shortcut

## ADDED Requirements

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
