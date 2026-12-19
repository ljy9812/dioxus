# Design

## Context

本 phase 对应 roadmap `ohos-adaptation-fixes-master` 的 Phase 2（`openspec/changes/ohos-adaptation-fixes-master/roadmap.md` Phase Details），修复检视报告 `review-report/ohos-adaptation-gap-audit.md` §4（CLI 构建/部署）、§5（模板与脚手架）、§6（脚本与补丁）全部条目及 12 条 Success Criteria。动机见 `proposal.md`。

当前代码状态与约束（均以源码为准）：

- 工具链：`packages/cli/src/build/ohos.rs` 的 `resolve_ohos_native_root_with`（:25-37）对 `OHOS_SDK_NATIVE` 原样透传、`OHOS_NDK_HOME` 无效时不继续回退；`sysroot_target`（:235-243）未知架构回退 `aarch64-linux-ohos`；`autodetect_ohos_native_root`（:268-321）仅有 macOS/Windows/`~/.meat` 候选。`packages/cli/src/build/request.rs` 的 `ohos_lib_dir`（:230-240）未知架构 panic，被 `frameworks_folder`（:3777-3781）、`exe_dir`（:3651 附近）调用；`verify_tooling_ohos`（:1627-1646）只检查 linker/hdc 存在并用 `_ =` 忽略 hvigorw/ohpm，错误文案缺 `OHOS_SDK_HOME`；`workspace.rs:162-165` 同样缺 `OHOS_SDK_HOME`。
- 构建环境：`request.rs` 的 `ohos_env_vars`（:2681-2790）中 `cc_env` 读取后被丢弃的 CC/CXX/AR/RANLIB 值（:2728-2733），`CFLAGS`/`CXXFLAGS` 用 `unwrap_or_else(|| default_target_flags)` 覆盖默认 `--target --sysroot`（:2764-2778）；`cargo_build_arguments`（:2001-2022）`OperatingSystem::Linux` 分支对 OHOS 也注入 `$ORIGIN` rpath；`assemble`（:2388-2470）用 `oh_modules/.dioxus-entry-package.json5` 文本与 `entry/oh-package.json5` 比对判定 install，清理只删当前 ABI 的 `exe_dir()`（:2502-2504）；`status_running_gradle()` 文案为 Gradle；`prepare_build_dir`（:2488-2537）由进程级 `OnceLock` 保护，同一进程仅初始化一次。
- 模板渲染：`build_ohos_app_dir`（:3050-3301）使用 `handlebars::Handlebars::new()`（:3125，handlebars 6.3.2 默认 HTML 转义）；`skip_arkts_api11_check`（:4225-4248）读/解析失败 `Ok(())` 且字符串盲插 `metadata`；`write_ohos_placeholder_png`（:3371-3382）每次构建覆盖图标；`merge_ohos_signing_configs`（:3311-3328）只合并 `signingConfigs` 数组，模板 `build-profile.json5.hbs` 固定 `signingConfigs: []` + `signingConfig: "default"` + 硬编码 `5.0.0(12)`/`HarmonyOS`。
- 配置：`packages/cli/src/config/manifest.rs` 的 `OhosConfig`（:1568-1582）只有 `permissions`/`url_schemes`；`dioxus_config.rs` 的 `resolved_identifier`（:95-106）`BundlePlatform::Ohos => None`；`build/ohos_manifest.rs` 的 `ohos_url_schemes`（:45-65）只链 `deep_links.schemes`，忽略 `hosts`/`paths`。`packages/cli-config/src/lib.rs:314-328` 注释错位、路径硬编码为 `/data/local/tmp/dx/` 与 `/data/storage/el2/base/files/dx/`；`devserver_raw_addr`（:105-119）注释写 `hdc port-forward` 实际为 `hdc rport`。
- 部署与打包：`builder.rs` 的 `soft_kill`（:737-781）在 `child=None` 时直接返回（OHOS 只设置 `spawn_handle`）；`ensure_ohos_bftpd`（:1119-1159）不校验 `ps -ef` 退出码/输出；`open_ohos`（:1784-1925）`_ = std::fs::write` 吞 `.env` 错误、`hdc rport` 只记录 spawn 错误不查退出码、不支持 `-t`；`hotreload_bundled_assets`（:981-986）`_ = copy_file_to_ohos_tmp`；`open_debugger` OHOS 分支（:2189-2192）仅 `tracing::warn` 返回 `Ok(())`；Android 分支（:2110-2188）是 CodeLLDB attach URL 的既有格式参考。`cli/bundle.rs:35-44` `BUNDLE_UNSUPPORTED_OHOS` 拒绝 OHOS；`validate_package_types_for_bundle`（:235-260）对 OHOS 任意 `Some`（含空）都报错。
- 脚手架：`cli/create.rs` `post_create`（:207）无条件调用 `adapt_ohos_scaffold_with_options`；`Create`/`Init` 无 OHOS 开关；`crate-type` 只在不存在时写入（:436-439）；`write_ohos_lib_rs`（:514-561）与 `write_ohos_build_rs`（:563-578）直接覆盖；`ensure_child_table`（:608-615）`expect` 会 panic；`OHOS_ABILITY_REPO`（:9）无 rev、`OHOS_NAPI_VERSION = "1.2"`（:12，`Cargo.lock` 实际锁定 `napi-ohos 1.2.0`）。
- 构建状态：`BuildStage` 枚举定义在 `packages/dx-wire-format/src/lib.rs:111`（含 `RunningGradle`），`packages/cli/src/build/context.rs:131-135` 发事件，`packages/cli/src/cli/run.rs:112-114` 与 `packages/cli/src/serve/output.rs:585` 做展示 match。
- 配置/脚本：`config/target.rs` 的 `TargetArgs.device` 已存在但 OHOS triple 推导（`request.rs:751-777`）未使用；`build/ohos.rs:168-213` 的 `autodetect_device_triple`/`first_device_serial` 探测首个设备。脚本问题见报告 §6：`release-smoke.ps1:328-329` 过滤 `DioxusRunner` 后再检其他 tag 的 crash 标记；`perf-baseline.ps1:246-247` 恒 `exit 0`；`build-multiarch.ps1:95,170` 不加载 `scripts/env.ps1`/不设 `DIOXUS_OHOS_ABILITY_SRC`；`scan-release-hooks.ps1:103,185,198` 死变量与硬编码 `--features mobile`；`measure-size.ps1:210` 写死基线文本；`check-tls-matrix.ps1:36-63` 纯 `.Contains` 子串匹配；`patches/v0.7.11/0006-*`/`0022-*` 含约 8MB openssl 预编译二进制。模板树 `packages/cli/assets/ohos/gen/entry/src` 仅含 `main`（`cpp`、`ets`、`module.json5.hbs`、`resources`），不存在 `test` 或 `ohosTest` 目录；`entry/build-profile.json5` 含 `ohosTest` target。
- 依赖事实：`packages/cli/Cargo.toml:165` 已有 `serde_json5 = "0.2.1"`，无需新增 crate；handlebars 6.3.2 提供 `handlebars::no_escape`；`deps-tauri3/openharmony-ability` 无 `.git`，pin 记录在 `patches/upstream/tao-wry-ability.md` 为 `d723ff89`（Rust crates beta.9…beta.12，ArkTS 包 beta.11，webview beta.12）；`scripts/env.ps1` 不在仓库内（本地脚本，`release-smoke.ps1:421-424` 已按“存在则 dot-source + `deps-tauri3/openharmony-ability` 存在则注入”的模式处理）。

跨 phase 约束继承 roadmap.md「跨 phase 架构约束」：OHOS 判定用 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`；所有新行为需 host UT；脚本沿用 `-SelfTest` 且不引入新外部工具；真机验证项记录到 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`。本 phase 不与 Phase 1 共享文件；不修改 `serve/runner.rs` 的 hotpatch 门控（Phase 3）。新增内部辅助函数仅在跨模块复用时标 `pub(crate)`，模块内私有；`cli-config` 新增常量标 `pub` 并带文档注释。

## Goals / Non-Goals

**Goals:**
- 修复报告 §4/§5/§6 全部条目，满足 roadmap Phase 2 的 12 条 Success Criteria。
- 为每个新行为提供可在 host 运行的单元测试；脚本修复由各脚本 `-SelfTest` 覆盖；真机依赖项（签名、bftpd 沙箱路径、lldb-server 可用性等）显式标注并纳入 manual-tests。
- 将新增逻辑放入语义清晰的模块，控制大文件继续膨胀。

**Non-Goals:**
- 不改 `packages/desktop`/`packages/dioxus`/`asset-resolver`/`deps-tauri3`（Phase 1/3 范围）；不改 `serve/runner.rs` hotpatch 拒绝逻辑（Phase 3）。`packages/dx-wire-format` 仅新增 `BuildStage::RunningOhpm` 变体及文档注释，不改其它类型/序列化语义。
- 不删除或重新生成 `patches/` 内任何补丁（含 8MB openssl 二进制）。
- 不实现 `§9` 无法判定项的代码行为；不强制真机密钥签名自动化（签名配置继续复用 DevEco 已生成内容）。
- 不引入新的 crate 或外部工具依赖（复用 `serde_json5`、`handlebars`、PowerShell 内置能力）。

## Decisions

### D1 OHOS SDK 根解析与自动探测（`build/ohos.rs`）
- `resolve_ohos_native_root_with` 改为逐变量校验链：新增内部 `from_env(name) = env(name).and_then(|p| resolve_ohos_native_root(&p))`，顺序 `OHOS_SDK_NATIVE → OHOS_NDK_HOME → OHOS_SDK_HOME → DEVECO_SDK_HOME → autodetect`。`resolve_ohos_native_root(path)` 接受三种形态：直接 native（`path/llvm/bin` 存在）、`path/native/llvm/bin`、`path/default/openharmony/native/llvm/bin`，从而同时校验 `OHOS_SDK_NATIVE` 并统一 `OHOS_NDK_HOME` 语义（报告 §4 第 5 行语义不统一在解析侧收敛，无需改导出值 `OHOS_NDK_HOME=sdk_root`）。
- 备选：对无效变量直接报错。放弃原因：用户环境常残留失效变量，逐项回退更符合 Success Criteria 3。
- `autodetect_ohos_native_root` 拆出纯候选构造 `ohos_autodetect_candidate_roots(home: Option<&Path>, local_appdata: Option<&Path>, list_versions: impl Fn(&Path) -> Vec<String>, list_entries: impl Fn(&Path) -> Vec<String>) -> Vec<PathBuf>` 与选择函数 `first_existing_native_root(candidates: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Option<PathBuf>`。候选顺序：macOS DevEco（固定 + `/Applications/DevEco*.app`）、Windows `%LOCALAPPDATA%/OpenHarmony/Sdk/<ver>/native`、Linux `$HOME/OpenHarmony/Sdk/<ver>/native`、`/opt/OpenHarmony/Sdk/<ver>/native`、`/opt/Huawei/Sdk/<ver>/native`、`$HOME/.meat/sdk/<entry>/default/openharmony/native`（保留 `.meat`；以常量 `MEAT_SDK_DIR` 命名并注释为兼容已有工具链）。`list_versions` 对 SDK 根列目录名并按降序返回（最新版本优先），`list_entries` 对 `.meat/sdk` 列目录名。测试注入 `list_versions`/`list_entries` 闭包，使 Linux 候选在 Windows host 可断言。
- `sysroot_target` 返回 `Result<&'static str>`；`ohos_lib_dir` 返回 `Result<&'static str>`（未知架构 `anyhow::bail!("Unsupported OpenHarmony architecture: {triple}")`）。映射表保持：`Arm→arm-linux-ohos/armeabi-v7a`、`Aarch64→aarch64-linux-ohos/arm64-v8a`、`X86_64→x86_64-linux-ohos/x86_64`、`X86_32→i686-linux-ohos/x86`。`ohos_linker`、`ohos_env_vars`、`exe_dir`、`frameworks_folder`（改为 `Result<PathBuf>`，更新 `apple.rs:868/912`、`link.rs:238`、`request.rs:1487` 调用点加 `?`）全部传播错误。现有测试 `resolve_ohos_native_root_prefers_env_over_autodetect`（ohos.rs:514-527）改用 `tempfile::TempDir` 创建真实含 `llvm/bin` 的目录并断言归一化后的路径。

