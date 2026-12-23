# ohos-adaptation-fixes-r5 roadmap

## Why

`D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 在 round4 修复后的代码（HEAD `9ab671110`，tag `ohos-baseline-p11`，工作树干净）上重新扫描主仓与 `deps-tauri3`，只列当前仍存在的缺陷：第一节 Desktop 运行时/事件/窗口/快捷键、第二节 Desktop 能力模块、第三节 CLI 构建/部署/热更新/模板、第四节 其余包/示例，以及死代码/无消费者清单与无法判定项。上一轮已修复项见报告附录，不重复处理；`deps-tauri3` 仓外目录本轮无修复项（仅作行为参照，不修改）。

本轮用户特别要求三条质量主线：
1. **代码注释一致性**：注释/文档与实现不符的必须修（错位 doc 注释、过时能力声明、占位句式、跨平台文案硬编码 "OHOS" 等）。
2. **对抗性验证**：对每条修复做对抗式验证——尝试反驳修复/测试/注释声明（构造反例与边界输入），补边界与反例测试，而不是只写顺着实现的 happy-path UT。
3. **代码卫生**：死代码、未用参数、硬编码、配置漂移、零消费方清理（测试专用包装收进 `#[cfg(test)]` 模块或删除，消除无依据的 `allow(dead_code)`）。

范围决策：报告「一、二、三、四」节所有当前仍存在的条目 + 死代码/无消费者清单；平台限制类（明确降级/占位，无对应平台 API 或仓外插件能力）**记录并保持**，不做无依据的功能硬造；无法判定项先核实（静态可查或本机设备可查的先核实），结论写入本 roadmap 与 p3 的 notes 文档。

### 已核实结论（本机静态 / 设备核实）

1. **lldb-server 设备 ABI（第三节两条）**：
   - 连接设备（serial `3QC0124C03000791`）`hdc shell`：`/system/bin/lldb-server` 不存在；`/system/bin/bftpd` 存在（77224 字节），`/system/bin/ftpget -> toybox`，`/system/bin/mkdir -> toybox`；`/data/local/tmp` 为 `drwxrwx--x shell shell`，`/data/local/tmp/dx` 当前不存在（debugger setup 确实需要 `mkdir -p`）。
   - 本机 SDK（`%LOCALAPPDATA%\OpenHarmony\Sdk\{20,26.0.0}`）：`native/llvm/bin/lldb-server.exe` 为 `PE32+ executable (console) x86-64, for MS Windows`，不能推到设备；设备端二进制位于 `native/llvm/lib/clang/15.0.4/bin/{aarch64,arm,x86_64}-linux-ohos/lldb-server`（`aarch64-linux-ohos/lldb-server` 实测为 `ELF 64-bit LSB executable, ARM aarch64, statically linked`）。DevEco HMS SDK 另提供 `.../hms/native/lldb/aarch64-linux-ohos/lldb-server`（本机当前 SDK 布局未含该目录，设计应同时探测两处候选）。p1 按构建 triple 选设备 ABI（aarch64/arm/x86_64），不支持 ABI（i686）显式报错，缺失时错误信息列出期望路径。
2. **session cache / asset override env 无写入方（第四节 cli-config）**：全仓 grep 仅 `packages/cli-config/src/lib.rs` 读取与测试引用 `DIOXUS_OHOS_SESSION_CACHE_DIR` / `DIOXUS_OHOS_ASSET_OVERRIDE_DIR`，无设置方；`SESSION_CACHE_DIR` 在 `cfg!(target_env = "ohos")` 分支之后读取，OHOS 上被忽略。p1 需明确契约（设备侧 runtime override 还是 CLI 写入 `.env`/env）并消除漂移。
3. **宿主 CLI 探测设备路径（第三节）**：`packages/cli/src/build/builder.rs:1854` 与 `ohos_deploy.rs:391` 调用 `dioxus_cli_config::ohos_session_cache_dir()`，在 host 上执行 `probe_writable_dir`（含 `create_dir_all`/写探针文件），Windows 会在当前盘符根尝试创建 `\data\local\tmp\dx`，与设备端 `launch_ohos.rs:44` 的探测结果可能不一致。p1 改为宿主侧不触碰宿主文件系统、按设备侧同一解析规则确定远端路径。
4. **`module.json5.hbs` 权限 `usedScene.when`（无法判定项）**：静态确认模板 `packages/cli/assets/ohos/gen/entry/src/main/module.json5.hbs:64-68` 所有权限统一 `"when": "inuse"`；是否满足 OHOS 审核要求需 OHOS 规范/真机验证，记录不修。
5. **`deps-tauri3` 与 CI（第四节外部 path 依赖）**：`.github/workflows/ohos-host.yml` 与 `ohos-release.yml` 通过仓库变量 `OHOS_DEPS_REPO`（可选 `OHOS_DEPS_REF`）或 `OHOS_DEPS_ARCHIVE_URL` 在 `ws/deps-tauri3` 提供 sibling deps，缺失即报错退出；仓内无 deps-tauri3 随发布打包的证据。p3 在 notes/README 说明该外部依赖契约，不修改依赖布局。
6. **其余无法判定项**：OHOS 根窗口 `headless=true`、拖拽 overlay、`with_window_id`/`with_bridge_runtime`、`transparent`/`with_devtools(true)`/`with_background_color`、`spawn_blocking_io` 与 NAPI 线程交互、autostart/权限/通知/状态栏插件真实系统行为、`set_always_on_top` SubWindow 拒绝路径、`aa process` 拉起 bftpd 与 ps 时序、`ftpget -M` 创建沙箱目录、`aa start --ps dioxus.args` 端到端、沙箱回落路径设备侧写入可行性、Unix SDK `llvm/bin/lldb-server` 目标 ABI（本机仅有 Windows SDK；设计上不依赖宿主 `llvm/bin/lldb-server`，按 clang resource dir 设备 ABI 路径解析）、占位图标 hvigor 打包/签名、ArkTS 无扩展名 import 解析——均需真机或仓外工具链验证。本轮记录核实计划与结论到 `notes/manual-tests-ohos.md` 新章节，不伪造 PASS、不改代码（除非设计阶段发现静态可证伪的注释/行为）。

