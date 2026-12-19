# Design: ohos-adaptation-fixes-p3 — 资源 FFI 与热重载功能补齐

## Context

本 phase 对应 roadmap `ohos-adaptation-fixes-master` 的 Phase 3（`openspec/changes/ohos-adaptation-fixes-master/roadmap.md` Phase Details），补齐检视报告 `review-report/ohos-adaptation-gap-audit.md` §3 的 manganis OHOS FFI 导出缺口与 §4 的 `dx serve` hotpatch OHOS 支持缺口，覆盖 5 条 Success Criteria。动机见 `proposal.md`。

前置 phase 已交付：

- p1：`packages/desktop/src/launch_ohos.rs` 中的可刷新 `OHOS_APP: RefreshableSlot<OpenHarmonyApp>`、`ohos_app()`、`ensure_bridge_plugin!`、`setup_ohos_runtime` 插件注册链；`OpenHarmonyApp: Clone + Send + Sync`，提供 `bridge()`、`registered_plugin::<P>()`、`with_active_bridge_session`。
- p2：`ohos_deploy.rs` 的 OHOS hdc/BFTP 工具函数（`ohos_hdc_target_args`、`ensure_hdc_success`、`ohos_bftpd_process_running`、`ohos_ps_output_is_error`、`ohos_bftpd_start_confirmed`、`ohos_asset_push_outcome`）与 `builder.rs` 中既有 `OHOS_BFTPD_PORT`/`ensure_ohos_bftpd`/`ensure_ohos_sandbox_dir`、`copy_file_to_ohos_tmp`。

本 phase 事实基线（源码核实）：

- `deps-tauri3`（工作区外，不修改）：`BridgePlugin`（`type Mode`、`const ID`、`const REQUIRED_CONTEXTS`）、`AsyncBridge`、`BridgeContextRequirement`、`BridgeCallOptions::default()`、`BridgeRuntime::call_async::<P, Request, Response>(action, request, options)`（必须从 worker 线程调用，内部 TSFN 到 ArkTS 主线程；主线程 `block_on` 等待会死锁）、`call_sync`（需要 NAPI `Env`，Dioxus 用户回调不可得）。`plugin-statusbar` 文档同样禁止在 N-API 主线程回调内 `block_on` bridge future。tao `run_loop` 回调与 Dioxus 用户代码运行在 N-API 主线程。
- OHOS 无 tokio runtime（memory: `ohos-launch-no-tokio-runtime`）：运行时只使用 `std::thread`、`futures::executor::block_on`（仅 host 测试驱动已就绪 future）或 `futures-timer`；主线程禁止 `block_on` 等待 bridge。
- `manganis-core/src/ffi.rs`：`AndroidArtifactMetadata::new`/`SwiftPackageMetadata::new` 接收 `&'static str` 并在内部调用 `ConstStr::new`；`ConstStr` 无 `From<&str>`。`PlatformFlags` 有 `new()`、`with_platform(Platform)`、`supports`、`all() = 0b000111`、`mobile() = 0b000011`；`PlatformIdentifiers { android, ios, macos }`。`manganis-core/src/lib.rs` 已含 `mod ffi; pub use ffi::*;`。
- `manganis/src/macro_helpers.rs` 已有 `serialize_symbol_data(&SymbolData) -> ConstVec<u8, 4096>`（padded 到 4096）、`serialize_to_const_with_max_padded::<4096>`、`copy_bytes`；`ManganisVersion::New` 的缓冲区大小为 4096（`packages/cli/src/build/assets.rs:66`）。
- `manganis-macro/src/linker.rs` 的 `generate_link_section_inner(item, hash, prefix, serialize_fn, copy_bytes_fn, buffer_type)` 以 `prefix + hash` 作为导出符号名（实际符号形如 `__ASSETS__<16位hex>`），输出模块级 `#[used] static __LINK_SECTION: &'static [u8] = { ... }`。
- CLI：`BundleFormat`（`packages/cli/src/platform.rs`，`#[non_exhaustive]`）变体为 `Web, MacOS, Windows, Linux, Server, Ios, Android, Ohos`；`LinkerFlavor`（`packages/cli/src/cli/link.rs`）derive `Debug, Serialize, Deserialize, PartialEq, Clone`；`BuildRequest::bundle_identifier(&self) -> String`（`request.rs`），`Request` 字段 `workspace/config/crate_package/crate_target/profile/release/bundle/triple/device_name` 等为 `pub(crate)`。
- `packages/cli/src/build/patch.rs`：`create_undefined_symbol_stub` 顶部已有架构 match（`Aarch64`、`Wasm32`、`X86_64`，其余返回 `PatchError::UnsupportedPlatform(triple.to_string())`），其后计算 arch 并调用 `anchor_instruction_bytes(object::Architecture)`；`main_sentinel` 位于 `:1646`；`create_native_jump_table` 位于 `:403`；`patch.rs` 目前仅有顶层 `#[test] fn bindgen_symbol_catch`（`:1485`），无 `mod tests`。
- `packages/cli/src/build/link.rs`：Thin 链接的 Gnu 参数分支在 `thin_link_args` 内（约 `:433`），Fat 链接自定义导出参数在 `run_fat_link`（约 `:994-1012`）；`compile_workspace_hotpatch` 内有 `expect` 调用需改为 `?` 传播 `PatchError`。
- `packages/devtools/src/lib.rs`：`apply_changes`、`try_apply_changes`、`connect_subsecond`（`unsafe { subsecond::apply_patch(jumptable).unwrap() }`）、`connect_at`（URL 带 `aslr_reference`、`build_id`、`pid`）、`serve_subsecond_with_args`（`unsafe { subsecond::apply_patch(jumptable).unwrap() }; tx.unbounded_send(()).unwrap();`，`feature = "serve"`）。
- `packages/subsecond/subsecond/src/lib.rs` 的 `apply_patch` 目前以 `main` 符号计算 ASLR 偏移并 `unwrap` 符号查找；`libloading` 0.8.x 的 `Library::get` 为 `unsafe fn` 返回 `Result<Symbol<T>, Error>`，`Symbol::try_as_raw_ptr(self)` 消费 `self` 返回 `Option<*mut c_void>`。
- `packages/cli/src/serve/runner.rs` 的 `HOTPATCH_UNSUPPORTED_OHOS`（`:34`）、`validate_hotpatch_support`（`:38`）、`applied_hot_reload_changes`（`:851`）与既有 UT（`:1507-1551`）；`serve/mod.rs` 已对 `PatchError` 走 `Starting full rebuild: {err}` 全量重建分支。
- 跨 phase 约束：OHOS cfg 使用 `cfg(target_env = "ohos")`；禁止 `OnceLock` 缓存 Ability 会话全局句柄；平台无 API 时显式 `Err`；§9 不可判定项仅记录；所有新行为 host UT，真机项写入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`。

## Goals / Non-Goals

Goals:

- 为 `manganis` 增加 OHOS 平台模型、`OhosPluginMetadata`、`SymbolData::OhosPlugin`、可刷新异步 invoker 与 JSON 参数序列化。
- `#[manganis::ffi]` 支持 `extern "ArkTS"` 声明，OHOS 生成异步方法调用与 metadata link section，非 OHOS 为 no-op。
- `dx` 提取 OHOS 插件 metadata、生成 `entry_ets/plugins/<name>` 与 `ffi/plugins.ets`、始终写入 `ffi_registry.ets`/`ManganisFfiPlugin.ets`/默认 `plugins.ets`，EntryAbility 注册 `ManganisFfiPlugin`。
- 桌面 `setup_ohos_runtime` 注册 `ManganisFfiBridgePlugin` 并安装可刷新异步 invoker；提供端到端示例 `ohos-ffi-demo`。
- OHOS 支持 `--hot-patch`：门控矩阵、subsecond/CLI anchor 符号、链接导出、设备 staging、serve 全量重建 fallback、热重载库路径规范化。
- devtools/desktop 补丁应用失败不 panic、不伪造成功 toast。

Non-Goals:

- 不修改 `deps-tauri3/**`、`asset-resolver`、`manganis-core/src/lib.rs`（已 re-export）与 `roadmap.md`。
- 不新增外部依赖（`manganis` 手写 JSON 转义；proc-macro 不引入 trybuild；测试驱动不新增 futures 依赖）。
- 不实现同步 `call_sync` FFI 路径（无 NAPI `Env`）；不承诺 host 上验证 ArkTS 模板编译（由真机 manual-tests 验证）。
- 不支持 Riscv64 等未列入 `Aarch64`/`X86_64` 的 OHOS 热补丁架构（显式 `UnsupportedPlatform`）。
- 不改动 hotpatch 协议、jump table 格式与 ArkTS bridge 协议字段。

## Decisions

### D1 OHOS 平台模型与插件元数据（`packages/manganis/manganis-core/src/ffi.rs`, `packages/manganis/manganis/src/lib.rs`）

- `Platform` 追加 `Ohos`（索引 3，`#[repr(u8)]` 顺序在第 4 位），`PlatformFlags::all()` 改为 `0b001111`，`PlatformFlags::mobile()` 改为 `0b001011`（Android + iOS + OHOS）；`PlatformIdentifiers` 追加 `pub ohos: Option<ConstStr>`，默认 `None`。
- 新增：

  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, SerializeConst, Serialize, Deserialize)]
  pub struct OhosPluginMetadata {
      pub plugin_name: ConstStr,
      pub source_path: ConstStr,
  }

  impl OhosPluginMetadata {
      pub const fn new(plugin_name: &'static str, source_path: &'static str) -> Self {
          Self {
              plugin_name: ConstStr::new(plugin_name),
              source_path: ConstStr::new(source_path),
          }
      }
  }
  ```

  `ConstStr` 无 `From<&str>`，故沿用 `AndroidArtifactMetadata::new` 的 `&'static str` + `ConstStr::new` 模式。
- `SymbolData` 追加 `OhosPlugin(OhosPluginMetadata)`（`#[non_exhaustive]` 已有；CBOR 按名匹配，枚举顺序不参与语义）。
- `manganis::ohos` 与 `manganis` 根均 `pub use manganis_core::OhosPluginMetadata;`。
- `source_path` 语义：宏生成完整字符串 `concat!(env!("CARGO_MANIFEST_DIR"), "/", "<attr路径>")`；CLI 直接 `PathBuf::from(meta.source_path.as_str())`，不再拼 workspace 或 manifest 目录。
- `ffi.rs` 末尾新建 `#[cfg(test)] mod tests`（原文件 124 行无测试模块），测试 flags、metadata const 构造与 `SymbolData` 匹配。

### D2 运行时异步 invoker 与 JSON 序列化（`packages/manganis/manganis/src/ohos.rs`, `packages/manganis/manganis/src/lib.rs`）

- `manganis/src/lib.rs` 增加 `pub mod ohos;` 与 `pub use manganis_core::OhosPluginMetadata;`（`macro_helpers` 保持现有导出）。
- `ohos.rs` imports：`std::{future::Future, pin::Pin, sync::{Arc, RwLock}}`。类型与全局槽：

  ```rust
  pub type FfiInvoker = dyn Fn(
          &str,
          &str,
          &str,
      ) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>>
      + Send
      + Sync;

  static INVOKER: RwLock<Option<Arc<FfiInvoker>>> = RwLock::new(None);
  ```

  使用 `RwLock` 而非 `OnceLock`，Ability 重建后可覆盖（跨 phase 约束）。