### D2 `--device` 与 hdc 目标参数（`build/ohos.rs` + `request.rs` + `builder.rs`）
- 新增纯解析 `parse_ohos_abilist_triple(abilist: &str) -> Option<Triple>`：按空白/逗号分词，取首个命中 `arm64-v8a → aarch64-unknown-linux-ohos`、`armeabi-v7a → armv7-unknown-linux-ohos`、`x86_64 → x86_64-unknown-linux-ohos`、`x86 → i686-unknown-linux-ohos` 的项。
- 新增 `ohos_abilist_query_args(device: Option<&str>) -> Vec<String>`：返回 hdc 参数（不含可执行文件名）`ohos_hdc_target_args(device) + ["shell","param","get","const.product.cpu.abilist"]`。
- 新增 `OhosTools::autodetect_device_triple_for_with(&self, device: Option<&str>, run: impl FnOnce(&[String]) -> Option<String>) -> Option<Triple>`：`run` 接收 `ohos_abilist_query_args(device)` 并返回 stdout；成功则 `parse_ohos_abilist_triple`。生产包装 `autodetect_device_triple_for(&self, device: Option<&str>)` 通过 `hdc` 执行该参数；`device=None` 时先 `first_device_serial()` 再探测。
- 新增 `pub(crate) fn ohos_hdc_target_args(device: Option<&str>) -> Vec<String>`：`Some(s)`（去空白后非空）→ `["-t", s]`，否则 `[]`。
- 新增纯选择 `choose_ohos_triple(explicit: Option<Triple>, probed: Option<Triple>, host: impl FnOnce() -> Triple) -> Triple`：`explicit.or(probed).unwrap_or_else(host)`。`BuildRequest::new` 的 `Platform::Ohos` 分支调用 `choose_ohos_triple(triple, tools.autodetect_device_triple_for(device.as_deref()), || host_ohos_triple(host_arch))`（host 映射保持现有逻辑），从而 UT 通过 `autodetect_device_triple_for_with` 与 `choose_ohos_triple` 覆盖“指定 device 传参 → 查询命令带 `-t SERIAL` → abilist 解析 → 失败回退 host”。语义：`--device` 是 hdc 序列号匹配 `hdc list targets`，不做模糊匹配（Android 的 fuzzy transport id 逻辑不复用）。
- 新增 `ohos_open_command_plan(device: Option<&str>, app_id: &str, port: u16, hap_path: &Path, env_file: &Path, remote_cache: &Path) -> Vec<Vec<String>>` 纯函数，返回 hdc 参数序列（不含 `hdc` 可执行名），每条命令前加 `ohos_hdc_target_args(device)`：`["rport","tcp:<port>","tcp:<port>"]`、`["shell","mkdir","-p","<remote_cache>"]`、`["file","send","<env_file>","<remote_cache>/.env"]`、`["shell","aa","force-stop",app_id]`、`["install","-r","<hap_path>"]`、`["shell","aa","start","-a","EntryAbility","-b",app_id]`。`open_ohos` 由该计划驱动，UT 验证全部命令带 `-t`。

### D3 工具链校验与错误文案（`request.rs` + `workspace.rs` + `context.rs` + `dx-wire-format`）
- 提取纯函数 `fn verify_ohos_tool_paths(linker, hdc, hvigorw, ohpm: &Path, is_executable: impl Fn(&Path) -> bool) -> Result<()>`：按顺序检查 linker→hdc→hvigorw→ohpm；`is_executable` 在 Unix 上要求 `metadata.permissions().mode() & 0o111 != 0`，Windows 上要求 `is_file()`。错误信息格式 `OpenHarmony tool {name} is missing or not executable at {path}; ensure OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME or DEVECO_SDK_HOME points to a valid SDK`。`verify_tooling_ohos` 解析 `tools.hdc()/hvigorw()/ohpm()`；解析失败时回退到 `expected_hdc_path`/`expected_deveco_tool_path` 计算出的期望路径并传入该纯函数，确保真实缺失时错误仍包含缺失工具路径与四个变量名。
- `workspace.rs` `ohos_tools()` 报错字符串补 `OHOS_SDK_HOME`（与其余三个变量并列）。
- 状态文案：在 `packages/dx-wire-format/src/lib.rs` 的 `BuildStage` 枚举新增 `RunningOhpm`（带 doc comment “OpenHarmony `ohpm install` step”）；`build/context.rs` 新增 `status_running_ohpm(&self)`（`profile_phase("ohpm")` + `BuildStage::RunningOhpm`），`assemble` OHOS 分支改调它；`cli/run.rs` match 增加 `BuildStage::RunningOhpm => tracing::info!("[{bundle_format}] Running ohpm install")`；`serve/output.rs` match 增加 `BuildStage::RunningOhpm => lines.push("Running ohpm install".yellow())`。`BuildStage` 是 `pub enum`，新增变体不改变既有变体序列化/名称；`dx-wire-format` 无新增依赖（无环）。两个展示 match 提取纯函数 `build_stage_log_line(stage) -> Option<String>`（run.rs）与 `build_stage_tui_line(stage) -> Option<String>`（output.rs）或等价可测试辅助，并以 UT 断言 `RunningOhpm` 文本包含 `ohpm` 且不含 `Gradle`/`gradle`。

### D4 CFLAGS/CXXFLAGS 合并与 `cc_env`（`request.rs`）
- 新增纯函数 `default_target_flags_for(is_windows: bool, triple: &Triple, sysroot: &Path) -> Result<String>`：Windows 返回 `format!("--target={} --sysroot=\"{}\"", sysroot_target(triple)?, sysroot.display())`，非 Windows 返回空串（Unix 由 SDK 的 `<triple>-clang` wrapper 烘焙 target/sysroot）。
- 新增纯函数 `merge_compiler_flags(default_flags: &str, user_value: Option<&str>) -> Option<String>`：`user = user_value.map(str::trim).filter(|s| !s.is_empty())`；`default = default_flags.trim()`；`(default, user)`：非空+非空 → `Some(format!("{default} {user}"))`（默认在前，用户值在后以便 clang `last wins` 覆盖冲突项）；默认空+用户非空 → 用户原值；默认非空+用户空/缺 → 默认；都空 → `None`（不写该 env）。
- `cc_env` 拆为 `cc_env_key(var_base, triple) -> String`（按 `{VAR}_{triple}` → `{VAR}_{triple_u}` → `TARGET_{VAR}` → `{VAR}` → 默认 `{VAR}_{triple}` 选择最终写入键，不再读取值）与 `cc_env_value(var_base, triple) -> (String, Option<String>)`（供 CFLAGS/CXXFLAGS 读取用户值）。CC/CXX/AR/RANLIB 仍强制为 SDK 工具（交叉工具链必须覆盖用户值），移除 `_cc_value` 等丢弃变量。

### D5 rpath 隔离与空分支（`request.rs`）
- 新增 `fn is_ohos_target(&self) -> bool { matches!(self.bundle, BundleFormat::Ohos) || self.triple.to_string().ends_with("-ohos") }` 与纯函数 `fn linux_rpath_link_args(is_ohos: bool) -> Vec<String>`：非 OHOS 返回 `["-Clink-arg=-Wl,-rpath,$ORIGIN/../lib", "-Clink-arg=-Wl,-rpath,$ORIGIN"]`，OHOS 返回空。`cargo_build_arguments` 的 `OperatingSystem::Linux` 分支使用它。
- 空分支清理：`write_metadata` 与 `optimize` 的 `BundleFormat::Ohos => {}` 合并到共同的无操作 arm（`BundleFormat::Windows | BundleFormat::Linux | BundleFormat::Ohos | ... => {}` 或等价注释），保持行为不变；`start_simulators` 将 `_ => {}` 改为显式列举已有变体（`Web | Ohos | Server => {}` 等），避免未知变体静默落入。`write_metadata` 现有注释保留语义注释。

### D6 ohpm install 判定与旧产物清理（`request.rs` + 新 `build/ohos_project.rs`）
- 将 OHOS 生成/安装辅助移入新模块 `packages/cli/src/build/ohos_project.rs`（在 `build/mod.rs` 声明），`request.rs` 委托调用，避免 `request.rs` 继续膨胀。模块内容：
  - `ohos_dependency_fingerprint(manifests: &[(PathBuf, String)]) -> String`：按相对路径字典序排序，逐项拼接 `relative_path + "\n" + contents + "\n"`，使用本地 FNV-1a 64 计算 16 位小写 hex（不新增 crate，稳定可复现）。
  - 采集清单：`oh-package.json5`、`entry/oh-package.json5` 与 `vendor/**/oh-package.json5`（递归收集排序；root 与 `entry/oh-package.json5` 读取失败返回带路径的 `Err`；vendor 目录不存在时跳过）。
  - 指纹文件 `oh_modules/.dioxus-deps-fingerprint`（替换 `.dioxus-entry-package.json5`）。`ohos_install_needed(oh_modules_exists: bool, installed_fingerprint: Option<&str>, current: &str) -> bool`：`!oh_modules_exists || installed != Some(current)`。
  - `clean_ohos_ohpm_state(root) -> Result<()>`：删除 `oh_modules`、`entry/oh_modules`、`oh-package-lock.json5`、`entry/oh-package-lock.json5`（存在才删，错误传播）。
  - 写入指纹使用 `?` 传播（不再 `let _ =`）。
  - 旧产物清理拆为两个时机：
    1. `ohos_reset_ohos_build_outputs(root) -> Result<()>`：删除 `entry/libs` 整个目录与 `entry/build/default/outputs` 目录（存在才删并传播错误），供 `prepare_build_dir` 首次初始化调用（替代现有 `_ = remove_dir_all(self.exe_dir())` 后仍 `create_dir_all(self.exe_dir())`）。同一进程后续构建不再执行该初始化（OnceLock 语义保留）。
    2. `ohos_clean_stale_artifacts(root, current_abi: &str) -> Result<()>`：在 `assemble` OHOS 分支每次组装（`hvigorw assembleApp`）之前调用——遍历 `entry/libs` 直属项：目录名 != `current_abi` 的 `remove_dir_all`，非目录项 `remove_file`，保留 `entry/libs/<current_abi>`（其中含已编译 cdylib）；再删除 `entry/build/default/outputs`。这同时覆盖首次构建与 `dx serve` 同进程重复构建，避免旧 HAP 命中 `ohos_hap_path`（§9 第 8 项）与跨 ABI 残留，且不删除当前 ABI 的 cdylib。
  - 现有 `ohos_entry_dir`/`ohos_hap_path` 保持位置（被 `cli/bundle.rs` 复用），`ohos_hap_path` 逻辑不变。
- `assemble` OHOS 分支：`ctx.status_running_ohpm(); let root = self.root_dir(); let abi = ohos_lib_dir(&self.triple)?; ohos_clean_stale_artifacts(&root, abi)?; let fingerprint = Self::ohos_dependency_fingerprint_for(&root)?; let needs = ohos_install_needed(root.join("oh_modules").exists(), read fingerprint ok, &fingerprint); if needs { clean_ohos_ohpm_state(&root)?; run ohpm install; write fingerprint?; }`。`ohpm install` 非零退出保留现有 bail 输出。

### D7 Handlebars no_escape（`request.rs` / `ohos_project.rs`）
- 新增辅助 `fn new_ohos_handlebars() -> handlebars::Handlebars<'static>`：`let mut hbs = Handlebars::new(); hbs.register_escape_fn(handlebars::no_escape); hbs`（handlebars 6.3.2 API）。`build_ohos_app_dir` 用它替换 `Handlebars::new()`（:3125）。所有输入字符串走 D8/D9 校验，避免 JSON5 注入；模板变量不加 `{{{ }}}` 改写，保持模板可读。抽出 `render_ohos_template(template: &str, data: &OhosHandlebarsObjects) -> Result<String>` 供渲染与 UT 复用（`OhosHandlebarsObjects` 从函数内 struct 提升为模块内 `pub(crate) struct` 以支持测试，仍不导出 crate 外）。
- 备选：逐模板用 `{{{ }}}`。放弃原因：易漏且不是全局修复；`no_escape` 符合 Success Criteria 2。

