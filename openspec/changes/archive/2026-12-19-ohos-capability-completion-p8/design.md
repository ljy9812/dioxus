# Design — ohos-capability-completion-p8

## Context

Phase 8 基于 p1–p7 完成态：dioxus fork HEAD `8b7c1687d`（tag `ohos-baseline-p7`），
`deps-tauri3` pin 为 ability `d723ff89` / tao `ff4bd4ea` / wry `22b3af7`，适配 commit
`6664fa131`；`.github/workflows/ohos-host.yml` 已在 `ljy9812/dioxus` fork 首跑
（run 50247271216，分支 `gate/ability-main`）：check/clippy 通过，fmt 与 test 失败。

当前关键源码事实：

- 根 `Cargo.toml` 仅有 `dev`/`release`/`release-max-opt` 等 profiles；`release` 含
  `incremental = true`（约 374–433 行）。`packages/cli/src/platform.rs` 的
  `BundleFormat::profile_name` 对 OHOS release 返回 `ohos-release`；`workspace.rs` 的
  `is_release_profile` 依据 inherits 链判定；`request.rs::profile_args` 固定追加
  `--config profile.<p>.strip=false`，随后 `post_process_executable` 用
  `get_strip_setting()` 读取 workspace 自定义 profile 的 `strip` 并调用 `rustc_objcopy`。
- `packages/desktop/Cargo.toml` 对非 Android/非 OHOS target 使用 tungstenite
  `native-tls`，对 Android/OHOS 使用 plain `tungstenite`；`packages/devtools/Cargo.toml`
  在非 wasm32 使用 plain tungstenite。tungstenite 0.28 提供
  `rustls-tls-webpki-roots`，其 rustls 依赖无 provider；workspace `rustls` 0.23.28 启用
  `logging/std/tls12/ring`。
- `packages/cli/src/build/ohos.rs` 的 `OhosTools` 仍包含
  `OPENSSL_PREBUILT_NAME`/`openssl_prebuilt_archive`（`include_bytes!` 约 7.99 MB 归档）/
  `openssl_prebuilt_dest`/`openssl_lib_dir`/`openssl_include_dir`/`unpack_prebuilt_openssl`；
  `request.rs::prepare` 的 Ohos 分支解包，`write_frameworks` 的
  `bundle_openssl_lib_dir`/`needs_mobile_openssl` 复制 `libssl.so`/`libcrypto.so`，OHOS
  编译环境（约 2750–2820 行）注入 `OPENSSL_DIR`（若设置）并无条件注入
  `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS`；资产在
  `packages/cli/assets/ohos/prebuilt/`。工作区 `../scripts/host-check.ps1` 与
  `../scripts/run-ut-ohos.ps1` 设置 `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS`。
- `packages/desktop/src/menubar.rs` 的 `simulate_menu_click`/`query_menu_items` 与
  `trayicon.rs` 的 `query_statusbar_items` 已 `cfg(all(feature = "autotest",
  target_env = "ohos"))`；`menu_model.rs::simulate_click_error` 目前无任何 cfg 门控
  （release 与 host 均编入），需收窄。
- runner `examples/ohos/example-ohos-runner` 无首帧计时日志；`autotest` feature 控制
  自启动与测试钩子；`harness/report.rs` 写 `test-report.ndjson`/`test-report.json`，
  测试 ID 为 `core.eval_roundtrip` 与 `eval.click_roundtrip`（字段 `duration_ms`）；
  hello-ohos 自检日志为 `asset[auto]: ok { ... "single":{...,"ms":N},"concurrent":{...,
  "ms":M} }`。`lib.rs` 的 `#[ability]` 入口在启动时运行，`main.rs::App` 可挂 `use_hook`。
  workspace `ohos-autotest.ps1` 默认 bundle `com.example.example_ohos_runner`、ability
  `EntryAbility`、签名目录 `signing/example-ohos-runner`（只读输入）。
- `packages/cli/src/test_harnesses.rs::test_harnesses` 的 `harness-mobile-cdylib`
  与 `harness-fullstack-multi-target` 的 `--ohos` 回调无条件 `targets.unwrap()`；
  无 SDK runner 上 `Workspace::ohos_tools()`（`workspace.rs:162`）返回错误
  `OpenHarmony tooling not installed properly. Please set ...` 导致测试失败。
- fmt 失败命中 7 个文件：`examples/08-apis/{custom_menu.rs,multiwindow_with_tray_icon.rs,
  notification.rs,shortcut.rs}`、`examples/ohos/example-ohos-runner/src/tests/notification.rs`、
  `examples/ohos/hello-ohos/src/lib.rs`、`packages/desktop/src/notification.rs`。
- 上游 tag `v0.7.11` 为 `0527dab1d`；`v0.7.11..HEAD` 代码 delta 可用
  `git format-patch <range> -- Cargo.toml Cargo.lock .gitignore packages examples`
  限定；`../notes/manual-tests-ohos.md` 现有“十、统计/十一、执行记录”，统计
  T0=18/T1=18/36。
- 工作区外 `../signing/` 仅本地、只读；`../scripts/` 为本地脚本；仓库当前无 `scripts/`
  目录（p8 新增）。

## Goals

- 为 OHOS 建立可评估、可复现的 release profile 与体积/启动基线（SC1/SC7）。
- OHOS target 统一 rustls、移除 CLI OHOS OpenSSL 预编译件与注入（SC2），非 OHOS 不变。
- armv7/x86_64 build-only 冒烟脚本化（SC3）。
- dioxus fork 补丁栈可重放、可校验、带版本矩阵/0.8 流程/上游化素材/rwh 声明（SC4/SC5）。
- release 构建无 autotest 钩子泄漏，release HAP T0 冒烟、手工清单与性能基线归档（SC6/SC7）。
- fork 可复跑 CI 工作流与首跑 fmt/test 失败修复，不伪造 PASS（SC6/SC7）。

## Non-Goals

- 不在 armv7/x86_64 真机或模拟器运行（仅 build-only + 产物校验）。
- 不引入模拟器/设备 CI job；设备安装与 T0 冒烟保持本地 Gate 2。
- 不修改 `deps-tauri3` 快照、不替 tao/wry/ability 提交上游 PR（仅素材/清单）。
- 不做 dioxus 0.8 实际升级（仅流程文档）。
- 不更新 `main.yml`/`merge.yml`/`publish.yml`；不实现 `rwh_04`/`rwh_05`。
- 本设计阶段不执行 git commit/push、fork 创建或远端发布；实现阶段补丁生成要求代码
  已提交（commit/push 由 PM/实现流程执行），脚本在未提交/脏工作区明确失败。

## Decisions

### D1 Release profile 组合与尺寸策略

- 根 `Cargo.toml` 新增：

  | profile | inherits | 关键值 | 用途 |
  |---|---|---|---|
  | `ohos-release` | `release` | `incremental=false`, `lto="thin"`, `codegen-units=1`, `strip="symbols"`，`panic` 保持默认 `unwind` | 默认 OHOS release（dx `--release` 选择 `ohos-release`） |
  | `ohos-release-fat` | `ohos-release` | `lto=true` | 仅评估 fat LTO 体积/耗时（`dx --profile`） |
  | `ohos-release-abort` | `ohos-release` | `panic="abort"` | 仅评估 abort 体积/启动（`dx --profile`），不默认采用 |

- 采用 `strip="symbols"` 的原因：dx 的 `profile_args` 始终传
  `--config profile.<p>.strip=false`，`post_process_executable` 再按
  `get_strip_setting()`（workspace 自定义 profile 分支）执行 `rustc_objcopy --strip-all`；
  若 NAPI 动态符号在目标设备加载失败（hilog 出现符号缺失）则回退
  `strip="debuginfo"` 并在 `release-ohos.md` 记录证据，不改 dx 逻辑。
- `panic="abort"` 不作为默认：`deps-tauri3/openharmony-ability/crates/ability/src/bridge/runtime.rs`
  的 `MainThreadTask::execute` 与 `node/attachment_state.rs` 使用 `catch_unwind` 隔离
  节点/任务 panic；abort 会直接终止进程并丢失隔离语义。仍通过评估 profile 量化其
  体积收益并记录在决策表。三 profile 均继承 `release` 链，`is_release_profile` 为 true；
  `platform.rs::profile_name` 只服务默认 release 映射，不修改；`fat`/`abort` 通过
  `--profile` 显式选择。
