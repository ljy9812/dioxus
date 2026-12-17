# ohos-ci-host Specification

## Purpose

定义 OpenHarmony fork 的 host 层 CI 契约：GitHub-hosted Ubuntu 上的 fmt/check/clippy/test
矩阵、sibling `deps-tauri3` 快照的物化前置与失败语义、Ubuntu/Windows 取舍，以及与本地
bot-gate、设备 Gate 2 的关系。

## ADDED Requirements

### Requirement: Host CI 工作流与矩阵

仓库 SHALL 新增 `.github/workflows/ohos-host.yml`，在 `push`（`main` 及 `gate/**`/`ours/**`
分支）、`pull_request` 与 `workflow_dispatch` 时运行；工作流 SHALL 在 `ubuntu-latest` 上以
`fmt`、`check`、`clippy`、`test` 矩阵执行 host 层检查。工作流 SHALL NOT 安装 OpenHarmony
SDK、SHALL NOT 运行 `hdc` 或任何设备/模拟器步骤。上游 `.github/workflows/main.yml` SHALL
保持不变（新增独立工作流而非改写上游 CI）。工作流 SHALL 使用 Rust 1.94.0 与 `rustfmt`、
`clippy` 组件，缓存使用 `Swatinem/rust-cache`（GitHub 默认 cache provider）并缓存 Linux
系统依赖。

#### Scenario: 触发条件与矩阵完整
- **WHEN** 检查 `.github/workflows/ohos-host.yml`
- **THEN** 文件包含 `push`（`main`、`gate/**`、`ours/**`）、`pull_request`、`workflow_dispatch` 触发，存在 `matrix.check` 的 `fmt`/`check`/`clippy`/`test` 四项，运行环境为 `ubuntu-latest`，Rust 为 `1.94.0` 且含 `rustfmt`/`clippy`

#### Scenario: 无设备依赖且不修改上游工作流
- **WHEN** 检查 `.github/workflows/ohos-host.yml` 与 `.github/workflows/main.yml`
- **THEN** `ohos-host.yml` 不含 `hdc`、OpenHarmony SDK 设置或设备运行命令；`main.yml` 与基线一致无改动

### Requirement: Sibling `deps-tauri3` 依赖物化

工作流 SHALL 将 dioxus checkout 到 `ws/dioxus`，并把包含 `tao/`、`wry/`、
`openharmony-ability/` 的 sibling 快照物化到 `ws/deps-tauri3`。来源 SHALL 为
`vars.OHOS_DEPS_REPO`（+ 可选 `vars.OHOS_DEPS_REF`）或 `vars.OHOS_DEPS_ARCHIVE_URL`
（tar.gz，顶层含上述三个目录）。物化后 SHALL 校验 `tao/Cargo.toml`、`wry/Cargo.toml`、
`openharmony-ability/crates/{ability,derive}/Cargo.toml`；缺失时 SHALL 以 `::error::`
快速失败并说明所需变量，SHALL NOT 静默跳过。pinned 修订（tao `ff4bd4ea`、wry
`22b3af7`、ability `a91be16b`）与布局 SHALL 记录在 `notes/ohos-setup.md`。

#### Scenario: 从 companion 仓库准备依赖
- **WHEN** 配置了 `vars.OHOS_DEPS_REPO`（及可选 ref）并运行工作流
- **THEN** 工作流把该仓库 checkout 到 `ws/deps-tauri3`，后续 cargo 命令在 `ws/dioxus` 下找到 `../deps-tauri3` 路径依赖

#### Scenario: 从归档 URL 准备依赖
- **WHEN** 未配置 `OHOS_DEPS_REPO` 但配置了 `vars.OHOS_DEPS_ARCHIVE_URL`
- **THEN** 工作流下载并解压归档到 `ws/deps-tauri3`，顶层包含 `tao/`、`wry/`、`openharmony-ability/`

#### Scenario: 依赖缺失快速失败
- **WHEN** 两个仓库变量均未配置，或物化后缺少任一要求的 `Cargo.toml`
- **THEN** 工作流在执行 cargo 检查前失败，`::error::` 信息说明缺失路径与所需仓库变量，不以 skip 代替

### Requirement: Host 检查命令范围

`fmt` SHALL 在 `ws/dioxus` 执行 `cargo fmt --all -- --check`。`check` SHALL 执行
`cargo check -p dioxus-cli --bin dx`、`example-ohos-runner` 的默认/mobile/desktop/autotest
特性检查与 `cargo check -p dioxus --features desktop`。`clippy` SHALL 以 `-D warnings` 检查
`dioxus-cli --all-targets` 与 `example-ohos-runner --features "mobile autotest"`。`test`
SHALL 执行 `cargo test -p dioxus-cli --bin dx` 与 `cargo test -p dioxus-desktop --lib`。
所有命令 SHALL 以 `ws/dioxus` 为工作目录并消费 `ws/deps-tauri3`。

#### Scenario: fmt 检查
- **WHEN** `fmt` 矩阵项运行
- **THEN** 执行 `cargo fmt --all -- --check`，存在未格式化文件时 job 失败

#### Scenario: check 覆盖 host 矩阵
- **WHEN** `check` 矩阵项运行
- **THEN** 依次执行 CLI `dx`、runner 默认/mobile/desktop/autotest 与 `dioxus --features desktop` 的 `cargo check`，任一失败则 job 失败

#### Scenario: clippy 与 test 门禁
- **WHEN** `clippy` 或 `test` 矩阵项运行
- **THEN** clippy 以 `-D warnings` 检查 CLI all-targets 与 runner `mobile autotest`；test 运行 `cargo test -p dioxus-cli --bin dx` 与 `cargo test -p dioxus-desktop --lib`，失败时 job 失败

### Requirement: Ubuntu/Windows 取舍与本地门禁关系

CI host 层 SHALL 仅在 Ubuntu 上运行（不添加 Windows runner job）；理由（OHOS SDK/设备仅在
本地 Windows、host 逻辑平台无关、本地 `scripts/host-check.ps1` + bot-gate 继续覆盖 Windows）
SHALL 记录在 `notes/ohos-setup.md`。`.botgate-gate/` SHALL NOT 提交到仓库；`ohos-host.yml`
为远程可复现的 host 门禁，与本地 bot-gate / `host-check.ps1` 并存而非取代；设备层
（`ohos-autotest.ps1`、HMR/init 冒烟脚本）SHALL 保持 Gate 2 手动触发，不进入 hosted CI。

#### Scenario: Ubuntu-only 取舍文档化
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 文档说明 CI host job 仅 `ubuntu-latest`、Windows 由本地 host-check/bot-gate 覆盖、`deps-tauri3` companion 变量配置方式与 pinned 修订

#### Scenario: bot-gate 与 Gate 2 边界
- **WHEN** 检查仓库与工作流
- **THEN** 仓库不包含 `.botgate-gate/`；`ohos-host.yml` 无设备步骤；文档明确 bot-gate 为本地门禁、CI host 为远程镜像、设备自动化保持 Gate 2 人工触发