### D8 `skip_arkts_api11_check` JSON5 结构化写入（`ohos_project.rs`）
- 使用已有 `serde_json5`：`let source = std::fs::read_to_string(&manifest).with_context(...) ?;`（读取失败报错）；`let mut value: serde_json::Value = serde_json5::from_str(&source).with_context(...) ?;`；取 `value.get_mut("module").and_then(|v| v.as_object_mut())`，缺失则 `bail!("{}: missing `module` object", manifest.display())`；`metadata` 处理：
  - 不存在 → 插入 `serde_json::Value::Array(vec![entry])`。
  - 是数组 → 若已有对象 `name == "Api11ArkTSCheck"`（不论 value），保持并返回 `Ok(())`；否则 `push(entry)`。
  - 存在但非数组 → `bail!("{}: `module.metadata` must be an array", manifest.display())`。
- 写回 `serde_json::to_string_pretty(&value)` + `"\n"`（合法 JSON 即合法 JSON5；`module.json5` 无注释需求）。调用方 `ohos_ability_setup` 对每个 package 调用；读取缺失（若某包无 module.json5）由错误传播暴露；当前 `OHOS_ABILITY_PACKAGES` 每包都有该文件。

### D9 模板版本、签名一致性、清理与图标（`ohos_manifest.rs` + `manifest.rs` + `ohos_project.rs` + `assets/ohos/gen`）
- 配置扩展（`config/manifest.rs` `OhosConfig` 新增字段，均 `#[serde(default)]`）：
  - `identifier: Option<String>`（D10）
  - `compatible_sdk_version: Option<String>`（默认 `"5.0.0(12)"`）
  - `runtime_os: Option<String>`（默认 `"HarmonyOS"`）
- 新增 `ohos_manifest.rs` 常量 `DEFAULT_OHOS_COMPATIBLE_SDK_VERSION = "5.0.0(12)"`、`DEFAULT_OHOS_RUNTIME_OS = "HarmonyOS"` 与 `ohos_template_settings(config) -> Result<OhosTemplateSettings { compatible_sdk_version: String, runtime_os: String }>`：None → 默认常量；Some 值 trim 后非空且不含 `"`、`'` 及 ASCII 控制字符（`char::is_control()`），否则 `bail!("invalid [ohos] <field>: ...")`。
- 签名一致性（结构化 JSON5 解析，取代 `extract_json_array_span`/旧 `merge_ohos_signing_configs`）：
  - `previous_ohos_signing_profile(path) -> Result<Option<(String, String)>>`（返回 `(序列化后的 signingConfigs 数组 JSON, 首个配置 name)`）：文件不存在 → `Ok(None)`；读取/`serde_json5::from_str` 失败 → `Err`（含路径与“fix or delete build-profile.json5”指引）；`app.signingConfigs` 缺失 → `Ok(None)`；非数组 → `Err`；空数组 → `Ok(None)`；数组首项不是对象或其 `name` 不是非空字符串 → `Err("{path}: previous build-profile.json5 has signingConfigs without a valid first `name`; fix or delete build-profile.json5")`；否则 `Ok(Some((serde_json::to_string(&array)?, first_name)))`。模板渲染前通过 `escape_json_string_content` 对首项 name 做 JSON 字符串转义。
  - 模板 `build-profile.json5.hbs` 使用 `"signingConfigs": {{signing_configs_json}},`（`signing_configs_json` 恒为合法 JSON 数组文本，无旧配置时为 `[]`，经 D7 `no_escape` 原样输出）与 `{{#if signing_config}}"signingConfig": "{{signing_config}}",{{/if}}`（无旧配置时省略整个键）；`compatibleSdkVersion`/`runtimeOS` 使用模板数据变量，模板内不写版本/OS 字面量。
- 模板清理（删除资产并移除写入逻辑）：删除 `assets/ohos/gen/entry/src/main/cpp/CMakeLists.txt.hbs`、`entry/src/main/cpp/napi_init.cpp`、`entry/src/main/cpp/types/libentry/Index.d.ts`、`entry/src/main/cpp/types/libentry/oh-package.json5.hbs`、`entry/src/main/resources/base/element/float.json`（模板树无 `entry/src/test`/`ohosTest` 目录，不创建它们）；`entry/build-profile.json5` 删除 `{"name":"ohosTest"}` target；`entry/oh-package.json5.hbs` 删除 `"{{library_name}}": "file:./src/main/cpp/types/{{library_name}}"` 行；根 `oh-package.json5.hbs` 删除 `hypium`/`hamock` devDependencies。`build_ohos_app_dir` 删除写入上述文件的代码、`entry_cpp`/`entry_types` 目录创建与相关渲染；`pages/Index.ets` 保留（`module.json5` `$profile:main_pages` 引用）。清理后 `entry/src/main` 仍含 `ets/`、`resources/`、`module.json5`。
- 占位图标策略：`write_ohos_placeholder_png(path)` 改为：读取现有文件，若存在且内容 != `PLACEHOLDER_PNG` → 直接返回（不覆盖用户图标）；否则写 `PLACEHOLDER_PNG`。在函数 doc comment 与 `OHOS_README_SECTION` 记录“默认 1x1 透明占位图，放入 `AppScope/resources/base/media/{background,foreground}.png` 自定义后不会覆盖”。`build_ohos_app_dir` 每次构建仍调用该函数（幂等）。

### D10 OHOS bundle identifier（`config/manifest.rs` + `dioxus_config.rs` + `request.rs`）
- `DioxusConfig::resolved_identifier`：`BundlePlatform::Ohos => self.ohos.identifier.as_deref()`，`platform_override.or(self.bundle.identifier.as_deref())` 保持。
- `request.rs` 新增 `valid_ohos_bundle_name(identifier: &str) -> bool`：按 `.` 分割至少 2 段；每段非空、首字符 ASCII 字母、其余仅 ASCII 字母数字或 `_`。`resolve_bundle_identifier` 对 `BundleFormat::Ohos`：override 若存在用 `valid_ohos_bundle_name` 校验，非法则 `tracing::error!("Invalid OpenHarmony bundle identifier {identifier:?}; expected at least two dot-separated segments starting with an ASCII letter and containing only ASCII letters, digits or '_'")` 并回退默认；非 OHOS 保持 `valid_bundle_identifier`。默认公式不变：`com.example.` + `executable_name.replace('-', "_").to_lowercase()`。
- 保留 `ohos_version_code` 公式（`major*1_000_000 + minor*1_000 + patch`）；仅补充常量/doc 注释，不改数值语义（避免影响已发布版本升级判定）。

### D11 DeepLink hosts/paths 与 skills 渲染（`ohos_manifest.rs` + `module.json5.hbs`）
- 新增数据类型（`ohos_manifest.rs`，`pub(crate)`）：
  ```rust
  pub(crate) struct OhosUri { pub scheme: String, pub host: Option<String>, pub path: Option<String>, pub path_start_with: Option<String> }
  pub(crate) struct OhosSkill { pub uris: Vec<OhosUri> }
  ```
  `ohos_deep_link_skills(config) -> Result<Vec<OhosSkill>>`：
  - 先取 `ohos_url_schemes(config)?`（`deep_links.schemes` + `ohos.url_schemes`，去重大小写不敏感、保留首个拼写），每个 scheme 生成一个 skill，`uris = [OhosUri { scheme, None, None, None }]`，与现有模板输出等价。
  - 再处理 `config.deep_links.hosts`：逐 host trim；`validate_deep_link_host`：非空、可选 `*.` 前缀后仅 ASCII alnum/`.`/`-`、不得含空白、`/`、引号；非法 `bail!("invalid OHOS deep link host '{host}' in [deep_links] hosts")`。paths 为空 → 每 host 生成一个 skill，`uris=[{scheme:"https", host:Some(host), ..}]`。
  - paths 非空：逐 path trim 并经 `validate_deep_link_path`：以 `/` 开头、不含空白/引号/控制字符，非法 `bail!("invalid OHOS deep link path '{path}' in [deep_links] paths")`。每个 host 生成一个 skill，其 `uris` 按 paths 配置顺序包含该 host 的所有映射（每个 (host, path) 一个 `OhosUri`）：path 以 `*` 结尾 → `path_start_with = Some(path.trim_end_matches('*'))`（`/app/*` → `/app/`；`/app*` → `/app`）；否则 `path = Some(path)`。去重按 `(host, kind, value)` 保留首次；scheme skill 与 host skill 分开。
  - `OhosHandlebarsObjects` 用 `deep_link_skills: Vec<OhosSkill>` 替换 `url_schemes`；`module.json5.hbs` 的 `skills` 改为静态 HOME skill + `{{#each deep_link_skills}}` 生成 `{ "entities": ["entity.system.browsable"], "actions": ["ohos.want.action.viewData"], "uris": [{{#each uris}}{ "scheme": "{{scheme}}"{{#if host}}, "host": "{{host}}"{{/if}}{{#if path}}, "path": "{{path}}"{{/if}}{{#if path_start_with}}, "pathStartWith": "{{path_start_with}}"{{/if}} }{{#unless @last}},{{/unless}}{{/each}}] }{{#unless @last}},{{/unless}}{{/each}}`，保证空 `deep_link_skills` 时 JSON5 合法（无尾逗号）。
- 备选：仅 hosts 用 `scheme: "https"` 与 scheme 项重复。放弃原因：Android/iOS universal links 语义与文档约定为 `https`+host；测试锁定。

### D12 `dx bundle --platform ohos`（`cli/bundle.rs`）
- 删除 `BUNDLE_UNSUPPORTED_OHOS` 与 `ensure_bundle_supported` 及两个调用；`validate_package_types_for_bundle`：OHOS 在 `Some([])` 或 `None` 时 Ok，非空 `bail!("Package types are not supported for bundle format 'ohos'.")`。
- 新增 `fn copy_ohos_hap_to_bundle_dir(hap: &Path, bundle_dir: &Path) -> Result<PathBuf>`：`if !hap.is_file() { bail!("OpenHarmony HAP not found at {}. Build with `dx build --platform ohos` first.", hap.display()) }`；`if bundle_dir.exists() { remove_dir_all(bundle_dir)?; }`；`create_dir_all(bundle_dir)?`；`let dest = bundle_dir.join(hap.file_name().context("HAP path has no file name")?); std::fs::copy(hap, &dest)?; Ok(dest)`。
- `bundle()` 的 `match client.bundle` OHOS 分支：`BundleFormat::Ohos => { let hap = client.ohos_hap_path(); bundles.push(Self::copy_ohos_hap_to_bundle_dir(&hap, &client.bundle_dir(BundleFormat::Ohos))?); }`；`BundleFormat::Web | Server => bundles.push(client.root_dir())`。后续 `out_dir` 复制沿用现有逻辑（文件分支 `std::fs::copy`）。`StructuredOutput::BundleOutput.bundles` 为 bundle 目录内 HAP 路径（或再经 outdir 复制后的路径）。
- 输出目录约定：默认 `client.bundle_dir(BundleFormat::Ohos)` = `<target_dir>/dx/<main_target>/bundle/ohos/`；文件名为源 HAP 名（`entry-default-signed.hap` 优先，`entry-default-unsigned.hap` 次之）。`--out-dir` 显式时再复制到该目录（文件名不变）。

