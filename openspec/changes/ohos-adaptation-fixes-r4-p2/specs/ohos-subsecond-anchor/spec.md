# ohos-subsecond-anchor

## ADDED Requirements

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
