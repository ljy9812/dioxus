# Proposal

## Why

`ohos-adaptation-gap-audit.md` 在 r4 同步后的基线上仍列出 p3 归属的文档漂移与代码卫生问题：
`#[manganis::ffi]` 宏文档与 ArkTS 实现不一致（支持类型、非 OHOS 行为、opaque 类型均过时）；
`plugin_hash` 文档宣称 "Stable" 却基于跨 Rust 版本不保证稳定的 `DefaultHasher`；manganis OHOS
invoker 缺失错误文案指向不存在的 `install_ohos_ffi_invoker`；`linker.rs` 残留 `if false` 死分支；
`manganis-core` 的 `Platform`/`PlatformFlags`/`PlatformIdentifiers` 零消费方；`asset-resolver` 的
debug 覆盖读取失败静默吞错、`RefreshableSlot::clear`/`get_cloned` 为测试专用死代码且用
`allow(dead_code)` 兜底；`dioxus-native` 的 hot-reload cfg 未排除 OHOS（OHOS 目标同时满足
`target_os = "linux"` 且无 native 后端）；08-apis 占位示例与根 `Cargo.toml` 的
`required-features` 漂移缺少说明；README/AGENTS 缺少 CI `deps-tauri3` 契约；审计报告「无法判定项」
与平台限制项尚未汇总进 `notes/manual-tests-ohos.md`，`notes/ohos-setup.md` 缺少 lldb-server
设备 ABI 路径与 session cache 回落目录说明。

## What Changes

- **manganis 宏文档与代码一致性**：重写 `#[manganis::ffi]` 的 ArkTS 文档（参数/返回类型精确集合、
  `Result<Ok, String>` 语义、receiver 与插件名规则、opaque 类型生成单元结构体、非 OHOS 不生成任何项
  而非 no-op），并加文档漂移守卫测试。
- **`plugin_hash` 稳定性**：以无依赖 FNV-1a 64-bit（长度前缀编码 `source_path` + `plugin_name`）
  替换 `DefaultHasher`，保持 16 位小写十六进制输出与模块名/元数据符号共享哈希，固定期望值向量与
  无歧义性测试；更新文档为确定性而非密码学安全。
- **错误文案对齐**：`manganis::ohos` invoker 缺失错误改为指向公开 API `set_invoker`，删除
  `install_ohos_ffi_invoker` 引用，加精确文案测试。
- **代码卫生**：移除 `linker.rs` 的 `if false` 死分支（输出 token 不变）；**BREAKING** 移除
  `manganis-core::ffi` 中零消费的 `Platform`、`PlatformFlags`、`PlatformIdentifiers` 及对应测试
  （保留 `OhosPluginMetadata` 与 `SymbolData::OhosPlugin`）；移除 `RefreshableSlot::clear`/
  `get_cloned` 与 `allow(dead_code)`，将 `mod util` 与 OHOS 专用 helper 改为
  `cfg(any(target_env = "ohos", test))` 门控；修正旧 spec 中仍声称 `Platform::Ohos` 存在的过期需求。
- **asset-resolver debug 覆盖告警**：新增可 host 测试的 `read_ohos_debug_override` helper，
  覆盖文件存在但读取失败时通过回调记录告警并回落 rawfile，缺失时静默回落。
- **native hot-reload 门控**：`packages/native` 4 处 hot-reload cfg 增加 `not(target_env = "ohos")`，
  补充文档与源码守卫/组合表测试。
- **示例与文档说明（仅注释/文档，不改行为）**：8 个 08-apis 占位示例追加平台支持说明；根
  `Cargo.toml` 增加 `default = ["desktop"]` 与 08-apis 无 `required-features` 的注释；`README.md`
  补充 CI `OHOS_DEPS_REPO`/`OHOS_DEPS_REF`/`OHOS_DEPS_ARCHIVE_URL` 契约与示例构建命令；`AGENTS.md`
  增加最小 OHOS 说明；`examples/ohos/README.md` 指向 CI 契约。
- **记录文档**：`notes/manual-tests-ohos.md` 新增第二十章，汇总审计「无法判定项」、平台限制项、
  核实结论与真机验证计划（如实标注「待真机验证」）；`notes/ohos-setup.md` 补充 lldb-server 设备
  ABI 路径与 session cache/asset override 回落目录（以 p1 设计为准）。

## Capabilities

### New Capabilities
- `ohos-native-hot-reload-gating`: `dioxus-native` 的 hot-reload 编译门控在 OHOS 目标上排除，
  并附源码守卫与目标组合测试。

### Modified Capabilities
- `ohos-manganis-ffi`: 宏文档与 ArkTS 实现一致；`plugin_hash` 改为确定性 FNV-1a 并固定向量；
  非 OHOS 声明不生成任何项；invoker 缺失错误指向 `set_invoker`；`linker.rs` 无死分支；
  `manganis-core` 移除零消费平台模型。
- `ohos-asset-resolution`: OHOS debug 资产覆盖读取失败告警并回落 rawfile；`RefreshableSlot`
  移除测试专用方法且无 `allow(dead_code)`。
- `ohos-examples-feature-gating`: 08-apis 占位示例平台说明与根 `Cargo.toml` 配置漂移注释
  （行为与构建结果不变）。
- `ohos-workspace-docs`: README 的 CI 仓外依赖契约与示例命令、AGENTS OHOS 说明、
  `notes/manual-tests-ohos.md` 第二十章与 `notes/ohos-setup.md` 核实记录。

## Impact

- 代码范围：`packages/manganis/manganis-macro/src/{lib.rs,ffi/ohos.rs,ffi/ohos/tests.rs,linker.rs}`、
  `packages/manganis/manganis/src/{ohos.rs,ohos/tests.rs}`、
  `packages/manganis/manganis-core/src/ffi.rs`、
  `packages/asset-resolver/src/{native.rs,util.rs,lib.rs}`、
  `packages/native/src/{lib.rs,dioxus_application.rs}`、
  `examples/08-apis/{custom_html,window_event,window_focus,window_popup,window_zoom,overlay,video_stream,wgpu_child_window}.rs`、
  根 `Cargo.toml`（仅注释）、`README.md`、`AGENTS.md`、`examples/ohos/README.md`；
  仓外 `notes/{manual-tests-ohos.md,ohos-setup.md}`。
- 不修改 `packages/cli/**`、`packages/cli-config/**`（p1）、`packages/desktop/**`、`packages/dioxus/**`（p2）
  与 `deps-tauri3/**`；不触碰 `signing/`；不改变 08-apis feature/示例行为，不恢复 `required-features`。
- 破坏性：`manganis-core` 移除 `Platform`/`PlatformFlags`/`PlatformIdentifiers` 公开类型（全仓零消费，
  仅归档 openspec 文档引用）；`plugin_hash` 数值变化会改变生成模块名/符号后缀（同一次构建内自洽，
  无持久化兼容要求）。
- 验收门：`scripts/host-check.ps1`、`cargo test -p manganis-macro -p manganis -p manganis-core -p dioxus-asset-resolver -p dioxus-native`、
  `cargo clippy -p manganis-macro -p manganis -p manganis-core -p dioxus-asset-resolver --all-targets -- -D warnings`、
  host 可插桩增量覆盖率 ≥80%、对抗性审查；真机/平台限制项如实标注「待真机验证」。
