# Upstream Version Matrix

| Upstream version | Status | Series directory | Notes |
| --- | --- | --- | --- |
| v0.7.11 | supported | `patches/v0.7.11/` | Current baseline. Upstream tag `v0.7.11` resolves to `0527dab1d1a1da1a34a8eee08499d05ba737cd3b`; series is generated from `v0.7.11..<sourceCommit>` restricted to `includedPaths`. |
| v0.7.10 | unsupported | — | No corresponding verification baseline; no series directory is created. |
| v0.8.x (including v0.8.0) | unsupported (replay required) | — | Must replay `patches/v0.7.11/` onto the new upstream tag, revalidate host + OHOS builds, then regenerate a new series per `patches/README.md`. |

## Version relationship

The Dioxus workspace version in the root `Cargo.toml` is `0.7.10` while the
`dioxus-cli` (`dx`) crate is `0.7.11`. The patch baseline is the upstream tag
`v0.7.11` (`0527dab1d1a1da1a34a8eee08499d05ba737cd3b`); the series is recorded
against that tag in `patches/manifest.json` and replayed there by
`scripts/ohos/validate-patches.ps1`. The workspace/CLI version difference is
historical and does not change the upstream tag used for replay.

`unsupportedFeatures` is fixed to `["rwh_04", "rwh_05"]`; see
`upstream/rwh-04-05.md`.
