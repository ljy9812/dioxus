# OHOS Patch Stack

This directory records the downstream Dioxus/OHOS delta against upstream
`v0.7.11` (branch strategy `ours/ohos/vX.Y.Z`, current branch
`ours/ohos/v0.7.11`, current working branch `gate/ability-main`) plus the
upstreaming checklist for the read-only `deps-tauri3` stack.

## Patch scope (`includedPaths`)

Patch series only include paths that affect the Rust source / toolchain input:

```text
Cargo.toml
Cargo.lock
.gitignore
packages
examples
```

Excluded from patches: `openspec`, `notes`, `.github`, `scripts`, `patches`,
`.claude`, `.openspec.yaml`, `AGENTS.md`, `.botgate-gate`, `.cargo/config.toml`,
`.mcp.json` (the last two are not tracked in the repository).

`deps-tauri3` source (companion repository `ljy9812/dioxus-ohos-deps`) is also
never included in `patches/manifest.json` or the patch series; companion changes
are pinned separately through `OHOS_DEPS_REPO` / `OHOS_DEPS_REF` (or
`OHOS_DEPS_ARCHIVE_URL`). The current r6 Route A companion state is documented
in [`UPSTREAM_MATRIX.md`](UPSTREAM_MATRIX.md): `muda/` (0.19.1) and
`tray-icon/` (0.24.0) come from r6 p1, while r6 p3 lists the `tao/`, `wry/` and
`openharmony-ability/` sync files. Companion clone/copy/commit/push is a PM
step; it has been performed and pinned to commit
`e9f5969d4f6e0fefe2e6fcb5fcd8f0651fe54540` (recorded in `UPSTREAM_MATRIX.md` and
the p1 Pin table). The main-repo patch series records the `includedPaths` delta and
must be regenerated/validated after commits with `generate-patches.ps1` /
`validate-patches.ps1`.

Current measured series: `patches/v0.7.11/` contains **192** patch files
(matching `patches/manifest.json`, `sourceCommit` recorded by the generator).

## Commands

All scripts are PowerShell 5.1+/7 compatible and use the repository root by
default.

```powershell
# Generate series + manifest (requires committed source; dirty includedPaths fails)
pwsh scripts/ohos/generate-patches.ps1
pwsh scripts/ohos/generate-patches.ps1 -UpstreamTag v0.7.11 -SourceRef HEAD

# Check freshness without writing files (exit 0 = current, exit 1 = stale/missing)
pwsh scripts/ohos/generate-patches.ps1 -Check

# Validate manifest, freshness and replay in a detached worktree
pwsh scripts/ohos/validate-patches.ps1
pwsh scripts/ohos/validate-patches.ps1 -CheckOnly   # skip replay worktree
```

`generate-patches.ps1` refuses to run while `includedPaths` have uncommitted
changes (`git diff --quiet HEAD -- <includedPaths>` or the cached diff fail);
commit first, then regenerate. The generated `patches/manifest.json` records
`schemaVersion`, `branch`, `upstream` (`tag` + full commit), `sourceCommit`,
`includedPaths`, `seriesDir`, ordered `patches` (`file`, `sha256`, `subject`),
`upstreamMatrix`, `unsupportedFeatures`, and `upstreamDocs`.

`validate-patches.ps1` verifies the manifest schema and SHA256 hashes, the
working tree freshness against `sourceCommit`, and (unless `-CheckOnly`) replays
the series in a detached worktree at the upstream tag with
`git am --3way --empty=drop`, then compares the replayed tree with
`sourceCommit`. On replay failure the temporary worktree is kept and
`git am --show-current-patch` is printed.

## Branch strategy

- Each upstream release gets a branch `ours/ohos/vX.Y.Z` (for example
  `ours/ohos/v0.7.11`) and a series directory `patches/vX.Y.Z` (for example
  `patches/v0.7.11`).
- Unsupported upstream versions do not get a series directory; see
  [`UPSTREAM_MATRIX.md`](UPSTREAM_MATRIX.md).
- Keep `patches/` documentation and scripts outside the patch series so the
  series only contains the functional delta.

## Replay flow for upstream 0.8

1. `git fetch origin --tags`
2. `git switch -c ours/ohos/v0.8.0 v0.8.0`
3. Apply the `patches/v0.7.11` series with
   `git am --3way patches/v0.7.11/*.patch` (or
   `git rebase --onto v0.8.0 v0.7.11 ours/ohos/v0.7.11`) and resolve conflicts
   one by one.
4. Run host checks (`cargo fmt --all -- --check`, `cargo check`,
   `cargo test -p dioxus-cli --bin dx`) plus local OHOS build / device smoke.
5. `pwsh scripts/ohos/generate-patches.ps1 -UpstreamTag v0.8.0 -SourceRef HEAD -SeriesDir patches/v0.8.0`
   and update `upstreamMatrix`.
6. After `pwsh scripts/ohos/validate-patches.ps1` passes, commit `patches/` and
   push the branch.
7. Update the pins in `../notes/ohos-setup.md` and the status in
   `UPSTREAM_MATRIX.md`.

## 预编译二进制保留

`patches/v0.7.11/0006-*` 与 `patches/v0.7.11/0022-*` 内含约 8MB 的 openssl 预编译
tar.gz 二进制 payload。由于 `patches/manifest.json` 记录了这些补丁文件的哈希，
且上游补丁应用链（`validate-patches.ps1` 的 `git am` 重放与哈希校验）依赖它们，
本仓库**保留不删除**这些预编译二进制，也不修改任何 patch 内容。

## Files

- [`manifest.json`](manifest.json) — generated manifest (schema version 1).
- `v0.7.11/*.patch` — generated `git format-patch` series.
- [`UPSTREAM_MATRIX.md`](UPSTREAM_MATRIX.md) — supported/unsupported upstream
  versions.
- [`upstream/tao-wry-ability.md`](upstream/tao-wry-ability.md) — upstreaming
  audit for the `deps-tauri3` stack.
- [`upstream/rwh-04-05.md`](upstream/rwh-04-05.md) — `raw-window-handle`
  feature support statement.
