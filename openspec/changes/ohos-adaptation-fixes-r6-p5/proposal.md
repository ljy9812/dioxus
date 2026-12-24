# Proposal — ohos-adaptation-fixes-r6-p5

## Why

r6 只读审计（`notes/ohos-adaptation-code-audit-2026-12-23.md` §4）与 roadmap Phase 5 列出 CLI 工具链、
诊断、配置/模板、补丁栈与文档收口的缺陷与漂移。本 phase 是 r6 最后一个 phase（W3），依赖 p1–p4 完成：

- `packages/cli/src/build/ohos.rs`：`autodetect_ohos_native_root` 只读 `HOME`（Windows 上常为空，
  应回退 `USERPROFILE`），候选未包含 DevEco 内置 SDK（本机实测
  `%LOCALAPPDATA%\Programs\DevEco Studio\sdk\default\openharmony\native` 存在且含 `llvm/bin`、
  `sysroot`、`openharmony/toolchains/hdc.exe`）；`.meat` 硬编码 `MEAT_SDK_DIR = ".meat"` 无条件探测
  `~/.meat/sdk`；`ohos_harness_skip_reason_with` 只看 `llvm/bin` 是否存在，未覆盖 `sysroot`、
  `hvigorw`/`ohpm`/`hdc` 与 OHOS Rust target；设备 ABI 探测失败（`autodetect_device_triple_for_with`
  返回 `None`）静默回退宿主架构，用户无告警；Unix `<full-triple>-clang` 包装器命名（实测 SDK
  `llvm/bin/aarch64-unknown-linux-ohos-clang` 为 `#!/bin/sh` 包装脚本）缺约定注释与 UT 固化。
- `packages/cli/src/cli/doctor.rs`：`ohos_doctor_report` 的 `ohpm`/`hvigorw` 只显示 `expected_deveco_tool_path`
  是否存在，未与 `OhosTools::ohpm()/hvigorw()` 的 PATH 回退一致；`display_hdc` 把 `Err` 压成
  `"not found"` 丢弃原因；OHOS 段只列 4 项 + rust targets，缺 `cc`/`cxx`/`linker`/`ar`/`ranlib`/
  `sysroot`/`lldb-server`/hdc 设备与修复提示；`Setup` 文案无 OHOS 行（DevEco SDK/`DIOXUS_OHOS_ABILITY_SRC`/
  companion deps）。
- `packages/cli/src/build/request.rs` / `platform.rs`：`effective_platform(platform, bundle)` 只从
  `--bundle ohos` 推导平台，`--target *-ohos` 不推导；`--platform ohos --bundle web` 混用状态不报错
  （显式 `Platform::Ohos` 与 Web bundle 并存）；`Platform::from_identifier("desktop")` 与
  `BundleFormat::host()` 用 `cfg!(unix)`/`cfg!(target_os = "linux")`，OHOS 上误判为 Linux。
- `packages/cli/src/config/manifest.rs` / `ohos_manifest.rs` / `ohos_project.rs` / 模板：
  `OhosConfig` 缺 `icon`/`app_name`/`version_name`；生成工程无条件写 5 个 1x1 透明占位 PNG；
  `write_ohos_placeholder_png` 把 0 字节空文件当"自定义内容"永久保留（坏图标）；模板默认权限仅
  `ohos.permission.INTERNET`（+ 背景模式 `KEEP_BACKGROUND_RUNNING`），缺 `PRINT`/`WINDOW_TOPMOST`，
  导致真机 `print`/`always_on_top` 不可用。
- `packages/cli/src/cli/ohos_scaffold.rs`：`upsert_string_dep`/`upsert_inline_dep` 仅在 key 缺失时插入，
  已存在旧版本（如 `napi-ohos = "1.1"`、旧 `rev`/`branch`/`tag` 或 path 残留）不会更新；缺
  `OHOS_NAPI_VERSION` 与 `Cargo.lock`、`OHOS_ABILITY_REV` 与 `deps-tauri3` 的一致性 UT。
