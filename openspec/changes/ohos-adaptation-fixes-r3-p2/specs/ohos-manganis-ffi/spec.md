# Spec Delta

## MODIFIED Requirements

### Requirement: ArkTS 宏声明校验
ArkTS 插件名 SHALL 为首个 type 名经 `to_lowercase()` 后的 ASCII `[a-z][a-z0-9_]*`（无 type 时 `plugin`）；参数仅允许 `bool`、`i8/i16/i32/i64`、`u8/u16/u32/u64`、`f32/f64`、`String`、`&str` 或 `Option<T>`（`T` 为 `bool`/整数/浮点/`String`）；返回仅允许 `()`、`bool`、整数、浮点、`String`、`Option<T>`（`T` 为 `bool`/整数/浮点/`String`）或 `Result<T, String>`；receiver 必须引用已声明的 type。违反约束 SHALL 返回明确编译错误且包含出错项。

#### Scenario: 非法类型、receiver 与插件名
- **WHEN** 使用参数 `Vec<u8>` 或 `Option<&str>`、返回 `&str` 或 `Result<i32, i64>`、收件人 `this: &Unknown`，或首个 type 为 `pub type _Echo;`（小写为 `_echo`）或 `pub type Café;`（小写含非 ASCII）
- **THEN** 宏分别报错并包含 `Unsupported ArkTS argument type`、`Unsupported ArkTS return type`、`Unknown receiver type: Unknown`、`Invalid ArkTS plugin name`（`_echo` 与 `café` 两种输入均触发）

## ADDED Requirements

### Requirement: ArkTS FFI 扩展类型编码与解码

`manganis::ohos` SHALL 提供公开的编码/解码 trait：标量按十进制/`true`/`false`/浮点文本编码，
非有限浮点文本为 `NaN`、`inf`、`-inf`；`String`/`&str` 参数保持原始文本；`Option<T>` 的 `None`
编码为 `null`，`Some(String)` 编码为 JSON 字符串字面量，`Some(标量)` 编码为标量文本；解码对
非法文本返回 `Err`，`Option<String>` 要求合法 JSON 字符串字面量并可反转义；`Result<T, String>`
的 bridge `Err` 直接作为错误返回。

#### Scenario: 标量编码与解码
- **WHEN** 编码 `true`、`-42i32`、`255u8`、`1.5f64`、`f64::NAN`、`f64::INFINITY`、`f64::NEG_INFINITY`，并解码 `"42"`、`"true"`
- **THEN** 编码依次为 `"true"`、`"-42"`、`"255"`、`"1.5"`、`"NaN"`、`"inf"`、`"-inf"`；解码得到 `42` 与 `true`

#### Scenario: Option 字符串与标量
- **WHEN** 编码 `Some("a\"b\n")`、`None`、`Some(7i32)`，并解码 `"null"`、`"\"hi\""`、`"7"`
- **THEN** 编码依次为 `"\"a\\\"b\\n\""`、`"null"`、`"7"`；解码得到 `None`、`Some("hi")`、`Some(7)`

#### Scenario: 非法文本返回错误
- **WHEN** 解码 `"abc"` 为整数、`"true "` 为 bool、未闭合引号为 `Option<String>`，或反转义非法 `\u` 代理项
- **THEN** 均返回 `Err`，不 panic；`json_unescape` 对合法转义返回原始文本

### Requirement: ArkTS 宏生成扩展类型绑定

`#[manganis::ffi]` ArkTS 宏 SHALL 为扩展类型生成真实 Rust 参数类型与返回值类型；参数经
`OhosFfiEncode` 编码后放入 `args`，非单元返回值经 `OhosFfiDecode` 解码，`Result<T, String>`
返回 `T` 且 bridge 错误直接传播；`()` 返回保持忽略结果文本并返回 `Ok(())`；现有 `String`/`&str`
声明生成兼容。

#### Scenario: 扩展参数与返回生成
- **WHEN** 生成含 `bool`、`i32`、`u64`、`f64`、`String`、`&str`、`Option<i32>`、`Option<String>` 参数以及 `i32`、`Option<String>`、`Result<i32, String>`、`Result<Option<String>, String>` 返回的声明
- **THEN** 生成签名含对应真实类型与 `Result<T, String>`；方法体含 `OhosFfiEncode::encode_ohos_ffi` 与 `OhosFfiDecode::decode_ohos_ffi` 调用；`String`/`&str` 参数编码保持原样

#### Scenario: 单元返回与字符串返回兼容
- **WHEN** 生成 `pub fn reset(this: &Echo);` 与 `pub fn echo(this: &Echo, message: &str) -> String;`
- **THEN** `reset` 仍为 `invoke_plugin_method(...).await?; Ok(())`；`echo` 签名仍为 `Result<String, String>` 且返回文本原样解码

### Requirement: FFI 模板类型契约与测试

CLI OHOS FFI 模板 SHALL 保持 `std.string` 请求/响应、`<plugin>.<method>` action 与 JSON 字符串
数组参数传输不变；`ffi_registry.ets` 与 `ManganisFfiPlugin.ets` SHALL 仅新增线协议注释，
`plugins.ets` MUST NOT 修改；模板 SHALL 有契约测试校验关键协议片段。

#### Scenario: 模板契约片段
- **WHEN** 检查 `ManganisFfiPlugin.ets`、`ffi_registry.ets` 与 `plugins.ets` 模板
- **THEN** `ManganisFfiPlugin.ets` 含 `"std.string"`、`JSON.parse`、`Array.isArray`、`invokeFfiProvider`；`ffi_registry.ets` 含 `interface FfiPluginProvider` 与 `invoke(method: string, args: string[]): string`；空 `plugins.ets` 含 `export {};` 且未被修改；契约测试 `ut_ffi_templates_contract` 通过
