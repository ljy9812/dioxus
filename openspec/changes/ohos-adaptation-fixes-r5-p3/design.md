# Design: ohos-adaptation-fixes-r5-p3

## Context

- 主仓基线：tag `ohos-baseline-p11`（`9ab671110`），工作树干净（仅未跟踪 r5 openspec 目录）。
- 范围（严格按 roadmap 跨 phase 架构约束）：p3 只改 `packages/manganis/**`、
  `packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`（仅注释）、
  `README.md`/`AGENTS.md`（OHOS 说明）、仓外 `D:\xuqiu\dioxus-ohos\notes\**`；不改
  `packages/cli/**`、`packages/cli-config/**`（p1）、`packages/desktop/**`、`packages/dioxus/**`（p2）、
  `deps-tauri3/**`，不触碰 `signing/`。实现阶段按 p1 → p2 → p3 串行，p3 只读引用 p1 设计结论。
- 环境：Windows；PowerShell `powershell -NoProfile -ExecutionPolicy Bypass -File ...`；OHOS target
  命令前 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；`DIOXUS_OHOS_ABILITY_SRC` 指向
  `D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability`；主仓门控
  `D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`；同一时刻只跑一条 cargo/dx 命令。
- 知识源：`⚠️ PB-A unavailable`、`⚠️ PB-C unavailable`（本环境无 `.botbrain`/PB 服务）；源码事实均
  以基线文件逐行核对。
- 已核实源码事实（基线 `9ab671110`）：
  - `packages/manganis/manganis-macro/src/lib.rs:228-303`：`#[manganis::ffi]` 文档含过期声明
    "Arguments accept `String` and `&str`; return types accept `String` and `()`"
    （271-284 附近）、"Generated code is gated by `#[cfg(target_env = "ohos")]`; on other targets it is
    a no-op."、Type Declarations 只写 Swift/Kotlin 的 GlobalRef/raw pointer、Supported Types 写
    "`Option<T>` where T is supported" 与未限定 receiver 的 "`&TypeName` for foreign type
    references"。
  - `packages/manganis/manganis-macro/src/ffi/ohos.rs`：`plugin_name_for`（27-39）首类型名小写并校验
    `[a-z][a-z0-9_]*`（默认 `plugin`），错误 `Invalid ArkTS plugin name: {lower}`；
    `is_supported_argument`（62-66）= 标量（`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、
    `u64`、`f32`、`f64`）∪ `String` ∪ `&str` ∪ `Option<标量|String>`；
    `is_supported_return_value`（68-72）= `()` ∪ `String` ∪ 标量 ∪ `Option<标量|String>`；
    `is_supported_return`（74-81）= `Result<Ok, String>`（`Ok` 为上述值）或上述值本身；
    `validate_function`（83-114）错误 `Unknown receiver type: {name}`、
    `Unsupported ArkTS argument type: {}`、`Unsupported ArkTS return type: {}`；
    `generate_ohos`（224-286）生成 `#[cfg(target_env = "ohos")] mod __ffi_ohos_<hash>` 与
    `#[cfg(target_env = "ohos")] pub use __ffi_ohos_<hash>::*`（非 OHOS 不生成任何项），类型为
    `pub struct #name;` + `pub fn new() -> Result<Self, String>`（`ensure_available()?`），方法为
    `pub async fn ... -> Result<Ret, String>`，单元返回 `invoke_plugin_method(...).await?; Ok(())`。
  - `packages/manganis/manganis-macro/src/ffi/ohos.rs:205-211`：`plugin_hash` 用
    `std::hash::DefaultHasher`（`use std::hash::{DefaultHasher, Hash, Hasher}` 第 7 行），文档写
    "Stable 16-char lowercase hex hash"；`module_ident`（214-221）与 `generate_metadata`（179-201）
    共用该 hash；`ffi.rs:474, 708, 875, 1052` 的 Android/Darwin 生成器同样调用
    `ohos::module_ident` / `ohos::plugin_hash`（共享 `__ASSETS__<hash>` 符号）。
  - `packages/manganis/manganis-macro/src/linker.rs:54-58`：
    `let used_attr = if false { quote! { #[used] } } else { quote! {} };`，在 67/78 行插入两个资产
    link section；`generate_link_section_inner`（9-36）保留 `#[used]`（外层与内层各 1 处）。
  - `packages/manganis/manganis/src/ohos.rs:25-27`：`not_available_error()` 文案
    `manganis OHOS FFI invoker is not available; call \`install_ohos_ffi_invoker\` from the desktop runtime`；
    公开安装 API 为 `set_invoker`（33 行），`install_ohos_ffi_invoker` 是
    `packages/desktop/src/ffi_ohos.rs:74, 99` 的 `pub(crate)`（p2 范围，不改）；模块文档第 4 行已引用
    `[set_invoker]`。
  - `packages/manganis/manganis-core/src/ffi.rs:33-83`：`Platform`（Android/Ios/Macos）、
    `PlatformFlags`（`new/with_platform/supports/all=0b000111/mobile=0b000011/Default`）、
    `PlatformIdentifiers`（android/ios/macos）全仓零消费（仅本文件与测试；归档 openspec 文档提及不算
    代码消费）；测试 `platform_flags_masks_match_platform_variants`（149-165）随之删除；
    `OhosPluginMetadata`（129-143）与 `SymbolData::OhosPlugin`（29-30）保留。`use std::hash::Hash`
    （5 行）仅为上述类型服务。当前主 spec `openspec/specs/ohos-manganis-ffi/spec.md:8-17` 仍声称
    `Platform::Ohos` 存在（过期需求），需在 delta 中 REMOVED。
  - `packages/asset-resolver/src/native.rs:384-404`：`to_ohos_load_asset` 的 debug 覆盖块
    `if override_path.is_file() { if let Ok(bytes) = std::fs::read(override_path) { return Some(bytes); } }`
    静默吞读错误后回落 `ohos_resource::read_rawfile`；`to_ohos_load_asset_exists`（406-422）只做
    `is_file()` 存在性检查（保持不读内容）；`ohos_resource`（310-377）用
    `crate::util::RefreshableSlot`（`PROVIDER.replace` / `PROVIDER.with`）；`normalize_ohos_asset_path`
    （53 行）与 `find_rawfile_candidate`（75 行）带 `#[cfg_attr(not(target_env = "ohos"),
    allow(dead_code))]`。`tracing` 仅 OHOS 目标依赖、由 `native` feature 开启。
  - `packages/asset-resolver/src/util.rs:3`：`#![cfg_attr(not(test), allow(dead_code))]`；`clear`
    （28-31）与 `get_cloned`（40-46）仅测试调用；`packages/asset-resolver/src/lib.rs:41` 为无条件
    `mod util;`（36 行 `#[cfg(feature = "native")] pub mod native;`）。
  - `packages/native/src/lib.rs:108-119` 与 `dioxus_application.rs:16-21, 63-68, 108-113`：4 处
    hot-reload cfg 为 `all(feature = "hot-reload", debug_assertions, not(target_os = "android"),
    not(target_os = "ios"))`；OHOS 目标 `target_os = "linux"`，cfg 为真，但 `dioxus-native` 无 OHOS
    后端（依赖 winit/blitz/anyrender_vello）。
  - 示例与根 `Cargo.toml`：8 个 desktop-only 占位示例已有 `#[cfg(feature = "desktop")] mod
    desktop_app` + fallback `main`（`wgpu_child_window` 为 `all(feature = "desktop", feature = "gpu")`）；
    根 `Cargo.toml:526-533` `default = ["desktop"]`，08-apis `[[example]]` 共 26 个、均无
    `required-features`（r4 已移除，附近无说明注释）；`Cargo.toml:347-348` 仅一行
    `OHOS stack: ... see deps-tauri3/`。
  - 文档/CI：`README.md:238-240` 仅有同级布局与 `[patch]`/path override 说明；`examples/ohos/README.md`
    已有布局与构建前置；三个 `examples/ohos/*/Cargo.toml` 已有 `deps-tauri3` 注释并指向
    `examples/ohos/README.md`；`AGENTS.md` 无 OHOS 说明；`.github/workflows/ohos-host.yml:37-68` 与
    `ohos-release.yml:50-80` 用仓库变量 `OHOS_DEPS_REPO`（可选 `OHOS_DEPS_REF`）或
    `OHOS_DEPS_ARCHIVE_URL` 物化 `ws/deps-tauri3`，缺失 `::error::OHOS sibling deps are missing...`
    并校验 `tao/Cargo.toml`、`wry/Cargo.toml`、`openharmony-ability/crates/ability/Cargo.toml`、
    `derive/Cargo.toml`。
  - 仓外 notes：`manual-tests-ohos.md` 最后一章为 `## 十九、...`（573 行）；`ohos-setup.md` 无
    lldb-server/session cache 说明；`ohos-status-report.md` 为 2026-12-10 历史报告。
