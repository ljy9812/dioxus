# ohos-manganis-ffi Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-p3. Update Purpose after archive.

## Requirements

### Requirement: manganis 平台模型包含 OHOS
manganis-core 的平台模型 SHALL 包含 OHOS：`Platform` 新增 OHOS 变体（索引 3），`PlatformFlags::all()` SHALL 为 `0b001111`、`mobile()` SHALL 为 `0b001011`，`PlatformIdentifiers` SHALL 提供 `ohos: Option<ConstStr>`。模型 SHALL 定义 `OhosPluginMetadata { plugin_name, source_path }`（`const fn new(&'static str, &'static str)` 内部 `ConstStr::new`，derive `Copy`/`SerializeConst`/`Serialize`/`Deserialize`）并作为 `SymbolData::OhosPlugin` 变体存在。

#### Scenario: OHOS flags 与移动平台集合
- **WHEN** 检查 `PlatformFlags::all()`、`PlatformFlags::mobile()` 与 `supports(Platform::Ohos)`
- **THEN** `all()` 的位值为 `0b001111`，`mobile()` 的位值为 `0b001011`，`mobile()` 支持 Ohos 而不支持 Macos，`PlatformFlags::new().with_platform(Platform::Macos).with_platform(Platform::Ohos)` 同时支持两者

#### Scenario: OHOS 插件元数据构造与序列化
- **WHEN** 在 const 上下文调用 `OhosPluginMetadata::new("echo", "/src/ohos")` 并作为 `SymbolData::OhosPlugin` 使用
- **THEN** 构造成功，`plugin_name.as_str() == "echo"`、`source_path.as_str() == "/src/ohos"`，`SymbolData::OhosPlugin(meta)` 模式匹配两字段一致

### Requirement: `#[manganis::ffi]` 接受 ArkTS 声明并仅对 OHOS 生成
`manganis::ffi` 宏 SHALL 接受 `#[manganis::ffi("<source_path>")] extern "ArkTS" { ... }`，不支持的 ABI SHALL 以包含 `'ArkTS'` 的错误拒绝。宏生成的模块与重导出 SHALL 全部由 `#[cfg(target_env = "ohos")]` 门控，非 OHOS 平台为 no-op。

#### Scenario: 生成 OHOS 门控代码
- **WHEN** 解析 `#[manganis::ffi("/src/ohos")] extern "ArkTS" { pub type Echo; pub fn echo(this: &Echo, message: &str) -> String; pub fn ping() -> String; }` 并生成
- **THEN** 输出仅含两处 `cfg(target_env = "ohos")`（`mod __ffi_ohos` 与 `pub use __ffi_ohos::*`），不含 `target_os = "android"`、`jni`、`objc2`

#### Scenario: 非 OHOS 平台无生成调用
- **WHEN** 检查生成 token 的 cfg 门控结构并在 host 目标编译包含 ArkTS 声明的 `examples/ohos/ohos-ffi-demo`
- **THEN** 生成代码只存在于两个 `cfg(target_env = "ohos")` 项内部，host `cargo check` 通过且不引用 `manganis::ohos` 运行时路径

#### Scenario: 非法 ABI 被拒绝
- **WHEN** 使用 `extern "Rust"`
- **THEN** 宏报错并包含 `'ArkTS'`

### Requirement: ArkTS 宏生成异步类型方法、调用与元数据 link section
对 ArkTS 声明，宏 SHALL 为每个 `pub type T;` 生成 `T::new() -> Result<Self, String>`（同步 `ensure_available`）；带 `this: &T` 的声明生成 `T` 的 `pub async fn <method>(&self, ...) -> Result<..., String>`，无 receiver 生成顶层 `pub async fn`；方法 `await` `invoke_plugin_method("<plugin>", "<method>", &args)`，参数按顺序 `to_string()` 收集，`String` 透传、`()` 返回 `Ok(())`。宏 SHALL 在模块作用域生成 `const __OHOS_PLUGIN_METADATA` 并经 `linker::generate_link_section_inner` 生成导出符号（前缀 `__ASSETS__` 加 16 位 hash）。