- `packages/cli/src/serve/output.rs`、`cli/run.rs`：`RunningOhpm` 阶段文案只写 `Running ohpm install`，
  但该阶段实际执行 `ohpm install`（按需）+ `hvigorw assembleApp`。
- `packages/cli/src/build/ohos_deploy.rs`、`serve/runner.rs`：`OHOS_BFTPD_PORT=9021` 与
  `OHOS_DEBUGGER_HOST_PORT=10086` 不可配置（多设备/端口占用时无法避让），进程匹配、bftpd 启动命令、
  `ftpget -p` 调用点、attach plan 与清理计划硬编码常量。
- `packages/cli/src/test_harnesses.rs` / `packages/cli-harnesses/README.md`：OHOS 仅在两个既有 case
  内用 skip 守卫，缺专门的 OHOS 构建/参数冲突 harness 与 README 平台解析说明。
- `patches/**`：p1–p4 实现后 `patches/v0.7.11`（143 个补丁）与 `patches/manifest.json` 过期；
  `UPSTREAM_MATRIX.md` 未记录 muda `0.19.1` / tray-icon `0.24.0` fork pin、companion 仓布局与 r6
  依赖契约；`patches/README.md` companion 注记仍停留在 `ohos-adaptation-fixes-p1`。
- `D:\xuqiu\dioxus-ohos\notes\**` 与仓库 `README.md`/`AGENTS.md`：状态报告仍以 r5 为基线（§3.5.9
  Route A 仍是"计划"，§4/§5 补丁数 103 与 manifest 143 不一致，§6.1 平台限制与 r6 分类表未对齐，
  r6 结果/审计发现/实测测试计数与覆盖率未回填）；`manual-tests-ohos.md` 缺 r6 真机项；
  `ohos-setup.md` 缺 DevEco 内置 SDK 自动探测、`USERPROFILE`、`.meat` 环境变量、companion
  `muda/`/`tray-icon/`。

## What Changes

- **`ohos.rs`（D1–D4）**：
  - `autodetect_ohos_native_root` 用 `HOME` 回退 `USERPROFILE`；新增纯 helper `ohos_home_dir_with`；
    `ohos_autodetect_candidate_roots` 增加 `deveco_home` 与 `meat_sdk` 参数，候选顺序为
    `deveco_home()/sdk/default/openharmony/native` → macOS DevEco → Windows `%LOCALAPPDATA%` →
    `$HOME`/`/opt` OpenHarmony 与 Huawei SDK → 显式 `DIOXUS_OHOS_MEAT_SDK_DIR`（指向 `.meat/sdk`）。
  - 删除无条件 `$HOME/.meat/sdk` 探测与 `MEAT_SDK_DIR` 常量；`DIOXUS_OHOS_MEAT_SDK_DIR` 为显式 opt-in
    并注释原因。
  - `ohos_harness_skip_reason_with` 改为 `OhosHarnessProbe` 注入结构（`env: &dyn Fn(&str) ->
    Option<PathBuf>`），依次检查 native root、`llvm/bin`、`sysroot`、`hvigorw`（DevEco 或 PATH）、
    `ohpm`（DevEco 或 PATH）、`hdc`（SDK toolchains 或 PATH）、宿主映射 OHOS Rust target
    （`rustc --print sysroot`/`lib/rustlib/<target>`），每类缺失返回独立静态原因；`deveco_tool_in`
    从 `deveco_tool` 抽出以便注入测试；`ohos_host_target(arch)` 表驱动映射置于 `ohos.rs`，
    `request::host_ohos_triple` 复用并加一致性测试。
  - 设备 ABI 探测新增 `autodetect_device_triple_for_with_warn`（`autodetect_device_triple_for` 接
    `tracing::warn!`），对无设备/显式设备 hdc 失败/输出不可解析分别告警并说明回退宿主架构；
    `BuildRequest::new` OHOS 分支仅在 `triple.is_none()` 时探测。
  - 为 `ohos_cc`/`ohos_cxx`/`ohos_linker` 补完整 triple 包装器约定注释（Unix `<triple>-clang`/`<triple>-clang++`，
    Windows `clang.exe`/`clang++.exe` + `.cmd` shim 的 `--target=<sysroot_target> --sysroot=<sysroot>`），
    加 Unix/Windows 双分支 UT 与源码守卫。
