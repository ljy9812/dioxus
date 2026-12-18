# ohos-ci-fork Specification

## Purpose

定义 fork 可复跑的 release/patch CI 工作流、companion `deps-tauri3` 发布与变量配置、
无签名构建边界、Gate 2 分工，以及宿主 CI 首跑 fmt/test 失败修复契约。

## ADDED Requirements

### Requirement: Fork CI 工作流与职责边界

仓库 SHALL 新增 `.github/workflows/ohos-release.yml`，在 `gate/**`、`ours/**`、tag
`ohos-*`、`pull_request` 与 `workflow_dispatch` 触发。工作流 SHALL 含 hosted
`ubuntu-latest` job：`patch-validation`（补丁校验）与 `static-release-checks`（TLS 矩阵
+ 静态钩子扫描），以及由 `vars.OHOS_SELF_HOSTED == 'true'` 守门的 `release-sdk`
自建 runner job（多架构 release 构建 + 产物钩子扫描）。hosted job SHALL NOT 安装
OHOS SDK、运行 hdc 或设备步骤；`main.yml`/`merge.yml`/`publish.yml` SHALL 无改动；
`ohos-host.yml` SHALL 仅在 test 命令追加 `-- --nocapture`。

#### Scenario: 工作流触发与 hosted jobs
- **WHEN** 检查 `.github/workflows/ohos-release.yml`
- **THEN** 触发条件包含 `gate/**`/`ours/**`、tags `ohos-*`、`pull_request`、`workflow_dispatch`；`patch-validation` 与 `static-release-checks` 在 `ubuntu-latest`，后者物化 deps 并运行 TLS 矩阵与静态钩子扫描；无 hdc/SDK/设备步骤

#### Scenario: 可选 self-hosted job 守门
- **WHEN** 检查 `release-sdk` job
- **THEN** 存在 `if: ${{ vars.OHOS_SELF_HOSTED == 'true' }}`、`runs-on: [self-hosted, ohos]`，运行 `build-multiarch.ps1 -Release` 与 HAP hook scan，无 hdc/安装/启动步骤

#### Scenario: 不修改上游工作流与 p7 host 语义
- **WHEN** 对 `.github/workflows/` 做基线 diff
- **THEN** `main.yml`/`merge.yml`/`publish.yml` 无 diff；`ohos-host.yml` 仅 test 步骤增加 `-- --nocapture`，其余无 diff

### Requirement: Companion deps-tauri3 发布与变量配置

`../notes/ohos-setup.md` SHALL 记录 companion `deps-tauri3` 的发布方式（`ljy9812/deps-tauri3`
仓库含 `tao/`、`wry/`、`openharmony-ability/` 与新建 `UPSTREAM_PINS.md`，或 tar.gz
归档）以及 fork Actions 变量配置命令（`OHOS_DEPS_REPO`、可选 `OHOS_DEPS_REF` 或
`OHOS_DEPS_ARCHIVE_URL`、可选 `OHOS_SELF_HOSTED`），并声明无 secret/签名材料。
`ohos-release.yml` 的物化步骤 SHALL 校验 4 个依赖 Cargo.toml，变量或文件缺失时
以 `::error::` 快速失败，不跳过。

#### Scenario: companion 发布与变量步骤
- **WHEN** 检查 `../notes/ohos-setup.md`
- **THEN** 包含建仓/归档与 pin 清单（tao `ff4bd4ea`、wry `22b3af7`、ability `d723ff89`，新建 `UPSTREAM_PINS.md` 记录）、`gh variable set OHOS_DEPS_REPO/OHOS_DEPS_REF/OHOS_DEPS_ARCHIVE_URL/OHOS_SELF_HOSTED` 命令，以及无 secret、签名材料仅本地的说明

#### Scenario: 变量未配置快速失败
- **WHEN** `OHOS_DEPS_REPO` 与 `OHOS_DEPS_ARCHIVE_URL` 均未设置或物化缺 4 个 Cargo.toml 中任一个
- **THEN** 工作流在 cargo 命令前以 `::error::` 失败并说明缺失路径/变量（`tao/Cargo.toml`、`wry/Cargo.toml`、`openharmony-ability/crates/ability/Cargo.toml`、`openharmony-ability/crates/derive/Cargo.toml`），不以 skip 代替

### Requirement: 无签名材料构建与 Gate 2 边界

工作流与脚本 SHALL NOT 读取、上传或引用签名材料/秘密；`build-multiarch.ps1` SHALL
产出 unsigned HAP，artifact 仅上传 HAP 与 summary。设备安装、release-smoke T0 与
手工核心功能清单 SHALL 保持本地 Gate 2 人工触发，不进入 hosted 或 self-hosted CI。

#### Scenario: CI 无签名材料与 unsigned 产物
- **WHEN** 检查工作流与脚本
- **THEN** 新工作流无 secret 引用与 `signing` 路径，多架构产物为 unsigned，上传内容仅 HAP/summary；`release-smoke.ps1` 仅在本地运行

#### Scenario: 设备步骤保持 Gate 2
- **WHEN** 检查两个 OHOS 工作流与 notes
- **THEN** 工作流不含 `hdc install`/`aa start`；notes 明确 release-smoke 与手工 T0 为本地 Gate 2

### Requirement: Host CI 首跑 fmt 与 harness 失败修复

仓库 SHALL 格式化 fork 首跑 fmt 失败的 7 个文件，CI Rust 版本保持 1.94.0（与上游
main.yml 一致），不修改 rustfmt 配置。`ohos.rs` SHALL 提供可注入纯函数
`resolve_ohos_native_root_with`、`ohos_harness_skip_reason_with` 与
`ohos_harness_skip_reason`；`test_harnesses.rs` SHALL 在两个 OHOS 回调前调用
`skip_ohos_harness_if_unavailable`，缺失 OHOS SDK 时打印明确 `SKIP` 理由并跳过；
有 SDK 时 SHALL 保留原断言。`../notes/ohos-setup.md` SHALL 记录首跑事实与复跑清单。

#### Scenario: fmt 7 文件与 1.94.0 一致
- **WHEN** 以 Rust 1.94.0 或本地工具链运行 `cargo fmt --all -- --check`
- **THEN** 检查通过无 diff；`ohos-host.yml` 的 Rust 版本仍为 `1.94.0`；无 rustfmt 配置变更

#### Scenario: 无 SDK 时跳过 OHOS harness 并打印理由
- **WHEN** 在无/不完整 OHOS SDK 环境运行 `cargo test -p dioxus-cli --bin dx -- --nocapture`
- **THEN** `ohos_harness_skip_reason_*` 测试通过；输出含 `SKIP harness-mobile-cdylib: OHOS SDK toolchain not available`；其余 harness 继续执行且整体测试通过

#### Scenario: 有 SDK 时保留 OHOS 断言
- **WHEN** OHOS SDK 有效（env 或 autodetect 找到含 `llvm/bin` 的 native root）
- **THEN** 跳过判定返回 None；`harness-mobile-cdylib` 仍断言 `BundleFormat::Ohos`、`TargetKind::CDyLib`、`harness_mobile_cdylib`；env 优先于 autodetect

#### Scenario: fork 复跑验证与不伪造结论
- **WHEN** 检查 `../notes/ohos-setup.md` 首跑/复跑记录
- **THEN** 记录 run 50247271216 事实（check/clippy 通过、fmt 7 文件失败、test 169 passed/1 failed）；复跑清单要求 PM 推送后实际四 job 全绿再回填通过，不预先声称通过
