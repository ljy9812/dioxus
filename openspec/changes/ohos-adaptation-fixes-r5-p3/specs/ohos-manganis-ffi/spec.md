# Spec Delta: ohos-manganis-ffi

## REMOVED Requirements

### Requirement: manganis 平台模型包含 OHOS
**Reason**: `Platform::Ohos` 变体已在 r4 移除，本 phase 进一步删除全仓零消费的 `Platform`、`PlatformFlags`、`PlatformIdentifiers` 类型；该需求描述的 OHOS 变体索引与 `0b001111`/`0b001011` 掩码已不存在，与当前实现矛盾。
**Migration**: 消费方改用 `OhosPluginMetadata` 与 `SymbolData::OhosPlugin`（均保留）；平台权限掩码不再属于 `manganis-core` 公开 API，无需迁移调用。

### Requirement: manganis-core 移除零消费方 Platform::Ohos
**Reason**: 本 phase 将零消费的 `Platform`、`PlatformFlags`、`PlatformIdentifiers` 整模型移除，由新增需求「manganis-core 移除零消费的平台模型」取代；旧需求中 `PlatformFlags::all()/mobile()` 掩码与「`Platform` 枚举不再包含 `Ohos` 变体」的断言已随类型删除而失效。
**Migration**: 使用 `OhosPluginMetadata` 与 `SymbolData::OhosPlugin`（保留且行为不变）；不再有 `Platform`/`PlatformFlags`/`PlatformIdentifiers` 调用需要迁移。

## RENAMED Requirements
- FROM: `### Requirement: 非 OHOS 平台 FFI 声明为 no-op 且示例端到端可验证`
- TO: `### Requirement: 非 OHOS 平台 FFI 声明不生成任何项且示例端到端可验证`

## MODIFIED Requirements

### Requirement: 非 OHOS 平台 FFI 声明不生成任何项且示例端到端可验证
示例 crate `examples/ohos/ohos-ffi-demo` SHALL 在 host 目标上可编译且 FFI 声明在非 OHOS 目标不生成任何项（引用生成类型或函数的代码需自行 `#[cfg(target_env = "ohos")]` 门控，否则在非 OHOS 目标编译失败）；在 OHOS 上 SHALL 在异步任务中调用 `Echo::new()` 与 `echo("ping").await`（异步任务不阻塞主线程）并以 `asset!("/assets/hello.txt")` 经 `dioxus_asset_resolver::read_asset_bytes`（ResourceManager rawfile / debug override）读取资产，结果经 hilog 标签 `DioxusFfiSelfCheck` 输出（失败输出错误不 panic）。示例 OHOS 入口 SHALL 注册 `ohos.ffi` Rust bridge 插件并安装 `manganis::ohos` 异步 invoker（不阻塞主线程），使 `Echo::new()`/`ensure_available()` 可用。其 `src/ohos/Index.ets` SHALL 作为插件 `echo` 默认导出工厂实现 `echo` 方法并拒绝未知方法。构建产物 SHALL 含 `entry_ets/plugins/echo/Index.ets`、`entry_ets/ffi/plugins.ets` 注册项与 rawfile 资产；真机结论 SHALL 记入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`。

#### Scenario: host 构建不依赖 OHOS 运行时
- **WHEN** 在 host 目标执行 `cargo check -p ohos-ffi-demo`
- **THEN** 命令成功（exit 0），包含 `#[manganis::ffi("/src/ohos")] extern "ArkTS"` 的 crate 编译通过且不引用 `manganis::ohos` 运行时代码

#### Scenario: OHOS 构建产物含插件与资产
- **WHEN** 以 `dx build --platform ohos` 构建 `ohos-ffi-demo`
- **THEN** 生成 `entry_ets/ffi/{ManganisFfiPlugin.ets,ffi_registry.ets,plugins.ets}`（`plugins.ets` 含 `registerFfiProvider("echo", create_echo());`）、`entry_ets/plugins/echo/Index.ets` 与 rawfile 下的 `assets/hello-*.txt`

#### Scenario: 真机自检与手动记录
- **WHEN** 在真机运行构建后的 `ohos-ffi-demo`
- **THEN** hilog 出现 `DioxusFfiSelfCheck` 且包含 `ffi=echo:ping` 与 `asset_bytes=14`，结果（设备型号、日期、日志摘录）记入 `notes/manual-tests-ohos.md`；若出现 `ffi_err=` 则如实记录失败原因