#### Scenario: 生成类型与方法调用
- **WHEN** 生成含 `Echo` 类型、`echo(this: &Echo, message: &str) -> String` 与顶层 `ping() -> String` 的声明
- **THEN** 输出包含 `pub struct Echo`、`ensure_available`、`impl Echo` 的 `pub async fn echo(&self, message: &str) -> Result<String, String>`、顶层 `pub async fn ping() -> Result<String, String>`，两者均含 `invoke_plugin_method("echo", "echo", &args).await` / `invoke_plugin_method("echo", "ping", &args).await`，且 `ping` 不在 `impl Echo` 内

#### Scenario: 返回单元类型
- **WHEN** 声明 `pub fn reset(this: &Echo);`
- **THEN** 生成的 `reset` 调用 `invoke_plugin_method("echo", "reset", &args).await?` 后返回 `Ok(())`

#### Scenario: 生成元数据 link section
- **WHEN** 生成含 `Echo` 类型与 `/src/ohos` 路径的声明
- **THEN** 输出包含 `const __OHOS_PLUGIN_METADATA: manganis::ohos::OhosPluginMetadata = manganis::ohos::OhosPluginMetadata::new("echo", concat!(env!("CARGO_MANIFEST_DIR"), "/", "/src/ohos"))`、序列化函数 `manganis::ohos::metadata::serialize_ohos_plugin_metadata`，并导出符号名匹配 `__ASSETS__` 加 16 位十六进制 hash

### Requirement: ArkTS 宏声明校验
ArkTS 插件名 SHALL 为首个 type 名经 `to_lowercase()` 后的 ASCII `[a-z][a-z0-9_]*`（无 type 时 `plugin`）；参数仅允许 `bool`、`i8/i16/i32/i64`、`u8/u16/u32/u64`、`f32/f64`、`String`、`&str` 或 `Option<T>`（`T` 为 `bool`/整数/浮点/`String`）；返回仅允许 `()`、`bool`、整数、浮点、`String`、`Option<T>`（`T` 为 `bool`/整数/浮点/`String`）或 `Result<T, String>`；receiver 必须引用已声明的 type。违反约束 SHALL 返回明确编译错误且包含出错项。

#### Scenario: 非法类型、receiver 与插件名
- **WHEN** 使用参数 `Vec<u8>` 或 `Option<&str>`、返回 `&str` 或 `Result<i32, i64>`、收件人 `this: &Unknown`，或首个 type 为 `pub type _Echo;`（小写为 `_echo`）或 `pub type Café;`（小写含非 ASCII）
- **THEN** 宏分别报错并包含 `Unsupported ArkTS argument type`、`Unsupported ArkTS return type`、`Unknown receiver type: Unknown`、`Invalid ArkTS plugin name`（`_echo` 与 `café` 两种输入均触发）

### Requirement: manganis OHOS 运行时异步 invoker 可刷新且未注册时报错
`manganis::ohos` SHALL 提供可刷新的全局 invoker 槽（`RwLock<Option<Arc<FfiInvoker>>>`，不使用 `OnceLock`），其中 `FfiInvoker = dyn Fn(&str, &str, &str) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>> + Send + Sync`；`set_invoker` SHALL 覆盖旧 invoker；`ensure_available()` SHALL 同步检查注册；`invoke_plugin_method(plugin, method, args)` SHALL 返回 future，未注册时产出包含 `not available` 的 `Err` 而不 panic；返回的 future SHALL NOT 阻塞当前线程（调用方可等待 ArkTS 主线程回调）。

