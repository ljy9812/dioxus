# Design — ohos-capability-completion-p7

## Context

Phase 7 目标是补齐 dx 工具链与设备自动化（master roadmap SC1–SC8），不改 OHOS 运行时
能力（p1–p6 已交付），不改 crate 边界/trait 层级，不改签名材料，不新增 runner 用例。

当前代码与脚本事实（探索结论）：

- `packages/cli/src/cli/init.rs`：`Init::init` 直接 `create_dir_all` 后调用
  `cargo_generate::generate`，无目标路径冲突检查；`post_create` 结果被 `_ =` 丢弃；
  `Init` 无 `--dioxus-path`。
- `packages/cli/src/cli/create.rs`：`post_create(path, vcs)` →
  `adapt_ohos_scaffold(path)?`（`[lib] crate-type=["cdylib"]`、`features.mobile`、OHOS
  target 依赖 git `harmony-contrib/openharmony-ability` + napi 1.2 + log、
  `napi-build-ohos` build-dependency、`main.rs` 导出 `pub fn App`、`lib.rs`
  `#[path = "main.rs"]` + `with_openharmony_app`、`build.rs` `napi_build_ohos::setup()`、
  README `dx serve --ohos`）；现有测试仅
  `adapt_ohos_scaffold_adds_required_files_and_dependencies`。
- `packages/cli/src/cli/bundle.rs`：`Bundle::bundle` 在 `into_targets` 后直接
  `AppBuilder::started` 构建；`BundleFormat::Ohos` 落入 `bundles.push(client.root_dir())`；
  `default_package_types(Ohos) = Vec::new()`，`validate_package_types_for_bundle` 对 OHOS
  返回 `false`。
- `packages/cli/src/serve/runner.rs`：`AppServer::new` 在 `target_args.into_targets()` 后
  设置 `use_hotpatch_engine = args.hot_patch` 并创建 `AppBuilder`；无 OHOS hotpatch 校验。
- `packages/cli/src/cli/hotpatch.rs`：`HotpatchTip::run` 选 request 后从 stdin 读取
  `StructuredBuildArtifacts`，再进入 `BuildMode::Thin`。
- `packages/cli/src/serve/mod.rs`：`serve_all` 的
  `ServeUpdate::NewConnection { id, aslr_reference, pid }` 分支当前无日志；`id` 为
  `BuildId`（`BuildId(pub(crate) usize)`）。
- `packages/cli/src/build/builder.rs`：`open_ohos`（1767–1873）通过 spawn task 执行
  `hdc rport` → 写 `.env` → `hdc shell mkdir /data/local/tmp/dx/` → file send `.env` →
  `install -r` → `aa start -a EntryAbility -b <application_id>`；**所有命令均不带 `-t`**
  （沿用默认唯一设备目标）；无 `aa force-stop`，task 失败只返回 `Err` 无固定日志；
  `soft_kill` 对 OHOS 为空操作。
- `packages/cli/src/build/request.rs`：`bundle_identifier()`（3508）先校验平台 override
  （`config.resolved_identifier(platform) -> Option<&str>`）再按 `Ohos` 生成
  `com.example.<executable_name.replace('-', "_").to_lowercase()>`，其他格式
  `com.example.<PascalCase>`；`merge_ohos_signing_configs`（3299）/
  `extract_json_array_span` / `extract_json_array_field` 为私有静态函数，无单测。
- `packages/cli/src/workspace.rs`：`check_dioxus_version_against_cli`（186）用
  `min > dx || max < dx || pre 不一致` 判定；上游 workspace `dioxus` 0.7.10 / CLI 0.7.11
  触发误报；文件无 `mod tests`。
- `packages/cli/src/cli/build.rs`：`into_targets`（102）调用
  `workspace.check_dioxus_version_against_cli()`（build/serve/run/bundle 共用）。
- `scripts/ohos-autotest.ps1`（工作区根，不在 dioxus git 仓库内）：`[string]$Device`
  单设备；默认 HAP 路径
  `<repo>\dioxus\target\dx\example_ohos_runner\debug\ohos\entry\build\default\outputs\default\entry-default-signed.hap`；
  `Set-OhosSigningConfig` 从 `signing/example-ohos-runner/signing-config.json5` 写入生成工程
  （来源只读）；单次 `Invoke-RunnerBuild`；`hdc install -r` 失败时 uninstall 重试一次；
  每轮 `hilog -r`、`aa force-stop`、`aa start`、2s 轮询 `hilog -x | grep DioxusRunner`
  等 `TEST SUMMARY`；失败回收 faultlog；结论制 exit 0/1；`-KeepApp` 控制卸载；解析出的
  summary 当前为 PowerShell 对象 PascalCase 键（`Total`/`Passed`/`Failed`/`Skipped`/
  `DurationMs`）。
- `.github/workflows/main.yml`：上游 CI（`warp-*` runners，Linux 桌面依赖
  `libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev libudev-dev libayatana-appindicator3-dev libxdo-dev libglib2.0-dev`，
  lint 用 Rust 1.94.0，`Swatinem/rust-cache@v2`，`awalsh128/cache-apt-pkgs-action@latest`）；
  无 host 层 fmt/check/clippy/test 矩阵；工作区 `deps-tauri3/{tao,wry,openharmony-ability}`
  是无 `.git` 的 plain snapshot，CI 仅 checkout dioxus 会缺 sibling 路径依赖。
- `notes/manual-tests-ohos.md`：当前章节至“八、Shortcut”，`## 九、统计`
  （T0=15 / T1=15 / 合计 30，对应 runner Manual 14 条），`## 十、执行记录`；§1.2 规定
  新增行对应 runner Manual 用例并含 `src/tests/mod.rs` 登记；§1.4 列章节。

## Goals

- `dx init`（及 `dx new`）生成可直接 `dx build --platform ohos` 的 OHOS 工程；目标路径冲突
  拒绝不覆盖；`--dioxus-path` 接通本地 fork 依赖；提供可重复冒烟脚本。
- `dx serve --platform ohos` HMR 链路有真机可验证的日志标记、重建前停止旧进程、脚本化
  手动验证流程；`--hot-patch` 在 OHOS 明确拒绝且非静默。
- `dx bundle --platform ohos` 在构建前明确失败并给出 HAP 替代命令。
- dx/dioxus 版本兼容判定与上游版本号现状对齐，误报消除且真正不兼容仍错误日志。
- `ohos-autotest.ps1` 支持多设备矩阵、每设备产物/报告、聚合 summary 与失败退出码，签名
  只读复用。
- 新增 host 层 CI 工作流（Ubuntu 矩阵），明确 `deps-tauri3` 物化契约与失败语义，不修改
  上游 CI，不引入设备 job。
- UT 覆盖 CLI 工具链关键分支（scaffold 快照/冲突/`--dioxus-path`、bundle id 推导、签名
  配置合并、版本兼容、bundle 拒绝、hotpatch 拒绝、force-stop/日志标记）。
- 手动归档与 notes 同步更新，风格与 p5/p6 一致，无无关重构。

## Non-Goals

- 不修改 `signing/` 下任何签名材料；不生成/轮换签名。
- 不提交 `.mcp.json`、`.cargo/config.toml`、`.botgate-gate/`；不执行 git commit/push。
- 不修改 OHOS HAP 输出路径/内容、不修改 `merge_ohos_signing_configs` 行为（仅抽纯函数并
  补 UT）、不修改 runner 用例/报告 schema。
- 不新增 hosted CI 设备 job；不把设备脚本塞入 CI；不添加 Windows CI job。
- 不修改 crate 边界、trait 层级、workspace 版本号、依赖版本；不修改 `deps-tauri3` 快照。
- 不实现全新热重载协议；沿用 `/_dioxus` WebSocket、`diff_rsx` 与 `Hotreloading:` 推送。
- 不改 `dx run` 既有强制 `hot_patch=false` 行为；不为 `dx serve` 新增多设备目标选择。

## Decisions

### D1 `dx init` 路径冲突策略与创建流程

- 在 `packages/cli/src/cli/create.rs` 新增
  `pub(crate) fn check_init_path(path: &Path) -> Result<()>`：
  - `path` 不存在 → `Ok(())`（生成阶段会 `create_dir_all`）。
  - 存在且不是目录（文件/符号链接到文件等 `!metadata.is_dir()`）→
    `Err(anyhow!("cannot initialize project at `{}`: path exists and is not a directory", path.display()))`。
  - 存在且是目录：`std::fs::read_dir`，收集 `file_name`（`to_string_lossy`）中不属于
    `INIT_ALLOWED_VCS_ENTRIES = [".git", ".hg", ".svn", ".jj"]` 的条目；为空 → `Ok(())`；
    否则排序后
    `Err(anyhow!("cannot initialize project at `{}`: directory is not empty; conflicting entries: {}", path.display(), entries.join(", ")))`。
  - 读取目录失败（权限等）直接传播错误，不吞掉。
- 不新增 `--force` 字段；`Init` 结构体保持无强制覆盖选项。
- `Init::init` 顺序固定：解析 `--dioxus-path` 并校验（D2）→ `check_init_path` →（若
  `template.is_none()`）连通性检查/模板解析 → `create_dir_all` → `cargo_generate::generate`
  → `post_create(&path, &vcs, &ohos_options)?`。冲突检查必须发生在任何模板解析、联网与写文件
  之前；错误不再被 `_ =` 丢弃。
- `Create::create`（`dx new`）：保持既有 `check_path`（拒绝任何已存在路径）语义，增加
  `--dioxus-path` 校验最前执行；`post_create(&path, &vcs, &ohos_options)?` 传播错误。
- 错误文案只断言“包含冲突条目”，不要求全句精确快照（UT 断言子串与排序列表）。

### D2 `--dioxus-path` 与本地 fork 依赖接线

- `Init` 与 `Create` 均新增：
  ```rust
  /// Path to a local `dioxus` crate (must be a Cargo package named `dioxus`).
  /// Rewrites the generated project's dioxus dependency to a path dependency.
  #[clap(long)]
  pub dioxus_path: Option<PathBuf>,
  ```
