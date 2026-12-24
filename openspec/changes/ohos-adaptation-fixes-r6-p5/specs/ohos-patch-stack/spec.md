# Spec Delta — ohos-patch-stack

## MODIFIED Requirements

### Requirement: 上游版本矩阵与 0.8 重放流程
`patches/UPSTREAM_MATRIX.md` SHALL 列出 `v0.7.11` supported、`v0.7.10` unsupported、`v0.8.x` unsupported（需重放）；SHALL 记录依赖契约：companion 仓 `ljy9812/dioxus-ohos-deps` 布局（`muda/`、`tray-icon/`、`tao/`、`wry/`、`openharmony-ability/`）、muda `0.19.1` 与 tray-icon `0.24.0` fork pin（文件数与 sha256 与 p1 Pin 表一致）、消费侧改名 path 依赖（`muda_ohos`/`tray_icon_ohos`，`default-features = false`）与根 `Cargo.toml` 无 `[patch.crates-io]`、`rwh_04`/`rwh_05` 不支持、companion commit 在同步后回填；`patches/README.md` SHALL 记录 0.8 重放步骤（fetch tags、基于新 tag 建 `ours/ohos/vX.Y.Z` 分支、`git am --3way` 旧系列或 rebase、host/OHOS 验证、生成新系列与更新 manifest、校验后提交、更新 pin/矩阵）。

#### Scenario: 版本矩阵与 0.8 重放步骤
- **WHEN** 检查 `patches/UPSTREAM_MATRIX.md` 与 `patches/README.md`
- **THEN** 矩阵含 v0.7.11 supported、v0.7.10 unsupported、v0.8.x unsupported；README 含 fetch tags → 新分支 → `git am --3way` → 验证 → `generate-patches` → `validate-patches` → 更新 pin/矩阵 的完整步骤

#### Scenario: 依赖契约与 companion 布局记录
- **WHEN** 检查 `patches/UPSTREAM_MATRIX.md`
- **THEN** 含 `muda` `0.19.1`、`tray-icon` `0.24.0`、`ljy9812/dioxus-ohos-deps`、`muda_ohos`、`tray_icon_ohos`、`[patch.crates-io]`、`rwh_04`、`rwh_05` 与 companion commit 回填说明；不含个人绝对路径或 `signing/`

## ADDED Requirements

### Requirement: r6 补丁系列重生成与排除项校验
p1–p5 提交后，`patches/v0.7.11` 与 `patches/manifest.json` SHALL 经 `generate-patches.ps1 -UpstreamTag v0.7.11 -SourceRef HEAD` 重生成并通过 `validate-patches.ps1`；manifest 的 schema、branch、upstream、includedPaths、seriesDir、补丁数、unsupportedFeatures 与 upstreamDocs 字段 SHALL 保持既定契约；补丁系列 MUST NOT 包含 `includedPaths` 之外的路径。

#### Scenario: 重生成后校验通过
- **WHEN** 在干净工作区运行 `generate-patches.ps1 -UpstreamTag v0.7.11 -SourceRef HEAD` 后运行 `validate-patches.ps1`
- **THEN** 脚本退出码为 0；manifest `schemaVersion=1`、`branch="ours/ohos/v0.7.11"`、upstream tag/commit 不变、`includedPaths` 为 `["Cargo.toml","Cargo.lock",".gitignore","packages","examples"]`、`seriesDir="patches/v0.7.11"`、补丁数与系列文件数一致且文件名升序连续、`unsupportedFeatures` 含 `rwh_04`/`rwh_05`

#### Scenario: 排除路径不进入补丁
- **WHEN** 检查 `patches/v0.7.11/*.patch` 的 diff 文件路径
- **THEN** 不出现 `deps-tauri3/`、`deps-eulogize/`、`notes/`、`.github/`、`.mcp.json`、`.cargo/config.toml`、`signing/`

### Requirement: companion 同步清单与 PM 边界
补丁栈文档 SHALL 给出 companion 仓同步清单：复制 p1 Pin 表列出的 `muda/` 与 `tray-icon/`（文件数/sha256）、复制 p3 D15 列出的 `tao/`、`wry/`、`openharmony-ability/` 文件（不触碰 `deps-tauri3/{muda,tray-icon}`，无 `tao/src/platform_impl/ohos/mod.rs`）、在 companion 仓提交并 push 由 PM 执行、同步后回填 companion commit。p5 MUST NOT 执行 companion push。

#### Scenario: 清单可执行且边界明确
- **WHEN** 检查 `patches/UPSTREAM_MATRIX.md` 或 `patches/README.md` 的 companion 同步清单
- **THEN** 含 `muda/`、`tray-icon/`、sha256、p1 Pin 表与 p3 D15 文件清单引用，并明确「由 PM 执行 clone/copy/commit/push、同步后回填 commit」