- 约束：不写实现代码、不改源码；产物仅本 change 目录（`.openspec.yaml` 的 `author` 以注释保存，
  strict 不识别该键）。

## Goals / Non-Goals

### Goals
1. `#[manganis::ffi]` 宏文档、`plugin_hash` 文档/实现、`not_available_error` 文案与实现逐条一致，
   并有源码守卫/行为测试防止回漂。
2. `plugin_hash` 改为确定性算法（FNV-1a 64-bit），固定期望向量并验证长度前缀无歧义、模块名/元数据
   符号共享哈希。
3. 清理死代码与无依据 `allow(dead_code)`：`linker.rs` `if false` 分支、`manganis-core` `Platform*`
   零消费模型、`RefreshableSlot::clear`/`get_cloned`、asset-resolver 两处 `cfg_attr allow(dead_code)`。
4. asset-resolver OHOS debug 覆盖读取失败可观测（告警）且回落 rawfile；逻辑可在 host 测试。
5. `dioxus-native` hot-reload cfg 排除 OHOS，并附源码守卫与目标组合表测试。
6. 08-apis 配置漂移、占位示例、外部 path 依赖与 CI 契约仅文档化，不改变行为/feature 默认值。
7. 审计报告「无法判定项」与平台限制项汇总到 `notes/manual-tests-ohos.md` 新章节，
   `notes/ohos-setup.md` 更新 lldb-server 设备 ABI 路径与 session cache 回落目录；不伪造 PASS。

### Non-Goals
- 不修改 `packages/cli/**`、`packages/cli-config/**`、`packages/desktop/**`、`packages/dioxus/**`、
  `deps-tauri3/**`（含 `packages/desktop/Cargo.toml:73-86` 的外部 path 依赖注释，见 D10）。
- 不改变 08-apis 示例运行行为、feature 默认值，不重新引入 `required-features`（避免与 r4 #8 冲突）。
- 不为 `manganis-core` 新增 OHOS 平台变体或新的平台权限模型。
- 不实现 OHOS native 渲染后端，不改变 ArkTS 宏线协议/生成签名/异步语义。
- 不重写 `notes/ohos-status-report.md` 历史内容；不伪造任何真机 PASS；不改 `signing/`。
- 不修复 `generate_ohos` 生成模块内 `#![allow(unused_imports, dead_code, non_snake_case)]`
  （生成代码兼容性所需，非本 phase 范围）。

## Decisions

### D1 `#[manganis::ffi]` 宏文档重写 + 文档漂移守卫（对应 roadmap p3 manganis 第 1 项）
- **决策**：重写 `manganis-macro/src/lib.rs` 的 `#[manganis::ffi]` 文档，使 ArkTS 规则与
  `ffi/ohos.rs` 实现逐条对应：
  - 参数：标量（逐值：`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、`u64`、`f32`、`f64`）、
    `String`、`&str`、`Option<T>`（`T` 为上述标量或 `String`）。
  - 返回：`()`、标量（逐值：`bool`、`i8`、`i16`、`i32`、`i64`、`u8`、`u16`、`u32`、`u64`、`f32`、
    `f64`）、`String`、`Option<T>`（`T` 为上述标量或 `String`）、`Result<Ok, String>`
    （`Ok` 为任一受支持返回值，含 `()` 与 `Option<T>`）；其他 `Result` 错误类型、`Option<&str>`、
    嵌套 `Option`/`Result`、`&str` 返回、opaque 引用作为普通参数、未声明 receiver 均在编译期拒绝
    （错误文本分别为 `Unsupported ArkTS argument type: ...`、`Unsupported ArkTS return type: ...`、
    `Unknown receiver type: ...`、`Invalid ArkTS plugin name: ...`）。
  - 文档的 Supported Types 段必须逐值列出上述参数与返回类型（不得用范围速记）。
  - receiver `this: &TypeName` 必须是已声明的 `pub type`；插件名取首个 `pub type` 小写并匹配
    `[a-z][a-z0-9_]*`，无类型声明时默认 `plugin`。
  - opaque 类型：Swift/Kotlin 包装原生句柄（JNI GlobalRef / ObjC raw pointer）；ArkTS 生成单元结构体
    `pub struct T;` 与 `pub fn new() -> Result<Self, String>`。
  - 非 OHOS 目标：宏不生成任何项（不是 no-op）；引用生成类型/函数的代码需自行
    `#[cfg(target_env = "ohos")]` 门控，否则在非 OHOS 目标编译失败。
  - 保留原有示例与异步 `.await`/禁止主线程阻塞警告。
- **测试**：`ffi/ohos/tests.rs` 增加 `ohos_ffi_doc_matches_arkts_implementation`（`include_str!`
  读取 `lib.rs`，断言新关键短语存在、过期短语不存在），并补充 `ohos_ffi_documented_types_generate`
  与 `ohos_ffi_documented_rejections` 正反矩阵测试（现有 `ut_ohos_ffi_supports_*`/`rejects_*` 保留）。
  源码守卫读取自身文件时先取 `split("#[cfg(test)]").next()` 的生产段（见 D13 约定）。
- **理由**：文档是 proc-macro 用户唯一可见契约；守卫测试让文档与实现绑定，满足「代码注释一致性」
  与「对抗性」硬约束。
- **备选**：只改文档不加守卫（拒绝：无法防回漂，不满足对抗性要求）；从 `ffi.rs` 的 `ForeignType`
  自动生成文档（拒绝：proc-macro 文档需编译期静态文本，复杂度高且收益低）。

### D2 `plugin_hash` 改为确定性 FNV-1a 64-bit（对应 roadmap p3 manganis 第 2 项）
- **决策**：在 `ffi/ohos.rs` 新增
  `pub(crate) fn plugin_hash_for(source_path: &str, plugin_name: &str) -> String`，实现 64-bit
  FNV-1a：offset `0xcbf29ce484222325`、prime `0x100000001b3`；输入按字段顺序做长度前缀编码
  `u64::to_le_bytes(len)` + UTF-8 字节（先 `source_path` 后 `plugin_name`）；输出 `format!("{:016x}")`。
  `plugin_hash(parser, plugin_name)` 变为对 `parser.source_path` 与 `plugin_name` 的薄包装，
  `module_ident`/`generate_metadata`/Android/Darwin 调用方签名与输出格式不变（16 位小写 hex，
  `__ffi_ohos_<hash>` 等模块名与 `__ASSETS__<hash>` 符号共享同一值）。
  文档更新为："Deterministic 64-bit FNV-1a hash for a plugin declaration (stable across Rust
  releases and hosts; not cryptographic; collisions surface as duplicate module/symbol compile
  errors)"，移除 "Stable ..." 失实声明与 `std::hash::{DefaultHasher, Hash, Hasher}` 导入。
- **固定期望值**（已用独立实现核对，编码为 `len_le_u64 || bytes`）：
  - `("/src/ohos", "echo")` → `c1605a6cf503c1d6`
  - `("/src/ohos", "ping")` → `ee71791e52853d33`
  - `("/src/other", "echo")` → `b195014620ff34ea`
  - `("/src/ohos", "plugin")` → `b7a3d5495994c272`
  - `("/src/ab", "c")` → `3d513fca1f6e5267`；`("/src/a", "bc")` → `82ce0542f26600ef`（不相等，证明
    长度前缀消除拼接歧义）
  - `("", "")` → `88201fb960ff6465`
