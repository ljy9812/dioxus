# OHOS examples

Native OpenHarmony examples for Dioxus: `hello-ohos`, `example-ohos-runner`
and `ohos-ffi-demo`. Each crate is a `cdylib` built with
`dx build --platform ohos` (which always passes `--no-default-features
--features mobile`).

## Repository layout

The crates depend on the local `deps-tauri3` checkout (Tauri 3.0 forks of
`tao`, `wry` and `openharmony-ability`). `deps-tauri3` must be a sibling of
the `dioxus` repository root:

```text
<parent>/
  dioxus/
    examples/ohos/hello-ohos/   # this crate
  deps-tauri3/
    tao/
    wry/
    openharmony-ability/
```

From a crate directory such as `examples/ohos/hello-ohos`, the relative paths
`../../../../deps-tauri3/...` resolve as:

| Path | Target |
|------|--------|
| `../../../../deps-tauri3/tao` | sibling `deps-tauri3/tao` |
| `../../../../deps-tauri3/wry` | sibling `deps-tauri3/wry` |
| `../../../../deps-tauri3/openharmony-ability/crates/ability` | ability crate |
| `../../../../deps-tauri3/openharmony-ability/crates/derive` | derive macros |
| `../../../../deps-tauri3/openharmony-ability/crates/plugin-resource` | resource plugin (`ohos-ffi-demo`) |

The workspace root `Cargo.toml` uses the same sibling convention
(`path = "../deps-tauri3/..."` for `tao`/`wry`). Do not hardcode personal
absolute paths in `Cargo.toml` files.

## Overriding the layout

If `deps-tauri3` lives elsewhere, keep the repository files unchanged and
override the dependency source at the workspace level, for example with a
`[patch]` section in the root `Cargo.toml` (or `[patch."<source>"]` when
matching a git source), or with a `--config
'patch.crates-io.tao.path="..."'` command-line override. For the path
dependencies declared directly in these example manifests, point the
`openharmony-ability*` entries at your checkout; keep such overrides local
and uncommitted.

## Build prerequisites

- Source the OHOS SDK/NDK environment first (the out-of-repo workspace
  `scripts/env.ps1` sets the compiler, linker and sysroot variables).
- `DIOXUS_OHOS_ABILITY_SRC` must point at the `openharmony-ability` directory
  of the same `deps-tauri3` checkout; `dx build --platform ohos` uses it to
  stage the ArkTS/HAR sources.
- Signing material is only for local device debugging and must not be
  committed or referenced by absolute paths in repository files.

## CI dependency contract

CI (`.github/workflows/ohos-host.yml` and `.github/workflows/ohos-release.yml`)
materializes the sibling checkout into `ws/deps-tauri3` from repository
variables: `OHOS_DEPS_REPO` (with optional `OHOS_DEPS_REF`) clones a pinned
`deps-tauri3` repository, or `OHOS_DEPS_ARCHIVE_URL` unpacks a pinned archive.
When neither is set the workflow fails with `OHOS sibling deps are missing`.
See the "OpenHarmony workspace dependencies" section of the repository root
`README.md` for the full contract.
