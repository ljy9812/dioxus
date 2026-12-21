# ohos-cli-serve-hmr Specification

## Purpose
定义 `dx serve --platform ohos` 的真机热重载链路契约（devserver WebSocket 连接、RSX 模板热
重载、Rust 全量重建/重装/重启、启动日志与重建前停止旧进程）、`--hot-patch` 在 OHOS 的明确
拒绝，以及可重复的脚本化手动验证流程与归档要求。

## Requirements

### Requirement: OHOS debug `dx serve` HMR 全链路

`dx serve --platform ohos`（debug 构建）SHALL 完成：构建 OHOS 应用、为 devserver 端口建立
设备反向转发（`hdc rport`）、把含 devserver 地址与构建标识的会话 `.env` 推送到设备并启动
安装好的 signed HAP、由 `EntryAbility` 拉起应用；应用 SHALL 通过 `/_dioxus` WebSocket
连接 devserver。仅修改 RSX 模板内容且模板 diff 可用时，devserver SHALL 推送模板热重载消息
使页面更新而不重新构建、不重装、不重启应用；修改 Rust 文件中非 RSX 内容时 SHALL 触发全量
重建，并在构建完成后重装 HAP、重启应用并重新建立 devserver 连接。资源文件热重载 SHALL
沿用既有 OHOS 资产推送路径。HMR 连接仅在 debug 构建且启用 devtools 时生效；release 构建
SHALL NOT 被视为支持 HMR，并应在文档中说明。

#### Scenario: 首次 serve 启动并连接 devserver
- **WHEN** 在 OHOS 设备上执行 `dx serve --platform ohos`（debug，应用启用 devtools 且存在有效签名）
- **THEN** 应用安装并启动成功后日志出现 `OpenHarmony app launched`，随后 devserver 新连接日志出现 `Devtools client connected`

#### Scenario: RSX 模板修改热重载不重装
- **WHEN** serve 运行中仅修改页面 RSX 模板中的静态文本（如 `src/views/home.rs` 的 `h1` 文本）
- **THEN** 日志出现 `Hotreloading:` 且包含对应文件，`OpenHarmony app launched` 与 `Devtools client connected` 计数不增加，页面显示更新后的文本

#### Scenario: 非 RSX Rust 修改触发全量重建与重装
- **WHEN** serve 运行中修改 Rust 源文件的非 RSX 内容（如增改一个常量或非模板表达式）
- **THEN** 触发全量重建，完成后日志新增一次 `OpenHarmony app launched` 与一次新的 `Devtools client connected`，设备上运行新构建的应用

#### Scenario: release 构建不支持 HMR 需文档化
- **WHEN** 阅读 OHOS serve/HMR 文档或检查 release 构建条件
- **THEN** 文档明确说明 HMR 需要 debug 构建与 devtools（`debug_assertions` + `devtools`），release 不建立热重载连接

### Requirement: OHOS 启动卫生与可观测日志

在 OHOS 上安装并启动 HAP 之前，`dx` SHALL 对目标 bundle 执行 `aa force-stop` 以停止可能仍在
运行的旧实例，并 SHALL 容忍该命令失败（例如应用未运行时）继续安装；成功完成 `aa start` 后
SHALL 输出包含 `OpenHarmony app launched` 的信息级日志，启动流程失败时 SHALL 输出包含
`Failed to launch OpenHarmony app` 的错误日志。devserver 接受新的 devtools WebSocket 连接时
SHALL 输出包含 `Devtools client connected` 的信息级日志。上述日志标记 SHALL 在非 TUI 输出中
可被脚本捕获。

#### Scenario: 重建前停止旧进程
- **WHEN** 全量重建完成并再次安装启动 OHOS 应用
- **THEN** 安装前执行 `aa force-stop <bundle>`，旧应用实例被停止，新启动实例独占运行

#### Scenario: force-stop 失败容忍
- **WHEN** 应用尚未运行或 `aa force-stop` 返回非零
- **THEN** `dx` 不因此中止流程，继续推送 `.env`、安装与 `aa start`

#### Scenario: 启动失败可见
- **WHEN** `hdc install` 或 `aa start` 等启动步骤失败
- **THEN** 日志输出包含 `Failed to launch OpenHarmony app` 的错误并附带失败原因

### Requirement: 脚本化 HMR 手动验证流程