- hvigor `assembleApp -p buildMode=release` 与原 `nativeLib.debugSymbol.strip` 保持。
- 新增 `scripts/ohos/measure-size.ps1`：
  - 参数：`-Variant debug|release|fat|abort`（默认 `release`）、`-Package <name>`
    （默认 `example-ohos-runner`）、`-DxPath`（默认 `dx`）、`-OutDir`（默认
    `artifacts/size`）、`-SkipBuild`、`-HapPath`（配合 `-SkipBuild`）、`-SelfTest`。
  - variant→dx 参数：`debug` = `dx build --platform ohos`；`release` = `dx build
    --platform ohos --release`；`fat` = `dx build --platform ohos --profile
    ohos-release-fat`；`abort` = `dx build --platform ohos --profile
    ohos-release-abort`；带 `-Package`。
  - 函数 `Test-ReleaseProfileSettings`（读取根 `Cargo.toml` 断言三 profile 关键键，
    返回缺失/错误列表）、`Measure-HapEntries`（读取 HAP zip 计算条目字节）、
    `Write-SizeSummary`（写 JSON+markdown）、`Invoke-SizeMeasurement`（构建/发现 HAP
    并测量）；`-SelfTest` 用合成 Cargo.toml/zip 覆盖正反例。
  - 产物发现复用 HAP 输出位置（`entry-default-signed.hap` 优先，其次
    `entry-default-unsigned.hap`，位于 `entry/build/default/outputs/default`）；
    找不到 HAP exit 1。
  - 输出 `size-summary.json`（字段：`variant`、`package`、`hap`、`hapBytes`、
    `buildMs`、`libs:[{abi,name,uncompressedBytes,compressedBytes}]`、
    `cdylibBytes`=最大 `libs/*/*.so` 未压缩字节、`totalLibBytes`）与
    `size-table.md`（行：debug/release/fat/abort 的 HAP 字节、cdylib 字节、构建毫秒；
    附固定基线参考“debug HAP 33.5 MB / cdylib 67.7 MiB（roadmap 记录，需本机重测）”
    由 notes 维护而非写死判定）。
  - 决策表与实测写入 `../notes/release-ohos.md`；基线以本机同环境重测值为准。

### D2 rustls 替换 OpenSSL（target 特性矩阵）

- Cargo target 表（保持非 OHOS/Android/OHOS 三态显式分开）：

  | crate | cfg | tungstenite features | 其他 |
  |---|---|---|---|
  | `packages/desktop` | `all(not(target_os="android"), not(target_env="ohos"))` | `["native-tls"]` | 不变 |
  | `packages/desktop` | `target_os="android"` | 无（plain ws） | 不变 |
  | `packages/desktop` | `target_env="ohos"` | `["rustls-tls-webpki-roots"]` | `rustls = { workspace = true }` |
  | `packages/devtools` | `all(not(target_arch="wasm32"), not(target_env="ohos"))` | 无（plain ws） | 不变 |
  | `packages/devtools` | `target_env="ohos"` | `["rustls-tls-webpki-roots"]` | `rustls = { workspace = true }` |

- 直接依赖 workspace `rustls` 以保证 OHOS target 上 ring + tls12 provider 被统一启用
  （tungstenite 对 rustls 使用 `default-features=false, features=["std"]`）；不启用
  native-roots 以复用 webpki 静态根并保持与 host 独立。`webpki-roots` 来自
  tungstenite feature。
- 不修改 wry：`deps-tauri3/wry` 无 Rust TLS 后端（仅 `ProxyConfig`/`with_proxy_config`
  与 OHOS `with_https_scheme` 自定义 scheme，非 TLS）。hot reload：desktop `edits.rs`
  本地 `tungstenite::accept_hdr` + devtools `connect` 到
  `dioxus_cli_config::devserver_ws_endpoint()`（`ws://127.0.0.1:<port>/_dioxus` 经 hdc
  rport）仍为 plain ws，不受 rustls 影响；rustls 仅为将来 wss/https 依赖提供。
- 移除 CLI OHOS OpenSSL：
  - `ohos.rs` 删除 `OhosTools` 的 `OPENSSL_PREBUILT_NAME`、`openssl_prebuilt_archive`、
    `openssl_prebuilt_dest`、`openssl_lib_dir`、`openssl_include_dir`、
    `unpack_prebuilt_openssl`；删除
    `packages/cli/assets/ohos/prebuilt/openssl-3.4.0-dev-ohos-1.tar.gz` 与 README
    （`assets/ohos/prebuilt/` 若为空一并移除）。
  - `request.rs`：`prepare()` 删除 `BundleFormat::Ohos => OhosTools::unpack_prebuilt_openssl()?`
    （Android 分支保留）；`bundle_openssl_lib_dir()` 仅 `Android => Some(...)`、
    `Ohos => None`；`needs_mobile_openssl` 仅 `BundleFormat::Android` 参与；OHOS 环境
    函数删除全部 `OPENSSL_*` 变量注入（含可选 `OPENSSL_DIR` 与 `OPENSSL_LIB_DIR`/
    `OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS`；保留 `OHOS_NDK_HOME`/`OHOS_SDK_NATIVE`/
    `CLANG_PATH`/bindgen 等），Android 的 `write_frameworks` 逻辑不变；
    `binary_needs_mobile_openssl` 保留供 Android 使用。
  - `../scripts/host-check.ps1` 与 `../scripts/run-ut-ohos.ps1` 删除设置
    `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS` 的预编译块；文档
    `../notes/ohos-setup.md`、`../notes/dioxus-ohos-implementation.md` 更新为 rustls。
- 验证：新增 `scripts/ohos/check-tls-matrix.ps1`：
  - 参数：`-Target`（默认 `aarch64-unknown-linux-ohos`）、`-WorkspaceRoot`（默认脚本
    上级 repo）、`-SelfTest`。
  - 以 `cargo tree -p dioxus-desktop --target <target> -e features`、
    `cargo tree -p dioxus-devtools --target <target> -e features`、
    `cargo tree -p dioxus-desktop -e features`（host）、
    `cargo tree -p dioxus-desktop --target aarch64-linux-android -e features`（若
    toolchain 可解析元数据；否则报错不跳过）分别解析。纯函数
    `Test-TreeFeatureExpectations` 接受文本行+期望特征，判定：
    - OHOS desktop：含 `tungstenite feature "rustls-tls-webpki-roots"` 与
      `rustls feature "ring"`（或包 `ring`）且不含 `tungstenite feature "native-tls"`、
      不含包 `openssl-sys`/`native-tls`。
    - OHOS devtools：含 `tungstenite feature "rustls-tls-webpki-roots"`，不含
      `native-tls`/`openssl-sys`。
    - host desktop：含 `tungstenite feature "native-tls"`。
    - Android desktop：不含 `tungstenite feature "native-tls"` 与
      `tungstenite feature "rustls-tls-webpki-roots"`。
    失败打印缺失/多余特征并 exit 1；`-SelfTest` 用合成文本覆盖 4 组正反用例；
    `Invoke-TlsMatrix` 组织四个 tree 查询并汇总。
  - `ohos.rs` `#[cfg(test)] mod tests` 新增契约 UT：
    `ohos_cargo_target_uses_rustls_without_native_tls`（`include_str!` 根相对
    `packages/desktop/Cargo.toml`，断言 OHOS cfg 块含 `rustls-tls-webpki-roots`/
    `rustls = { workspace = true }`，native-tls 块仍带 `not(target_env = "ohos")`，
    Android 块无 features）、`devtools_cargo_target_uses_rustls`（devtools
    Cargo.toml 同理）、`ohos_openssl_prebuilt_asset_removed`（归档路径不存在）。

### D3 多架构 build-only 冒烟