- **测试**：`ohos_plugin_hash_fixed_vectors`、`ohos_plugin_hash_length_prefix_unambiguous`、
  `ohos_plugin_hash_doc_and_no_default_hasher`（源码守卫：`ohos.rs` 生产段不含 `DefaultHasher`/
  `std::hash::Hash`，文档含 `FNV-1a`/`not cryptographic`）、`ohos_plugin_hash_shared_across_platform_prefixes`
  （`module_ident("__ffi_ohos"|"__ffi_android"|"__ffi_darwin", ...)` 后缀相同）；保留
  `ohos_ffi_module_name_is_unique_per_plugin` 与 `ut_ffi_module_ident_uses_same_hash_as_metadata`。
- **理由**：`DefaultHasher` 的文档明确不保证跨 Rust 版本稳定；FNV-1a 无依赖、实现 15 行内、确定且
  可固定向量。哈希变化只影响同一次编译内生成的模块名/符号后缀（模块名与元数据符号同源），无持久化
  格式兼容要求。
- **备选**：保留 `DefaultHasher` 仅弱化文档（拒绝：roadmap 要求不保留失实 "Stable"，且跨版本漂移
  会导致缓存/符号不稳定）；引入 `twox-hash`/`siphasher`（拒绝：新增依赖，收益与 FNV-1a 相同）。

### D3 invoker 缺失错误指向公开 `set_invoker`（对应 roadmap p3 manganis 第 3 项）
- **决策**：`packages/manganis/manganis/src/ohos.rs:25-27` 文案改为精确字符串：
  ``manganis OHOS FFI invoker is not available; install one via `set_invoker` from the desktop runtime``；
  该函数被 `ensure_available()` 与 `invoke_plugin_method()` 共用，改一处即覆盖两入口。
- **测试**：`packages/manganis/manganis/src/ohos/tests.rs` 新增
  `ohos_invoker_missing_error_message_is_stable`（精确相等断言 + 不含 `install_ohos_ffi_invoker`），
  并扩展 `ohos_invoker_set_replace_clear` 覆盖 `set_invoker`→`Ok(())`、`clear_invoker`→错误文案。
- **理由**：当前错误文案指向的 `install_ohos_ffi_invoker` 在 `manganis` 中不存在，用户按文案调用
  会编译失败；`set_invoker` 是唯一公开安装入口（模块文档已链接 `[set_invoker]`）。

### D4 `linker.rs` 删除 `if false` 死分支（对应 roadmap p3 manganis 第 4 项）
- **决策**：删除 `linker.rs:54-58` 的 `used_attr` 定义与 67/78 行 `#used_attr` 插值；`generate_link_section`
  输出 token 与删除前逐字节一致（两个静态 `__LEGACY_LINK_SECTION`/`__LINK_SECTION` 内层静态带
  `#[unsafe(export_name = "__MANGANIS__<hash>")]` / `"__ASSETS__<hash>"`，无 `#[used]`）；
  `generate_link_section_inner` 的 `#[used]` 保持不变。
- **测试**：在 `linker.rs` 新增 `#[cfg(test)] mod tests`：
  `linker_asset_section_output_unchanged`（含两个 `export_name = "__ASSETS__deadbeef"` /
  `"__MANGANIS__deadbeef"`，不含 `used`）、`linker_inner_section_keeps_used`（`# [used]` 出现 2 次）、
  `linker_source_has_no_dead_branch`（`include_str!("linker.rs")` 取 `split("#[cfg(test)]").next()`
  生产段，断言不含 `if false` 与 `used_attr`；避免匹配测试代码中的断言字面量）。
- **理由**：`if false` 恒为假，`used_attr` 永远为空 token，是典型死分支；保留输出避免行为变化。

### D5 `manganis-core` 零消费平台模型移除 + 过期 spec 需求修正（对应 roadmap p3 manganis 第 5 项）
- **决策**：删除 `manganis-core/src/ffi.rs` 的 `Platform`（33-40）、`PlatformFlags`（42-75）、
  `PlatformIdentifiers`（77-83）、测试 `platform_flags_masks_match_platform_variants`（149-165）与
  `use std::hash::Hash`（5 行）；保留 `SymbolData`、`OhosPluginMetadata`（129-143）及
  `ohos_plugin_metadata_const_new_fields`。全仓引用核对命令（在任务中执行并记录）：
  `grep -rn "PlatformFlags\|PlatformIdentifiers\|manganis_core::Platform\|manganis::Platform"`
  （期望无匹配，grep exit 1 视为通过）以及
  `cargo check -p manganis-core -p manganis -p manganis-macro -p dioxus-cli`。注意
  `packages/cli/src/build/request.rs` 中的 `Platform` 是 CLI 自身枚举，不受影响。
- **spec 修正**：`openspec/specs/ohos-manganis-ffi/spec.md` 的 `manganis 平台模型包含 OHOS` 需求
  （8-17 行）描述的 `Platform::Ohos` 已不存在，在 delta 中 REMOVED 并给出 Reason/Migration；
  `manganis-core 移除零消费方 Platform::Ohos` RENAMED 为 `manganis-core 移除零消费的平台模型`
  并 MODIFIED 为整模型移除；新增「平台模型类型已移除且 OHOS 元数据保留」场景；同时 MODIFIED
  `#[manganis::ffi]` 接受 ArkTS 声明并仅对 OHOS 生成 需求，把「非 OHOS 平台为 no-op」改为
  「非 OHOS 平台不生成任何项」以与重命名后的需求一致。
- **理由**：三类型全仓零消费且无 OHOS 变体，保留只会扩大公开面；spec 与代码必须一致。
- **破坏性**：移除 `manganis-core` 公开导出类型；workspace 内无消费方，归档 openspec 文档不计。

### D6 asset-resolver debug 覆盖读取失败告警并回落 rawfile（对应 roadmap p3 asset-resolver 第 1 项）
- **决策**：在 `packages/asset-resolver/src/native.rs` 新增可 host 测试的 helper：
  ```rust
  #[cfg(any(all(target_env = "ohos", debug_assertions), test))]
  pub(crate) fn read_ohos_debug_override(
      override_root: &Path,
      normalized: &str,
      warn: impl FnOnce(&str),
  ) -> Option<Vec<u8>> {
      let override_path = override_root.join(normalized);
      if !override_path.exists() {
          return None;
      }
      match std::fs::read(&override_path) {
          Ok(bytes) => Some(bytes),
          Err(err) => {
              warn(&format!(
                  "failed to read OHOS asset override {}: {err}; falling back to rawfile",
                  override_path.display()
              ));
              None
          }
      }
  }
  ```
  `to_ohos_load_asset` 的 `#[cfg(debug_assertions)]` 块改为调用该 helper，告警回调为
  `|msg| tracing::warn!("{msg}")`，返回 `Some` 直接返回、`None` 继续
  `ohos_resource::read_rawfile(&normalized)`；`to_ohos_load_asset_exists` 保持 `is_file()` 不读内容。
  helper 的 cfg 必须包含 `debug_assertions`（`any(all(target_env = "ohos", debug_assertions), test)`），
  与唯一非测试调用点对齐，避免 OHOS release 构建出现无调用方的 dead_code 警告。
- **测试**（`native.rs` tests，使用 `std::env::temp_dir()` + 进程/时间唯一子目录，测试后清理）：
  - `ut_read_ohos_debug_override_reads_existing_file`：写入 `hello.txt = b"hi"` → `Some(b"hi")`，
    warn 未调用。
  - `ut_read_ohos_debug_override_missing_returns_none`：空目录 → `None`，warn 未调用。
  - `ut_read_ohos_debug_override_read_error_warns_and_falls_back`：在覆盖路径创建同名目录
    （`fs::read` 失败，host 上确定性触发）→ `None`，warn 恰好 1 次，消息含
    `failed to read OHOS asset override`、覆盖路径与 `falling back to rawfile`。
  - `ut_ohos_load_asset_uses_debug_override_helper`：`include_str!("native.rs")` 取
    `split("#[cfg(test)]").next()` 生产段源码守卫，断言 `to_ohos_load_asset` 使用
    `read_ohos_debug_override`、`tracing::warn!` 与 `ohos_resource::read_rawfile`。