### Requirement: `#[manganis::ffi]` 接受 ArkTS 声明并仅对 OHOS 生成
`manganis::ffi` 宏 SHALL 接受 `#[manganis::ffi("<source_path>")] extern "ArkTS" { ... }`，不支持的 ABI SHALL 以包含 `'ArkTS'` 的错误拒绝。宏生成的模块与重导出 SHALL 全部由 `#[cfg(target_env = "ohos")]` 门控，非 OHOS 平台不生成任何项（引用生成类型或函数的代码需自行 `#[cfg(target_env = "ohos")]` 门控）。

#### Scenario: 生成 OHOS 门控代码
- **WHEN** 解析 `#[manganis::ffi("/src/ohos")] extern "ArkTS" { pub type Echo; pub fn echo(this: &Echo, message: &str) -> String; pub fn ping() -> String; }` 并生成
- **THEN** 输出仅含两处 `cfg(target_env = "ohos")`（`mod __ffi_ohos` 与 `pub use __ffi_ohos::*`），不含 `target_os = "android"`、`jni`、`objc2`

#### Scenario: 非 OHOS 平台无生成调用
- **WHEN** 检查生成 token 的 cfg 门控结构并在 host 目标编译包含 ArkTS 声明的 `examples/ohos/ohos-ffi-demo`
- **THEN** 生成代码只存在于两个 `cfg(target_env = "ohos")` 项内部，host `cargo check` 通过且不引用 `manganis::ohos` 运行时路径

#### Scenario: 非法 ABI 被拒绝
- **WHEN** 使用 `extern "Rust"`
- **THEN** 宏报错并包含 `'ArkTS'`

## ADDED Requirements

### Requirement: manganis-core 移除零消费的平台模型
`manganis-core::ffi` SHALL 移除零消费的 `Platform`、`PlatformFlags`、`PlatformIdentifiers` 类型及其测试；`OhosPluginMetadata` 与 `SymbolData::OhosPlugin` SHALL 保留且 `new`/字段/序列化行为不变；workspace 内 MUST NOT 存在被移除类型的代码引用。

#### Scenario: 平台模型类型已移除且 OHOS 元数据保留
- **WHEN** 检查 `manganis-core::ffi` 的公开类型并运行 `ohos_plugin_metadata_const_new_fields` 与全仓引用检查
- **THEN** 不存在 `Platform`、`PlatformFlags`、`PlatformIdentifiers` 定义与代码引用（归档 openspec 文档除外），`SymbolData::OhosPlugin` 仍存在且元数据构造/模式匹配测试通过，`cargo check -p manganis-core -p manganis -p manganis-macro -p dioxus-cli` 成功

### Requirement: `#[manganis::ffi]` 宏文档与 ArkTS 实现一致
`#[manganis::ffi]` 文档 SHALL 准确描述 ArkTS 支持范围：参数为标量（`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、`u64`、`f32`、`f64`）、`String`、`&str` 与 `Option<标量|String>`；返回为 `()`、标量、`String`、`Option<标量|String>` 与 `Result<Ok, String>`；receiver 必须为已声明类型；opaque 类型生成单元结构体并提供 `new() -> Result<Self, String>`；非 OHOS 不生成任何项；MUST NOT 保留过时的 "Arguments accept `String` and `&str`" 或 "on other targets it is a no-op" 等表述。

#### Scenario: 文档声明与实现一致
- **WHEN** 检查 `manganis-macro/src/lib.rs` 中 `#[manganis::ffi]` 的文档文本
- **THEN** 含 `Arguments accept scalar types`、`Result<Ok, String>`、`on other targets no items are generated`、``unit structs with `new() -> Result<Self, String>` ``；不含 ``Arguments accept `String` and `&str` ``、``on other targets it is a no-op``、``Option<T>` where T is supported``

#### Scenario: 文档列出的类型全部可生成
- **WHEN** 生成覆盖全部受支持参数类型（`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、`u64`、`f32`、`f64`、`String`、`&str`、`Option<bool>`、`Option<i32>`、`Option<String>`）与返回类型（`()`、`bool`、`i32`、`u64`、`f64`、`String`、`Option<i32>`、`Option<String>`、`Result<i32, String>`、`Result<(), String>`、`Result<Option<String>, String>`、`Result<String, String>`）的 ArkTS 声明
- **THEN** 全部生成成功，签名含 `pub async fn` 与 `Result<..., String>`，方法体含对应 `OhosFfiEncode`/`OhosFfiDecode` 调用

#### Scenario: 文档外类型均被拒绝
- **WHEN** 生成含 `Option<&str>` 或 `Option<Option<i32>>` 参数、opaque 引用普通参数、`&str` 返回、`Result<i32, i64>` 或 `Result<i32, &str>` 返回、嵌套 `Result` 返回、未知 receiver `this: &Unknown` 或非法插件名（`pub type _Foo;`）的 ArkTS 声明
- **THEN** 依次返回含 `Unsupported ArkTS argument type`、`Unsupported ArkTS return type`、`Unknown receiver type: Unknown`、`Invalid ArkTS plugin name: _foo` 的编译错误

