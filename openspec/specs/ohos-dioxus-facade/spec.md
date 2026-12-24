# ohos-dioxus-facade Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r5-p2. Update Purpose after archive.

## Requirements

### Requirement: fullstack 服务端地址复用 devserver_raw_addr
`packages/dioxus` 的 fullstack native 启动 SHALL 复用 `dioxus_cli_config::devserver_raw_addr()` 解析 devserver 地址：`Some(addr)` SHALL 格式化为 `http://{addr}`，`None` SHALL 回退为 `http://127.0.0.1:8080`；未启用 `cli-config` feature 时 SHALL 以 `DIOXUS_DEVSERVER_IP`（默认 `127.0.0.1`）与 `DIOXUS_DEVSERVER_PORT`（默认 `8080`）回退；只读消费 `packages/cli-config`，MUST NOT 修改该 crate；非回环地址 SHALL 原样保留。

#### Scenario: 解析地址存在时格式化
- **WHEN** 以 `Some("192.168.1.5:9123".parse())`、`Some("[::1]:8080".parse())`、`Some("127.0.0.1:8080".parse())` 调用 `server_url_from_devserver`
- **THEN** 分别返回 `"http://192.168.1.5:9123"`、`"http://[::1]:8080"`、`"http://127.0.0.1:8080"`

#### Scenario: 地址缺失时回退
- **WHEN** 以 `None` 调用 `server_url_from_devserver`
- **THEN** 返回 `"http://127.0.0.1:8080"`

#### Scenario: 未启用 cli-config 的 env 回退组合
- **WHEN** 以 `(Some("10.0.0.2"), Some("9000"))`、`(Some("10.0.0.2"), None)`、`(None, Some("9000"))`、`(None, None)` 调用 `server_url_from_env`
- **THEN** 分别返回 `"http://10.0.0.2:9000"`、`"http://10.0.0.2:8080"`、`"http://127.0.0.1:9000"`、`"http://127.0.0.1:8080"`

#### Scenario: 非回环地址保留
- **WHEN** 设置 `DIOXUS_DEVSERVER_IP=0.0.0.0` 与 `DIOXUS_DEVSERVER_PORT=9123`（或仅设置其一、或均未设置）后调用 `resolve_devserver_url`
- **THEN** 同时设置时返回 `"http://0.0.0.0:9123"`（启用 `cli-config` 时经 `devserver_raw_addr()`）
- **AND** 仅设置 IP、仅设置 PORT 或均未设置时返回 `"http://127.0.0.1:8080"`

### Requirement: dioxus facade desktop feature 注释与实现一致
`packages/dioxus/Cargo.toml` 中 `desktop`/`mobile` feature 与目标依赖注释 SHALL 与实现一致：`desktop` 仅用于非 OHOS 桌面且无 cfg 守卫；OHOS 应用使用 `mobile`；根默认 feature 含 `desktop`；`dx` 构建传 `--no-default-features` 并注入 `mobile`；移动/OHOS 目标依赖拆分不引入 `tokio_runtime`。该文件在本 phase MUST 仅修改注释，不修改 feature 列表、依赖或版本。

#### Scenario: Cargo.toml 注释准确
- **WHEN** 检查 `packages/dioxus/Cargo.toml` 的 feature 注释与列表
- **THEN** 注释包含 `non-OHOS`、无 cfg 守卫、`mobile`、`default`、`--no-default-features` 与 `tokio_runtime` 说明
- **AND** `desktop`/`mobile` feature 列表与目标依赖拆分保持原样

### Requirement: launch 优先级文档与实现一致
`packages/dioxus/src/launch.rs` 文档 SHALL 描述 `LaunchBuilder::new()` 的实际优先级
`native > desktop > mobile > web > server > liveview`，MUST NOT 保留旧错误顺序
（`liveview > server > native > desktop > mobile > web`）；`lib.rs` SHALL 文档说明 `dioxus::mobile`
仅在 `mobile` feature 下可用及 OHOS 约定 `--no-default-features --features mobile`。

#### Scenario: 文档顺序源码守卫
- **WHEN** 检查 `launch.rs` 生产段文档
- **THEN** 含 `native > desktop > mobile > web > server > liveview` 且不含 `liveview > server > native`；`ut_launch_fullstack_url_and_docs_source` 通过

#### Scenario: mobile gating 文档
- **WHEN** 检查 `packages/dioxus/src/lib.rs` 生产段
- **THEN** 含 `--no-default-features --features mobile` 与 `mobile` feature 说明

### Requirement: devtools 连接失败可观测
`packages/devtools/src/lib.rs` 的 `connect`、`connect_subsecond`、`connect_at` 函数体 SHALL 在缺
endpoint 或连接失败时记录 `tracing::debug!`（不 panic、不阻塞 OHOS mobile 路径），这三个函数体
MUST NOT 使用 `unwrap()`；`apply_changes` 公共 API 保持 `.unwrap()` 契约并在文档注明 panic 条件；
`HotReloadEvent` 文档 SHALL 说明 debug 构建条件。

#### Scenario: 静默失败改为日志
- **WHEN** 检查 `devtools/src/lib.rs` 生产段并运行 `devtools_apply_patch_result_logged_no_panic`
- **THEN** `connect`/`connect_subsecond`/`connect_at` 函数体各含 `tracing::debug!` 且不含 `.unwrap()`；`apply_changes` 文档含 panic 说明；`HotReloadEvent` 文档含 `debug`；测试通过
