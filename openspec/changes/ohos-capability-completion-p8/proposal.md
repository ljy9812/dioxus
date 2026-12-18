# Proposal — ohos-capability-completion-p8

## Why

Phase 8 是 master roadmap 的最后一个 phase（W6），范围差距 #1（dioxus 自身 OHOS 补丁上游化）、
#15（release profile/体积）、#26（rustls 替换 OpenSSL）、#29 CI 收尾、#30（多架构）与 #31
（性能基线），对应 SC1–SC7。前序 p1–p7 已打通 OHOS 构建、运行、设备自动化与 host CI，但当前：

- OHOS 没有专用 release profile 与体积基线；默认 release 开 `incremental`，未对
  LTO/codegen-units/strip/panic 组合作出取舍与实测。
- 上游 CLI 仍内嵌并解包 OHOS 预编译 OpenSSL（约 8 MB），桌面端 OHOS target 依赖 plain
  tungstenite 无 TLS；`native-tls` 在 host 保留，OHOS 需要统一到 rustls。
- 只有 arm64 真机构建路径，armv7/x86_64 未形成可执行的 build-only 冒烟。
- dioxus fork 的 OHOS 代码改动散落在分支上，没有可重放的 patch 系列、版本矩阵与上游化
  素材；`rwh_04`/`rwh_05` 支持边界未文档化。
- release 构建移除 `autotest` 后的测试钩子泄漏没有静态/产物验证；release HAP 的安装与
  T0 冒烟、体积/启动对比与手工核心功能清单尚未归档；无性能基线记录方法。
- `.github/workflows/ohos-host.yml` 在 fork 首跑上 check/clippy 通过，但 fmt job 因 7 个
  文件未格式化失败；test job 的 `test_harnesses::run_harness` 在无 OHOS SDK 的 Ubuntu runner
  上因 `harness-mobile-cdylib` 的 `dx build --ohos` 返回 `Err` 失败（169 passed / 1 failed）。
  这两项真实失败需要在 p8 的 CI 收尾中修复，不能伪造 PASS。
- 尚未提供 fork 可复跑的 release/patch/多架构 CI 工作流，以及 companion `deps-tauri3` 的
  发布与变量配置说明。

## What Changes

- **Release profile 与体积评估**（`Cargo.toml`、`scripts/ohos/measure-size.ps1`）：
  - 新增 `[profile.ohos-release]`（继承 `release`，`incremental=false`、`lto="thin"`、
    `codegen-units=1`、`strip="symbols"`），并新增仅用于评估的
    `[profile.ohos-release-fat]`（`lto=true`）与 `[profile.ohos-release-abort]`
    （`panic="abort"`）；默认不启用 abort（ability bridge 使用 `catch_unwind`）。
  - 体积脚本测量 debug/release/fat/abort 组合的 cdylib、HAP 与依赖库体积并输出
    summary/markdown；与 debug 基线（HAP 33.5 MB / cdylib 67.7 MiB）对比入档。
- **rustls 替换 OpenSSL**（`packages/desktop/Cargo.toml`、`packages/devtools/Cargo.toml`、
  `packages/cli/src/build/ohos.rs`、`packages/cli/src/build/request.rs`、CLI assets）：
  - OHOS target 的 desktop 与 devtools tungstenite 启用
    `rustls-tls-webpki-roots`，并直接依赖 workspace `rustls`（ring + tls12 provider）统一
    provider；非 OHOS desktop 保持 `native-tls`，Android 与 host devtools 保持 plain ws。
  - 移除 `OhosTools` 的 OpenSSL 预编译件方法与 7.99 MB 归档、`prepare()`/`write_frameworks`
    的 OHOS OpenSSL 分支与链接/环境注入（保留 Android 行为）；更新工作区
    `../scripts/host-check.ps1`、`../scripts/run-ut-ohos.ps1` 的 OPENSSL 环境块。
  - 新增 `scripts/ohos/check-tls-matrix.ps1` 与 `ohos.rs::tests` 契约 UT；文档记录
    hot reload 链路（本地 `ws://`）与 wry 无 TLS 后端的边界。