- **`doctor.rs`（D5）**：`display_hdc` 保留错误原因（`not found (<err>)`）；`ohpm`/`hvigorw` 通过
  `deveco_tool_in` 走 PATH 回退；`OhosDoctorReport` 增加 `cc`/`cxx`/`linker`/`ar`/`ranlib`/`sysroot`/
  `lldb_server`/`devices` 字段与 `hints` 修复提示；`render()`/输出块同步扩展；`Setup` 文案新增
  OHOS 行；`ohos_doctor_report_with(rustlib, tools: Option<&OhosTools>, deveco_home: Option<&Path>,
  which, devices)` 注入 tools/deveco_home/which/devices 供测试，真实包装 `ohos_doctor_report` 保持
  2 参签名；更新既有 doctor 测试。
- **`request.rs`/`platform.rs`/`manifest.rs`（D6、D7、D11）**：
  - 新纯函数 `resolve_build_platform(platform, bundle, target) -> Result<Platform>` 取代
    `effective_platform`：`--platform ohos` + 非 ohos `--bundle` 报错；`--platform ohos` + 非 ohos
    target 报错；显式非 ohos 平台 + `*-ohos` target 报错；`--bundle ohos` + 非 ohos target 报错；
    `Platform::Unknown` + 非 ohos `--bundle` + `*-ohos` target 报错；`Platform::Unknown` 下
    `--bundle ohos` 或（无 `--bundle` 且）`--target *-ohos` 推导 `Platform::Ohos`；其余保持既有显式
    平台优先；`BuildRequest::new` 用 `let target_arg = args.target.clone(); let platform =
    resolve_build_platform(args.platform, args.bundle, target_arg.as_ref())?;` 并在 triple 处复用
    `target_arg`。
  - `OhosConfig` 新增 `icon: Option<String>`、`app_name: Option<String>`、`version_name: Option<String>`；
    解析/校验 helper 与优先级：`app_name` = `[ohos] app_name` → `[application] name` →
    `bundled_app_name()`；`version_name` = `[ohos] version_name` → `[bundle] version` →
    `crate_version()`；`icon` = `[ohos] icon` → `[bundle] icon` 首项 → 无；相对路径相对 crate 目录
    解析；空值/控制字符报错；`versionCode` 公式不变。
  - `platform.rs` 抽出 `desktop_alias_platform(is_macos, is_windows, is_unix, is_ohos)` 与
    `host_bundle_format(is_macos, is_windows, is_linux, is_ohos)`，OHOS（`cfg!(target_env = "ohos")`）
    返回 `Platform::Ohos`/`BundleFormat::Ohos`；无匹配平台别名返回 `None`（既有 clap 非法值报错），
    无匹配宿主 bundle 格式回退 `BundleFormat::Web`。
- **`ohos_project.rs`/`ohos_manifest.rs`/模板（D8、D14）**：
  - 新增 `write_ohos_app_icons_with(root, icon, warn)`：配置图标（PNG 签名校验）优先写 5 个目标
    （`AppScope/resources/base/media/{background,foreground}.png`、
    `entry/src/main/resources/base/media/{background,foreground,startIcon}.png`）；配置缺失/空文件/
    非 PNG 告警并回退占位（覆盖既有内容，有意）；无配置时仅覆盖缺失、0 字节或等于 `PLACEHOLDER_PNG`
    的文件，保留其它非空自定义内容；`write_ohos_placeholder_png` 修复空文件误保留、IO 错误（非
    NotFound）传播并更新文档；`build_ohos_app_dir` 改用新 helper 与解析后的
    `app_name`/`version_name`/`icon`。
  - `ohos_manifest.rs` 新增默认权限 `ohos.permission.PRINT`、`ohos.permission.WINDOW_TOPMOST`，顺序
    `INTERNET` → `PRINT` → `WINDOW_TOPMOST` →（背景模式时）`KEEP_BACKGROUND_RUNNING` → 统一映射 →
    显式 `[ohos] permissions`，去重；默认 reason 沿用 `format!("{app_name} needs this permission to
    run")` 并由 `[ohos.permission_reasons]` 覆盖；`module.json5.hbs` 保持 `usedScene.when = "inuse"`
    并补模板 UT 与审核待验记录（含权限级别审核）。
  - 模板数据 `OhosHandlebarsObjects` 的 `app_name`/`version` 改为解析后的值（字段集合不变）。