- 纯/文件帮助函数（`create.rs`；跨模块使用的沿用 `pub(crate)`，其余私有）：
  ```rust
  pub(crate) fn resolve_dioxus_path(input: &Path) -> Result<PathBuf>;
  // dunce::canonicalize → 校验 is_dir → 读 Cargo.toml → toml_edit Document →
  // document["package"]["name"].as_str() == Some("dioxus")；失败信息必须同时包含
  // "--dioxus-path" 与 `package.name = "dioxus"`，且发生在目标目录创建之前。

  #[derive(Default, Clone, Debug)]
  pub(crate) struct OhosScaffoldOptions {
      pub dioxus_path: Option<PathBuf>, // 已 canonicalize
  }

  #[derive(Clone, Debug)]
  struct AbilityCrates {
      ability: PathBuf, // .../openharmony-ability/crates/ability
      derive: PathBuf,  // .../openharmony-ability/crates/derive
  }

  fn find_sibling_ability_crates(dioxus_path: &Path) -> Option<AbilityCrates>;
  // 沿 dioxus_path 的祖先（含自身）逐级查找
  // <ancestor>/deps-tauri3/openharmony-ability/crates/{ability,derive}/Cargo.toml；
  // 两个 Cargo.toml 都存在才返回 Some，否则 None。

  fn toml_path_string(path: &Path) -> String; // to_string_lossy().replace('\\', "/")
  fn rewrite_dioxus_dependency(doc: &mut DocumentMut, dioxus_path: &Path);
  ```
  使用 `dunce::canonicalize` 避免 Windows `\\?\` 前缀写入 Cargo.toml；写入 TOML 的路径统一
  通过 `toml_path_string` 保持跨平台确定性。
- 依赖改写（`update_ohos_cargo_toml` 扩展）：
  - `[dependencies].dioxus` 存在：保留 inline table（或把 string 依赖转成 inline table）中除
    `version` 外的键（含 `features`、`default-features`），写入 `path = "<toml_path_string>"`；
    不写 `version`。
  - 不存在：插入 `dioxus = { path = "<...>" }`。
  - 未传 `--dioxus-path` 时不触碰 `dioxus` 依赖（保持模板原值）。
- OHOS target 依赖（既有 `upsert_inline_dep` 调用处）：
  - `options.dioxus_path` 为 `Some(p)` 且 `find_sibling_ability_crates(p)` 为 `Some(crates)`：
    `openharmony-ability = { path = "<crates/ability>" }`、
    `openharmony-ability-derive = { path = "<crates/derive>" }`（无 `git`/`branch` 字段）。
  - 否则保持现行为：`git = OHOS_ABILITY_REPO`（`https://github.com/harmony-contrib/openharmony-ability.git`）。
  - `napi-ohos`、`napi-derive-ohos`、`log`、`napi-build-ohos` 不变。
- scaffold 函数组织（均在 `create.rs` 内）：
  ```rust
  fn adapt_ohos_scaffold(path: &Path) -> Result<()>; // 保留：委托默认 options，供既有测试/默认路径
  fn adapt_ohos_scaffold_with_options(path: &Path, options: &OhosScaffoldOptions) -> Result<()>;
  pub(crate) fn post_create(path: &Path, vcs: &Vcs, ohos: &OhosScaffoldOptions) -> Result<()>;
  ```
  `adapt_ohos_scaffold_with_options` 依次调用现有
  `update_ohos_cargo_toml`（带 options）、`update_ohos_main_rs`、`write_ohos_lib_rs`、
  `write_ohos_build_rs`、`append_ohos_readme`；保持幂等与缺 App 写 `compile_error!` 行为。
- `dx build --platform ohos` 对该工程会因 package 定义了 `mobile` feature 自动启用
  `dioxus/mobile`；OHOS target 依赖指向本地 `deps-tauri3` path 时要求本机
  `DIOXUS_OHOS_ABILITY_SRC` 仍指向 `.../deps-tauri3/openharmony-ability`（由 `env.ps1` 设置），
  冒烟脚本检查该前置。

### D3 `scripts/ohos-init-smoke.ps1`

- 位置：`<workspace>/scripts/ohos-init-smoke.ps1`（不在 dioxus git 仓库内）。
- 参数：`-DioxusPath`（默认 `<repo>\dioxus\packages\dioxus`）、`-OutDir`（默认
  `<repo>\ohos-autotest\<timestamp>-init-smoke`）、`-Dx`（默认 `<repo>\dioxus\target\debug\dx.exe`
  后回退 PATH，同 autotest）、`-Keep`（保留生成工程）。
