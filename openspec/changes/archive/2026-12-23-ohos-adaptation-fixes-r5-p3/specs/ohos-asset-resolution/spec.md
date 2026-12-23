# Spec Delta: ohos-asset-resolution

## ADDED Requirements

### Requirement: OHOS debug 资产覆盖读取失败记录告警并回落 rawfile
OHOS debug 构建的资产读取 SHALL 在覆盖目录存在可读覆盖文件时返回其字节；覆盖文件不存在时 MUST 静默回落 rawfile；覆盖路径存在但读取失败时 SHALL 记录含覆盖路径与错误信息的告警并回落 rawfile，不得 panic 或返回错误。告警通过可注入回调发出，使逻辑可在 host 测试。

#### Scenario: 覆盖文件可读返回字节
- **WHEN** 在临时覆盖目录写入归一化路径 `hello.txt` 内容 `b"hi"` 并调用 `read_ohos_debug_override(&root, "hello.txt", warn)`
- **THEN** 返回 `Some(b"hi")`，`warn` 未被调用

#### Scenario: 覆盖文件缺失静默回落
- **WHEN** 覆盖目录不存在 `hello.txt` 并调用 `read_ohos_debug_override(&root, "hello.txt", warn)`
- **THEN** 返回 `None`，`warn` 未被调用，OHOS 读取路径继续调用 `ohos_resource::read_rawfile(&normalized)`

#### Scenario: 覆盖读取失败告警并回落
- **WHEN** 在覆盖路径创建同名目录使 `std::fs::read` 失败并调用 `read_ohos_debug_override`
- **THEN** 返回 `None`，`warn` 恰好调用 1 次，消息含 `failed to read OHOS asset override`、覆盖路径与 `falling back to rawfile`

#### Scenario: OHOS 读取路径使用告警 helper
- **WHEN** 检查 `packages/asset-resolver/src/native.rs` 中 `to_ohos_load_asset` 源码
- **THEN** 调用 `read_ohos_debug_override` 并以 `tracing::warn!` 作为告警回调，失败后调用 `ohos_resource::read_rawfile`

### Requirement: RefreshableSlot 无测试专用方法且无 allow(dead_code)
`RefreshableSlot` SHALL 仅保留 `new`、`replace`、`with` 三个方法，MUST NOT 提供仅测试使用的 `clear` 或 `get_cloned`；`util` 模块 SHALL 仅在 `all(feature = "native", any(target_env = "ohos", test))` 下编译；asset-resolver 源码 MUST NOT 使用 `allow(dead_code)`，OHOS 专用 helper SHALL 以 `cfg(any(target_env = "ohos", test))` 门控（仅调试调用的 `read_ohos_debug_override` SHALL 以 `cfg(any(all(target_env = "ohos", debug_assertions), test))` 门控，避免 OHOS release 死代码）。

#### Scenario: slot 仅保留生产方法语义
- **WHEN** 新建 `RefreshableSlot`，依次 `replace(1)`、`replace(2)` 并通过 `with` 读取，再以非 Clone provider 验证第二次 `replace` 后 `with` 调用新 provider
- **THEN** `new` 后 `with` 返回 `None`，`replace(1)` 后为 `Some(1)`，`replace(2)` 后为 `Some(2)`，非 Clone provider 返回 `101`

#### Scenario: 模块按 cfg 门控且无 allow(dead_code)
- **WHEN** 检查 `packages/asset-resolver/src/{lib.rs,util.rs,native.rs}` 源码并执行 `cargo test -p dioxus-asset-resolver --features native` 与 `cargo check -p dioxus-asset-resolver --features native`
- **THEN** `lib.rs` 的 `mod util` 为 `#[cfg(all(feature = "native", any(target_env = "ohos", test)))]`，三文件均不含 `allow(dead_code)`，`normalize_ohos_asset_path` 与 `find_rawfile_candidate` 使用 `#[cfg(any(target_env = "ohos", test))]`，`read_ohos_debug_override` 使用 `#[cfg(any(all(target_env = "ohos", debug_assertions), test))]`，测试通过且无 dead_code 警告

#### Scenario: OHOS provider 刷新仍可用
- **WHEN** 以 OHOS 目标编译 `example-ohos-runner`（编译 `ohos_resource` 的 `PROVIDER.replace`/`with` 分支）并执行既有 provider 替换设备用例
- **THEN** OHOS target 编译成功，`set_ohos_resource_manager_provider` 替换语义保持不变；设备用例状态如实标注「待真机验证」