- **多架构 build-only 冒烟**（`scripts/ohos/build-multiarch.ps1`）：
  - 支持 `armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`（可选 aarch64），前置检查
    rustup target 与 SDK sysroot/linker，构建 unsigned HAP，校验 ABI 目录与 ELF machine，
    输出 summary；不要求设备、不读取签名材料，arm64 真机豁免入档。
- **`patches/` 补丁栈与上游化**（仓库新增 `patches/`、`scripts/ohos/{validate-patches,generate-patches}.ps1`）：
  - `patches/v0.7.11/*.patch` 为 `git format-patch` 生成的可重放系列（仅代码路径
    `Cargo.toml`/`Cargo.lock`/`.gitignore`/`packages`/`examples`），`patches/manifest.json`
    记录上游 tag/commit、源 commit、系列 SHA256、支持矩阵、rwh 不支持清单；
    `patches/README.md`/`UPSTREAM_MATRIX.md` 记录 `ours/ohos/vX.Y.Z` 版本策略与 0.8 重放流程。
  - 上游化素材 `patches/upstream/tao-wry-ability.md`（标准 `target_env="ohos"` cfg 审计与
    actionable checklist）与 `patches/upstream/rwh-04-05.md`（rwh_04/rwh_05 明确不支持）；
    read-only 分析，不修改 `deps-tauri3`。
- **Release 钩子泄漏验证**（`packages/desktop/src/menu_model.rs`、
  `scripts/ohos/scan-release-hooks.ps1`）：
  - `simulate_click_error` 收窄为 `all(feature="autotest", target_env="ohos")` 或 `test`；
    脚本提供 `-StaticOnly`（cargo 解析特性不含 `autotest`）与产物扫描（HAP/cdylib 中
    `simulate_menu_click`/`query_menu_items`/`query_statusbar_items`/`simulate_click_error`/
    `DIOXUS_AUTOTEST` 及 `libssl`/`libcrypto` 不存在），命中即 exit 1。
- **Release 验证、性能基线与手工归档**（runner `lib.rs`/`main.rs`、
  `scripts/ohos/release-smoke.ps1`、`scripts/ohos/perf-baseline.ps1`、`../notes/`）：
  - runner 启动记录非测试 `first frame <ms>` 标记；release-smoke 本地构建 release HAP
    （无 autotest，签名材料只读复用）、安装启动、扫描 hilog、记录启动/首帧时间；
    perf-baseline 从 runner hilog/report 与 hello-ohos 自检日志提取首帧、IPC 往返、资产
    批量指标（非门控）。
  - 新增 `../notes/release-ohos.md` 汇总决策/实测/基线；`../notes/manual-tests-ohos.md`
    新增“十、Release”章节（7 行核心功能 T0）并重排统计与执行记录。
- **Fork CI 收尾与首跑失败修复**（`.github/workflows/ohos-release.yml`、
  `packages/cli/src/build/ohos.rs`、`packages/cli/src/test_harnesses.rs`、7 个源文件格式化）：
  - 新增 `ohos-release.yml`：hosted Ubuntu job `patch-validation`（补丁清单+重放+新鲜度）
    与 `static-release-checks`（rustls 矩阵、release 钩子静态扫描）；可选 self-hosted
    `release-sdk` 由 `vars.OHOS_SELF_HOSTED == 'true'` 守门，运行多架构/release unsigned
    构建与产物扫描；设备冒烟保持本地 Gate 2；不修改 `main.yml`/`merge.yml`/`publish.yml`，
    `ohos-host.yml` 仅 test 步骤追加 `-- --nocapture` 以显示 Skip 理由。
  - 修复 fork 首跑失败：统一 rustfmt 7 个文件（CI 固定 Rust 1.94.0，与上游 main.yml 一致）；
    `ohos_harness_skip_reason` 纯函数（可注入 env/autodetect/is_dir）+ `ohos.rs` UT，
    `test_harnesses.rs` 在缺失 OHOS SDK 工具链时打印明确 Skip 理由并跳过两个 OHOS harness
    断言，有 SDK 时仍断言 `BundleFormat::Ohos`/`CDyLib`/`executable_name`；更新
    `../notes/ohos-setup.md` 记录 fork 首跑结论、companion `deps-tauri3` 发布与 Actions
    变量配置步骤（PM 执行）。
