# ohos-tls-rustls Specification

## Purpose

定义 OHOS target 的 TLS 后端（rustls）、target 特性矩阵、OHOS OpenSSL 预编译件移除、
矩阵验证脚本/UT 与 hot reload/wry TLS 边界文档契约。

## ADDED Requirements

### Requirement: OHOS TLS 后端特性矩阵

`packages/desktop` 与 `packages/devtools` SHALL 在 `target_env = "ohos"` 下为
tungstenite 启用 `rustls-tls-webpki-roots` 并直接依赖 workspace `rustls`（统一 ring +
tls12 provider）；非 OHOS desktop SHALL 保持 `native-tls`；Android desktop 与 host
devtools SHALL 保持 plain ws（无 TLS feature）。OHOS target 依赖树 SHALL NOT 包含
`native-tls`/`openssl-sys`，且不修改 `deps-tauri3/wry`。

#### Scenario: OHOS target 使用 rustls 且无 native-tls/openssl
- **WHEN** 检查两 crate 的 Cargo.toml 或运行 TLS 矩阵脚本
- **THEN** OHOS cfg 块含 `rustls-tls-webpki-roots` 与 `rustls = { workspace = true }`；OHOS 依赖树含 rustls/rustls-tls-webpki-roots/ring 且不含 `native-tls`/`openssl-sys`

#### Scenario: 非 OHOS 与 Android TLS 行为不变
- **WHEN** 检查 host desktop 与 Android desktop 的依赖树/Cargo.toml
- **THEN** host desktop 仍含 `tungstenite feature "native-tls"`；Android desktop 的 tungstenite 无 `native-tls` 与 `rustls-tls-*` feature，且 Android cfg 表不被改写

### Requirement: OHOS OpenSSL 预编译件与注入移除

CLI SHALL 移除 OHOS OpenSSL 预编译归档、`OhosTools` 的 OpenSSL 方法、`prepare()`/
`write_frameworks` 的 OHOS OpenSSL 分支及 OHOS 编译环境的 `OPENSSL_*` 注入；SHALL
保留 Android 的 OpenSSL 解包/复制/链接路径。工作区脚本 `scripts/host-check.ps1`、
`scripts/run-ut-ohos.ps1` SHALL 移除 OHOS OpenSSL 预编译环境设置；文档
`notes/ohos-setup.md`、`notes/dioxus-ohos-implementation.md` SHALL 更新为 rustls 说明。

#### Scenario: OHOS OpenSSL 预编译件与注入路径移除
- **WHEN** 检查 CLI 源码/资产与工作区脚本
- **THEN** `packages/cli/assets/ohos/prebuilt/openssl-3.4.0-dev-ohos-1.tar.gz` 不存在，`OhosTools` 无 openssl 方法，OHOS 不注入 `OPENSSL_LIB_DIR`/`OPENSSL_INCLUDE_DIR`/`OPENSSL_LIBS`，工作区脚本无 OpenSSL 预编译环境块

#### Scenario: Android OpenSSL 路径保留
- **WHEN** 检查 `request.rs` 与 `OhosTools`
- **THEN** `prepare()` 仍对 Android 调用 `AndroidTools::unpack_prebuilt_openssl()`，`bundle_openssl_lib_dir` 的 Android 分支保留，Android 复制/链接逻辑未改

### Requirement: TLS 矩阵验证脚本与契约 UT

仓库 SHALL 提供 `scripts/ohos/check-tls-matrix.ps1`（`-Target`、`-WorkspaceRoot`、
`-SelfTest`），解析 host/OHOS/Android 的 `cargo tree -e features` 并校验上述矩阵；
失败 SHALL 输出缺失/多余特征并 exit 1。`packages/cli/src/build/ohos.rs` 的测试 SHALL
包含 Cargo target 表与 OpenSSL 资产移除契约 UT。

#### Scenario: TLS 矩阵脚本通过/失败语义
- **WHEN** 运行 `check-tls-matrix.ps1` 或 `-SelfTest`
- **THEN** 4 组正例通过；缺少 rustls feature 或出现 `native-tls`/`openssl-sys` 的合成反例返回 false，真实运行失败 exit 1

#### Scenario: Cargo 契约 UT
- **WHEN** 运行 `cargo test -p dioxus-cli --bin dx` 中 OHOS 相关契约测试
- **THEN** `ohos_cargo_target_uses_rustls_without_native_tls`、`devtools_cargo_target_uses_rustls`、`ohos_openssl_prebuilt_asset_removed` 通过；把 OHOS 改回 plain tungstenite 会使测试失败

### Requirement: Hot reload 链路与 wry TLS 边界文档

文档 SHALL 说明 hot reload 仍经本地 `ws://127.0.0.1:<port>/_dioxus`（hdc rport）且
不受 rustls 影响，wry 无 Rust TLS 后端（`ProxyConfig` 与 OHOS `with_https_scheme`
不是 TLS）；不修改 wry 源码。

#### Scenario: Hot reload 与 wry TLS 边界文档
- **WHEN** 检查 `../notes/release-ohos.md` / `../notes/dioxus-ohos-implementation.md`
- **THEN** 记录 `ws://127.0.0.1` + `/_dioxus` 链路与 rport，说明 wry 无 TLS 后端且 `with_https_scheme` 非 TLS、因此不做 wry 代码修改