- **理由**：覆盖目录可能残留目录/不可读文件，静默吞错让调试资源不生效且无日志；回调注入避免在
  host 编译时依赖 `tracing`（该依赖仅 OHOS 目标 + `native` feature）。

### D7 `RefreshableSlot` 清理与无依据 `allow(dead_code)` 消除（对应 roadmap p3 asset-resolver 第 2 项）
- **决策**：
  - `packages/asset-resolver/src/util.rs` 删除 `clear`（28-31）与 `get_cloned`（40-46），保留
    `new`/`replace`/`with`；删除第 3 行 `#![cfg_attr(not(test), allow(dead_code))]`，模块文档改为
    "Process-global refreshable slot used by the OHOS resource provider (and its host tests)."
  - `packages/asset-resolver/src/lib.rs:41` 改为
    `#[cfg(all(feature = "native", any(target_env = "ohos", test)))] mod util;`。
  - `native.rs` 的 `normalize_ohos_asset_path`（53）与 `find_rawfile_candidate`（75）把
    `#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 改为
    `#[cfg(any(target_env = "ohos", test))]`。
  - 更新 util 测试：`ut_refreshable_slot_replace_clear` 改名/改写为 `ut_refreshable_slot_replace_with`
    （`new` 后 `with` 为 `None`，`replace(1)`→`Some(1)`，`replace(2)`→`Some(2)`）；
    `ut_refreshable_slot_non_clone_provider` 去掉 `clear` 调用，改为第二次 `replace` 后 `with`
    观察新 provider（保留 `101` 期望值）。
  - 新增源码守卫 `ut_asset_resolver_has_no_dead_code_allow`（位于 `native.rs` tests，读取
    `lib.rs`/`util.rs`/`native.rs` 三份 `include_str!` 各自的 `split("#[cfg(test)]").next()` 生产段）
    断言不含 `allow(dead_code)`、`mod util` 声明为
    `#[cfg(all(feature = "native", any(target_env = "ohos", test)))]`、两 helper 使用
    `#[cfg(any(target_env = "ohos", test))]`、`read_ohos_debug_override` 使用
    `#[cfg(any(all(target_env = "ohos", debug_assertions), test))]`。
- **理由**：`clear`/`get_cloned` 仅测试使用，且 `allow(dead_code)` 是为让 host 编译不告警而加的兜底；
  按 cfg 精确门控后模块在 host 非测试构建不参与编译，无需 allow。
- **验证**：`cargo test -p dioxus-asset-resolver --features native`（覆盖 util/native tests）与
  `cargo test -p dioxus-asset-resolver`（默认 feature 回归）；`cargo check -p dioxus-asset-resolver --features native`
  无 dead_code 警告；OHOS 分支由 `host-check.ps1` 的 `runner ohos target` 编译覆盖。

### D8 `dioxus-native` hot-reload cfg 排除 OHOS（对应 roadmap p3 native 项）
- **决策**：在 `packages/native/src/lib.rs:108-114` 与
  `dioxus_application.rs:16-21, 63-68, 108-113` 四处 cfg 的 `all(...)` 中加入
  `not(target_env = "ohos")`（108-113 的 `not(all(...))` 内同样加入，使 OHOS 始终走 `_ =>` 兜底）；
  `lib.rs` 模块文档 `## Feature flags` 的 `hot-reload` 条目补充说明：OpenHarmony
  （`target_env = "ohos"`）不启用该连接，因为 native 渲染器没有 OpenHarmony 后端（no OpenHarmony
  backend）。
- **测试**：`packages/native/src/lib.rs` 新增 `#[cfg(test)] mod tests`：
  - `hot_reload_cfg_excludes_ohos_target_env`：读取 `include_str!("lib.rs")` 与
    `include_str!("dioxus_application.rs")` 各自的 `split("#[cfg(test)]").next()` 生产段，统计
    `feature = "hot-reload"` 出现次数（`lib.rs` 恰好 1 处、`dioxus_application.rs` 恰好 3 处，共 4 处），
    并定位每处 cfg 属性断言包含 `not(target_env = "ohos")`。
  - `hot_reload_enabled_predicate_matches_target_combinations`：在 `#[cfg(test)] mod tests` 内定义
    纯函数 `hot_reload_enabled_for(target_os, target_env, debug_assertions, feature) -> bool` 镜像该
    cfg 语义（不得放在生产代码中，避免新增死代码），表驱动断言：
    `("linux","ohos",true,true)=false`、`("linux","",true,true)=true`、
    `("android","",true,true)=false`、`("ios","",true,true)=false`、`("windows","",true,true)=true`、
    `("windows","",false,true)=false`、`("windows","",true,false)=false`。该谓词仅验证逻辑镜像，
    真实 cfg 守卫由 `hot_reload_cfg_excludes_ohos_target_env` 兜底。
  - `docs_describe_missing_ohos_native_backend`：`lib.rs` 生产段（含模块文档）含
    `no OpenHarmony backend` 与 `target_env = "ohos"`。
- **验证边界**：主验证为 `cargo check -p dioxus-native`、`cargo test -p dioxus-native --lib`、
  `cargo clippy -p dioxus-native --all-targets -- -D warnings`。若 host 上因上游
  winit/blitz/anyrender_vello 平台依赖导致无法构建（与本次 cfg 改动无关），记录完整错误到
  `notes/manual-tests-ohos.md` 第二十章「host 验证边界」，并以 PowerShell 源码守卫脚本替代运行
  （断言 4 处 cfg 含 `not(target_env = "ohos")` 且 `lib.rs` 含 `no OpenHarmony backend`），
  不降低其他门控；不得以「host 不可构建」为由跳过 cfg 修改或伪造测试通过。
- **理由**：OHOS 上 `target_os = "linux"` 且 `debug_assertions` 默认开启，现有 cfg 会尝试连接
  devtools（且 `dioxus-native` 本就不被 OHOS 使用）；加 `not(target_env = "ohos")` 与仓库统一
  OHOS 判定一致。

### D9 08-apis 配置漂移与占位示例仅文档说明（对应 roadmap p3 示例项）
- **决策**：
  - 根 `Cargo.toml`：在 `[features]` 的 `default = ["desktop"]` 上方增加连续 `#` 注释块，说明 OHOS
    构建必须 `--no-default-features --features mobile`（dx OHOS 已如此），裸 cargo 在 OHOS 目标会落入
    `desktop` 默认 feature；在 08-apis `[[example]]` 段首增加连续 `#` 注释块，说明 26 个示例有意不设
    `required-features`（r4 移除，否则 dx `--no-default-features --features mobile` 报
    `requires the features: 'desktop'`），正确命令为
    `cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos`，
    8 个 desktop-only 示例在无 `desktop` feature 时编译为 fallback `main`。不修改任何 feature 默认值
    与 `[[example]]` 声明字段。
  - 8 个占位示例（`custom_html`、`window_event`、`window_focus`、`window_popup`、`window_zoom`、
    `overlay`、`video_stream`、`wgpu_child_window`）：在每个文件顶部 `//!` 文档追加
    `//! # Platform support` 段落，说明该示例仅桌面（`desktop` feature；`wgpu_child_window` 还需
    `gpu`）可用、未启用 feature 时运行 fallback 提示 `main`、未挂载到 `example-ohos-runner`（OHOS
    构建可通过 `cargo check --no-default-features --features mobile --example <name> --target
    aarch64-unknown-linux-ohos` 验证编译），参见 `examples/ohos/README.md`。不改动代码/`main`/
    fallback 文案。
