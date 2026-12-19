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