- **`ohos_scaffold.rs`（D10）**：`upsert_pinned_string_dep` 覆盖 `napi-ohos`/`napi-derive-ohos`/
  `napi-build-ohos` 为 `OHOS_NAPI_VERSION`（`log` 仍仅缺失时插入）；`upsert_inline_dep` 更新已有
  ability 依赖的 `git`/`rev`/`path` 并移除冲突源键（`branch`/`tag`/`version` 等），保留 `features`/
  `default-features`/`package`/`optional`；补 `OHOS_NAPI_VERSION` ↔ `Cargo.lock` 一致性 UT 与
  `OHOS_ABILITY_REV` 注释。
- **`serve/output.rs`/`cli/run.rs`（D9）**：`RunningOhpm` 文案改为
  `Running ohpm install and hvigorw assembleApp`（TUI 与日志一致），`BuildStage` 枚举不变。
- **`ohos_deploy.rs`/`serve/runner.rs`（D13）**：新增 `DIOXUS_OHOS_BFTPD_PORT`/`DIOXUS_OHOS_DEBUGGER_HOST_PORT`
  解析（1..=65535，非法告警回退默认 9021/10086）；`OhosBftpdPollConfig` 增加 `bftpd_port`；bftpd
  进程匹配、启动命令、`copy_ohos_staged_file_to_sandbox_with_port`/`ensure_ohos_sandbox_dir_with_port`
  的 `ftpget -p` 使用解析端口；`ohos_debugger_attach_plan_with_port` 与
  `runner::cleanup_ohos_port_forwards_with` 支持端口参数；`ohos_open_command_plan` 签名与调用点不变；
  更新端口常量源码守卫。
- **`test_harnesses.rs`/`cli-harnesses`（D12）**：新增 `harness-ohos-bundle` case（参数冲突用例无需 SDK；
  `dx build --target aarch64-unknown-linux-ohos` 推导 OHOS 断言 + skip 守卫）；`cli-harnesses/README.md`
  平台解析列表补 OHOS 与 skip 说明。
- **`cli-config`（D16 前置）**：核实 `DIOXUS_OHOS_SESSION_CACHE_DIR` 文档/测试与实现一致，仅补必要
  文档/测试，不改运行时行为。
- **补丁栈（D15）**：全部 phase 提交且 `includedPaths` 干净后重生成 `patches/v0.7.11` 与
  `patches/manifest.json`（`generate-patches.ps1 -UpstreamTag v0.7.11 -SourceRef HEAD`），
  `validate-patches.ps1` 通过；更新 `patches/UPSTREAM_MATRIX.md`（muda 0.19.1 / tray-icon 0.24.0
  fork pin 与 sha256、companion 仓布局、改名 path 依赖、`rwh_04`/`rwh_05`、v0.7.10/v0.8.x 不支持、
  r6 p1–p4 摘要）、`patches/README.md` 与 `patches/upstream/*.md`；给出 companion 同步清单
  （引用 p1 Pin 表与 p3 D15 文件清单），由 PM 执行 clone/copy/commit/push，p5 不 push。