- **测试/验证**：文件检查（T29/T30）；`cargo metadata --no-deps` 解析根 `Cargo.toml`；运行
  `cargo run --no-default-features --example window_popup` 确认 stderr 仍含
  ``window_popup example requires the `desktop` feature`` 且退出码 0；`cargo check --no-default-features
  --features mobile --example wgpu_child_window --target aarch64-unknown-linux-ohos` 成功。

### D10 外部 `deps-tauri3` path 依赖与 CI 契约文档化（对应 roadmap p3 外部依赖项）
- **决策**：
  - `README.md` 的 `## OpenHarmony workspace dependencies` 扩充：
    - CI 契约：`.github/workflows/ohos-host.yml` 与 `ohos-release.yml` 通过仓库变量
      `OHOS_DEPS_REPO`（可选 `OHOS_DEPS_REF`）clone 到 `ws/deps-tauri3`，或通过
      `OHOS_DEPS_ARCHIVE_URL` 解包到 `ws/deps-tauri3`；两者都缺失时工作流报错退出
      （`OHOS sibling deps are missing`）并校验 `tao/Cargo.toml`、`wry/Cargo.toml`、
      `openharmony-ability/crates/ability/Cargo.toml`、`derive/Cargo.toml`。
    - 本地构建前置：同级 `../deps-tauri3` checkout、`DIOXUS_OHOS_ABILITY_SRC` 指向
      `openharmony-ability` 目录（`dx` 构建 scaffold 使用）。
    - 08-apis 示例命令：`cargo check --no-default-features --features mobile --example <name>
      --target aarch64-unknown-linux-ohos`（默认 feature 为 `desktop`，见 D9）。
  - `examples/ohos/README.md`：补充 CI 依赖契约与 `OHOS_DEPS_REPO`/`OHOS_DEPS_ARCHIVE_URL` 指引；
    核对三个 `examples/ohos/*/Cargo.toml` 既有注释（基线已含 `deps-tauri3` 与
    `examples/ohos/README.md` 指引），如缺 CI 指引可补一行注释（不改依赖声明）。
  - `AGENTS.md`：新增最小 OHOS 说明（同级 `deps-tauri3`、OHOS 使用 `mobile` 而非 `desktop`、
    参考 `README.md` 与 `examples/ohos/README.md`）。
  - 根 `Cargo.toml:347-348` 的 `OHOS stack` 注释扩写为引用 CI 契约与 `README.md`。
- **不越界**：`packages/desktop/Cargo.toml:73-86` 的外部 path 依赖注释属于 p2 文件归属，p3 **不修改**；
  其依赖事实在 `README.md`（已列出 `dioxus-desktop`、`dioxus-asset-resolver` 等）与
  `notes/manual-tests-ohos.md` 第二十章记录，并在 concerns 中提示 PM 与 p2 协调。
- **约束**：所有入库文档不得含个人绝对路径（`D:\`、`C:\Users`、`/home/`）或 `signing/` 引用。

### D11 仓外 notes 记录更新（对应 roadmap p3 核实项与文档项）
- **决策**：
  - `notes/manual-tests-ohos.md` 新增第二十章：
    `## 二十、P3 其余包清理、示例配置说明与核实记录（ohos-adaptation-fixes-r5-p3）手动用例`，
    小节结构：
    - 20.1 本轮静态/设备已核实结论（引用 roadmap 已核实结论，标注「静态已核实」/「设备已核实」）：
      lldb-server 设备 ABI（设备 `/system/bin/lldb-server` 不存在；`/system/bin/bftpd` 存在；
      `/data/local/tmp` 为 `drwxrwx--x shell shell`；SDK `native/llvm/bin/lldb-server.exe` 为
      Windows PE；设备二进制位于 `native/llvm/lib/clang/15.0.4/bin/{aarch64,arm,x86_64}-linux-ohos/lldb-server`
      与 HMS `.../hms/native/lldb/aarch64-linux-ohos/lldb-server`）；session cache/asset override
      env 无写入方、`SESSION_CACHE_DIR` 在 OHOS 被忽略（引用 p1 设计最终常量，p1 先于 p3 实现）；
      `module.json5.hbs:64-68` 权限统一 `"when": "inuse"`；CI `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/
      `OHOS_DEPS_ARCHIVE_URL` 契约。
    - 20.2 平台限制与审计「无法判定项」清单（保持不硬造，状态「待真机验证」）：根窗口
      `headless=true`、拖拽 overlay、`with_window_id`/`with_bridge_runtime`、
      `transparent`/`with_devtools(true)`/`with_background_color`、`spawn_blocking_io` 与 NAPI 线程、
      autostart/权限/通知/状态栏插件真实系统行为、`set_always_on_top` SubWindow 拒绝路径、
      `aa process` 拉起 bftpd 与 ps 时序、`ftpget -M` 创建沙箱目录、`aa start --ps dioxus.args` 端到端、
      沙箱回落路径设备侧写入可行性、Unix SDK `llvm/bin/lldb-server` 目标 ABI（设计不依赖宿主
      `llvm/bin/lldb-server`）、占位图标 hvigor 打包/签名、ArkTS 无扩展名 import 解析。
    - 20.3 真机验证计划（每项：前置/步骤/预期/记录字段，状态统一 `[待真机验证]`）：列出 20.2 各项
      与 p3 改动相关验证（`ohos-ffi-demo` 自检、asset override 告警、native cfg 无 devtools 连接、
      OHOS provider 刷新）；不得写入未执行的 PASS 结论。
    - 20.4 占位示例、占位图标与外部 path 依赖说明：8 个占位示例名与 fallback 行为（未挂载
      `example-ohos-runner`）、占位 PNG 图标（`PLACEHOLDER_PNG`/1x1，引用 p1 记录，不硬造图标配置）、
      `packages/desktop/Cargo.toml` 外部 path 依赖与 CI 契约；`README.md`/`AGENTS.md` 更新摘要。
    - 20.5 host 验证记录（apply 阶段回填实际命令与结果；dioxus-native host 构建边界如触发则记录）。
  - `notes/ohos-setup.md` 末尾新增一节（如 `## r5 p3 核实记录：lldb-server 设备 ABI 与 session cache`）：
    记录上述 lldb-server 候选路径与 ABI 选择规则（aarch64/arm/x86_64，i686 显式错误，引用 p1
    设计 `openspec/changes/ohos-adaptation-fixes-r5-p1/design.md` 为最终常量权威）、
    `ohos_session_cache_dir()`/`ohos_asset_override_dir()` 回落目录与 `SESSION_CACHE_DIR` 优先级
    （以 p1 设计为准，不复制私钥/签名材料）。
  - `notes/ohos-status-report.md`：仅在顶部追加 2-3 行「最新记录见 manual-tests-ohos.md 第二十章与
    ohos-setup.md r5 p3 节」指引，不改写 2026-12-10 历史内容。
- **状态纪律**：所有未在真机执行项标注 `[待真机验证]`；第二十章「待真机验证」出现不少于 10 次；
  20.3 设备验证计划小节不出现 `PASS` 字样；`[device]` 任务仅在真机执行后回填设备型号/系统版本/
  日期/hilog 摘录，否则保持原状态。

### D12 文档边界与一致性
- **决策**：所有入库文档修改（README/AGENTS/示例/Cargo.toml 注释）只陈述可从代码、CI 文件或
  roadmap 已核实结论追溯的事实；命令/路径使用仓库相对路径或通用占位（`<name>`、`<target>`）；
  不引用 `signing/`，不写个人绝对路径。`examples/ohos/README.md` 保持既有布局/覆盖说明，新增内容
  与 README 不矛盾。