### D13 部署修复（`builder.rs` + 新 `build/ohos_deploy.rs`）
- 新模块 `build/ohos_deploy.rs` 承载可 host 测试的纯逻辑（`build/mod.rs` 声明），`builder.rs` 负责调用：
  - `ohos_force_stop_command(device: Option<&str>, app_id: &str) -> Vec<String>`：`ohos_hdc_target_args(device)` 后接 `ohos_force_stop_args(app_id)`（`shell aa force-stop <id>`）。
  - `ensure_hdc_success(tool_label: &str, status_success: bool, stdout: &str, stderr: &str) -> Result<()>`：false → `bail!("Failed to run {tool_label}: {stdout}{stderr}")`。
  - `ohos_bftpd_process_running(ps_output: &str) -> bool`：存在某行同时包含 `bftpd` 与 `-p 9021`（按 `\r?\n` 分行）。
  - `ohos_ps_output_is_error(status_success: bool, output: &str) -> bool`：`!status_success || output.contains("[Fail]") || output.contains("error:")`。
  - `ohos_bftpd_start_confirmed(samples: &[bool]) -> bool`：任一 sample 为 true；调用方最多采样 3 次（tokio sleep 200ms）。
  - `write_ohos_env_file(session_cache: &Path, envs: &[(String, String)]) -> Result<PathBuf>`：`create_dir_all(session_cache)`、写入 `session_cache/.env`（`key=value` 以 `\n` 连接），错误 context 含 `.env` 路径；返回路径。
  - `ohos_asset_push_outcome(bundled_name: &Path, result: Result<PathBuf>) -> Option<PathBuf>`：Err → `tracing::error!(asset = %bundled_name.display(), error = %err, "failed to push hotreload asset to OpenHarmony device")` 并返回 None；Ok → Some。
  - `parse_ohos_pidof_output(output: &str) -> Result<u32>`：trim 后必须单个十进制整数，否则 `bail!`（空/多个/非数字分别带明确消息）。
  - `OhosDebuggerPlan { setup_commands: Vec<Vec<String>>, server_command: Vec<String>, attach_url: String }`；`ohos_debugger_attach_plan(url_scheme: &str, device: Option<&str>, pid: u32, lldb_server: &Path, host_port: u16) -> OhosDebuggerPlan`：
    - `setup_commands`（hdc 参数序列，均前置 `ohos_hdc_target_args(device)`）：`["file","send","<lldb_server>","/data/local/tmp/dx/lldb-server"]`、`["shell","chmod","755","/data/local/tmp/dx/lldb-server"]`、`["fport","tcp:<host_port>","tcp:<host_port>"]`。
    - `server_command`：前置目标参数 + `["shell","cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:<host_port>'"]`。
    - `attach_url` 精确模板（与 `builder.rs` Android 分支同格式、单行无空白）：
      `{url_scheme}://vadimcn.vscode-lldb/launch/config?{'name':'Attach to OpenHarmony','type':'lldb','request':'attach','pid':'<pid>','processCreateCommands':['platform select remote-linux','platform connect connect://localhost:<host_port>','settings set target.inherit-env false','settings set target.inline-breakpoint-strategy always','attach --pid <pid>','continue']}`
      其中 `url_scheme` 由调用方（`vscode`/`cursor`）传入。
  - `ohos_debugger_attach_plan_or_err(url_scheme, device, bundle_id, pid_output, lldb_server: Option<&Path>, lldb_server_expected: &Path, host_port) -> Result<OhosDebuggerPlan>`：`parse_ohos_pidof_output` 失败时在错误中附上 `bundle_id`（`anyhow::Context` 格式 `cannot attach OpenHarmony debugger: application {bundle_id} is not running (...)`）；`lldb_server` 为 None → `bail!("OpenHarmony debugger attach requires lldb-server at {}; install the OpenHarmony SDK native toolchain or set OHOS_SDK_HOME", expected.display())`。调用方先判断 `expected.is_file()` 才传 `Some(path)`。
- `builder.rs` 集成：
  - `soft_kill`：在 `let Some(mut process) = self.child.take()` 之前处理 OHOS：`if matches!(self.build.bundle, BundleFormat::Ohos) { if let Some(h) = self.spawn_handle.take() { h.abort(); } if let Ok(tools) = self.build.workspace.ohos_tools() { if let Ok(hdc) = tools.hdc() { let cmd = ohos_force_stop_command(self.build.device_name.as_deref(), &self.build.bundle_identifier()); match Command::new(hdc).args(&cmd).output().await { Ok(o) if o.status.success() => {}, Ok(o) => tracing::warn!(...), Err(e) => tracing::warn!(...) } } } return; }`；`child=None` 时不再提前返回。
  - `ensure_ohos_bftpd(hdc, device, application_id)`：`ps -ef` 输出经 `ohos_ps_output_is_error` 检查（错误含 stdout/stderr）；`ohos_bftpd_process_running` true → Ok；否则执行 `aa process -b <application_id> -a EntryAbility -p "/system/bin/bftpd -D -p 9021" -S`（带目标参数，检查退出码），随后最多 3 次（200ms）查询 `ps -ef` 收集 samples，`!ohos_bftpd_start_confirmed(&samples)` → `bail!("bftpd did not start in time; ps output: {last_output}")`。`copy_ohos_staged_asset_to_sandbox` 调用更新签名。
  - `open_ohos`：设备 serial 为 `self.build.device_name.as_deref()`，本地 `session_cache` 为 `self.build.workspace.config` 的 OHOS 缓存路径；`env_file = write_ohos_env_file(session_cache, envs)?`；按 `ohos_open_command_plan(device, &app_id, port, &hap_path, &env_file, &remote_cache)` 逐条执行：`rport` 与其余 hdc 命令均用 `.output().await` 取 Status 并 `ensure_hdc_success(&format!("hdc {}", args.join(" ")), status.success(), stdout, stderr)?`；错误向上返回 `ohos_launch_failed_log`。
  - 热重载：`hotreload_bundled_assets` OHOS 分支 `match self.copy_file_to_ohos_tmp(...).await` 经 `ohos_asset_push_outcome(&bundled_name, result)`，仅 Some 时 `bundled_names.push(bundled_name)`；Android 分支保持现有行为。`copy_file_to_ohos_tmp` 使用设备参数（`ohos_hdc_target_args`）。
  - `open_debugger` OHOS 分支：hdc 执行 `shell pidof <bundle_id>`（带目标参数）得到 stdout；`expected_lldb = tools.llvm_bin().join("lldb-server")`；`lldb = expected_lldb.is_file().then_some(expected_lldb.as_path())`；`plan = ohos_debugger_attach_plan_or_err(url_scheme, device, &bundle_id, &stdout, lldb, &expected_lldb, 10086)?`；依次执行 `setup_commands`（失败 `ensure_hdc_success` 返回 Err），spawn `server_command`（`kill_on_drop(false)`、`stdin(Stdio::null())`、`stdout/stderr(Stdio::piped())`，与 Android 分支一致），以 `plan.attach_url` 打开编辑器；所有失败走 `?` 返回显式错误，不再 `warn + Ok(())`。

### D14 脚手架门控、保留与锁定（`cli/create.rs` + `cli/init.rs` + 新 `cli/ohos_scaffold.rs`）
- `Create` 与 `Init` 结构体各新增 `#[clap(long)] pub ohos: bool`（doc: “Prepare the project for OpenHarmony (`--ohos`)”）并传入 `OhosScaffoldOptions { dioxus_path, explicit_ohos: self.ohos }`。`post_create` 不再无条件调用 scaffold，而是调用 `adapt_ohos_scaffold_if_enabled`：
  - `pub(crate) fn should_adapt_ohos(path: &Path, explicit: bool) -> bool`：`explicit` 为 true 直接 true；否则 `is_ohos_project(path)`。
  - `is_ohos_project(path) -> bool`：读取并检查（任一命中）：`Cargo.toml` 包含字符串 `target_env = "ohos"` 或 `openharmony-ability`；`Dioxus.toml` 存在且包含 `[ohos]`；`src/lib.rs` 包含 `with_openharmony_app`；`build.rs` 包含 `napi_build_ohos`。读取失败视为未命中。
  - 未命中：`tracing::info!(dx_src = ?TraceSrc::Dev, "Skipping OpenHarmony scaffold (pass `--ohos` to opt in).")`，不改任何文件，返回 `Ok(false)`。
- 新模块 `packages/cli/src/cli/ohos_scaffold.rs` 承载新纯逻辑（模块声明在 `cli/mod.rs`），由 `create.rs` 调用，避免 create.rs 继续膨胀：
  - `crate_type_merged_value(existing: Option<&toml_edit::Item>) -> Result<toml_edit::Value>`：`None` → `["cdylib"]`；`Some(Item::Value(Value::Array(a)))` → 复制原有元素（按顺序），若字符串元素中无 `"cdylib"` 则追加 `"cdylib"`；`Some` 其它 → `bail!("[lib].crate-type must be an array of strings")`。`update_ohos_cargo_toml` 用其替换现有 `if !lib.contains_key("crate-type")` 逻辑。
  - `OHOS_ABILITY_REV: &str = "d723ff89"`，`OHOS_NAPI_VERSION: &str = "=1.2.0"`；`OHOS_ABILITY_REPO` 不变；git 依赖 inline 表增加 `("rev", Value::from(OHOS_ABILITY_REV))`；path 依赖分支不写 `rev`。`Cargo.lock` 现有版本对应 `=1.2.0`（doc 注释标注来源 `Cargo.lock: napi-ohos 1.2.0`）。
  - `ensure_table`/`ensure_child_table`：`ensure_child_table` 不再 `expect`：若存在且非表：`tracing::warn!("replacing non-table Cargo.toml entry ...")` 后替换为 `Table::new()`，返回该表；`ensure_table` 同步无 expect（非表项 warn 后替换为空表）。
  - `write_ohos_lib_rs` 保留策略：定义标记常量 `OHOS_LIB_BEGIN = "// >>> dioxus ohos scaffold (managed block) >>>"`、`OHOS_LIB_END = "// <<< dioxus ohos scaffold <<<"`。判定顺序（返回 `LibWriteOutcome::{Created, UpdatedManaged, RewroteLegacy, Appended, Unchanged}` 供日志与 UT 断言）：
    1. 文件不存在或 `content.trim().is_empty()` → 写入完整模板（现有 `has_public_app` 两分支），模板主体包在起止标记之间，使后续幂等检测成立。
    2. 已含 `OHOS_LIB_BEGIN` → 替换起止标记之间的内容为当前模板主体（幂等），保留块前/块后的用户代码。
    3. 无标记但含旧版生成特征（同时包含 `with_openharmony_app` 与 `#[path = "main.rs"]`）→ 视为旧工具生成内容，整体重写为当前带标记模板（`Updated`/`RewroteLegacy` 返回值触发 `tracing::info!("Updated legacy OpenHarmony scaffold src/lib.rs")`），不追加第二份入口。
    4. 其余非空内容（用户代码）→ 原样保留并在末尾追加 `\n{OHOS_LIB_BEGIN}\n<完整入口模板>\n{OHOS_LIB_END}\n`，返回值 `Appended` 触发 `tracing::info!("Appended OpenHarmony entrypoint to existing src/lib.rs")`。追加块整体以 `#[cfg(target_env = "ohos")]` 门控。
  - `write_ohos_build_rs` 保留策略（返回 `BuildWriteOutcome::{Created, Unchanged, Appended}`）：若文件不存在 → 写现有模板；若已有且含 `napi_build_ohos::setup()` → 不写（幂等）；若已有用户代码但不含该调用 → 定位首个 `fn main` 的 `{` 并在其后插入：
    ```
        if std::env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("ohos") {
            napi_build_ohos::setup();
        }
    ```
    找不到 `fn main` → `bail!("existing build.rs has no fn main; add napi_build_ohos::setup() under cfg ohos manually")`（不覆盖）；`Appended` 触发 `tracing::info!("Appended OpenHarmony setup to existing build.rs")`。重复执行因已含 setup 而幂等。
- `update_ohos_main_rs` 保持现有逻辑（`fn App` → `pub fn App`；无则返回 false 并 warn）。
- 更新现有测试：`ohos_scaffold_template_snapshot`、`ohos_scaffold_is_idempotent`、`ohos_scaffold_without_app_writes_compile_error`、`adapt_ohos_scaffold_adds_required_files_and_dependencies` 调用 `OhosScaffoldOptions { explicit_ohos: true, .. }` 或直接调用 scaffold 函数；`--dioxus-path` 测试传 `--ohos`/explicit true；新增 gating 与 legacy 回归测试。`init.rs` 源字符串测试更新以包含 `ohos: self.ohos`。