## What

1. **p1 主仓 CLI 链 + cli-config**（第三节全部 CLI 条目 + 第四节 cli-config 条目 + CLI 死代码清单项）：lldb-server 设备 ABI 选择与 Windows 路径、debugger setup `mkdir`、`bundle_identifier()` 不再吞错回退、`--bundle ohos` 平台推导与校验、宿主 CLI 不再探测宿主路径、热补丁 sandbox 路径复用 override、`rewrite_ohos_workspace_spec` 注释错位、scaffold `deps-tauri3` 硬编码、调试端口常量、bftpd 轮询可配置、open 计划失败回收端口转发、lldb-server 子进程回收、未使用参数、测试专用死代码/夹具、默认 description 占位、占位图标记录；cli-config 的 env 契约/优先级/回落目录分离/probe 清理。
2. **p2 主仓桌面/运行时 + dioxus facade**（第一节、第二节全部条目 + desktop 死代码清单项 + `packages/dioxus` 条目）：根窗口创建失败事件循环空转回归修复、`operation_support`/`perform` 口径一致、`launch` 返回类型漂移、未装饰窗口标题口径、菜单 init 返回 `Result`、深链注释失实与运行期限制记录、`UserWindowEvent::Shutdown` 零消费清理、文件对话框失败/取消区分、协议日志硬编码、`persist_window_state_enabled`/`get_file_event_async` 测试专用包装、主窗口 id `Some(0)` 收敛、托盘/菜单图标占位记录、`DesktopFileData::size`/`last_modified` 同步 I/O、`load_debug_env_file` 可观测性、文件选择条目不可读语义、剪贴板权限启发式、快捷键 `id()` 回退 0 与延迟校验卫生、平台限制项注释准确化；`packages/dioxus/src/launch.rs` 复用 `devserver_raw_addr()`、`packages/dioxus/Cargo.toml` `desktop` feature 注释漂移。
3. **p3 其余包 + 示例 + 文档**（第四节其余条目 + 核实项记录 + notes/README 文档更新）：manganis `#[manganis::ffi]` 宏文档与实现一致、`plugin_hash` 文档/稳定性、错误信息函数名、`linker.rs` 死分支、`Platform`/`PlatformFlags`/`PlatformIdentifiers` 零消费清理；asset-resolver 覆盖读错误不再静默、`RefreshableSlot::clear` 死代码清理；`packages/native` hot-reload cfg 外溢加 `not(target_env = "ohos")`；08-apis `required-features` 配置漂移说明、8 个占位示例记录、外部 path 依赖说明；`notes/manual-tests-ohos.md` / `notes/ohos-setup.md` / README 等文档更新。

## 澄清决策