- 目标三 triples：`aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、
  `x86_64-unknown-linux-ohos`；ABI 映射沿用 `ohos_lib_dir`：
  arm64-v8a/armeabi-v7a/x86_64；sysroot target 目录映射沿用 `OhosTools::sysroot_target`：
  `aarch64-linux-ohos`/`arm-linux-ohos`/`x86_64-linux-ohos`。
- 新增 `scripts/ohos/build-multiarch.ps1`：
  - 参数：`-Architectures`（默认 `armv7-unknown-linux-ohos,x86_64-unknown-linux-ohos`，
    逗号或数组均可，允许 aarch64）、`-Release`、`-OutDir`（默认
    `artifacts/multiarch`）、`-Package`（默认 `example-ohos-runner`）、`-DxPath`
    （默认 `dx`）、`-SkipBuild`（配合 `-HapPath` 仅做产物校验）、`-SelfTest`。
  - `Test-MultiarchPrereqs`：解析 SDK 根（复刻 `OHOS_SDK_NATIVE`/`OHOS_NDK_HOME`/
    `OHOS_SDK_HOME`/`DEVECO_SDK_HOME` 探测语义），检查 `rustup target list --installed`
    含每个 triple、SDK `native/sysroot/usr/lib/<sysrootTarget>` 目录存在、
    `native/llvm/bin` 下存在对应 linker/编译器文件（Windows 为 `clang.exe`/
    `clang++.exe`，Unix 为 `<triple>-clang` 或 `clang`）；缺失列出全部缺项并 exit 1，
    不 skip。
  - `Invoke-ArchBuild`：对每个 arch 调用 `dx build --platform ohos --target <triple>
    --package <Package>`（release 时追加 `--release`），产物输出到
    `OutDir/<triple>/`；优先 `entry-default-unsigned.hap`（多架构 build-only 不提供
    signing 配置，若发现 signed 仅记录不要求）；HAP 缺失该 arch 失败。
  - `Test-HapAbiEntries`：打开 HAP zip 断言存在 `libs/<abi>/lib<name>.so`（按
    `ohos_lib_dir` 映射，`<name>` 为包名 `-`→`_`），并校验该条目为 ELF：读取 ELF
    header `e_machine`（armv7=40/EM_ARM，aarch64=183/EM_AARCH64，x86_64=62/EM_X86_64）；
    不匹配/缺失 exit 1。
  - `Test-SigningMaterialUntouched`：断言脚本不访问 `signing/`；`-SkipBuild` 仅读
    HAP；构建前后对 `../signing` 目录（存在时）记录文件/mtime 快照，不写文件；CI 无
    signing 目录也通过。
  - `Write-MultiarchSummary`：输出 `summary.json`：`[{triple, abi, hapPath,
    hapBytes, unsigned, elfMachine, soName, buildMs, ok}]` 与 `summary.md`；任一 arch
    失败最终 exit 1（默认 fail-fast）。
  - `-SelfTest` 用合成 ZIP/ELF 字节验证 ABI/机器类型正反例。
- 文档 `../notes/release-ohos.md` 记录 armv7/x86_64 build-only 结果、arm64-only 真机
  豁免与 SDK 前置。

### D4 `patches/` 补丁栈、版本矩阵与上游化

- 分支/版本策略：每个上游版本使用 `ours/ohos/vX.Y.Z`（当前 `ours/ohos/v0.7.11`，
  基于 tag `v0.7.11`；当前工作分支 `gate/ability-main`）。补丁系列目录
  `patches/v0.7.11/`；上游不支持版本不创建系列目录。
- 代码路径集合（`includedPaths`，固定顺序）：`Cargo.toml`、`Cargo.lock`、`.gitignore`、
  `packages`、`examples`。排除：`openspec`、`notes`、`.github`、`scripts`、`patches`、
  `.claude`、`.openspec.yaml`、`AGENTS.md`、`.botgate-gate`、`.cargo/config.toml`、
  `.mcp.json`（后两者本就不入库）。
- 生成脚本 `scripts/ohos/generate-patches.ps1`：
  - 参数：`-UpstreamTag`（默认 `v0.7.11`）、`-SourceRef`（默认 `HEAD`）、`-SeriesDir`
    （默认 `patches/<UpstreamTag 去 v>`）、`-ManifestPath`（默认 `patches/manifest.json`）、
    `-Check`（仅检查是否最新，不写文件）。
  - `SourceRef` 必须是已提交 commit：脚本先检查
    `git diff --quiet HEAD -- <includedPaths>` 且 `git diff --quiet --cached HEAD --
    <includedPaths>`，有脏改动即失败并提示先提交（commit 由 PM/实现流程执行）；再解析
    `git rev-parse <SourceRef>^{commit}` 写入 `sourceCommit`。
  - `New-PatchSeries`：删除并重建系列目录（仅当存在 manifest 记录或空目录；非空且非
    patches 产物时失败），执行
    `git format-patch --no-signature --full-index --output-directory <SeriesDir>
    <UpstreamTag>..<SourceRef> -- <includedPaths>`。
  - `Write-PatchManifest`：生成 `patches/manifest.json`，schema：
    ```json
    {
      "schemaVersion": 1,
      "branch": "ours/ohos/v0.7.11",
      "upstream": {"tag": "v0.7.11", "commit": "<40-char sha of v0.7.11>"},
      "sourceCommit": "<40-char sha of SourceRef>",
      "includedPaths": ["Cargo.toml", "Cargo.lock", ".gitignore", "packages", "examples"],
      "seriesDir": "patches/v0.7.11",
      "patches": [{"file": "0001-....patch", "sha256": "<hex>", "subject": "<subject>"}],
      "upstreamMatrix": [
        {"version": "v0.7.11", "status": "supported", "seriesDir": "patches/v0.7.11"},
        {"version": "v0.7.10", "status": "unsupported", "reason": "无对应验证基线"},
        {"version": "v0.8.0", "status": "unsupported", "reason": "需按 README 重放流程重新生成"}
      ],
      "unsupportedFeatures": ["rwh_04", "rwh_05"],
      "upstreamDocs": ["patches/upstream/tao-wry-ability.md", "patches/upstream/rwh-04-05.md"]
    }
    ```
    `Invoke-PatchGeneration` 串接生成/`-Check`；`-Check` 在 manifest 与当前系列/工作区
    一致时 exit 0，不一致/缺失 exit 1 并列出差异。
- 校验脚本 `scripts/ohos/validate-patches.ps1`：
  - 参数：`-CheckOnly`（仅清单/文件/文档/SHA 校验+新鲜度，不建 worktree）、`-RepoRoot`、
    `-ManifestPath`。
  - `Test-PatchManifest`：JSON 可解析；`schemaVersion == 1`；`branch` 匹配
    `^ours/ohos/v\d+\.\d+\.\d+$`；`upstream.tag` 存在且 commit 等于
    `git rev-parse <tag>^{commit}`；`patches` 非空且文件名升序、连续、与系列目录内
    实际 `*.patch` 集合完全一致（无多余/缺失）；每文件 SHA256 匹配；`sourceCommit`
    存在；`includedPaths` 等于固定集合；`upstreamMatrix` 含 `v0.7.11` supported、
    `v0.7.10` unsupported、`v0.8.0` unsupported 且每行有 status；`unsupportedFeatures`
    含 `rwh_04`、`rwh_05`；`upstreamDocs` 文件存在；`README.md`、`UPSTREAM_MATRIX.md`
    存在。任一失败输出具体项并 exit 1。
  - `Test-PatchFreshness`：检查工作区 includedPaths 干净（`git diff --quiet HEAD --
    <includedPaths>` 与 cached diff 均空）且在源 repo 执行
    `git diff --quiet HEAD <sourceCommit> -- <includedPaths>`；任一非空即失败并列出
    `git diff --stat`（提示提交后重跑 `generate-patches.ps1`）。
  - `Test-PatchReplay`：`git worktree add --detach <tmp> <upstream.tag>`；在 worktree
    依次 `git am --3way --empty=drop` 应用系列（设置 `GIT_COMMITTER_*`/`GIT_AUTHOR_*`
    默认值，失败保留 worktree 路径并打印 `git am --show-current-patch`）；成功后
    `git -C <tmp> diff --quiet HEAD <sourceCommit> -- <includedPaths>`；`finally` 中
    `git worktree remove --force`（失败时保留诊断）。
  - `Invoke-PatchValidation`：`-CheckOnly` 时执行 manifest 校验 + 新鲜度；默认再执行
    重放。无 git/必要文件时 fail（不 skip）。
- `patches/README.md`：说明生成/校验/新鲜度命令，`ours/ohos/vX.Y.Z` 分支策略，
  0.8 重放流程：
  1. `git fetch origin --tags`；
  2. `git switch -c ours/ohos/v0.8.0 v0.8.0`；
  3. 使用 `patches/v0.7.11` 系列执行 `git am --3way patches/v0.7.11/*.patch`（或
     `git rebase --onto v0.8.0 v0.7.11 ours/ohos/v0.7.11`），逐个解决冲突；
  4. 运行 host 检查（`cargo fmt --all -- --check`、`cargo check`、
     `cargo test -p dioxus-cli --bin dx`）与本地 OHOS 构建/真机冒烟；
  5. `pwsh scripts/ohos/generate-patches.ps1 -UpstreamTag v0.8.0 -SourceRef HEAD
     -SeriesDir patches/v0.8.0`，更新 `upstreamMatrix`；
  6. `pwsh scripts/ohos/validate-patches.ps1` 通过后提交 `patches/` 并推送分支；
  7. 更新 `../notes/ohos-setup.md` pin 与 `UPSTREAM_MATRIX.md` 状态。
- `patches/UPSTREAM_MATRIX.md`：列 v0.7.11 supported、v0.7.10 unsupported、v0.8.x
  unsupported（需重放）；说明 dioxus workspace 0.7.10 / CLI 0.7.11 与上游 tag
  v0.7.11 关系。
- 上游化素材（read-only 分析，不改 `../deps-tauri3`）：
  - `patches/upstream/tao-wry-ability.md`：标准 `target_env = "ohos"` cfg 审计
    （grep `target_os`/`unix` 条件、列出需加 `not(target_env = "ohos")` 的点）、tao 的
    `EventLoopExtOpenHarmony::openharmony_app` 与 `rwh_04`/`rwh_05` 分支、wry 的 OHOS
    backend/`with_window_id`/`with_bridge_runtime`/ArkTS 插件注册/`webview-cookie`、
    ability pin `d723ff89` 相对 Tauri 3 beta 的差异（notification dismiss 幂等补丁、
    ArkTS 插件版本锁）；每项含文件路径、现状、改为上游可接受形式的动作、验证命令。
  - `patches/upstream/rwh-04-05.md`：说明 OHOS 仅支持 `raw-window-handle` 0.6
    (`rwh_06`)；`rwh_04`/`rwh_05` 在 tao OHOS 实现缺失/`unreachable!`，workspace
    未启用；声明不支持，选择这些 feature 的构建不在支持范围，列出失败表现与升级 0.8
    时复核点。manifest `unsupportedFeatures` 与之对应。
- 清单契约 UT：`packages/cli/src/build/ohos.rs::tests::ohos_patch_manifest_contract`
  在运行时读取仓库根 `patches/manifest.json`（`std::fs::read_to_string` 相对
  `CARGO_MANIFEST_DIR`，不依赖编译期 include），断言 schemaVersion、seriesDir、
  `v0.7.11` supported、`unsupportedFeatures` 含 rwh_04/rwh_05、patches 非空。

### D5 Release 钩子泄漏验证

- `packages/desktop/src/menu_model.rs::simulate_click_error` 门控改为
  `#[cfg(any(all(feature = "autotest", target_env = "ohos"), test))]`；其余
  `simulate_*`/`query_*` 保持现有 `all(feature="autotest", target_env="ohos")`；
  runner 的 `autotest` feature 仍控制自启动与钩子调用。
- 新增 `scripts/ohos/scan-release-hooks.ps1`：
  - 参数：`-StaticOnly`、`-Hap`（HAP 路径，可多个）、`-Binary`（.so 路径，可多个）、
    `-Target`（默认 `aarch64-unknown-linux-ohos`）、`-Package`（默认
    `example-ohos-runner`）、`-OutDir`（默认 `artifacts/hook-scan`）、`-SelfTest`。
  - 禁止 token 固定集合（逐值）：`simulate_menu_click`、`query_menu_items`、
    `query_statusbar_items`、`simulate_click_error`、`DIOXUS_AUTOTEST`；禁止库条目/
    字符串（逐值）：`libssl.so`、`libcrypto.so`。
  - `Get-RunnerResolvedFeatures`（静态）：执行
    `cargo tree -p <Package> --features mobile --target <Target> -e features`；
    检查输出不含 `dioxus feature "autotest"`、`dioxus-desktop feature "autotest"`；
    若命令失败 exit 1（不得跳过）；输出解析结果到 summary。
  - `Find-ForbiddenStrings`：在字节流/文本中搜索每个 token，返回命中列表
    （token + 偏移/条目）；`Test-ReleaseArtifacts`：对 HAP zip 枚举 `entry/libs/*.so`
    条目（以及可选 `-Binary` 文件），解压到临时目录后逐 token 搜索并检查 zip 条目名
    不含 `libssl.so`/`libcrypto.so`；命中任一即打印 token/文件并 exit 1；HAP 缺少
    `libs/*` 视为失败（避免空扫伪造 PASS）。
  - `Invoke-HookScan`：`-StaticOnly` 仅跑静态；否则静态+产物，写
    `hook-scan-summary.json`（`mode`、`target`、`featuresClean`、`tokens`、
    `hits`、`checkedArtifacts`、`ok`）。`-SelfTest` 用合成字节（含/不含 token）验证
    正反判定。
  - token 为精确 ASCII 子串；不放宽集合。

### D6 Release 验证、首帧标记、性能基线与手工归档

- runner 首帧标记（非测试日志，release/debug 均输出）：
  - `examples/ohos/example-ohos-runner/src/lib.rs`：`static BOOT_INSTANT: OnceLock<Instant>`
    与 `pub(crate) fn mark_boot()`、`pub(crate) fn boot_elapsed_ms() -> u128`、纯函数
    `pub(crate) fn first_frame_message(elapsed_ms: u128) -> String`（返回
    `format!("first frame {elapsed_ms}ms")`）；`#[ability] fn openharmony` 入口调用
    `mark_boot()`。`boot_elapsed_ms()` 未标记时返回 0。由于 `main.rs` 以
    `#[path = "main.rs"] mod main_app;` 编入同一 lib crate，`pub(crate)` 最小可见性
    足够且不导出公开 API。
  - `src/main.rs` 的 `App`：`use_hook(|| harness::hilog::info(&first_frame_message(
    crate::boot_elapsed_ms())))`，保证首次组件渲染只记录一次。
  - `lib.rs` 单元测试 `first_frame_message_formats_ms` 覆盖 0、123。
- 新增 `scripts/ohos/release-smoke.ps1`（本地 Gate 2，不进入 hosted CI）：
  - 参数：`-OutDir`（默认 `artifacts/release-smoke`）、`-Package`（默认
    `example-ohos-runner`）、`-BundleId`（默认 `com.example.example_ohos_runner`）、
    `-AbilityName`（默认 `EntryAbility`）、`-Device`（可选，默认 hdc 首设备）、
    `-SigningDir`（可选，默认工作区 `../signing/example-ohos-runner`，只读）、
    `-SkipBuild`、`-HapPath`。
  - `Invoke-ReleaseBuild`：`dx build --platform ohos --release`（不传
    `--features autotest`）；签名配置仅在存在本地 `SigningDir` 时只读引用，绝不写入/
    复制到仓库或上传；无 signing 时保持 unsigned 并在安装前给出明确失败原因。
  - `Resolve-ReleaseHaps`：定位 signed/unsigned HAP；调用
    `scan-release-hooks.ps1 -Hap <hap> -Target <triple>` 必须通过，否则退出。
  - `Invoke-ReleaseInstallSmoke`：`hdc install -r <hap>`，`hdc shell aa start -a
    <AbilityName> -b <BundleId>`，等待 3s，`hdc shell pidof <BundleId>` 存活检查；
    `hdc shell hilog -x` 拉取含 tag `DioxusRunner` 的日志；断言：
    1. 无 `Error loading shared library`、`Fatal signal`、`panicked at`、`Abort message`；
    2. 含 `first frame <n>ms`（`\d+`）并提取 n 为 `firstFrameMs`；
    3. 运行期不得出现 autotest 执行标记（无 `TEST pass:`/`TEST SUMMARY:`）。
  - `Write-ReleaseSummary`：写 `release-summary.json`（`hapPath`、`bundleId`、
    `installed`、`launched`、`pidAlive`、`firstFrameMs`、`forbiddenHits`、
    `hookScanOk`、`ok`、`logPath`）与 `hilog.txt`；任一断言失败 exit 1，不写 `ok:true`。
  - 启动时间定义：`firstFrameMs` 由 runner 首帧日志提供（ability 启动到首次组件渲染）；
    对比 debug/release 在 `../notes/release-ohos.md` 表格记录（同设备/同包/各 ≥2
    次取中位数，方法写入 notes）。
- 可选性能基线（非门控）`scripts/ohos/perf-baseline.ps1`：
  - 参数：`-RunnerHilog`（release-smoke 生成的 hilog.txt）、`-RunnerReport`
    （`test-report.json`/ndjson 路径）、`-HelloLog`（hello-ohos 自检 hilog）、
    `-OutDir`（默认 `artifacts/perf`）。
  - `Read-FirstFrameMs`：正则 `first frame (\d+)ms` 取首个；缺失→`null` + reason。
  - `Read-IpcRoundtripMs`：解析 report 中 id 为 `core.eval_roundtrip` 与
    `eval.click_roundtrip` 的记录，取 `duration_ms`。
  - `Read-AssetBatchMs`：在 hello 日志 `asset[auto]: ok` 后的 JSON 片段上使用
    `"single"\s*:\s*\{[^}]*"ms"\s*:\s*(\d+)` 与
    `"concurrent"\s*:\s*\{[^}]*"ms"\s*:\s*(\d+)` 提取毫秒。
  - `Write-PerfSummary`：输出 `{firstFrameMs, ipc:{evalRoundtripMs,clickRoundtripMs},
    assets:{singleMs,concurrentMs}, skipped:[...]}`；缺失输入记录 `skipped` 且 exit 0
    （非门控）；输入存在但无法解析记录 reason 且 exit 0 但 `ok` 字段标明 false；
    不伪造数值。方法写入 notes：首帧（release-smoke）、IPC 往返（runner report
    `duration_ms`）、资产批量加载（hello-ohos 自检日志），不设阈值。
- 手工清单 `../notes/manual-tests-ohos.md`：
  - 在“九、Toolchain”后新增 `## 十、Release（发布构建核心功能）`，说明 release
    构建不含 runner autotest 钩子、不使用设备自动化脚本，按人工清单验收；7 行
    T0（无 T1）：
    | ID | 检查项 | 级别 | 步骤/判定 |
    |---|---|---|---|
    | `release.t0_startup` | 启动 | T0 | release HAP 安装并 `aa start` 后进入应用主界面 |
    | `release.t0_render` | 渲染 | T0 | 主界面/列表项完整显示，无空白或布局错乱 |
    | `release.t0_input` | 输入 | T0 | 点击列表项进入详情、返回正常 |
    | `release.t0_files` | 文件 | T0 | 文件选择/读写示例可完成选择与结果展示 |
    | `release.t0_clipboard` | 剪贴板 | T0 | 写入/读取剪贴板文本一致 |
    | `release.t0_menu` | 菜单 | T0 | 菜单栏弹出并触发菜单项 |
    | `release.t0_tray` | 托盘 | T0 | 托盘图标/菜单或状态栏项展示与交互 |
  - 重排为“十一、统计”“十二、执行记录”；更新 §1.4 章节列表与 §1.2 级别统计
    （Release T0=7/T1=0；总计 T0=25、T1=18、43 行）；执行记录追加 p8 Release 行
    （日期、设备、release 构建结果、7 行结果）。
  - 更新 `../notes/dioxus-ohos-implementation.md` 增加 p8 决策摘要（release profile、
    rustls、patches、CI 首跑修复）。

### D7 Fork CI 工作流、companion 依赖与首跑失败修复

- 新增 `.github/workflows/ohos-release.yml`（不替代 p7 `ohos-host.yml`；`ohos-host.yml`
  仅将 test 步骤追加 `-- --nocapture` 以显示 Skip 理由，触发/矩阵/命令语义不变）：
  - 触发：`push` branches `gate/**`、`ours/**`；tags `ohos-*`；`pull_request`；
    `workflow_dispatch`；`permissions: contents: read`；concurrency 同 p7（同 ref
    取消进行中）。
  - Job `patch-validation`（`ubuntu-latest`，timeout 15）：`actions/checkout`
    `fetch-depth: 0`；`pwsh ./scripts/ohos/validate-patches.ps1`（完整重放+新鲜度；
    无需 Rust/系统库/依赖物化）。
  - Job `static-release-checks`（`ubuntu-latest`，timeout 20）：
    checkout dioxus 到 `ws/dioxus`；按 p7 相同逻辑从
    `vars.OHOS_DEPS_REPO`（+`vars.OHOS_DEPS_REF`）或 `vars.OHOS_DEPS_ARCHIVE_URL`
    物化 `ws/deps-tauri3` 并校验 4 个路径：`tao/Cargo.toml`、`wry/Cargo.toml`、
    `openharmony-ability/crates/ability/Cargo.toml`、
    `openharmony-ability/crates/derive/Cargo.toml`，缺失 `::error::` 快速失败；
    安装 Rust 1.94.0（含 `aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、
    `x86_64-unknown-linux-ohos` targets）与 cache；运行
    `pwsh ./scripts/ohos/check-tls-matrix.ps1` 与
    `pwsh ./scripts/ohos/scan-release-hooks.ps1 -StaticOnly`；不安装 OHOS SDK、不运行
    hdc/设备。
  - Job `release-sdk`（可选自建 runner）：
    `if: ${{ vars.OHOS_SELF_HOSTED == 'true' }}`，`runs-on: [self-hosted, ohos]`，
    timeout 60；checkout；相同方式物化 deps；运行
    `pwsh ./scripts/ohos/build-multiarch.ps1 -Release -Architectures
    "aarch64-unknown-linux-ohos,armv7-unknown-linux-ohos,x86_64-unknown-linux-ohos"
    -OutDir artifacts/release-sdk`；从 `artifacts/release-sdk/summary.json` 取各
    HAP 运行 `scan-release-hooks.ps1 -Hap <path> -Target <triple>`；上传 unsigned
    HAP/summary 为 artifact（不包含任何签名材料）；脚本不读取签名目录。
  - 上游 `main.yml`/`merge.yml`/`publish.yml` 与 p7 `ohos-host.yml` 结构不动（除
    test `--nocapture`）。
- 首跑失败修复 1（fmt）：只运行 `cargo fmt --all` 修复 7 个文件
  （`examples/08-apis/{custom_menu.rs,multiwindow_with_tray_icon.rs,notification.rs,
  shortcut.rs}`、`examples/ohos/example-ohos-runner/src/tests/notification.rs`、
  `examples/ohos/hello-ohos/src/lib.rs`、`packages/desktop/src/notification.rs`）；
  不新增/修改 rustfmt 配置；CI 与上游 `main.yml` 一致固定 Rust 1.94.0；本地验证
  `cargo fmt --all -- --check`（安装 1.94.0 时 `rustup run 1.94.0 cargo fmt --all
  -- --check`）。
- 首跑失败修复 2（OHOS harness skip）：
  - `packages/cli/src/build/ohos.rs` 新增可注入纯函数：
    - `pub(crate) fn resolve_ohos_native_root_with(env: impl Fn(&str) -> Option<PathBuf>,
      autodetect: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf>`：完整复刻
      `get_ohos_tools` 的 env 优先级（`OHOS_SDK_NATIVE` → `OHOS_NDK_HOME` →
      `OHOS_SDK_HOME` → `DEVECO_SDK_HOME` 经 `resolve_ohos_native_root`）再
      `autodetect()`；`get_ohos_tools` 改为调用它保持行为。
    - `pub(crate) fn ohos_harness_skip_reason_with(env, autodetect, is_dir) ->
      Option<&'static str>`：native root 为 Some 且 `is_dir(root.join("llvm/bin"))`
      为 true 返回 `None`；否则返回
      `Some("OHOS SDK toolchain not available; set OHOS_SDK_NATIVE, OHOS_NDK_HOME,
      OHOS_SDK_HOME, or DEVECO_SDK_HOME")`。
    - `pub(crate) fn ohos_harness_skip_reason() -> Option<&'static str>`：用真实
      `var_or_debug`、`autodetect_ohos_native_root` 与 `Path::is_dir` 调用 `_with`。
  - `packages/cli/src/test_harnesses.rs` 新增
    `fn skip_ohos_harness_if_unavailable(case: &str) -> bool`：调用
    `crate::build::ohos::ohos_harness_skip_reason()`，Some 时
    `println!("SKIP {case}: {reason}")` 并返回 true；在 `harness-mobile-cdylib` 回调
    开头与 `harness-fullstack-multi-target` 的 `--ohos` 回调开头调用，true 即 return。
    有 SDK 时 false，原断言 `BundleFormat::Ohos`/`TargetKind::CDyLib`/
    `executable_name() == "harness_mobile_cdylib"` 与 triple 断言不变。
  - `ohos.rs` 新增 UT：
    - `ohos_harness_skip_reason_missing_sdk_is_reported`：env 全 None、autodetect None
      → Some 且消息含 `OHOS_SDK_NATIVE`；
    - `ohos_harness_skip_reason_detects_ohos_sdk_env`：env `OHOS_SDK_NATIVE` 返回
      临时 `native` 路径、其 `llvm/bin` 存在、is_dir = `Path::is_dir` → None；
    - `ohos_harness_skip_reason_autodetect_path`：env None、autodetect 返回临时
      native（含 `llvm/bin`）→ None；
    - `ohos_harness_skip_reason_ignores_incomplete_sdk`：env 指向无 `llvm/bin` 的路径
      → Some；
    - `resolve_ohos_native_root_prefers_env_over_autodetect`：env 与 autodetect 都
      返回值时取 env。
  - 上述新 UT 位于 `packages/cli/src/build/ohos.rs::tests`，被现有
    `cargo test -p dioxus-cli --bin dx`（p7 `ohos-host.yml` test job）自动执行。
  - `ohos-host.yml` test 命令追加 `-- --nocapture` 以便 CI 日志出现 `SKIP` 行。
- companion `deps-tauri3` 发布/变量文档（写入 `../notes/ohos-setup.md`，PM 执行）：
  - 建仓 `ljy9812/deps-tauri3`（或 release 归档）：从工作区 `deps-tauri3/` 复制
    `tao/`、`wry/`、`openharmony-ability/`，新建 `UPSTREAM_PINS.md` 记录 pins
    （tao `ff4bd4ea`、wry `22b3af7`、ability `d723ff89` 与日期）；`git init/commit/push`
    并打 tag（如 `pins-20261218`）；或 `git archive --format=tar.gz
    --prefix=deps-tauri3/ ...` 上传 release 资产。
  - fork 变量（无 secret）：
    `gh variable set OHOS_DEPS_REPO --repo ljy9812/dioxus --body
    "https://github.com/ljy9812/deps-tauri3.git"`；
    `gh variable set OHOS_DEPS_REF --repo ljy9812/dioxus --body "<commit sha>"`；
    或 `gh variable set OHOS_DEPS_ARCHIVE_URL --repo ljy9812/dioxus --body
    "<tar.gz url>"`；可选 `gh variable set OHOS_SELF_HOSTED --repo ljy9812/dioxus
    --body "true"`（仅自建 runner 可用时）。
  - 文档记录首跑（run 50247271216）：check/clippy 通过；fmt 7 文件失败；test
    `run_harness` 1 failed（169 passed）；修复项与复跑清单（PM 推送后四 job 全绿才
    记录通过，不预先宣称）；签名材料只在本地 `../signing`，从不进入 fork/CI。
- CI 与 Gate 2 分工：hosted CI = `patch-validation` + `static-release-checks`；
  self-hosted 可选 = unsigned release/multiarch build + 产物 hook scan；设备安装、
  release-smoke T0、手工核心清单始终本地 Gate 2 人工触发。

### 文件粒度规划

- 所有新脚本位于 `scripts/ohos/`，每脚本按单一职责拆分纯函数（解析/校验）与
  Invoke/Write 流程，单文件预计 120–300 行，不超过 600 行；不按行数机械拆分。
- Rust 修改均为局部函数/测试：`ohos.rs` 保持 SDK 工具与测试（预计 < 500 行），
  `request.rs` 仅删除 OHOS OpenSSL 分支，`test_harnesses.rs` 仅增加 skip 调用，
  runner 文件新增少量函数；无新模块或 crate 边界变化。
- 文档与补丁目录按能力拆分：`patches/{README.md,UPSTREAM_MATRIX.md,manifest.json,
  v0.7.11/*.patch,upstream/*.md}`；`../notes/release-ohos.md` 为 p8 汇总文档。

## Risks and Trade-offs

- [strip 后动态符号缺失导致 NAPI 模块加载失败] → 先采用 `strip="symbols"` 并在真机
  release-smoke 校验；失败回退 `strip="debuginfo"`，记录 hilog 证据。
- [panic=abort 破坏 ability 的 catch_unwind 隔离] → 不默认采用；仅评估 profile 量化，
  决策写入 `release-ohos.md`。
- [rustls 引入 ring 增加交叉编译复杂度/体积] → 仅 OHOS target 启用且 workspace 统一
  provider；用 `check-tls-matrix.ps1` + 多架构构建验证；若 ring OHOS 交叉编译失败，
  回退评估 `rustls-tls-native-roots` 但在 notes 记录并保留无 OpenSSL 目标。
- [移除 OHOS OpenSSL 后某第三方依赖仍依赖 openssl-sys] → 矩阵脚本与 cargo tree 强制
  无 `openssl-sys`；失败即暴露，不静默恢复预编译件；当前树无此依赖。
- [armv7/x86_64 SDK sysroot 缺失或 ELF 校验跨平台工具缺失] → 前置检查 fail-fast；
  ELF machine 直接读字节不依赖外部 readelf；文档声明仅 arm64 真机。
- [patches 系列与分支漂移] → CI `patch-validation` 新鲜度校验 + 清单 SHA256；补丁
  生成在代码提交后执行；失败提示运行 `generate-patches.ps1`。
- [fmt 在 1.94/1.95 差异回归] → CI 固定 1.94.0（与上游 main.yml 一致），不靠本地
  新版本；修复后本地+CI 双验证；后续升级 Rust 作为独立变更。
- [harness skip 掩盖真实失败] → 跳过条件仅限 native root 缺失/不完整，打印明确
  理由与缺失变量；有 SDK 时仍执行原断言；纯函数 UT 覆盖缺失/SDK/自动探测/不完整/
  优先级；CI 日志 `--nocapture` 可见。
- [签名材料误入 CI/仓库] → 所有 CI 脚本不读签名目录，产物只 unsigned；release-smoke
  仅本地只读复用；PM 检查 `.gitignore`/PR 不含 signing；文档强调无 secret。
- [自建 runner job 被误当设备门禁] → 明确仅 build，无 hdc/设备步骤；设备保持 Gate 2。
- [fork 复跑结果未出即宣称通过] → notes 只记录首跑事实与复跑清单；通过结论需实际
  run 结果回填（PM 执行推送）。

## Migration Plan

1. 先落 Rust 变更与脚本/CI：profiles 与 Cargo target 表 → 移除 OHOS OpenSSL 与更新
   工作区脚本/文档 → 钩子门控与 runner 首帧 → fmt 修复与 harness skip/UT。
2. 代码提交后（commit/push 由 PM/实现流程执行），运行 `generate-patches.ps1` 写入
   `patches/v0.7.11` 与 manifest，并运行 `validate-patches.ps1` 全量重放/新鲜度。
3. 本地验证：`cargo fmt --all -- --check`、`cargo test -p dioxus-cli --bin dx
   -- --nocapture`（无 SDK 环境验证 skip；有 SDK 验证原断言）、`check-tls-matrix.ps1`、
   `scan-release-hooks.ps1 -StaticOnly`、多架构 build-only、release 构建 + 产物扫描、
   release-smoke（本地签名只读）+ perf-baseline，结果写入 notes/手工清单。
4. PM 推送 fork 分支并复跑 `ohos-host.yml` 与 `ohos-release.yml`（含 companion 变量
   配置），实际结果回填 notes；不伪造 PASS。

## Open Questions

- 无阻塞问题。需要 PM 执行的事项：创建 `ljy9812/dioxus` fork/推送分支、准备
  `ljy9812/deps-tauri3` 仓库或归档并设置 Actions 变量、在真机执行 release T0 手工
  清单与复跑 CI（设计不执行 commit/push/远端操作）。

## Test Design

### 测试策略

- Rust 单元测试：`packages/cli/src/build/ohos.rs::tests`（TLS/OpenSSL/patch manifest
  契约、harness skip 纯函数）、`examples/ohos/example-ohos-runner/src/lib.rs` 的
  `first_frame_message_formats_ms`；既有 `cargo test -p dioxus-cli --bin dx` 与
  `-p dioxus-desktop --lib` 继续执行。
- 脚本自测/集成：`scripts/ohos/*.ps1` 的 `-SelfTest` 合成正反输入及针对真实
  artifact/仓库的端到端校验（validate-patches 重放、TLS 矩阵 cargo tree、钩子扫描
  HAP、体积测量、多架构校验、release-smoke 本地设备）。
- 文档/手工检查：notes 章节、统计重排、补丁 README/上游文档用固定文本断言；
  Release 核心功能 7 行在真机人工执行并归档。
- 非门控：perf-baseline 记录性指标，不设阈值、不阻塞 CI。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---|---|---|---|
| 默认 release profile 组合 | `scripts/ohos/measure-size.ps1::Test-ReleaseProfileSettings` | script | 四项断言通过：`inherits="release"`、`incremental=false`、`lto="thin"`、`codegen-units=1`、`strip="symbols"`、无 `panic` 键 [来源: 根 Cargo.toml 既有 profile + dx `profile_args`/`get_strip_setting` 源码:3907-3946,2940-2977] |
| 评估 profile 不改变默认 panic 策略 | `scripts/ohos/measure-size.ps1::Test-ReleaseProfileSettings` | script | `ohos-release-fat.lto=true`、`ohos-release-abort.panic="abort"` 被识别；release-ohos.md 记录 abort 拒绝理由引用 `MainThreadTask::execute` 的 `catch_unwind`（`deps-tauri3/.../ability/src/bridge/runtime.rs`） |
| 体积测量脚本输出与缺失产物失败 | `scripts/ohos/measure-size.ps1::Measure-HapEntries`, `scripts/ohos/measure-size.ps1::Invoke-SizeMeasurement` | script | 合成 HAP（含 `libs/arm64-v8a/libx.so` 100 字节）→ `cdylibBytes=100`、`libs[0].uncompressedBytes=100`、`libs[0].name="libx.so"`；不存在 HAP → exit 1 并输出路径 |
| 组合评估与基线对比入档 | `../notes/release-ohos.md` doc check | doc | 表含 debug/release/fat/abort 四行及 HAP/cdylib/构建 ms；注明参考基线 debug HAP 33.5 MB / cdylib 67.7 MiB（roadmap.md:571）与本机实测值；包含 panic=abort 不采用结论 |
| OHOS target 使用 rustls 且无 native-tls/openssl | `packages/cli/src/build/ohos.rs::tests::ohos_cargo_target_uses_rustls_without_native_tls`, `packages/cli/src/build/ohos.rs::tests::devtools_cargo_target_uses_rustls`, `scripts/ohos/check-tls-matrix.ps1::Test-TreeFeatureExpectations` | unit/script | desktop/devtools OHOS cfg 块含 `rustls-tls-webpki-roots` 与 `rustls = { workspace = true }`；树含 `tungstenite feature "rustls-tls-webpki-roots"` + ring，无 `native-tls`/`openssl-sys`；合成反例含 `native-tls` → false [来源: tungstenite 0.28 Cargo.toml + workspace Cargo.toml rustls deps] |
| 非 OHOS 与 Android TLS 行为不变 | `scripts/ohos/check-tls-matrix.ps1::Test-TreeFeatureExpectations` | script | host 树含 `tungstenite feature "native-tls"`；Android 树不含 `native-tls` 与 `rustls-tls-webpki-roots` 特征；Android 桌面 Cargo cfg 无 features [来源: 现状 Cargo.toml target 表] |
| OHOS OpenSSL 预编译件与注入路径移除 | `packages/cli/src/build/ohos.rs::tests::ohos_openssl_prebuilt_asset_removed` + `request.rs`/`ohos.rs` grep check | unit/script | `packages/cli/assets/ohos/prebuilt/openssl-3.4.0-dev-ohos-1.tar.gz` 不存在；`ohos.rs`/`request.rs` 不再含 `OhosTools::openssl_`/`unpack_prebuilt_openssl` 的 Ohos 分支/OHOS 环境 `OPENSSL_DIR`/`OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS` 注入；`host-check.ps1`/`run-ut-ohos.ps1` 无 OPENSSL 预编译块 |
| Android OpenSSL 路径保留 | `request.rs` grep check | script | `prepare()` 仍有 `BundleFormat::Android => AndroidTools::unpack_prebuilt_openssl()`；`bundle_openssl_lib_dir` Android 分支仍返回 `Some`；Android 环境/复制逻辑保留 [来源: request.rs:1059-1063,1650-1670,1539-1576] |
| TLS 矩阵脚本通过/失败语义 | `scripts/ohos/check-tls-matrix.ps1::Test-TreeFeatureExpectations` + `-SelfTest` | script | 4 组正例全 true；缺 `rustls-tls-webpki-roots`（OHOS）、多出 `native-tls`（OHOS）或 `openssl-sys`（OHOS）的反例 false；真实运行失败 exit 1 |
| Cargo 契约 UT | `ohos_cargo_target_uses_rustls_without_native_tls`, `devtools_cargo_target_uses_rustls` | unit | 读取真实 Cargo.toml 通过；若把 OHOS tungstenite 改回 plain 则 UT 失败 |
| Hot reload 与 wry TLS 边界文档 | `../notes/release-ohos.md`/`../notes/dioxus-ohos-implementation.md` doc check | doc | 记录 `ws://127.0.0.1` + `/_dioxus` 链路与 rport；wry 无 TLS 后端、`with_https_scheme` 非 TLS、因此不修改 wry [来源: packages/desktop/src/app.rs, packages/desktop/src/edits.rs, deps-tauri3/wry] |
| 默认架构与产物目录 | `scripts/ohos/build-multiarch.ps1` default parameter check + `Write-MultiarchSummary` | script | 未传 `-Architectures` 时仅处理 `armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`；输出目录 `OutDir/<triple>/`，summary 含每项 `triple/abi/hapPath/unsigned/elfMachine/ok` |
| 前置缺失快速失败 | `scripts/ohos/build-multiarch.ps1::Test-MultiarchPrereqs` | script | rustup 缺 target 或 SDK 无 `arm-linux-ohos`/`x86_64-linux-ohos`/`aarch64-linux-ohos` sysroot 或 linker 缺失 → 列出缺项并 exit 1，不跳过、不开始构建 |
| ELF 与 ABI 校验失败语义 | `scripts/ohos/build-multiarch.ps1::Test-HapAbiEntries` | script | 三值正例：`libs/armeabi-v7a/*.so` `e_machine=40` 通过、`libs/arm64-v8a/*.so` `e_machine=183` 通过、`libs/x86_64/*.so` `e_machine=62` 通过；交叉反例：x86_64 目录放 40 或 arm64-v8a 放 62 → exit 1 报期望/实际；无匹配 ABI 条目 → 失败 [来源: ELF spec e_machine 值 40/183/62] |
| 无签名构建不读取签名材料 | `scripts/ohos/build-multiarch.ps1::Test-SigningMaterialUntouched` | script | 无 `../signing` 时通过；存在时构建前后 mtime/文件列表不变；CI artifact 只含 unsigned HAP/summary |
| arm64 真机豁免文档 | `../notes/release-ohos.md` doc check | doc | 明确 armv7/x86_64 仅 build-only 无真机/模拟器；设备仅 arm64 |
| 补丁系列范围与 manifest 字段 | `patches/manifest.json` inspection + `scripts/ohos/generate-patches.ps1::Invoke-PatchGeneration -Check` | script | 补丁只触及 `includedPaths`；manifest 含 schemaVersion=1、branch=`ours/ohos/v0.7.11`、upstream tag=`v0.7.11` 且 commit=`git rev-parse v0.7.11^{commit}`（40 位，基线 `0527dab1d*`）、sourceCommit、按序 patches+sha256、upstreamMatrix、unsupportedFeatures、upstreamDocs；序列非空；`-Check` 一致 exit 0，陈旧 exit 1 |
| 分支与版本命名策略 | `patches/README.md` doc check + `scripts/ohos/validate-patches.ps1::Test-PatchManifest` | doc/script | README 含 `ours/ohos/vX.Y.Z` 规则与当前 `ours/ohos/v0.7.11`；branch 格式反例 `ohos/v0.7.11` → manifest 校验失败 |
| 版本矩阵与 0.8 重放步骤 | `patches/UPSTREAM_MATRIX.md`/`patches/README.md` doc check | doc | 矩阵含 v0.7.11 supported、v0.7.10 unsupported、v0.8.x unsupported；README 含 fetch tags → 新分支 → `git am --3way` → host/OHOS 验证 → generate-patches → validate → 更新 pin/矩阵 七步 |
| 清单校验失败语义 | `scripts/ohos/validate-patches.ps1::Test-PatchManifest` | script | 分别构造反例：篡改一字节 patch sha256 → exit 1 报文件；缺 0001 patch 或多余 patch → exit 1；缺 rwh_04 或缺 rwh_05 → exit 1；缺 README → exit 1；缺 UPSTREAM_MATRIX → exit 1 |
| 重放与新鲜度校验 | `scripts/ohos/validate-patches.ps1::Test-PatchReplay`, `scripts/ohos/validate-patches.ps1::Test-PatchFreshness` | script | 当前系列在 v0.7.11 worktree `git am --3way` 成功且 `git diff HEAD <sourceCommit> -- <includedPaths>` 为空；源 repo 工作区或 HEAD 对 includedPaths 有新改动使 freshness 失败；worktree 清理成功 [来源: 本设计 D4 语义] |
| manifest 契约 UT | `packages/cli/src/build/ohos.rs::tests::ohos_patch_manifest_contract` | unit | 读取 `patches/manifest.json` 断言 schemaVersion=1、seriesDir=`patches/v0.7.11`、patches 非空、`v0.7.11` supported、unsupportedFeatures 含 `rwh_04`/`rwh_05` |
| 上游化 checklist 文档 | `patches/upstream/tao-wry-ability.md` doc check | doc | 含标准 cfg 审计（`target_env = "ohos"`）、tao/wry/ability 各自文件/现状/动作/验证项；声明不修改 `deps-tauri3` |
| rwh_04/rwh_05 不支持声明 | `patches/upstream/rwh-04-05.md` + manifest check | doc/unit | 文档明确 rwh_04/rwh_05 不支持、支持 rwh_06；manifest `unsupportedFeatures` 恰含 `rwh_04`、`rwh_05` |
| 钩子门控收窄 | `menu_model.rs` grep + `cargo test -p dioxus-desktop --lib` | script/unit | `simulate_click_error` 的 cfg 为 `any(all(feature="autotest", target_env="ohos"), test)`；其他 `simulate_*`/`query_*` 公开函数均带 autotest+ohos 门控；desktop lib 测试通过 |
| 无 autotest 特性解析 | `scripts/ohos/scan-release-hooks.ps1::Get-RunnerResolvedFeatures` | script | 无 `--features autotest` 的 tree 输出不含 `dioxus feature "autotest"`/`dioxus-desktop feature "autotest"`→ featuresClean=true；分别构造含这两行的反例 → 失败 |
| 静态扫描通过/失败语义 | `scripts/ohos/scan-release-hooks.ps1 -StaticOnly` | script | 当前树通过 exit 0、summary `featuresClean=true`；合成 tree 含 `dioxus-desktop feature "autotest"` 或 cargo tree 失败 → exit 1 |
| 产物扫描通过/失败语义 | `scripts/ohos/scan-release-hooks.ps1::Find-ForbiddenStrings`, `scripts/ohos/scan-release-hooks.ps1::Test-ReleaseArtifacts` | script | token 逐值正例：合成字节分别含 `simulate_menu_click`、`query_menu_items`、`query_statusbar_items`、`simulate_click_error`、`DIOXUS_AUTOTEST`、`libssl.so`、`libcrypto.so` → 各命中并 exit 1；负例：仅含 `harmless_symbol` 的 `.so` + 无禁止条目的 HAP → 通过；HAP 无 `libs/*` 条目 → 失败；`libssl.so`/`libcrypto.so` zip 条目名 → 失败 [来源: menu_model.rs/menubar.rs/trayicon.rs 门控 hook 名 + TLS 移除目标] |
| 验证证据入档 | `../notes/release-ohos.md` doc check | doc | 记录静态扫描命令/结果与 release HAP 产物扫描结果（token 集合、命中 0、HAP 路径） |
| release-smoke 流程与首帧标记 | `examples/ohos/example-ohos-runner/src/lib.rs::first_frame_message_formats_ms`, `scripts/ohos/release-smoke.ps1::Invoke-ReleaseInstallSmoke` | unit/script | `first_frame_message(0)="first frame 0ms"`、`first_frame_message(123)="first frame 123ms"`；日志匹配 `first frame \d+ms` 且无 `TEST SUMMARY:`；summary `ok=true` 才成功 |
| 冒烟失败语义不伪造 PASS | `scripts/ohos/release-smoke.ps1::Write-ReleaseSummary` 负例 | script | 分别缺 `first frame` 或含 `Error loading shared library` → exit 1，summary `ok=false`；不生成通过标志 |
| 体积启动对比与性能基线方法 | `scripts/ohos/perf-baseline.ps1::Read-FirstFrameMs`, `scripts/ohos/perf-baseline.ps1::Read-IpcRoundtripMs`, `scripts/ohos/perf-baseline.ps1::Read-AssetBatchMs` | script | 合成 hilog `first frame 321ms`→321；report `{id:"core.eval_roundtrip",duration_ms:12}`→12 与 `{id:"eval.click_roundtrip",duration_ms:34}`→34；hello 日志 `"single":{...,"ms":45}`→45 与 `"concurrent":{...,"ms":67}`→67；缺失输入记 `skipped` 且 exit 0；notes 记录三指标方法与非门控说明 [来源: runner tests/mod.rs IDs + hello-ohos main.rs 日志格式] |
| 手工 Release 章节与统计更新 | `../notes/manual-tests-ohos.md` doc check | doc | 存在 `## 十、Release（发布构建核心功能）` 与 7 个 T0 ID（`release.t0_startup`/`render`/`input`/`files`/`clipboard`/`menu`/`tray`）；章节顺序 Release→十一、统计→十二、执行记录；§1.4 列表含 Release；统计 Release T0=7/T1=0，总计 T0=25/T1=18/43；§1.2 说明 release 无 runner autotest [来源: 现文档统计 T0=18/T1=18/36] |
| 执行记录归档 | `../notes/manual-tests-ohos.md` 执行记录 doc check | doc | 追加 p8/Release 行含日期、设备、release 构建与 7 行结果（未执行前记录待执行，不伪造通过） |
| 工作流触发与 hosted jobs | `.github/workflows/ohos-release.yml` inspection | script | 含 push `gate/**`/`ours/**`、tags `ohos-*`、pull_request、workflow_dispatch；jobs `patch-validation` 与 `static-release-checks` 在 `ubuntu-latest`；后者物化 deps 并跑 `check-tls-matrix.ps1`、`scan-release-hooks.ps1 -StaticOnly`；无 hdc/设备步骤 |
| 可选 self-hosted job 守门 | `.github/workflows/ohos-release.yml` inspection | script | 存在 `if: ${{ vars.OHOS_SELF_HOSTED == 'true' }}` 的 `release-sdk`，`runs-on: [self-hosted, ohos]`，运行 `build-multiarch.ps1 -Release` 与 HAP hook scan，仅 build 无 hdc |
| 不修改上游工作流与 p7 host 语义 | git diff check + workflow inspection | script | `main.yml`/`merge.yml`/`publish.yml` 与基线无 diff；`ohos-host.yml` 除 test 命令追加 `-- --nocapture` 外无 diff（触发/矩阵/命令保持） |
| companion 发布与变量步骤 | `../notes/ohos-setup.md` doc check | doc | 含 `ljy9812/deps-tauri3` 目录/归档/新建 `UPSTREAM_PINS.md` pin 流程（tao `ff4bd4ea`、wry `22b3af7`、ability `d723ff89`）、`gh variable set OHOS_DEPS_REPO/OHOS_DEPS_REF/OHOS_DEPS_ARCHIVE_URL/OHOS_SELF_HOSTED` 命令、无 secret/签名材料说明 |
| 变量未配置快速失败 | `.github/workflows/ohos-release.yml` inspection / `static-release-checks` steps | script | 物化步骤校验 4 个 Cargo.toml（`tao/Cargo.toml`、`wry/Cargo.toml`、`openharmony-ability/crates/ability/Cargo.toml`、`.../derive/Cargo.toml`）；缺失时 `::error::` 并失败；`OHOS_DEPS_REPO` 与 `OHOS_DEPS_ARCHIVE_URL` 均空快速失败，不 skip |
| CI 无签名材料与 unsigned 产物 | workflow + scripts inspection | script | 新工作流无 secret 引用、无 `signing` 路径；`build-multiarch.ps1` 输出 unsigned；artifact 上传仅 HAP/summary |
| 设备步骤保持 Gate 2 | workflow + notes check | doc | `ohos-release.yml`/`ohos-host.yml` 无 `hdc install`/`aa start`；notes 明确 release-smoke 与手工 T0 为本地 Gate 2 |
| fmt 7 文件与 1.94.0 一致 | `cargo fmt --all -- --check`（1.94.0 / 本地） | script | 7 个文件格式化后 `cargo fmt --all -- --check` 无 diff；`ohos-host.yml` Rust 版本保持 `1.94.0`（与上游 main.yml 一致）；无 rustfmt 配置变更 [来源: fork 首跑 run 50247271216] |
| 无 SDK 时跳过 OHOS harness 并打印理由 | `packages/cli/src/build/ohos.rs::tests::ohos_harness_skip_reason_missing_sdk_is_reported`, `packages/cli/src/build/ohos.rs::tests::ohos_harness_skip_reason_ignores_incomplete_sdk`, `packages/cli/src/test_harnesses.rs::skip_ohos_harness_if_unavailable` | unit/integration | env/autodetect 无 SDK → Some 含 `OHOS_SDK_NATIVE`；不完整 SDK → Some；测试输出含 `SKIP harness-mobile-cdylib: OHOS SDK toolchain not available`；`cargo test ... -- --nocapture` 在无 SDK 环境通过 |
| 有 SDK 时保留 OHOS 断言 | `packages/cli/src/build/ohos.rs::tests::ohos_harness_skip_reason_detects_ohos_sdk_env`, `packages/cli/src/build/ohos.rs::tests::ohos_harness_skip_reason_autodetect_path`, `packages/cli/src/build/ohos.rs::tests::resolve_ohos_native_root_prefers_env_over_autodetect` + 原始回调 | unit/integration | 有效 env 或 autodetect → None（不跳过）；env 优先于 autodetect；有 SDK 环境 `harness-mobile-cdylib` 断言 `BundleFormat::Ohos`/`TargetKind::CDyLib`/`harness_mobile_cdylib` |
| fork 复跑验证与不伪造结论 | `../notes/ohos-setup.md` 首跑/复跑 doc check | doc | 记录首跑 run 50247271216 事实（check/clippy 通过、fmt 7 文件失败、test 169 passed/1 failed）；复跑清单要求 PM 推送后实际四 job 全绿再记录，不预写通过 |

### 测试基础设施

- Fixtures：`tempfile::tempdir`（已有依赖）创建临时 SDK 目录模拟 `llvm/bin`；合成
  字节/HAP zip 用于 hooks 扫描与 size/ELF 校验；`check-tls-matrix.ps1 -SelfTest`、
  `scan-release-hooks.ps1 -SelfTest`、`measure-size.ps1 -SelfTest`、
  `build-multiarch.ps1 -SelfTest` 内置合成文本/字节。
- Shared：`scripts/ohos/*.ps1` 的纯函数（`Test-PatchManifest`、`Test-TreeFeatureExpectations`、
  `Find-ForbiddenStrings`、`Test-HapAbiEntries`、`Read-FirstFrameMs` 等）作为脚本级
  测试入口；Rust 测试复用 `packages/cli/src/build/ohos.rs::tests`。
- 外部依赖：Rust 1.94.0（CI）、PowerShell 7（`pwsh`，GitHub Ubuntu 预装/本地）、
  git（补丁重放）、OHOS SDK 与 `hdc`（仅本地多架构/release-smoke Gate 2）；
  `deps-tauri3` 快照由 CI 变量物化。

## Task Signals

tags: [ohos]
routed_skills: [rust-ohos]