### D15 配置文件/注释卫生（`cli-config/src/lib.rs` + `workspace.rs` + `request.rs`）
- `cli-config/src/lib.rs`：新增带文档注释的 `pub const OHOS_SESSION_CACHE_DIR: &str = "/data/local/tmp/dx/";` 与 `OHOS_ASSET_OVERRIDE_DIR: &str = "/data/storage/el2/base/files/dx/";`，`ohos_session_cache_dir`/`ohos_asset_override_dir` 返回 `PathBuf::from(常量)`；将错位注释 `/// The session cache directory for android` 移回 `android_session_cache_dir`，为 `ohos_session_cache_dir` 写正确 doc（注明路径为设备侧临时/沙箱路径，权限需真机验证，见 manual-tests）；`devserver_raw_addr` 注释改为“OHOS 使用 `hdc rport` 反向端口转发，设备端访问 `127.0.0.1:<port>`”。返回常量的值用单元测试断言。
- `workspace.rs` 错误文案补 `OHOS_SDK_HOME`（由 D3 覆盖）。

### D16 脚本修复（`scripts/ohos/*.ps1`）
- `release-smoke.ps1`：`Invoke-ReleaseInstallSmoke` 中 `$logText` 改为未过滤的 `(& $hdc @hdcArgs shell "hilog -x" | Out-String)`（不再 `grep DioxusRunner`/`Where-Object`），`Get-ReleaseLogFindings` 在整段文本上检测 forbidden 模式并提取 first frame；`first frame` 缺失仍报 error。`Invoke-SelfTest` 增加跨 tag case：输入 `"I DioxusRunner: first frame 321ms`nE C01500: Fatal signal 11"` → forbiddenHits 含 `Fatal signal`，ok false；保留干净日志 case。`Get-ReleaseLogFindings` 返回 `forbiddenHits`/`firstFrameMs` 结构不变。
- `perf-baseline.ps1`：新增 `function Get-PerfExitCode { param($Summary) if ($Summary.ok) { return 0 } else { return 1 } }`；主流程 `exit (Get-PerfExitCode -Summary $result.summary)`；`Invoke-SelfTest` 增加 `ok $true→0`、`ok $false→1` 两断言。
- `build-multiarch.ps1`：新增 `function Invoke-OhosWorkspaceEnv { param([string]$WorkspaceRoot) ... }`：`$envScript = Join-Path $WorkspaceRoot "scripts\env.ps1"; if (Test-Path -LiteralPath $envScript) { . $envScript }`；`$abilitySrc = Join-Path $WorkspaceRoot "deps-tauri3\openharmony-ability"; if ((Test-Path -LiteralPath $abilitySrc) -and -not $env:DIOXUS_OHOS_ABILITY_SRC) { $env:DIOXUS_OHOS_ABILITY_SRC = (Resolve-Path -LiteralPath $abilitySrc).Path }`；主流程在 `Resolve-OhosNativeRoot` 前调用。`Invoke-SelfTest` 使用临时工作区写入 `scripts/env.ps1`（设置 `DIOXUS_OHOS_TEST_ENV_MARKER`）与 `deps-tauri3/openharmony-ability` 目录，测试设置/未设置/已设置用户值三分支，测试结束恢复 `$env:DIOXUS_OHOS_ABILITY_SRC` 与 marker。
- `scan-release-hooks.ps1`：脚本顶部 param 增加 `[string[]]$Features = @("mobile")`；`Get-RunnerResolvedFeatures` 增加 `[string[]]$Features = @("mobile")` 与可选 `[scriptblock]$CargoRunner`（默认 `{ param([string[]]$args) & cargo @args }`），命令参数改为 `@("tree","-p",$Package,"--features",($Features -join ","),"--target",$Target,"-e","features")`；`Invoke-HookScan`/主流程透传 `-Features $Features`；删除 `$archives = ...` 行与 `$null = $archives` 行。`Invoke-SelfTest` 注入 `CargoRunner` 记录 args 并断言默认与自定义 features。
- `measure-size.ps1`：param 增加 `[string]$BaselinePath`；新增常量 `$BaselineRegressionTolerance = 1.05`；函数 `Read-SizeBaseline -Path`：读取 JSON、校验每个 variant 的 `hapBytes`/`cdylibBytes` 为 >=0 整数，失败 throw；`Compare-SizeToBaseline -Summary -Baseline`：无 `-Baseline` 或 baseline 无该 variant → `[pscustomobject]@{ applicable = $false; ok = $true; reasons = @() }`；否则对 `hapBytes`/`cdylibBytes`：`baseline == 0` 且 `current == 0` → ratio 1、ok；`baseline == 0` 且 `current > 0` → 回归（reason `"<metric>: baseline is 0, current is <n>"`）；`baseline > 0` → 整数比较 `current * 100 <= baseline * 105` 判 ok，`deltaBytes = current - baseline`，`ratio` 保存四位小数字符串；summary 增加 `baselineComparison` 字段（含 `applicable/baseline/deltaBytes/ratio/ok/reasons`）；`Write-SizeSummary` 移除硬编码句子 `Reference baseline (roadmap record, re-measure locally): debug HAP 33.5 MB / cdylib 67.7 MiB.`，markdown 表在 applicable 时追加 Baseline/Delta/Verdict 列/行；`Invoke-SizeMeasurement` 增加可选 `-BaselinePath` 并合并 comparison，返回值含 `ok`；主流程 `exit 0`/`exit 1` 由比较结果决定（不适用或 ok → 0；回归 → 1）。SelfTest 新增：无基线 ok/exit 0；回归（105%+1）ok false/exit 1；边界 105% 整除 ok true/exit 0；baseline=0 且 current>0 回归；baseline=0 且 current=0 通过；缺失 variant 不适用；markdown 不含 `Reference baseline`/`33.5 MB`；`Read-SizeBaseline` 非法 JSON 抛错。
- `check-tls-matrix.ps1`：重写 `Test-TreeFeatureExpectations` 的匹配为辅助函数：
  - `Get-TreeLeafText($line)`：去掉树形前缀（`^[\s│├└─]+`）与行尾空白。
  - `Test-TreeFeaturePresent -TreeLines -Feature`：按 feature 规格解析出 `<pkg>` 与 `"<name>"`（首个空白分割），对每行 leaf 文本用正则 `^${escapedPkg} feature "${escapedName}"$` 匹配（`[regex]::Escape`）；用于 required 与 forbidden feature。
  - `Test-TreePackagePresent -TreeLines -PackageSpec`：包规格去掉尾部 `" v"` 得包名；对每行用正则 `(?:^|\s)${escapedName} v\d+(?:\.\d+)*(?:[-+][0-9A-Za-z.-]+)?(?:\s|$|\()` 匹配；用于 forbidden package。
  - 更新 SelfTest：现有用例保持通过；新增 feature 前缀 `...-extra` 不满足 required 且 forbidden 不误报；`not-openssl-sys v0.1.0`/`openssl-sys-vendored v0.2.0` 不命中 forbidden `openssl-sys v`；`├── openssl-sys v0.9.104` 与带 `(*)` 后缀行命中。主流程退出码逻辑不变。
- `patches/README.md` 追加一节“预编译二进制保留”，记录 `patches/v0.7.11/0006-*`、`0022-*` 内的 openssl 预编译 tar.gz 约 8MB，因 manifest 哈希与上游补丁应用链依赖而保留不删除，无 patch 内容变更。

### D17 其他 §4 条目决策（记录，不扩范围）
- Windows dev framework 符号链接（`request.rs:1522-1540`）：保留 symlink 优先；新增 `link_or_copy_dir(from, to)`，Windows `symlink_dir` 失败时回退递归复制并 `tracing::debug!`，避免要求开发者模式/管理员权限。UT 直接调用复制函数验证回退内容。
- `versionCode` 公式（`request.rs:3508-3511`）：保留并补充 doc comment（“major*1_000_000 + minor*1_000 + patch”），不改数值语义。
- `work_space`/`ohos_tools` 报错、`cli-config` 注释与常量见 D3/D15。
- 报告 §4 的 `serve/runner.rs` hotpatch 拒绝属 Phase 3，不在本 change。

## Risks / Trade-offs

- [模板数据加入 `deep_link_skills` 结构后，Handlebars 输出必须是合法 JSON5] → 用 `serde_json5::from_str` 解析渲染结果做 UT（含空 hosts/paths、混合 scheme+host+path）；模板中字符串字段经校验禁止引号。
- [在 Windows 上用 `serde_json5` 重写 `module.json5` 会丢失注释/格式] → 生成文件为工具产出、无用户注释；设计接受格式化重写；现有 `Api11ArkTSCheck` 判断在解析值上做。
- [旧版生成的 `src/lib.rs` 无标记；若误判为用户代码会重复追加 `#[ability]` 导致 OHOS 构建失败] → D14 顺序中第 3 条按已知生成特征（`with_openharmony_app` + `#[path = "main.rs"]`）重写为带标记模板；新增回归测试 `scaffold_rewrites_legacy_generated_lib_rs_without_duplicate`。
- [已有用户 `src/lib.rs` 追加 `#[ability]` 可能与用户符号冲突] → 追加块包含在标记注释中并在日志提示；spec 明确保留/追加并提示，冲突由用户调整；幂等测试锁定不重复追加。
- [`build.rs` 追加插入 `fn main` 的解析较脆弱] → 仅在找到首个 `fn main` 后第一个 `{` 时插入；找不到时返回明确错误而不覆盖用户文件。
- [清理 `entry/build/default/outputs` 与旧 ABI 目录可能删除用户手工产物] → 放在 `assemble` 每次组装前与 `prepare_build_dir` 首次初始化；仅删除 outputs 与 `entry/libs` 中非当前 ABI 项，保留当前 ABI cdylib；签名配置保存在 `build-profile.json5` 并结构化合并保留。
- [`prepare_build_dir` 的 `OnceLock` 使首次初始化不覆盖同进程后续构建] → 旧产物清理在 `assemble` 每次组装前执行（而非依赖首次初始化），`ohos_clean_stale_artifacts` 与 `ohos_reset_ohos_build_outputs` 分别有 UT 覆盖。
- [脚本 `measure-size` 引入可选基线参数，默认行为不判回归] → 与 Success Criteria 11 一致；真机基线文件由发布流程显式传入。
- [`--device` 序列号语义与 Android 模糊匹配不同] → 文档/错误信息说明需与 `hdc list targets` 完全一致；无法解析时回退 host triple 保持现有可用性。
- [OHOS debugger attach 依赖设备侧 `lldb-server` 与沙箱执行权限，无法从仓库验证] → 纯计划函数 host UT + 缺少依赖/无 PID 时显式错误；真机验证写入 manual-tests（见下）。
- [Windows `CFLAGS` 合并顺序（默认在前用户在后）可能被用户 `--target` 覆盖] → 允许用户显式覆盖；默认保持存在，符合合并要求；UT 锁定拼接格式。
- [脚本修改在 PowerShell 5/7 行为差异] → 只用内置 API（`[regex]::Escape`、`Get-Content`、`ConvertFrom-Json`），沿用现有 SelfTest；不引入外部工具。
- [`BuildStage` 在 `dx-wire-format` 新增变体影响下游 match 完整性] → 工作区内所有 `BuildStage` match 站点（`cli/run.rs`、`serve/output.rs`）同步增加 `RunningOhpm` 并补展示 UT；枚举无 `#[non_exhaustive]`，crate 内完整匹配由编译器强制检查。

## 记录的决策与非代码项

### 平台无 API 项（本 phase 不涉及代码修改）
本 phase 条目均为 CLI/脚本/配置层，无 `Unsupported` 运行时 API 项；跨 phase 约束中平台无 API 项（WindowHides、AlwaysOnBottom、SetCursorPosition、StatePersistence、non-decorated title、`ctrl++` 加速器）属 Phase 1，本 phase 保持不触碰。