1. **范围**：报告「一、二、三、四」节所有当前仍存在条目 + 死代码/无消费者清单；平台限制类（明确降级/占位）记录并保持，不做无依据的功能硬造；无法判定项先核实（静态/本机设备可查的先核实）再决定，结论写入 roadmap Why 与 phase 设计。背景：用户确认范围。
2. **三条质量主线**：代码注释一致性（注释/文档与实现不符必须修）、对抗性（对每条修复做对抗式验证，尝试反驳修复/测试/注释声明，补边界与反例测试）、代码卫生（死代码、未用参数、硬编码、配置漂移、零消费方清理）。背景：用户特别要求。
3. **3 phase 拆分与文件归属互斥**：p1 主仓 CLI 链（`packages/cli/**`、`packages/cli-config/**`）；p2 主仓桌面/运行时（`packages/desktop/**`、`packages/dioxus/**`）；p3 其余包/示例/文档（`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、notes/README）。三块文件集合不相交；设计可并行（Wave 均为 W1），**实现按 p1 → p2 → p3 串行**。背景：用户确认 3 phase 方案。
4. **基线**：`ohos-baseline-p11`（`9ab671110`）；`deps-tauri3` 仓外目录本轮无修复项，报告仅作行为参照。背景：round4 归档后的新基线。
5. **安全与提交约束**：`D:\xuqiu\dioxus-ohos\signing\` 私钥仅本地调试，不得提交/外发；`.mcp.json`、`.cargo/config.toml` 不入库；仅本地提交不 push；`packages/cli-harnesses/*/Cargo.toml` 可能被测试产生空行噪声，需还原。背景：会话既有约束与用户确认。
6. **环境**：Windows；PowerShell `powershell -NoProfile -ExecutionPolicy Bypass -File ...`；OHOS target 命令前 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1`；`$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`；主仓门控脚本 `D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`；同一 agent 同一时刻只跑一条 cargo/dx 命令。背景：环境约束。
7. **已核实线索**：设备无 `/system/bin/lldb-server`，设备 ABI 的 lldb-server 来自 DevEco SDK 的 `llvm/lib/clang/<ver>/bin/<abi>-linux-ohos/lldb-server`（及 HMS `hms/native/lldb/<abi>-linux-ohos/lldb-server`），本机 `llvm/bin` 仅有 Windows PE `lldb-server.exe`；本机设备/静态核实结论见 Why「已核实结论」。背景：用户提供线索 + 本机复核。
8. **质量门**：每 phase 需 `host-check.ps1`、相关 crate test、`clippy -D warnings`、llvm-cov 增量覆盖率（基线 `9ab671110`，口径同 r4：排除 `#[cfg(test)]` 模块与测试文件、平台专属分支列明，目标 ≥80%）、对抗性审查（rb-auditor/审查循环逐条尝试反驳注释/测试/行为声明）。背景：用户确认质量门。

## Phase Details

### 切割策略

所选切割维度：按 crate/文件归属（主仓 CLI 链 / 主仓桌面运行时链 / 其余包+示例+文档）+ 风险隔离（构建部署链路与运行时链路独立验证）+ 知识面内聚。
理由：报告条目按文件归属天然落在三块互不相交的集合：`packages/cli/**` 与 `packages/cli-config/**` 归 p1（session cache/asset override 路径契约是 CLI 部署与 cli-config 的共同修复对象，必须同 phase）；`packages/desktop/**` 与 `packages/dioxus/**` 归 p2；`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml` 与 notes/README 归 p3。备选「按报告章节」会让 `cli-config` 与 CLI 部署跨 phase 耦合；「按 crate」细分会把 manganis/asset-resolver/native 压到 <1000 行且拆散跨包文档一致性；「按管线阶段」会把同一 crate 的构建/部署/运行时拆散。p1 与 p2 通过 `packages/cli-config` 公开函数只读交接（p1 拥有、p2 只读消费）；p3 不改任何主仓运行时代码，仅做其余包清理与文档收口。

预估 Rust 代码量（合计 ≈5200~6600 行 ≥5000；文档/配置非 Rust 改动另计）：p1 ≈2200~2800 行（生产 ~1300 + UT ~1200）；p2 ≈1800~2300 行（生产 ~1000 + UT ~900）；p3 ≈1100~1500 行（生产 ~450 + UT ~600 + 文档/配置 ~150）。各 phase 均在 1000~8000 区间内。

| Phase | 名称 | change | 状态 | 依赖 | 验证方式 | Wave |
|-------|------|--------|------|------|---------|------|
| p1 | 主仓 CLI 链与 cli-config 修复 | ohos-adaptation-fixes-r5-p1 | 📦 已归档 | — | host-check + cargo test -p dioxus-cli --bin dx + cargo test -p dioxus-cli-config + clippy -D warnings + llvm-cov 增量覆盖率 + 对抗性审查 | W1 |
| p2 | 主仓桌面/运行时与 dioxus facade 修复 | ohos-adaptation-fixes-r5-p2 | 📦 已归档 | — | host-check + cargo test（dioxus-desktop / dioxus）+ clippy -D warnings + llvm-cov 增量覆盖率 + 对抗性审查 | W1 |
| p3 | 其余包清理 + 示例配置说明 + 核实记录与文档 | ohos-adaptation-fixes-r5-p3 | 📦 已归档 | — | host-check + cargo test（manganis-macro / manganis / manganis-core / dioxus-asset-resolver / dioxus-native）+ clippy -D warnings + llvm-cov 增量覆盖率 + 对抗性审查 | W1 |

### Phase 1: 主仓 CLI 链与 cli-config 修复

- **目标**: 修复报告第三节全部 CLI 条目、第四节 `packages/cli-config` 条目与 CLI 死代码清单项：
  - 调试器 lldb-server：`builder.rs:2160-2161` 不再查 `llvm_bin()/lldb-server`（Windows 仅 `lldb-server.exe` PE；Unix 为宿主 ELF），按构建 triple 选择设备 ABI 二进制（`aarch64-linux-ohos` / `arm-linux-ohos` / `x86_64-linux-ohos`），候选路径 `native_root/llvm/lib/clang/<ver>/bin/<abi>-linux-ohos/lldb-server` 与 HMS `hms/native/lldb/<abi>-linux-ohos/lldb-server`，不支持 ABI（i686）或缺失时显式错误列出期望路径；`ohos_deploy.rs:315-321, 335-340` 设备端使用所选设备 ABI 二进制。
  - `ohos_deploy.rs:315-321` debugger setup 首条前补 `shell mkdir -p /data/local/tmp/dx`（对照 open 计划 `251-256`）。
  - `request.rs:3562-3583` `bundle_identifier()` 不再吞 `resolve_bundle_identifier` 的 `Err` 回退 `com.example.*`（旧行残留）。
  - `packages/cli/src/cli/target.rs:27-29` + `request.rs:868-869, 956, 1089-1101`：`--bundle ohos` 推导 OHOS 平台字段并走 `Platform::Ohos` 臂校验（identifier/lib_name 校验、设备 ABI 探测、feature 注入），下游不再按 OHOS linker 却用宿主 triple。
  - 宿主 CLI 不再用宿主文件系统探测设备会话目录：`builder.rs:1854`、`ohos_deploy.rs:391` 不再在 host 上执行 `ohos_session_cache_dir()` 的 host 探测/`create_dir_all`，改为设备侧确定路径/显式 override，与设备端 `launch_ohos.rs:44` 的解析结果一致（`packages/cli-config/src/lib.rs:335-339, 353-357, 377-385`）。
  - `ohos_deploy.rs:21-23` `ohos_staged_patch_target` 复用 `ohos_asset_override_dir()` 而非硬编码 `/data/storage/el2/base/files/dx/`（对照 `builder.rs:1237`）。
  - `request.rs:4247-4253` `rewrite_ohos_workspace_spec` 文档注释错位修正（`resolve_ohos_hap_path` 注释与函数匹配）。
  - `packages/cli/src/cli/ohos_scaffold.rs:799-807` `deps-tauri3` 硬编码路径：改为 env/可配置 + 候选列表并注释（`DIOXUS_OHOS_ABILITY_SRC` 优先）。
  - `builder.rs:2169` 与 `serve/runner.rs:830-834` 调试端口 `10086` 抽取单一常量（可配置性由设计决定）。
  - `ohos_deploy.rs:551-562` bftpd 启动确认轮询（3×200ms）改为可配置总超时/退避，降低慢设备误判，保持 host UT。
  - `ohos_deploy.rs:245-250` + `builder.rs:46-62` open 计划中途失败回收已建 `rport` 端口转发（best-effort 清理 + 错误合并）。
  - `builder.rs:2187-2210` `open_debugger` 启动的 hdc lldb-server 子进程在 shutdown/重启时回收（不再 `kill_on_drop(false)` 且无引用泄漏）。
  - `ohos_manifest.rs:237-250` `ohos_permission_entries` 未使用参数 `_app_name` 清理或使用。
  - 死代码/测试夹具：`ohos_deploy.rs:605-679` `decode_ohos_want_args`/`hex_nibble` 仅测试模块并注释用途（或删除）；`request.rs:4157-4182` `OHOS_PLUGIN_FACTORIES` 测试夹具收敛到 `#[cfg(test)]` 模块并注释；`request.rs:4285-4289` 默认 description 占位句式评估（设计决定更中性文案或保留并记录）；`ohos_project.rs:265-271, 280-288` + `request.rs:3321-3322, 3407-3409` 占位 PNG 图标记录并保持（不硬造图标配置，注释/文档说明手工替换方式）。
  - cli-config（第四节条目）：`OHOS_SESSION_CACHE_DIR_ENV` / `OHOS_ASSET_OVERRIDE_DIR_ENV` 无写入方契约明确（文档化并由设计决定谁写：设备侧 runtime override 或 CLI 注入 `.env`/env，不得留配置漂移）；`SESSION_CACHE_DIR` 在 OHOS 被忽略的优先级文档化；session cache 回落目录与 asset override 目录分离（`.env` 与 asset override 文件不混放）；`probe_writable_dir` 探测文件残留/删除失败语义修正（清理陈旧探针，不把"写入成功但删除失败"误判为不可写或明确设计语义并测试）。
- **预估文件**: `packages/cli/src/build/{builder.rs,ohos_deploy.rs,ohos.rs,request.rs,ohos_manifest.rs,ohos_project.rs}`、`packages/cli/src/cli/{ohos_scaffold.rs,target.rs}`、`packages/cli/src/serve/runner.rs`、`packages/cli-config/src/lib.rs`（及其测试）。p1 **不**修改 `packages/desktop/**`、`packages/dioxus/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、notes 文档。
- **Success Criteria**:
  1. lldb-server 解析按构建 triple 命中设备 ABI 二进制（host UT 覆盖 aarch64/arm/x86_64 命中、i686 显式报错、缺失显式错误含期望路径、Windows SDK 仅 `bin/lldb-server.exe` 场景不再必然 bail）；debugger setup 首条为 `mkdir -p /data/local/tmp/dx`，随后 `file send`/`chmod`/`fport`。
  2. `bundle_identifier()` 对非法 OHOS 标识符不再静默回退；`--bundle ohos` 与 `--platform ohos` 产生等价平台推导/校验/设备 ABI 探测结果（UT 覆盖组合与边界）。
  3. 宿主 CLI 路径规划不触碰宿主 `/data/local/tmp/dx`（UT 验证无 host fs 探测/创建）；session cache 与 asset override 目录解析在 host 规划与设备读取两侧一致；回落目录与 asset override 分离；`probe_writable_dir` 残留/删除失败语义有 UT。
  4. open 计划中途失败回收已建端口转发；lldb-server 子进程在 shutdown 被回收（host UT 验证清理序列/错误合并）；bftpd 轮询超时可配置且边界有 UT。
  5. 注释/文档与实现一致（`rewrite_ohos_workspace_spec` 注释归位、`ohos_staged_patch_target` 使用 override、env 契约文档化）；无未使用参数；测试专用死代码/夹具收敛到 `#[cfg(test)]` 模块；占位项记录清楚。
  6. 对抗性审查：对每条修复尝试反驳注释/测试/行为声明并补边界与反例测试（如非 OHOS 分支不回归、空/空白 env、路径含空格、hdc 失败输出）。
  7. 门控通过：`scripts/host-check.ps1`、`cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-cli-config`、`cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`、llvm-cov 增量覆盖率报告（基线 `9ab671110`，目标 ≥80% host 可插桩增量行，排除测试模块/文件与平台专属分支并列明）、`packages/cli-harnesses/*/Cargo.toml` 空行噪声已还原。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p1 ↔ p2（`packages/cli-config` 契约）**：p1 拥有并修改 `packages/cli-config/**`，保证 `session_cache_dir()`、`ohos_session_cache_dir()`、`ohos_asset_override_dir()`、`devserver_raw_addr()` 既有公开签名与语义兼容（仅向后兼容扩展）；p2 只读消费这些函数（`launch_ohos.rs` 读 `.env`、`packages/dioxus/src/launch.rs` 复用 `devserver_raw_addr()`），不修改 `packages/cli-config`。p1 设计文档必须写明 session cache 与 asset override 回落目录的最终值，p2 的读取路径以此为准。
  2. **p1 → p3（只读）**：p1 不改 `deps-tauri3`、`examples/**`、根 `Cargo.toml`；p3 文档更新引用 p1 结论（lldb-server 设备 ABI 路径、session cache 回落目录、占位图标说明）。
- **关键风险**: lldb-server 路径布局跨 SDK 版本（clang 目录版本号、HMS 与 OpenHarmony SDK 差异、Windows/Unix 差异）需候选探测 + 显式错误；`--bundle ohos` 改动影响 CLI 参数组合与既有测试；宿主 CLI 不探测设备目录需要与 p2 设备侧读取契约一致；`bundle_identifier()` 返回类型改动波及调用点；session cache 回落目录变更需与设备侧 `launch_ohos.rs` 读取一致（跨 phase 契约）。

### Phase 2: 主仓桌面/运行时与 dioxus facade 修复

- **目标**: 修复报告第一节、第二节全部条目、desktop 死代码清单项与 `packages/dioxus` 条目：
  - **bug（r4 修复引入）**：`packages/desktop/src/app.rs:412-420` 根窗口 `WebviewInstance::try_new` 失败时已 `take()` `unmounted_dom`/`cfg` 后仅 `tracing::error!` 并 `return`，导致 `webviews` 为空、事件循环继续空转；失败必须可观察并终止/退出启动（设计决定退出路径与状态清理），补回归测试。
  - `window_ops.rs:171-178, 365-370` `operation_support` 与 `perform` 口径不一致（`(UiAbility, Close)` 声明 Supported 但执行拒绝 `MainWindowCloseRequiresAppEvent`），对齐声明/执行。
  - `launch_ohos.rs:264, 350, 360-364` `launch_virtual_dom_blocking`/`launch` 返回类型漂移：按 p2 设计 D3 澄清，OHOS 入口保持 unit 返回（NAPI init 同步调用 ability 函数后立即 `create_lifecycle_handle`，返回是回调契约），非 OHOS `launch.rs` 保持 `-> !`，并在注释/文档中说明差异。
  - `document.rs:48-61` + `window_ops.rs:181-187, 377-385` 未装饰窗口标题调用方仅 warn：与 `title_support` 口径一致（注释/文档说明平台限制或错误传播，由设计决定）。
  - `menubar.rs:472-492` 菜单栏初始化线程/异步失败仅日志：`init_menu_bar` 返回 `Result` 并向上传播（与 r4 `menubar.rs:234-250` 的 `init` Result 一致）。
  - `ipc.rs:50-52` + `deep_link.rs:73-104` + `launch_ohos.rs:321-322`：深链注释失实（"startup or runtime event"）修正为仅启动期；运行期空分支注释说明仓外 `plugin-deep-link` 无运行期推送订阅 API，记录为平台/上游限制。
  - `ipc.rs:78-82` + `launch_ohos.rs:335-337` `UserWindowEvent::Shutdown` 零消费：清理（移除/显式 cfg/保留并文档说明，设计决定）并处理测试引用。
  - `protocol.rs:269-287` + `file_upload.rs:303-312` 文件对话框失败/取消不可区分（`Canceled`/`Failed`/`Err` 均返回空 `Vec`）：区分取消与失败，失败可观测/响应明确，取消保持空结果；补边界 UT。
  - `protocol.rs:247` 跨平台日志文案硬编码 "OHOS" 修正；`protocol.rs:413-430` 文件选择条目不可读被跳过的语义明确（注释/测试）。
  - 死代码/卫生：`app.rs:892-895` `persist_window_state_enabled`、`file_upload.rs:303-312` `get_file_event_async` 兼容包装清理或收进 `#[cfg(test)]` 模块；`app.rs:349`、`window_ops.rs:366`、`menu_model.rs:790-791` 主窗口 id `Some(0)` 硬编码收敛为常量/helper；`trayicon.rs:18-91` `DioxusTray* = ()`、`menubar.rs:25-26` `DioxusMenuIcon = ()` 占位记录并清理/文档化；`shortcut.rs:138-142`、`accelerator.rs:526-528` `HotKey::id()`/`hotkey_id()` 回退 0 卫生；`shortcut.rs:158-163, 921-924` `parse_or_invalid` 延迟校验卫生。
  - 优化：`file_upload.rs:538-546, 605-616` `DesktopFileData::size`/`last_modified` 同步 metadata 移至 `spawn_blocking_io`/异步或明确降级文档；`launch_ohos.rs:39-69` `load_debug_env_file` 失败仅 warn 的可观测性；`clipboard.rs:72-85` 剪贴板权限错误启发式收紧/文档化。
  - 平台限制类**记录并保持**（注释/文档准确，不硬造）：`app.rs:321-325` 主 UIAbility 窗口 `WindowHides`、`app.rs:710-715, 892-895` + `launch_ohos.rs:293-340` 窗口状态持久化/`LoopDestroyed`、`config.rs:132-141` debug 置顶跳过、`window_ops.rs:190-202` `feature_support` 显式 Unsupported、`shortcut.rs:197-203, 650-659` `HotKeyState::Released` 永不派发、`autostart.rs:25-60` 自启动仅开设置页、`desktop_context.rs:197-201` `try_drag` 显式 Err、`desktop_context.rs:61-82` `delete_cookie`/`focus_parent` 显式 Err。
  - `packages/dioxus/src/launch.rs:310-319` fullstack server URL 复用 `dioxus_cli_config::devserver_raw_addr()`（避免非回环 bind 行为分歧）；`packages/dioxus/Cargo.toml:95-97` `desktop` feature 注释漂移修正（说明仅非 OHOS、无 cfg 守卫、根默认 `desktop`；dx 走 `--no-default-features` + `mobile`）。
- **预估文件**: `packages/desktop/src/{app.rs,window_ops.rs,document.rs,launch_ohos.rs,ipc.rs,deep_link.rs,menubar.rs,trayicon.rs,protocol.rs,file_upload.rs,file_dialog.rs,clipboard.rs,shortcut.rs,accelerator.rs,config.rs,desktop_context.rs,autostart.rs,menu_model.rs,query.rs,webview.rs}`、`packages/dioxus/src/launch.rs`、`packages/dioxus/Cargo.toml`（仅注释）。p2 **不**修改 `packages/cli/**`、`packages/cli-config/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、notes 文档。
- **Success Criteria**:
  1. 根窗口创建失败不再空转：失败路径可观察、事件循环终止且不遗留空 `webviews` 状态（回归 UT/可测抽象覆盖）。
  2. `operation_support` 与 `perform` 对 `(UiAbility, Close)` 口径一致并有 UT；`launch` 返回类型漂移按 D3 口径收敛（OHOS 保持 unit 回调契约、非 OHOS `-> !`，文档说明差异）；`init_menu_bar` 失败可传播到调用方。
  3. 文件对话框失败/取消可区分（失败不被吞成空结果），协议日志无跨平台硬编码 "OHOS"；深链/Shutdown/托盘占位等注释与实现一致；零消费死代码清理或收进测试模块，无依据的 `allow(dead_code)` 消除。
  4. `launch.rs` 复用 `devserver_raw_addr()`（UT 覆盖 env 组合与非回环 bind）；`packages/dioxus/Cargo.toml` 注释与实现一致。
  5. 平台限制项记录完整且注释准确；`DesktopFileData` metadata I/O 与 `load_debug_env_file`/剪贴板启发式优化项有测试或明确降级文档。
  6. 对抗性审查：对每条修复尝试反驳注释/测试/行为声明并补边界与反例测试（如事件循环失败路径、空/畸形对话框结果、装饰开关组合、快捷键非法输入）。
  7. 门控通过：`scripts/host-check.ps1`、`cargo test -p dioxus-desktop`、`cargo test -p dioxus --features desktop`（及设计要求的 mobile/OHOS cfg 检查）、`cargo clippy -p dioxus-desktop -p dioxus --all-targets -- -D warnings`、llvm-cov 增量覆盖率报告（基线 `9ab671110`，目标 ≥80% host 可插桩增量行，排除测试模块/文件与平台专属分支并列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p2 → p1（只读消费）**：p2 只读消费 `packages/cli-config` 的 `session_cache_dir()`、`ohos_session_cache_dir()`、`ohos_asset_override_dir()`、`devserver_raw_addr()`，不修改该 crate；p2 设计不得假设未在 p1 交接接口中声明的签名变化，若发现需要新增/修改 cli-config 能力须在设计文档显式声明并由 PM 协调。
  2. **p2 → p3（只读）**：p2 不修改 notes/README；平台限制项与无法判定项结论由 p2 设计文档记录，p3 汇总写入 `notes/manual-tests-ohos.md` 新章节。
- **关键风险**: 根窗口失败退出路径改动触及事件循环生命周期，需确保正常启动/关闭不受影响；`launch` 返回类型漂移按 D3 口径收敛（OHOS unit 回调契约、非 OHOS `-> !`）需核对所有 OHOS 调用方/宏展开；菜单 init `Result` 改动影响启动链路与既有 UT；OHOS cfg 专属代码在 host 上不可直接执行，需抽象可测或明确平台分支列明。

### Phase 3: 其余包清理 + 示例配置说明 + 核实记录与文档

- **目标**:
  - manganis：`packages/manganis/manganis-macro/src/lib.rs:275-278` `#[manganis::ffi]` 宏文档与实现一致（实际支持标量/`Option<标量|String>`/`Result<_, String>`；非 OHOS 目标不生成任何项，引用生成类型的代码会编译失败）；`ffi/ohos.rs:205-211` `plugin_hash` 文档/稳定性（`DefaultHasher` 非跨版本稳定：修正文档或改用稳定哈希算法，设计决定，不得保留 "Stable" 失实声明）；`packages/manganis/manganis/src/ohos.rs:25-27` 错误信息函数名指向公开 `set_invoker`（非 `install_ohos_ffi_invoker`）；`manganis-macro/src/linker.rs:54-58` `if false` 死分支删除；`manganis-core/src/ffi.rs:36-83` `Platform`/`PlatformFlags`/`PlatformIdentifiers` 零消费清理（删除或收窄到测试/文档，不新增 OHOS 变体除非有消费方）。
  - asset-resolver：`packages/asset-resolver/src/native.rs:394-397` 调试覆盖读取错误不再静默（记录 warn 后回落 rawfile）；`packages/asset-resolver/src/util.rs:3, 28-31` `RefreshableSlot::clear` 死代码清理（移除测试专用方法或转为生产消费，消除 `allow(dead_code)` 依据）。
  - `packages/native/src/lib.rs:109-114` 与 `dioxus_application.rs:16-21, 63-68, 108-113` hot-reload cfg 加 `not(target_env = "ohos")`（OHOS 上 `target_os="linux"` 使 cfg 为真），注释说明 native 无 OHOS 后端。
  - 示例/根 `Cargo.toml`：`Cargo.toml:527, 960-963` 08-apis 无 `required-features` 配置漂移**说明**（为何 r4 移除、裸 cargo 在 OHOS 目标落到 `desktop` 默认 feature 的风险、正确命令 `--no-default-features --features mobile`；不重新引入会导致 r4 #8 冲突的 `required-features`）；`examples/08-apis/{custom_html,window_event,window_focus,window_popup,window_zoom,overlay,video_stream,wgpu_child_window}.rs` 8 个占位 fallback main 记录（example-ohos-runner 未挂载；仅注释/文档，不改占位行为）；`packages/desktop/Cargo.toml:73-86`、`examples/ohos/{hello-ohos,ohos-ffi-demo,example-ohos-runner}/Cargo.toml`、`Cargo.toml:347-348` 外部 path 依赖 `deps-tauri3` 说明（CI `OHOS_DEPS_REPO`/`OHOS_DEPS_ARCHIVE_URL` 契约、本地 `DIOXUS_OHOS_ABILITY_SRC`）。
  - 核实项与文档：把报告「无法判定项」的本轮核实结论（静态/设备已核实 + 待真机验证项与验证步骤）、平台限制项清单、占位示例/占位图标/外部依赖说明写入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md` 新章节与 `notes/ohos-setup.md`（lldb-server 设备 ABI 路径、session cache 回落目录说明）；按需更新 `notes/ohos-status-report.md` 与仓库 `README.md`/`AGENTS.md` 中 OHOS 使用/配置说明（不创建无关文档）。
- **预估文件**: `packages/manganis/manganis-macro/src/{lib.rs,linker.rs,ffi/ohos.rs}`、`packages/manganis/manganis/src/ohos.rs`、`packages/manganis/manganis-core/src/ffi.rs`、`packages/asset-resolver/src/{native.rs,util.rs}`、`packages/native/src/{lib.rs,dioxus_application.rs}`、`examples/08-apis/{custom_html,window_event,window_focus,window_popup,window_zoom,overlay,video_stream,wgpu_child_window}.rs`（仅注释/文档）、根 `Cargo.toml`（仅注释/说明，不改 feature 默认）、`README.md`/`AGENTS.md`（如涉及 OHOS 说明）、`D:\xuqiu\dioxus-ohos\notes\{manual-tests-ohos.md,ohos-setup.md,ohos-status-report.md}`（仓外文档）。p3 **不**修改 `packages/cli/**`、`packages/cli-config/**`、`packages/desktop/**`、`packages/dioxus/**`、`deps-tauri3/**`。
- **Success Criteria**:
  1. 宏文档与实现逐条一致（支持类型列表、非 OHOS 行为）；`plugin_hash` 不再声明失实的 "Stable"（或改稳定算法并有 UT 固定期望值）；错误信息指向公开 `set_invoker`。
  2. `linker.rs` 死分支删除；`Platform*` 零消费清理且全仓无残留引用；asset-resolver 覆盖读错误记录 warn 并有 UT；`RefreshableSlot::clear` 清理且无无依据 `allow(dead_code)`；native hot-reload cfg 加 `not(target_env = "ohos")` 且 host-check 通过。
  3. 08-apis 配置漂移、占位示例、外部 path 依赖说明写入 notes/README（含正确构建命令与 CI 契约），无未证实声明；不改变占位行为与 feature 默认值。
  4. 核实项与平台限制项记录到 `notes/manual-tests-ohos.md` 新章节，状态如实标注「待真机验证」，不伪造 PASS，未决项列出验证步骤；p1/p2 设计结论已引用。
  5. 对抗性审查：对每条清理/注释修正尝试反驳（如宏展开快照/编译测试、错误文案测试、cfg 组合检查、文档声明与代码逐条对照）。
  6. 门控通过：`scripts/host-check.ps1`、`cargo test -p manganis-macro -p manganis -p manganis-core -p dioxus-asset-resolver -p dioxus-native`（如 native 在 host 不可构建则按设计列明边界并单独验证 cfg）、`cargo clippy -p manganis-macro -p manganis -p manganis-core -p dioxus-asset-resolver --all-targets -- -D warnings`、llvm-cov 增量覆盖率报告（基线 `9ab671110`，目标 ≥80% host 可插桩增量行，排除测试模块/文件与平台专属分支并列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p3 → p1/p2（只读）**：p3 不修改主仓运行时/CLI 代码；文档中引用的 CLI/运行时行为结论以 p1/p2 设计文档为准，不自行改代码。
  2. **p3 外部交接**：`D:\xuqiu\dioxus-ohos\notes\` 文档为仓外记录，p1/p2 不修改，由 p3 统一写入本轮核实结论与真机验证计划。
- **关键风险**: `plugin_hash` 改算法会影响生成模块标识符（需保证唯一性/稳定性并核对测试与展开快照）；`Platform*` 清理可能影响非 OHOS 构建/测试，需全 host-check；manganis 宏文档修正需与宏展开行为逐条核对；文档更新需避免与 p1/p2 设计结论不一致。

## 跨 phase 架构约束

- **文件归属互斥（必须遵守）**：
  - p1 只改 `packages/cli/**`、`packages/cli-config/**`；
  - p2 只改 `packages/desktop/**`、`packages/dioxus/**`；
  - p3 只改 `packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`（仅注释/说明）、仓库 `README.md`/`AGENTS.md`（如涉及 OHOS 说明）与仓外 `D:\xuqiu\dioxus-ohos\notes\**`。
  - 三块集合两两不相交；跨 phase 需求通过本 roadmap 交接接口声明，不得越界修改。`deps-tauri3/**` 本轮只读不改。
- **`packages/cli-config` 单向契约**：p1 拥有并修改；p2/p3 只读消费既有公开签名（`session_cache_dir`、`ohos_session_cache_dir`、`ohos_asset_override_dir`、`devserver_raw_addr` 等），不得依赖未声明的新签名；p1 改动需保持向后兼容并在 p1 设计文档写明最终目录常量。
- **OHOS 判定统一用 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`**；不得把 OHOS 代码写进非 OHOS 平台分支；host 可测逻辑与平台专属分支分离，平台专属分支在覆盖率报告中列明。
- **注释一致性硬约束**：任何修改后的注释/doc 必须与实现一致（函数名、支持类型、能力声明、平台限制、日志文案不得失实/错位）；发现失实注释必须在所属 phase 一并修复；文档（notes/README）中的能力/限制/命令声明必须可从代码或已核实证据追溯。
- **对抗性验证硬约束**：每条修复的测试/注释/行为声明须经对抗性审查（尝试构造反例与边界输入反驳），补边界与反例测试；不得只写顺着实现的 happy-path UT；平台限制类记录必须有代码/仓外源码/设备证据，不得无依据硬造功能或伪造 PASS。
- **代码卫生硬约束**：测试专用代码收进 `#[cfg(test)]` 模块或删除；消除无依据 `allow(dead_code)`；未用参数清理；硬编码路径/端口/文案收敛为常量或可配置；不新增 `unwrap()/expect()` panic 面（既有 panic 面按报告逐项消除或受控降级）。
- **质量门（每 phase 必过）**：`scripts/host-check.ps1`（OHOS target 命令前 `. D:\xuqiu\dioxus-ohos\scripts\env.ps1` 且 `$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"`）；相关 crate `cargo test`；`cargo clippy --all-targets -- -D warnings`；llvm-cov 增量覆盖率（基线 `9ab671110`，口径同 r4：排除 `#[cfg(test)]` 模块/测试文件与平台专属分支并列明，目标 ≥80%）；对抗性审查（rb-auditor/审查循环逐条尝试反驳注释/测试/行为声明）。
- **安全与提交约束**：`D:\xuqiu\dioxus-ohos\signing\` 私钥仅本地调试，不得提交/外发；`.mcp.json`、`.cargo/config.toml` 不入库；仅本地提交不 push；`packages/cli-harnesses/*/Cargo.toml` 可能被测试产生空行噪声，提交前需还原。
- **并发与环境约束**：Windows + PowerShell；同一 agent 同一时刻只跑一条 cargo/dx 命令；**实现阶段串行**（PM 按 p1 → p2 → p3 派遣），设计阶段同 Wave 可并行。
- **平台限制与无法判定项**：明确降级/占位项记录并保持（不硬造）；无法判定项由 p3 汇总到 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md` 新章节，状态如实标注「待真机验证」，不伪造 PASS。
