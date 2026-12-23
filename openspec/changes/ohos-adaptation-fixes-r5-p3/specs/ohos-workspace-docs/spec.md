# Spec Delta: ohos-workspace-docs

## MODIFIED Requirements

### Requirement: 仓外 deps-tauri3 路径依赖文档化
`README.md` SHALL 说明 `dioxus-desktop`、`dioxus-asset-resolver` 等 crate 通过主仓外同级 checkout 的 `deps-tauri3` 路径依赖（`../deps-tauri3/...`），并给出可选覆盖方式（同级目录 checkout 或 Cargo `[patch]`/path override）；SHALL 说明 CI 契约（仓库变量 `OHOS_DEPS_REPO` 可选 `OHOS_DEPS_REF`，或 `OHOS_DEPS_ARCHIVE_URL`，物化 `ws/deps-tauri3`，缺失时失败退出）、本地 `DIOXUS_OHOS_ABILITY_SRC` 前置与 08-apis 示例构建命令（`--no-default-features --features mobile --target aarch64-unknown-linux-ohos`）；`examples/ohos/README.md` SHALL 指向该 CI 契约；文档 MUST NOT 复制个人绝对路径或引用签名私钥材料。

#### Scenario: README 包含仓外依赖与覆盖方式
- **WHEN** 检查 `README.md`
- **THEN** 存在 `deps-tauri3` 说明，包含 `../deps-tauri3` 路径依赖、同级 checkout 与 `[patch]`/path override 覆盖方式；文档不含 `D:\`、`C:\Users` 或 `/home/` 个人绝对路径，不引用 `signing/`

#### Scenario: README 说明 CI 依赖契约与示例命令
- **WHEN** 检查 `README.md` 与 `examples/ohos/README.md`
- **THEN** README 含 `OHOS_DEPS_REPO`、`OHOS_DEPS_REF`、`OHOS_DEPS_ARCHIVE_URL`、`ws/deps-tauri3`、`DIOXUS_OHOS_ABILITY_SRC`、`--no-default-features --features mobile`；`examples/ohos/README.md` 含 `OHOS_DEPS_REPO`；两者均不含个人绝对路径或 `signing/`

## ADDED Requirements

### Requirement: AGENTS.md 包含 OHOS 开发说明
`AGENTS.md` SHALL 包含 OpenHarmony 开发说明：`deps-tauri3` 同级依赖、OHOS 构建使用 `mobile` feature 而非 `desktop`、以及 `README.md`/`examples/ohos/README.md` 入口指引；MUST NOT 包含个人绝对路径或 `signing/`。

#### Scenario: AGENTS OHOS 说明
- **WHEN** 检查 `AGENTS.md`
- **THEN** 含 `OpenHarmony`、`deps-tauri3`、`mobile` 与 `desktop` 区别说明；不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`

### Requirement: OHOS 核实记录与手动测试章节
`notes/manual-tests-ohos.md` SHALL 新增第二十章记录本轮静态/设备已核实结论、平台限制与审计「无法判定项」、真机验证计划、占位示例/占位图标/外部 path 依赖说明与 host 验证记录；设备相关项状态 SHALL 如实标注「待真机验证」，MUST NOT 伪造 PASS；`notes/ohos-setup.md` SHALL 补充 lldb-server 设备 ABI 路径与 session cache/asset override 回落目录说明（以 p1 设计为准）。

#### Scenario: 第二十章含核实结论与真机计划
- **WHEN** 检查 `notes/manual-tests-ohos.md` 第二十章
- **THEN** 存在 `## 二十、` 标题，含 `aarch64-linux-ohos`、`llvm/lib/clang`、`hms/native/lldb`、`/system/bin/bftpd`、`ohos_asset_override_dir`、`ohos_session_cache_dir`、`usedScene`/`when`、`OHOS_DEPS_REPO`，且「待真机验证」出现不少于 10 次

#### Scenario: 平台限制与无法判定项如实标注
- **WHEN** 检查第二十章的平台限制/无法判定小节与设备验证计划小节
- **THEN** 含 `headless`、拖拽 overlay、`with_window_id`、`transparent`、`spawn_blocking_io`、autostart、`set_always_on_top`、`ftpget -M`、`dioxus.args`、沙箱、`usedScene`、占位图标等项；设备验证计划小节不含 `PASS` 结论

#### Scenario: ohos-setup 更新 lldb-server 与 session cache
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 新增内容含 `aarch64-linux-ohos`、`arm-linux-ohos`、`x86_64-linux-ohos`、`native/llvm/lib/clang`、`hms/native/lldb`、`lldb-server.exe`、`/system/bin/lldb-server` 不存在、`ohos_session_cache_dir`、`ohos_asset_override_dir` 与 p1 设计引用；不含私钥/签名材料

#### Scenario: 占位示例与外部依赖记录及历史报告
- **WHEN** 检查第二十章与 `notes/ohos-status-report.md`
- **THEN** 第二十章列出 8 个占位示例名（`custom_html`/`window_event`/`window_focus`/`window_popup`/`window_zoom`/`overlay`/`video_stream`/`wgpu_child_window`）、占位图标说明与 `packages/desktop/Cargo.toml` 外部 path 依赖说明；`notes/ohos-status-report.md` 顶部含最新记录指引且既有 2026-12-10 历史内容保留