#### Scenario: 刷新与清理 invoker
- **WHEN** 依次注册 invoker A、调用、注册 invoker B、调用、调用 `clear_invoker`、再调用
- **THEN** 第一次返回 A 的结果、第二次返回 B 的结果，清理后 `is_available()` 为 false 且 `invoke_plugin_method` 的 future 解析为包含 `not available` 的 `Err`

#### Scenario: 调用参数透传
- **WHEN** 注册记录闭包后调用 `invoke_plugin_method("echo", "echo", &["hi", "中文"])` 并等待返回的 future
- **THEN** 闭包收到 `("echo", "echo", r#"["hi","中文"]"#)` 并返回其结果

#### Scenario: pending invoker 不阻塞调用线程
- **WHEN** invoker 返回一个先 `Pending` 后 `Ready(Ok("ok"))` 的 future，并轮询 `invoke_plugin_method` 返回的 future 两次（中间触发结果就绪）
- **THEN** 第一次轮询立即返回 `Pending`，第二次返回 `Ready(Ok("ok"))`，期间调用线程无阻塞等待

### Requirement: manganis OHOS 运行时 JSON 参数序列化
`invoke_plugin_method(plugin, method, args)` SHALL 将 `args` 序列化为 JSON 字符串数组：转义引号、反斜杠、换行、制表符、`\r`、`\b`、`\f` 与其他控制字符（大写两位十六进制 `\u00XX`，如 `0x1F` → `\u001F`），非 ASCII 原样保留；空数组输出 `[]`。

#### Scenario: JSON 参数转义精确
- **WHEN** 以 `["a", "b\"c\\d\n\t\u0001"]` 调用 `json_string_array`，并转义 `"中文"`、`"\r\u0008\u000c"` 与 `"\u001F"`
- **THEN** 分别输出 `["a","b\"c\\d\n\t\u0001"]`、`中文`、`\r\b\f`、`\u001F`，空参数输出 `[]`

### Requirement: manganis OHOS 元数据缓冲序列化
`manganis::ohos::metadata` SHALL 提供 `OhosPluginMetadataBuffer`（4096 字节）与 `serialize_ohos_plugin_metadata`，其内容 SHALL 与 `SymbolData::OhosPlugin` 的 4096 字节 padded 序列化一致。

#### Scenario: 元数据缓冲与 SymbolData 一致
- **WHEN** 在 const 上下文调用 `metadata::serialize_ohos_plugin_metadata(&meta)` 并与 `SymbolData::OhosPlugin(meta)` 的 padded 序列化比较
- **THEN** 两者产生相同的字节内容且长度为 4096

### Requirement: CLI 提取 OHOS 插件元数据并写入 manifest
`dx` 资产提取 SHALL 识别 `SymbolData::OhosPlugin` 并在 `AppManifest` 中记录 `ohos_plugins: Vec<OhosPluginMetadata>`；OHOS 目标构建 SHALL 不因 `skip_assets` 或其他平台需求缺失而跳过提取。`AppManifest` JSON SHALL 包含 `ohos_plugins`，缺少该字段的旧 manifest SHALL 反序列化为空列表；`ManganisVersion::New` SHALL 能序列化并反序列化包含 `OhosPlugin` 的 4096 字节 padded 符号数据。

#### Scenario: manifest 往返与兼容
- **WHEN** 序列化含一个 `OhosPluginMetadata::new("echo", "/src/ohos")` 的 `AppManifest` 并反序列化旧版 JSON（无 `ohos_plugins`）
- **THEN** 往返后字段一致且 JSON 含 `"ohos_plugins":[{"plugin_name":"echo","source_path":"/src/ohos"}]`；旧 JSON 反序列化后 `ohos_plugins` 为空

#### Scenario: padded 符号数据往返
- **WHEN** 用 `ManganisVersion::New` 序列化 `SymbolData::OhosPlugin(OhosPluginMetadata::new("echo", "/src/ohos"))` 并反序列化
- **THEN** 字节长度为 4096，得到原 `OhosPluginMetadata` 且字段相等