### D13 验证与对抗性策略
- **决策**：按「先写测试（红灯）→ 实现 → 绿灯」组织任务；除 happy-path 外必须包含反例/守卫：
  - 源码守卫统一约定：`include_str!` 读取源码后先 `split("#[cfg(test)]").next()` 只取生产段（沿用
    `packages/desktop/src/ffi_ohos.rs:162` 先例），避免测试代码中的断言字面量被自匹配；读取文档
    或测试文件自身时同样取生产段，或在测试中拼装 needle。例外：`ffi/ohos.rs` 顶部有 `#[cfg(test)]`
    条件导入而非尾部 `mod tests`，按首个 `#[cfg(test)]` 切分会截断生产段，T13 改为截取到测试专用
    helper 块 `#[cfg(test)]\nstruct ArktsInput` 之前并在测试内注明原因。
  - 宏展开快照：`ohos_ffi_macro_only_ohos_cfg`（2 处 cfg）、`ohos_ffi_macro_no_host_code_tokens`、
    `ohos_ffi_non_ohos_generates_no_items`。
  - 错误文案精确测试：`ohos_invoker_missing_error_message_is_stable`；ArkTS 拒绝矩阵断言错误文本。
  - 哈希固定向量 + 长度前缀歧义对 + 跨平台前缀一致性 + 源码无 `DefaultHasher`。
  - 源码守卫：`linker.rs` 无 `if false`；`asset-resolver` 无 `allow(dead_code)` 与 cfg 门控；
    `native` 4 处 cfg 含 `not(target_env = "ohos")` + 目标组合表。
  - 文档检查：README/AGENTS/示例/Cargo.toml 注释/notes 章节的脚本化 grep 断言（含「不含个人
    绝对路径/`signing/`」反例断言）。
  - 行为回归：`cargo run --no-default-features --example window_popup` fallback 文案；OHOS target
    `cargo check`；`host-check.ps1` 全矩阵。
- **覆盖率口径**：基线 `9ab671110`，llvm-cov 增量统计 host 可插桩新增/修改生产行，排除
  `#[cfg(test)]` 模块与测试文件；`#[cfg(target_env = "ohos")]` 分支（`to_ohos_load_asset` 的
  OHOS 调用、`ohos_resource`）与生成代码分支在报告中列明为平台不可达；目标 ≥80%，不足则补 UT
  或记录豁免理由。

## Risks / Trade-offs

- **p3 行数下限风险**：p3 以清理/文档为主，生产代码净增少（大量删除）；为满足 roadmap 预估
  ≈1100~1500 行 Rust（生产 ~450 + UT ~600）及三条质量主线，本设计在 manganis/asset-resolver/native
  每个清理点都配套文档守卫、正反矩阵、固定向量、源码守卫与 cfg 组合测试，并在 notes 增加完整
  第二十章与 ohos-setup 节（非 Rust 改动另计）。若实际 Rust diff 仍低于 1000 行，应在交付说明中
  如实列出原因（清理类净删除），不以注水代码凑行数。
- **`plugin_hash` 改算法**：生成模块名与 `__ASSETS__<hash>` 符号后缀全部变化；同一次构建内模块名
  与元数据符号同源，无跨构建持久化约定。风险在于硬编码旧 hash 的测试/快照——已核对仅
  `ohos_ffi_module_name_is_unique_per_plugin` 与 `ut_ffi_module_ident_uses_same_hash_as_metadata`
  做格式/一致性断言，无固定旧值；实现时用 `cargo test -p manganis-macro` 全量回归。
- **移除 `Platform*` 公开类型**：潜在下游破坏；已全仓 grep 确认零消费（仅归档 openspec 文档提及），
  `cargo check` 覆盖 `manganis-core`/`manganis`/`manganis-macro`/`dioxus-cli`。`Platform` 名称与 CLI
  自有枚举同名，任务中需用精确路径 grep 避免误判。
- **`packages/desktop/Cargo.toml:73-86` 归属冲突**：roadmap p3 目标提到该处外部 path 依赖说明，
  但 p3 文件归属排除 `packages/desktop/**`。本设计不修改该文件，改在 README 与 notes 记录；
  若 PM 要求 Cargo.toml 内注释，需 p2 在实现期补充（记入 concerns）。
- **`dioxus-native` host 可构建性**：依赖 blitz/winit/anyrender_vello，Windows host 预期可编译但
  未在基线验证；若构建失败（上游平台问题），按 D8 边界记录并以源码守卫脚本验证 cfg，不伪造
  `cargo test -p dioxus-native` 通过。
- **OHOS 专属分支 host 不可插桩**：`to_ohos_load_asset` 的 OHOS 分支、`ohos_resource`、
  `to_ohos_load_asset_exists` 只能靠 `host-check.ps1` 的 `runner ohos target` 编译验证与真机项；
  覆盖率报告需列明。`read_ohos_debug_override` 的 host 测试覆盖其逻辑主体。
- **notes 引用 p1 最终常量**：p3 实现串行在 p1 之后，任务要求先读 p1 设计/实现再写 session cache/
  asset override 最终目录；若 p1 尚未落地（设计期），notes 中以 roadmap 结论 + p1 设计引用为准，
  不编造具体路径。
- **文档检查脆弱性**：grep 断言依赖关键字；设计已固定关键字（如 `failed to read OHOS asset
  override`、`not(target_env = "ohos")`、`no OpenHarmony backend`），任务中若实现文案微调需同步
  spec/design/tasks 与测试。
- **不伪造 PASS**：真机项 `[device]` 在无设备/未执行时保持「待真机验证」；host 验证记录与设备
  验证计划分节，避免混写。

## Test Design

### 测试策略
- manganis 宏/运行时：host `cargo test -p manganis-macro -p manganis -p manganis-core`；宏展开
  断言使用现有 `parse_arkts_and_generate` + `TokenStream::to_string()` 快照风格；文档守卫用
  `include_str!` 读取源码/文档并断言关键短语存在/过期短语不存在；哈希用固定向量。
- 源码守卫约定：`include_str!` 读取源码后先 `split("#[cfg(test)]").next()` 只取生产段（沿用
  `packages/desktop/src/ffi_ohos.rs:162` 先例），避免测试代码中的断言字面量被自匹配；读取文档
  或测试文件自身时同样取生产段，或在测试中拼装 needle。
- asset-resolver：host `cargo test -p dioxus-asset-resolver --features native`（含 util/native
  tests，临时目录用 `std::env::temp_dir()`）；默认 feature 回归；OHOS cfg 编译由
  `host-check.ps1` 的 `runner ohos target` 覆盖。
- native：host `cargo test -p dioxus-native --lib`（源码守卫 + 目标组合表）；若 host 构建受阻按
  D8 边界记录并运行 PowerShell 源码守卫脚本。
- 示例/文档：`cargo metadata --no-deps`、`cargo run --no-default-features --example window_popup`、
  OHOS target `cargo check` 与文件内容检查脚本（关键字 + 反例：无个人绝对路径/`signing/`）。
- notes：文件内容检查（章节标题、关键字、`[待真机验证]` 次数 ≥10、设备计划小节无 `PASS`）。
- 覆盖率口径：基线 `9ab671110`，排除 `#[cfg(test)]` 与测试文件，平台专属分支列明，目标 ≥80%。

### Spec → Test 映射表