工作区 SHALL 提供 `scripts/ohos-serve-hmr-smoke.ps1`：以 `example-ohos-runner`（复用
`signing/example-ohos-runner` 签名材料，只读）准备并启动 `dx serve --platform ohos`，等待
首次 `OpenHarmony app launched` 与 `Devtools client connected`；备份并修改
`src/views/home.rs` 的 RSX 文本验证热重载且不重装；再修改非 RSX Rust 内容验证全量重建/重装/
重连；在 `finally` 中恢复源文件、停止 `dx` 进程、按参数清理设备应用。脚本 SHALL 写出 serve
日志与含各断言结果的 `summary.json`；全部断言通过 exit 0，任一超时/断言失败 exit 1 并保留
失败日志；人工目视页面结果 SHALL 记入 `notes/manual-tests-ohos.md`，脚本不把未目视项记为
自动 PASS。

#### Scenario: HMR 冒烟全部通过
- **WHEN** 在签名有效且设备可用的环境运行 `scripts/ohos-serve-hmr-smoke.ps1`
- **THEN** 脚本完成 RSX 热重载与全量重建两阶段断言，恢复源文件，写出日志与 `summary.json`（包含 `rsxHotReload`、`fullRebuild`、`launchedCount`、`connectedCount`、`result`），返回 exit 0

#### Scenario: HMR 失败时恢复现场并返回失败
- **WHEN** 等待连接、热重载或全量重建任一阶段超时或标记缺失
- **THEN** 脚本在 `finally` 中恢复 `home.rs` 原始内容并停止 `dx`，写出失败日志与 summary，返回 exit 1，不伪造 PASS

#### Scenario: HMR 手动结果入档
- **WHEN** 检查 `notes/manual-tests-ohos.md`
- **THEN** 存在 `Toolchain` 章节中的 `toolchain.hmr_rsx` 与 `toolchain.hmr_rebuild` 行，备注记录脚本运行日期、设备序列号与目视结果（或显式未验证/豁免原因）

### Requirement: OHOS 目标支持 `--hot-patch` 门控
`dx serve`/`dx tools hotpatch` 的 hotpatch 支持判定 SHALL 通过穷举目标格式的 `hotpatch_target_supported(bundle)` 完成，所有 `BundleFormat` 变体（`Web, MacOS, Windows, Linux, Server, Ios, Android, Ohos`）SHALL 返回 `true`；`validate_hotpatch_support(bundle, enabled)` 仅在 `enabled && !hotpatch_target_supported(bundle)` 时报错（信息为 `Hot-patching is not supported for the {bundle:?} target`）。OHOS 启用 `--hot-patch` SHALL 通过校验并进入 Thin/patch 构建流程。

#### Scenario: OHOS 启用 hot-patch 通过校验
- **WHEN** 以 OHOS 目标调用 `validate_hotpatch_support(BundleFormat::Ohos, true)` 或执行 `dx serve --platform ohos --hot-patch`
- **THEN** 返回 `Ok(())`，不再出现旧的 `Hot-patching (--hot-patch) is not supported for the OpenHarmony target` 错误

#### Scenario: 支持矩阵覆盖所有格式
- **WHEN** 遍历所有 `BundleFormat` 变体（含 `MacOS`、`Ohos`）调用 `hotpatch_target_supported`
- **THEN** 每个变体均返回 `true`，且实现为无通配的穷举 match

#### Scenario: 禁用 hot-patch 与其他格式不受影响
- **WHEN** 以 OHOS 且 `enabled = false`，或其他格式且 `enabled = true` 调用校验
- **THEN** 均返回 `Ok(())`

### Requirement: subsecond OHOS anchor 符号与引用

`subsecond` SHALL 定义并导出 `OHOS_ANCHOR_SYMBOL = "__dioxus_subsecond_anchor"`，在 `target_env = "ohos"` 下提供 `#[no_mangle] pub extern "C"` 的 anchor 函数；`anchor_symbol_for(is_ohos)` SHALL 在 OHOS 返回 anchor 符号字节串、其他平台返回 `b"main"`；`aslr_reference()` SHALL 通过惰性选择 helper `aslr_reference_with(is_ohos, anchor, main)` 选择地址（OHOS 返回 anchor 地址、其他返回 main 地址、wasm 保持 0），非选中提供方 MUST NOT 被调用；生产路径 SHALL 按 `target_env` 分派且 MUST NOT 包含 panic stub，不调用 `dlsym`。

#### Scenario: anchor 符号与偏移成功

