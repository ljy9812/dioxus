# ohos-patch-stack Specification

## Purpose

定义 dioxus fork 的 OHOS 补丁系列、manifest、重放/新鲜度/清单校验、上游版本矩阵与
0.8 重放流程、tao/wry/ability 上游化素材及 rwh_04/05 支持边界。

## ADDED Requirements

### Requirement: 可重放补丁系列与 manifest

仓库 SHALL 提供 `patches/<upstream-version>/*.patch`（由 `git format-patch` 生成，
仅覆盖 `includedPaths = [Cargo.toml, Cargo.lock, .gitignore, packages, examples]`）与
`patches/manifest.json`，manifest SHALL 含 `schemaVersion`、`branch`、`upstream`
（tag+完整 commit）、`sourceCommit`、`includedPaths`、`seriesDir`、按序 `patches`
（file/sha256/subject）、`upstreamMatrix`、`unsupportedFeatures`、`upstreamDocs`。
分支策略 SHALL 为 `ours/ohos/vX.Y.Z`，当前支持版本为 `v0.7.11`
（`ours/ohos/v0.7.11`）。

#### Scenario: 补丁系列范围与 manifest 字段
- **WHEN** 检查 `patches/` 与 manifest
- **THEN** 系列仅包含 `includedPaths` 的 diff；manifest 字段齐全，`schemaVersion=1`，`branch="ours/ohos/v0.7.11"`，upstream tag=`v0.7.11` 且 commit=`0527dab1d`（完整 SHA），patches 非空且文件名升序连续

#### Scenario: 分支与版本命名策略
- **WHEN** 检查 `patches/README.md` 与运行清单校验
- **THEN** README 规定 `ours/ohos/vX.Y.Z` 分支规则；branch 不符合该正则的 manifest 校验失败

### Requirement: 上游版本矩阵与 0.8 重放流程

`patches/UPSTREAM_MATRIX.md` SHALL 列出 `v0.7.11` supported、`v0.7.10` unsupported、
`v0.8.x` unsupported（需重放）；`patches/README.md` SHALL 记录 0.8 重放步骤（fetch
tags、基于新 tag 建 `ours/ohos/vX.Y.Z` 分支、`git am --3way` 旧系列或 rebase、host/OHOS
验证、生成新系列与更新 manifest、校验后提交、更新 pin/矩阵）。

#### Scenario: 版本矩阵与 0.8 重放步骤
- **WHEN** 检查 `patches/UPSTREAM_MATRIX.md` 与 `patches/README.md`
- **THEN** 矩阵含 v0.7.11 supported、v0.7.10 unsupported、v0.8.x unsupported；README 含 fetch tags → 新分支 → `git am --3way` → 验证 → `generate-patches` → `validate-patches` → 更新 pin/矩阵 的完整步骤

### Requirement: 补丁校验脚本与契约 UT

仓库 SHALL 提供 `scripts/ohos/validate-patches.ps1`（`-CheckOnly` 仅清单+文件+SHA+
文档+新鲜度；默认含重放）与 `scripts/ohos/generate-patches.ps1`（生成/`-Check`）。
`validate` SHALL 校验 manifest 每个字段与 SHA256、系列文件集合完全一致、`v0.7.11`
supported 与 rwh 不支持项、上游化文档存在；重放 SHALL 在临时 worktree 对
`v0.7.11` 执行 `git am --3way` 并与 `sourceCommit` 的 `includedPaths` 比较（零差异）；
新鲜度 SHALL 校验当前 HEAD 与 `sourceCommit` 在 `includedPaths` 无差异。`ohos.rs`
测试 SHALL 含 `ohos_patch_manifest_contract`。

#### Scenario: 清单校验失败语义
- **WHEN** 篡改补丁 SHA256、增删系列文件、移除 `rwh_05` 或缺失更新文档
- **THEN** `Test-PatchManifest` 报告具体失败项并 exit 1

#### Scenario: 重放与新鲜度校验
- **WHEN** 运行 `validate-patches.ps1` 或 `-CheckOnly`
- **THEN** 重放 `git am --3way` 成功且 `git diff HEAD <sourceCommit> -- <includedPaths>` 为空；源码路径相对 `sourceCommit` 有未纳入补丁的改动时新鲜度失败；worktree 被清理

#### Scenario: manifest 契约 UT
- **WHEN** 运行 `ohos_patch_manifest_contract`
- **THEN** 断言 schemaVersion=1、seriesDir=`patches/v0.7.11`、patches 非空、v0.7.11 supported、unsupportedFeatures 含 `rwh_04` 与 `rwh_05`

### Requirement: 上游化素材与 rwh_04/05 不支持

仓库 SHALL 提供 `patches/upstream/tao-wry-ability.md`（标准 `target_env = "ohos"`
cfg 审计与 tao/wry/ability 可执行 checklist，read-only 不修改 `deps-tauri3`）与
`patches/upstream/rwh-04-05.md`；`rwh_04`/`rwh_05` SHALL 明确声明不支持（仅支持
`rwh_06`），manifest `unsupportedFeatures` 与之对应。

#### Scenario: 上游化 checklist 文档
- **WHEN** 检查 `patches/upstream/tao-wry-ability.md`
- **THEN** 含标准 cfg 审计（`target_env = "ohos"`、需排除 `not(target_env="ohos")` 的位置）与 tao/wry/ability 各自文件、现状、动作、验证项；声明不修改 deps 快照

#### Scenario: rwh_04/rwh_05 不支持声明
- **WHEN** 检查 `patches/upstream/rwh-04-05.md` 与 manifest
- **THEN** 文档明确 `rwh_04`/`rwh_05` 不支持、支持 `rwh_06` 并给出失败表现/复核点；`unsupportedFeatures` 恰含 `rwh_04`、`rwh_05`