| 测试 ID | 规格场景 | 类型 | 位置 / 命令 | 预期值（可追溯） |
|---|---|---|---|---|
| T1 | manganis-ffi: 文档声明与实现一致 | 文档守卫 UT | `manganis-macro/src/ffi/ohos/tests.rs` `ohos_ffi_doc_matches_arkts_implementation` | `lib.rs` 含 `Arguments accept scalar types`、`Result<Ok, String>`、`on other targets no items are generated`、``unit structs with `new() -> Result<Self, String>` ``；不含 ``Arguments accept `String` and `&str` ``、``on other targets it is a no-op``、``Option<T>` where T is supported`` |
| T2 | manganis-ffi: 文档列出的类型全部可生成 | UT | `ohos_ffi_documented_types_generate` | 参数 16 项（`bool`/`i8`/`i16`/`i32`/`i64`/`u8`/`u16`/`u32`/`u64`/`f32`/`f64`/`String`/`&str`/`Option<bool>`/`Option<i32>`/`Option<String>`）与返回 12 项（`()`/`bool`/`i32`/`u64`/`f64`/`String`/`Option<i32>`/`Option<String>`/`Result<i32, String>`/`Result<(), String>`/`Result<Option<String>, String>`/`Result<String, String>`）均生成 `Ok`，含 `pub async fn` 与 `Result < ... , String >` |
| T3 | manganis-ffi: 文档外类型均被拒绝 | UT | `ohos_ffi_documented_rejections` | `Option<&str>`/`Option<Option<i32>>`/opaque ref 普通参数 → `Unsupported ArkTS argument type`；`&str`/`Result<i32, i64>`/`Result<i32, &str>`/`Result<Result<i32, String>, String>` 返回 → `Unsupported ArkTS return type`；`this: &Unknown` → `Unknown receiver type: Unknown`；`pub type _Foo;` → `Invalid ArkTS plugin name: _foo` |
| T4 | manganis-ffi: 非 OHOS 不生成任何项 | UT | `ohos_ffi_macro_only_ohos_cfg` + `ohos_ffi_non_ohos_generates_no_items` | `cfg (target_env = "ohos")` 计数 == 2；`mod __ffi_ohos_` 前无 `invoke_plugin_method`/`ensure_available`；无 `block_on` |
| T5 | manganis-ffi: 固定哈希向量 | UT | `ohos_plugin_hash_fixed_vectors` | `("/src/ohos","echo")=c1605a6cf503c1d6`、`("/src/ohos","ping")=ee71791e52853d33`、`("/src/other","echo")=b195014620ff34ea`、`("/src/ohos","plugin")=b7a3d5495994c272`（FNV-1a 64，offset `0xcbf29ce484222325`，prime `0x100000001b3`，长度前缀） |
| T6 | manganis-ffi: 长度前缀无歧义 | UT | `ohos_plugin_hash_length_prefix_unambiguous` | `("/src/ab","c")=3d513fca1f6e5267`、`("/src/a","bc")=82ce0542f26600ef`、两者不等；`("","")=88201fb960ff6465` |
| T7 | manganis-ffi: 模块名与元数据符号共享哈希 | UT | `ohos_ffi_module_name_is_unique_per_plugin` + `ut_ffi_module_ident_uses_same_hash_as_metadata` + `ohos_plugin_hash_shared_across_platform_prefixes` | 同声明重复生成一致；模块后缀 == `__ASSETS__<hash>` 中 hash；不同插件/路径不同；`__ffi_ohos_`/`__ffi_android_`/`__ffi_darwin_` 后缀相同 |
| T8 | manganis-ffi: 文档与实现不依赖 DefaultHasher | 文档守卫 UT | `ohos_plugin_hash_doc_and_no_default_hasher` | `ffi/ohos.rs` 生产段不含 `DefaultHasher` 与 `std::hash::Hash`；`plugin_hash` 文档含 `FNV-1a`、`deterministic`、`not cryptographic` |
| T9 | manganis-ffi: 错误文案精确指向 set_invoker | UT | `manganis/src/ohos/tests.rs` `ohos_invoker_missing_error_message_is_stable` | 精确等于 ``manganis OHOS FFI invoker is not available; install one via `set_invoker` from the desktop runtime``；含 `` `set_invoker` ``；不含 `install_ohos_ffi_invoker` |
| T10 | manganis-ffi: 已安装/清理行为保持 | UT | `ohos_invoker_set_replace_clear` | `set_invoker` 后 `ensure_available()==Ok(())`；`clear_invoker()` 后返回 T9 同一错误文本 |
| T11 | manganis-ffi: 资产 link section 输出保持 | UT | `manganis-macro/src/linker.rs` `linker_asset_section_output_unchanged` | 输出含 `export_name = "__ASSETS__deadbeef"` 与 `export_name = "__MANGANIS__deadbeef"`；不含 `used` |
| T12 | manganis-ffi: 内部 helper 保留 used | UT | `linker_inner_section_keeps_used` | `generate_link_section_inner` 输出 `# [used]` 出现 2 次 |
| T13 | manganis-ffi: 源码无 if false 死分支 | 源码守卫 UT | `linker_source_has_no_dead_branch` | `include_str!("linker.rs")` 生产段（`split("#[cfg(test)]").next()`）不含 `if false`、`used_attr` |
| T14 | manganis-ffi: 平台模型类型已移除且 OHOS 元数据保留 | UT + 全仓检查 | `ohos_plugin_metadata_const_new_fields`；`grep -rn "PlatformFlags\|PlatformIdentifiers\|manganis_core::Platform\|manganis::Platform" packages/ examples/`；`cargo check -p manganis-core -p manganis -p manganis-macro -p dioxus-cli` | grep 无匹配（exit 1 视为通过，归档 openspec 文档不计）；`OhosPluginMetadata::new("echo", "/src/ohos")` 字段一致；`SymbolData::OhosPlugin` 匹配成功；check exit 0 |
| T15 | manganis-ffi: host 构建不依赖 OHOS 运行时 | 命令验证 | `cargo check -p ohos-ffi-demo` | exit 0 |
| T16 | manganis-ffi: OHOS 构建产物含插件与资产 | 命令/文件检查 | OHOS 构建 `ohos-ffi-demo` 后检查 `entry_ets/ffi/{ManganisFfiPlugin.ets,ffi_registry.ets,plugins.ets}`、`entry_ets/plugins/echo/Index.ets`、rawfile `assets/hello-*.txt` | 文件存在且 `plugins.ets` 含 `registerFfiProvider("echo", create_echo());` |
| T17 | manganis-ffi: 真机自检与手动记录 | `[device]` | 真机运行 `ohos-ffi-demo`，结果记入第二十章 | hilog 含 `DioxusFfiSelfCheck`、`ffi=echo:ping`、`asset_bytes=14`；未执行保持「待真机验证」 |
| T18 | asset-resolution: 覆盖文件可读返回字节 | UT | `asset-resolver/src/native.rs` `ut_read_ohos_debug_override_reads_existing_file` | 临时目录 `hello.txt = b"hi"` → `Some(b"hi")`；warn 调用 0 次 |
| T19 | asset-resolution: 覆盖文件缺失静默回落 | UT | `ut_read_ohos_debug_override_missing_returns_none` | 空目录 → `None`；warn 0 次；`to_ohos_load_asset` 生产段含 `ohos_resource::read_rawfile(&normalized)` |
| T20 | asset-resolution: 覆盖读取失败告警并回落 | UT | `ut_read_ohos_debug_override_read_error_warns_and_falls_back` | 覆盖路径为目录 → `None`；warn 1 次；消息含 `failed to read OHOS asset override`、覆盖路径、`falling back to rawfile` |
| T21 | asset-resolution: OHOS 读取路径使用告警 helper | 源码守卫 UT | `ut_ohos_load_asset_uses_debug_override_helper` | `include_str!("native.rs")` 生产段中 `to_ohos_load_asset` 含 `read_ohos_debug_override`、`tracing::warn!`、`ohos_resource::read_rawfile` |
| T22 | asset-resolution: slot 仅保留生产方法语义 | UT | `asset-resolver/src/util.rs` `ut_refreshable_slot_replace_with` + `ut_refreshable_slot_non_clone_provider` | `new` 后 `with==None`；`replace(1)`→`Some(1)`；`replace(2)`→`Some(2)`；非 Clone provider 第二次 replace 后 `with` 返回 `101` |
| T23 | asset-resolution: 模块 cfg 门控且无 allow(dead_code) | 源码守卫 UT + 命令 | `ut_asset_resolver_has_no_dead_code_allow`；`cargo test -p dioxus-asset-resolver --features native`；`cargo check -p dioxus-asset-resolver --features native` | `lib.rs`/`util.rs`/`native.rs` 生产段不含 `allow(dead_code)`；`mod util` 为 `#[cfg(all(feature = "native", any(target_env = "ohos", test)))]`；两 helper 为 `#[cfg(any(target_env = "ohos", test))]`；`read_ohos_debug_override` 为 `#[cfg(any(all(target_env = "ohos", debug_assertions), test))]`；测试通过且无 dead_code 警告 |
| T24 | asset-resolution: OHOS provider 刷新仍可用 | OHOS 编译检查 + 既有设备用例 | `host-check.ps1` `runner ohos target`；既有 `set_ohos_resource_manager_provider` 用例 | `cargo check -p example-ohos-runner --target aarch64-unknown-linux-ohos --features "mobile autotest"` exit 0；设备项「待真机验证」 |
| T25 | native: 所有 hot-reload cfg 含 not(target_env = "ohos") | 源码守卫 UT | `packages/native/src/lib.rs` `hot_reload_cfg_excludes_ohos_target_env` | `lib.rs` 与 `dioxus_application.rs` 生产段中 `feature = "hot-reload"` 计数分别 == 1 与 == 3，每处 cfg 均含 `not(target_env = "ohos")` |
| T26 | native: 目标组合求值排除 OHOS | UT | `hot_reload_enabled_predicate_matches_target_combinations`（谓词定义于 `#[cfg(test)] mod tests`） | `(linux,ohos,true,true)=false`、`(linux,"",true,true)=true`、`(android,"",true,true)=false`、`(ios,"",true,true)=false`、`(windows,"",true,true)=true`、`(windows,"",false,true)=false`、`(windows,"",true,false)=false` |
| T27 | native: 文档说明无 OHOS 后端 | 文档守卫 UT | `docs_describe_missing_ohos_native_backend` | `lib.rs` 生产段中存在以 `//!` 开头且含 `no OpenHarmony backend` 的文档行，且该行含 `target_env = "ohos"` |
| T28 | native: host 构建与测试不受影响 | 命令验证 | `cargo check -p dioxus-native`、`cargo test -p dioxus-native --lib`、`cargo clippy -p dioxus-native --all-targets -- -D warnings` | 全部 exit 0；3 个守卫 UT 通过（host 构建受阻时按 D8 记录边界并运行脚本守卫） |
| T29 | examples-feature-gating: 根 Cargo.toml 注释说明配置漂移 | 文件检查 + TOML 解析 | 根 `Cargo.toml` 中 `[features]` 上方与 08-apis `[[example]]` 段首新增的连续 `#` 注释块；`cargo metadata --no-deps` | 新增注释块合起来含 `default = ["desktop"]`、`--no-default-features --features mobile`、`required-features`、`裸 cargo`；26 个 08-apis 示例仍无 `required-features`；metadata exit 0 |
| T30 | examples-feature-gating: 占位示例模块文档说明平台支持 | 文件检查 | 8 个 `examples/08-apis/*.rs` | 每个 `//!` 含 `desktop`、`OpenHarmony`（或 `OHOS`）、`example-ohos-runner`；`wgpu_child_window` 含 `gpu` |
| T31 | examples-feature-gating: 占位行为与 fallback 提示不变 | 命令验证 | `cargo run --no-default-features --example window_popup`；`cargo check --no-default-features --features mobile --example wgpu_child_window --target aarch64-unknown-linux-ohos` | exit 0；stderr 含 ``window_popup example requires the `desktop` feature``；OHOS check exit 0 |
| T32 | workspace-docs: README 包含仓外依赖与覆盖方式 | 文件检查 | `README.md` | 含 `../deps-tauri3`、`[patch]`、`path override`；不含 `D:\`、`C:\Users`、`/home/`、`signing/` |
| T33 | workspace-docs: README 说明 CI 依赖契约与示例命令 | 文件检查 | `README.md`、`examples/ohos/README.md`、3 个 `examples/ohos/*/Cargo.toml` | README 含 `OHOS_DEPS_REPO`、`OHOS_DEPS_REF`、`OHOS_DEPS_ARCHIVE_URL`、`ws/deps-tauri3`、`DIOXUS_OHOS_ABILITY_SRC`、`--no-default-features --features mobile`；examples/ohos README 含 `OHOS_DEPS_REPO`；3 个 Cargo.toml 均含 `deps-tauri3` 与 `examples/ohos/README.md`；无个人绝对路径/`signing/` |
| T34 | workspace-docs: AGENTS OHOS 说明 | 文件检查 | `AGENTS.md` | 含 `OpenHarmony`、`deps-tauri3`、`mobile`、`desktop`；不含个人绝对路径/`signing/` |
| T35 | workspace-docs: 第二十章含核实结论与真机计划 | 文件检查 | `notes/manual-tests-ohos.md` | 存在 `## 二十、` 标题；含 `aarch64-linux-ohos`、`llvm/lib/clang`、`hms/native/lldb`、`/system/bin/bftpd`、`ohos_asset_override_dir`、`ohos_session_cache_dir`、`usedScene`/`when`、`OHOS_DEPS_REPO`；「待真机验证」≥10 次 |
| T36 | workspace-docs: 平台限制与无法判定项如实标注 | 文件检查 | 第二十章限制/无法判定小节与设备计划小节 | 含 `headless`、拖拽 overlay、`with_window_id`、`transparent`、`spawn_blocking_io`、autostart、`set_always_on_top`、`ftpget -M`、`dioxus.args`、沙箱、`usedScene`、占位图标；设备计划小节不含 `PASS` |
| T37 | workspace-docs: ohos-setup 更新 lldb-server 与 session cache | 文件检查 | `notes/ohos-setup.md` | 含 `aarch64-linux-ohos`、`arm-linux-ohos`、`x86_64-linux-ohos`、`native/llvm/lib/clang`、`hms/native/lldb`、`lldb-server.exe`、`/system/bin/lldb-server` 不存在、`ohos_session_cache_dir`、`ohos_asset_override_dir`、p1 设计引用；无私钥内容 |
| T38 | workspace-docs: 占位示例/占位图标/外部依赖记录与历史报告 | 文件检查 | 第二十章 + `notes/ohos-status-report.md` | 列出 8 个占位示例名（custom_html/window_event/window_focus/window_popup/window_zoom/overlay/video_stream/wgpu_child_window）、占位图标说明、`packages/desktop/Cargo.toml` 外部 path 依赖说明；ohos-status-report 顶部含最新记录指引且 2026-12-10 历史内容保留 |
| T39 | manganis-ffi: 生成 OHOS 门控代码 | UT | `ohos_ffi_macro_only_ohos_cfg` | 输出仅含 2 处 `cfg(target_env = "ohos")`（`mod __ffi_ohos_` 与 `pub use __ffi_ohos_`），不含 `target_os = "android"`、`jni`、`objc2` |
| T40 | manganis-ffi: 非 OHOS 平台无生成调用 | UT + 命令 | `ohos_ffi_non_ohos_generates_no_items`；`cargo check -p ohos-ffi-demo` | 生成项全部位于 2 处 cfg 项内；host check exit 0 且不引用 `manganis::ohos` 运行时路径 |
| T41 | manganis-ffi: 非法 ABI 被拒绝 | UT | `ohos_ffi_rejects_non_arkts_abi` | `extern "Rust"` → 错误文本含 `'ArkTS'` |

### 测试基础设施与命令
```powershell
# host 测试（串行执行；先确认无并发 cargo）
cargo test -p manganis-macro
cargo test -p manganis
cargo test -p manganis-core
cargo test -p dioxus-asset-resolver --features native
cargo test -p dioxus-asset-resolver
cargo test -p dioxus-native --lib
cargo check -p dioxus-native
cargo clippy -p manganis-macro -p manganis -p manganis-core -p dioxus-asset-resolver --all-targets -- -D warnings
cargo check -p ohos-ffi-demo
cargo metadata --no-deps --format-version 1 > $null
cargo run --no-default-features --example window_popup
# OHOS target（先加载环境）
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
cargo check --no-default-features --features mobile --example wgpu_child_window --target aarch64-unknown-linux-ohos
D:\xuqiu\dioxus-ohos\scripts\host-check.ps1
# 覆盖率（llvm-cov，基线 9ab671110；排除测试模块与平台专属分支并列明）
```
- 覆盖率工具：`cargo llvm-cov`（与 r4 相同口径）；报告保存/记录于交付说明，不新增入库文件。
- 源码/文档检查脚本：PowerShell 内联 `Select-String` 断言关键字存在/不存在（不新增仓内脚本文件，
  避免范围外改动；脚本片段记录在 tasks/交付说明）。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
