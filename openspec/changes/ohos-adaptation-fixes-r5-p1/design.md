# ohos-adaptation-fixes-r5-p1 设计

## Context

本 change 是 `ohos-adaptation-fixes-r5-master` 的 Phase 1，基线 tag `ohos-baseline-p11`（`9ab671110`）。范围限定 `packages/cli/**` 与 `packages/cli-config/**`（p1 拥有 `cli-config`，p2/p3 只读）。现状（均已在基线源码核实）：

- **cli-config**：`packages/cli-config/src/lib.rs:75-81` 定义 `OHOS_SESSION_CACHE_DIR="/data/local/tmp/dx/"`、`OHOS_ASSET_OVERRIDE_DIR="/data/storage/el2/base/files/dx/"`、`OHOS_SESSION_CACHE_DIR_ENV`、`OHOS_ASSET_OVERRIDE_DIR_ENV`，全仓无写入方。`ohos_session_cache_dir()`（335-340）在宿主与设备都调用 `resolve_ohos_session_cache_dir(..., probe_writable_dir)`，在 Windows 上会尝试 `create_dir_all` 盘符根的 `\data\local\tmp\dx`；`resolve_ohos_session_cache_dir`（346-358）回落复用 `OHOS_ASSET_OVERRIDE_DIR`，使 `.env` 与覆盖资源混放；`probe_writable_dir`（377-385）探针名固定为 `.dioxus_write_probe_<pid>`，不清理陈旧探针，且 `written && removed` 把"写入成功但删除失败"判为不可写。`session_cache_dir()`（312-322）先 `android` 再 `ohos` 再读 `SESSION_CACHE_DIR`，OHOS 上 `SESSION_CACHE_DIR` 被忽略但文档未说明。
- **lldb-server / debugger**：`builder.rs:2160-2161` 用 `tools.llvm_bin().join("lldb-server")`（Windows 仅 `lldb-server.exe` PE；Unix 为宿主 ELF）。本机 SDK 设备 ABI 二进制位于 `native/llvm/lib/clang/15.0.4/bin/{aarch64,arm,x86_64}-linux-ohos/lldb-server`；DevEco HMS SDK 另有 `hms/native/lldb/<abi>-linux-ohos/lldb-server`；设备 `/system/bin/lldb-server` 不存在。`ohos_deploy.rs:301-351` 的 setup 仅 `file send`/`chmod`/`fport`，缺 `mkdir -p /data/local/tmp/dx`（设备 `/data/local/tmp/dx` 当前不存在）。`ohos_debugger_attach_plan_or_err`（355-382）以 `Option<&Path>` + 期望路径参数表达缺失；端口 `10086` 在 `builder.rs:2169` 与 `serve/runner.rs:833` 硬编码。`open_debugger`（2187-2210）`kill_on_drop(false)` 且子进程/监控任务无引用，shutdown/重启后泄漏。
- **请求规划**：`request.rs:3562-3584` `bundle_identifier(&self) -> String` 吞掉 `resolve_bundle_identifier` 的 `Err` 回退 `com.example.*`（旧行残留；规划期 `Platform::Ohos` 分支已显式报错，但其它路径绕过）。`request.rs:868-869, 956, 1089-1101` 直接使用 `args.platform`；`--bundle ohos`（`cli/target.rs:27-29`）不推导 `Platform::Ohos`，绕过 identifier/lib_name 校验、设备 ABI 探测与 OHOS triple/linker 选择。`request.rs:4247-4253` 文档注释 "Upstream plugin packages declare..." 错位挂在 `resolve_ohos_hap_path` 上。
- **部署/热更新**：`ohos_deploy.rs:21-23` `ohos_staged_patch_target` 硬编码 `/data/storage/el2/base/files/dx/{name}`，忽略 `ohos_asset_override_dir()` 的 env 覆盖（对照 `builder.rs:1237`）；Windows 上 `Path::join`/`display()` 生成反斜杠设备路径（`ohos_open_command_plan` 214-271、`stage_ohos_file_to_session_cache` 385-427、`copy_file_to_ohos_tmp` 1227-1249）。`open_ohos`（`builder.rs:1842-1879`）`remote_cache = ohos_session_cache_dir()` 在宿主探测设备路径；`execute_ohos_open_commands`（46-62）中途失败不回滚已建 `rport`。`ensure_ohos_bftpd`（500-565）固定 `3 × 200ms` 轮询且依赖 `ohos_bftpd_start_confirmed`。
- **脚手架/卫生**：`cli/ohos_scaffold.rs:799-807` 已有 `ability_crates_candidates`（`DIOXUS_OHOS_ABILITY_SRC` 优先 → 祖先 `deps-tauri3/openharmony-ability/crates` → 祖先 `openharmony-ability/crates`），但子目录名未常量化、env 名以字面量散落三处（`ohos_scaffold.rs:229`、`request.rs:4195,4210,4215`、`ohos_manifest.rs:1262`）；`OHOS_README_SECTION`（22-47）描述过时的 `llvm/bin/lldb-server` 与"图标仅缺失时写入"（实现为缺失或仍等于占位图时写入）；`ohos_manifest.rs:237` `ohos_permission_entries(config, _app_name)` 未用参数；`request.rs:4157-4182` `OHOS_PLUGIN_FACTORIES` 在顶层（已 `#[cfg(test)]` 但未收进 `mod tests`）；`ohos_deploy.rs:605-679` `decode_ohos_want_args`/`hex_nibble` 已在 `#[cfg(test)] mod tests` 内（核对并保留）；`request.rs:4285-4289` 默认 description 为 `"{executable_name} (Dioxus OHOS app)"`；`ohos_project.rs:265-288` 占位 PNG 语义已正确但需记录/补边界测试。
- **跨 phase 契约**：p2 `packages/desktop/src/launch_ohos.rs:44` 只读调用 `dioxus_cli_config::session_cache_dir()` 再 `join(".env")`；p1 必须保证宿主 CLI 规划写入的 `.env` 远端路径覆盖设备侧两种探针结果，与设备侧解析结果一致。p3 文档引用 p1 结论（lldb-server 路径、session cache 回落目录、占位图标说明）。

## Goals / Non-Goals

Goals:
- 逐条修复 roadmap Phase 1 目标与 Success Criteria 1-7；每条修复有 host UT（含反例/边界）与注释一致性核对。
- 明确 `packages/cli-config` 最终目录常量、env 语义/优先级与写入方，供 p2 只读消费；宿主 CLI 不再触碰宿主 `/data/local/tmp/dx`。
- lldb-server 按构建 triple 选设备 ABI；i686/缺失显式报错（缺失错误含 clang 模式路径与 HMS 候选）；debugger setup 补 `mkdir`；端口常量单一来源；lldb-server 子进程可回收。
- `bundle_identifier()` 返回 `Result<String>` 并列出全部调用点；`--bundle ohos` 与 `--platform ohos` 等价。
- 代码卫生：清理未用参数、测试夹具收进 `#[cfg(test)]`、硬编码常量化、注释归位、占位项记录；不新增 `unwrap()/expect()` 生产 panic 面。