- 流程：
  1. dot-source `scripts/env.ps1`；解析 `dx`；校验 `DioxusPath` 与
     `DIOXUS_OHOS_ABILITY_SRC`/SDK 环境；缺失时记录 `prereq` 失败并 exit 1（不 skip）。
  2. 在 `$OutDir\template\` 写固定内容的本地最小 cargo-generate 模板：
     `Cargo.toml` 含 `[package] name = "{{project-name}}"`、`edition = "2021"`、
     `[dependencies] dioxus = { version = "0.7.0", features = ["launch"] }`；
     `src/main.rs` 含 `use dioxus::prelude::*; fn App() -> Element { rsx! { h1 { "smoke" } } }`。
  3. 执行 `dx init --template <template> --dioxus-path <DioxusPath> --yes --vcs none <OutDir>\app`
     （不传 `--force`），断言 exit 0 且生成文件含：`Cargo.toml` 的 `dioxus` 依赖
     `path == toml_path_string(<canonical DioxusPath>)`、`features == ["launch"]`、无
     `version`，以及 `napi-build-ohos`、`crate-type = ["cdylib"]`、`features.mobile`；
     `src/main.rs` `pub fn App(`；`src/lib.rs` `#[path = "main.rs"]` 与
     `with_openharmony_app`；`build.rs` `napi_build_ohos::setup()`。
  4. 记录 `Cargo.toml` 等已生成文件哈希；再次执行同一 `dx init` 命令（脚本仍传 `--yes`
     以避免交互）；断言 exit != 0、输出含 `conflicting entries` 与 `Cargo.toml`，且文件
     哈希不变。
  5. 在生成的 `app` 目录执行 `dx build --platform ohos`，断言 exit 0 且存在
     `target/dx/<crate>/debug/ohos/entry/build/default/outputs/default/entry-default-signed.hap`
     或 `entry-default-unsigned.hap`；记录命中路径 `hapPath`。
  6. 写 `$OutDir\smoke.log`（所有命令输出）与 `$OutDir\summary.json`：
     `{ generated, conflictRejected, filesUnchanged, hapBuilt, hapPath, result, log }`；
     检查函数：`New-SmokeTemplate`、`Invoke-DxInit`、`Assert-ScaffoldFiles`、
     `Assert-HapProduced`。全部通过 `result="passed"` exit 0；任一失败 `result="failed"`、
     记录阶段与日志路径，exit 1；`finally` 保留日志、按 `-Keep` 清理工程。

### D4 OHOS serve HMR 链路、启动卫生与日志

- 不改变 HMR 协议与 `handle_file_change` 分流（RSX-only 变更 `diff_rsx` → `Hotreloading:` +
  `send_hotreload`；非 RSX 修改 `diff_rsx == None` → `needs_full_rebuild` →
  `BuildMode::Base { run: true }`）。
- `packages/cli/src/build/builder.rs`（helper 同模块私有，`mod tests` 可访问）：
  ```rust
  fn ohos_force_stop_args(application_id: &str) -> Vec<String>;
  // vec!["shell", "aa", "force-stop", application_id]（不含 -t；与 open_ohos 现有命令一致）

  fn ohos_launched_log(application_id: &str) -> String;
  // format!("OpenHarmony app launched: {application_id}")

  fn ohos_launch_failed_log(application_id: &str, error: &str) -> String;
  // format!("Failed to launch OpenHarmony app ({application_id}): {error}")
  ```
  `open_ohos` 的 spawn task 内：
  1. 保持 `hdc rport`、`.env` 写入、`hdc shell mkdir /data/local/tmp/dx/`、`file send .env`；
  2. 安装前执行 `hdc shell aa force-stop <application_id>`（`Command::new(&hdc).args(
     ohos_force_stop_args(&application_id))`，与 `mkdir`/`install`/`aa start` 一样不带
     `-t`，沿用现有默认设备目标），失败仅 `tracing::debug!` 记录并继续（应用未运行属正常）；
  3. `install -r`、`aa start -a EntryAbility -b <application_id>`；
  4. 将现有流程包入内部 `async { ... }` 得到 `Result<()>`：`Ok(())` 时
     `tracing::info!("{}", ohos_launched_log(&application_id))`，`Err(err)` 时
     `tracing::error!("{}", ohos_launch_failed_log(&application_id, &err.to_string()))`
     并返回该 `Err`（task 失败可见，不改变 `spawn_handle` 消费方式）。
  - `soft_kill` 的 OHOS 空操作保持不变；重建后由新一次 `open` 的 force-stop 停止旧实例。
  - 多设备目标选择不在本 phase：`open_ohos` 与既有命令一样作用于默认设备，force-stop
    与 install/start 使用同一隐式目标，不会落到不同设备；设备自动化多设备仅用于
    `ohos-autotest.ps1`（D9）。
- `packages/cli/src/serve/mod.rs`：`ServeUpdate::NewConnection { id, aslr_reference, pid }`
  分支增加（`BuildId` 无 tracing `Value` 实现，使用格式化而非简写字段）：
  `tracing::info!("Devtools client connected: id={}, pid={:?}", id.0, pid);`
  固定前缀 `Devtools client connected` 供脚本 grep。`pub(crate) use runner::*` 保持
  `validate_hotpatch_support` 在 `crate::serve` 可见。
- 文档明确 HMR 仅 debug + `devtools` feature（默认启用）生效；release 不连接
  `/_dioxus` 热重载（`connect_hotreload` cfg 约束），写入 `notes/ohos-setup.md` 与 manual
  Toolchain 备注。

### D5 `--hot-patch` 在 OHOS 明确拒绝

- `packages/cli/src/serve/runner.rs` 新增：
  ```rust
  pub(crate) const HOTPATCH_UNSUPPORTED_OHOS: &str =
      "Hot-patching (--hot-patch) is not supported for the OpenHarmony target. \
Remove --hot-patch; dx serve --platform ohos uses full rebuilds with hot reload.";

  pub(crate) fn validate_hotpatch_support(bundle: BundleFormat, enabled: bool) -> Result<()> {
      if enabled && bundle == BundleFormat::Ohos {
          anyhow::bail!(HOTPATCH_UNSUPPORTED_OHOS);
      }
      Ok(())
  }
  ```
- 调用点：
  - `AppServer::new`：在 `let use_hotpatch_engine = args.hot_patch;`（runner.rs:171）之后、
    `AppBuilder::new`（173）与任何 `build.start_simulators`/构建/安装之前：
    `validate_hotpatch_support(client.bundle, use_hotpatch_engine)?;`
    若 `server` 存在同样调用 `validate_hotpatch_support(server.bundle, use_hotpatch_engine)?;`。
  - `HotpatchTip::run`（`packages/cli/src/cli/hotpatch.rs`）：在选出 `request` 之后、读取
    stdin 之前调用 `crate::serve::validate_hotpatch_support(request.bundle, true)?;`。
  - `dx run` 强制 `hot_patch=false`：校验直接通过，无额外分支。
- 非 OHOS `enabled=true`、OHOS `enabled=false` 返回 `Ok(())`。

### D6 `scripts/ohos-serve-hmr-smoke.ps1`

- 参数：`-Device`（可选；默认自动选择单设备，逻辑同 D9 的未指定行为）、`-OutDir`（默认
  `<repo>\ohos-autotest\<timestamp>-hmr-smoke`）、`-TimeoutSec`（默认 180，每阶段）、
  `-KeepApp`、`-Dx`、`-SigningDir`（默认 `<repo>\signing\example-ohos-runner`）。
- 前置与签名（只读复用，不改签名目录任何文件）：
  1. dot-source `env.ps1` 与 `ohos-signing.ps1`；解析设备与 `dx`；
  2. 先 `dx build --platform ohos --package example-ohos-runner` 生成 `target/dx/example_ohos_runner/debug/ohos`，
     调用 `Set-OhosSigningConfig -ProfilePath ...\build-profile.json5 -SigningConfigPath $SigningConfig`；
     若未产 `entry-default-signed.hap`，再 build 一次（与 autotest 的签名预置流程一致）；
     断言 signed HAP 存在，否则记失败 exit 1。`dx serve` 的全量重建通过
     `merge_ohos_signing_configs` 保留该 signingConfigs。
- 运行与探针：
  1. 设置 `NO_COLOR=1`、`CLICOLOR=0`，以重定向 stdout/stderr 到 `$OutDir\serve.log` 的方式
     启动 `dx serve --platform ohos --package example-ohos-runner --interactive false --open false`
     （非 TUI 行式日志；子进程句柄保存于 `$serveProcess`）；同时记录 `home.rs`
     （`examples/ohos/example-ohos-runner/src/views/home.rs`）原始字节备份到
     `$OutDir\home.rs.bak`。
  2. Stage 0（首次启动/连接）：轮询 `serve.log` 至出现
     `OpenHarmony app launched` 且 `Devtools client connected`（每阶段 `-TimeoutSec`）；
     记录基线 `launchedCount`/`connectedCount`。
  3. Stage 1（RSX 热重载）：把 `home.rs` 中 `h1 { "example-ohos-runner" }` 文本替换为
     `h1 { "example-ohos-runner-hmr" }` 并写回；轮询日志至出现 `Hotreloading:` 且行内含
     `home.rs`；等待 1 (s) 后断言 `launchedCount` 与 `connectedCount` 均等于基线（未重装/
     未重启）；`rsxHotReload = $true`。页面文本的目视确认由人工执行并写入 manual notes
     （脚本 summary 记 `visualRsx = "pending-manual"`，不自动记为 PASS）。
  4. Stage 2（非 RSX 全量重建）：在 `home.rs` 末尾追加
     `#[allow(dead_code)] const HMR_REBUILD_PROBE: &str = "<timestamp>";` 并写回；轮询至
     `launchedCount >= baselineLaunched + 1` 且 `connectedCount >= baselineConnected + 1`
     （同时保留重建日志），`fullRebuild = $true`。
  5. 写出 `$OutDir\summary.json`：`{ date, device, rsxHotReload, fullRebuild, launchedCount,
     connectedCount, visualRsx, visualRebuild, result, log, artifactsDir }`；日志计数函数
     `Get-LogCount`、`Wait-LogContains`、`Restore-Backup`、`Write-HmrSummary`。
  6. `finally`：先停止 `$serveProcess`（含子进程树），再恢复 `home.rs` 原始字节（避免
     恢复动作在 serve 存活时又触发重建），按 `-KeepApp` 卸载/保留应用；无论成功失败均写
     summary 与日志。所有断言通过 exit 0，任一超时/断言失败 exit 1 并保留 `serve.log`。

### D7 `dx bundle` OHOS 明确拒绝

- `packages/cli/src/cli/bundle.rs` 新增模块内私有自由函数/常量：
  ```rust
  const BUNDLE_UNSUPPORTED_OHOS: &str =
      "`dx bundle` does not support OpenHarmony. HAP is built by `dx build --platform ohos`; \
the signed artifact is target/dx/<app>/debug/ohos/entry/build/default/outputs/default/entry-default-signed.hap.";

  fn ensure_bundle_supported(bundle: BundleFormat) -> Result<()> {
      if bundle == BundleFormat::Ohos {
          anyhow::bail!(BUNDLE_UNSUPPORTED_OHOS);
      }
      Ok(())
  }
  ```
- `Bundle::bundle`：`let BuildTargets { client, server } = self.args.into_targets().await?;`
  之后、`AppBuilder::started` 之前：
  ```rust
  ensure_bundle_supported(client.bundle)?;
  if let Some(server) = server.as_ref() {
      ensure_bundle_supported(server.bundle)?;
  }
  ```
  因而无论 `--package-types` 是否传入、在任何编译/输出目录创建前失败。保持
  `default_package_types(Ohos) = Vec::new()` 与
  `validate_package_types_for_bundle` 对 OHOS 返回 `Err` 不变；非 OHOS 流程完全不变。

### D8 dx / dioxus 版本兼容判定

- `packages/cli/src/workspace.rs` 新增 crate 内函数（不依赖 `Workspace`，便于 UT）：
  ```rust
  pub(crate) fn dioxus_version_is_compatible(dx: &Version, dioxus: &Version) -> bool {
      dx.major == dioxus.major
          && dx.minor == dioxus.minor
          && dioxus <= dx
          && dioxus.pre == dx.pre
  }

  pub(crate) fn dioxus_versions_are_compatible(dx: &Version, dioxus: &[Version]) -> bool {
      dioxus.iter().all(|v| dioxus_version_is_compatible(dx, v))
  }
  ```
  （`semver::Version` 的 `Ord` 对同 major.minor 且 prerelease 相同的情况按 patch 排序；空列表
  `all` 为 `true`）。
- `check_dioxus_version_against_cli`：
  - 可保留 `dioxus_versions.is_empty()` 早退；
  - 判定改为 `if !dioxus_versions_are_compatible(&dx_semver, &dioxus_versions)`，失败仍用现有
    `tracing::error!` 文案（含 `🚫dx and dioxus versions are incompatible!`、`dx version: {
    dx_semver}`、`dioxus versions: [...]`）不降级、不静默；
  - 成功时无日志（保持 trace 可保留）。
- 版本号不改：workspace `dioxus` 0.7.10、`dioxus-cli` 0.7.11 保持上游；策略与依据写入
  `notes/dioxus-ohos-implementation.md`（同 major.minor、dioxus ≤ dx、prerelease 一致、
  不兼容必须 error、不强行对齐版本号的取舍）。

### D9 `ohos-autotest.ps1` 多设备矩阵

- 参数修改：`[string[]]$Device`；新增 `[switch]$AllDevices`；其余参数保持
  （`Filter/NoBuild/NoInstall/KeepApp/TimeoutSec/OutDir/BundleName/AbilityName/SigningDir/Dx`）。
  `-Device A,B` 在 PowerShell 为单字符串时按逗号拆分。
- 新增纯/辅助函数：
  ```powershell
  function Get-ConnectedDevices                                   # hdc list targets，过滤空与 "[" 行（沿用现有）
  function Resolve-TargetDevices($DeviceList, [switch]$AllDevices, $Connected)
  # 规则：$AllDevices 与显式 $DeviceList 同时非空 → throw/exit 1 参数冲突；
  # 显式：拆分逗号、Trim、去重保序；逐个校验存在于 $Connected，否则错误列出请求与已连接并 exit 1；
  # 无参数：0 → 报错 exit 1；1 → 该设备；>1 → 取首个 + Write-Warn2 提示用 -Device/-AllDevices；
  # -AllDevices：0 → 报错 exit 1；否则全部（保持 hdc 返回顺序去重）。
  function Get-DeviceDirName([string]$Serial)                     # 将 [^A-Za-z0-9._-] 替换为 "_"
  function Invoke-DeviceRun($Serial, $Hap, $BundleName, $AbilityName, $TimeoutSec, $DeviceOutDir, [switch]$KeepApp)
  function Write-MatrixSummary($OutDir, $BundleName, $Results)
  ```
- 每设备结果判定（`Invoke-DeviceRun` 返回对象的 `result`/`exitCode`）：
  - `passed` / `exitCode=0`：解析到 `TEST SUMMARY` 且 `failed == 0` 且未超时；
  - `timeout` / `exitCode=1`：等待 `TEST SUMMARY` 达到 `-TimeoutSec` 仍未见（安装/启动
    失败不归入 timeout，按 failed 处理）；
  - `failed` / `exitCode=1`：安装失败（含 uninstall+重试后失败）、`aa start` 失败、报告
    回收/解析失败导致无有效 summary、解析到 `failed > 0`，或其他未捕获异常。
- summary 对象键名固定在 `Invoke-DeviceRun` 内构造（不直接序列化 PascalCase 解析对象）：
  `summary = [pscustomobject]@{ total = ...; passed = ...; failed = ...; skipped = ...;
  durationMs = ... }`（与 spec 的小写/camelCase 一致）；无有效 summary 时为 `$null`。
- 流程重构：
  1. 解析 `$devices = Resolve-TargetDevices ...`（在任何构建之前；未知设备/冲突尽早失败）。
  2. 构建阶段保持单次：签名预置/`Invoke-RunnerBuild`/unsigned 重试一次逻辑不变，矩阵复用
     同一 signed HAP；`$SigningDir` 只作为
     `Set-OhosSigningConfig -SigningConfigPath $SigningConfig` 的只读输入，脚本不写
     `$SigningDir`。
  3. 对每个 `$serial`：`$deviceOutDir = if ($devices.Count -eq 1) { $OutDir } else {
     Join-Path $OutDir (Get-DeviceDirName $serial) }`，调用 `Invoke-DeviceRun`；所有 `hdc`
     命令显式带 `-t $serial`（`install`、`uninstall`、`shell hilog`、`shell aa force-stop`、
     `shell aa start`、`shell mkdir`、`file send`/`file recv`、`shell ls`/`rm` 等）。
  4. `Invoke-DeviceRun` 在 `try/catch` 内完成：安装（失败 uninstall + 重试一次）、`hilog -r`、
     `aa force-stop`、`aa start`、2s 轮询 `hilog -x` 找 `DioxusRunner`/`TEST SUMMARY`、记录
     `OHOS_AUTOTEST report_dir=(\S+)`、回收 `test-report.json`/`test-report.ndjson`（候选
     `/data/storage/el2/base` 与 `/data/app/el2/{100,0}/base/<bundle>`）、解析
     `total=... passed=... failed=... skipped=... duration=...ms`、失败回收最新
     `jscrash`/`cppcrash`/`appfreeze` faultlog 到 `$deviceOutDir\faultlog`、按 `-KeepApp`
     卸载；异常/超时被捕获为该设备结果 `failed`/`timeout`，不终止其他设备。
  5. 结果对象字段：`serial`、`result`（`passed`/`failed`/`timeout`）、`exitCode`（0/1）、
     `artifactsDir`、`summary`（上述小写键对象或 `$null`）、`faultlog`（路径或 `$null`）、
     `error`。
  6. `Write-MatrixSummary` 写 `$OutDir\summary.json`：
     `{ generatedAt, bundle, devices: [ { serial, result, exitCode, artifactsDir, summary,
     faultlog } ] }`；单设备也写（`devices` 长度 1，`artifactsDir = $OutDir`），多设备产物
     位于 `<OutDir>\<sanitized serial>\`。
  7. 最终 exit：所有设备 `result == "passed"` → 0；否则 1（跑完全部设备后退出）。
  8. 单设备路径平铺保持兼容（既有归档路径不变）；多设备隔离。
- 文档 `notes/ohos-setup.md` 新增“设备自动化与 Gate 2”小节：多设备示例
  （`-Device A,B`、`-AllDevices`）、产物目录/summary 字段/退出码、签名只读复用、Gate 2
  手动触发与 hosted CI 无设备 job 的约定。sh 脚本不在 dioxus git 仓库内（工作区 `scripts/`）。

### D10 CI host 工作流与 `deps-tauri3` 物化

- 新增 `dioxus/.github/workflows/ohos-host.yml`（不修改 `main.yml`/`merge.yml`/`publish.yml`）：
  - 触发：
    ```yaml
    on:
      push:
        branches: [main, "gate/**", "ours/**"]
      pull_request:
      workflow_dispatch:
    permissions:
      contents: read
    concurrency:
      group: ohos-host-${{ github.ref }}
      cancel-in-progress: true
    ```
  - `jobs.host`：`runs-on: ubuntu-latest`，`strategy.fail-fast: false`，
    `matrix.check: [fmt, check, clippy, test]`，`timeout-minutes: 45`。
  - 步骤：
    1. `actions/checkout@v5` with `path: ws/dioxus`（只 checkout 本仓库）。
    2. **Materialize sibling deps**（bash）：
       - 若 `vars.OHOS_DEPS_REPO` 非空：`git clone --depth 1` 到 `ws/deps-tauri3`；若
         `vars.OHOS_DEPS_REF` 非空则 fetch/checkout 该 ref（支持分支、tag 与 commit SHA）。
       - 否则若 `vars.OHOS_DEPS_ARCHIVE_URL` 非空：`curl -fsSL` 下载 tar.gz 并解压到
         `ws/deps-tauri3`（归档顶层必须直接包含 `tao/`、`wry/`、`openharmony-ability/`）。
       - 否则 `echo "::error::..."` 并 `exit 1`，说明需设置 `vars.OHOS_DEPS_REPO`（+可选
         `vars.OHOS_DEPS_REF`）或 `vars.OHOS_DEPS_ARCHIVE_URL` 并发布 pinned 快照。
       - 校验 `ws/deps-tauri3/tao/Cargo.toml`、
         `ws/deps-tauri3/wry/Cargo.toml`、
         `ws/deps-tauri3/openharmony-ability/crates/ability/Cargo.toml`、
         `ws/deps-tauri3/openharmony-ability/crates/derive/Cargo.toml`；缺失逐项
         `::error::missing ...` 并 `exit 1`（不 skip）。
    3. Linux 依赖：`awalsh128/cache-apt-pkgs-action@latest`，packages 与上游 lint 一致：
       `libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev libudev-dev libayatana-appindicator3-dev libxdo-dev libglib2.0-dev`
       （`version: ohos-host-1.0`），仅 Ubuntu。
    4. `dtolnay/rust-toolchain@1.94.0` + `components: rustfmt, clippy`。
    5. `Swatinem/rust-cache@v2`：`workspaces: ws/dioxus -> target`，`key: ohos-host-${{ matrix.check }}`，
       `cache-all-crates: "true"`，`cache-workspace-crates: "true"`（默认 GitHub cache provider，不用
       warpbuild）。
    6. 命令（`working-directory: ws/dioxus`，按 `matrix.check` switch）：
       - `fmt`: `cargo fmt --all -- --check`
       - `check`:
         `cargo check -p dioxus-cli --bin dx`；
         `cargo check -p example-ohos-runner`；
         `cargo check -p example-ohos-runner --features mobile`；
         `cargo check -p example-ohos-runner --features desktop`；
         `cargo check -p example-ohos-runner --features autotest`；
         `cargo check -p dioxus --features desktop`
       - `clippy`:
         `cargo clippy -p dioxus-cli --all-targets -- -D warnings`；
         `cargo clippy -p example-ohos-runner --features "mobile autotest" -- -D warnings`
       - `test`:
         `cargo test -p dioxus-cli --bin dx`；
         `cargo test -p dioxus-desktop --lib`
  - 工作流不含 `hdc`、OHOS SDK、`DIOXUS_OHOS_ABILITY_SRC` 或任何设备/模拟器步骤；不引用
    `.botgate-gate/`。
- Ubuntu-only 决策：host 代码路径平台无关；OHOS SDK/设备仅在开发机 Windows；Windows
  host 检查由本地 `scripts/host-check.ps1`（runner default/mobile/desktop/autotest +
  `dioxus --features desktop`）与本地 bot-gate 覆盖。`ohos-host.yml` 是远程可复现镜像，
  不取代本地 bot-gate，也不取代设备 Gate 2。`.botgate-gate/` 不提交。
- `notes/ohos-setup.md` 记录：CI 前置（发布 companion 仓库/归档，在仓库 Settings → Variables
  配置 `OHOS_DEPS_REPO`/`OHOS_DEPS_REF` 或 `OHOS_DEPS_ARCHIVE_URL`；deps-tauri3 布局与
  pinned 修订 tao `ff4bd4ea` / wry `22b3af7` / ability `a91be16b`）、Ubuntu-only 理由、各
  matrix 命令范围、本地 host-check/bot-gate 与 Gate 2 的关系。

### D11 手动归档 `notes/manual-tests-ohos.md`

- 在“八、Shortcut”之后插入 `## 九、Toolchain（dx 工具链与设备自动化）手动用例`，沿用 §1.1
  9 列模板；现有 `## 九、统计` → `## 十、统计`，`## 十、执行记录` → `## 十一、执行记录`；
  §1.4 追加 `九、Toolchain（dx 工具链与设备自动化）手动用例` 并把统计/执行记录说明改为
  第十/十一节。§1.2 增加例外说明：Toolchain 6 行对应脚本化 CLI/工具链用例（可由
  `scripts/ohos-init-smoke.ps1`、`scripts/ohos-serve-hmr-smoke.ps1` 或直接 CLI 命令复核），
  不新增 runner Manual id、不进入 runner `src/tests/mod.rs` 登记。
- 6 行（T0=3 / T1=3）：
  | ID | 级别 | 步骤/判据摘要 |
  |---|---|---|
  | `toolchain.init_scaffold` | T0 | 运行 `scripts/ohos-init-smoke.ps1`：init 生成 scaffold、复跑冲突拒绝且文件未变、`dx build --platform ohos` 产出 `entry-default-signed.hap` 或 `entry-default-unsigned.hap`；summary `result=passed` |
  | `toolchain.hmr_rsx` | T0 | `scripts/ohos-serve-hmr-smoke.ps1` Stage 1；日志出现 `Hotreloading:` 且 `home.rs`，`OpenHarmony app launched`/`Devtools client connected` 计数不增；人工目视页面文本更新并记录结果 |
  | `toolchain.hmr_rebuild` | T0 | 脚本 Stage 2；非 RSX Rust 修改后 `launchedCount` 与 `connectedCount` 各增 1，设备运行新构建；人工目视新内容 |
  | `toolchain.hotpatch_rejected` | T1 | `dx serve --platform ohos --hot-patch` 与 `dx tools hotpatch`（OHOS）均在构建前失败，错误含 `Hot-patching (--hot-patch) is not supported for the OpenHarmony target` |
  | `toolchain.bundle_error` | T1 | `dx bundle --platform ohos`（含显式 `--package-types`）构建前失败，错误含 `dx bundle`、`does not support OpenHarmony`、`dx build --platform ohos`、`entry-default-signed.hap`，无 bundle 输出目录 |
  | `toolchain.version_compat` | T1 | workspace 0.7.10 / dx 0.7.11 下 `dx build/serve` 不出现 `dx and dioxus versions are incompatible`；版本策略见 `notes/dioxus-ohos-implementation.md` |
- 统计表追加 `| Toolchain | 3 | 3 | **6** |`，合计行改为
  `| **合计** | **18** | **18** | **36** |`；统计口径说明更新为“共 36 行：既有 30 行对应
  runner Manual 14 条；Toolchain 6 行对应脚本化 CLI/工具链用例，不新增 runner Manual id”。
- 执行记录在执行后由实现/验证阶段追加 P7 行（日期、设备、脚本 summary/目视结果或豁免
  原因）；本设计阶段不预填 PASS。

### D12 文件粒度、UT 清单与纯函数抽取

| 文件 | 改动 |
|---|---|
| `packages/cli/src/cli/init.rs` | `Init.dioxus_path`；先校验路径/冲突再创建；`post_create(..., options)?`；错误传播 |
| `packages/cli/src/cli/create.rs` | `Create.dioxus_path`；`check_init_path`、`resolve_dioxus_path`、`find_sibling_ability_crates`、`OhosScaffoldOptions`、`adapt_ohos_scaffold_with_options`、`rewrite_dioxus_dependency`、带 options 的 `update_ohos_cargo_toml`/`post_create`；UT |
| `packages/cli/src/cli/bundle.rs` | `BUNDLE_UNSUPPORTED_OHOS`、`ensure_bundle_supported`、`bundle()` 构建前调用；UT |
| `packages/cli/src/cli/hotpatch.rs` | 选 request 后、stdin 前调用 `validate_hotpatch_support` |
| `packages/cli/src/workspace.rs` | `dioxus_version_is_compatible`/`dioxus_versions_are_compatible`、`check_...` 改用；`mod tests` |
| `packages/cli/src/serve/runner.rs` | `HOTPATCH_UNSUPPORTED_OHOS`、`validate_hotpatch_support`、`AppServer::new` 调用（client+server）；`mod tests` |
| `packages/cli/src/serve/mod.rs` | `NewConnection` arm `Devtools client connected` info 日志 |
| `packages/cli/src/build/builder.rs` | `ohos_force_stop_args`、`ohos_launched_log`、`ohos_launch_failed_log`；`open_ohos` force-stop 与日志/错误传播；UT |
| `packages/cli/src/build/request.rs` | `resolve_bundle_identifier` 纯函数抽取（重写 `bundle_identifier`）；`mod tests` 增加 bundle id 与 `merge_ohos_signing_configs` UT（行为不变） |
| `.github/workflows/ohos-host.yml` | 新增（D10） |
| `../scripts/ohos-init-smoke.ps1` | 新增（D3；工作区根，不在 dioxus git 仓库） |
| `../scripts/ohos-serve-hmr-smoke.ps1` | 新增（D6） |
| `../scripts/ohos-autotest.ps1` | 多设备矩阵（D9） |
| `../notes/manual-tests-ohos.md` | Toolchain 6 行 + 重排统计/执行记录 + §1.2 例外 + §1.4 |
| `../notes/ohos-setup.md` | 设备自动化、CI 前置/变量、Ubuntu-only、Gate 2、签名复用 |
| `../notes/dioxus-ohos-implementation.md` | 版本兼容策略与 p7 决策摘要 |

`request.rs` 抽取约束（不改变行为）：

- `bundle_identifier()` 改为：
  ```rust
  fn valid_bundle_identifier(identifier: &str) -> bool;
  // 含 '.'、不以 '.' 开头/结尾、不含 ".."

  fn resolve_bundle_identifier(
      override_id: Option<&str>,
      bundle: BundleFormat,
      executable_name: &str,
  ) -> String;
  // 有效 override 原样返回；无效 override 按现有 tracing::error! 文案记录后落默认；
  // Ohos → format!("com.example.{}", executable_name.replace('-', "_").to_lowercase())
  // 其他 → format!("com.example.{}", executable_name.to_case(Case::Pascal))
  ```
  `bundle_identifier()` 仅把 `self.config.resolved_identifier(platform)`（实际返回
  `Option<&str>`）直接传给 `resolve_bundle_identifier(..., self.bundle, &self.executable_name())`，
  无需额外拷贝；`ohos_module_name()` 保留（其它模板使用），默认 OHOS 分支保持与原来等价
  的字符串。
- `merge_ohos_signing_configs`/`extract_json_array_span`/`extract_json_array_field` 不改逻辑，
  仅由 `mod tests` 直接调用。

## Risks and Trade-offs

- [Risk] `--dioxus-path` 写入生成工程的 path 依赖引用本地 `dioxus` crate，其自身有 workspace
  path 依赖（`../deps-tauri3`）→ 迁移/分享工程需同布局；Mitigation：仅作为本地 fork 开发
  开关，未传时保持模板依赖；冒烟脚本在 fork 布局内验证。
- [Risk] Windows `canonicalize` 产生 `\\?\` 前缀导致 Cargo 解析 path 依赖异常 → Mitigation：
  用 `dunce::canonicalize`，TOML 路径统一 `/` 分隔。
- [Risk] `dx init` 冲突错误中文案/排序若不稳定导致 UT 脆弱 → Mitigation：UT 只断言条目
  集合与排序后的确定列表，不锁定整句英文标点。
- [Risk] HMR 冒烟修改工作树 `home.rs` 可能中断/污染开发 → Mitigation：先备份原始字节、
  `finally` 先停 serve 再恢复、失败保留 `serve.log`；脚本要求目标文件存在且可写，不自动
  commit；执行前提示工作树状态。并发编辑风险写入脚本头注释。
- [Risk] HMR 冒烟依赖已签名构建、debug/devtools、设备可用；`dx serve` 重建可能再次生成
  未签名工程 → Mitigation：预置 `Set-OhosSigningConfig` 并依赖
  `merge_ohos_signing_configs` 保留；脚本断言 signed HAP 存在后才启动 serve，失败明确
  exit 1。
- [Risk] HMR 页面文本目视无法脚本自动断言 → Mitigation：脚本只判定日志/计数，`visualRsx`/
  `visualRebuild` 标 `pending-manual`，人工结果记录 manual notes，不伪造自动 PASS。
- [Risk] roadmap 指出的关键风险：HMR 依赖 bftp 资产推送与 devserver WebSocket 升级，
  真机验证可能暴露 wry/tao 层问题 → Mitigation：本 phase 只加日志/force-stop/脚本，不改
  协议；若真机冒烟暴露 wry/tao 缺陷，记录偏差与证据（`serve.log`、hilog、设备/日期）到
  manual notes 与执行记录，按需在后续 phase/缺陷项处理，不静默修改依赖快照或伪造通过。
- [Risk] `dx tools hotpatch` 调用点依赖 `crate::serve` re-export 路径在 CLI bin 可见 →
  Mitigation：`pub(crate) use runner::*` 已有；UT 直接测 `validate_hotpatch_support`，编译
  期即可发现可见性问题；`cargo check -p dioxus-cli --bin dx` 覆盖。
- [Risk] `dx bundle` 错误在 `into_targets` 后调用，`into_targets` 内版本校验可能先打印
  版本告警 → Mitigation：OHOS 0.7.10/0.7.11 已不再误报（D8）；`bundle` 拒绝仍在任何
  `AppBuilder::started`/编译之前；UT 断言错误文案关键片段。
- [Risk] 新版本兼容规则（允许 dioxus patch 低于 dx）放宽了旧规则，可能掩盖 patch 级 API
  差异 → Mitigation：限制 major.minor 相同且 dioxus ≤ dx，prerelease 必须一致；不兼容仍
  error；策略文档化。
- [Risk] 多设备矩阵脚本改动较大，单设备回归可能受影响 → Mitigation：单设备保留平铺
  `<OutDir>` 路径与既有命令流程；函数拆分 `Resolve-TargetDevices`/`Invoke-DeviceRun`；
  无设备环境以静态审阅 + 既有单设备 Gate 2 运行记录回归；多设备实跑按可用设备执行或记
  豁免。
- [Risk] `hdc -t <serial>` 对某些子命令位置/参数差异（`file send`、`shell`）→ Mitigation：
  每类命令显式加 `-t` 并沿用既有命令字符串改造；在设备上验证单设备回归；失败路径保留
  每设备日志与阶段信息。
- [Risk] CI 物化依赖需要运维发布 `deps-tauri3` companion 仓库/归档并配置仓库变量，本地
  无法推送和配置 → Mitigation：工作流缺失变量时 `::error::` 快速失败并给出变量名与布局；
  `notes/ohos-setup.md` 记录前置；本设计/实现阶段以本地等价命令验证工作流命令清单，
  首次远端运行由维护者完成并记录。
- [Risk] GitHub-hosted Ubuntu 缺少桌面/图形依赖或缓存 miss 导致慢 → Mitigation：apt
  缓存 action 与 rust-cache；依赖列表与上游 lint 一致；`timeout-minutes: 45`；仅跑 CLI/
  runner/dioxus-desktop 相关最小集合。
- [Risk] `cargo clippy -p example-ohos-runner --features "mobile autotest"` 在 host 上
  可能触发未用/条件编译告警 → Mitigation：若出现仅由 host 条件触发的既有告警，不改业务
  代码，按真实告警修复或记录 `concerns` 由实现阶段评估（不静默加 allow）。
- [Risk] 工作区脚本/notes 不在 dioxus git 仓库，评审/提交面可能漏文件 → Mitigation：
  D12 文件表明确 `<workspace>` 根路径；实现阶段检查脚本与 notes 落盘位置；不提交
  `.botgate-gate/`、`.mcp.json`、`.cargo/config.toml`。

## Migration Plan

- 无数据/配置迁移，无 crate/API 破坏性变更；`Init`/`Create` 仅追加可选参数
  `--dioxus-path`，无 `--force`。
- 新增公开（crate 内）辅助函数为追加；`adapt_ohos_scaffold`、`bundle_identifier`、
  `merge_ohos_signing_configs` 行为保持。
- `dx` 版本告警从误报变为仅真不兼容时输出；对上游 0.7.10/0.7.11 工程此前会打印
  incompatible error，升级后消失。
- `scripts/ohos-autotest.ps1` 单设备调用与产物布局保持兼容；多设备为追加能力。
- 手动归档章节重排（九 Toolchain / 十 统计 / 十一 执行记录）；§1.2 记录 Toolchain 行例外，
  §1.4 更新；引用旧章节号的文档（若有）同步检查。
- CI 新增独立工作流，不影响既有 upstream workflow；`deps-tauri3` 物化需运维一次性配置
  仓库变量。

## Open Questions

- 无（CI companion 仓库/归档的发布地址作为实现/运维前置记录在 `notes/ohos-setup.md`，
  不阻塞设计；`deps-tauri3` 快照本身不在本 change 修改）。

## Test Design

### 测试策略

- **宿主机 UT**：`cargo test -p dioxus-cli --bin dx`（CLI 为 bin-only crate，测试入口
  `--bin dx`）；覆盖 D1/D2 scaffold/冲突/`--dioxus-path`、D5 `validate_hotpatch_support`、
  D7 `ensure_bundle_supported`、D8 版本兼容、D4 `ohos_force_stop_args`/日志文案、D12
  `resolve_bundle_identifier`/`merge_ohos_signing_configs`。所有文件系统 UT 使用
  `tempfile::TempDir`，不依赖网络与本机 fork 布局（sibling 测试自行构造目录树）。
- **宿主编译检查**：复用 `scripts/host-check.ps1`（runner default/mobile/desktop/autotest、
  `dioxus --features desktop`）与 `cargo check -p dioxus-cli --bin dx`；新工作流命令清单
  在本地等价执行。
- **脚本/工作流静态验证**：`PowerShell` 语法解析（`[System.Management.Automation.Language.Parser]::ParseFile`）
  或逐段审阅；YAML 语法/字段审阅；文件/字符串 grep 断言（固定日志标记、错误文案、无
  `hdc`/SDK 步骤、`main.yml` 未变）。
- **设备脚本（Gate 2，手动/脚本触发）**：`scripts/ohos-init-smoke.ps1`、
  `scripts/ohos-serve-hmr-smoke.ps1`、`scripts/ohos-autotest.ps1`（单设备与多设备）在真机
  执行并归档；无设备/无签名时按 Device-run exemption note 记录豁免，不伪造 PASS；HMR
  页面目视结果记录 manual notes。
- **远程 CI**：`ohos-host.yml` 首次运行需 push 与运维配置 companion 变量；本地设计/实现
  阶段不 push，只做本地等价命令与文件审阅，远端结果由维护者/后续验证归档。

### Spec → Test 映射

| Scenario | Test Function | Type | 期望值（可判定） | 期望值来源 |
|---|---|---|---|---|
| ohos-cli-scaffold / `dx init` 生成完整 OHOS scaffold | `create::tests::ohos_scaffold_template_snapshot`；`adapt_ohos_scaffold_adds_required_files_and_dependencies`；`ohos-init-smoke.ps1` | unit + script | `Cargo.toml` 含 `crate-type = ["cdylib"]`、`mobile = ["dioxus/mobile"]`、OHOS target 依赖逐项 `openharmony-ability`/`openharmony-ability-derive`/`napi-ohos`/`napi-derive-ohos`/`log`、`napi-build-ohos`；`main.rs` 含 `pub fn App(`；`lib.rs` 含 `#[path = "main.rs"]` 与 `with_openharmony_app`；`build.rs` 含 `napi_build_ohos::setup()`；README 含 `dx serve --ohos` | `create.rs` 现有 scaffold 输出＋spec Requirement 1 |
| ohos-cli-scaffold / 模板缺少 App 时生成明确错误入口 | `ohos_scaffold_without_app_writes_compile_error` | unit | `src/lib.rs` 含 `compile_error!` 且位于 `target_env = "ohos"` cfg 下；`main.rs` 不含 `pub fn App` | `write_ohos_lib_rs` 现有缺 App 分支＋spec |
| ohos-cli-scaffold / OHOS 适配幂等 | `ohos_scaffold_is_idempotent`；`ohos_scaffold_template_snapshot` | unit | 连续两次 `adapt_ohos_scaffold` 后 5 个文件字节相等；README 中 `dx serve --ohos` 出现次数 == 1 | `adapt_ohos_scaffold` 幂等要求＋spec |
| ohos-cli-scaffold / 非空目录被拒绝且不覆盖 | `check_init_path_rejects_non_empty_directory_listing_entries` | unit | 目录含 `Cargo.toml` 与 `notes/`：`Err` 文案含 `Cargo.toml`、`notes`（排序 `Cargo.toml, notes`）；两个文件内容不变；`Init::init` 源码在创建前调用 `check_init_path` | spec Requirement 2＋D1 错误格式 |
| ohos-cli-scaffold / 空目录或仅 VCS 元数据目录被接受 | `check_init_path_allows_empty_and_vcs_only_directory` | unit | 不存在/空目录/仅 `.git`/仅 `.git`+`.hg`+`.svn`+`.jj`（均可为目录）返回 `Ok(())`；含 `.env` 或其他条目返回 `Err` | spec Requirement 2＋D1 allowlist |
| ohos-cli-scaffold / 已存在文件路径被拒绝 | `check_init_path_rejects_existing_file` | unit | 普通文件路径返回 `Err`，文案含 `path exists and is not a directory`，文件内容不变 | spec Requirement 2＋D1 |
| ohos-cli-scaffold / 改写 dioxus 依赖并保留 features | `scaffold_dioxus_path_rewrites_dependency_and_preserves_features` | unit | `TempDir` 构造模板 Cargo.toml（`dioxus = { version = "0.7.0", features = ["router"] }`）→ 生成含 `dioxus.path == toml_path_string(canonical)`、`features == ["router"]`、无 `version`；`default-features` 若存在亦保留 | spec Requirement 3＋D2 |
| ohos-cli-scaffold / 非法 `--dioxus-path` 提前失败 | `scaffold_dioxus_path_rejects_non_dioxus_crate`；`check_dioxus_path_accepts_dioxus_crate_and_canonicalizes` | unit | 不存在路径/文件/`package.name = "other"` → `Err` 文案同时含 `--dioxus-path` 与 `package.name = "dioxus"`；合法 crate 目录返回 `dunce::canonicalize` 路径 | spec Requirement 3＋D2 |
| ohos-cli-scaffold / 优先使用 sibling ability path | `scaffold_prefers_sibling_ability_path_over_git` | unit | `TempDir/dioxus/packages/dioxus` + `TempDir/deps-tauri3/openharmony-ability/crates/{ability,derive}/Cargo.toml`：OHOS target 依赖 `openharmony-ability`/`-derive` 含 `path` 指向对应 crates 目录且无 `git` | spec Requirement 3＋D2（fork 布局） |
| ohos-cli-scaffold / 无 sibling 时回退 git 依赖 | `scaffold_keeps_git_ability_dependency_without_sibling` | unit | 仅有合法 dioxus crate、无 sibling：OHOS target 依赖 `git == "https://github.com/harmony-contrib/openharmony-ability.git"`，无 `path` | spec Requirement 3＋D2/现有 `OHOS_ABILITY_REPO` |
| ohos-cli-scaffold / 未指定 `--dioxus-path` 保持模板依赖 | `scaffold_keeps_template_dependency_without_dioxus_path` | unit | 默认 options：生成 Cargo.toml `dioxus` 依赖与模板等价（version/features 原样），scaffold 其余字段仍写入 | spec Requirement 3＋D2 |
| ohos-cli-scaffold / 生成工程构建产出 HAP | `ohos-init-smoke.ps1::Assert-HapProduced`；manual row `toolchain.init_scaffold` | device-script | `dx build --platform ohos` exit 0；存在 `entry-default-signed.hap` 或 `entry-default-unsigned.hap`；summary `hapBuilt=true` | spec Requirement 4＋dx OHOS 构建输出 |
| ohos-cli-scaffold / 冒烟脚本验证 init 与构建 | `ohos-init-smoke.ps1::Invoke-DxInit`、`Assert-ScaffoldFiles`、`Assert-HapProduced` | device-script | 首次 init exit 0；复跑 exit != 0 且含 `conflicting entries`/`Cargo.toml` 且文件哈希不变；build 产 HAP；`summary.result=="passed"`，exit 0 | spec Requirement 4＋D3 |
| ohos-cli-scaffold / 冒烟脚本不伪造失败通过 | `ohos-init-smoke.ps1` 失败分支 + 源码审阅 | script-review | 任一断言失败：`result=="failed"`、记录失败阶段/日志路径、exit 1；无 `skip` 分支代替判定 | spec Requirement 4＋D3 |
| ohos-cli-serve-hmr / 首次 serve 启动并连接 devserver | `ohos-serve-hmr-smoke.ps1::Wait-LogContains`；`ohos_launch_log_messages_are_stable` | device-script + unit | `serve.log` 含 `OpenHarmony app launched`（`ohos_launched_log` 前缀）与 `Devtools client connected`；日志计数 >= 1 | spec Requirement 1/3＋D4/D6 |
| ohos-cli-serve-hmr / RSX 模板修改热重载不重装 | `ohos-serve-hmr-smoke.ps1` Stage 1；`handle_file_change` 源码审阅 | device-script + source-review | 修改 `home.rs` 的 `h1` 文本后日志出现含 `home.rs` 的 `Hotreloading:`；`launchedCount`、`connectedCount` 与基线相等；`summary.rsxHotReload==true`；目视记 manual notes | spec Requirement 1＋`serve/runner.rs::handle_file_change`＋`diff_rsx` |
| ohos-cli-serve-hmr / 非 RSX Rust 修改触发全量重建与重装 | `ohos-serve-hmr-smoke.ps1` Stage 2；`diff_rsx` 源码审阅 | device-script + source-review | 追加非 RSX const 后 `launchedCount >= baseline+1` 且 `connectedCount >= baseline+1`；`summary.fullRebuild==true` | spec Requirement 1＋`diff_rsx==None → needs_full_rebuild` |
| ohos-cli-serve-hmr / release 构建不支持 HMR 需文档化 | 源码审阅 `connect_hotreload` cfg + `notes/ohos-setup.md`/manual 备注 | doc-review | 文档明确 HMR 需 debug＋devtools，release 不连接；source 中 `connect_hotreload` 受 `cfg(all(feature = "devtools", debug_assertions))` | spec Requirement 1＋dioxus `connect_hotreload` |
| ohos-cli-serve-hmr / serve OHOS 启用 hot-patch 被拒绝 | `runner::tests::validate_hotpatch_support_rejects_ohos_when_enabled`；`AppServer::new` 源码审阅 | unit + source-review | `validate_hotpatch_support(BundleFormat::Ohos, true)` 为 `Err`，`to_string()` 含 `Hot-patching (--hot-patch) is not supported for the OpenHarmony target` 与 `Remove --hot-patch`；调用位于 `AppBuilder::new` 之前 | spec Requirement 2＋D5 |
| ohos-cli-serve-hmr / `dx tools hotpatch` 目标为 OHOS 被拒绝 | `validate_hotpatch_support_rejects_ohos_when_enabled`；`HotpatchTip::run` 源码审阅 | unit + source-review | `HotpatchTip::run` 在选 request 后、`stdin().lock().read_to_string` 前调用 `validate_hotpatch_support(request.bundle, true)?` | spec Requirement 2＋D5 |
| ohos-cli-serve-hmr / 禁用 hot-patch 或非 OHOS 目标不受影响 | `validate_hotpatch_support_allows_ohos_when_disabled`；`validate_hotpatch_support_allows_other_formats` | unit | `(Ohos, false) == Ok(())`；`(Web/Linux/Windows/MacOS/Android/Ios/Server, true) == Ok(())` | spec Requirement 2＋D5 |
| ohos-cli-serve-hmr / 重建前停止旧进程 | `ohos_force_stop_args_target_bundle`；`open_ohos` 源码审阅 | unit + source-review | `ohos_force_stop_args("com.example.app") == ["shell","aa","force-stop","com.example.app"]`；`open_ohos` 在 install 前以相同 `hdc`（不带 `-t`）执行该命令 | spec Requirement 3＋D4/open_ohos 现有命令格式 |
| ohos-cli-serve-hmr / force-stop 失败容忍 | `open_ohos` 源码审阅 | source-review | force-stop 结果仅 debug 日志，不 `?`/不提前 return；随后继续 `.env`/install/`aa start` | spec Requirement 3＋D4 |
| ohos-cli-serve-hmr / 启动失败可见 | `ohos_launch_log_messages_are_stable`；`open_ohos` 源码审阅 | unit + source-review | `ohos_launch_failed_log("com.x","boom")` 含 `Failed to launch OpenHarmony app` 与 `boom`；失败分支 `tracing::error!` 并传播 Err（非静默） | spec Requirement 3＋D4 |
| ohos-cli-serve-hmr / HMR 冒烟全部通过 | `ohos-serve-hmr-smoke.ps1` + `Write-HmrSummary` | device-script | summary 含 `rsxHotReload`、`fullRebuild`、`launchedCount`、`connectedCount`、`result`；两阶段通过时 `result=="passed"` 且 exit 0；`home.rs` 恢复为原始字节 | spec Requirement 4＋D6 |
| ohos-cli-serve-hmr / HMR 失败时恢复现场并返回失败 | `ohos-serve-hmr-smoke.ps1::Restore-Backup` + `finally` 源码审阅 | script-review | 任一阶段超时 → `result=="failed"`、保留 `serve.log`、exit 1；`finally` 停止 `$serveProcess` 后恢复 `home.rs.bak`（顺序：停 serve → 恢复 → 清理） | spec Requirement 4＋D6 |
| ohos-cli-serve-hmr / HMR 手动结果入档 | 检查 `notes/manual-tests-ohos.md` | file-check | 存在 `## 九、Toolchain（dx 工具链与设备自动化）手动用例`；含 `toolchain.hmr_rsx`、`toolchain.hmr_rebuild` 行；备注记录日期/设备/目视结果或显式豁免 | spec Requirement 4＋D11 |
| ohos-cli-bundle / 默认参数下 OHOS bundle 被拒绝 | `bundle::tests::ensure_bundle_supported_rejects_ohos_with_build_guidance`；`Bundle::bundle` 源码审阅 | unit + source-review | `ensure_bundle_supported(Ohos)` 为 `Err`，文案含 `dx bundle`、`does not support OpenHarmony`、`dx build --platform ohos`、`entry-default-signed.hap`；调用在 `AppBuilder::started` 前；不进入 `bundles`/`create_dir_all` | spec Requirement＋D7 |
| ohos-cli-bundle / 显式 package type 不改变 OHOS 拒绝 | `ensure_bundle_supported_rejects_ohos_with_build_guidance`；`ohos_has_no_bundle_package_types`；`Bundle::bundle` 源码审阅 | unit + source-review | 拒绝在读取/校验 `package_types` 前发生；`default_package_types(Ohos)==[]` 且 `validate_package_types_for_bundle(Ohos, Some(&[]))` 为 Err | spec Requirement＋D7/现有校验 |
| ohos-cli-bundle / 非 OHOS 格式保持原有行为 | `ensure_bundle_supported_accepts_other_formats`；既有 `bundle_formats_have_default_package_types` 等 | unit | Web/Server/Linux/MacOS/Windows/Android/Ios 均 `Ok(())`；既有 package-type UT 全通过 | spec Requirement＋D7 |
| ohos-cli-version-compat / dx patch 高于 dioxus 时兼容 | `workspace::tests::dioxus_version_compat_accepts_cli_patch_ahead` | unit | `dioxus_version_is_compatible(0.7.11, 0.7.10) == true`；`dioxus_versions_are_compatible(0.7.11, &[0.7.10]) == true` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / 相同版本兼容 | `dioxus_version_compat_accepts_exact` | unit | `(0.7.11, 0.7.11) == true` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / dioxus 新于 dx 时不兼容且告警 | `dioxus_version_compat_rejects_newer_dioxus`；`check_dioxus_version_against_cli` 源码审阅 | unit + source-review | `(0.7.11, 0.7.12) == false`；现有 `tracing::error!` 文案含 `dx version: {dx}` 与 dioxus 列表 | spec Requirement 1＋`workspace.rs:207-216` |
| ohos-cli-version-compat / major 或 minor 不同不兼容 | `dioxus_version_compat_rejects_major_minor_mismatch` | unit | `(0.7.11, 0.6.99) == false`、`(0.7.11, 0.8.0) == false` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / prerelease 不一致不兼容 | `dioxus_version_compat_requires_matching_prerelease` | unit | `(0.7.11, 0.7.11-beta.1) == false`；`(0.7.11-beta.1, 0.7.11-beta.2) == false`；`(0.7.11-beta.1, 0.7.11-beta.1) == true` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / 多版本工作区任一不兼容即告警 | `dioxus_versions_compat_rejects_any_incompatible` | unit | `(0.7.11, &[0.7.10, 0.7.12]) == false`；`(0.7.11, &[0.7.10, 0.7.11]) == true` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / 空 dioxus 版本列表兼容 | `dioxus_versions_compat_empty_is_ok` | unit | `dioxus_versions_are_compatible(0.7.11, &[]) == true` | spec Requirement 1＋D8 |
| ohos-cli-version-compat / 版本策略书面记录 | 检查 `notes/dioxus-ohos-implementation.md` | file-check | 存在版本兼容策略小节，含 `0.7.10`、`0.7.11`、同 major.minor、`dioxus <= dx`、prerelease 一致、不兼容必须告警、保持上游版本号 | spec Requirement 2＋D8 |
| ohos-device-automation / 多值与非零退出码 | `ohos-autotest.ps1::Resolve-TargetDevices`、`Write-MatrixSummary` 源码审阅 + 真机多设备运行 | script-review + manual | `-Device A,B` 拆分为 `[A, B]` 去重保序；对每设备调用 `Invoke-DeviceRun`；不再输出单设备警告；全部通过 0/任一失败 1 | spec Requirement 1/4＋D9 |
| ohos-device-automation / `-AllDevices` 选择全部设备 | `Resolve-TargetDevices` 源码审阅 + 真机运行 | script-review + manual | `-AllDevices` → 全部已连接设备（保持 `hdc list targets` 顺序去重）；无设备报错 exit 1 | spec Requirement 1＋D9 |
| ohos-device-automation / 参数冲突或设备不存在 | `Resolve-TargetDevices` 源码审阅 | script-review | `-Device A -AllDevices` → 构建前报错 exit 1；`-Device X` 不在已连接 → 错误列出 `X` 与已连接列表，构建前 exit 1 | spec Requirement 1＋D9 |
| ohos-device-automation / 未指定设备保持向后兼容 | `Resolve-TargetDevices` 源码审阅 | script-review | 0 设备 → 报错 exit 1；1 设备 → 使用该设备；>1 设备 → 取首个 + 输出提示 `-Device`/`-AllDevices` 的警告 | spec Requirement 1＋D9/既有行为 |
| ohos-device-automation / 多设备复用一次构建 | 脚本流程源码审阅 | source-review | `Invoke-RunnerBuild` 在设备循环外调用；循环内无 `dx build`；所有设备使用同一 `$SignedHap` | spec Requirement 2＋D9 |
| ohos-device-automation / 单设备失败继续其余设备 | `Invoke-DeviceRun` 源码审阅 + 可选真机（`-Device A,B` 中令一台离线/超时） | script-review + manual | 每设备 `try/catch` 收敛为结果对象；循环继续；最终任一非 passed → exit 1；失败设备保留 `faultlog` | spec Requirement 2/4＋D9 |
| ohos-device-automation / 签名只读复用 | 脚本审阅 + 运行前后 `signing/example-ohos-runner` 文件哈希/时间戳对比 | source-review + file-check | 脚本仅调用 `Set-OhosSigningConfig -SigningConfigPath $SigningConfig` 读取；无任何写 `$SigningDir` 的命令；哈希与 mtime 不变 | spec Requirement 2＋D9/既有签名流程 |
| ohos-device-automation / 多设备产物隔离与聚合 | `Get-DeviceDirName`/`Write-MatrixSummary` 源码审阅 + 真机运行 | script-review + manual | 多设备时每设备目录 `<OutDir>\<sanitized serial>\{hilog.txt,test-report.*,faultlog\}`；顶层 `summary.json` 的 `devices[]` 每项含 `serial/result/exitCode/artifactsDir/summary/faultlog`，其中 `summary` 键为小写 `total/passed/failed/skipped/durationMs`（无有效 summary 时为 `null`） | spec Requirement 3＋D9 |
| ohos-device-automation / 单设备平铺布局保持 | 脚本文档/流程审阅 | source-review | `$devices.Count -eq 1` 时 `$deviceOutDir == $OutDir`；`<OutDir>\hilog.txt` 等位置不变且仍写 `summary.json`（`devices[0].summary` 同小写键） | spec Requirement 3＋D9/既有归档路径 |
| ohos-device-automation / 全部设备通过返回 0 | `Write-MatrixSummary` 源码审阅 + 真机单/多设备运行 | script-review + manual | 每项 `result=="passed"` → exit 0；summary 每项 `result=="passed"` | spec Requirement 4＋D9 |
| ohos-device-automation / 任一设备失败返回 1 | `Invoke-DeviceRun` 结果分类源码审阅 + 可选真机失败运行 | script-review + manual | 安装/启动/解析失败或 `failed>0` → `result=="failed"`、`exitCode==1`；等待 `TEST SUMMARY` 超时 → `result=="timeout"`、`exitCode==1`；顶层 exit 1；faultlog 保留 | spec Requirement 4＋D9 |
| ohos-device-automation / 默认卸载与 KeepApp | 脚本清理分支源码审阅 + 真机 `-KeepApp` 对比 | script-review + manual | 未传 `-KeepApp`：每设备 `hdc -t <serial> shell bm uninstall -n <bundle>`；传入：跳过卸载 | spec Requirement 4＋D9 |
| ohos-device-automation / 文档记录多设备与 Gate 2 契约 | 检查 `notes/ohos-setup.md` | file-check | 存在设备自动化小节，含 `-Device A,B`、`-AllDevices`、`<OutDir>/<serial>/`、`summary.json` 字段、退出码、`signing/example-ohos-runner` 只读复用、Gate 2 手动/不入 hosted CI 说明 | spec Requirement 5＋D9 |
| ohos-device-automation / CI 不包含设备自动化 job | 检查 `.github/workflows/ohos-host.yml` 与 `main.yml` | file-check | 工作流无 `hdc`、OHOS SDK、设备步骤；无设备 job | spec Requirement 5＋D10 |
| ohos-ci-host / 触发条件与矩阵完整 | 检查 `.github/workflows/ohos-host.yml` | file-check | 含 `push`（`main`、`gate/**`、`ours/**`）、`pull_request`、`workflow_dispatch`；`matrix.check` 含 `fmt`/`check`/`clippy`/`test`；`runs-on: ubuntu-latest`；Rust `1.94.0`；`rustfmt`/`clippy`；`Swatinem/rust-cache@v2`；apt 缓存 | spec Requirement 1＋D10 |
| ohos-ci-host / 无设备依赖且不修改上游工作流 | 检查 `ohos-host.yml` 与 `git diff -- .github/workflows/main.yml` | file-check | `ohos-host.yml` 不含 `hdc`/OHOS SDK/设备命令；`main.yml` 无 diff | spec Requirement 1＋D10 |
| ohos-ci-host / 从 companion 仓库准备依赖 | 工作流文件审阅 + 本地等价 checkout/布局模拟（可选） | file-check | `vars.OHOS_DEPS_REPO` 分支将仓库切到 `ws/deps-tauri3`，`OHOS_DEPS_REF` 可选 fetch/checkout；后续步骤 `working-directory: ws/dioxus` 可解析 `../deps-tauri3` | spec Requirement 2＋D10 |
| ohos-ci-host / 从归档 URL 准备依赖 | 工作流文件审阅 | file-check | 未设 repo 且设 `vars.OHOS_DEPS_ARCHIVE_URL` 时下载 tar.gz 解压到 `ws/deps-tauri3`；顶层存在 `tao/`/`wry/`/`openharmony-ability/` | spec Requirement 2＋D10 |
| ohos-ci-host / 依赖缺失快速失败 | 工作流文件审阅 | file-check | 两个变量均为空或任一必需 `Cargo.toml` 缺失时出现 `::error::` 并 `exit 1`，发生在 cargo 命令前；无 skip/continue-on-error | spec Requirement 2＋D10 |
| ohos-ci-host / fmt 检查 | 工作流审阅 + 本地等价 `cargo fmt --all -- --check` | file-check + smoke | `fmt` 分支执行 `cargo fmt --all -- --check`；本地在 `ws/dioxus` 等价执行通过 | spec Requirement 3＋D10 |
| ohos-ci-host / check 覆盖 host 矩阵 | 工作流审阅 + 本地 `scripts/host-check.ps1` 等价命令 | file-check + smoke | `check` 分支含 CLI `dx`、runner 默认/mobile/desktop/autotest、`dioxus --features desktop` 六条 `cargo check`；对应 `host-check.ps1` 5 项 + CLI | spec Requirement 3＋D10 |
| ohos-ci-host / clippy 与 test 门禁 | 工作流审阅 + 本地等价 clippy/test | file-check + smoke | `clippy` 两条均带 `-D warnings`（CLI `--all-targets`；runner `--features "mobile autotest"`）；`test` 执行 `cargo test -p dioxus-cli --bin dx` 与 `cargo test -p dioxus-desktop --lib` | spec Requirement 3＋D10 |
| ohos-ci-host / Ubuntu-only 取舍文档化 | 检查 `notes/ohos-setup.md` | file-check | 文档说明 CI 仅 `ubuntu-latest`、Windows 由本地 host-check/bot-gate 覆盖、companion 变量配置与 pinned 修订、Ubuntu 依赖 | spec Requirement 4＋D10 |
| ohos-ci-host / bot-gate 与 Gate 2 边界 | 检查仓库与工作流/文档 | file-check | 仓库不跟踪 `.botgate-gate/`；`ohos-host.yml` 无设备步骤；文档明确 bot-gate 本地门禁、CI host 远程镜像、设备自动化 Gate 2 人工触发 | spec Requirement 4＋D10 |

### 补充边界 UT（随所属组覆盖，无独立 Scenario）

- `create.rs`：
  - `check_init_path_rejects_non_empty_directory_listing_entries` 额外断言隐藏文件 `.env`
    被列为冲突条目、条目按字典序排序。
  - `scaffold_dioxus_path_string_dependency_converted_to_table`：模板
    `dioxus = "0.7.0"`（string 依赖）被转成含 `path` 的表且无 `version`。
  - `scaffold_dioxus_path_inserts_dependency_when_missing`：模板缺 `dioxus` 依赖时插入
    `{ path = ... }`。
  - `check_dioxus_path_accepts_workspace_inherited_dioxus`：`dioxus` crate 的
    `Cargo.toml` 含 `[package].name = "dioxus"` 即可（不要求 `[workspace]`）。
- `bundle.rs`：
  - `ohos_has_no_bundle_package_types`：`default_package_types(Ohos).is_empty()`；
    `validate_package_types_for_bundle(Ohos, Some(&[]))` 为 `Err`；
    `validate_package_types_for_bundle(Ohos, Some(&[PackageType::Apk]))` 为 `Err`。
  - `ensure_bundle_supported_error_mentions_all_guidance_tokens`：四个 token
    （`dx bundle`、`does not support OpenHarmony`、`dx build --platform ohos`、
    `entry-default-signed.hap`）均存在。
- `workspace.rs`：
  - `dioxus_version_compat_rejects_older_minor_prerelease_handling`：
    `dx=0.7.11`, `dioxus=0.7.10-beta.1` → `false`（prerelease 不一致优先）。
  - `check_dioxus_version_against_cli_uses_helper`：源码审阅确认调用
    `dioxus_versions_are_compatible` 且不兼容分支保持 `tracing::error!`。
- `runner.rs`：
  - `validate_hotpatch_support_error_is_exact`：`to_string()` 精确等于
    `HOTPATCH_UNSUPPORTED_OHOS`（含固定 `Hot-patching (--hot-patch) is not supported for the
    OpenHarmony target` 前缀）。
- `builder.rs`：
  - `ohos_launch_log_messages_are_stable`：
    `ohos_launched_log("com.example.app") == "OpenHarmony app launched: com.example.app"`；
    `ohos_launch_failed_log("com.example.app", "boom")` 含 `Failed to launch OpenHarmony app`
    与 `boom`。
  - `ohos_force_stop_args_target_bundle`：返回 `["shell","aa","force-stop","com.x"]`。
- `request.rs`：
  - `bundle_identifier_default_ohos_is_lowercase_underscored`：
    `resolve_bundle_identifier(None, Ohos, "example-ohos-runner") ==
    "com.example.example_ohos_runner"`。
  - `bundle_identifier_default_non_ohos_is_pascal_case`：
    `resolve_bundle_identifier(None, Linux, "my-app") == "com.example.MyApp"`。
  - `bundle_identifier_prefers_valid_override`：
    `Some("com.acme.app")` → 原样返回（所有 bundle 格式）。
  - `bundle_identifier_ignores_invalid_override`：
    `.a`、`a.`、`nodot`、`a..b` 四类 → 记录 error 后回退默认值。
  - `merge_signing_configs_keeps_rendered_when_previous_missing`：previous 路径不存在 →
    返回 rendered 原文。
  - `merge_signing_configs_keeps_rendered_when_previous_empty_array`：previous
    `"signingConfigs": []` → rendered 原文（含 rendered 自身非空 signingConfigs 不被替换）。
  - `merge_signing_configs_replaces_rendered_array`：previous 非空数组 → rendered 中
    `signingConfigs` span 被替换为 previous 数组，其余文本（前后缀）逐字保留。
  - `merge_signing_configs_handles_escaped_strings_and_nested_brackets`：previous 数组值含
    `\"` 转义与 `{...}` 嵌套、字符串内 `]` → 正确取到闭合 `]` 并整体替换。
  - `merge_signing_configs_requires_field_in_both`：previous 缺 `signingConfigs` 或 rendered
    缺 `signingConfigs` → 返回 rendered 原文。
  - `default_package_types`/`validate_package_types_for_bundle` 既有 UT 保持通过。

## Task Signals

tags: [async, ohos]
routed_skills: [rust-async, rust-ohos]