- API：
  - `pub fn set_invoker(invoker: Arc<FfiInvoker>)`（覆盖旧值；中毒锁用 `unwrap_or_else(|e| e.into_inner())`）。
  - `pub fn clear_invoker()`；`pub fn is_available() -> bool`。
  - `pub fn ensure_available() -> Result<(), String>`：未注册返回 `Err("manganis OHOS FFI invoker is not available; call `install_ohos_ffi_invoker` from the desktop runtime".to_string())`（含 `not available`）。
  - `pub async fn invoke_plugin_method(plugin: &str, method: &str, args: &[String]) -> Result<String, String>`：读锁取出 `Option<Arc<FfiInvoker>>` clone 后立即释放锁，再 `(invoker)(plugin, method, &json_string_array(args)).await`；未注册返回与 `ensure_available` 相同的 `Err`。不 panic、不在内部 `block_on`。
- 调用契约（rustdoc）：返回值必须由调用方 `.await`；用户代码运行在 N-API 主线程，禁止对其 `block_on`（bridge 的 TSFN 回调在主线程，阻塞会死锁）。`#[manganis::ffi]` ArkTS 方法因此生成为 `async fn`。
- JSON：
  - `pub fn json_escape(input: &str) -> String`：转义 `"`、`\`、`\n`、`\r`、`\t`、`\u{08}`→`\b`、`\u{0c}`→`\f`，其他 `< 0x20` 控制字符输出 `format!("\\u{:04X}", c as u32)`（大写十六进制，如 `0x1F` → `\u001F`）；非 ASCII 原样保留。
  - `pub fn json_string_array(args: &[String]) -> String`：`[` + 逗号连接 `"` + escaped + `"` + `]`；空数组为 `[]`。
- `metadata` 子模块（`pub mod metadata`，始终编译）：

  ```rust
  pub type OhosPluginMetadataBuffer = crate::macro_helpers::const_serialize::ConstVec<u8, 4096>;

  pub const fn serialize_ohos_plugin_metadata(
      meta: &OhosPluginMetadata,
  ) -> OhosPluginMetadataBuffer {
      crate::macro_helpers::serialize_symbol_data(&manganis_core::SymbolData::OhosPlugin(*meta))
  }
  ```

  `serialize_symbol_data` 已 pad 到 4096，与 CLI `ManganisVersion::New` 期望一致。
- `pub mod macro_helpers;` 已有 `copy_bytes`（用于 link section 复制 `ConstVec` 数据）；`ohos.rs` 不引入 `futures` 依赖。
- 测试：新建 `#[cfg(test)] mod tests;` 指向 `src/ohos/tests.rs`。测试使用全局串行锁（`static TEST_LOCK: Mutex<()>`）避免 `INVOKER` 并发干扰；helper `build_ffi_invoker<F, Fut>(call: F) -> Arc<FfiInvoker>`（`F: Fn(String, String) -> Fut + Send + Sync + 'static`，`Fut: Future<Output = Result<String, String>> + Send + 'static`）；`install_ffi_invoker_with(call)` 调 `set_invoker`。使用 `futures::executor::block_on`（仅 host 测试，驱动已就绪 future）或手写 `poll` 驱动 pending future（`struct PendingThenReady` + `impl Future`，共享 `Arc<Mutex<Option<Result<String, String>>>>`，配 `std::task::Waker::noop()` 或 `impl Wake` 的 waker）；测试结束调用 `clear_invoker()` 避免污染其他测试。

### D3 ArkTS 宏解析、异步代码生成与 metadata link section（`packages/manganis/manganis-macro/src/ffi.rs`, `packages/manganis/manganis-macro/src/ffi/ohos.rs`, `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs`, `packages/manganis/manganis-macro/src/lib.rs`）

- `ffi.rs`：`ForeignAbi` 追加 `ArkTs`；ABI 字符串 `"ArkTS"` 映射 `ArkTs`，其余保持既有解析；`generate()` 分派 `generate_ohos`。保留既有 Swift/Kotlin 行为。
- 新模块 `ffi/ohos.rs`（`ffi.rs` 中声明 `mod ohos;` 与 `#[cfg(test)] #[path = "ffi/ohos/tests.rs"] mod ohos_tests;`，文件路径 `src/ffi/ohos.rs` + `src/ffi/ohos/tests.rs`）。解析与校验：
  - 输入 `extern "ArkTS" { pub type T; pub fn name(this: &T, arg: &str ...) -> String; ... }`。
  - 首个 `pub type` 名为插件名：`to_lowercase()` 后须匹配 `[a-z][a-z0-9_]*`（ASCII），否则 `syn::Error` 文案 `Invalid ArkTS plugin name: {name}`；无 type 时插件名 `"plugin"`。`Echo` → `echo` 合法；`pub type _Echo;` → `_echo` 非法；`pub type Café;` → `café` 非法。
  - 参数类型仅 `String`/`&str`，否则 `Unsupported ArkTS argument type: {ty}`；返回类型仅 `String` 或 `()`，否则 `Unsupported ArkTS return type: {ty}`。
  - receiver 仅允许 `this: &T`（`T` 必须为已声明 type），否则 `Unknown receiver type: {T}`；receiver 必须在第一参数。
  - 顶层声明不支持 `self`；全部声明生成到 `__ffi_ohos` 模块。
- 生成结构（全部 `#[cfg(target_env = "ohos")]` 门控，非 OHOS 无任何调用/引用）：

  ```rust
  #[cfg(target_env = "ohos")]
  pub use __ffi_ohos::*;

  #[cfg(target_env = "ohos")]
  mod __ffi_ohos {
      #![allow(unused_imports, dead_code, non_snake_case)]
      use manganis::ohos::invoke_plugin_method;

      const __OHOS_PLUGIN_METADATA: manganis::ohos::OhosPluginMetadata =
          manganis::ohos::OhosPluginMetadata::new(
              "echo",
              concat!(env!("CARGO_MANIFEST_DIR"), "/", "/src/ohos"),
          );

      pub struct Echo;

      impl Echo {
          pub fn new() -> Result<Self, String> {
              manganis::ohos::ensure_available()?;
              Ok(Self)
          }

          pub async fn echo(&self, message: &str) -> Result<String, String> {
              let args: Vec<String> = vec![message.to_string()];
              invoke_plugin_method("echo", "echo", &args).await
          }
      }

      pub async fn ping() -> Result<String, String> {
          let args: Vec<String> = vec![];
          invoke_plugin_method("echo", "ping", &args).await
      }

      // link section：引用 __OHOS_PLUGIN_METADATA
      // #[used] static __LINK_SECTION: &'static [u8] = ...
  }
  ```

  `()` 返回声明生成 `invoke_plugin_method("echo", "reset", &args).await?; Ok(())`。`Echo::new()` 保持同步（不等待 bridge，仅检查 invoker 已注册）。
- metadata link section：模块级 `const __OHOS_PLUGIN_METADATA` 定义后，调用 `crate::linker::generate_link_section_inner` 生成导出项，传入 item token `quote! { __OHOS_PLUGIN_METADATA }`、hash（由 `plugin_name` 与 `source_path` 内容计算，沿用既有 hash/prefix 规则）、prefix `"__ASSETS__"`、序列化函数 `quote! { manganis::ohos::metadata::serialize_ohos_plugin_metadata }`、copy 函数 `quote! { manganis::macro_helpers::copy_bytes }`、`buffer_type`（与资产/其他 metadata 相同）。`generate_link_section_inner` 接受任意 item token，内部生成 `#[used] static __LINK_SECTION: &'static [u8] = { ... serialize_fn(&#item) ... }`，故 `const` 项可被直接引用。实际导出符号名为 `__ASSETS__{:016x}`（prefix + hash）。
- `lib.rs` 文档更新（`:230-245`）：补充 `#[manganis::ffi("<source_path>")] extern "ArkTS" { ... }` 示例、插件名规则、生成方法为 `async` 且必须在运行时 `.await`（不得在主线程 `block_on`）、`source_path` 为相对 crate manifest 的目录并在编译期展开为绝对路径。
- 测试 `ffi/ohos/tests.rs`：内部函数 `parse_arkts_and_generate(tokens) -> Result<TokenStream, syn::Error>` 供测试直接调用；断言 token 字符串（`to_string()`）包含/不包含精确片段，错误断言 `err.to_string()` 含指定文案。测试不依赖 `target_env = "ohos"` 编译目标。

### D4 CLI 提取 OHOS 插件元数据（`packages/cli/src/build/assets.rs`, `packages/cli/src/opt/mod.rs`）

- `AppManifest`（`opt/mod.rs`）追加 `#[serde(default)] pub ohos_plugins: Vec<OhosPluginMetadata>`；`new()` 初始化为 `Vec::new()`。
- `extract_symbols_from_file`（`assets.rs`）匹配 `SymbolData::OhosPlugin(meta)`：加入 `ohos_plugins: Vec<OhosPluginMetadata>` 并在函数返回处写入 `manifest.ohos_plugins = ohos_plugins;`（沿用 Android/Swift metadata 的收集方式；`SymbolData` 的 `_` 分支不再吞掉 OHOS 元数据）。
- OHOS 构建不因 `skip_assets` 或缺少其他平台需求而跳过该提取；`needs_ohos_plugins = self.bundle == BundleFormat::Ohos` 控制 OHOS 插件写盘（见 D6）。
- 测试：`opt/mod.rs` 或 `assets.rs` 的测试模块中验证 `AppManifest` JSON 往返（`ohos_plugins` 序列化为 `[{"plugin_name":"echo","source_path":"/src/ohos"}]`）以及旧 JSON 缺失字段时反序列化为空；`assets.rs` 覆盖 `ManganisVersion::New` 对 `SymbolData::OhosPlugin` 的 serialize/deserialize 往返（`bytes.len() == 4096`，字段相等）。

### D5 CLI OHOS FFI 规划、校验与注册表生成（`packages/cli/src/build/ohos_ffi.rs`, `packages/cli/src/build/ohos_ffi/tests.rs`）

- 新模块 `packages/cli/src/build/ohos_ffi.rs`（`build/mod.rs` 声明 `pub(crate) mod ohos_ffi;`），测试模块 `ohos_ffi/tests.rs`。
- 纯函数与类型：
  - `pub(crate) fn is_valid_ohos_plugin_name(name: &str) -> bool`：非空、首字符 `a-z`、其余 `a-z0-9_`。
  - `pub(crate) struct OhosFfiPluginPlan { pub name: String, pub source_dir: PathBuf }`。
  - `pub(crate) fn plan_ohos_plugins(metas: &[OhosPluginMetadata]) -> Result<Vec<OhosFfiPluginPlan>>`：
    - 非法名返回 `Err(anyhow!("Invalid OHOS FFI plugin name '{name}': expected [a-z][a-z0-9_]*"))`。
    - 同名同 `source_path` 保序去重；同名不同 `source_path` 返回 `Err(anyhow!("OHOS FFI plugin '{name}' has conflicting source paths: '{}' vs '{}'", first, current))`（含 `conflicting source paths` 与两路径）。
    - `source_path` 直接 `PathBuf::from(meta.source_path.as_str())`。
  - `pub(crate) fn render_ffi_plugins_ets(plans: &[OhosFfiPluginPlan]) -> String`：
    - 空：`"// Generated by dx. Do not edit.\nexport {};\n"`。
    - 非空：首行注释 + `import { registerFfiProvider } from "./ffi_registry";` + 每插件 `import create_<name> from "../plugins/<name>/Index";` + `registerFfiProvider("<name>", create_<name>());`（按 plans 顺序，换行分隔）。
  - `pub(crate) fn write_ohos_ffi_plugins(entry_ets: &Path, metas: &[OhosPluginMetadata]) -> Result<()>`：
    1. `plan_ohos_plugins(metas)?`。
    2. 校验每个 `source_dir`：`!source_dir.is_dir()` → `Err` 含插件名与路径（`OHOS FFI plugin '{name}' source directory does not exist: {path}`）；`!source_dir.join("Index.ets").is_file()` → `Err` 含插件名、`Index.ets` 与路径。
    3. 清理并重建 `entry_ets/plugins`（存在则 `remove_dir_all`，随后 `create_dir_all`）。
    4. 递归复制每个 `source_dir` 到 `entry_ets/plugins/<name>`（`copy_ohos_plugin_dir` 保留目录结构、文件内容覆盖）。
    5. `create_dir_all(entry_ets/ffi)` 后写 `entry_ets/ffi/plugins.ets` 为 `render_ffi_plugins_ets(&plans)`。
