# ohos-subsecond-anchor Specification

## Purpose
定义 OpenHarmony 上 subsecond 热补丁 ASLR 锚点符号的解析语义：OHOS 使用专用锚点符号且不得查询不存在的 `main` 符号，非 OHOS 保持以 `main` 为锚点。

## Requirements

### Requirement: OHOS 锚点解析不查询 main 符号

`aslr_reference` 在 OHOS 目标 SHALL 仅使用专用锚点符号 `__dioxus_subsecond_anchor` 的地址，MUST NOT 查询或调用 `main` 符号；非 OHOS 目标 SHALL 仅查询 `main` 符号，MUST NOT 查询锚点符号。选择逻辑 SHALL 为惰性，未选中的提供方不得被调用。

#### Scenario: OHOS 仅调用锚点提供方

- **WHEN** 以 `is_ohos = true` 调用 `aslr_reference_with`，锚点提供方返回 `0x2000`，`main` 提供方在被调用时 panic
- **THEN** 返回 `0x2000`，`main` 提供方未被调用，不 panic

#### Scenario: 非 OHOS 仅调用 main 提供方

- **WHEN** 以 `is_ohos = false` 调用 `aslr_reference_with`，锚点提供方在被调用时 panic，`main` 提供方返回 `0x1000`
- **THEN** 返回 `0x1000`，锚点提供方未被调用，不 panic

#### Scenario: 锚点符号名与偏移

- **WHEN** 调用 `anchor_symbol_for(true)`、`anchor_symbol_for(false)`、`anchor_offset(0x2000, 0x1000)`、`anchor_offset(0x1000, 0x2000)` 与 `anchor_offset(0x1000, 0)`
- **THEN** 前三次依次得到 `b"__dioxus_subsecond_anchor"`、`b"main"` 与 `Ok(0x1000)`；后两次均返回 `InvalidAnchor` 错误
