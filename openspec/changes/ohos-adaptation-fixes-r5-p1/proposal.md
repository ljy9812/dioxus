## Why

`ohos-adaptation-fixes-r5-master` 的 Phase 1 承接 `D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 中归属 `packages/cli/**` 与 `packages/cli-config/**` 的全部当前缺陷（第三节 CLI 构建/部署/热更新/模板条目、第四节 `cli-config` 条目、CLI 死代码/无消费者清单项），基线 `ohos-baseline-p11`（`9ab671110`）。不修复会导致：

- 调试器把宿主 `llvm/bin/lldb-server`（Windows 为 PE `lldb-server.exe`，Unix 为宿主 ELF）推到 OHOS 设备，无法运行；debugger setup 缺少 `mkdir -p /data/local/tmp/dx`；调试端口 `10086` 在 builder/runner 两处硬编码；`open_debugger` 启动的 hdc lldb-server 子进程 `kill_on_drop(false)` 且无引用，shutdown/重启后泄漏。
- `bundle_identifier()` 吞掉 `resolve_bundle_identifier` 的 `Err` 回退 `com.example.*`，非法 OHOS 标识符在非规划路径上静默降级；`--bundle ohos` 不推导 `Platform::Ohos`，绕过 identifier/lib_name 校验、设备 ABI 探测与 OHOS linker/triple 选择。
- 宿主 CLI 通过 `dioxus_cli_config::ohos_session_cache_dir()` 在宿主文件系统上探测并 `create_dir_all("/data/local/tmp/dx")`（Windows 落到当前盘符根），与设备端 `launch_ohos.rs:44` 的解析结果可能不一致；`OHOS_SESSION_CACHE_DIR_ENV` / `OHOS_ASSET_OVERRIDE_DIR_ENV` 无写入方契约；session cache 回落目录复用 asset override 目录导致 `.env` 与覆盖资源混放；`probe_writable_dir` 不清理陈旧探针且把"写入成功但删除失败"误判为不可写。
- 热补丁 sandbox 目标路径 `ohos_staged_patch_target` 硬编码 `/data/storage/el2/base/files/dx/`，忽略 `ohos_asset_override_dir()` 的 env 覆盖；Windows 上 `Path::join` 生成反斜杠设备路径。
- open 计划中途失败不回收已建 `rport`；bftpd 启动确认固定 `3 × 200ms` 易在慢设备误判；`ohos_permission_entries` 保留未使用参数 `_app_name`；`rewrite_ohos_workspace_spec` 文档注释错位；脚手架 README 描述过时的 `llvm/bin/lldb-server` 与图标写入语义；测试专用夹具未收敛或未注明用途；默认 description 与占位图标缺少记录。

## What Changes

仅修改 `packages/cli/**` 与 `packages/cli-config/**`（不触碰 `packages/desktop/**`、`packages/dioxus/**`、`packages/manganis/**`、`packages/asset-resolver/**`、`packages/native/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`、`notes/**`、`signing/**`）。

### 修改的文件

- `packages/cli-config/src/lib.rs`（+ 同文件 `#[cfg(test)] mod tests`）
  - 新增常量 `OHOS_SESSION_CACHE_FALLBACK_DIR = "/data/storage/el2/base/files/dx/session/"`；保留 `OHOS_SESSION_CACHE_DIR`、`OHOS_ASSET_OVERRIDE_DIR`、`OHOS_SESSION_CACHE_DIR_ENV`、`OHOS_ASSET_OVERRIDE_DIR_ENV` 值不变。
  - `resolve_ohos_session_cache_dir` 回落改为 `OHOS_SESSION_CACHE_FALLBACK_DIR`；新增纯函数 `resolve_ohos_planned_session_cache_dir` / `ohos_planned_session_cache_dir`（主规划 session 目录）、`resolve_ohos_planned_env_dirs` / `ohos_planned_env_dirs`（宿主 `.env` 发送目标：无 env 覆盖返回 `[fallback, temp]` 两目录，有覆盖返回单目录）与 `resolve_ohos_remote_staging_dir` / `ohos_remote_staging_dir`（宿主规划设备临时上传/暂存目录），均不触碰宿主文件系统。
  - `ohos_session_cache_dir()` 在 `cfg(target_env = "ohos")` 走 env → 设备探针 → 回落；非 OHOS 构建返回规划值（不再探测宿主 fs）。新增 `session_cache_dir_from` 纯 helper 以测试平台优先级且不污染 env。
  - `probe_writable_dir`：探针文件名 `<prefix><pid>_<counter>`；探测前 best-effort 清理陈旧探针（非当前 pid 或无法解析）；写入成功即判定可写（删除失败不误判），文档同步更新。
- `packages/cli/src/build/ohos.rs`（+ `ohos/tests.rs`）
  - 新增 `OHOS_ABILITY_SRC_ENV = "DIOXUS_OHOS_ABILITY_SRC"`、`LLDB_SERVER_FILE`、`LLDB_CLANG_RESOURCE_ROOT`、`LLDB_HMS_ROOT` 常量；`ohos_lldb_server_abi_dir`、`ohos_lldb_server_candidates_with`、`OhosTools::lldb_server_candidates`、`OhosTools::lldb_server`、`resolve_ohos_lldb_server_with`：按构建 triple 选设备 ABI（aarch64/arm/x86_64），候选 `native_root/llvm/lib/clang/<ver>/bin/<abi>-linux-ohos/lldb-server`（版本降序）与 `sdk_root/hms/native/lldb/<abi>-linux-ohos/lldb-server`；i686 与缺失显式报错（缺失错误在无具体 clang 版本时含 clang 模式路径与 HMS 候选）；绝不使用 `llvm_bin()/lldb-server`。
- `packages/cli/src/build/request.rs`
  - 新增 `effective_platform(platform, bundle)`：`--bundle ohos`（且未显式指定 platform）推导 `Platform::Ohos`，在 `BuildRequest::new` 起始统一绑定，替换早期 `args.platform` 读取；`cli/target.rs` 不修改。
  - `bundle_identifier(&self) -> Result<String>` 不再吞错回退；传播 `resolve_bundle_identifier` 的 `Err`；所有调用点（见 Impact）改 `?` 或显式降级。
  - `ohos_permission_entries(config)` 删除未使用参数 `_app_name` 并更新调用点；`OHOS_PLUGIN_FACTORIES` 收进 `#[cfg(test)] mod tests` 并注释；`rewrite_ohos_workspace_spec` 文档注释归位（`resolve_ohos_hap_path` 保留自身注释）；`ohos_default_description` 保留 `"{executable_name} (Dioxus OHOS app)"` 并更新文档说明；`ohos_ability_setup` 等使用 `OHOS_ABILITY_SRC_ENV` 常量替代字面量。
- `packages/cli/src/build/ohos_deploy.rs`（+ 同文件测试模块）
  - 常量 `OHOS_DEBUGGER_HOST_PORT: u16 = 10086`、`OHOS_DEBUGGER_DEVICE_DIR = "/data/local/tmp/dx"`、`OHOS_DEBUGGER_DEVICE_LLDB_SERVER = "/data/local/tmp/dx/lldb-server"`、`OHOS_BFTPD_START_TIMEOUT`、`OHOS_BFTPD_POLL_INTERVAL`、`OHOS_BFTPD_POLL_MAX_INTERVAL`、`OHOS_BFTPD_TIMEOUT_ENV = "DIOXUS_OHOS_BFTPD_TIMEOUT_MS"`；`PROBE_FILE_PREFIX` 在 cli-config 侧。
  - `ohos_device_path(dir, name)` 规范化设备路径（`\`→`/`、去重复斜杠、处理 name 中反斜杠）；`ohos_staged_patch_target(name)` 改为 `ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), name)`。
  - `ohos_open_command_plan(..., remote_env_dirs: &[PathBuf], ...)` 对每个目标目录生成规范化 `shell mkdir -p` 与 `file send` `.env` 命令（无 env 覆盖时 fallback + temp 两目录，有覆盖时单目录）；`ohos_open_rollback_plan(device, port)` 生成 `rport rm` 回滚命令。
  - `ohos_debugger_attach_plan`/`ohos_debugger_attach_plan_or_err`：setup 首条 `shell mkdir -p /data/local/tmp/dx`；使用设备 ABI `lldb-server`（由调用方解析传入，缺失/不支持已在解析期报错，简化签名去掉 Option/expected/host_port 参数）；端口取 `OHOS_DEBUGGER_HOST_PORT`。
  - `ohos_env_with_override_dirs(envs, asset_dir)`：CLI 将解析后的 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR` 注入 `.env`（用户已提供同名键时不覆盖）；不注入 `DIOXUS_OHOS_SESSION_CACHE_DIR`（外部 runtime override）。
  - `OhosBftpdPollConfig`（`total_timeout`/`initial_interval`/`max_interval` + `from_env`）与 `ensure_ohos_bftpd_with`：指数退避、总超时；轮询中 `ps` 非零/错误标记视为未就绪继续至超时（保持旧语义），命令启动失败立即返回；`ensure_ohos_bftpd` 走默认/env 配置；移除不再使用的 `ohos_bftpd_start_confirmed`。
  - `stage_ohos_file_to_session_cache` 使用 `dioxus_cli_config::ohos_remote_staging_dir()`。
- `packages/cli/src/build/builder.rs`（+ `builder/tests.rs`）
  - 删除旧 `execute_ohos_open_commands` 包装，`execute_ohos_open_commands_with_cleanup(hdc, commands, rollback_commands)` 支持回滚：中途失败 best-effort 执行回滚并把清理错误合并进原错误；`open_ohos` 传入 `ohos_open_rollback_plan`，`.env` 发送目标用 `ohos_planned_env_dirs()`，`.env` 内容经 `ohos_env_with_override_dirs` 注入 asset override；既有测试改调 `_with_cleanup(..., &[])`。
  - `copy_file_to_ohos_tmp` 使用 `ohos_staged_patch_target`/`ohos_device_path`（复用 `ohos_asset_override_dir()`，消除硬编码与 Windows 反斜杠）。
  - `open_debugger` OHOS 分支：使用 `tools.lldb_server(&self.build.triple)?`、`OHOS_DEBUGGER_HOST_PORT`、`bundle_identifier()?`；先回收旧 lldb-server handle；子进程 `.kill_on_drop(true)`；spawn 经 `spawn_ohos_lldb_server` 由 `OhosLldbServerHandle`（oneshot stop + JoinHandle，Drop 发停止信号）管理；`AppBuilder` 新增 `ohos_lldb_server` 字段；`soft_kill`/`open_ohos`/重启时 `stop_ohos_lldb_server().await` 回收；保留 `monitor_ohos_lldb_server` 签名（在 `spawn_ohos_lldb_server` 内调用）。
  - 其余 `bundle_identifier()` 调用点改 `?`。
- `packages/cli/src/build/apple.rs`、`packages/cli/src/build/android.rs`、`packages/cli/src/bundler/{mod.rs,macos.rs,windows.rs}`、`packages/cli/src/cli/hotpatch.rs`
  - `bundle_identifier()` 返回 `Result<String>` 后的签名传播与 `?`。
- `packages/cli/src/serve/runner.rs`
  - `shutdown` 的 `cleanup_ohos_port_forwards` 使用 `OHOS_DEBUGGER_HOST_PORT`；`client_connected` 的 iOS `simctl get_app_container` 查询在 `bundle_identifier()` 失败时 `match Err` 记录 warn 并 `return` 跳过查询（该函数返回 `()`）。
- `packages/cli/src/cli/ohos_scaffold.rs`（+ 测试）
  - 使用 `OHOS_ABILITY_SRC_ENV` 常量；候选子目录名收敛为命名常量（`OHOS_ABILITY_DEPS_TAURI_DIR`、`OHOS_ABILITY_CRATES_DIR`、`OHOS_ABILITY_CRATES_SUBDIR`、`OHOS_ABILITY_MEMBER`、`OHOS_ABILITY_DERIVE_MEMBER`）并注释优先级（env → 祖先 `deps-tauri3/openharmony-ability/crates` → 祖先 `openharmony-ability/crates`）；修正 `OHOS_README_SECTION` 中过时的 `llvm/bin/lldb-server`、端口/流程描述与"图标仅在缺失时写入"的失实文案；补测试断言 README 不含过时字符串。
- `packages/cli/src/build/ohos_manifest.rs`、`packages/cli/src/build/ohos_project.rs`
  - `ohos_permission_entries` 签名更新（去掉 `_app_name`）并修正文档；`DIOXUS_OHOS_ABILITY_SRC` 字面量替换为常量；`write_ohos_placeholder_png` 注释与行为核对（现有注释已准确，测试补齐边界）；`ohos_default_description` 记录保留决策。
- `packages/cli/src/build/patch.rs`（测试）
  - `ohos_staged_patch_target_and_error_display` 改为断言与 `ohos_device_path(&ohos_asset_override_dir(), ...)` 一致（env 隔离）并覆盖纯路径规范化边界。

### Capabilities

- `ohos-cli-session-dirs`（新增）：cli-config 目录常量、env 语义与优先级、宿主规划无 fs 探测、宿主 `.env` 目标覆盖探针结果、probe 语义。
- `ohos-cli-request-planning`（新增）：`--bundle ohos` 平台推导、`bundle_identifier()` Result 契约。
- `ohos-cli-debugger`（新增）：lldb-server 设备 ABI 解析、debugger setup 计划、调试端口常量、lldb-server 子进程生命周期。
- `ohos-cli-launch-deploy`（新增）：open 计划 rport 回滚、bftpd 轮询配置、`.env` asset override 注入与多目标发送、sandbox 目标路径复用 override、设备路径规范化、暂存目录规划。
- `ohos-cli-scaffold`（新增）：ability 源候选与常量、README 与注释一致性、代码卫生与占位项记录。

### p1 ↔ p2 交接接口（`packages/cli-config` 最终契约）

p1 拥有 `packages/cli-config/**`，保持既有公开签名（`session_cache_dir()`、`ohos_session_cache_dir()`、`ohos_asset_override_dir()`、`devserver_raw_addr()`）不变并向后兼容扩展；p2 只读消费。最终常量：

| 项 | 值 |
|----|----|
| `OHOS_SESSION_CACHE_DIR`（设备临时目录 / 探针目标 / 暂存默认） | `/data/local/tmp/dx/` |
| `OHOS_SESSION_CACHE_FALLBACK_DIR`（设备沙箱 session 回落，新） | `/data/storage/el2/base/files/dx/session/` |
| `OHOS_ASSET_OVERRIDE_DIR`（设备沙箱资源覆盖） | `/data/storage/el2/base/files/dx/` |
| `OHOS_SESSION_CACHE_DIR_ENV` | `DIOXUS_OHOS_SESSION_CACHE_DIR` |
| `OHOS_ASSET_OVERRIDE_DIR_ENV` | `DIOXUS_OHOS_ASSET_OVERRIDE_DIR` |

- 设备侧 `session_cache_dir()`（`target_env = "ohos"`）：非空 `DIOXUS_OHOS_SESSION_CACHE_DIR` → 探针 `/data/local/tmp/dx/` 可写则用之 → 否则 `OHOS_SESSION_CACHE_FALLBACK_DIR`；`SESSION_CACHE_DIR` 在 OHOS/Android 被忽略。
- 宿主 `open_ohos` 的 `.env` 目标由 `ohos_planned_env_dirs()` 给出：无 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时为 `[OHOS_SESSION_CACHE_FALLBACK_DIR, OHOS_SESSION_CACHE_DIR]`，同一份 `.env` 发送到两个目录，因此设备端 `launch_ohos.rs:44` 的 `session_cache_dir().join(".env")` 无论探针 true（临时目录）还是 false（回落目录）都能读到；设置 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时仅发送到覆盖目录，且宿主 shell 与设备进程环境须一致设置。
- CLI 在 `open_ohos` 写 `.env` 时只注入 `DIOXUS_OHOS_ASSET_OVERRIDE_DIR=<解析后的 asset override 目录>`（用户已提供不覆盖），设备端 `load_debug_env_file` 加载后 asset-resolver 读到同一目录；`DIOXUS_OHOS_SESSION_CACHE_DIR` 为外部 runtime override，CLI 不注入 `.env`。

### p1 → p3 只读交接

p3 文档引用 p1 结论：lldb-server 设备 ABI 候选路径、session cache 回落目录 `/data/storage/el2/base/files/dx/session/`、`probe_writable_dir` 语义、占位 PNG 图标写入语义（仅缺失或仍等于内置占位图时写入，自定义保留）。p1 不修改 notes/README。未验证真机项（HMS SDK 布局、设备探针实际结果、沙箱写入权限、bftpd 实际耗时、lldb attach、ftpget 沙箱创建）见 design.md Risks，交由 p3 记录。

### Impact

- 受影响 crate：`dioxus-cli-config`、`dioxus-cli`（bin `dx`）；无新依赖。
- `bundle_identifier()` 返回类型改动影响全部调用点：`build/builder.rs`（`soft_kill`、`hotpatch` ×2、`copy_file_to_ohos_tmp`、`open_ios_sim`、`open_ios_device`、`open_android`、`open_ohos`、`open_debugger` Android/OHOS 臂）、`build/request.rs::build_ohos_app_dir`、`build/android.rs::build_android_app_dir`、`build/apple.rs::info_plist_contents`/`codesign_apple`/`compile_widget_extensions`、`bundler/mod.rs`（wrapper 签名）、`bundler/macos.rs::create_macos_info_plist`、`bundler/windows.rs::bundle_windows_msi`/`bundle_windows_nsis`、`cli/hotpatch.rs::HotpatchTip::run`、`serve/runner.rs::client_connected`（显式降级）。
- 无源码之外的文件变更；不提交签名材料，不触碰 `D:\xuqiu\dioxus-ohos\signing\`。

### 门控

- `powershell -NoProfile -ExecutionPolicy Bypass -File D:\xuqiu\dioxus-ohos\scripts\host-check.ps1`
- `cargo test -p dioxus-cli-config`、`cargo test -p dioxus-cli --bin dx`
- `cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`
- llvm-cov 增量覆盖率（基线 `9ab671110`，排除测试模块/文件与平台专属分支并列明，目标 ≥80%）
- 对抗性审查（rb-auditor 逐条尝试反驳注释/测试/行为声明）
- 还原 `packages/cli-harnesses/*/Cargo.toml` 空行噪声