- **WHEN** 检查 `anchor_symbol_for(true)`、`anchor_symbol_for(false)`，并调用 `anchor_offset(0x2000, 0x1000)` 与 `anchor_offset(0x1000, 0x1000)`
- **THEN** 分别得到 `b"__dioxus_subsecond_anchor"`、`b"main"` 与 `Ok(0x1000)`、`Ok(0)`

#### Scenario: ASLR 参考地址选择

- **WHEN** 以 `is_ohos = true` 调用 `aslr_reference_with(true, || 0x2000, || panic!("main must not be queried on OHOS"))`，并以 `is_ohos = false` 调用 `aslr_reference_with(false, || panic!("anchor must not be queried on non-OHOS"), || 0x1000)`
- **THEN** 分别为 `0x2000`（OHOS 取 anchor 地址）与 `0x1000`（其他平台取 main 地址），且未选中的提供方未被调用

### Requirement: subsecond 应用补丁按平台选择 anchor 并校验偏移
`apply_patch` SHALL 按平台选择 anchor 符号（OHOS 为 `__dioxus_subsecond_anchor`，其他平台保持 `main`）；符号查找失败 SHALL 返回 `PatchError::AnchorLookup { symbol, reason }`，偏移计算 `anchor_offset(runtime, link_time)` 在链接时地址为 0 或运行时地址小于链接时地址时 SHALL 返回 `PatchError::InvalidAnchor { runtime, link_time }`，不 panic、不回绕。

#### Scenario: 偏移非法明确报错
- **WHEN** 调用 `anchor_offset(0x1000, 0x2000)` 或 `anchor_offset(0x1000, 0)`
- **THEN** 均返回 `PatchError::InvalidAnchor { runtime: 0x1000, link_time }`，其 `to_string()` 分别为 `Invalid patch anchor address: runtime 0x1000 < link-time 0x2000` 与 `... < link-time 0x0`

#### Scenario: 符号查找失败返回 AnchorLookup
- **WHEN** 调用 `resolve_anchor_with(b"__dioxus_subsecond_anchor", || Err("missing symbol".into()))` 与 lookup 返回 `Err("symbol handle has no raw pointer".into())`
- **THEN** 均返回 `PatchError::AnchorLookup { symbol: "__dioxus_subsecond_anchor", reason }`，显示文本为 `Failed to resolve anchor symbol '__dioxus_subsecond_anchor': missing symbol`，不 panic

### Requirement: CLI patch sentinel 与偏移解析
CLI 热补丁管线 SHALL 使用平台 sentinel：`Environment::Ohos` 为 `__dioxus_subsecond_anchor`，Darwin/iOS 为 `_main`，其余为 `main`（OHOS 判定先于操作系统判定）。sentinel 查找与偏移 SHALL 由纯函数 `resolve_aslr_offset` 计算：缺失返回 `InvalidModule("failed to find '{sentinel}' symbol in patch")`，ASLR 参考地址小于 sentinel 地址返回包含 `ASLR reference is less than the {sentinel} symbol address` 的 `InvalidModule`。`compile_workspace_hotpatch` SHALL 传播 `PatchError` 而不使用 panic 式 `expect`。

#### Scenario: sentinel 矩阵
- **WHEN** 以 aarch64/armv7/x86_64/i686 的 `*-unknown-linux-ohos`、`aarch64-apple-darwin`、`aarch64-apple-ios`、`x86_64-unknown-linux-gnu`、`x86_64-pc-windows-msvc` 调用 `main_sentinel`
- **THEN** 分别返回 `__dioxus_subsecond_anchor`、`_main`、`main`

#### Scenario: 偏移解析精确错误
- **WHEN** 调用 `resolve_aslr_offset(None, 0x5000, "__dioxus_subsecond_anchor")` 与 `resolve_aslr_offset(Some(0x6000), 0x5000, "__dioxus_subsecond_anchor")`
- **THEN** 分别返回包含 `failed to find '__dioxus_subsecond_anchor' symbol in patch` 与 `ASLR reference is less than the __dioxus_subsecond_anchor symbol address: 5000 < 6000` 的 `InvalidModule`；`resolve_aslr_offset(Some(0x1000), 0x5000, ...)` 返回 `Ok(0x4000)`