- **文档收口（D16）**：更新 `notes/dioxus-ohos-adaptation-status-report.md`（按 roadmap 澄清决策 7
  分类表更新能力状态/限制，r6 phase 结果，§3.5.9 Route A 完成，§4/§5 补丁数/测试计数/覆盖率按实测
  回填，§5.5 r6 与审计发现链接，§6 平台限制与待真机项，`usedScene` 与权限级别审核待验），
  `notes/manual-tests-ohos.md` 追加 `## 二十一、` r6 真机项（主窗 hide/close/show、print 权限、
  always_on_top 权限、运行期深链、Route A 菜单/托盘图标与状态栏、目录多选、MIME 过滤、通知授权、
  `usedScene` 审核等，逐项标注结果/待真机验证），`notes/ohos-setup.md` 补 DevEco SDK 自动探测、
  `USERPROFILE`、`.meat` opt-in、companion `muda/`/`tray-icon/`、环境变量；仓库 `README.md`/`AGENTS.md`
  仅更新与 OHOS 相关条目；不创建无关文档。
- **最终回归（D17）**：host-check、`cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-cli-config`、
  `cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`、跨平台非回归
  （host desktop check/test）、OHOS target check（`example-ohos-runner`）、`validate-patches.ps1`、
  llvm-cov 增量覆盖率（基线 `0ad02b914`，目标 ≥80% host 可插桩增量行）、设备可用时 runner 回归，
  否则如实标注「待真机验证」；测试产生的 `packages/cli-harnesses/*/Cargo.toml` 空行噪声提交前还原。

## Capabilities

### New Capabilities
（无：所有变更均落在既有能力上。）

### Modified Capabilities
- `ohos-patch-stack`：补丁系列与 manifest 重生成、上游矩阵/upstream 文档（muda 0.19.1 / tray-icon
  0.24.0 fork pin、companion 仓布局、改名 path 依赖、r6 摘要）、companion 同步清单与 PM 边界、
  `validate-patches.ps1` 门控。
- `ohos-workspace-docs`：状态报告分类与实测回填（补丁数/测试计数/覆盖率）、r6 手动测试章节、
  安装说明（DevEco SDK 自动探测/`USERPROFILE`/`.meat` opt-in/companion）、`README.md`/`AGENTS.md`
  OHOS 段落收口、真机待验诚实标注。
- `ohos-cli-tooling`：SDK 探测/`.meat`/harness skip/ABI 告警/Unix 包装器约定、doctor 检查项扩展与
  PATH 回退、`display_hdc` 保留原因、Setup OHOS 行。
- `ohos-cli-build-config`：DevEco 内置 SDK 与 Windows `USERPROFILE` 候选、`.meat` opt-in、图标
  配置优先与空文件修复、`RunningOhpm` 文案。
- `ohos-cli-request-planning`：`--platform ohos --bundle <non-ohos>` 与 target 冲突拒绝、`--target
  *-ohos` 推导、`OhosConfig` 新字段与优先级、`platform.rs` OHOS 宿主判定。
- `ohos-cli-template-rendering`：`PRINT`/`WINDOW_TOPMOST` 默认权限、`app_name`/`version_name` 模板
  来源、`usedScene.when` 统一与审核待验。
- `ohos-cli-scaffold`：版本 upsert 覆盖旧值、ability 依赖源键清理、pin 一致性 UT。
- `ohos-cli-session-dirs`：`cli-config` OHOS 环境变量文档/测试核实（无行为变更）。
- `ohos-cli-device-deploy`：bftpd/debugger 端口环境变量覆盖与校验回退（贯通 bftpd 启动/匹配与
  `ftpget -p`）。
- `ohos-cli-launch-deploy`：端口转发清理使用解析后的调试端口、无字面量 `10086`。
- `ohos-cli-hotpatch-gate`：`harness-ohos-bundle` case 与 `cli-harnesses/README.md` OHOS 说明。

## Impact

