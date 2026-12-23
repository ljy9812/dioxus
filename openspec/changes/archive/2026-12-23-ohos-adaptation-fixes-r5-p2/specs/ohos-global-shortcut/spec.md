# Spec Delta: ohos-global-shortcut

## ADDED Requirements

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