### Requirement: CLI 为 OHOS 生成 weak anchor 桩符号
对 OHOS 目标，`create_undefined_symbol_stub` SHALL 在 `.text` 追加架构匹配的 `RET` 指令（AArch64 `[0xC0, 0x03, 0x5F, 0xD6]`，x86_64 `[0xC3]`；该函数顶部架构 match 对 Riscv64 等返回 `PatchError::UnsupportedPlatform(triple.to_string())`，Wasm32 等 `anchor_instruction_bytes` 返回 `None` 时返回含 `unsupported architecture for OHOS hot-patch anchor` 的 `InvalidModule`）并添加名为 `__dioxus_subsecond_anchor`、`weak = true`、`kind = Text`、指向该指令的符号；非 OHOS 目标 SHALL NOT 添加该符号。

#### Scenario: OHOS 桩符号为 weak RET
- **WHEN** 对 `aarch64-unknown-linux-ohos` 与 `x86_64-unknown-linux-ohos` triple 调用 `create_undefined_symbol_stub` 并解析生成的 object 文件
- **THEN** 存在 `__dioxus_subsecond_anchor` 符号且 `weak == true`、`kind == Text`，其值处字节分别等于 `[0xC0, 0x03, 0x5F, 0xD6]` 与 `[0xC3]`；对非 OHOS triple 不存在该符号

#### Scenario: 不支持的架构明确报错
- **WHEN** 对 `riscv64-unknown-linux-ohos` 调用 `create_undefined_symbol_stub`，并调用 `anchor_instruction_bytes(Riscv64)` / `anchor_instruction_bytes(Wasm32)`
- **THEN** 前者返回 `PatchError::UnsupportedPlatform("riscv64-unknown-linux-ohos")`，后者均返回 `None`

### Requirement: OHOS 链接参数导出 anchor 符号
CLI 的链接参数生成 SHALL 为 OHOS 目标导出 `__dioxus_subsecond_anchor`：Thin GNU 链接经 `thin_gnu_export_args(is_ohos)` 追加 `-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor`（非 OHOS 不追加）；Fat 链接经 `fat_link_export_args(flavor, is_ohos)` 在 Gnu+OHOS 同时导出 `main` 与 anchor，Gnu 非 OHOS 仅导出 main，Darwin `-Wl,-exported_symbol,_main`，Msvc `/HIGHENTROPYVA:NO` + `/EXPORT:main`，WasmLld/Unsupported 返回空。

#### Scenario: Thin 链接 OHOS 导出 anchor
- **WHEN** 调用 `thin_gnu_export_args(true)` 与 `thin_gnu_export_args(false)`
- **THEN** 分别返回 `["-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor"]` 与 `[]`

#### Scenario: Fat 链接导出矩阵
- **WHEN** 以各 `LinkerFlavor` 与 `is_ohos` 组合调用 `fat_link_export_args`
- **THEN** Gnu+OHOS 为 `["-Wl,--export-dynamic-symbol,main","-Wl,--export-dynamic-symbol,__dioxus_subsecond_anchor"]`，Gnu 非 OHOS 仅每项含 `main`，Darwin 为 `["-Wl,-exported_symbol,_main"]`，Msvc 为 `["/HIGHENTROPYVA:NO","/EXPORT:main"]`，WasmLld/Unsupported 为 `[]`

### Requirement: OHOS hotpatch 资产与补丁设备 staging
OHOS 目标的 `dx serve --hot-patch` SHALL 将 Thin 热补丁资产（使用目标 `to` 路径）与 patch `.so`（使用补丁文件名）经 `ohos_deploy::stage_ohos_file_to_sandbox` 推送至沙箱 `/data/storage/el2/base/files/dx/<name>` 并写入 `jump_table.lib`；`dx tools hotpatch` SHALL 对 patch `.so` 调用同一 staging。staging 失败 SHALL 返回 `PatchError::DeviceStaging`（`.so` 文案 `Failed to stage OHOS hot-patch {path}: {e}`），不得静默跳过。

#### Scenario: 沙箱目标与失败类型
- **WHEN** 用 `ohos_staged_patch_target("libfoo-patch.so")` 构造目标并构造 `PatchError::DeviceStaging("x")`
- **THEN** 目标为 `/data/storage/el2/base/files/dx/libfoo-patch.so`，错误显示为 `Failed to stage hot-patch on device: x`

#### Scenario: serve 中的 staging 失败触发全量重建
- **WHEN** 将 `DeviceStaging("Failed to stage OHOS hot-patch /tmp/libfoo-patch.so: hdc failed")` 包装为 `anyhow::Error` 并调用 `hotpatch_failure_decision`
- **THEN** 返回 `HotpatchFailureAction::FullRebuild`，错误格式化文本含 `Starting full rebuild:` 与 staging 错误详情，随后执行全量重建而非发送损坏跳转表