### Requirement: CLI 校验 OHOS 插件声明并规划目录
`dx` SHALL 校验每个 `OhosPluginMetadata` 插件名 `[a-z][a-z0-9_]*`（非法报错含插件名）；同名同 `source_path` 去重保序，同名不同 `source_path` 报错并包含两路径；源目录不存在或缺少 `Index.ets` SHALL 报错并包含插件名与路径。`source_path` 为宏生成的绝对路径字符串（`CARGO_MANIFEST_DIR` 与声明路径拼接），CLI SHALL 直接作为目录路径使用。

#### Scenario: 插件规划与错误
- **WHEN** 以重复声明、冲突声明、非法名（`Echo`/`2echo`）或缺少 `Index.ets` 的目录调用 `plan_ohos_plugins`/`write_ohos_ffi_plugins`
- **THEN** 重复声明去重为 1 项，其余分别返回包含 `conflicting source paths`、插件名、源目录路径或 `Index.ets` 的错误

### Requirement: CLI 生成 OHOS FFI 插件目录与注册表
`dx` SHALL 清理并重建 `<entry_ets>/plugins/`，将每个插件源目录递归复制到 `<entry_ets>/plugins/<plugin_name>/`，并写入 `<entry_ets>/ffi/plugins.ets`：空列表为注释行加 `export {};`；非空列表含 `import { registerFfiProvider } from "./ffi_registry";`、每个插件的 `import create_<name> from "../plugins/<name>/Index";` 与 `registerFfiProvider("<name>", create_<name>());`。

#### Scenario: 正常插件复制与注册表生成
- **WHEN** 以 `echo: /src/ohos`（目录含 `Index.ets` 与子目录文件）调用 `write_ohos_ffi_plugins`
- **THEN** `<entry_ets>/plugins/echo/Index.ets` 与子目录文件存在且内容一致，`<entry_ets>/ffi/plugins.ets` 含 `import create_echo from "../plugins/echo/Index";` 与 `registerFfiProvider("echo", create_echo());`

#### Scenario: 空列表生成默认注册表
- **WHEN** 以空元数据列表调用
- **THEN** `<entry_ets>/ffi/plugins.ets` 内容为注释行加 `export {};`，旧 `<entry_ets>/plugins/` 内容被清理

### Requirement: CLI 写入 OHOS FFI 运行时模板并注册插件
OHOS 构建 SHALL 始终写入 `ffi_registry.ets`、`ManganisFfiPlugin.ets` 与默认 `plugins.ets` 到 `<entry_ets>/ffi/`，并在 `EntryAbility.ets` 中注册 `ManganisFfiPlugin`：`import { ManganisFfiPlugin } from '../ffi/ManganisFfiPlugin'` 与 `new LazyPlugin(() => new ManganisFfiPlugin())` 恰好一次，同时以 `import '../ffi/plugins';` 副作用导入生成模块以触发 provider 注册。

#### Scenario: EntryAbility 注册 ManganisFfiPlugin
- **WHEN** 检查 OHOS EntryAbility 模板与 `ffi/plugins.ets` 默认内容
- **THEN** 模板含指定 import、`import '../ffi/plugins';` 且 `new LazyPlugin(() => new ManganisFfiPlugin())` 出现一次；`ffi/plugins.ets` 为注释加 `export {};`

### Requirement: ArkTS `ohos.ffi` 提供商注册表
生成工程 SHALL 包含 `ffi_registry.ets`：导出 `FfiPluginProvider` 接口、`registerFfiProvider`、`invokeFfiProvider`；重复注册抛出含 `Duplicate ohos.ffi provider` 的错误，未注册插件抛出含 `No ohos.ffi provider registered` 的错误。

#### Scenario: 注册表模板内容
- **WHEN** 检查 `ffi_registry.ets`
- **THEN** 包含 `registerFfiProvider`、`invokeFfiProvider`、`Duplicate ohos.ffi provider` 与 `No ohos.ffi provider registered`