- **UT 补齐**：rustls 特性矩阵契约、OHOS OpenSSL 资产移除、patch manifest 契约与校验/
  重放脚本、多架构前置检查纯函数（脚本函数）、release 钩子扫描、harness 跳过判定。

## Capabilities

### New Capabilities

- `ohos-release-profile`: OHOS 专用 release 评估与采用 profile（`ohos-release`/`-fat`/
  `-abort`）、体积测量脚本与决策记录（含 panic=abort 取舍与基线对比）。
- `ohos-tls-rustls`: OHOS target 的 rustls/TLS 特性矩阵、OpenSSL 预编译件与注入移除、
  矩阵验证脚本/UT 及 hot reload/wry TLS 边界文档。
- `ohos-multi-arch`: armv7/x86_64（及可选 aarch64）build-only 构建脚本、前置检查、
  unsigned HAP/ABI/ELF 校验与真机豁免边界。
- `ohos-patch-stack`: `patches/` 系列与 manifest、重放/新鲜度/清单校验脚本、上游版本矩阵、
  `ours/ohos/vX.Y.Z` 与 0.8 重放流程、tao/wry/ability 上游化素材与 rwh_04/05 不支持声明。
- `ohos-release-hooks`: release 构建不含 autotest 钩子、`simulate_*` 门控收窄及静态/产物
  扫描脚本与失败语义。
- `ohos-release-verification`: release HAP 安装与 T0 冒烟、首帧标记、体积/启动对比、可选
  性能基线、手工 Release 核心功能清单归档。
- `ohos-ci-fork`: fork 上可复跑的 `ohos-release.yml`（hosted patch/static 检查 + 可选
  self-hosted SDK job）、companion `deps-tauri3` 发布与变量配置、无签名构建边界、Gate 2
  分工，以及宿主 CI 首跑 fmt/test 失败的修复语义。

### Modified Capabilities

- 无（p1–p7 已有行为保持；`ohos-host.yml` 仅 test 命令追加 `-- --nocapture`，其余不变）。

## Impact

- Rust 代码：`Cargo.toml`（profiles）、`packages/desktop/Cargo.toml`、
  `packages/devtools/Cargo.toml`、`packages/desktop/src/menu_model.rs`、
  `packages/cli/src/build/ohos.rs`、`packages/cli/src/build/request.rs`、
  `packages/cli/src/test_harnesses.rs`、`examples/ohos/example-ohos-runner/src/{lib.rs,main.rs}`
  及 7 个 rustfmt 文件。
- 脚本：仓库内新增 `scripts/ohos/{measure-size,check-tls-matrix,build-multiarch,
  validate-patches,generate-patches,scan-release-hooks,release-smoke,perf-baseline}.ps1`；
  工作区 `../scripts/{host-check.ps1,run-ut-ohos.ps1}` 移除 OpenSSL 预编译环境块。
- CI：新增 `.github/workflows/ohos-release.yml`；不修改 `main.yml`、`merge.yml`、
  `publish.yml`；`.github/workflows/ohos-host.yml` 仅 test 步骤追加 `-- --nocapture`。
- 文档/补丁：仓库 `patches/`；工作区 `../notes/{release-ohos.md,ohos-setup.md,
  manual-tests-ohos.md,dioxus-ohos-implementation.md}`。
- 约束：不 commit/push、不创建 fork 或触发远端发布（PM 执行）；不触碰 `signing/`（仅本地
  release 冒烟只读复用）；不提交 `.mcp.json`/`.cargo/config.toml`/`.botgate-gate/`；
  不改 `deps-tauri3` 快照与 crate 边界/trait 层级；设计阶段不跑设备命令。