### §9 无法判定项（仅记录，不据此改行为）
1. ArkWeb 回调线程与 `VirtualDom`/`Rc<RefCell<...>>` 访问线程：Phase 1/3 关注，本 phase 不改。
2. Ability 销毁/重建生命周期与 `OnceLock`：Phase 1 已覆盖可刷新句柄；本 phase 不改。
3. 沙箱路径可见性：`/data/local/tmp/dx/.env` 与 `/data/storage/el2/base/files/dx/` 的权限、bftpd 注入可行性 → 本 phase 仅把路径提为常量并文档化（D15）；真机验证任务列在 tasks（manual-tests）。
4. subsecond 热更新：Phase 3。
5. `launch_virtual_dom_blocking -> ()`：Phase 1。
6. `--device` 语义：本 phase D2 落地 triple 推导与 `-t` 语义（原报告“部分判定”已收敛），其余设备名模糊匹配不引入。
7. 签名配置是否可被占位绕过：D9 保证 `signingConfigs`/`signingConfig` 引用一致；真实签名行为仍需 DevEco/真机验证（manual-tests）。
8. `ohos_hap_path` 复用旧签名 HAP：D6 每次 `assemble` 清理 `entry/build/default/outputs`，从机制上消除旧产物复用；不依赖 mtime。
9. `TrayQuickOperation::ability_name`：Phase 1。
10. `perf-baseline` 日志正则与 `deps-tauri3` 字段一致性：本 phase 不改正则内容，只在 SelfTest/文档中记录；待真机日志确认。

### 补丁体积决策
`patches/v0.7.11/0006-*` 与 `0022-*` 内含约 8MB openssl 预编译 tar.gz：**保留不删除**。原因：它们是 apply 到上游 crate 源码的补丁内容，manifest 记录哈希且 `validate-patches.ps1` 校验；删除会破坏补丁系列可重放性与哈希校验。仅在 `patches/README.md` 记录说明，不修改任何 patch 或 manifest。

## 文件粒度规划

- 新模块 `packages/cli/src/build/ohos_project.rs`：OHOS 生成项目侧纯逻辑（依赖指纹、ohpm 状态清理、首次/每次组装旧产物清理、`skip_arkts_api11_check` JSON5、`write_ohos_placeholder_png`、`new_ohos_handlebars`、`render_ohos_template`、`previous_ohos_signing_profile`、JSON 字符串转义）。生产代码 ≤ 600 行；UT 拆分到 `ohos_project/tests.rs`（≤ 600 行）以满足单文件粒度。`request.rs`/`ohos.rs` 只保留调用与委托。
- 新模块 `packages/cli/src/build/ohos_deploy.rs`：设备部署纯逻辑（force-stop 命令、hdc 输出校验、bftpd 解析、env 文件写入、asset push outcome、debugger PID/计划），生产代码 ≤ 600 行；`builder.rs` 只做 IO 编排。
- 新模块 `packages/cli/src/cli/ohos_scaffold.rs`：脚手架门控、crate-type 合并、lib.rs/build.rs 追加、常量与依赖锁定辅助。生产代码 ≤ 600 行；UT 拆分到 `ohos_scaffold/tests.rs`（≤ 600 行）。`create.rs` 保留现有结构并委托。
- `packages/cli/src/build/ohos.rs`：新增工具链/设备辅助与错误路径提示，生产代码 ≤ 600 行；UT 拆分到 `ohos/tests.rs`（≤ 600 行）。
- `packages/cli/src/build/ohos_manifest.rs`：DeepLink skill 解析与模板设置，≤ 600 行（现 576 行）。
- 调整说明：Phase 2 审计后按单文件 ≤ 600 行收紧，各新模块将 UT 拆入 `tests.rs` 子模块；模块“生产+UT”合计因此可能超过原估，但每个单文件均 ≤ 600 行，且生产代码不超预算。
- `packages/cli/src/build/request.rs`、`builder.rs`、`cli/create.rs` 现有文件已超 1000 行（仓库既有状态），本 phase 仅做最小改动并将新逻辑移入新模块；不新增 > 200 行的单函数。
- `packages/dx-wire-format/src/lib.rs`：`BuildStage` 新增 1 个变体 + doc 注释（约 4 行）；`packages/cli/src/build/context.rs`、`cli/run.rs`、`serve/output.rs`：状态辅助与展示 match（每文件约 5–15 行）；`cli/bundle.rs`：改约 60 行；`cli/init.rs`、`workspace.rs`、`cli-config/src/lib.rs`、`config/{manifest.rs,dioxus_config.rs}`、`build/{apple.rs,link.rs}`（`frameworks_folder` 结果传播）：小改动。
- `packages/cli/assets/ohos/gen/`：删除 5 类无用模板文件，修改 `build-profile.json5.hbs`、`entry/build-profile.json5`、`entry/oh-package.json5.hbs`、`oh-package.json5.hbs`、`entry/src/main/module.json5.hbs`。
- `scripts/ohos/*.ps1`：6 个脚本，每个修改 < 100 行，SelfTest 同步扩展。
- `patches/README.md`：追加记录段落（不改 patch 文件）。

## Test Design