#### Scenario: 非 OHOS 目标不生成任何项
- **WHEN** 生成 ArkTS 声明并检查输出 token
- **THEN** 输出仅含 2 处 `cfg(target_env = "ohos")` 门控项（`mod __ffi_ohos_<hash>` 与 `pub use __ffi_ohos_<hash>::*`），无 host 可编译项，引用生成类型需自行 cfg 门控

### Requirement: ArkTS 插件声明哈希确定且跨工具链稳定
插件声明哈希 SHALL 为 64-bit FNV-1a（offset `0xcbf29ce484222325`、prime `0x100000001b3`），输入按长度前缀编码 `source_path` 与 `plugin_name`（各为 8 字节小端长度加 UTF-8 字节），输出 16 位小写十六进制；模块名与 `__OHOS_PLUGIN_METADATA` 符号 SHALL 共享该哈希；文档 SHALL 说明确定性、跨 Rust 版本/主机一致且非密码学安全。

#### Scenario: 固定期望值向量
- **WHEN** 计算 `("/src/ohos", "echo")`、`("/src/ohos", "ping")`、`("/src/other", "echo")`、`("/src/ohos", "plugin")` 的插件哈希
- **THEN** 依次为 `c1605a6cf503c1d6`、`ee71791e52853d33`、`b195014620ff34ea`、`b7a3d5495994c272`

#### Scenario: 长度前缀编码无歧义
- **WHEN** 计算 `("/src/ab", "c")`、`("/src/a", "bc")` 与 `("", "")` 的插件哈希
- **THEN** 依次为 `3d513fca1f6e5267`、`82ce0542f26600ef`、`88201fb960ff6465`，且前两者不相等

#### Scenario: 模块名与元数据符号共享哈希
- **WHEN** 对同一 ArkTS 声明重复生成代码并检查模块名与 `__OHOS_PLUGIN_METADATA` 的 link section 符号
- **THEN** 重复生成模块名一致，模块名后缀与 `__ASSETS__<hash>` 中 hash 一致，不同插件名或源路径生成不同模块名，`__ffi_ohos_`/`__ffi_android_`/`__ffi_darwin_` 前缀共享同一后缀

#### Scenario: 文档与实现不依赖 DefaultHasher
- **WHEN** 检查 `manganis-macro/src/ffi/ohos.rs` 源码与 `plugin_hash` 文档
- **THEN** 源码不含 `DefaultHasher` 与 `std::hash::Hash`，文档含 `FNV-1a`、`deterministic`、`not cryptographic`

### Requirement: manganis OHOS invoker 缺失错误指向 set_invoker
未安装 invoker 时 `ensure_available()` 与 `invoke_plugin_method()` 返回的错误文本 SHALL 精确为 ``manganis OHOS FFI invoker is not available; install one via `set_invoker` from the desktop runtime``，MUST NOT 提及不存在的 `install_ohos_ffi_invoker`。

#### Scenario: 错误文案精确指向 set_invoker
- **WHEN** 无 invoker 时调用 `ensure_available()` 与 `invoke_plugin_method("echo", "echo", &[])`
- **THEN** 两者错误文本精确等于上述字符串，包含 `` `set_invoker` ``，不含 `install_ohos_ffi_invoker`

#### Scenario: 已安装与清理行为保持
- **WHEN** 调用 `set_invoker` 后调用 `ensure_available()`，再调用 `clear_invoker()` 后再次调用 `ensure_available()`
- **THEN** 依次返回 `Ok(())` 与 `set_invoker` 错误文本

### Requirement: 资产 link section 无死分支且输出保持
资产 link section 生成 SHALL 不包含 `if false` 或恒假分支；生成的资产 link section SHALL 保持 `__ASSETS__<hash>` 与 `__MANGANIS__<hash>` 两个导出符号且不加 `#[used]`，通用内部 helper SHALL 保留 `#[used]`。

#### Scenario: 资产 link section 输出保持
- **WHEN** 以 hash `deadbeef` 生成 `generate_link_section` 输出
- **THEN** 输出含 `export_name = "__ASSETS__deadbeef"` 与 `export_name = "__MANGANIS__deadbeef"`，不含 `used`

#### Scenario: 内部 helper 保留 used
- **WHEN** 生成 `generate_link_section_inner` 输出
- **THEN** 输出中 `# [used]` 出现 2 次

#### Scenario: 源码无 if false 死分支
- **WHEN** 检查 `manganis-macro/src/linker.rs` 源码
- **THEN** 不含 `if false` 与 `used_attr`