### Requirement: staging 失败触发全量重建 fallback
`dx serve` 的 hotpatch 错误处理 SHALL 由纯函数 `hotpatch_failure_decision(&anyhow::Error) -> HotpatchFailureAction` 决定：错误链含 `crate::build::PatchError` 时返回 `FullRebuild` 并输出 `Starting full rebuild: {err}`，否则返回 `Fail`。

#### Scenario: PatchError 与普通错误分流
- **WHEN** 分别以 `PatchError::DeviceStaging("x")` 与其他错误构造 `anyhow::Error` 调用 `hotpatch_failure_decision`
- **THEN** 前者为 `FullRebuild` 且格式化文案含 `Starting full rebuild:` 与 `x`，后者为 `Fail`

### Requirement: 热重载库路径规范化
`hot_reload_lib_path(&Path) -> PathBuf` SHALL 对绝对路径保持原样、对相对路径前置 `/`，确保 OHOS 沙箱路径不出现 `//` 前缀；`applied_hot_reload_changes` SHALL 使用该函数替代无条件的 `PathBuf::from("/").join(...)`。

#### Scenario: 绝对路径不被重复加斜杠
- **WHEN** 调用 `hot_reload_lib_path(Path::new("/data/storage/el2/base/files/dx/libfoo-patch.so"))`、`hot_reload_lib_path(Path::new("foo/lib.so"))` 与 `hot_reload_lib_path(Path::new("/foo"))`
- **THEN** 分别返回原绝对路径（不含 `//`）、`/foo/lib.so` 与 `/foo`

### Requirement: 补丁应用失败不 panic 且不发送虚假成功
`dioxus-devtools` 的 `connect_subsecond` 与 `serve_subsecond_with_args` SHALL 在 `subsecond::apply_patch` 失败时记录 `tracing::error!("Failed to apply hot-patch: {err}")`，不 `unwrap` panic；`serve_subsecond_with_args` SHALL NOT 在失败时发送成功信号。失败处理 SHALL 抽为 `apply_patch_result_logged(Result<(), subsecond::PatchError>) -> bool` 并单测；`connect_at` SHALL 继续在连接 URL 携带 `aslr_reference`、`build_id`、`pid`。

#### Scenario: 补丁应用失败不 panic
- **WHEN** 对 `apply_patch_result_logged` 传入 `Err(PatchError::AnchorLookup { .. })` 与 `Ok(())`，并在失败路径检查 `connect_subsecond`/`serve_subsecond_with_args`
- **THEN** 前者返回 `false` 且 `APPLY_PATCH_FAILED_LOG` 为 `Failed to apply hot-patch`，后者返回 `true`；两处调用点均不出现对 `apply_patch` 结果的 `unwrap`，且失败时不发送成功信号

### Requirement: 桌面热补丁状态与 toast 判定
桌面端 `handle_hot_reload_msg` SHALL 使用 `dioxus_devtools::try_apply_changes` 并收集错误；`patch_status(jump_table_present, apply_error)` 在 `apply_error = Some(e)` 时优先返回 `PatchStatus::Failed(e)`，否则按 `jump_table_present` 返回 `Succeeded`/`None`；`patch_toast` SHALL 仅对 `Succeeded` 且 build id 匹配返回成功 toast，对 `Failed(e)` 返回失败 toast（标题 `Hot-patch failed`、消息 `e`、等级 `error`），`None` 返回 `None`。

#### Scenario: 状态与 toast 判定
- **WHEN** 调用 `patch_status` 与 `patch_toast`
- **THEN** `(false, None)` 为 `None` 且无 toast；`(true, None)` 为 `Succeeded`，仅当 `build_id_matches` 为 true 时 toast 标题为 `Hot-patch success!`（等级 success）；`(false, Some("boom"))` 与 `(true, Some("boom"))` 均为 `Failed("boom")`，无论 build id 是否匹配 toast 标题为 `Hot-patch failed`、消息 `boom`、等级 error