#### Scenario: 默认无插件工程生成合法占位
- **WHEN** 没有插件声明时构建 OHOS 应用
- **THEN** `ffi/plugins.ets` 为注释加 `export {};`，`ManganisFfiPlugin` 仍被 EntryAbility 注册，`ffi_registry.ets` 含未注册插件错误文案（ArkTS 编译与运行由真机任务验证）

### Requirement: ArkTS `ManganisFfiPlugin` bridge 插件
`ManganisFfiPlugin.ets` SHALL 继承 `AsyncPluginBase`，`id = "ohos.ffi"`，`requires` 含 `"ability"`；`invokeAsync(action, request, context)` SHALL 仅接受 `request.typeName === "std.string"`，按首个 `.` 拆分 `<plugin>.<method>`（非法时抛出含 `Invalid ohos.ffi action` 与 `expected '<plugin>.<method>'` 的错误），用 `JSON.parse` 将 Rust `json_string_array` 生成的 JSON 字符串数组解析为 `string[]` 并校验数组与元素类型（非法时抛出含 `Invalid ohos.ffi arguments` 的错误），调用 `invokeFfiProvider` 并返回 `{ typeName: "std.string", value: result }`。

#### Scenario: bridge 插件模板内容
- **WHEN** 检查 `ManganisFfiPlugin.ets`
- **THEN** 包含 `id = "ohos.ffi"`、`"std.string"`、`JSON.parse(request.value as string)`、`invokeFfiProvider`、`Invalid ohos.ffi arguments`、`Invalid ohos.ffi action` 与 `expected '<plugin>.<method>'`

### Requirement: 桌面 OHOS bridge 注册 ManganisFfiBridgePlugin 并安装异步 invoker
OHOS 桌面 `setup_ohos_runtime` SHALL 注册 `ManganisFfiBridgePlugin`（`AsyncBridge`，`ID = "ohos.ffi"`，`REQUIRED_CONTEXTS = [Ability]`）并安装 FFI invoker（支持 Ability 重建刷新）。invoker SHALL 将 `(plugin, method)` 拼为 `<plugin>.<method>` action，返回调用 `bridge.call_async::<ManganisFfiBridgePlugin, String, String>(action, args_json, BridgeCallOptions::default()).await` 的 `Send` future；SHALL NOT 在主线程 `block_on` 等待该 future（Dioxus 回调运行在 N-API 主线程，阻塞会死锁 TSFN 回调）；bridge 访问或调用失败 SHALL 返回含 action 的明确错误。

#### Scenario: 异步调用成功且 action 拼接
- **WHEN** 以记录闭包构造 invoker（返回 `async { Ok("ok") }`）安装，并等待 `invoke_plugin_method("echo", "echo", &["hi"])`
- **THEN** 闭包收到 action `"echo.echo"` 与 argsJson `["hi"]`，结果解析为 `Ok("ok")`

#### Scenario: bridge 调用失败显式返回
- **WHEN** 注入闭包返回 `Err("boom")`
- **THEN** 等待 `invoke_plugin_method` 得到 `Err("boom")`，不 panic、不阻塞

#### Scenario: 调用契约禁止主线程阻塞
- **WHEN** 检查 `install_ohos_ffi_invoker` 与生成宏方法
- **THEN** 生成方法为 `async fn` 且使用 `.await` 调用 `invoke_plugin_method`，`ffi_ohos.rs` 的 OHOS 路径不出现 `block_on`

