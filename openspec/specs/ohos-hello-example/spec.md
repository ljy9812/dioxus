# ohos-hello-example Specification

## Purpose
约束 `examples/ohos/hello-ohos` 示例的默认构建特性与生成产物卫生，使该示例在未显式指定 features 时包含 OHOS 平台层，且其运行时生成的 8 MiB 测试资产与构建日志不被版本控制跟踪。

## Requirements

### Requirement: hello-ohos 默认 feature 包含平台层
`examples/ohos/hello-ohos/Cargo.toml` 的 `[features].default` SHALL 为 `["mobile"]`，其中 `mobile = ["dioxus/mobile"]` 保持不变，使不带额外 `--features` 的 OHOS 构建启用 `dioxus/mobile` 平台层。

#### Scenario: default 包含 mobile
- **WHEN** 解析 `examples/ohos/hello-ohos/Cargo.toml` 的 features 表
- **THEN** `default` 为 `["mobile"]`，`mobile` 为 `["dioxus/mobile"]`

### Requirement: hello-ohos 生成产物与调试日志不入库
`examples/ohos/hello-ohos/.gitignore` SHALL 忽略 `/assets/large-8mb.bin` 与 `/build-ohos.log`；工作树中 SHALL 不存在这两个生成文件；`build.rs` SHALL 保持按需生成 8 MiB（8,388,608 字节）`assets/large-8mb.bin` 的逻辑。

#### Scenario: 局部 gitignore 覆盖产物且文件不存在
- **WHEN** 检查 `examples/ohos/hello-ohos` 目录
- **THEN** `.gitignore` 包含 `/assets/large-8mb.bin` 与 `/build-ohos.log` 两行，`assets/large-8mb.bin` 与 `build-ohos.log` 均不存在，且 git 忽略规则对这两个路径生效

#### Scenario: build.rs 仍生成 8MiB 资产
- **WHEN** 检查 `examples/ohos/hello-ohos/build.rs`
- **THEN** 仍包含 `8 * 1024 * 1024`、`large-8mb.bin` 与资产魔数 `DXOHOS01` 的生成逻辑