- 代码范围（仅 p5 归属）：
  - `packages/cli/src/build/{ohos.rs,request.rs,ohos_project.rs,ohos_manifest.rs,ohos_deploy.rs}` 及
    `packages/cli/src/build/ohos/tests.rs`、`packages/cli/src/build/ohos_project/tests.rs`。
  - `packages/cli/src/cli/{doctor.rs,ohos_scaffold.rs,run.rs}`（含 `ohos_scaffold/tests.rs`）、
    `packages/cli/src/serve/{output.rs,runner.rs}`、`packages/cli/src/platform.rs`、
    `packages/cli/src/config/manifest.rs`、`packages/cli/src/test_harnesses.rs`。
  - `packages/cli/assets/ohos/gen/**`（仅 `module.json5.hbs` 测试/注释与 `app.json5.hbs`/`string.json.hbs`
    数据来源，字段名不变；`layered_image.json` 不变）。
  - `packages/cli-config/src/{lib.rs,tests.rs}`（仅文档/测试核实）。
  - `packages/cli-harnesses/README.md`（以及测试运行产生的 `packages/cli-harnesses/*/Cargo.toml`
    空行噪声还原，不提交噪声）。
  - `patches/{manifest.json,UPSTREAM_MATRIX.md,README.md,upstream/**,v0.7.11/**}`。
  - `D:\xuqiu\dioxus-ohos\notes\{dioxus-ohos-adaptation-status-report.md,manual-tests-ohos.md,ohos-setup.md}`、
    仓库 `README.md`/`AGENTS.md`（仅 OHOS 相关段落）。
- 不修改：`packages/desktop/**`、`packages/dioxus/**`、`packages/asset-resolver/**`、`packages/manganis/**`、
  `packages/native/**`、`packages/subsecond/**`、`packages/devtools/**`、`examples/**`、根 `Cargo.toml`、
  `deps-tauri3/**`、`deps-eulogize/**`、`.github/workflows/**`、`D:\xuqiu\dioxus-ohos\signing\`、
  `.mcp.json`、`.cargo/config.toml`；跨边界缺陷作为 PM 交接项上报。
- 行为变更与迁移：
  - `--platform ohos --bundle web`（及任意 `--platform ohos` + 非 ohos bundle、`--platform ohos` +
    非 ohos target、显式非 ohos 平台 + `*-ohos` target、`--bundle ohos` + 非 ohos target、`Unknown`
    + 非 ohos bundle + `*-ohos` target）由"混用/忽略"变为显式错误。
  - 生成 OHOS 应用默认权限新增 `PRINT`/`WINDOW_TOPMOST`（通常为 normal 级；权限级别证据待核实并
    记录为审核待验项）；已列出则去重。
  - 生成工程图标：`[ohos] icon`/`[bundle] icon` 配置优先生效；无配置时空文件不再被保留；缺失/无效
    配置告警并回退 1x1 占位（覆盖既有内容，有意）。
  - `ohos_harness_skip_reason_with` 签名改为 `OhosHarnessProbe` 结构（仅测试与 harness 内部调用）；
    `effective_platform` 由 `resolve_build_platform` 取代（`pub(crate)`，无外部 API）。
  - `RunningOhpm` 阶段文案更新；`OhosDoctorReport` 新增字段（`pub(crate)`）。
  - `DIOXUS_OHOS_BFTPD_PORT`/`DIOXUS_OHOS_DEBUGGER_HOST_PORT` 可选环境变量（未设置时行为不变）。
  - scaffold 会覆盖已存在的旧 napi 版本与 ability 旧 rev/path 冲突键（保留 `features` 等非源键与
    用户 `log` 版本）。
- 依赖：p1（fork pin/companion `muda/`、`tray-icon/`）、p2（改名 path 依赖与 CI companion 检查）、
  p3（deps-tauri3 修复与 companion 文件清单）、p4（runner 覆盖与过时报告项结论）均已完成；p5 不修改
  其代码，发现缺陷上报 PM。companion 仓同步 push 由 PM 执行，p5 仅产出清单与本地验证。
- 验收门：`scripts/host-check.ps1`；`cargo test -p dioxus-cli --bin dx`；`cargo test -p dioxus-cli-config`；
  `cargo clippy -p dioxus-cli -p dioxus-cli-config --all-targets -- -D warnings`；跨平台非回归；
  OHOS target check；`validate-patches.ps1`；llvm-cov 增量覆盖率 ≥80%（基线 `0ad02b914`）；对抗性审查；
  真机项如实标注「待真机验证」。