- 测试用临时目录 helper（`std::env::temp_dir().join(format!("dx-ohos-ffi-{}-{name}", std::process::id()))`，每个测试独立名，结尾清理）覆盖纯函数与文件系统行为。

### D6 CLI 生成工程模板与 EntryAbility 注册（`packages/cli/assets/ohos/ffi/*`, `packages/cli/assets/ohos/gen/**/EntryAbility.ets.hbs`, `packages/cli/src/build/request.rs`）

- 新模板（`include_str!` 嵌入 `ohos_ffi.rs` 或 `request.rs` 常量）：
  - `packages/cli/assets/ohos/ffi/ffi_registry.ets`：导出 `FfiPluginProvider` 接口（与 plugins.ets/Index.ets 一致的方法形状）、`registerFfiProvider(plugin: string, provider: FfiPluginProvider)`（重复注册抛 `new Error(\`Duplicate ohos.ffi provider for plugin '${plugin}'\`)`）、`invokeFfiProvider(plugin: string, method: string, args: string[]): string`（未注册抛 `new Error(\`No ohos.ffi provider registered for plugin '${plugin}'\`)`）。
  - `packages/cli/assets/ohos/ffi/ManganisFfiPlugin.ets`：`extends AsyncPluginBase`（import 路径沿用工程其他 ArkTS bridge 插件模板的约定）；`id = "ohos.ffi"`；`requires: BridgeContextRequirement[] = ["ability"]`；`invokeAsync(action: string, request: StringCallRequest, context: PluginContext): Promise<StringCallResponse>`：校验 `request.typeName === "std.string"`（否则抛 `Invalid ohos.ffi request type`），以 `action.indexOf(".")` 拆分 `<plugin>.<method>`（`dot <= 0 || dot === action.length - 1` 时抛 `Invalid ohos.ffi action '${action}': expected '<plugin>.<method>'`），用 `JSON.parse(request.value as string)` 解析 Rust `json_string_array` 生成的 JSON 字符串数组并校验元素为 string（否则抛 `Invalid ohos.ffi arguments`），调用 `invokeFfiProvider(plugin, method, args)`，返回 `{ typeName: "std.string", value: result }`。
  - `packages/cli/assets/ohos/ffi/plugins.ets`：默认内容同 `render_ffi_plugins_ets(&[])`（`// Generated by dx. Do not edit.\nexport {};\n`）。
- `EntryAbility.ets.hbs` 追加（保持模板现有缩进与导入区）：`import { ManganisFfiPlugin } from '../ffi/ManganisFfiPlugin';`、副作用导入 `import '../ffi/plugins';`（触发生成的 provider 注册模块求值）与插件链中的 `new LazyPlugin(() => new ManganisFfiPlugin()),`（恰好一次）。
- `request.rs`：
  - `build_ohos_app_dir` 无条件写 `ffi/ffi_registry.ets`、`ffi/ManganisFfiPlugin.ets` 与默认 `ffi/plugins.ets` 到 `<app_dir>/entry/src/main/ets/ffi/`（覆盖写模板；后续 `write_ohos_ffi_plugins` 重写 `plugins.ets`）。
  - `needs_ohos_plugins`/`write_ohos_plugins`：`let needs_ohos_plugins = self.bundle == BundleFormat::Ohos;` 在资产/元数据收集阶段携带；`write_ffi_plugins` 的 OHOS 分支执行 `let entry_ets = self.ohos_entry_dir().join("src/main/ets"); super::ohos_ffi::write_ohos_ffi_plugins(&entry_ets, &artifacts.assets.ohos_plugins)?;`。
- 模板常量测试（`request.rs` 测试或 `ohos_ffi/tests.rs`）校验模板文本包含指定 import、`LazyPlugin` 调用恰好一次、`id = "ohos.ffi"`、`Invalid ohos.ffi action`、`Duplicate ohos.ffi provider`、`No ohos.ffi provider registered`。

### D7 桌面 OHOS bridge 插件与异步 invoker 安装（`packages/desktop/src/ffi_ohos.rs`, `launch_ohos.rs`, `lib.rs`, `Cargo.toml`）

- 新文件 `packages/desktop/src/ffi_ohos.rs`：
  - `pub(crate) const OHOS_FFI_BRIDGE_PLUGIN_ID: &str = "ohos.ffi";`
  - `pub(crate) struct ManganisFfiBridgePlugin;` 实现 `BridgePlugin`：`type Mode = AsyncBridge; const ID: &'static str = OHOS_FFI_BRIDGE_PLUGIN_ID; const REQUIRED_CONTEXTS: &'static [BridgeContextRequirement] = &[BridgeContextRequirement::Ability];`。Request/Response 均按 `String` 处理（`std.string`）。
  - `pub(crate) fn ffi_bridge_action(plugin: &str, method: &str) -> String { format!("{plugin}.{method}") }`。
  - `pub(crate) fn install_ohos_ffi_invoker(app: OpenHarmonyApp)`：构造 `Arc::new(move |plugin: &str, method: &str, args_json: &str| { let action = ffi_bridge_action(plugin, method); let args_json = args_json.to_string(); let app = app.clone(); Box::pin(async move { let bridge = app.bridge().map_err(|e| format!("ohos.ffi bridge unavailable for '{action}': {e}"))?; bridge.call_async::<ManganisFfiBridgePlugin, String, String>(action.clone(), args_json, BridgeCallOptions::default()).await.map_err(|e| format!("ohos.ffi bridge call '{action}' failed: {e}")) }) as Pin<Box<dyn Future<Output = Result<String, String>> + Send>> })` 并调用 `manganis::ohos::set_invoker(invoker)`。
    - 闭包不调用 `block_on`；返回的 future 在 N-API 主线程被 poll 时 `call_async` 发送 TSFN 后返回 `Pending`，主线程不阻塞。
    - 错误路径不 panic；`app.bridge()` 失败与 `call_async` 失败均带 action 文本。
    - 使用 `OpenHarmonyApp: Clone + Send + Sync`（p1）与全局可刷新 `manganis::ohos::set_invoker`，Ability 重建后再次调用 `install_ohos_ffi_invoker` 刷新（不使用 `OnceLock`）。
  - host 测试 helper：`build_ohos_ffi_invoker<F, Fut>(call: F) -> Arc<manganis::ohos::FfiInvoker>`（`F: Fn(String, String) -> Fut + Send + Sync + 'static`，`Fut: Future<Output = Result<String, String>> + Send + 'static`）与 `install_ffi_invoker_with(call)`，供测试验证 action 拼接、argsJson 透传、失败返回与非阻塞（pending）future。测试串行化全局 invoker（`Mutex`）并在结束时 `clear_invoker()`。
- `launch_ohos.rs`（追加 hook）：`setup_ohos_runtime` 插件注册链中注册 `ManganisFfiBridgePlugin`（`ensure_bridge_plugin!` 或既有 `register_plugin` 方式，与 Statusbar 等并列）；注册完成后调用 `install_ohos_ffi_invoker(ohos_app())`。不改 p1 的 `OHOS_APP`/`ohos_app()`/`setup_ohos_runtime` 签名。
- `packages/desktop/src/lib.rs`：声明 `mod ffi_ohos;`。`ffi_ohos.rs` 中 OHOS 依赖 import（`dioxus_tauri_bridge` 等）与 `ManganisFfiBridgePlugin`/`install_ohos_ffi_invoker` 以 `#[cfg(target_env = "ohos")]` 门控，pure helper（`ffi_bridge_action`、`build_ohos_ffi_invoker`、测试）始终编译，保证 host UT 可运行。
- `packages/desktop/Cargo.toml`：`[target.'cfg(target_env = "ohos")'.dependencies]` 与 `[dev-dependencies]` 增加 `manganis = { workspace = true }`。

### D8 示例 `examples/ohos/ohos-ffi-demo`（`examples/ohos/ohos-ffi-demo/**`, 根 `Cargo.toml`）

- 根 `Cargo.toml` 的 `[workspace] members` 追加 `"examples/ohos/ohos-ffi-demo"`。
- 新 crate `examples/ohos/ohos-ffi-demo/Cargo.toml`：`name = "ohos-ffi-demo"`，`[lib] crate-type = ["cdylib"]`，依赖 `manganis = { workspace = true }`、沿用 `hello-ohos` 的 OHOS 依赖（`napi = "1.2"`、`log`、`ohos-hilog-binding`、build.rs 与 ability 路径配置）；OHOS 依赖放在 `[target.'cfg(target_env = "ohos")'.dependencies]`，并包含 `dioxus-asset-resolver`（`features = ["native"]`）与 `openharmony-ability-plugin-resource` 用于通过 ResourceManager 读取 rawfile 资产；host 检查可编译。
- `src/lib.rs`：

  ```rust
  #[manganis::ffi("/src/ohos")]
  extern "ArkTS" {
      pub type Echo;
      pub fn echo(this: &Echo, message: &str) -> String;
  }

  #[cfg(target_env = "ohos")]
  pub async fn self_check() -> Result<String, String> {
      let echo = Echo::new()?;
      let ffi = echo.echo("ping").await?;
      let asset = manganis::asset!("/assets/hello.txt");
      let bytes = dioxus_asset_resolver::read_asset_bytes(&asset)
          .await
          .map_err(|e| e.to_string())?;
      Ok(format!("ffi={ffi} asset_bytes={}", bytes.len()))
  }
  ```

  - `asset!("/assets/hello.txt")` 经 `dioxus_asset_resolver::read_asset_bytes`（OHOS 上走 ResourceManager rawfile / debug override）读取长度 14（内容 `hello-ohos-ffi`），入口先 `app.register_plugin(ResourceBridgePlugin::new())`、注册本地 `ohos.ffi` `BridgePlugin`（`AsyncBridge`，`ID = "ohos.ffi"`，`REQUIRED_CONTEXTS = [Ability]`）并安装 `manganis::ohos::set_invoker`（异步 `bridge.call_async` 调用、不阻塞，参考 D7），再安装 `dioxus_asset_resolver::native::set_ohos_resource_manager_provider`（closure 调用 `app.resource_manager()`）；OHOS 入口通过 `std::thread::spawn` + `futures::executor::block_on(self_check())`（worker 线程，非 N-API 主线程）执行自检，成功 `log::info!("DioxusFfiSelfCheck {result}")`（即 `ffi=echo:ping asset_bytes=14`），失败 `log::error!("DioxusFfiSelfCheck ffi_err={err}")` 不 panic；host 下 FFI 声明为 no-op，`self_check` 由 cfg 门控，仅保证 `cargo check -p ohos-ffi-demo` 通过。**禁止**在 N-API 主线程 `block_on`。