Non-Goals:
- 不修改 `packages/desktop/**`（含 `launch_ohos.rs`）、`packages/dioxus/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`notes/**`、`signing/**`。
- 不实现真机/设备侧端到端验证（沙箱回落路径由 `hdc shell` 写入的可行性、lldb-server 实际 attach 属于真机验证项，记录不伪造 PASS）。
- 不改变 Android 调试分支（`builder.rs:2055-2130` 的 10086 字面量与 `kill_on_drop(false)` 属 Android 路径，不在本 phase 目标内；OHOS 流程使用新常量）。
- 不改变 `encode_ohos_want_args` 编码格式、`OHOS_WANT_ARGS_KEY`、`devserver_raw_addr()` 行为、占位 PNG 实际图像内容。
- 不新增 crate 依赖。

## Decisions

### D1 cli-config 目录常量、env 语义与优先级（p1↔p2 交接核心）

保留既有公开签名与常量值（向后兼容），新增常量与纯函数：

| 项 | 值 / 语义 |
|----|-----------|
| `OHOS_SESSION_CACHE_DIR` | `/data/local/tmp/dx/`（设备临时目录；设备探针目标） |
| `OHOS_SESSION_CACHE_FALLBACK_DIR`（新增） | `/data/storage/el2/base/files/dx/session/`（设备沙箱 session 回落，与 asset override 分离） |
| `OHOS_ASSET_OVERRIDE_DIR` | `/data/storage/el2/base/files/dx/`（设备沙箱资源覆盖目录） |
| `OHOS_SESSION_CACHE_DIR_ENV` | `DIOXUS_OHOS_SESSION_CACHE_DIR` |
| `OHOS_ASSET_OVERRIDE_DIR_ENV` | `DIOXUS_OHOS_ASSET_OVERRIDE_DIR` |
| `SESSION_CACHE_DIR` | `DIOXUS_SESSION_CACHE_DIR`（仅桌面路径；OHOS/Android 被忽略） |

环境变量语义与写入方（不得留配置漂移）：

- `DIOXUS_OHOS_SESSION_CACHE_DIR`：**外部 runtime override（唯一写入方为用户/测试 harness，CLI 不写入 `.env`）**。设备侧 `ohos_session_cache_dir()` 读取它决定 session cache 目录（从而决定 `launch_ohos.rs` 读 `.env` 的位置）；宿主侧 `ohos_planned_session_cache_dir()` 与 `ohos_planned_env_dirs()` 读取它决定 CLI 上传目标。语义：trim 后非空才生效，空白等价未设置。若设置该覆盖，宿主 shell（CLI 进程）与设备应用进程环境必须一致设置；CLI 无法在设备读 `.env` 之前代设设备进程环境。CLI 不将 session 目录注入 `.env`，避免加载后改变设备 session 目录解析结果。
- `DIOXUS_OHOS_ASSET_OVERRIDE_DIR`：**CLI 为单一写入方**。`open_ohos` 将解析后的 `ohos_asset_override_dir()` 注入 `.env`（用户 `envs` 已有同名键时不覆盖），设备 `load_debug_env_file()` 加载后 asset-resolver 读到同一目录；宿主侧 env 覆盖同时影响 CLI 推送目标。
- `SESSION_CACHE_DIR`：仅在非 Android/非 OHOS 平台读取；OHOS/Android 平台分支先返回，`SESSION_CACHE_DIR` 被忽略（`session_cache_dir()` 文档写明优先级）。

新增纯函数（不触碰文件系统、可 host 测试）：

- `resolve_ohos_planned_session_cache_dir(env_value: Option<&str>) -> PathBuf`：非空 trim env → `env`，否则 `OHOS_SESSION_CACHE_FALLBACK_DIR`。
- `ohos_planned_session_cache_dir() -> PathBuf`：读取 `OHOS_SESSION_CACHE_DIR_ENV` 后调用上述纯函数（主规划 session 目录，供契约与测试）。
- `resolve_ohos_planned_env_dirs(env_value: Option<&str>) -> Vec<PathBuf>`：非空 trim env → `vec![PathBuf::from(trimmed)]`；否则 `vec![OHOS_SESSION_CACHE_FALLBACK_DIR, OHOS_SESSION_CACHE_DIR]`（回落目录在前、临时目录在后）。
- `ohos_planned_env_dirs() -> Vec<PathBuf>`：读取 env 后调用上述纯函数。用途：`open_ohos` 规划 `.env` 远端发送目录。
- `resolve_ohos_remote_staging_dir(env_value: Option<&str>) -> PathBuf`：非空 trim env → `env`，否则 `OHOS_SESSION_CACHE_DIR`（`/data/local/tmp/dx/`，shell 可写）。
- `ohos_remote_staging_dir() -> PathBuf`：读取 env 后调用上述纯函数。用途：`stage_ohos_file_to_session_cache` 的设备暂存目录。
- `resolve_ohos_session_cache_dir(env_value, probe)`（保持签名）：env 优先；否则 `probe(OHOS_SESSION_CACHE_DIR)` 为真取默认；否则取 `OHOS_SESSION_CACHE_FALLBACK_DIR`（**不再**复用 `OHOS_ASSET_OVERRIDE_DIR`）。
- `ohos_session_cache_dir()`（保持签名）：`#[cfg(target_env = "ohos")]` 分支调用 `resolve_ohos_session_cache_dir(env, probe_writable_dir)`；`#[cfg(not(target_env = "ohos"))]` 分支调用 `resolve_ohos_planned_session_cache_dir(env)`（宿主上**不**探测/创建任何宿主路径）。文档同步说明两分支语义。
- `session_cache_dir_from(target_android: bool, target_ohos: bool, session_cache_env: Option<&str>, android_dir: PathBuf, ohos_dir: PathBuf) -> Option<PathBuf>`：纯 helper，供测试平台优先级而不修改进程 env；`session_cache_dir()` 以 `cfg!(target_os = "android")`/`cfg!(target_env = "ohos")` 与对应解析结果调用它。顺序：android → ohos → `SESSION_CACHE_DIR`（保持现有 `var().ok().map(PathBuf::from)` 语义不变，仅文档说明；测试覆盖 Some/None）。
- `ohos_asset_override_dir()` / `resolve_ohos_asset_override_dir` 语义不变（env 非空 trim 优先，否则 `OHOS_ASSET_OVERRIDE_DIR`）。

最终设备 `.env` 读取路径与宿主写入一致性（p2 契约）：

- 设备侧 `ohos_session_cache_dir()` 规则不变：env override → 探针 `/data/local/tmp/dx/` 可写则临时目录 → 否则回落 `/data/storage/el2/base/files/dx/session/`。p2 `launch_ohos.rs:44` 读取 `session_cache_dir().join(".env")`。
- 无 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时，宿主 `ohos_planned_env_dirs()` 返回 `[fallback, temp]`，`open_ohos` 将同一份 `.env` 同时发送到两个候选目录：设备探针 false 读 fallback `.env`，探针 true 读 temp `.env`，两种结果均命中。
- 设置 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时，宿主与设备均只解析该覆盖目录，`open_ohos` 仅向覆盖目录发送 `.env`；宿主与设备进程环境需一致设置该变量。
- 一致性 UT：`ohos_planned_env_dirs_cover_both_device_probe_outcomes`（无 env → 两目录；`resolve_ohos_session_cache_dir(None, |_| true)` 的结果在规划目录中；`resolve_ohos_session_cache_dir(None, |_| false)` 的结果在规划目录中；env 覆盖 → 单目录且两种探针结果均等于覆盖值）、`ohos_planned_env_dirs_env_override_single_target`。

### D2 宿主规划与暂存目录使用点

| 调用点 | 之前 | 之后 |
|--------|------|------|
| `builder.rs::open_ohos` 的 `remote_cache` | `dioxus_cli_config::ohos_session_cache_dir()`（单目录） | `dioxus_cli_config::ohos_planned_env_dirs()`（多目标 `.env` 发送目录） |
| `ohos_deploy.rs::stage_ohos_file_to_session_cache` | `dioxus_cli_config::ohos_session_cache_dir().join(bundled_name)` | `ohos_device_path(&dioxus_cli_config::ohos_remote_staging_dir(), &bundled_name.to_string_lossy())` |
| `builder.rs::copy_file_to_ohos_tmp` 的 `sandbox_target` | `ohos_asset_override_dir().join(bundled_name)` | `PathBuf::from(ohos_device_path(&ohos_asset_override_dir(), &bundled_name.to_string_lossy()))` |
| `ohos_deploy.rs::ohos_staged_patch_target` | 硬编码 `format!("/data/storage/el2/base/files/dx/{name}")` | `ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), name)` |

理由：`.env` 必须覆盖设备侧两种探针结果（或显式覆盖目录）；补丁/资源暂存到 shell 可写的临时目录后再经 bftpd 进沙箱；asset override 目标复用 env 覆盖。

### D3 `probe_writable_dir` 语义与陈旧探针清理

- 常量 `PROBE_FILE_PREFIX: &str = ".dioxus_write_probe_"`；`static NEXT_PROBE_ID: AtomicU64`；探针名 `format!("{PROBE_FILE_PREFIX}{}_{}", std::process::id(), id)`（并发调用不冲突）。
- 探测流程 `probe_writable_dir_with(dir, write_probe, remove_probe) -> bool`（内部可测）：
  1. `create_dir_all(dir)` 失败 → `false`。
  2. `cleanup_stale_probe_files(dir, current_pid)`：读取目录，对文件名以 `PROBE_FILE_PREFIX` 开头且解析出的 pid 缺失或 `!= current_pid` 的条目 `let _ = remove_file(...)`（best-effort，错误忽略；当前进程其它并发调用留下的探针保留）。
  3. 生成唯一探针名；`write_probe(&probe)` 失败 → `let _ = remove_probe(&probe)`（清理可能的半写文件），返回 `false`。
  4. `let _ = remove_probe(&probe)`；无论删除成功与否返回 `true`（写入成功即证明可写；残留由下次探测清理）。
- `probe_writable_dir(dir)` 用真实 `std::fs::write` / `std::fs::remove_file` 调用 `probe_writable_dir_with`；文档更新为上述语义（不再声称"写入且删除成功才可写"）。
- 对抗性边界：陈旧文件不可删（Windows 锁）不失败；目录中存在无关文件保留；`dir` 是文件路径（`create_dir_all` 失败）→ `false`；探针名可解析 pid。

### D4 lldb-server 设备 ABI 解析

在 `packages/cli/src/build/ohos.rs`：

- 常量：`LLDB_SERVER_FILE: &str = "lldb-server"`、`LLDB_CLANG_RESOURCE_ROOT: &str = "llvm/lib/clang"`、`LLDB_HMS_ROOT: &str = "hms/native/lldb"`、`OHOS_ABILITY_SRC_ENV: &str = "DIOXUS_OHOS_ABILITY_SRC"`（由 `build/mod.rs` re-export 供 scaffold/request/manifest 使用）。
- `pub(crate) fn ohos_lldb_server_abi_dir(triple: &Triple) -> Result<&'static str>`：
  - 先校验 `triple.to_string().ends_with("-ohos")`，否则 `bail!("OpenHarmony lldb-server requires an OpenHarmony target triple, got {triple}")`。
  - `Aarch64(_)` → `"aarch64-linux-ohos"`；`Arm(_)` → `"arm-linux-ohos"`；`X86_64` → `"x86_64-linux-ohos"`；`X86_32(_)` → 显式 `bail!` 说明 i686/32-bit x86 无设备 lldb-server（列出支持的 ABI）；其它架构 → `bail!` 含 triple。
- `pub(crate) fn ohos_lldb_server_candidates_with(native_root: &Path, sdk_root: &Path, triple: &Triple, clang_versions: &[String]) -> Result<Vec<PathBuf>>`：按 `clang_versions` 顺序生成 `native_root/llvm/lib/clang/<ver>/bin/<abi>/lldb-server`，最后追加 `sdk_root/hms/native/lldb/<abi>/lldb-server`。不生成任何 `native_root/llvm/bin/lldb-server` 候选。
- `OhosTools::lldb_server_candidates(&self, triple) -> Result<Vec<PathBuf>>`：以 `list_versions_desc(&native_root.join("llvm/lib/clang"))` 取版本降序（目录不存在返回空，继续 HMS 候选）。
- `pub(crate) fn resolve_ohos_lldb_server_with(tools: &OhosTools, triple: &Triple, exists: impl Fn(&Path) -> bool) -> Result<PathBuf>`：候选首个 `exists` 命中返回；否则 `bail!` 错误列出全部期望候选：具体候选路径（如存在 clang 版本目录）与 HMS 路径；当 `clang_versions` 为空（无具体 clang 候选）时，错误列表**额外**包含模式路径 `native_root/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server`，保证空 SDK 树错误同时含 clang 模式与 HMS 路径。错误附提示安装/更新 OpenHarmony SDK native 工具链或设置 `OHOS_SDK_HOME`。
- `OhosTools::lldb_server(&self, triple: &Triple) -> Result<PathBuf>`：以 `|p| p.is_file()` 调用 `resolve_ohos_lldb_server_with`（排除同名目录）。
- 不修改 `llvm_bin()` 本身（其它工具仍用）；OHOS debugger 不再调用 `llvm_bin().join("lldb-server")`。

### D5 debugger setup 计划与调试端口常量

在 `packages/cli/src/build/ohos_deploy.rs`：

- 常量：`OHOS_DEBUGGER_HOST_PORT: u16 = 10086`、`OHOS_DEBUGGER_DEVICE_DIR: &str = "/data/local/tmp/dx"`、`OHOS_DEBUGGER_DEVICE_LLDB_SERVER: &str = "/data/local/tmp/dx/lldb-server"`。
- `ohos_debugger_attach_plan(url_scheme, device, pid, lldb_server: &Path) -> OhosDebuggerPlan`（去掉 `host_port` 参数，端口取常量）：
  - `setup_commands` 依次：
    1. `[<device prefix>, "shell", "mkdir", "-p", OHOS_DEBUGGER_DEVICE_DIR]`
    2. `[<device prefix>, "file", "send", lldb_server.display(), OHOS_DEBUGGER_DEVICE_LLDB_SERVER]`
    3. `[<device prefix>, "shell", "chmod", "755", OHOS_DEBUGGER_DEVICE_LLDB_SERVER]`
    4. `[<device prefix>, "fport", "tcp:10086", "tcp:10086"]`（用常量格式化）
  - `server_command`：`[<device prefix>, "shell", "cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:10086'"]`（用常量格式化）。
  - `attach_url`：沿用现有 CodeLLDB JSON，端口用常量（`platform connect connect://localhost:10086`）。
- `ohos_debugger_attach_plan_or_err(url_scheme, device, bundle_id, pid_output, lldb_server: &Path) -> Result<OhosDebuggerPlan>`：校验 pid 后直接调用 attach plan；删除 `Option<&Path>` 与 `lldb_server_expected` 参数（缺失/不支持已在 `tools.lldb_server(&triple)?` 解析期带候选路径报错）。
- 使用点：`builder.rs::open_debugger` OHOS 臂 `let lldb_server = tools.lldb_server(&self.build.triple)?;` 并传 `&lldb_server`，不再传 `10086`；`serve/runner.rs::cleanup_ohos_port_forwards` 的 `ohos_port_forward_cleanup_plan(..., OHOS_DEBUGGER_HOST_PORT)`（导入常量）。`ohos_port_forward_cleanup_plan` 保持 `debugger_host_port` 参数（测试用常量传参）。Android 调试分支不改。

### D6 lldb-server 子进程生命周期

在 `packages/cli/src/build/builder.rs`：

- 新增：
  ```rust
  pub(crate) struct OhosLldbServerHandle {
      stop: Option<tokio::sync::oneshot::Sender<()>>,
      task: JoinHandle<()>,
  }
  ```
  - `pub(crate) async fn stop(mut self)`：`take` 发送 stop 信号后 `let _ = self.task.await;`（等待监控任务结束，从而等待子进程被 kill/drop）。
  - `impl Drop`：若 `stop` 仍为 `Some`，发送停止信号（不阻塞）；保证 `AppBuilder` 被 drop 时监控任务被取消、`Child` 被 drop 触发 `kill_on_drop(true)`。
- `fn spawn_ohos_lldb_server(child: Child) -> OhosLldbServerHandle`：创建 oneshot；`tokio::spawn(async move { tokio::select! { exit = monitor_ohos_lldb_server(child) => log_ohos_lldb_exit(exit), _ = stop_rx => {} } })`；`log_ohos_lldb_exit` 抽取现有 debug/warn 日志。`monitor_ohos_lldb_server` 签名与行为保持不变（stderr 收集、退出摘要）。`monitor_ohos_lldb_server(child)` 调用位于 `spawn_ohos_lldb_server` 内，`open_debugger` OHOS 臂调用 `spawn_ohos_lldb_server(child)`。
- `AppBuilder` 新增字段 `pub(crate) ohos_lldb_server: Option<OhosLldbServerHandle>`（`new()` 初始化为 `None`）；新增 `async fn stop_ohos_lldb_server(&mut self)`：`if let Some(handle) = self.ohos_lldb_server.take() { handle.stop().await; }`。
- 回收调用点：
  - `open_debugger` OHOS 臂：先 `self.stop_ohos_lldb_server().await;` 再启动新子进程；子进程命令 `.kill_on_drop(true)`（替换 `kill_on_drop(false)`）；`let handle = spawn_ohos_lldb_server(child); self.ohos_lldb_server = Some(handle);`。
  - `soft_kill` OHOS 分支：在 abort `spawn_handle` 之后、force-stop 之前调用 `self.stop_ohos_lldb_server().await;`。
  - `open_ohos` 起始：调用 `self.stop_ohos_lldb_server().await;`（覆盖不经 `soft_kill` 的重启路径）。
- `LldbServerExit`/`lldb_server_exit_summary` 不变。

### D7 `bundle_identifier()` 返回 `Result<String>` 与全部调用点

`BuildRequest::bundle_identifier(&self) -> Result<String>`：直接 `resolve_bundle_identifier(self.config.resolved_identifier(platform), self.bundle, self.executable_name())` 并返回结果；删除 `tracing::error!` + `com.example.*` 回退分支。规划期 `Platform::Ohos` 分支已对 identifier 校验并 `?`，此处为防御性传播。

调用点（全部已在基线核实；除特别说明外均 `?` 传播）：

| 位置 | 上下文 | 处理 |
|------|--------|------|
| `build/builder.rs::soft_kill` (881) | `Result<()>` | `let bundle_id = self.build.bundle_identifier()?;` |
| `build/builder.rs::hotpatch` (1025, 1067) | `Result<JumpTable>` | `?` |
| `build/builder.rs::copy_file_to_ohos_tmp` (1238) | `Result<PathBuf>` | `?` |
| `build/builder.rs::open_ios_sim` (1326) | `Result<()>` | 提前 `let bundle_id = self.build.bundle_identifier()?;` 再 `.arg(&bundle_id)` |
| `build/builder.rs::open_ios_device` (1346) | `Result<()>` | `?` |
| `build/builder.rs::open_android` (1677) | `Result<()>` | `?` |
| `build/builder.rs::open_ohos` (1850) | `Result<()>` | `?` |
| `build/builder.rs::open_debugger` Android 臂 (2070) | `Result<()>` | 提前 `let bundle_id = self.build.bundle_identifier()?;` 再 `.arg(&bundle_id)` |
| `build/builder.rs::open_debugger` OHOS 臂 (2147) | `Result<()>` | `?` |
| `build/request.rs::build_ohos_app_dir` (3196) | `Result<...>` | `bundle_name: self.bundle_identifier()?,` |
| `build/android.rs::build_android_app_dir` (81) | `Result` | `?` |
| `build/apple.rs::info_plist_contents` (232, 266) | `Result<String>` | `self.bundle_identifier()?` |
| `build/apple.rs::codesign_apple` (298) | `Result<()>` | `let bundle_id = self.bundle_identifier()?;` |
| `build/apple.rs::compile_widget_extensions` (977) | `Result<()>` | `let app_bundle_id = self.bundle_identifier()?;` |
| `bundler/mod.rs::bundle_identifier` (228) | wrapper | 改为 `pub(crate) fn bundle_identifier(&self) -> Result<String>`，返回 `self.build.bundle_identifier()` |
| `bundler/macos.rs::create_macos_info_plist` (469) | `Result<plist::Dictionary>` | `self.bundle_identifier()?` |
| `bundler/windows.rs::bundle_windows_msi` (125)、`::bundle_windows_nsis` (451) | `Result` | `self.bundle_identifier()?` |
| `cli/hotpatch.rs::HotpatchTip::run` (109) | async `Result` | `&request.bundle_identifier()?` |
| `serve/runner.rs::client_connected` (1027) | 返回 `()` | 见下 |

`client_connected` 显式降级写法：

```rust
if self.client.build.bundle == BundleFormat::Ios {
    let bundle_id = match self.client.build.bundle_identifier() {
        Ok(bundle_id) => bundle_id,
        Err(err) => {
            tracing::warn!(
                "Skipping iOS runtime asset directory lookup: failed to resolve bundle identifier: {err}"
            );
            return;
        }
    };
    let res = Command::new("xcrun")
        .arg("simctl")
        .arg("get_app_container")
        .arg("booted")
        .arg(bundle_id)
        .output()
        .await;
    // 既有后续处理不变
}
```

（iOS 查询是该函数末尾唯一后续逻辑，`return` 仅跳过查询；不 panic、不吞成 `com.example.*` 回退值。源码断言检查 `client_connected` 内 `bundle_identifier()` 出现于 `match` 且含 `Err(err)` + `tracing::warn!` + `return;`，不含 `.arg(self.client.build.bundle_identifier())`。）

### D8 `--bundle ohos` 平台推导

- `pub(crate) fn effective_platform(platform: Platform, bundle: Option<BundleFormat>) -> Platform`：`(Platform::Unknown, Some(BundleFormat::Ohos)) => Platform::Ohos`，其余返回 `platform`（显式 `--platform` 永远优先；`--bundle android/web/ios/macos/windows/linux/server/liveview` 不推导）。
- `BuildRequest::new` 起始处 `let platform = effective_platform(args.platform, args.bundle);`，把函数体内所有 `args.platform` 读取（约 707、727、790 及 `let mut platform = args.platform;` 869）替换为局部 `platform`；后续 `Platform::Unknown => {}` 与 `Platform::Ohos => { ... }`（校验 identifier/lib_name、设备 ABI 探测、`choose_ohos_triple`）以及 triple/bundle 选择（1089-1101）均基于推导结果，使 `--bundle ohos` 与 `--platform ohos` 等价。
- 显式 `--platform android --bundle ohos` 保持 Android（不推导）；`Platform::Unknown` 且 `bundle=None` 保持 `Unknown`；其余所有显式 platform 变体（MacOS/Windows/Linux/Ios/Server/Liveview/Android）均原样返回。
- `packages/cli/src/cli/target.rs` 不修改：该文件只负责 clap 解析 `--bundle`/`--platform`，平台推导集中在 `request.rs` 的 `BuildRequest::new`，避免解析层与请求规划层双份逻辑。

### D9 open 计划失败回滚 rport

- `ohos_deploy.rs` 新增 `pub(crate) fn ohos_open_rollback_plan(device: Option<&str>, port: u16) -> Vec<Vec<String>>`：`[<prefix>, "rport", "rm", "tcp:<port>", "tcp:<port>"]`。
- `builder.rs::execute_ohos_open_commands_with_cleanup(hdc: &Path, commands: &[Vec<String>], rollback_commands: &[Vec<String>]) -> Result<()>`：
  - 顺序执行 `commands`；第 `index` 条失败时：
    - `index == 0`：不执行回滚，返回原错误。
    - `index > 0`：best-effort 依次执行 `rollback_commands`（忽略失败细节，但收集首个清理错误）；返回错误保留原错误消息并追加清理错误（如 `; failed to roll back port forwarding: <cleanup error>`）。
  - 全部成功返回 `Ok(())`，不执行回滚。
  - **删除**旧 `execute_ohos_open_commands(hdc, commands)` 包装，避免测试专用/无调用方私有死代码触发 `clippy -D warnings`；既有测试改调用 `execute_ohos_open_commands_with_cleanup(&hdc, &commands, &[])`。
- `open_ohos` 生成 `let rollback = ohos_open_rollback_plan(device.as_deref(), port);` 并调用 `execute_ohos_open_commands_with_cleanup(&hdc, &commands, &rollback).await`。

### D10 `.env` override 注入、open 计划多目标发送、sandbox 目标与设备路径规范化

- `ohos_deploy.rs` 新增 `pub(crate) fn ohos_device_path(dir: &Path, name: &str) -> String`：
  - 将 `dir` 的 `to_string_lossy()` 与 `name` 中 `\` 替换为 `/`；合并重复 `/`；去掉 `dir` 末尾 `/`（保留根 `/`）；去掉 `name` 前导 `/`；`name` 为空时返回规范化后的 `dir`（无尾随 `/`，根 `/` 除外）；结果不以 `\` 出现。
- `ohos_open_command_plan(device, application_id, port, hap_path, env_file, remote_env_dirs: &[PathBuf], args)`：
  - 顺序：`rport` 建立；对 `remote_env_dirs` 中每个目录依次 `[shell mkdir -p <normalized dir>]`、`[file send <env_file> <normalized dir>/.env]`；然后 force-stop、install、aa start（含可选 want args）。
  - 目录与 `.env` 路径经 `ohos_device_path` 规范化（`\`→`/`、去尾随 `/`）；`file send` 源路径为宿主路径，保留 `env_file.display()`。
  - 无 env 覆盖时 `remote_env_dirs` 为 2 个（fallback + temp），计划命令数 8；有 env 覆盖时为 1 个，命令数 6。
- `stage_ohos_file_to_session_cache`：`let staging_dir = dioxus_cli_config::ohos_remote_staging_dir(); let staged_path = ohos_device_path(&staging_dir, &bundled_name.to_string_lossy());`；`mkdir -p` 参数用父路径规范化结果（若 `bundled_name` 含子目录，其父路径已包含在规范化结果中；实现时对 `staged_path` 取 `/` 前的父路径字符串）；`file send` 目标用 `staged_path`；返回 `PathBuf::from(staged_path)`。
- `ohos_staged_patch_target(name)` = `ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), name)`。
- `copy_file_to_ohos_tmp`：`let sandbox_target = PathBuf::from(ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), &bundled_name.to_string_lossy()));`。
- `ohos_env_with_override_dirs(envs: &[(String, String)], asset_override_dir: &Path) -> Vec<(String, String)>`：
  - 复制 `envs`；若不存在键 `OHOS_ASSET_OVERRIDE_DIR_ENV`，追加 `(OHOS_ASSET_OVERRIDE_DIR_ENV.to_string(), normalized_dir)`（`\`→`/`、去尾随 `/` 保留根）。已存在同名键（无论值）保留原条目、不重复追加。
  - **不注入** `DIOXUS_OHOS_SESSION_CACHE_DIR`（外部 runtime override，见 D1）。
  - `open_ohos` 调用 `let envs = ohos_env_with_override_dirs(&envs, &dioxus_cli_config::ohos_asset_override_dir());` 后再 `write_ohos_env_file(&session_cache, &envs)`。
- 边界：目录含空格保持原样；`Path::new("C:\\x\\dx\\")` 规范化用于测试；空 name；`name` 含反斜杠（如 `r"\b\c.so"` → `/a/b/c.so`）；`name` 为 `/`（bundled_name 无文件名）由 `stage_ohos_file_to_sandbox` 既有校验拒绝。
- 测试隔离：`patch.rs` 与 `ohos_deploy.rs` 的 staged target 测试用 `ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), name)` 动态比较（不修改进程 env），默认值另用纯函数 `resolve_ohos_asset_override_dir(None)` 断言，避免受环境变量污染。

### D11 bftpd 启动确认轮询可配置

- 常量：`OHOS_BFTPD_START_TIMEOUT: Duration = Duration::from_secs(5)`、`OHOS_BFTPD_POLL_INTERVAL: Duration = Duration::from_millis(200)`、`OHOS_BFTPD_POLL_MAX_INTERVAL: Duration = Duration::from_secs(1)`、`OHOS_BFTPD_TIMEOUT_ENV: &str = "DIOXUS_OHOS_BFTPD_TIMEOUT_MS"`。
- `pub(crate) struct OhosBftpdPollConfig { pub(crate) total_timeout: Duration, pub(crate) initial_interval: Duration, pub(crate) max_interval: Duration }`，`Default` 为上述常量；`OhosBftpdPollConfig::from_env(get: impl Fn(&str) -> Option<String>) -> Self`：读取 `OHOS_BFTPD_TIMEOUT_ENV`，trim 后 `parse::<u64>()` 成功且 `> 0` 时 `total_timeout = Duration::from_millis(ms)`，否则默认（空/空白/0/负数/溢出/非法串均回落默认）；`initial_interval`/`max_interval` 保持默认，循环中 `sleep(interval.min(remaining))` 处理短超时。
- `ensure_ohos_bftpd_with(hdc, device, application_id, config: OhosBftpdPollConfig) -> Result<()>`：
  1. 初始 `ps -ef` 检查：命令 IO/启动错误 `?`；`ohos_ps_output_is_error(success, combined)` → `bail!("Failed to inspect OpenHarmony processes: ...")`（保持旧语义）；已运行直接 `Ok(())`。
  2. `aa process ... -p /system/bin/bftpd -D -p 9021 -S` 启动（沿用 `ensure_hdc_success`）。
  3. 轮询：`let start = tokio::time::Instant::now(); let mut interval = config.initial_interval; let mut last_output = initial_combined; loop { let remaining = config.total_timeout.saturating_sub(start.elapsed()); if remaining.is_zero() { break; } tokio::time::sleep(interval.min(remaining)).await; let (success, stdout, stderr) = check_ps().await?; last_output = format!("{stdout}{stderr}"); if !ohos_ps_output_is_error(success, &last_output) && ohos_bftpd_process_running(&last_output) { return Ok(()); } interval = (interval * 2).min(config.max_interval.max(config.initial_interval)); }` 超时 `bail!("bftpd did not start in time; ps output: {last_output}")`。
  - 轮询中 `ps` 命令启动失败（`check_ps` 的 `Command::output` 错误）→ `?` 立即返回 `Failed to inspect OpenHarmony processes`；轮询中 `ps` 非零退出或含错误标记 → 视为未就绪继续轮询直至超时（保持旧实现语义，不提前报错）；`aa process` 失败 → 原 label 错误。
  - `total_timeout == 0`：仍执行初始检查与 `aa process` 启动，随后循环首次 `remaining.is_zero()` 即 break 报错（含初始 ps 输出），不睡眠、不无限等待。
- `ensure_ohos_bftpd(hdc, device, application_id)` 调用 `ensure_ohos_bftpd_with(..., OhosBftpdPollConfig::from_env(|k| std::env::var(k).ok()))`。
- 删除不再使用的 `ohos_bftpd_start_confirmed` 及对应测试 `ohos_bftpd_start_requires_confirmation`（由轮询测试替代）。fake hdc 增加 `ps_poll_fail` 模式（初始 `ps` 输出 `init`，启动后 `ps` 退出 1）以覆盖轮询中 ps 错误语义 UT `ensure_ohos_bftpd_polling_ps_failure_times_out`。

### D12 脚手架候选、常量与 README 注释修正

- `build/ohos.rs` 定义 `pub(crate) const OHOS_ABILITY_SRC_ENV: &str = "DIOXUS_OHOS_ABILITY_SRC"` 并在 `build/mod.rs` re-export；`cli/ohos_scaffold.rs::ability_src_from_env`/`find_sibling_ability_crates`、`build/request.rs::ohos_ability_setup`、`build/ohos_manifest.rs` 测试均引用常量（消除字面量）。
- `cli/ohos_scaffold.rs` 定义候选布局常量：`OHOS_ABILITY_DEPS_TAURI_DIR = "deps-tauri3"`、`OHOS_ABILITY_CRATES_DIR = "openharmony-ability"`、`OHOS_ABILITY_CRATES_SUBDIR = "crates"`、`OHOS_ABILITY_MEMBER = "ability"`、`OHOS_ABILITY_DERIVE_MEMBER = "derive"`，`ability_crates_candidates` 使用常量并保留现有优先级注释（env → 祖先 deps-tauri3 → 祖先 sibling）；`ability_crates_in` 保持校验 `<candidate>/ability/Cargo.toml` 与 `<candidate>/derive/Cargo.toml` 均存在（其中 `<candidate>` 为 `<...>/crates` 目录）。
- 修正 `OHOS_README_SECTION`：
  - 图标段落改为准确表述：内置占位 PNG 在文件缺失或内容仍等于内置占位图时写入；自定义 `background.png`/`foreground.png`/`startIcon.png` 保留。不得出现 "only written when absent"。
  - debugger 段落改为：CLI 按构建目标 ABI 选择 SDK 内的设备 `lldb-server`（`native/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server` 或 `hms/native/lldb/<abi>-linux-ohos/lldb-server`），推送到 `/data/local/tmp/dx/lldb-server`，`hdc fport` 转发端口 10086 并打开 CodeLLDB attach URL；不得出现 `llvm/bin/lldb-server`。
  - README 测试期望子串：`native/llvm/lib/clang/`、`hms/native/lldb/`、`/data/local/tmp/dx`、`fport`、`10086`、`placeholder`、`custom`；禁止子串：`llvm/bin/lldb-server`、`only written when absent`；脚手架生成 README 同样断言。
- `ability_crates_candidates`/`find_sibling_ability_crates` 文档与实现一致；新增测试验证 env 指向无效目录时回落到祖先 `deps-tauri3` 候选。`build/mod.rs` re-export 源码断言切片生产段（`split("#[cfg(test)]").next()`）。

### D13 注释一致性修正与代码卫生

- `request.rs`：把 "Upstream plugin packages declare their `@ohos-rs/ability` dependency as `workspace:*`..." 文档块移到 `rewrite_ohos_workspace_spec` 上；`resolve_ohos_hap_path` 保留自身 "Resolve the final HAP path..." 文档。
- `request.rs::OHOS_PLUGIN_FACTORIES`：移入 `#[cfg(test)] mod tests` 内并保留用途注释（"Test-only registry of bridge plugin factories used by `every_bridge_factory_is_registered`"）；生产代码不再出现。
- `ohos_deploy.rs::decode_ohos_want_args`/`hex_nibble`：核对已在 `#[cfg(test)] mod tests` 内且有 doc 注释，保持；补测试断言生产段不含二者（防回归）。
- `ohos_manifest.rs::ohos_permission_entries`：签名改为 `ohos_permission_entries(config: &DioxusConfig) -> Result<Vec<OhosPermissionEntry>>`；更新 `request.rs:676` 与测试调用点（`ohos_manifest.rs` 测试 5 处）；文档注释同步说明返回 `OhosPermissionEntry { name, reason_resource }`，删除"reason string resources"等与结构不一致描述。
- `request.rs::ohos_default_description`：保留 `format!("{executable_name} (Dioxus OHOS app)")`（用户可读、非空、无占位句式 "Please describe the basic information."）；文档注释说明保留理由（唯一默认后缀，package description 存在时原样使用），测试断言精确输出与无旧占位串。
- `ohos_project.rs::write_ohos_placeholder_png`：现有注释与实现一致（缺失或内容等于 `PLACEHOLDER_PNG` 时写入，否则保留）；补边界测试（空自定义文件保留、内容等于占位图时保持 Ok 且内容不变、缺失写入）并在文档注明手工替换方式；不改图像内容，不新增图标配置。
- `ohos_deploy.rs` 常量收敛：`OHOS_BFTPD_PORT`、`OHOS_WANT_ARGS_KEY` 已有；新增 `OHOS_DEBUGGER_*`、`OHOS_BFTPD_*`、`PROBE_FILE_PREFIX`（cli-config）；不保留无依据 `#[allow(dead_code)]`（p1 范围内检查并清理）。合理例外：`apple.rs:659` serde 字段、`ohos_scaffold.rs:51` 生成代码属性字符串（非 Rust 属性）保持现状，不改动。

### 注释一致性核对清单（实现时逐条核对）

| 注释/doc | 位置 | 与实现一致的要求 |
|----------|------|------------------|
| `OHOS_SESSION_CACHE_DIR`/`OHOS_SESSION_CACHE_FALLBACK_DIR`/`OHOS_ASSET_OVERRIDE_DIR` doc | `cli-config/src/lib.rs` | 值、用途、回落分离与常量一致 |
| `session_cache_dir` doc | `cli-config/src/lib.rs` | 说明平台优先级与 OHOS/Android 忽略 `SESSION_CACHE_DIR` |
| `ohos_session_cache_dir` doc | `cli-config/src/lib.rs` | 说明设备分支（env→probe→fallback）与宿主分支（无 fs 规划） |
| `resolve_ohos_planned_session_cache_dir`/`ohos_planned_session_cache_dir`/`resolve_ohos_planned_env_dirs`/`ohos_planned_env_dirs`/`resolve_ohos_remote_staging_dir`/`ohos_remote_staging_dir` doc | `cli-config/src/lib.rs` | 说明纯计算、env 语义、默认值；env 规划返回两目录 |
| `session_cache_dir_from` doc | `cli-config/src/lib.rs` | 说明 android→ohos→SESSION_CACHE_DIR 顺序 |
| `probe_writable_dir`/`probe_writable_dir_with` doc | `cli-config/src/lib.rs` | 说明唯一探针名、陈旧清理、删除失败仍可写 |
| `OhosTools::lldb_server*` / `ohos_lldb_server_abi_dir` / `resolve_ohos_lldb_server_with` doc | `build/ohos.rs` | 说明设备 ABI 候选顺序、i686 拒绝、缺失错误含 clang 模式与 HMS 路径 |
| `ohos_debugger_attach_plan(_or_err)` doc | `build/ohos_deploy.rs` | 说明 setup 首条 mkdir、设备 ABI 二进制、端口常量 |
| `ohos_open_rollback_plan` / `execute_ohos_open_commands_with_cleanup` doc | `build/ohos_deploy.rs` / `builder.rs` | 说明中途失败回滚与错误合并 |
| `ohos_device_path` doc | `build/ohos_deploy.rs` | 说明 `/` 规范化规则（含 name 中反斜杠） |
| `ohos_staged_patch_target` doc | `build/ohos_deploy.rs` | 说明基于 `ohos_asset_override_dir()` 与 `ohos_device_path` |
| `ohos_open_command_plan` doc | `build/ohos_deploy.rs` | 说明多目标 `.env` 发送目录与规范化路径 |
| `OhosBftpdPollConfig` / `ensure_ohos_bftpd_with` doc | `build/ohos_deploy.rs` | 说明默认超时/退避、env 解析、轮询 ps 错误语义、超时错误 |
| `effective_platform` doc | `build/request.rs` | 说明仅 `Unknown + bundle ohos` 推导 |
| `bundle_identifier` doc | `build/request.rs` | 说明返回 `Result`、不回退 |
| `rewrite_ohos_workspace_spec` / `resolve_ohos_hap_path` doc | `build/request.rs` | 注释归属与函数匹配 |
| `ohos_permission_entries` doc | `build/ohos_manifest.rs` | 返回字段与无未使用参数描述一致 |
| `OHOS_README_SECTION` | `cli/ohos_scaffold.rs` | lldb-server 设备 ABI 路径/端口 10086/图标写入语义与实现一致 |
| `write_ohos_placeholder_png` doc | `build/ohos_project.rs` | 缺失或等于占位图时写入、自定义保留 |

### 文件粒度规划

| 文件 | 预计新增/修改行（含 UT） | 说明 |
|------|--------------------------|------|
| `packages/cli-config/src/lib.rs` | ~260（生产 ~140 + UT ~120） | 常量/纯函数/probe 语义/UT |
| `packages/cli/src/build/ohos.rs`（+`ohos/tests.rs`） | ~170（生产 ~90 + UT ~80） | ABI 映射、候选/解析、缺失模式路径、常量 |
| `packages/cli/src/build/request.rs` | ~200（生产 ~60 + UT ~140） | effective_platform、bundle_identifier Result、注释/夹具/卫生 |
| `packages/cli/src/build/ohos_deploy.rs` | ~600（生产 ~290 + UT ~310） | 常量、设备路径、open 计划多目标/回滚、debugger 计划、env 注入、bftpd 轮询、UT |
| `packages/cli/src/build/builder.rs` | ~280（生产 ~150 + UT ~130） | 回滚执行、lldb 解析/生命周期、open_ohos、调用点 `?` |
| `packages/cli/src/build/builder/tests.rs` | ~200 | 回滚/生命周期/源码断言 UT |
| `packages/cli/src/build/ohos_manifest.rs` | ~30 | 参数清理、常量引用、测试调用点 |
| `packages/cli/src/build/ohos_project.rs`（+tests） | ~25 | 占位 PNG 边界 UT/注释 |
| `packages/cli/src/build/patch.rs`（测试） | ~15 | staged target 断言更新（env 隔离） |
| `packages/cli/src/build/{android.rs,apple.rs}`、`bundler/{mod.rs,macos.rs,windows.rs}`、`cli/hotpatch.rs` | ~35 | `bundle_identifier()` Result 传播 |
| `packages/cli/src/serve/runner.rs` | ~45（生产 ~15 + UT ~30） | 端口常量、client_connected 降级、源码断言 |
| `packages/cli/src/cli/ohos_scaffold.rs` | ~100（生产 ~50 + UT ~50） | 常量/README/候选测试 |

新增/修改函数均 ≤150 行；`BuildRequest::new` 仅起始绑定与替换读取，不增加分支；`ohos_deploy.rs` 轮询循环拆为 `ensure_ohos_bftpd_with` + 配置结构，控制单函数长度。`packages/cli/src/cli/target.rs` 不修改（见 D8）。

## Risks & Trade-offs

- [lldb-server SDK 布局跨版本差异（clang 版本目录、HMS 与 OpenHarmony SDK、Windows/Unix）] → 候选列表 + 版本降序 + `is_file()` 判定 + 缺失错误列出具体候选或 clang 模式路径与 HMS 路径；host UT 用 fake SDK 树覆盖 aarch64/arm/x86_64、HMS 回落、仅 `llvm/bin/lldb-server(.exe)` 不命中、空 SDK 树错误；真机 attach 留待 p3 文档验证步骤。
- [设备沙箱回落目录 `/data/storage/el2/base/files/dx/session/` 由 `hdc shell mkdir -p`/`file send` 写入的可行性未在真机验证] → roadmap 已列为无法判定项；设计保持 open 计划失败可观测（命令 label+输出），支持 `DIOXUS_OHOS_SESSION_CACHE_DIR` 显式覆盖；p3 记录真机验证步骤，不伪造 PASS。
- [`.env` 双目标发送（fallback + temp）在沙箱不可写时仍会失败] → 沙箱发送失败意味着回落路径不可用；探针 true 场景下应用可读 temp `.env`，但 CLI 无法预知探针结果，故两处都发送以保证一致性；若沙箱写入失败，open 失败并暴露错误（可观测），不静默丢 `.env`。
- [`DIOXUS_OHOS_SESSION_CACHE_DIR` 宿主/设备不对称：仅在宿主设置时设备在加载 `.env` 前解析不到覆盖路径] → 文档明确该变量须在宿主与设备进程环境一致设置；CLI 不将 session 目录注入 `.env`；设置覆盖时仅向覆盖目录发送 `.env`；无覆盖时发送到 fallback + temp 两个候选，覆盖设备探针 true/false 两种结果。
- [设备临时目录 `/data/local/tmp/dx` 对应用进程不可写] → 设备侧 `probe_writable_dir` 探测失败回落沙箱 session 目录（已核实 `/data/local/tmp` 为 `drwxrwx--x shell shell`）；宿主暂存仍用 shell 可写的临时目录（`ohos_remote_staging_dir`），不混用。
- [`--bundle ohos` 推导改变仅传 `--bundle ohos` 的调用行为] → 仅 `(Unknown, Some(Ohos))` 推导，显式 `--platform` 优先；矩阵 UT 覆盖所有 platform 变体 + `BuildRequest::new` 源码断言；`--bundle android/web` 不变；`cli/target.rs` 不改。
- [`bundle_identifier()` 改 Result 波及 19 处调用] → 全部列出并逐一改为 `?`；`runner.rs::client_connected` 无法传播，显式 `match Err` + warn + `return`；编译器强制检查所有调用点。
- [`probe_writable_dir` 清理陈旧探针可能误删同进程并发探针] → 探针名含唯一计数，清理仅针对 pid 不匹配或不可解析条目；同进程条目保留；Windows 删除失败忽略。
- [Windows 设备路径反斜杠] → 所有设备侧路径经 `ohos_device_path` 统一 `/`；UT 覆盖 `\` 目录、`\` name、尾随 `/`、空 name、含空格路径。
- [bftpd 超时可配置后默认行为变化（5s vs 600ms）] → 慢设备更稳健；快速失败场景通过 `DIOXUS_OHOS_BFTPD_TIMEOUT_MS` 缩短；UT 用 `ensure_ohos_bftpd_with` 小超时避免测试变慢；`total_timeout=0` 在初始检查/启动后立即报错（不睡眠）。
- [open 回滚命令本身失败] → best-effort，不掩盖原错误，合并清理错误文本；`index==0` 不触发回滚（未建转发）。
- [lldb-server 子进程回收依赖 `kill_on_drop(true)` 与 `tokio::select!` 取消] → `OhosLldbServerHandle::stop` 等待监控任务结束；`Drop` 兜底发送停止信号；host UT 用真实短生命周期进程验证停止在超时内完成。
- [删除 `ohos_bftpd_start_confirmed`、`execute_ohos_open_commands` 包装与 `ohos_permission_entries` 参数影响既有测试] → 同步更新测试调用；`ohos_deploy` 假 hdc 模式沿用（模式经 `-t <mode>` 传入）并新增 `ps_poll_fail`。
- **未验证真机/环境项（交给 p3 记录，不伪造 PASS）**：
  1. DevEco HMS SDK `hms/native/lldb/<abi>-linux-ohos/lldb-server` 实际布局与 `OhosTools::native_root()` 解析（依赖 `llvm/bin` 存在）在真实 SDK 上的组合结果；
  2. 设备应用进程对 `/data/local/tmp/dx` 探针的实际结果（预期 false）；
  3. `hdc shell mkdir -p`/`file send` 写入 `/data/storage/el2/base/files/dx/session/` 与 `/data/storage/el2/base/files/dx/` 的权限可行性；
  4. bftpd 在真机上的实际启动耗时与 5s 默认超时是否足够；
  5. `hdc fport` + CodeLLDB 实际 attach 流程；
  6. `ftpget -M` 创建沙箱目录与 `copy_ohos_staged_file_to_sandbox` 在真机的行为。

## Test Design

### 测试策略

- 单元测试：全部新增/修改逻辑放在各自 `#[cfg(test)] mod tests`（`cli-config/src/lib.rs`、`build/ohos/tests.rs`、`build/request.rs`、`build/ohos_deploy.rs`、`build/builder/tests.rs`、`build/ohos_manifest.rs`、`build/ohos_project/tests.rs`、`build/patch.rs`、`serve/runner.rs`、`cli/ohos_scaffold/tests.rs`）。
- 对抗性测试：每条修复至少覆盖反例/边界（空白 env、非 OHOS triple、i686、缺失候选/空 SDK、Windows 反斜杠目录与 name、删除失败、写入失败、零超时、首条失败、回滚失败合并、已存在用户 env 键、env 无效回落、占位图空文件/等值文件、探针 true/false 两侧 `.env` 覆盖）。
- 源码断言测试：用于无法在 host 直接执行 OHOS/平台专属分支的行为（`kill_on_drop(true)` 仅限 OHOS 臂、`spawn_ohos_lldb_server` 含 `monitor_ohos_lldb_server`、`effective_platform` 绑定、常量引用、README/注释文本、无 `llvm/bin/lldb-server`、无 `com.example` 回退（切片限于 `bundle_identifier` 函数体）、`OHOS_PLUGIN_FACTORIES` 位置、`client_connected` 降级分支、`open_debugger` OHOS 臂无 `10086` 字面量），与 r4 既有 `include_str!` 风格一致。
- 异步测试：`#[tokio::test]`（已有 tokio dev 依赖）用于 fake hdc 命令执行、bftpd 轮询、lldb-server 子进程停止；不新增 crate 依赖。
- 覆盖率：host 可插桩新增/修改生产行目标 ≥80%（基线 `9ab671110`）。平台专属分支列明：`#[cfg(target_env = "ohos")]` 的 `ohos_session_cache_dir` 设备分支、Windows/Unix fake hdc 分支、真实 `hdc`/lldb-server 进程路径（通过闭包/结构注入 host 测试）。
- 并发约束：实现阶段同一时刻只运行一条 cargo/dx 命令；门控顺序执行。

### 既有测试更新清单（实现时同步修改）

| 文件 | 既有测试 | 更新内容 |
|------|----------|----------|
| `cli-config/src/lib.rs` | `ohos_dirs_return_documented_constants` | 增加 `OHOS_SESSION_CACHE_FALLBACK_DIR` 值断言 |
| `cli-config/src/lib.rs` | `ut_resolve_ohos_session_cache_dir_falls_back_to_sandbox_when_probe_false` | 重命名为 `ut_resolve_ohos_session_cache_dir_falls_back_to_session_dir`，期望 `OHOS_SESSION_CACHE_FALLBACK_DIR` |
| `cli-config/src/lib.rs` | `ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true`、`ut_resolve_ohos_session_cache_dir_prefers_env` | 保持行为，确认仍通过 |
| `ohos_deploy.rs` | `open_plan_without_args_keeps_six_commands` | 改为传单目录 `remote_env_dirs`，改名为 `open_plan_with_single_env_dir_keeps_six_commands`；新增双目录 8 命令测试 |
| `ohos_deploy.rs` | `open_plan_appends_want_args_to_aa_start`、`ohos_open_plan_uses_device_serial_for_all_hdc_calls` | 适配新 `remote_env_dirs: &[PathBuf]` 签名 |
| `ohos_deploy.rs` | `ohos_debugger_plan_errors_without_lldb_server` | 删除（缺失 lldb 由 `OhosTools::lldb_server` 解析期报错；`ohos_debugger_attach_plan_or_err` 不再接收 Option/expected） |
| `ohos_deploy.rs` | `ohos_debugger_attach_plan_or_err_returns_plan_on_success`、`ohos_debugger_plan_rejects_missing_pid`、`ohos_debugger_plan_contains_fport_and_attach_url` | 适配新签名（去掉 Option/expected/host_port），setup 断言 4 条且首条为 mkdir |
| `ohos_deploy.rs` | `ohos_port_forward_cleanup_plan_removes_rport_and_fport` | 使用 `OHOS_DEBUGGER_HOST_PORT` 常量传参/断言 |
| `ohos_deploy.rs` | `ohos_bftpd_start_requires_confirmation` | 删除（`ohos_bftpd_start_confirmed` 已移除） |
| `ohos_deploy.rs` | `ohos_bftpd_helper_with_fake_hdc` | `ps_start`/`ps_missing` 改用 `ensure_ohos_bftpd_with` + 短 `OhosBftpdPollConfig`，避免默认 5s 超时拖慢测试；`ps_fail` 初始检查仍断言 `Failed to inspect`，`aa_fail` 断言原 label |
| `ohos_deploy.rs` | `ohos_stage_helpers_with_fake_hdc` | staged 路径期望改为 `ohos_device_path(&ohos_remote_staging_dir(), "libfoo-patch.so")` 形式 |
| `builder/tests.rs` | `open_ohos_propagates_hdc_failure` | 源码断言改 `execute_ohos_open_commands_with_cleanup(`、`ohos_planned_env_dirs`、`ohos_open_rollback_plan`、`ohos_env_with_override_dirs`；断言无 `execute_ohos_open_commands(`、无 `tokio::task::spawn`、透传 `&args` |
| `builder/tests.rs` | `monitor_lldb_server_reports_exit_and_stderr` | 断言 `monitor_ohos_lldb_server(` 时切片 `spawn_ohos_lldb_server`（或生产源码），不再要求 `open_debugger` 函数体含该调用 |
| `builder/tests.rs` | `soft_kill_returns_error_on_force_stop_failure`、`hotreload_asset_push_failure_is_propagated`、`builder_open_wiring_forwards_args`、`open_debugger_checks_pidof_status_and_stdout` | 适配 `bundle_identifier()?` 与 `open_debugger` OHOS 臂/签名变化，确保编译与断言通过 |
| `patch.rs` | `ohos_staged_patch_target_and_error_display` | 动态比较 `ohos_device_path(&ohos_asset_override_dir(), "libfoo-patch.so")`；默认值用纯函数断言，不污染进程 env |
| `ohos_scaffold/tests.rs` | 既有 `scaffold_uses_synced_ability_rev_and_layout_candidates` | 补充 env 指向无效目录回落祖先候选断言；README 断言新测试 |

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---------------|---------------|------|--------|
| session-dirs / 目录常量与回落目标 | `ohos_dirs_return_documented_constants`、`ut_resolve_ohos_session_cache_dir_falls_back_to_session_dir` | unit | 常量值分别为 `/data/local/tmp/dx/`、`/data/storage/el2/base/files/dx/session/`、`/data/storage/el2/base/files/dx/`；probe false → 回落为 `OHOS_SESSION_CACHE_FALLBACK_DIR` 且 `!= OHOS_ASSET_OVERRIDE_DIR` |
| session-dirs / 探针命中临时目录 | `ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true` | unit | 无 env、probe true → `OHOS_SESSION_CACHE_DIR` |
| session-dirs / 会话目录优先级矩阵 | `ut_session_cache_dir_from_platform_precedence` | unit | `(android=true, ohos=false, Some("/x"))` → android 目录；`(false, true, Some("/x"))` → ohos 目录；`(false, false, Some("/x"))` → `/x`；`(false, false, None)` → `None` |
| session-dirs / 空白与显式覆盖 | `ut_resolve_ohos_session_cache_dir_prefers_env`、`ut_resolve_ohos_planned_session_cache_dir_env_and_fallback`、`ut_resolve_ohos_remote_staging_dir_env_and_default`、`ut_resolve_ohos_asset_override_dir_env_override` | unit | `Some("  /tmp/custom  ")` → `/tmp/custom`；`Some("   ")`/`None` → 规划回落/默认；remote staging `Some("/custom")` → `/custom`，`None`/空白 → `/data/local/tmp/dx/`；asset override 语义不变 |
| session-dirs / 宿主规划返回设备路径 | `ut_ohos_session_cache_dir_host_uses_planned_value` | unit | host 上 `ohos_session_cache_dir()` 等于 `resolve_ohos_planned_session_cache_dir(env)`；无 env 时为回落目录；不创建宿主目录 |
| session-dirs / 宿主调用不探测宿主目录 | `ohos_planned_helpers_do_not_touch_host_fs` | source | `cli-config` 生产段中规划纯函数体不含 `probe_writable_dir`/`create_dir_all`/`std::fs`；`ohos_session_cache_dir` 宿主分支调用 `resolve_ohos_planned_session_cache_dir` |
| session-dirs / 宿主 `.env` 目标覆盖探针两种结果 | `ohos_planned_env_dirs_cover_both_device_probe_outcomes`、`ohos_planned_env_dirs_env_override_single_target` | unit | 无 env → `[fallback, temp]`；`resolve_ohos_session_cache_dir(None, |_| true)`（temp）与 `resolve_ohos_session_cache_dir(None, |_| false)`（fallback）均在规划目录中；env 覆盖 → 单目录且两种探针结果均等于覆盖值 |
| session-dirs / 清理陈旧探针 | `ut_probe_writable_dir_cleans_stale_probe_files` | unit | 预置 `.dioxus_write_probe_999999_0`、`.dioxus_write_probe_garbage`、`keep.txt`；探测返回 true；两个陈旧探针被删除，`keep.txt` 保留，无当前 pid 探针残留 |
| session-dirs / 删除失败仍判定可写 | `ut_probe_writable_dir_removal_failure_is_still_writable`、`ut_probe_writable_dir_temp_dir` | unit | `probe_writable_dir_with(dir, |_| true, |_| false)` → true；真实临时目录探测 true 且无 `.dioxus_write_probe_` 残留 |
| session-dirs / 写入或创建失败判定不可写 | `ut_probe_writable_dir_write_failure_is_not_writable`、`ut_probe_writable_dir_create_dir_failure_is_not_writable`、`ut_probe_file_name_is_unique_and_pid_parseable` | unit | write 闭包 false → false；`dir` 为文件路径 → false；两次生成探针名不同且前缀后可解析为当前 pid |
| request-planning / 平台推导组合矩阵 | `effective_platform_derives_ohos_from_bundle_only_when_platform_unknown` | unit | `(Unknown, Some(Ohos))`→Ohos；`(Unknown, Some(Android))`→Unknown；`(Unknown, None)`→Unknown；`(Android, Some(Ohos))`→Android；`(Ohos, None)`→Ohos；`(Ohos, Some(Web))`→Ohos；`(Web, Some(Ohos))`→Web；`(MacOS/Windows/Linux/Ios/Server/Liveview, Some(Ohos))` 均保持原 platform |
| request-planning / 请求初始化统一使用推导平台 | `build_request_new_binds_effective_platform_before_platform_reads` | source | `BuildRequest::new` 生产源码含 `let platform = effective_platform(args.platform, args.bundle);`，且函数体内 `args.platform` 仅在该绑定出现 1 次（其余读取使用局部 `platform`） |
| request-planning / 非法 OHOS identifier 报错 | `ohos_identifier_invalid_override_fails`、`bundle_identifier_does_not_swallow_errors` | unit + source | 非法 OHOS override（`com.bad-name.app`/`com.1app`/`com`）→ `Err` 含原值；`bundle_identifier` 函数体切片含 `resolve_bundle_identifier(` 与 `?`，不含 `com.example.`/`tracing::error!` 回退分支 |
| request-planning / 合法与默认 identifier | `ohos_identifier_invalid_override_fails`、`bundle_identifier_default_ohos_is_lowercase_underscored` | unit | `com.acme_app.app` → `Ok`；`None` → `com.example.myapp`；Linux 非法 override 仍走既有 fallback 逻辑 |
| request-planning / 调用点传播或显式降级 | `client_connected_skips_ios_container_lookup_on_bundle_identifier_error`（+ 编译期类型检查） | source + compile | 生产源码所有 `bundle_identifier()` 调用点要么 `?` 传播、要么在 `runner.rs::client_connected` 以 `match` 的 `Err(err)` + `tracing::warn!` + `return;` 跳过 iOS 查询（不含 `.arg(self.client.build.bundle_identifier())`）；`cargo check --all-targets` 通过 |
| debugger / aarch64/arm/x86_64 命中候选 | `ohos_lldb_server_resolves_device_abi_from_clang_resource_dir`、`ohos_lldb_server_abi_dir_maps_known_architectures` | unit | 临时 SDK 树 `native/llvm/lib/clang/15.0.4/bin/{aarch64,arm,x86_64}-linux-ohos/lldb-server`：对应 triple 命中；ABI 映射返回 `aarch64-linux-ohos`/`arm-linux-ohos`/`x86_64-linux-ohos` |
| debugger / HMS 候选与版本降序 | `ohos_lldb_server_falls_back_to_hms_lldb_dir`、`ohos_lldb_server_resolves_device_abi_from_clang_resource_dir` | unit | 仅 HMS 目录存在时命中 `sdk/hms/native/lldb/<abi>-linux-ohos/lldb-server`；clang 目录同时存在 `15.0.4` 与 `20.0.0` 时返回 `20.0.0` 路径 |
| debugger / Windows 宿主 SDK 不误用 llvm/bin | `ohos_lldb_server_ignores_host_llvm_bin_lldb_server` | unit | SDK 仅有 `native/llvm/bin/lldb-server.exe`（及 `lldb-server`）时解析返回 `Err`，错误列出 clang 模式/HMS 候选且不含 `llvm/bin/lldb-server` 命中路径 |
| debugger / i686 与不支持 triple 显式报错 | `ohos_lldb_server_rejects_i686_and_non_ohos_triple` | unit | `i686-unknown-linux-ohos` → `Err` 含 `i686`/`32-bit`；`riscv64-unknown-linux-ohos` → `Err` 含 triple；`aarch64-unknown-linux-gnu` → `Err` 含 `OpenHarmony target triple` |
| debugger / 缺失列出候选路径 | `ohos_lldb_server_missing_lists_candidate_paths` | unit | 空 SDK 树 → `Err` 同时包含 clang 模式 `llvm/lib/clang/<version>/bin/aarch64-linux-ohos/lldb-server`（含 `llvm/lib/clang/`）与 `hms/native/lldb/aarch64-linux-ohos/lldb-server`；有版本目录时列出具体路径 |
| debugger / setup 首条 mkdir 与后续命令 | `ohos_debugger_attach_plan_starts_with_mkdir_and_uses_device_abi` | unit | setup 4 条：`shell mkdir -p /data/local/tmp/dx`、`file send <lldb> /data/local/tmp/dx/lldb-server`、`shell chmod 755 /data/local/tmp/dx/lldb-server`、`fport tcp:10086 tcp:10086`；带 `-t SERIAL` 前缀与无设备前缀均正确；server command 含 `cd /data/local/tmp/dx && ./lldb-server ... '*:10086'` |
| debugger / attach URL 与端口常量 | `ohos_debugger_attach_plan_or_err_returns_plan_on_success`、`ohos_debugger_plan_uses_single_host_port_constant`、`ohos_port_forward_cleanup_plan_removes_rport_and_fport` | unit + source | `OHOS_DEBUGGER_HOST_PORT == 10086`；attach URL 含 `'pid':'4321'` 与 `platform connect connect://localhost:10086`；plan/cleanup 使用常量；`builder.rs` OHOS debugger 臂（从 `BundleFormat::Ohos => {` 起切片）与 `runner.rs::cleanup_ohos_port_forwards` 源码不含字面量 `10086` |
| debugger / 启动使用 kill_on_drop(true) | `open_debugger_uses_lldb_server_resolution_and_kills_child` | source | 切片 `open_debugger` 的 OHOS 臂：含 `lldb_server(`、`kill_on_drop(true)`、`spawn_ohos_lldb_server(`、`Stdio::null()`、`stop_ohos_lldb_server`；不含 `kill_on_drop(false)`、不含 `llvm_bin().join("lldb-server")`、不含 `10086`；切片 `spawn_ohos_lldb_server` 含 `monitor_ohos_lldb_server(` 与 `tokio::select!` |
| debugger / shutdown/重启/重复 attach 回收子进程 | `soft_kill_stops_ohos_lldb_server_before_force_stop`、`ohos_lldb_server_handle_stops_long_running_child`、`ohos_lldb_server_handle_stop_completes_after_natural_exit` | source + async | `soft_kill` OHOS 分支含 `stop_ohos_lldb_server`；`open_ohos`/`open_debugger` OHOS 臂含 `stop_ohos_lldb_server`；spawn 长生命周期子进程（`sh -c "sleep 30"` / `cmd /C "ping -n 30 127.0.0.1 >nul"`）后 `handle.stop()` 在 5s 超时内完成；自然退出子进程 stop 亦完成 |
| debugger / handle 停止与 Drop 信号 | `ohos_lldb_server_handle_drop_signals_stop` | unit | 构造含 oneshot sender 的 `OhosLldbServerHandle`，drop 后接收端收到 `Ok(())`/`Err`（通道被关闭/信号已发），不 panic |
| launch-deploy / 中途失败执行回滚 | `execute_ohos_open_commands_runs_rollback_on_mid_plan_failure` | async + fake hdc | 3 条命令中第 2 条失败：调用顺序为 cmd1、cmd2、rollback；返回 `Err` 含 cmd2 label；rollback 命令为 `rport rm tcp:<port> tcp:<port>`（含设备前缀） |
| launch-deploy / 首条失败不回滚 | `execute_ohos_open_commands_skips_rollback_on_first_failure` | async + fake hdc | 第 1 条失败：仅调用 cmd1，无 rollback 调用；返回原错误 |
| launch-deploy / 回滚错误合并 | `execute_ohos_open_commands_merges_rollback_failure` | async + fake hdc | cmd2 失败且 rollback 也失败：错误同时含原 cmd2 label 与 `roll back`/清理错误文本 |
| launch-deploy / 成功不回滚 | `execute_ohos_open_commands_success_runs_no_rollback` | async + fake hdc | 全部成功：无 rollback 调用，返回 `Ok(())` |
| launch-deploy / 注入缺失键 | `ohos_env_with_override_dirs_injects_missing_keys_only` | unit | 空 envs + `/data/storage/el2/base/files/dx/` → 含 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR=/data/storage/el2/base/files/dx`（无尾随 `/`），且不包含 `DIOXUS_OHOS_SESSION_CACHE_DIR` |
| launch-deploy / 保留用户键 | `ohos_env_with_override_dirs_injects_missing_keys_only` | unit | envs 已含 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR=/user` 时保留原值且不重复 |
| launch-deploy / open 计划 `.env` 多目标 | `open_plan_with_single_env_dir_keeps_six_commands`、`open_plan_sends_env_to_both_default_session_dirs`、`ohos_open_command_plan_normalizes_remote_paths` | unit | 单目录（env 覆盖）→ 6 条；双目录（无 env）→ 8 条且每个目录有 `shell mkdir -p <dir>` + `file send <env> <dir>/.env`；Windows 风格 `Path` 规范化后无 `\` |
| launch-deploy / staged patch 目标使用 override | `ohos_staged_patch_target_uses_asset_override_dir`、`ohos_staged_patch_target_and_error_display` | unit + source | `ohos_staged_patch_target("libfoo-patch.so") == ohos_device_path(&ohos_asset_override_dir(), "libfoo-patch.so")`；生产源码含 `ohos_asset_override_dir()` 且不含 `/data/storage/el2/base/files/dx/{` 硬编码；默认值断言用 `resolve_ohos_asset_override_dir(None)`（env 隔离） |
| launch-deploy / 设备路径规范化 | `ohos_device_path_normalizes_windows_and_empty_components` | unit | `(r"\data\storage\el2\base\files\dx\", "lib.so")` → `/data/storage/el2/base/files/dx/lib.so`；`("/a/b/", "/c d.so")` → `/a/b/c d.so`；`("/a//b", "x")` → `/a/b/x`；`("/a/b/", "")` → `/a/b`；`("/", "")` → `/`；`("/a", r"\b\c.so")` → `/a/b/c.so` |
| launch-deploy / 暂存使用设备临时目录 | `ut_resolve_ohos_remote_staging_dir_env_and_default`、`ohos_stage_helpers_with_fake_hdc` | unit + async | 默认暂存目录 `/data/local/tmp/dx/`；staged 路径以 `ohos_device_path(ohos_remote_staging_dir(), "libfoo-patch.so")` 表示；mkdir 失败/send 失败错误仍含原 label |
| launch-deploy / 会话 `.env` 双目标覆盖探针结果 | `ohos_planned_env_dirs_cover_both_device_probe_outcomes`、`open_ohos_propagates_hdc_failure` | unit + source | 无 env 规划 `[fallback, temp]` 且设备探针 true/false 结果均在规划目录中；`open_ohos` 源码使用 `ohos_planned_env_dirs()`、`ohos_env_with_override_dirs`、`ohos_open_rollback_plan`、`execute_ohos_open_commands_with_cleanup(`，不含 `execute_ohos_open_commands(`、不含 `tokio::task::spawn` 且透传 `&args` |
| launch-deploy / 默认配置与环境变量解析 | `ohos_bftpd_poll_config_defaults_and_env_parsing` | unit | 默认 5s/200ms/1s；`DIOXUS_OHOS_BFTPD_TIMEOUT_MS` = `"1500"`/`" 250 "` → 对应毫秒；`""`/`"   "`/`"0"`/`"-5"`/`"abc"`/溢出 → 默认 5s |
| launch-deploy / 启动确认与退避 | `ensure_ohos_bftpd_retries_until_confirmed_with_custom_config`、`ohos_bftpd_helper_with_fake_hdc` | async + fake hdc | 短配置（如 total 500ms、initial 10ms、max 20ms）配合 `ps_start` → `Ok(())`；`ok`（已运行）→ 不执行 `aa process`；初始 `ps_fail` → `Failed to inspect OpenHarmony processes`；`aa_fail` → 含 `hdc shell aa process -p bftpd` |
| launch-deploy / 超时报错与零超时、轮询 ps 错误 | `ensure_ohos_bftpd_times_out_with_ps_output`、`ohos_bftpd_poll_config_total_timeout_zero_bails_with_last_output`、`ensure_ohos_bftpd_polling_ps_failure_times_out` | async + fake hdc | `ps_missing` + 短超时 → `Err` 含 `bftpd did not start in time` 与 `init`；`total_timeout = 0` 在初始检查/启动后立即返回同错误且不睡眠（耗时远小于默认超时）；`ps_poll_fail` 轮询中 ps 非零退出 → 继续到超时返回 `bftpd did not start in time`（不提前报 `Failed to inspect`） |
| launch-deploy / 清理计划与常量 | `ohos_port_forward_cleanup_plan_removes_rport_and_fport`、`runner_shutdown_uses_debugger_port_constant` | unit + source | 清理计划两条命令与既有断言一致（端口用 `OHOS_DEBUGGER_HOST_PORT`）；`cleanup_ohos_port_forwards` 源码含 `OHOS_DEBUGGER_HOST_PORT` 且不含 `10086` 字面量 |
| scaffold / 候选顺序与 env 回落 | `scaffold_uses_synced_ability_rev_and_layout_candidates` | unit | `ability_crates_candidates` 顺序 = env → 各祖先 `deps-tauri3/openharmony-ability/crates` → 各祖先 `openharmony-ability/crates`；env 指向无效目录时回落到祖先 `deps-tauri3` 候选；`OHOS_ABILITY_REV == "2a74f81d"` |
| scaffold / ability 源环境变量常量单一来源 | `ability_src_env_constant_is_used` | source | `ohos_scaffold.rs`/`request.rs`/`ohos_manifest.rs` 生产段不含字面量 `"DIOXUS_OHOS_ABILITY_SRC"`；`ohos.rs` 定义 `OHOS_ABILITY_SRC_ENV` 值等于该串并由 `build/mod.rs` re-export（切片生产段） |
| scaffold / README lldb-server 与图标语义 | `scaffold_readme_documents_device_abi_lldb_server_and_icon_semantics` | unit | README 含 `native/llvm/lib/clang/`、`hms/native/lldb/`、`/data/local/tmp/dx`、`fport`、`10086`、`placeholder`、`custom`；不含 `llvm/bin/lldb-server` 与 `only written when absent`；脚手架生成 README 含同段 |
| scaffold / 未使用参数与测试夹具收敛 | `ohos_permission_entries_requires_no_app_name`、`ohos_plugin_factories_in_test_module`、`decode_ohos_want_args_stays_test_only` | unit + source | `ohos_permission_entries(&config)` 调用可编译且结果与旧断言一致；`request.rs` 生产段不含 `OHOS_PLUGIN_FACTORIES`，测试模块含之且 `every_bridge_factory_is_registered` 通过；`ohos_deploy.rs` 生产段不含 `decode_ohos_want_args`/`hex_nibble` |
| scaffold / 注释归位与默认 description | `rewrite_ohos_workspace_spec_doc_matches_function`、`ohos_default_description_keeps_neutral_suffix` | source + unit | "Upstream plugin packages declare" 文档紧邻 `fn rewrite_ohos_workspace_spec`，`resolve_ohos_hap_path` 文档为 "Resolve the final HAP path"；默认 description `my-app` → `"my-app (Dioxus OHOS app)"`，不含 `"Please describe the basic information."` |
| scaffold / 占位 PNG 写入语义 | `placeholder_icon_preserves_custom_png`、`placeholder_icon_preserves_empty_custom_file`、`placeholder_icon_writes_when_missing` | unit | 自定义 PNG（含空文件）内容保留；缺失时写入 `PLACEHOLDER_PNG`；已有内容等于占位图时保持 `Ok` 且内容不变 |

### 测试基础设施

- 沿用 `tempfile::TempDir`、`target-lexicon`、`anyhow`、`tokio` 既有 dev 依赖；不新增 crate 依赖。
- `ohos_deploy.rs` 既有 fake hdc 脚本（Windows `.cmd` / Unix `/bin/sh`，模式通过 `-t <mode>` 传入）：复用 `ps_start`/`ps_missing`/`ps_fail`/`aa_fail`/`mkdir_fail`/`send_fail` 等模式，新增 `ps_poll_fail`（初始 `ps` 输出 `init`，启动后 `ps` 退出 1）；轮询测试传短 `OhosBftpdPollConfig`（总超时 ≤ 500ms）避免拖慢测试。
- `builder/tests.rs` 新增 logging fake hdc（记录调用参数到文件/脚本回显顺序），用于验证回滚调用顺序与错误合并；`fake_hdc(dir, fail)` 既有 helper 保留。
- `ohos.rs` 测试构造临时 SDK 目录树（`native/llvm/lib/clang/<ver>/bin/<abi>-linux-ohos/lldb-server`、`hms/native/lldb/<abi>-linux-ohos/lldb-server`、`llvm/bin/lldb-server(.exe)`）并用 `resolve_ohos_lldb_server_with`/`OhosTools::lldb_server` 验证；空 SDK 树验证错误含 clang 模式路径与 HMS 路径。
- lldb-server 子进程生命周期测试按 `cfg!(windows)` 选择 `cmd /C` 或 `sh -c` 长生命周期命令，`#[tokio::test]` + `tokio::time::timeout(Duration::from_secs(5), ...)`。
- 源码断言统一用 `include_str!` + `split("#[cfg(test)]").next()` 取生产段，断言关键调用/常量/禁止字符串；函数级断言（`open_debugger` OHOS 臂、`bundle_identifier` 函数体、`spawn_ohos_lldb_server`、`client_connected`）先按 `fn <name>`/`BundleFormat::Ohos => {` 切片再断言，避免跨函数/平台分支误报。
- env 隔离：测试不修改进程环境变量；需要默认值的断言调用纯解析函数（`resolve_*`），需要当前 env 的断言与 `ohos_asset_override_dir()`/`ohos_planned_env_dirs()` 动态比较。

## Task Signals
tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
