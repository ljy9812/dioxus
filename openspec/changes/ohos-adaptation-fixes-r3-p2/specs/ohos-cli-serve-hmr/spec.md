# Spec Delta

## MODIFIED Requirements

### Requirement: subsecond OHOS anchor 符号与引用

`subsecond` SHALL 定义并导出 `OHOS_ANCHOR_SYMBOL = "__dioxus_subsecond_anchor"`，在 `target_env = "ohos"` 下提供 `#[no_mangle] pub extern "C"` 的 anchor 函数；`anchor_symbol_for(is_ohos)` SHALL 在 OHOS 返回 anchor 符号字节串、其他平台返回 `b"main"`；`aslr_reference()` SHALL 通过惰性选择 helper `aslr_reference_with(is_ohos, anchor, main)` 选择地址（OHOS 返回 anchor 地址、其他返回 main 地址、wasm 保持 0），非选中提供方 MUST NOT 被调用；生产路径 SHALL 按 `target_env` 分派且 MUST NOT 包含 panic stub，不调用 `dlsym`。

#### Scenario: anchor 符号与偏移成功

- **WHEN** 检查 `anchor_symbol_for(true)`、`anchor_symbol_for(false)`，并调用 `anchor_offset(0x2000, 0x1000)` 与 `anchor_offset(0x1000, 0x1000)`
- **THEN** 分别得到 `b"__dioxus_subsecond_anchor"`、`b"main"` 与 `Ok(0x1000)`、`Ok(0)`

#### Scenario: ASLR 参考地址选择

- **WHEN** 以 `is_ohos = true` 调用 `aslr_reference_with(true, || 0x2000, || panic!("main must not be queried on OHOS"))`，并以 `is_ohos = false` 调用 `aslr_reference_with(false, || panic!("anchor must not be queried on non-OHOS"), || 0x1000)`
- **THEN** 分别为 `0x2000`（OHOS 取 anchor 地址）与 `0x1000`（其他平台取 main 地址），且未选中的提供方未被调用