- `src/ohos/Index.ets`：默认导出工厂 `createEcho: FfiPluginProvider = { invoke(method: string, args: string[]): string { if (method === "echo") return \`echo:\${args[0]}\`; throw new Error(\`Unsupported echo method '\${method}'\`); } }; export default () => createEcho;`（与 `ffi_registry.ets` 的 `FfiPluginProvider` 形状和 `plugins.ets` 的 `create_echo()` 对应）。
- `assets/hello.txt`：内容 `hello-ohos-ffi`（14 字节，无末尾换行）。
- 构建与真机验证项写入 manual-tests（见 D14 与 Test Design）。

### D9 devtools 补丁应用失败不 panic（`packages/devtools/src/lib.rs`）

- 新增纯函数与日志常量：

  ```rust
  pub(crate) const APPLY_PATCH_FAILED_LOG: &str = "Failed to apply hot-patch";

  pub(crate) fn apply_patch_result_logged(
      result: Result<(), subsecond::PatchError>,
  ) -> bool {
      match result {
          Ok(()) => true,
          Err(err) => {
              tracing::error!("{APPLY_PATCH_FAILED_LOG}: {err}");
              false
          }
      }
  }
  ```

- `connect_subsecond`：`unsafe { subsecond::apply_patch(jumptable) }` 结果传给 `apply_patch_result_logged`，替换 `.unwrap()`；失败只记录错误并返回（不 panic）。
- `serve_subsecond_with_args`（feature `serve`）：同样替换 `unsafe { subsecond::apply_patch(jumptable).unwrap() }`；仅当 `apply_patch_result_logged(...)` 返回 `true` 时 `let _ = tx.unbounded_send(());`（失败不发送成功信号）；移除 `tx.unbounded_send(()).unwrap()` 的 panic 路径（改 `let _ =`）。
- `connect_at` 保持连接 URL 携带 `aslr_reference={}&build_id={}&pid={}` 不变（OHOS 上 `aslr_reference` 由 subsecond `aslr_reference()` 返回 anchor 地址，见 D11）。
- 测试：`apply_patch_result_logged(Ok(())) == true`、`apply_patch_result_logged(Err(PatchError::AnchorLookup { ... })) == false`；`serve_subsecond_with_args` 失败路径通过 `apply_patch_result_logged` 返回值保证不发送信号；静态检查 `connect_subsecond` 与 `serve_subsecond_with_args` 中不存在 `apply_patch(...).unwrap()`。`apply_changes` 保留旧签名与行为（`try_apply_changes(...).unwrap()` 不变），desktop 改用 `try_apply_changes`。

### D10 桌面热补丁状态与 toast（`packages/desktop/src/hot_reload.rs`, `packages/desktop/src/app.rs`）