### Requirement: OHOS 热补丁真机验证与降级记录
OHOS 热补丁真机 smoke SHALL 使用 `dx serve --platform ohos --hot-patch` 对示例修改 RSX 文本：成功时记录页面更新与无 `Failed to apply hot-patch`；真机因 `dlopen`/沙箱/anchor 不可行时 SHALL 保留显式错误日志与失败 toast，并把设备型号/系统版本、失败日志与降级路径（改用不带 `--hot-patch` 的全量重建热重载）记录到 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`，不以上述 host UT 代替真机结论。

#### Scenario: 真机成功路径
- **WHEN** 在支持热补丁的设备上执行 OHOS hotpatch smoke
- **THEN** 页面更新且日志无 `Failed to apply hot-patch`，manual-tests 记录成功结论、设备与日期

#### Scenario: 真机不可行时的降级结论
- **WHEN** 真机上 `apply_patch` 或 bridge 调用失败
- **THEN** 日志含显式错误且桌面显示失败 toast（无成功 toast），manual-tests 如实记录失败日志与建议的降级全量重建流程，不标记为通过

### Requirement: OHOS hot-patch 按架构门控与锚点能力一致
OHOS 目标的热补丁前置检查 SHALL 按构建 triple 的架构是否具备锚点指令能力进行判定：aarch64 与 x86_64 OHOS triple SHALL 通过，armv7 与 i686 OHOS triple SHALL 在启动 serve 或 `dx hotpatch` 的前置检查阶段被拒绝并给出包含 `Hot-patching`、triple 与 `aarch64` 的明确错误；bundle 级支持矩阵（所有格式均为支持）与既有 bundle 级校验 SHALL 保持兼容不变；禁用热补丁或非 OHOS 目标 SHALL 不受架构门控影响；补丁生成阶段对不支持的 OHOS 架构 SHALL 继续返回 `unsupported architecture for OHOS hot-patch anchor: <triple>` 而不 panic。

#### Scenario: aarch64 与 x86_64 OHOS 通过门控
- **WHEN** 对 `BundleFormat::Ohos` 与 `aarch64-unknown-linux-ohos` 或 `x86_64-unknown-linux-ohos` 启用热补丁执行 triple 门控，并查询锚点指令字节
- **THEN** 两者门控返回成功，triple 支持判定为 true，锚点字节分别为 `[0xC0, 0x03, 0x5F, 0xD6]` 与 `[0xC3]`

#### Scenario: armv7 与 i686 OHOS 被明确拒绝
- **WHEN** 对 `BundleFormat::Ohos` 与 `armv7-unknown-linux-ohos` 或 `i686-unknown-linux-ohos` 启用热补丁执行 triple 门控
- **THEN** 返回错误，错误消息包含 `Hot-patching`、对应 triple 与 `aarch64`；triple 支持判定为 false，锚点字节查询返回无值

#### Scenario: 禁用与非 OHOS 不受架构门控影响
- **WHEN** 对 Ohos armv7 以 `enabled=false` 执行门控、对非 OHOS 目标启用热补丁执行门控、或调用 bundle 级 `validate_hotpatch_support(Ohos, true)`
- **THEN** 均返回成功，bundle 级支持矩阵对所有格式仍为 true

#### Scenario: serve 与 hotpatch 入口使用 triple 校验
- **WHEN** 检查 serve 客户端/服务端初始化与 `dx hotpatch` 命令入口
- **THEN** 两处均调用 triple 版热补丁支持校验并传入当前 bundle 与 triple，而不是仅调用 bundle 级校验

### Requirement: 热重载资源处理失败不推送旧产物
热重载资产处理 SHALL 在源缺失或处理失败时记录日志并跳过该资产：不得调用 Android/OHOS 推送且不得将资源加入 bundled names 返回列表；处理成功时 SHALL 写出输出并按平台选择推送目标（Android 推送、OHOS 拷贝到设备临时目录、其它平台仅记入本地 bundled names）。

#### Scenario: 资源处理成功写出输出并返回 true
- **WHEN** 以存在的源文件内容 `abc` 调用热重载资源处理
- **THEN** 返回成功（true），输出文件存在且内容为 `abc`

#### Scenario: 资源源缺失返回 false 且无输出
- **WHEN** 源文件不存在时调用热重载资源处理
- **THEN** 返回失败（false）且输出文件不存在

#### Scenario: 失败资源被跳过不推送也不记入 bundled names
- **WHEN** 资源处理失败并进入推送目标决策
- **THEN** 对所有 bundle 格式决策均为跳过，循环中不调用推送函数且不加入返回列表

#### Scenario: 成功资源按平台选择推送目标
- **WHEN** 资源处理成功并进入推送目标决策
- **THEN** Android 选择 Android 推送、Ohos 选择 OHOS 推送、Web/Linux 等其它平台选择本地记录
