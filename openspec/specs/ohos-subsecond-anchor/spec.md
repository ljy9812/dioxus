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

### Requirement: wasm dead_code 治理
subsecond 的 unix/windows 专用 anchor helper（`aslr_reference_with`、`anchor_offset`、`resolve_anchor_with`、`anchor_symbol_for`）SHALL 使用 `#[cfg(any(unix, windows))]` 门控并移除 `#[cfg_attr(target_family = "wasm", allow(dead_code))]`，wasm 非测试构建不再产生 dead_code 警告。

#### Scenario: anchor 偏移与错误映射
- **WHEN** `anchor_offset(10, 4)`
- **THEN** 返回 `Ok(6)`
- **AND** `anchor_offset(0, 0)` 与 `anchor_offset(1, 2)` 返回 `InvalidAnchor`
- **AND** `resolve_anchor_with` 的查找闭包返回 `Err("missing")` 时映射为 `AnchorLookup { symbol, reason: "missing" }`

### Requirement: #56 dlopen 真机验证计划记录
设计文档 SHALL 记录 OHOS 沙箱 `dlopen` 的核实结论与真机验证计划（构建 debug 示例、部署真机、记录补丁库路径与权限、触发 hot-patch 观察 `apply_patch` 返回、采集 hilog、判定标准），状态 SHALL 标注为待真机验证；在获得设备证据前 SHALL 不修改 `apply_patch` 逻辑。

#### Scenario: 设计文档记录验证计划
- **WHEN** 查阅 `design.md` 的核实结论章节
- **THEN** 包含 #56 的 5 步验证计划与「待真机验证」状态
- **AND** 不包含伪造的 PASS 结论

### Requirement: OHOS anchor 回归守卫与 hot-patch 平台限制记录
`subsecond` SHALL 保持 `OHOS_ANCHOR_SYMBOL`/`__dioxus_subsecond_anchor` 与 `runtime_main_address` 的
`not(target_env = "ohos")` 门控；文档 SHALL 记录 `dx serve --hot-patch` triple 门控仅支持
aarch64/x86_64，OHOS 设备 `dlopen` 行为「待真机验证」。

#### Scenario: anchor 源码守卫
- **WHEN** 检查 `packages/subsecond/subsecond/src/lib.rs` 生产段并运行 `cargo test -p subsecond`
- **THEN** 生产段含 `OHOS_ANCHOR_SYMBOL` 与 `__dioxus_subsecond_anchor`；`runtime_main_address` 的 cfg 含 `not(target_env = "ohos")`；守卫测试通过

#### Scenario: 平台限制记录
- **WHEN** 检查 `subsecond` 相关文档注释
- **THEN** 含 `hot-patch`、`aarch64` 与 `待真机验证`（或 `pending device`）说明