- `hot_reload.rs` 新增：

  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub(crate) enum PatchStatus { None, Succeeded, Failed(String) }

  pub(crate) fn patch_status(
      jump_table_present: bool,
      apply_error: Option<&str>,
  ) -> PatchStatus {
      match (jump_table_present, apply_error) {
          (_, Some(err)) => PatchStatus::Failed(err.to_string()),
          (true, None) => PatchStatus::Succeeded,
          (false, None) => PatchStatus::None,
      }
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub(crate) struct PatchToast {
      pub title: &'static str,
      pub message: String,
      pub level: &'static str,
  }

  pub(crate) fn patch_toast(status: &PatchStatus, build_id_matches: bool) -> Option<PatchToast> {
      match status {
          PatchStatus::Failed(err) => Some(PatchToast {
              title: "Hot-patch failed",
              message: err.clone(),
              level: "error",
          }),
          PatchStatus::Succeeded if build_id_matches => Some(PatchToast {
              title: "Hot-patch success!",
              message: "The hot-patch was applied successfully".to_string(),
              level: "success",
          }),
          _ => None,
      }
  }
  ```

  `apply_error = Some(e)` 优先于 `jump_table_present`（无跳转表但 apply 报错仍为 `Failed`；跳转表存在但 apply 失败仍为 `Failed`）。`Failed` toast 不论 `build_id_matches` 都显示。
- `app.rs` `handle_hot_reload_msg`（`:489`）：不再调用 `apply_changes`；对含 `jump_table` 的消息调用 `dioxus_devtools::try_apply_changes(&webview.dom, &hr_msg)` 并收集 `Result` 错误字符串（`err.to_string()`）；按 `patch_status(has_jump_table, apply_error.as_deref())` 与消息 `for_build_id` 是否匹配当前 build id 调用 `patch_toast` 决定通知；`Failed` 时额外 `tracing::error!`；无 `jump_table` 的纯模板热重载保持 `patch_status(false, None) == None`、无补丁 toast。`dioxus_devtools::try_apply_changes` 保持现有公开 API（返回 `Result<(), _>`），不修改 devtools 的 `apply_changes` 行为。

### D11 subsecond OHOS anchor（`packages/subsecond/subsecond/src/lib.rs`）

- 新增：

  ```rust
  pub const OHOS_ANCHOR_SYMBOL: &str = "__dioxus_subsecond_anchor";

  #[cfg(target_env = "ohos")]
  #[no_mangle]
  pub extern "C" fn __dioxus_subsecond_anchor() {}
  ```

- 纯函数：
  - `pub(crate) fn anchor_symbol_for(is_ohos: bool) -> &'static [u8]`：`if is_ohos { b"__dioxus_subsecond_anchor" } else { b"main" }`（不含 nul，libloading 内部追加 nul；错误文案用 `String::from_utf8_lossy(symbol)`）。
  - `pub(crate) fn aslr_reference_for(is_ohos: bool, anchor_addr: usize, main_addr: usize) -> usize`：`if is_ohos { anchor_addr } else { main_addr }`；wasm 返回 0 的既有分支保留在 `aslr_reference()` 外层（`#[cfg(target_arch = "wasm32")]` 优先，不调用该 helper）。
  - `aslr_reference()` 现有实现改为：按平台符号（`anchor_symbol_for(is_ohos)`）解析当前库中 anchor 与 main 地址后调用 `aslr_reference_for(...)`；OHOS 取 anchor 地址；符号缺失返回 0（保持既有 API 签名，不在 `aslr_reference()` 中 panic）。
  - `pub(crate) fn anchor_offset(runtime: usize, link_time: usize) -> Result<usize, crate::PatchError>`：`link_time == 0 || runtime < link_time` → `Err(PatchError::InvalidAnchor { runtime, link_time })`；否则 `runtime.checked_sub(link_time).ok_or(...InvalidAnchor...)`。
  - `pub(crate) fn resolve_anchor_with<F>(symbol: &[u8], lookup: F) -> Result<*const std::ffi::c_void, PatchError> where F: FnOnce() -> Result<*const std::ffi::c_void, String>`：`lookup().map_err(|reason| PatchError::AnchorLookup { symbol: String::from_utf8_lossy(symbol).into_owned(), reason })`。
- `apply_patch` 改造：
  - 确定 `is_ohos = cfg!(target_env = "ohos")`；`let symbol = anchor_symbol_for(is_ohos);`。
  - 通过 `resolve_anchor_with(symbol, || { let anchor = unsafe { lib.get::<*const ()>(symbol) }.map_err(|e| format!("{e}"))?; anchor.try_as_raw_ptr().ok_or_else(|| "symbol handle has no raw pointer".to_string()) })` 解析 anchor 地址（`lib` 为当前加载的库句柄；`Symbol::try_as_raw_ptr(self)` 消费 `Symbol`，返回 `Option<*mut c_void>` 转 `*const c_void`）。
  - 偏移计算用 `anchor_offset(runtime_anchor_addr, link_time_anchor_addr)?` 替代裸减法；链接时地址取自补丁文件的 anchor 符号值。
  - OHOS 补丁中若 anchor 符号缺失返回 `AnchorLookup`，不 panic。
- `PatchError` 新增变体（`thiserror` 文案精确）：

  ```rust
  #[error("Failed to resolve anchor symbol '{symbol}': {reason}")]
  AnchorLookup { symbol: String, reason: String },
  #[error("Invalid patch anchor address: runtime {runtime:#x} < link-time {link_time:#x}")]
  InvalidAnchor { runtime: usize, link_time: usize },
  ```

- 测试：`subsecond` 测试模块（若已有则追加；无则新建 `#[cfg(test)] mod tests`）覆盖 `anchor_symbol_for` 两分支、`anchor_offset` 成功/相等/非法两例（含 `to_string()` 精确文案）、`aslr_reference_for` 两分支、`resolve_anchor_with` 的 `Err` 与 `Ok`（含 `AnchorLookup` 精确显示文本）。不依赖真实 `libloading` 符号查找，确保 host 可测。

### D12 CLI patch anchor、sentinel、stub 与偏移错误（`packages/cli/src/build/patch.rs`）

- `PatchError` 新增 `#[error("Failed to stage hot-patch on device: {0}")] DeviceStaging(String)`（由 `build/mod.rs` 重导出，供 `serve`/`desktop` 使用）。
- `main_sentinel(triple: &Triple) -> &'static str`：

  ```rust
  let env = Environment::from_triple(triple); // 既有判断方式
  if env == Environment::Ohos { return crate::build::patch::OHOS_ANCHOR_SYMBOL; } // 先判 OHOS
  if matches!(triple.operating_system, OperatingSystem::Darwin(_) | OperatingSystem::IOS(_)) {
      return "_main";
  }
  "main"
  ```

  `pub(crate) const OHOS_ANCHOR_SYMBOL: &str = "__dioxus_subsecond_anchor";`（与 subsecond 常量同值；CLI 不依赖 subsecond 运行时 crate）。
- `pub(crate) fn resolve_aslr_offset(aslr_reference: Option<u64>, sentinel_addr: Option<u64>, sentinel: &str) -> Result<u64, PatchError>`（纯函数）：
  - `sentinel_addr == None` → `Err(PatchError::InvalidModule(format!("failed to find '{sentinel}' symbol in patch")))`。
  - `aslr_reference == None` 时返回 `sentinel_addr`（保留既有行为）；`Some(reference)` 且 `reference < sentinel_addr` → `Err(PatchError::InvalidModule(format!("ASLR reference is less than the {sentinel} symbol address: {reference:x} < {sentinel_addr:x}")))`；成功返回 `reference - sentinel_addr`。
  - `create_native_jump_table` 中查找 `main_sentinel(triple)` 的错误文案改为 `format!("failed to find '{sentinel}' symbol in patch")` 并使用 `resolve_aslr_offset`，不使用裸 `unwrap`/`expect`。
- `pub(crate) fn anchor_instruction_bytes(arch: object::Architecture) -> Option<&'static [u8]>`：
  - `Aarch64` → `Some(&[0xC0, 0x03, 0x5F, 0xD6])`（`ret`）
  - `X86_64` → `Some(&[0xC3])`（`ret`）
  - 其他 → `None`
- `create_undefined_symbol_stub`（`:852`）：顶部架构 match 保持现有行为（`Aarch64`/`Wasm32`/`X86_64` 通过，其余 `Err(PatchError::UnsupportedPlatform(triple.to_string()))`，因此 `riscv64-unknown-linux-ohos` 返回 `UnsupportedPlatform`）。对 OHOS 目标（`Environment::Ohos`）：
  - 用已计算出的 `object_arch: object::Architecture` 调用 `anchor_instruction_bytes(object_arch)`；`None` → `Err(PatchError::InvalidModule(format!("unsupported architecture for OHOS hot-patch anchor: {}", triple)))`。
  - 在 `.text` 段追加该 `RET` 字节并记录其偏移；
  - `obj.add_symbol(object::write::Symbol { name: OHOS_ANCHOR_SYMBOL.as_bytes().into(), value: offset, size: bytes.len() as u64, kind: object::SymbolKind::Text, scope: object::SymbolScope::Linkage, weak: true, section: object::write::SymbolSection::Section(text_section), flags: object::SymbolFlags::None })`；
  - 非 OHOS 目标不添加该符号。
- `compile_workspace_hotpatch`（`build/link.rs:132`）：将待传播的 `.expect(...)` 改为 `?`（`PatchError` 通过既有 `crate::Error`/`anyhow` `From` 传播）；不改变成功路径。
- 测试：`patch.rs` 末尾新建 `#[cfg(test)] mod tests`（与顶层 `bindgen_symbol_catch` 共存）；测试 sentinel 矩阵、`resolve_aslr_offset` 三例、`anchor_instruction_bytes` 四例（Aarch64/X86_64/`Riscv64`/`Wasm32`）、OHOS triple 生成 stub 并解析 object 验证 weak RET 符号与非 OHOS 无该符号、`riscv64-unknown-linux-ohos` 返回 `UnsupportedPlatform`。构造 `Triple` 用 `str::parse::<Triple>()`；解析 object 用 `object::File::parse` 收集 symbols。

### D13 CLI 链接导出、serve 门控、staging、fallback 与热重载路径（`packages/cli/src/build/link.rs`, `packages/cli/src/serve/runner.rs`, `packages/cli/src/serve/mod.rs`, `packages/cli/src/build/ohos_deploy.rs`, `packages/cli/src/build/builder.rs`, `packages/cli/src/cli/hotpatch.rs`）

- 链接导出（`build/link.rs`）：
  - `pub(crate) fn thin_gnu_export_args(is_ohos: bool) -> Vec<String>`：`if is_ohos { vec!["-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor".to_string()] } else { Vec::new() }`。
  - `pub(crate) fn fat_link_export_args(flavor: &LinkerFlavor, is_ohos: bool) -> Vec<String>`：
    - `Gnu` → `["-Wl,--export-dynamic-symbol,main"]` +（OHOS 时）`"-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor"`；
    - `Darwin` → `["-Wl,-exported_symbol,_main"]`；
    - `Msvc` → `["/HIGHENTROPYVA:NO","/EXPORT:main"]`；
    - `WasmLld | Unsupported` → `[]`。
    - `LinkerFlavor` 有 `PartialEq` 无 `Copy`，helper 接收 `&LinkerFlavor`；用 `matches!` 覆盖全部变体（编译器强制无通配）。
  - `thin_link_args` 的 `LinkerFlavor::Gnu` 分支末尾 `out_args.extend(thin_gnu_export_args(self.is_ohos_target()))`（`is_ohos_target` 由 `self.triple` 的 `Environment::Ohos` 判断）；`run_fat_link` 的自定义参数 match 改为 `args.extend(fat_link_export_args(&self.linker_flavor(), is_ohos))`，保留 `LinkerFlavor::Gnu` 的 `--whole-archive` 逻辑。
- serve 门控（`serve/runner.rs`）：
  - 删除 `HOTPATCH_UNSUPPORTED_OHOS` 常量与拒绝分支。
  - `pub(crate) fn hotpatch_target_supported(bundle: BundleFormat) -> bool`：穷举 match 全部 8 个变体（`#[non_exhaustive]` 在 crate 内可穷举；无 `_` 分支）均 `true`：`BundleFormat::Web | MacOS | Windows | Linux | Server | Ios | Android | Ohos => true`。
  - `validate_hotpatch_support(bundle, enabled)`：`if enabled && !hotpatch_target_supported(bundle) { bail!("Hot-patching is not supported for the {bundle:?} target") } else { Ok(()) }`。
  - `hot_reload_lib_path(&Path) -> PathBuf`：`if path.is_absolute() { path.to_path_buf() } else { Path::new("/").join(path) }`；`applied_hot_reload_changes`（`:851`）中 `lib.lib` 规范化行替换为 `hot_reload_lib_path(Path::new(&lib.lib))`（保留 `jump_table.lib` 其他处理不变）。
  - 更新/替换既有 UT（`:1507-1551`）：`validate_hotpatch_support(BundleFormat::Ohos, true).is_ok()`；遍历全部 8 变体断言 `hotpatch_target_supported` 为 true；`(Ohos, false)` 与 `(其他, true)` 为 Ok。
- 设备 staging（`ohos_deploy.rs`）：
  - 将 `OHOS_BFTPD_PORT`（`builder.rs:35`，`9021`）、`ensure_ohos_bftpd`（`:1165`）、`ensure_ohos_sandbox_dir`（`:1232`）下沉为 `ohos_deploy.rs` 中的 `pub(crate)` 自由函数（行为与日志不变；p2 既有函数与 UT 保持；`builder.rs` 改为 `use super::ohos_deploy::{...}`）。
  - 新增 `pub(crate) fn ohos_staged_patch_target(name: &str) -> String`：`format!("/data/storage/el2/base/files/dx/{name}")`（返回沙箱绝对路径字符串）。
  - 新增 `pub(crate) fn stage_ohos_file_to_sandbox(hdc: &Hdc, device: Option<&str>, application_id: &str, source: &Path, bundled_name: &Path) -> Result<String>`：使用既有 `ohos_hdc_target_args`/`ensure_hdc_success`/`ensure_ohos_bftpd`/`ensure_ohos_sandbox_dir`/`copy_file_to_ohos_tmp` 等把 `source` 推送为 `ohos_staged_patch_target(file_name)`；`bundled_name.file_name()` 为空时报错；返回沙箱绝对路径。
- `builder.rs` staging 分支：
  - `hotpatch`（`:867`）中 OHOS 资产分支（Thin 热补丁资产清单）使用目标 `to` 路径调用 `stage_ohos_file_to_sandbox`；patch `.so` 分支以 `new.file_name()` 作为 bundled name 调用 staging，失败映射 `PatchError::DeviceStaging(format!("Failed to stage OHOS hot-patch {}: {e}", new.display()))`；成功后写入 `jump_table.lib = staged`。
  - `cli/hotpatch.rs::run` OHOS 分支：在编译 patch 后调用 `stage_ohos_file_to_sandbox(&hdc, request.device_name.as_deref(), &request.bundle_identifier(), &patch_exe, Path::new(name))`（`bundle_identifier()` 返回 `String`，无 `?`；`device_name`/`bundle` 为 `pub(crate)` 无需新增访问器），失败返回 `PatchError::DeviceStaging(format!("Failed to stage OHOS hot-patch {}: {e}", patch_exe.display()))`。
- fallback（`serve/mod.rs`）：
  - 新增：

    ```rust
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum HotpatchFailureAction { FullRebuild, Fail }

    pub(crate) const HOTPATCH_FULL_REBUILD_LOG: &str = "Starting full rebuild:";

    pub(crate) fn hotpatch_failure_decision(err: &anyhow::Error) -> HotpatchFailureAction {
        if err.chain().any(|e| e.downcast_ref::<crate::build::PatchError>().is_some()) {
            HotpatchFailureAction::FullRebuild
        } else {
            HotpatchFailureAction::Fail
        }
    }

    pub(crate) fn hotpatch_failure_message(err: &anyhow::Error) -> String {
        format!("{HOTPATCH_FULL_REBUILD_LOG} {err}")
    }
    ```

    serve 既有 PatchError fallback 分支改为依据 `hotpatch_failure_decision` 选择全量重建并记录 `hotpatch_failure_message`（保持现有成功路径不变）。`PatchError` 包装在 `anyhow::Error` 中可通过 `chain().any(downcast_ref)` 检测。
  - 测试：`hotpatch_failure_decision(anyhow!(DeviceStaging("Failed to stage OHOS hot-patch /tmp/libfoo-patch.so: hdc failed"))) == FullRebuild`，`hotpatch_failure_message` 含 `Starting full rebuild:` 与错误详情；`anyhow!("other")` 为 `Fail`。

### D14 文件范围、依赖与 p1/p2 追加式 hook 清单

- 新增文件：
  - `packages/manganis/manganis/src/ohos.rs`、`packages/manganis/manganis/src/ohos/tests.rs`
  - `packages/manganis/manganis-macro/src/ffi/ohos.rs`、`packages/manganis/manganis-macro/src/ffi/ohos/tests.rs`
  - `packages/cli/src/build/ohos_ffi.rs`、`packages/cli/src/build/ohos_ffi/tests.rs`
  - `packages/cli/assets/ohos/ffi/ffi_registry.ets`、`ManganisFfiPlugin.ets`、`plugins.ets`
  - `packages/desktop/src/ffi_ohos.rs`
  - `examples/ohos/ohos-ffi-demo/{Cargo.toml,src/lib.rs,src/ohos/Index.ets,assets/hello.txt}`（以及沿用 hello-ohos 的 OHOS ability 配置）
- 修改文件：
  - `packages/manganis/manganis-core/src/ffi.rs`（D1）
  - `packages/manganis/manganis/src/lib.rs`（D2）
  - `packages/manganis/manganis-macro/src/ffi.rs`、`packages/manganis/manganis-macro/src/lib.rs`（D3；`lib.rs` 仅文档）
  - `packages/cli/src/opt/mod.rs`、`packages/cli/src/build/assets.rs`（D4）
  - `packages/cli/src/build/mod.rs`（声明 `ohos_ffi`）
  - `packages/cli/src/build/request.rs`、`packages/cli/assets/ohos/gen/**/EntryAbility.ets.hbs`（D6）
  - `packages/desktop/src/launch_ohos.rs`、`packages/desktop/src/lib.rs`、`packages/desktop/Cargo.toml`（D7）
  - 根 `Cargo.toml`（D8 members）
  - `packages/devtools/src/lib.rs`（D9）
  - `packages/desktop/src/hot_reload.rs`、`packages/desktop/src/app.rs`（D10）
  - `packages/subsecond/subsecond/src/lib.rs`（D11）
  - `packages/cli/src/build/patch.rs`（D12）
  - `packages/cli/src/build/link.rs`、`packages/cli/src/serve/runner.rs`、`packages/cli/src/serve/mod.rs`、`packages/cli/src/build/ohos_deploy.rs`、`packages/cli/src/build/builder.rs`、`packages/cli/src/cli/hotpatch.rs`（D13）
- p1/p2 已交付文件的追加式 hook（只追加/替换指定函数体，不改既有签名与语义）：
  - `launch_ohos.rs`：注册 `ManganisFfiBridgePlugin` 并调用 `install_ohos_ffi_invoker(ohos_app())`（D7）。
  - `app.rs`：`handle_hot_reload_msg` 改用 `try_apply_changes`/`patch_status`/`patch_toast`（D10）。
  - `desktop/Cargo.toml`：增加 workspace `manganis` 依赖（D7）。
  - `request.rs`：`needs_ohos_plugins`、`write_ffi_plugins` OHOS 分支、`build_ohos_app_dir` 写入 `ffi/` 模板（D6）。
  - `builder.rs`：`hotpatch` OHOS staging 分支与 `OHOS_BFTPD_PORT`/`ensure_ohos_bftpd`/`ensure_ohos_sandbox_dir` 迁出到 `ohos_deploy.rs`（D13；p2 UT 保持）。
  - `ohos_deploy.rs`：追加共享 staging 函数（D13；p2 既有函数不改）。
  - `EntryAbility.ets.hbs`：追加 `ManganisFfiPlugin` import 与 `LazyPlugin` 注册（D6）。
  - `manganis-macro/src/lib.rs`：更新 `#[ffi]` 文档（D3）。
- 明确不修改：
  - `asset-resolver`（已有 OHOS 读取与 debug override 路径直接复用）。
  - `manganis-core/src/lib.rs`（已 `mod ffi; pub use ffi::*;`，无需变更）。
  - `deps-tauri3/**`（仅使用现有 `BridgePlugin`/`AsyncBridge`/`BridgeCallOptions` 等公开契约；如需改动应走 companion repo，本设计避免）。
  - `openspec/changes/ohos-adaptation-fixes-master/roadmap.md`（范围清单同步由 PM/用户处理）。

## Risks / Trade-offs

- **异步公开 API**：`#[manganis::ffi]` ArkTS 方法生成 `async fn`，调用方必须 `.await`；这是全新平台能力（此前 OHOS 无生成代码），无既有 OHOS 调用方需要迁移。若调用方误在主线程 `block_on` 该 future，会阻塞 N-API 主线程导致 bridge TSFN 回调无法执行而死锁——通过宏文档、`ohos.rs` rustdoc、示例（worker 线程自检）与静态测试（生成代码为 `async fn` 且无 `block_on`）约束。
- **桌面 invoker 刷新**：`set_invoker` 可覆盖槽位；Ability 重建后由 `setup_ohos_runtime`/注册流程重新调用 `install_ohos_ffi_invoker`。若重建期间存在在途调用，旧 invoker 持有的旧 `OpenHarmonyApp` 句柄在 bridge 缺失时返回显式错误，不 panic。
- **`source_path` 绝对路径**：编译期 `CARGO_MANIFEST_DIR` 决定路径，跨机器预编译依赖可能指向不存在的目录；`write_ohos_ffi_plugins` 对缺失目录/`Index.ets` 返回含插件名与路径的错误（显式失败而非静默跳过）。同 crate 构建不受影响。
- **真机不可判定项**：OHOS 上 `dlopen` 沙箱 `.so`、bridge TSFN 回调、`ManganisFfiPlugin`/`plugins.ets` ArkTS 编译与 `asset!` 读取等无法由 host UT 判定；本设计只保证 host 可断言行为与生成产物，真机结论全部写入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`，失败时如实记录并降级为全量重建。
- **Riscv64/Wasm32 OHOS**：`create_undefined_symbol_stub` 对 Riscv64 等返回 `UnsupportedPlatform`（既有顶部 match 行为），Wasm32 通过顶部 match 但 `anchor_instruction_bytes` 返回 `None` → `InvalidModule`；这些属于显式不支持路径，不实现回退。
- **模板内容测试**：ArkTS 类型检查不在 host 进行，模板测试只能断言关键文本；ArkTS 编译依赖真机构建步骤。
- **全局 RWLock**：每次 FFI 调用一次读锁 clone；开销可忽略。测试需串行化全局 invoker，避免并发污染。
- **`fat_link_export_args` 的 Gnu 分支行为**：Gnu+OHOS 同时导出 `main` 与 anchor；保留 `main` 以保证既有 subsecond 路径与外部工具兼容。

## 记录的决策与非代码项

- roadmap `openspec/changes/ohos-adaptation-fixes-master/roadmap.md` 未修改；Phase 3 预估文件清单未覆盖本设计新增的 `ohos/tests.rs`、`ffi/ohos/tests.rs`、`ohos_ffi/tests.rs`、`ffi_registry.ets`/`ManganisFfiPlugin.ets`/`plugins.ets`、`ffi_ohos.rs` 与示例文件，范围同步由 PM/用户处理。
- 所有真机验证（`ohos-ffi-demo` 构建与自检、hotpatch smoke 成功/降级）写入工作区外 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`，不作为本仓产物提交。
- `deps-tauri3` 为工作区外目录，本设计不修改；引用路径仅作上下文。
- 安全约束：`D:\xuqiu\dioxus-ohos\signing\` 为私钥与加密密码，仅本地调试，不提交/不外发；`.mcp.json`、`.cargo/config.toml` 含个人绝对路径，不提交；仅本地改动，不执行 push。
- OHOS 无 tokio：运行时与测试不依赖 tokio，future 由 `futures`/`futures-timer` 或手写 poll 驱动；主线程不 `block_on` bridge。
- 文档更新项：`manganis-macro/src/lib.rs` 的 `#[ffi]` 文档补充 ArkTS 与异步契约；`manganis::ohos` rustdoc 说明 invoker 刷新与非阻塞要求；`devtools::apply_patch_result_logged` 的日志文案常量。
- 保留 `devtools::apply_changes` 旧签名与行为（`try_apply_changes(...).unwrap()`），仅 desktop 改用 `try_apply_changes`；`serve_subsecond_with_args` 失败不发送成功信号（`let _ = tx.unbounded_send(())`）。
- `ManganisVersion::New` 缓冲区为 4096 字节；`hello.txt` 内容为 `hello-ohos-ffi`（14 字节，无末尾换行）；示例自检输出 `ffi=echo:ping asset_bytes=14`。

## 文件粒度规划

| 文件 | 类型 | 变更内容 | 相关决策 |
|---|---|---|---|
| `packages/manganis/manganis-core/src/ffi.rs` | 修改 | `Platform::Ohos`/flags/identifiers、`OhosPluginMetadata`、`SymbolData::OhosPlugin`、`mod tests` | D1 |
| `packages/manganis/manganis/src/lib.rs` | 修改 | `pub mod ohos;`、`pub use OhosPluginMetadata` | D2 |
| `packages/manganis/manganis/src/ohos.rs` | 新增 | async invoker、JSON 序列化、`metadata` 子模块、`mod tests` 声明 | D2 |
| `packages/manganis/manganis/src/ohos/tests.rs` | 新增 | invoker/JSON/metadata 单测、pending future helper | D2 |
| `packages/manganis/manganis-macro/src/ffi.rs` | 修改 | `ForeignAbi::ArkTs`、`generate_ohos` 分派、`mod ohos` 声明 | D3 |
| `packages/manganis/manganis-macro/src/ffi/ohos.rs` | 新增 | ArkTS 解析校验、异步代码生成、metadata link section | D3 |
| `packages/manganis/manganis-macro/src/ffi/ohos/tests.rs` | 新增 | 宏生成/错误文案单测 | D3 |
| `packages/manganis/manganis-macro/src/lib.rs` | 修改（文档） | `#[ffi]` ArkTS 文档与异步契约 | D3 |
| `packages/cli/src/opt/mod.rs` | 修改 | `AppManifest.ohos_plugins`（`#[serde(default)]`）与往返测试 | D4 |
| `packages/cli/src/build/assets.rs` | 修改 | 提取 `OhosPlugin`、4096 padded 往返测试 | D4 |
| `packages/cli/src/build/mod.rs` | 修改 | 声明 `pub(crate) mod ohos_ffi;` | D5 |
| `packages/cli/src/build/ohos_ffi.rs` | 新增 | 插件名校验/规划/复制/注册表模板/写盘 | D5 |
| `packages/cli/src/build/ohos_ffi/tests.rs` | 新增 | 纯函数与临时目录写盘单测 | D5 |
| `packages/cli/src/build/request.rs` | 修改 | `needs_ohos_plugins`、`write_ohos_ffi_plugins` 调用、模板写入与模板内容测试 | D6 |
| `packages/cli/assets/ohos/ffi/ffi_registry.ets` | 新增 | ArkTS provider 注册表 | D6 |
| `packages/cli/assets/ohos/ffi/ManganisFfiPlugin.ets` | 新增 | ArkTS `ohos.ffi` bridge 插件 | D6 |
| `packages/cli/assets/ohos/ffi/plugins.ets` | 新增 | 默认插件注册表占位 | D6 |
| `packages/cli/assets/ohos/gen/**/EntryAbility.ets.hbs` | 修改 | 注册 `ManganisFfiPlugin` | D6 |
| `packages/desktop/src/ffi_ohos.rs` | 新增 | `ManganisFfiBridgePlugin`、异步 invoker、host 测试 helper 与单测 | D7 |
| `packages/desktop/src/launch_ohos.rs` | 修改（hook） | 注册 bridge 插件并安装 invoker | D7 |
| `packages/desktop/src/lib.rs` | 修改 | 声明 `mod ffi_ohos` | D7 |
| `packages/desktop/Cargo.toml` | 修改 | OHOS target 与 dev 依赖 `manganis` | D7 |
| 根 `Cargo.toml` | 修改 | members 追加 `examples/ohos/ohos-ffi-demo` | D8 |
| `examples/ohos/ohos-ffi-demo/Cargo.toml` | 新增 | cdylib crate、OHOS 依赖 | D8 |
| `examples/ohos/ohos-ffi-demo/src/lib.rs` | 新增 | FFI 声明、`asset!` 自检、OHOS/非 OHOS 分支 | D8 |
| `examples/ohos/ohos-ffi-demo/src/ohos/Index.ets` | 新增 | `echo` 插件 provider 默认导出 | D8 |
| `examples/ohos/ohos-ffi-demo/assets/hello.txt` | 新增 | 内容 `hello-ohos-ffi`（14 字节） | D8 |
| `packages/devtools/src/lib.rs` | 修改 | `apply_patch_result_logged`，`connect_subsecond`/`serve_subsecond_with_args` 非 panic | D9 |
| `packages/desktop/src/hot_reload.rs` | 修改 | `PatchStatus`/`patch_status`/`PatchToast`/`patch_toast` 与单测 | D10 |
| `packages/desktop/src/app.rs` | 修改（hook） | `handle_hot_reload_msg` 用 `try_apply_changes` 与状态/toast | D10 |
| `packages/subsecond/subsecond/src/lib.rs` | 修改 | anchor 符号、`anchor_symbol_for`/`aslr_reference_for`/`anchor_offset`/`resolve_anchor_with`、`PatchError` 变体、`apply_patch` 与单测 | D11 |
| `packages/cli/src/build/patch.rs` | 修改 | `DeviceStaging`、`main_sentinel` OHOS、`resolve_aslr_offset`、`anchor_instruction_bytes`、OHOS weak stub、`create_native_jump_table` 与 `mod tests` | D12 |
| `packages/cli/src/build/link.rs` | 修改 | `thin_gnu_export_args`/`fat_link_export_args`、thin/fat 接入、`compile_workspace_hotpatch` 传播错误与单测 | D13 |
| `packages/cli/src/serve/runner.rs` | 修改 | 删除 `HOTPATCH_UNSUPPORTED_OHOS`、`hotpatch_target_supported`/`validate_hotpatch_support`、`hot_reload_lib_path`、更新 UT | D13 |
| `packages/cli/src/serve/mod.rs` | 修改 | `hotpatch_failure_decision`/`hotpatch_failure_message` 与单测、fallback 接入 | D13 |
| `packages/cli/src/build/ohos_deploy.rs` | 修改（hook） | 下沉 `OHOS_BFTPD_PORT`/`ensure_ohos_bftpd`/`ensure_ohos_sandbox_dir`、`ohos_staged_patch_target`、`stage_ohos_file_to_sandbox` | D13 |
| `packages/cli/src/build/builder.rs` | 修改（hook） | OHOS 资产与 patch `.so` staging、`jump_table.lib` 赋值 | D13 |
| `packages/cli/src/cli/hotpatch.rs` | 修改 | OHOS patch `.so` staging 与 `DeviceStaging` 映射 | D13 |

## Test Design

### 测试策略

- 所有 host 可判定行为用 crate 内 `#[cfg(test)] mod tests` 单测覆盖，与实现同文件或同目录；宏测试直接调用内部生成函数并断言 token 字符串与错误文案，不引入 trybuild。
- 测试先于实现：tasks.md 中每组先写测试任务（预期失败）、再实现、再运行组内测试与 clippy。
- 无 tokio：async 测试使用 `futures::executor::block_on`（仅驱动已就绪 future）或手写 `poll` + `Waker`（pending future）；全局 invoker 测试用进程内 `Mutex` 串行化并在结尾清理。
- CLI 文件系统测试使用 `std::env::temp_dir()` 唯一目录（含 `process::id()` 与测试名），不依赖新 dev-dependency。
- 构建门控：`cargo check -p ohos-ffi-demo`、`cargo test` 列出的 crate；真机/OHOS 构建项仅手工执行并记录到 `notes/manual-tests-ohos.md`。
- 增量覆盖率：对各新模块（`manganis::ohos`、`ffi/ohos.rs`、`ohos_ffi.rs`、`ffi_ohos.rs`、`patch.rs` 新 helper、`runner.rs` 新 helper、`hot_reload.rs` 新函数、`subsecond` anchor helper）跑 `cargo llvm-cov` 增量行覆盖率不低于 80%（门控见 tasks.md 末组）。
- 静态契约测试：宏 token 与模板文本断言作为 ArkTS 模板无法 host 编译的补充；不可由 host 判定的项在映射表中标注 `真机手册`。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---|---|---|---|
| manganis: OHOS flags 与移动平台集合 | `ohos_platform_flags_and_mobile_set` | 单元测试 | `PlatformFlags::all() == 0b001111`；`PlatformFlags::mobile() == 0b001011`；`mobile().supports(Ohos)` 为 true、`supports(Macos)` 为 false；`new().with_platform(Macos).with_platform(Ohos)` 两者均支持 |
| manganis: OHOS 插件元数据构造与序列化 | `ohos_plugin_metadata_const_new_fields` | 单元测试 | `const META` 可编译；`plugin_name.as_str() == "echo"`、`source_path.as_str() == "/src/ohos"`；`SymbolData::OhosPlugin(meta)` 模式匹配两字段相等 |
| manganis: 生成 OHOS 门控代码 | `ohos_ffi_macro_only_ohos_cfg` | 宏测试 | token 字符串含恰好 2 处 `cfg (target_env = "ohos")`；不含 `target_os = "android"`、`jni`、`objc2` |
| manganis: 非 OHOS 平台无生成调用 | `ohos_ffi_macro_no_host_code_tokens` + `ohos_ffi_demo_host_check` | 宏测试 + 构建门控 | token 中 `invoke_plugin_method`/`ensure_available` 仅出现在 `cfg (target_env = "ohos")` 项内部（无 cfg 门外出现）；`cargo check -p ohos-ffi-demo` exit 0 |
| manganis: 非法 ABI 被拒绝 | `ohos_ffi_rejects_non_arkts_abi` | 宏测试 | `extern "Rust"` 的错误 `to_string()` 含 `'ArkTS'` |
| manganis: 生成类型与方法调用 | `ohos_ffi_generates_async_methods` | 宏测试 | token 含 `pub struct Echo`、`ensure_available`、`pub async fn echo (& self , message : & str) -> Result < String , String >`、`invoke_plugin_method ("echo" , "echo" , & args) . await`、`invoke_plugin_method ("echo" , "ping" , & args) . await`；`pub async fn ping ()` 不在 `impl Echo {` 块内 |
| manganis: 返回单元类型 | `ohos_ffi_generates_unit_return_method` | 宏测试 | token 含 `pub async fn reset (& self) -> Result < () , String >` 与 `invoke_plugin_method ("echo" , "reset" , & args) . await ? ; Ok (())` |
| manganis: 生成元数据 link section | `ohos_ffi_generates_metadata_link_section` | 宏测试 | token 含 `const __OHOS_PLUGIN_METADATA : manganis :: ohos :: OhosPluginMetadata = manganis :: ohos :: OhosPluginMetadata :: new ("echo" , concat ! (env ! ("CARGO_MANIFEST_DIR") , "/" , "/src/ohos"))`、`serialize_ohos_plugin_metadata`、`__LINK_SECTION`、`__ASSETS__`；符号字面量匹配 `__ASSETS__[0-9a-f]{16}` 且 16 位为十六进制 |
| manganis: 非法类型、receiver 与插件名 | `ohos_ffi_rejects_invalid_types_and_names` | 宏测试 | 参数 `i32` 错误含 `Unsupported ArkTS argument type`；返回 `bool` 含 `Unsupported ArkTS return type`；`&Unknown` 含 `Unknown receiver type: Unknown`；`pub type _Echo;` 与 `pub type Café;` 错误均含 `Invalid ArkTS plugin name` |
| manganis: 刷新与清理 invoker | `ohos_invoker_set_replace_clear` | 单元测试 | 注册 A 返回 `"A"`；覆盖为 B 返回 `"B"`；`clear_invoker()` 后 `is_available() == false` 且结果 `Err(e)` 含 `not available` |
| manganis: 调用参数透传 | `ohos_invoker_passes_plugin_method_args` | 单元测试 | 记录闭包收到 `plugin == "echo"`、`method == "echo"`、`args_json == r#"["hi","中文"]"#`；返回值为闭包结果 |
| manganis: pending invoker 不阻塞调用线程 | `ohos_invoker_pending_does_not_block` | 单元测试 | 第一次 `poll` 为 `Poll::Pending`；注入 `Ok("ok")` 后第二次 `poll` 为 `Poll::Ready(Ok("ok"))` |
| manganis: JSON 参数转义精确 | `ohos_json_string_array_escaping` | 单元测试 | `["a","b\"c\\d\n\t\u{1}"]` → `r#"["a","b\"c\\d\n\t\u0001"]"#`；`"中文"` 原样；`"\r\u{8}\u{c}"` → `r#""\r\b\f""#`；`"\u{1F}"` → `r#""\u001F""#`；空切片 → `"[]"` |
| manganis: 元数据缓冲与 SymbolData 一致 | `ohos_plugin_metadata_buffer_matches_symbol_data` | 单元测试 | `const` 上下文调用可编译；`serialize_ohos_plugin_metadata(&meta).as_ref()` 与 `macro_helpers::serialize_symbol_data(&SymbolData::OhosPlugin(meta)).as_ref()` 字节相等且长度 4096 |
| manganis: manifest 往返与兼容 | `ohos_plugin_manifest_roundtrip_and_default` | 单元测试 | JSON 含 `"ohos_plugins":[{"plugin_name":"echo","source_path":"/src/ohos"}]`；往返字段相等；无字段 JSON 反序列化后 `ohos_plugins.is_empty()` |
| manganis: padded 符号数据往返 | `manganis_version_new_ohos_plugin_padded_4096` | 单元测试 | `ManganisVersion::New.serialize_symbol_data(&SymbolData::OhosPlugin(meta))` 为 `Some(bytes)`，`bytes.len() == 4096`，反序列化字段相等 |
| manganis: 插件规划与错误 | `ohos_ffi_plan_and_validation_errors` | 单元测试 | 重复声明规划为 1 项；冲突声明错误含 `conflicting source paths` 与两路径；`Echo`/`2echo` 错误含该名；缺 `Index.ets` 错误含插件名与 `Index.ets` 及路径 |
| manganis: 正常插件复制与注册表生成 | `ohos_ffi_write_plugins_copies_and_registers` | 单元测试 | `plugins/echo/Index.ets` 与嵌套文件存在且内容等于源；`ffi/plugins.ets` 含 `import create_echo from "../plugins/echo/Index";` 与 `registerFfiProvider("echo", create_echo());` |
| manganis: 空列表生成默认注册表 | `ohos_ffi_write_plugins_empty_default` | 单元测试 | `ffi/plugins.ets == "// Generated by dx. Do not edit.\nexport {};\n"`；预置的旧 `plugins/old.txt` 被清除 |
| manganis: EntryAbility 注册 ManganisFfiPlugin | `ohos_entry_ability_registers_ffi_plugin` | 模板测试 | 模板含 `import { ManganisFfiPlugin } from '../ffi/ManganisFfiPlugin';`；`text.matches("new LazyPlugin(() => new ManganisFfiPlugin())").count() == 1` |
| manganis: 注册表模板内容 | `ohos_ffi_registry_template_contents` | 模板测试 | `ffi_registry.ets` 含 `registerFfiProvider`、`invokeFfiProvider`、`Duplicate ohos.ffi provider`、`No ohos.ffi provider registered` |
| manganis: 默认无插件工程生成合法占位 | `ohos_ffi_default_project_templates` | 模板/文件测试 | 写入的 `ffi/plugins.ets` 为注释+`export {};`；EntryAbility 模板仍含 `ManganisFfiPlugin` 注册 1 次；`ManganisFfiPlugin.ets` 含 `id = "ohos.ffi"` |
| manganis: bridge 插件模板内容 | `ohos_ffi_bridge_plugin_template_contents` | 模板测试 | `ManganisFfiPlugin.ets` 含 `extends AsyncPluginBase`、`id = "ohos.ffi"`、`"std.string"`、`invokeFfiProvider`、`Invalid ohos.ffi action`、`expected '<plugin>.<method>'` |
| manganis: 异步调用成功且 action 拼接 | `ohos_ffi_invoker_async_success_action` | 单元测试 | 闭包收到 action `"echo.echo"`、argsJson `["hi"]`；`block_on(invoke_plugin_method("echo","echo",&["hi".into()])) == Ok("ok")` |
| manganis: bridge 调用失败显式返回 | `ohos_ffi_invoker_async_failure` | 单元测试 | 闭包返回 `Err("boom")`；结果为 `Err("boom")`，无 panic |
| manganis: 调用契约禁止主线程阻塞 | `ohos_ffi_no_block_on_contract` | 静态/契约测试 | 宏生成 token 含 `async fn` 与 `. await` 且不含 `block_on`；`ffi_ohos.rs` OHOS invoker 源码片段不含 `block_on` |
| manganis: host 构建不依赖 OHOS 运行时 | `ohos_ffi_demo_host_check` | 构建门控 | `cargo check -p ohos-ffi-demo` exit 0；`#[cfg(target_env = "ohos")]` 之外的示例源码不引用 `manganis::ohos` 运行时调用（由编译通过保证） |
| manganis: OHOS 构建产物含插件与资产 | `ohos_ffi_demo_build_artifacts` | 真机手册 | `dx build --platform ohos` 成功；`entry_ets/ffi/{ManganisFfiPlugin.ets,ffi_registry.ets,plugins.ets}` 存在，`plugins.ets` 含 `registerFfiProvider("echo", create_echo());`；`entry_ets/plugins/echo/Index.ets` 存在；rawfile 下存在 `assets/hello-*.txt`；记录写入 manual-tests |
| manganis: 真机自检与手动记录 | `manual_ohos_ffi_demo_self_check` | 真机手册 | hilog 含 `DioxusFfiSelfCheck` 且包含 `ffi=echo:ping` 与 `asset_bytes=14`；设备/日期/日志摘录写入 `notes/manual-tests-ohos.md`；出现 `ffi_err=` 时如实记录 |
| hmr: OHOS 启用 hot-patch 通过校验 | `ohos_hotpatch_validation_passes` | 单元测试 | `validate_hotpatch_support(BundleFormat::Ohos, true) == Ok(())`；结果不含旧拒绝文案 |
| hmr: 支持矩阵覆盖所有格式 | `hotpatch_target_supported_covers_all_formats` | 单元测试 | 遍历 8 个 `BundleFormat` 变体（含 `MacOS`、`Ohos`）均返回 `true`；实现源码为无 `_ =>` 的穷举 match（静态 token 检查） |
| hmr: 禁用 hot-patch 与其他格式不受影响 | `hotpatch_validation_disabled_or_other_formats` | 单元测试 | `(Ohos,false)` 为 `Ok`；遍历其他 7 变体 `(b,true)` 均 `Ok` |
| hmr: anchor 符号与偏移成功 | `subsecond_anchor_symbol_and_offset` | 单元测试 | `anchor_symbol_for(true) == b"__dioxus_subsecond_anchor"`、`anchor_symbol_for(false) == b"main"`；`anchor_offset(0x2000,0x1000) == Ok(0x1000)`、`anchor_offset(0x1000,0x1000) == Ok(0)` |
| hmr: ASLR 参考地址选择 | `subsecond_aslr_reference_selection` | 单元测试 | `aslr_reference_for(true,0x2000,0x1000) == 0x2000`；`aslr_reference_for(false,0x2000,0x1000) == 0x1000` |
| hmr: 偏移非法明确报错 | `subsecond_anchor_offset_invalid` | 单元测试 | `anchor_offset(0x1000,0x2000)` 为 `InvalidAnchor{runtime:0x1000,link_time:0x2000}`，`to_string() == "Invalid patch anchor address: runtime 0x1000 < link-time 0x2000"`；`anchor_offset(0x1000,0)` 的 `to_string()` 含 `< link-time 0x0` |
| hmr: 符号查找失败返回 AnchorLookup | `subsecond_resolve_anchor_lookup_errors` | 单元测试 | 两种 lookup 失败均返回 `AnchorLookup { symbol: "__dioxus_subsecond_anchor", reason }`，其中 `reason` 分别为 `"missing symbol"`、`"symbol handle has no raw pointer"`；`to_string() == "Failed to resolve anchor symbol '__dioxus_subsecond_anchor': missing symbol"` |
| hmr: sentinel 矩阵 | `ohos_patch_main_sentinel_matrix` | 单元测试 | `aarch64/armv7/x86_64/i686-unknown-linux-ohos` → `__dioxus_subsecond_anchor`；`aarch64-apple-darwin`/`aarch64-apple-ios` → `_main`；`x86_64-unknown-linux-gnu`/`x86_64-pc-windows-msvc` → `main` |
| hmr: 偏移解析精确错误 | `ohos_resolve_aslr_offset_errors` | 单元测试 | `(None, Some(0x5000))` → `InvalidModule` 含 `failed to find '__dioxus_subsecond_anchor' symbol in patch`；`(Some(0x6000), Some(0x5000))` 含 `ASLR reference is less than the __dioxus_subsecond_anchor symbol address: 5000 < 6000`；`(Some(0x1000), Some(0x5000)) == Ok(0x4000)` |
| hmr: OHOS 桩符号为 weak RET | `ohos_stub_weak_ret_symbol` | 单元测试 | 对 `aarch64-unknown-linux-ohos`/`x86_64-unknown-linux-ohos` 生成的 object 中存在 `weak == true`、`kind == Text` 的 `__dioxus_subsecond_anchor`，其节区字节等于 `[0xC0,0x03,0x5F,0xD6]`/`[0xC3]`；`x86_64-unknown-linux-gnu` 生成物无该符号 |
| hmr: 不支持的架构明确报错 | `ohos_stub_unsupported_arch` | 单元测试 | `create_undefined_symbol_stub` 对 `riscv64-unknown-linux-ohos` 返回 `PatchError::UnsupportedPlatform("riscv64-unknown-linux-ohos")`；`anchor_instruction_bytes(Riscv64)` 与 `anchor_instruction_bytes(Wasm32)` 均为 `None` |
| hmr: Thin 链接 OHOS 导出 anchor | `ohos_thin_link_export_args` | 单元测试 | `thin_gnu_export_args(true) == vec!["-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor"]`；`thin_gnu_export_args(false).is_empty()` |
| hmr: Fat 链接导出矩阵 | `ohos_fat_link_export_args_matrix` | 单元测试 | `Gnu+true` == `["-Wl,--export-dynamic-symbol,main","-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor"]`；`Gnu+false` == `["-Wl,--export-dynamic-symbol,main"]`；`Darwin` == `["-Wl,-exported_symbol,_main"]`；`Msvc` == `["/HIGHENTROPYVA:NO","/EXPORT:main"]`；`WasmLld`/`Unsupported` 为空 |
| hmr: 沙箱目标与失败类型 | `ohos_staged_patch_target_and_error_display` | 单元测试 | `ohos_staged_patch_target("libfoo-patch.so") == "/data/storage/el2/base/files/dx/libfoo-patch.so"`；`PatchError::DeviceStaging("x").to_string() == "Failed to stage hot-patch on device: x"` |
| hmr: serve 中的 staging 失败触发全量重建 | `ohos_staging_failure_full_rebuild_decision` | 单元测试 | 包装 `DeviceStaging("Failed to stage OHOS hot-patch /tmp/libfoo-patch.so: hdc failed")` 的 `anyhow::Error` → `hotpatch_failure_decision == FullRebuild`；`hotpatch_failure_message` 含 `Starting full rebuild:` 与 `Failed to stage OHOS hot-patch` |
| hmr: PatchError 与普通错误分流 | `hotpatch_failure_decision_matrix` | 单元测试 | `DeviceStaging("x")` → `FullRebuild` 且消息含 `Starting full rebuild:` 与 `x`；`anyhow!("other")` → `Fail` |
| hmr: 绝对路径不被重复加斜杠 | `hot_reload_lib_path_normalizes` | 单元测试 | `"/data/storage/el2/base/files/dx/libfoo-patch.so"` → 原样；`"foo/lib.so"` → `"/foo/lib.so"`；`"/foo"` → `"/foo"` |
| hmr: 补丁应用失败不 panic | `devtools_apply_patch_result_logged_no_panic` | 单元测试 + 静态检查 | `apply_patch_result_logged(Ok(())) == true`；传入 `AnchorLookup` 错误返回 `false` 且 `APPLY_PATCH_FAILED_LOG == "Failed to apply hot-patch"`；`connect_subsecond` 与 `serve_subsecond_with_args` 源码中 `apply_patch(...).unwrap()` 出现次数为 0，失败路径不调用成功发送 |
| hmr: 状态与 toast 判定 | `desktop_patch_status_and_toast_matrix` | 单元测试 | `(false,None) == None` 且 `patch_toast(&None,true) == None`；`(true,None) == Succeeded`，`patch_toast(&Succeeded,true)` 标题 `Hot-patch success!`/等级 `success`，`false` 时为 `None`；`(false,Some("boom"))` 与 `(true,Some("boom"))` 均为 `Failed("boom")`，`patch_toast` 不论 `build_id_matches` 均为标题 `Hot-patch failed`/消息 `boom`/等级 `error` |
| hmr: 真机成功路径 | `manual_ohos_hotpatch_smoke_success` | 真机手册 | 真机执行 `dx serve --platform ohos --hot-patch` 修改 RSX 文本，页面更新且日志无 `Failed to apply hot-patch`；manual-tests 记录设备、日期、成功结论 |
| hmr: 真机不可行时的降级结论 | `manual_ohos_hotpatch_smoke_fallback` | 真机手册 | 失败时日志含显式错误、桌面显示 `Hot-patch failed` toast 且无 `Hot-patch success!`；manual-tests 记录失败日志、设备/系统版本与建议的全量重建流程，不标记为通过 |

### 测试基础设施

- 运行命令（实现阶段由 Developer/Verifier 在 cargo 空闲、单并发下执行）：
  - `cargo test -p manganis -p manganis-core -p manganis-macro -p subsecond -p dioxus-devtools -p dioxus-desktop -p dioxus-cli --bin dx --all-targets`
  - `cargo check -p ohos-ffi-demo`
  - `cargo clippy -p manganis -p manganis-core -p manganis-macro -p subsecond -p dioxus-devtools -p dioxus-desktop -p dioxus-cli --all-targets -- -D warnings`
  - 增量覆盖率：`cargo llvm-cov -p manganis -p manganis-core -p manganis-macro -p subsecond -p dioxus-devtools -p dioxus-desktop -p dioxus-cli --bin dx`，按新增/修改文件过滤（`--ignore-filename-regex` 或报告摘要）评估增量行覆盖率（门控目标：新增/修改行 ≥ 80%）。
- helper：
  - `manganis::ohos::tests`：`TEST_LOCK: Mutex<()>`、`build_ffi_invoker`、`install_ffi_invoker_with`、`PendingThenReady`（`impl Future`，`Arc<Mutex<Option<Result<String,String>>>>` + `Waker`）。
  - `desktop::ffi_ohos`：`install_ffi_invoker_with`、记录型闭包（`Arc<Mutex<Option<(String,String)>>>`）。
  - `manganis-macro`：`parse_arkts_and_generate(tokens) -> Result<TokenStream, syn::Error>` 封装解析/生成逻辑；测试统一用 `quote!` 构造输入。
  - `cli::build::ohos_ffi`：临时目录 helper `temp_test_dir(name) -> PathBuf`（`std::env::temp_dir()` + `process::id()` + 测试名），`write_plugin_dir(root, files: &[(&str, &str)])` 构造 `Index.ets` 结构。
  - `cli::build::patch`：object 解析 helper `symbols_of(obj_bytes)`，triple helper `triple(s: &str) -> Triple`；直接在各模块 `mod tests` 中定义。
- 真机/手工项（写入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`，记录设备型号、系统版本、日期、命令、日志摘录与结论）：
  - `dx build --platform ohos` 构建 `ohos-ffi-demo` 并检查生成产物路径。
  - 真机运行 `ohos-ffi-demo`，抓取 `DioxusFfiSelfCheck` 日志（预期 `ffi=echo:ping asset_bytes=14`）；失败时记录 `ffi_err=`。
  - 真机 hotpatch smoke（成功路径与降级路径各记录一次）。

## Task Signals

tags: [ohos, ffi, cli, macro, hotpatch, subsecond]
routed_skills: []