### 测试策略
- 单元测试：Rust 逻辑放各模块 `#[cfg(test)] mod tests`（`build::ohos::tests`、`build::ohos_manifest::tests`、`build::ohos_project::tests`、`build::ohos_deploy::tests`、`build::request::tests`、`cli::bundle::tests`、`cli::ohos_scaffold::tests`、`cli::create::tests`、`config::manifest::tests`；状态文案测试放 `cli::run::tests`、`serve::output::tests` 或 `build::context::tests`），使用 `tempfile::TempDir` 与纯函数注入（env/命令输出/文件存在性/目录枚举闭包）避免依赖真机、真实 SDK 与进程级环境变量。
- 脚本自测：各 `.ps1 -SelfTest` 使用内联 fixture 字符串/临时目录，不执行 cargo/hvigorw/hdc；门控任务运行六个脚本 `-SelfTest`。
- 集成/真机：需要 hvigorw/ohpm/hdc/设备/签名的场景不在 host UT 内；对应任务标注真机验证并记入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md`。
- 所有“集合校验”场景在映射表中逐值列出正面用例与集合外负面用例（环境变量四值、autodetect 候选种类、架构四值、abilist 四值、脚手架标记五种、工具四件、candidate 集合）。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---|---|---|---|
| 有效 OHOS_SDK_NATIVE 优先采用 | `resolve_native_root_accepts_each_env_var_in_order` | unit | TempDir：`OHOS_SDK_NATIVE=A(含 llvm/bin)`, `OHOS_NDK_HOME=B(含 llvm/bin)` → `A`；同表遍历 `OHOS_NDK_HOME=B` 单独有效 → `B`，`OHOS_SDK_HOME=C`（`C/native/llvm/bin`）→ `C/native`，`DEVECO_SDK_HOME=D`（`D/default/openharmony/native/llvm/bin`）→ `D/default/openharmony/native` |
| 无效环境变量继续回退后续变量 | `resolve_native_root_falls_back_when_ndk_home_invalid` | unit | SDK_NATIVE/NDK_HOME 指向无 `llvm/bin` 的目录，SDK_HOME=`T`（`T/native/llvm/bin`）→ `T/native`；继续测试 SDK_HOME 无效而 DEVECO_SDK_HOME=`D`（`D/default/openharmony/native/llvm/bin`）→ `D/default/openharmony/native` |
| 环境变量全部无效时回退 autodetect | `resolve_native_root_uses_autodetect_when_env_invalid` | unit | 四个 env 均无效，autodetect 返回 `P` → `Some(P)` |
| Linux 标准安装目录被探测 | `autodetect_candidates_include_linux_sdk_paths` + `autodetect_finds_each_candidate_kind` | unit | `list_versions`/`list_entries` 注入：`[(home,"12"),(/opt/OpenHarmony/Sdk,"12"),(/opt/Huawei/Sdk,"12"),(home/.meat/sdk,"s1")]` → 候选依次含 `home/OpenHarmony/Sdk/12/native`、`/opt/OpenHarmony/Sdk/12/native`、`/opt/Huawei/Sdk/12/native`、`home/.meat/sdk/s1/default/openharmony/native`；对每个候选各建一个 `exists` 仅该路径为 true 的调用，均返回该候选（含 `/opt/OpenHarmony/Sdk/12/native/llvm/bin` 场景） |
| 已知架构映射保持不变 | `sysroot_target_and_lib_dir_map_known_architectures` | unit | `aarch64→("aarch64-linux-ohos","arm64-v8a")`、`armv7→("arm-linux-ohos","armeabi-v7a")`、`x86_64→("x86_64-linux-ohos","x86_64")`、`i686→("i686-linux-ohos","x86")` |
| 未知架构返回错误 | `unknown_architecture_returns_error` | unit | `riscv64-unknown-linux-ohos` 调 `sysroot_target` 与 `ohos_lib_dir` 均 `Err`，消息含 `riscv64` |
| 指定设备使用该设备 ABI 推导 triple | `ohos_device_probe_uses_target_serial_and_returns_abilist_triple` + `choose_ohos_triple_prefers_explicit_then_probed_then_host` | unit | 注入 `run` 的 `autodetect_device_triple_for_with(Some("SERIAL"), run)` 断言传入参数 == `["-t","SERIAL","shell","param","get","const.product.cpu.abilist"]`；返回 `"armeabi-v7a"` → `armv7-unknown-linux-ohos`；`("arm64-v8a")`→aarch64、`("x86_64")`→x86_64、`("x86")`→i686、`("unknown")`→None；`choose_ohos_triple(Some(explicit), Some(probed), host)==explicit`，`(None, Some(probed), host)==probed`，`(None, None, || host)==host` |
| 未指定设备时 hdc 参数不含 -t | `ohos_hdc_target_args_none_is_empty` | unit | `ohos_hdc_target_args(None)` == `[]`；`Some("  ")` == `[]`；`Some("SERIAL")` == `["-t","SERIAL"]` |
| 缺少 hvigorw 时报错包含环境变量指引 | `verify_ohos_tool_paths_reports_missing_hvigorw` + `verify_ohos_tool_paths_reports_missing_linker_and_hdc` | unit | linker/hdc/ohpm ok、hvigorw 缺失 → `Err` 含 hvigorw 路径与 `OHOS_SDK_HOME`、`OHOS_NDK_HOME`、`OHOS_SDK_NATIVE`、`DEVECO_SDK_HOME`；linker 缺失/`is_executable(linker)=false` → `Err` 含 `linker` 与路径；hdc 缺失/不可执行 → `Err` 含 `hdc` 与路径 |
| ohpm 不可执行时报错 | `verify_ohos_tool_paths_rejects_non_executable_ohpm` | unit | `is_executable(ohpm)=false`（其余为 true）→ `Err` 含 `ohpm` 与 `not executable` |
| Windows 默认 flags 与用户 CFLAGS 合并 | `ohos_flags_merge_default_with_user` | unit | `default_target_flags_for(true, aarch64, "/sdk/sysroot")` == `--target=aarch64-linux-ohos --sysroot="/sdk/sysroot"`；`merge_compiler_flags(default, Some("-O2 -DFOO=1"))` == `"{default} -O2 -DFOO=1"`；`default_target_flags_for(false, ...)` == `""` |
| 用户 flags 缺失时保留默认 flags | `ohos_flags_default_when_user_missing` | unit | `merge_compiler_flags(d, None)`==`Some(d)`；`Some("")`/`Some("  ")`==`Some(d)`；`merge_compiler_flags("", Some("-O2"))`==`Some("-O2")`；两者空→`None` |
| OHOS 链接参数无 rpath | `linux_rpath_args_skipped_for_ohos` | unit | `linux_rpath_link_args(true)` == `[]` |
| Linux 桌面仍保留 rpath | `linux_rpath_args_kept_for_linux_desktop` | unit | `linux_rpath_link_args(false)` == `["-Clink-arg=-Wl,-rpath,$ORIGIN/../lib","-Clink-arg=-Wl,-rpath,$ORIGIN"]` |
| 指纹一致跳过 ohpm install | `ohos_install_needed_false_when_fingerprint_matches` | unit | `ohos_install_needed(true, Some(h), h)` == `false`；`ohos_dependency_fingerprint` 对相同输入稳定、输入顺序无关（乱序结果相同）、内容变化结果变化；`vendor/a` 与 `vendor/b` 清单变化纳入 |
| 指纹变化清理旧产物并重装 | `ohos_install_needed_and_clean_removes_state` | unit | `ohos_install_needed(true, Some(h1), h2)` == `true`；TempDir 下创建 `oh_modules`、`entry/oh_modules`、根与 entry 两份 `oh-package-lock.json5` 后 `clean_ohos_ohpm_state` 返回 Ok 且全部不存在 |
| 初始化清理多 ABI 残留与旧 HAP | `ohos_clean_stale_artifacts_keeps_current_abi_and_removes_other_abi_and_outputs` + `ohos_reset_ohos_build_outputs_removes_libs_and_outputs` | unit | TempDir 创建 `entry/libs/arm64-v8a/keep.so`、`entry/libs/armeabi-v7a/stale.so`、`entry/libs/stray.txt`、`entry/build/default/outputs/default/entry-default-signed.hap`；`ohos_clean_stale_artifacts(root,"arm64-v8a")` 后 `keep.so` 存在，`armeabi-v7a`、`stray.txt`、`outputs` 不存在；`ohos_reset_ohos_build_outputs(root)` 后 `entry/libs` 整体不存在 |
| 特殊字符原样渲染 | `ohos_handlebars_does_not_html_escape` | unit | `render_ohos_template("{{app_name}} {{description}}", app_name=`A&B<C>"'`, description=`x&y`)` 含 `A&B<C>"'`，不含 `&amp;`/`&lt;`/`&gt;`/`&quot;`/`&#x27;` |
| 无 metadata 时新增 | `skip_arkts_inserts_metadata_when_missing` | unit | TempDir `module.json5` 为 `{"module":{"name":"x"}}` → 重新 `serde_json5::from_str` 后 `module.metadata` 长度 1、`name=="Api11ArkTSCheck"`、`value=="SkipArkTSCheckInApi11"`；原文中 `"metadata"` 出现 1 次 |
| 已有 metadata 时不产生重复键 | `skip_arkts_appends_without_duplicate_key` | unit | 原 metadata `[{"name":"other","value":"1"}]` → 结果长度 2、含 other 与 Api11ArkTSCheck、`"metadata"` 键 1 次 |
| 已有 Api11ArkTSCheck 幂等 | `skip_arkts_is_idempotent` | unit | 预含目标 entry 的文件调用后字节不变、返回 Ok；连续两次调用第二次字节不变 |
| 解析失败返回错误 | `skip_arkts_propagates_invalid_json5_and_missing_module` | unit | `"{not json5"` → `Err` 含 `module.json5` 路径；`{"module": 1}` → `Err` 含路径；`{"module":{"metadata":"x"}}` → `Err` 含 `metadata` 与路径；缺文件 → `Err` 含路径 |
| hosts 与 paths 生成 skills uris | `deep_link_hosts_and_paths_render_uris` | unit | hosts=`["example.com"]`, paths=`["/app/*","/share"]` 的 `ohos_deep_link_skills` 生成 1 个 host skill 且 `uris` 长度 2：`path_start_with==Some("/app/")` 与 `path==Some("/share")`，均 `scheme=="https"`、`host==Some("example.com")`；`module.json5.hbs` 渲染结果经 `serde_json5::from_str` 成功且 skills 中含 `{"scheme":"https","host":"example.com","pathStartWith":"/app/"}` 与 `{"scheme":"https","host":"example.com","path":"/share"}` |
| 仅 host 无 paths | `deep_link_host_only_renders_host_without_path` | unit | hosts=`["example.com"]`, paths=`[]` → uri `scheme=="https"`, `host==Some("example.com")`, `path==None`, `path_start_with==None`；渲染含 `"host": "example.com"` 且不含 `pathStartWith` 与 `"path"` |
| 非法 host 或 path 构建失败 | `deep_link_invalid_host_or_path_fails_build` | unit | hosts=`["bad host/"]` → `Err` 含 `bad host/` 与 `hosts`；hosts=`["*.Example.com"]` → `Err`（大写非法）；paths=`["no-slash"]` → `Err` 含 `no-slash` 与 `paths`；paths=`["/ok\"x"]` → `Err` 含 `paths` |
| ohos.identifier 覆盖生效 | `resolved_identifier_ohos_prefers_ohos_section` | unit | `[bundle] identifier="com.other.app"` + `[ohos] identifier="com.example.demo"` → `resolved_identifier(Ohos)==Some("com.example.demo")`；`resolve_bundle_identifier` 返回该值 |
| 无配置时使用默认小写下划线名 | `bundle_identifier_default_ohos_is_lowercase_underscored` | unit | 无 override，exe `MyApp-v2` → `com.example.myapp_v2` |
| 非法覆盖值回退默认 | `bundle_identifier_ignores_invalid_ohos_override` | unit | override `com.bad-name.app` → 回退 `com.example.myapp_v2`；`valid_ohos_bundle_name` 对 `com.example.app` true、`com` false、`com.1app` false、`com.exa_mple.app` true、`com.exa-mple.app` false |
| 默认版本渲染 | `build_profile_renders_default_sdk_runtime_and_no_signing_config` | unit | 渲染结果含 `"compatibleSdkVersion": "5.0.0(12)"`、`"runtimeOS": "HarmonyOS"`、`"signingConfigs": []`，不含 `"signingConfig":`；经 `serde_json5::from_str` 解析成功且 product 对象无 `signingConfig` 键 |
| 版本配置覆盖 | `build_profile_uses_configured_sdk_runtime` | unit | config `compatible_sdk_version="5.1.0(13)"`, `runtime_os="OpenHarmony"` → 渲染含两值；`ohos_template_settings` 对 `""`、`" "`、含 `"`、含 `\n` 值分别返回 `Err`，错误含字段名 |
| 已有签名配置时引用一致 | `build_profile_merges_signing_configs_and_references_name` + `previous_signing_profile_rejects_missing_first_name` | unit | 旧文件 `{"app":{"signingConfigs":[{"name":"myDebug","type":"HarmonyOS"}]}}` → 新渲染后解析结果 `signingConfigs` 长度 1、product `signingConfig=="myDebug"`；无旧文件 → 无 `signingConfig` 键；旧数组含 `{}` 或 `name:""` → `Err` 含 `name`；旧文件非法 JSON5 → `Err` 含路径 |
| 生成工程不含无用模板 | `ohos_templates_drop_unused_cpp_and_ohos_test` | unit | `CARGO_MANIFEST_DIR/assets/ohos/gen/entry/src/main/cpp` 不存在；`include_str!(.../entry/build-profile.json5)` 不含 `ohosTest`；`include_str!(.../entry/oh-package.json5.hbs)` 不含 `src/main/cpp`；`include_str!(.../oh-package.json5.hbs)` 不含 `hypium`/`hamock`；`entry/src/main/resources/base/element/float.json` 不存在 |
| 用户自定义图标不被覆盖 | `placeholder_icon_preserves_custom_png` | unit | TempDir 中写入 `CUSTOM_BYTES` → `write_ohos_placeholder_png` 后内容仍 `CUSTOM_BYTES`；缺失时写入占位 PNG（`0x89 0x50 0x4E 0x47` 开头且与 `PLACEHOLDER_PNG` 相等）；已有内容等于 `PLACEHOLDER_PNG` 时保持成功 |
| OHOS bundle 产出 HAP 副本 | `ohos_bundle_copies_hap_into_bundle_dir` | unit | TempDir source `entry-default-signed.hap`(bytes `b"hap"`) 与 `bundle_dir`（预置旧文件 `old.hap`） → 返回 `bundle_dir/entry-default-signed.hap`，内容 `b"hap"`；`old.hap` 不存在 |
| 缺少 HAP 时返回错误 | `ohos_bundle_reports_missing_hap` | unit | 不存在的 path → `Err` 含该路径字符串与 `dx build --platform ohos` |
| OHOS 拒绝非空 package types | `validate_package_types_ohos_rejects_non_empty` | unit | `Some([PackageType::Apk])` 与 `Some([PackageType::Exe])` → `Err` 含 `not supported` |
| OHOS 接受空 package types | `validate_package_types_ohos_accepts_empty` | unit | `Some(&[])` 与 `None` → `Ok`；`default_package_types(Ohos).is_empty()` |
| OHOS soft_kill 调用 aa force-stop | `ohos_force_stop_command_uses_device_serial` | unit | `ohos_force_stop_command(Some("SERIAL"),"com.example.app")` == `["-t","SERIAL","shell","aa","force-stop","com.example.app"]`；`ohos_force_stop_args("com.example.app")` == `["shell","aa","force-stop","com.example.app"]`；`builder.rs` Ohos 分支调用该命令由源码任务检查 |
| 未指定设备时不带 -t | `ohos_force_stop_command_without_device_omits_t` | unit | `ohos_force_stop_command(None,"com.example.app")` == `["shell","aa","force-stop","com.example.app"]` |
| ps 输出含目标进程行视为已运行 | `bftpd_process_detected_in_ps_output` | unit | `"root 1 ... /system/bin/bftpd -D -p 9021 -S\n"` → `true`；`"root 2 ... /system/bin/bftpd -D\n"`（无 `-p 9021`）→ `false`；`"bftpd\n9021\n"` 跨行不组合 → `false` |
| ps 命令失败时报错 | `ohos_ps_failure_reported_as_error` | unit | `ohos_ps_output_is_error(false,"")==true`；`(true,"[Fail] error")==true`；`(true,"error: x")==true`；`(true,"ok")==false`；`ensure_hdc_success("hdc shell ps -ef", false, "out", "err")` → `Err` 含 `hdc shell ps -ef`、`out`、`err`；`(true,"out","")` → `Ok(())` |
| 启动后未在进程列表确认 | `ohos_bftpd_start_requires_confirmation` | unit | `ohos_bftpd_start_confirmed(&[false,false,false])` == `false`；`&[false,true]` == `true`；`&[]` == `false` |
| rport 非零退出导致启动失败 | `ensure_hdc_success_reports_rport_failure` | unit | `ensure_hdc_success("hdc rport tcp:8080 tcp:8080", false, "o", "e")` → `Err` 含 `8080` 与 `e`；success=true → `Ok(())` |
| .env 写入失败导致启动失败 | `write_ohos_env_file_reports_error` | unit | TempDir 内把 `session_cache` 指向已有文件路径（`file/.env` 不可创建）→ `Err` 含 `.env` 路径；正常目录 → 返回 `session_cache/.env`，内容 `KEY=VALUE\n` 行，`write_ohos_env_file` 读取失败错误含 `.env` |
| 指定设备时所有 hdc 调用带 -t | `ohos_open_plan_uses_device_serial_for_all_hdc_calls` | unit | `ohos_open_command_plan(Some("SERIAL"), "com.example.app", 8080, Path("/tmp/entry-default-signed.hap"), Path("/tmp/.env"), Path("/data/local/tmp/dx"))` 返回 6 条命令，每条前两项均 `["-t","SERIAL"]`，依次含 `rport tcp:8080 tcp:8080`、`shell mkdir -p ...`、`file send .../.env .../.env`、`force-stop`、`install -r .../entry-default-signed.hap`、`aa start -a EntryAbility -b com.example.app`；`device=None` 时每条首项不是 `-t` |
| 热重载推送失败记录 error | `ohos_asset_push_outcome_excludes_failed_asset` | unit | `ohos_asset_push_outcome(Path("a.js"), Err(anyhow!("x")))` == `None`；`Ok(Path("t"))` == `Some(Path("t"))` |
| 缺少 lldb-server 时显式报错 | `ohos_debugger_plan_errors_without_lldb_server` | unit | `ohos_debugger_attach_plan_or_err(..., lldb_server=None, expected=&Path("/sdk/native/llvm/bin/lldb-server"), ...)` → `Err` 含 `lldb-server` 与 `/sdk/native/llvm/bin/lldb-server`，且无计划返回 |
| 应用未运行时显式报错 | `ohos_debugger_plan_rejects_missing_pid` | unit | `parse_ohos_pidof_output("")` → `Err`；`"1 2"`、`"abc"` 均 `Err`；`plan_or_err` 空输出 → `Err` 含 `com.example.app`；`"4321"` → `parse` 得 `4321` |
| 完整计划生成 | `ohos_debugger_plan_contains_fport_and_attach_url` | unit | `device=Some("SERIAL"), pid=4321, server=Path("/sdk/native/llvm/bin/lldb-server"), port=10086, scheme="vscode"`：`setup_commands` 长度 3、每条前缀 `["-t","SERIAL"]`，含 `["file","send","/sdk/native/llvm/bin/lldb-server","/data/local/tmp/dx/lldb-server"]`、`["fport","tcp:10086","tcp:10086"]`；`server_command` 含 `lldb-server platform --server --listen '*:10086'` 且前缀 `-t SERIAL`；`attach_url` 以 `vscode://vadimcn.vscode-lldb/launch/config?{` 开头，包含 `'pid':'4321'`、`platform connect connect://localhost:10086`、`attach --pid 4321` 且无换行 |
| `dx init` 生成完整 OHOS scaffold | `ohos_scaffold_with_explicit_option_generates_full_files` | unit | fixture + `explicit_ohos=true` → Cargo.toml 含 `crate-type` 含 `cdylib`、`mobile = ["dioxus/mobile"]`、5 个 OHOS 依赖、`[build-dependencies].napi-build-ohos`；`src/main.rs` 含 `pub fn App(`；`src/lib.rs` 含 `#[path = "main.rs"]` 与 `with_openharmony_app`；`build.rs` 含 `napi_build_ohos::setup()`；README 含 `dx serve --ohos` |
| 模板缺少 App 时生成明确错误入口 | `ohos_scaffold_without_app_writes_compile_error` | unit | main.rs 无 `fn App` + explicit → `src/lib.rs` 含 `compile_error!` 与 `target_env = "ohos"`；README 仍含 `dx serve --ohos` |
| OHOS 适配幂等 | `ohos_scaffold_is_idempotent` + `scaffold_rewrites_legacy_generated_lib_rs_without_duplicate` | unit | 连续两次适配后 `snapshot_files` 完全相同，README 中 `dx serve --ohos` 计数 1；旧版生成 lib.rs（无标记、含 `with_openharmony_app` 与 `#[path = "main.rs"]`）重写为带标记模板后 `#[ability]` 计数 1、`mod main_app` 计数 1，二次适配字节不变 |
| 未传 --ohos 的普通项目不执行脚手架 | `ohos_scaffold_gate_skips_default_template` | unit | 默认 `SCAFFOLD_CARGO_TOML` fixture、`explicit_ohos=false`（无 OHOS 标记）→ `should_adapt_ohos==false`，`adapt_ohos_scaffold_if_enabled` 返回 false 且 `src/lib.rs`/`build.rs` 不存在 |
| 显式 --ohos 执行完整脚手架 | `ohos_scaffold_explicit_flag_adapts_default_template` | unit | 同 fixture + `explicit_ohos=true` → `should_adapt_ohos==true`，生成 lib.rs/build.rs 与依赖 |
| 已识别为 OHOS 项目时自动执行 | `ohos_scaffold_marker_enables_adaptation` | unit | `is_ohos_project` 对每个标记分别测试：Cargo.toml 含 `target_env = "ohos"` → true；Cargo.toml 含 `openharmony-ability`（本 Scenario 条件）→ true；Dioxus.toml 含 `[ohos]` → true；`src/lib.rs` 含 `with_openharmony_app` → true；`build.rs` 含 `napi_build_ohos` → true；空目录 → false |
| rlib 保留并追加 cdylib | `crate_type_merges_rlib_with_cdylib` | unit | `crate-type=["rlib"]` → `["rlib","cdylib"]` |
| 已含 cdylib 幂等 | `crate_type_existing_cdylib_is_unchanged` | unit | `["cdylib","rlib"]` → 不变，顺序保留 |
| crate-type 缺失时写入 | `crate_type_missing_adds_cdylib` | unit | `[lib]` 无 crate-type → `["cdylib"]`；值为字符串 `"rlib"` → `Err` 含 `crate-type` |
| 用户已有 lib.rs 保留并追加 | `scaffold_preserves_existing_lib_rs_and_appends_entry` | unit | 原 `pub fn helper() {}` 仍在；追加块含 `with_openharmony_app` 与起止标记；标记块外用户行顺序不变；写函数返回 `LibWriteOutcome::Appended` |
| 用户已有 build.rs 保留并追加 | `scaffold_preserves_existing_build_rs_and_appends_setup` | unit | `rerun-if-changed=foo` 仍在；含 `napi_build_ohos::setup()` 且位于 `fn main` 的 `{` 之后，写函数返回 `BuildWriteOutcome::Appended`；无 `fn main` 的 build.rs → `Err` 含 `fn main` 且原内容不变 |
| 重复执行不重复追加 | `scaffold_append_blocks_are_idempotent` | unit | 第二次适配后 lib.rs/build.rs 字节与第一次相同，lib.rs 起止标记计数各 1，build.rs `napi_build_ohos::setup()` 计数 1 |
| 非表子项不 panic | `ensure_child_table_replaces_non_table_without_panic` | unit | `target.'cfg(target_env = "ohos")' = "x"` 后 `ensure_child_table` 返回可用的 `&mut Table`（不 panic）；`toml_edit` 解析结果合法且该子项为 table；顶层 `ensure_table` 对非表同样替换为 table |
| git 依赖包含 rev 且 napi 精确锁定 | `scaffold_pins_ability_rev_and_exact_napi_version` | unit | 无 sibling ability 时 inline 依赖含 `rev = "d723ff89"`（`OHOS_ABILITY_REV`）；`napi-ohos`/`napi-derive-ohos`/`napi-build-ohos` 值为 `=1.2.0` |
| 路径依赖模式不受影响 | `scaffold_path_dependency_omits_ability_rev` | unit | sibling 存在时 `openharmony-ability`/`derive` 为 path 依赖且无 `rev` 键 |
| 其他 tag 的 crash 标记被检出 | `Invoke-SelfTest`（case 跨 tag crash，release-smoke.ps1） | script | `Get-ReleaseLogFindings("I DioxusRunner: first frame 321ms\nE C01500: Fatal signal 11")` 返回 forbiddenHits 含 `Fatal signal`；summary.ok=false |
| 干净日志通过 | `Invoke-SelfTest`（case 干净日志，release-smoke.ps1） | script | forbiddenHits 为空、firstFrameMs=321、ok=true |
| ok=false 退出码为 1 | `Invoke-SelfTest`（case Get-PerfExitCode false，perf-baseline.ps1） | script | `Get-PerfExitCode @{ok=$false}` == 1 |
| ok=true 退出码为 0 | `Invoke-SelfTest`（case Get-PerfExitCode true，perf-baseline.ps1） | script | `Get-PerfExitCode @{ok=$true}` == 0 |
| 加载 env.ps1 设置的环境变量 | `Invoke-SelfTest`（case env.ps1 加载，build-multiarch.ps1） | script | 临时 workspace 的 `scripts/env.ps1` 设置 marker 后 `Invoke-OhosWorkspaceEnv` 使 `$env:DIOXUS_OHOS_TEST_ENV_MARKER == "loaded"`（测试后恢复） |
| 注入 ability 源码目录 | `Invoke-SelfTest`（case ability src 注入，build-multiarch.ps1） | script | 临时 `deps-tauri3/openharmony-ability` 存在且 env 未设 → `$env:DIOXUS_OHOS_ABILITY_SRC` 等于其绝对路径 |
| 用户已设置 ability 源码时保留 | `Invoke-SelfTest`（case 保留已有 ability src，build-multiarch.ps1） | script | 预置 `$env:DIOXUS_OHOS_ABILITY_SRC="CUSTOM"` → 调用后仍为 `"CUSTOM"` |
| 默认 features 为 mobile | `Invoke-SelfTest`（case 默认 features，scan-release-hooks.ps1） | script | 注入 CargoRunner 捕获 args 含连续元素 `--features`, `mobile` |
| 自定义 features 生效 | `Invoke-SelfTest`（case 自定义 features，scan-release-hooks.ps1） | script | `-Features @("mobile","desktop")` 时捕获 args 含 `--features`, `mobile,desktop` |
| 超过基线 105% 判定回归 | `Invoke-SelfTest`（case 基线回归 + baseline 0 回归，measure-size.ps1） | script | baseline hapBytes=1000，current=1051 → comparison.ok=false、exit code=1；baseline=0 且 current=1 → ok=false、exit 1 |
| 恰好 105% 通过 | `Invoke-SelfTest`（case 基线边界 + baseline 0 通过，measure-size.ps1） | script | baseline=1000，current=1050 → ok=true、exit code=0；baseline=0 且 current=0 → ok=true、exit 0；cdylib 同理 |
| 未提供基线不判回归 | `Invoke-SelfTest`（case 无基线 + 缺失 variant，measure-size.ps1） | script | 未传 `-BaselinePath` 或 baseline 缺 variant → comparison.applicable=false、ok=true、exit code=0 |
| markdown 不含硬编码基线文本 | `Invoke-SelfTest`（case 输出无硬编码基线，measure-size.ps1） | script | 生成的 `size-table.md` 不含 `Reference baseline` 与 `33.5 MB`（含/不含基线两分支）；`Read-SizeBaseline` 非法 JSON 抛错 |
| feature 前缀子串不误判 | `Invoke-SelfTest`（case feature 精确匹配，check-tls-matrix.ps1） | script | 仅含 `tungstenite feature "rustls-tls-webpki-roots-extra"` → required `...webpki-roots` 报缺失；forbidden `...webpki-roots` 不报命中 |
| 包名边界精确 | `Invoke-SelfTest`（case 包名边界，check-tls-matrix.ps1） | script | `not-openssl-sys v0.1.0`、`openssl-sys-vendored v0.2.0` 对禁止规格 `openssl-sys v` 均无命中 |
| 版本化包名正常命中 | `Invoke-SelfTest`（case 包命中，check-tls-matrix.ps1） | script | `├── openssl-sys v0.9.104` 命中禁止规格 `openssl-sys v`；`├── openssl-sys v0.9.104 (*)` 同样命中 |
| 各脚本 SelfTest 通过 | 门控任务：`pwsh -NoProfile -File scripts/ohos/<name>.ps1 -SelfTest`（6 个） | script gate | 每个退出码 0，输出 `SelfTest passed: <name>` |
| 补丁二进制保留记录 | 门控任务：检查 `patches/README.md` 文本含 openssl/8MB 保留说明，并运行 `scripts/ohos/validate-patches.ps1`（如存在；否则人工核对 manifest 哈希） | doc + script gate | README 含 `openssl` 与 `8MB`（或 `8 MB`）保留决策文本；`git status patches` 仅 `README.md` 变更 |

### 测试基础设施
- Fixtures：`tempfile::TempDir`（模块级已有依赖）用于 `module.json5`、OHOS 生成目录、签名 profile、脚手架 fixture、多 ABI libs/HAP 目录；现有 `SCAFFOLD_CARGO_TOML`/`SCAFFOLD_MAIN_RS`/`write_scaffold_fixture` 复用并扩展 `explicit_ohos` 参数；`ohos_manifest` 的 `config_with_permissions` 辅助扩展为 `config_with_ohos_and_deep_links`。
- Shared：`build::ohos_project::tests` 提供 `write_module_json5(dir, content)`、`write_project_fixture(root)`（多 ABI libs + 旧 HAP + lockfile）；`build::ohos_deploy::tests` 提供 `hdc_plan(device)` fixture；TLS/大小/冒烟脚本内联字符串 fixture 扩展，不新增外部依赖。
- 外部依赖：不新增 crate；沿用 `tempfile`、`serde_json5`、`serde_json`、`handlebars`、`toml_edit`；脚本仅用 PowerShell 内置命令。

## Task Signals
tags: [cli, ohos, config, template, powershell]
routed_skills: []