### Requirement: 非 OHOS 平台 FFI 声明为 no-op 且示例端到端可验证
示例 crate `examples/ohos/ohos-ffi-demo` SHALL 在 host 目标上可编译且 FFI 声明不产生可执行代码；在 OHOS 上 SHALL 在异步任务中调用 `Echo::new()` 与 `echo("ping").await`（异步任务不阻塞主线程）并以 `asset!("/assets/hello.txt")` 经 `dioxus_asset_resolver::read_asset_bytes`（ResourceManager rawfile / debug override）读取资产，结果经 hilog 标签 `DioxusFfiSelfCheck` 输出（失败输出错误不 panic）。示例 OHOS 入口 SHALL 注册 `ohos.ffi` Rust bridge 插件并安装 `manganis::ohos` 异步 invoker（不阻塞主线程），使 `Echo::new()`/`ensure_available()` 可用。其 `src/ohos/Index.ets` SHALL 作为插件 `echo` 默认导出工厂实现 `echo` 方法并拒绝未知方法。构建产物 SHALL 含 `entry_ets/plugins/echo/Index.ets`、`entry_ets/ffi/plugins.ets` 注册项与 rawfile 资产；真机结论 SHALL 记入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`。

#### Scenario: host 构建不依赖 OHOS 运行时
- **WHEN** 在 host 目标执行 `cargo check -p ohos-ffi-demo`
- **THEN** 命令成功（exit 0），包含 `#[manganis::ffi("/src/ohos")] extern "ArkTS"` 的 crate 编译通过且不引用 `manganis::ohos` 运行时代码

#### Scenario: OHOS 构建产物含插件与资产
- **WHEN** 以 `dx build --platform ohos` 构建 `ohos-ffi-demo`
- **THEN** 生成 `entry_ets/ffi/{ManganisFfiPlugin.ets,ffi_registry.ets,plugins.ets}`（`plugins.ets` 含 `registerFfiProvider("echo", create_echo());`）、`entry_ets/plugins/echo/Index.ets` 与 rawfile 下的 `assets/hello-*.txt`

#### Scenario: 真机自检与手动记录
- **WHEN** 在真机运行构建后的 `ohos-ffi-demo`
- **THEN** hilog 出现 `DioxusFfiSelfCheck` 且包含 `ffi=echo:ping` 与 `asset_bytes=14`，结果（设备型号、日期、日志摘录）记入 `notes/manual-tests-ohos.md`；若出现 `ffi_err=` 则如实记录失败原因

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

### Requirement: FFI 生成模块名按插件唯一化
`#[manganis::ffi]` 宏生成的模块名 SHALL 基于插件名与源路径的 hash 唯一化（OHOS 前缀 `__ffi_ohos_`，Android 前缀 `__ffi_android_`，Darwin 前缀 `__ffi_darwin_`），同一模块中多个不同插件块不再产生重复模块定义错误（E0428）。

#### Scenario: 不同插件生成不同模块名
- **WHEN** 解析两个不同插件名或不同源路径的 FFI 声明并生成代码
- **THEN** 生成的模块名均以 `__ffi_ohos_` 开头且彼此不同
- **AND** 相同输入重复生成得到相同模块名
- **AND** 模块名后缀与 `__OHOS_PLUGIN_METADATA` 的 plugin hash 一致

#### Scenario: OHOS 生成器仍仅限 OHOS 目标
- **WHEN** 生成 OHOS FFI 代码
- **THEN** `cfg (target_env = "ohos")` 出现次数仍为 2
- **AND** 生成代码不含 host 平台 token

### Requirement: manganis-core 移除零消费方 Platform::Ohos
`manganis-core::ffi` SHALL 移除无生产消费方的 `Platform::Ohos` 变体，并更新 `PlatformFlags::all()` 为 `0b000111`、`mobile()` 为 `0b000011`；`OhosPluginMetadata` 与 `SymbolData::OhosPlugin` SHALL 保留。

#### Scenario: 平台掩码与变体一致
- **WHEN** 调用 `PlatformFlags::all()` 与 `PlatformFlags::mobile()`
- **THEN** 原始值分别为 `0b000111` 与 `0b000011`
- **AND** `Platform` 枚举不再包含 `Ohos` 变体
