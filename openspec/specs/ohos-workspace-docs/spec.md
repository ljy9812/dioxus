# ohos-workspace-docs Specification

## Purpose
定义工作区文档引用与仓外路径依赖说明的可验证约定：悬空 notes 引用须明确说明其位于工作区外，仓外 `deps-tauri3` 路径依赖须文档化且任何入库文档不得包含个人绝对路径。

## Requirements

### Requirement: 悬空 notes 引用明确说明工作区外位置

`packages/cli-config` 中 `ohos_session_cache_dir` 的文档注释 SHALL 在引用 `notes/manual-tests-ohos.md` 时说明该 notes 位于工作区外、不随仓库分发；该注释 MUST NOT 以仓库内路径形式裸引用该文件，且 MUST NOT 包含个人绝对路径。

#### Scenario: notes 引用带工作区外说明

- **WHEN** 检查 `packages/cli-config/src/lib.rs` 中 `ohos_session_cache_dir` 的文档注释
- **THEN** 注释包含 `notes/manual-tests-ohos.md` 且上下文包含字面量 `outside this workspace`；不包含 `D:\`、`C:\Users` 或 `/home/` 等个人绝对路径

### Requirement: 仓外 deps-tauri3 路径依赖文档化
`README.md` SHALL 说明 `dioxus-desktop`、`dioxus-asset-resolver` 等 crate 通过主仓外同级 checkout 的 `deps-tauri3` 路径依赖（`../deps-tauri3/...`），并给出可选覆盖方式（同级目录 checkout 或 Cargo `[patch]`/path override）；SHALL 说明 CI 契约（仓库变量 `OHOS_DEPS_REPO` 可选 `OHOS_DEPS_REF`，或 `OHOS_DEPS_ARCHIVE_URL`，物化 `ws/deps-tauri3`，缺失时失败退出）、本地 `DIOXUS_OHOS_ABILITY_SRC` 前置与 08-apis 示例构建命令（`--no-default-features --features mobile --target aarch64-unknown-linux-ohos`）；`examples/ohos/README.md` SHALL 指向该 CI 契约；文档 MUST NOT 复制个人绝对路径或引用签名私钥材料。

#### Scenario: README 包含仓外依赖与覆盖方式
- **WHEN** 检查 `README.md`
- **THEN** 存在 `deps-tauri3` 说明，包含 `../deps-tauri3` 路径依赖、同级 checkout 与 `[patch]`/path override 覆盖方式；文档不含 `D:\`、`C:\Users` 或 `/home/` 个人绝对路径，不引用 `signing/`

#### Scenario: README 说明 CI 依赖契约与示例命令
- **WHEN** 检查 `README.md` 与 `examples/ohos/README.md`
- **THEN** README 含 `OHOS_DEPS_REPO`、`OHOS_DEPS_REF`、`OHOS_DEPS_ARCHIVE_URL`、`ws/deps-tauri3`、`DIOXUS_OHOS_ABILITY_SRC`、`--no-default-features --features mobile`；`examples/ohos/README.md` 含 `OHOS_DEPS_REPO`；两者均不含个人绝对路径或 `signing/`

### Requirement: examples/ohos 路径依赖布局说明
`examples/ohos/{hello-ohos,example-ohos-runner,ohos-ffi-demo}/Cargo.toml` SHALL 以注释说明其 `../../../../deps-tauri3/...` 路径依赖要求 `deps-tauri3` 与 `dioxus` 仓库根同级；`examples/ohos/README.md` SHALL 说明该同级布局与可选 `[patch]`/path override 覆盖方式；上述文档 MUST NOT 包含个人绝对路径或引用 `signing/`。

#### Scenario: Cargo.toml 注释说明布局
- **WHEN** 检查三个 `examples/ohos/*/Cargo.toml` 的 OHOS 依赖段
- **THEN** 均含 `deps-tauri3` 同级布局与相对路径层级说明，且无个人绝对路径

#### Scenario: README 说明布局与覆盖
- **WHEN** 检查 `examples/ohos/README.md`
- **THEN** 说明 `../../../../deps-tauri3` 同级布局与 `[patch]`/path override 覆盖方式，且不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`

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

### Requirement: r6 状态报告分类与实测回填
`notes/dioxus-ohos-adaptation-status-report.md` SHALL 按 r6 roadmap 澄清决策 7 的分类表更新能力状态（支持/降级/平台限制）并标注负责 phase；SHALL 记录 r6 各 phase 结果、只读审计发现摘要与链接、§3.5.9 Route A 完成状态；§4/§5 的补丁数量、测试计数与覆盖率 MUST 按实测回填（不得保留与 manifest 不一致的旧数字）；未在真机验证的能力 MUST 标注「待真机验证」，MUST NOT 伪造 PASS；`usedScene.when` 取值审核 SHALL 记录为待验项。

#### Scenario: 分类表与 Route A 状态
- **WHEN** 检查状态报告能力分类章节与 §3.5.9
- **THEN** 分类表覆盖 roadmap 澄清决策 7 的能力项并标注支持/降级/平台限制与负责 phase；§3.5.9 标注 Route A 完成（muda 0.19.1 / tray-icon 0.24.0 fork pin、companion 布局、改名 path 依赖）

#### Scenario: 实测数据回填与诚实标注
- **WHEN** 检查状态报告 §4/§5/§6
- **THEN** 补丁数与重生成后 `patches/manifest.json` 一致；测试计数与覆盖率与最终回归实测输出一致；含 r6 change 链接与审计发现链接；`usedScene`/`when` 与真机项标注「待真机验证」

### Requirement: r6 手动测试章节与 setup 更新
`notes/manual-tests-ohos.md` SHALL 沿用中文序号追加 `## 二十一、` r6 真机测试章节，覆盖主窗 hide/close/show、`PRINT`/`WINDOW_TOPMOST` 权限、运行期深链接、Route A 菜单/托盘图标与状态栏、目录多选、MIME 过滤、通知授权、应用图标与 `usedScene.when` 审核，每项结果 SHALL 为实测结果或「待真机验证」。`notes/ohos-setup.md` SHALL 补充 DevEco 内置 SDK 自动探测、`USERPROFILE` 回退、`.meat` opt-in 与 companion `muda/`/`tray-icon/` 说明。

#### Scenario: r6 手动测试章节
- **WHEN** 检查 `notes/manual-tests-ohos.md` 新增的 `## 二十一、` r6 章节
- **THEN** 含上述真机项；无设备时「结果」列为「待真机验证」，不含伪造的 PASS

#### Scenario: setup 文档更新
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 含 DevEco 内置 SDK 自动探测、`USERPROFILE`、`DIOXUS_OHOS_MEAT_SDK_DIR`、`muda/`、`tray-icon/` 与环境变量 `OHOS_SDK_NATIVE`、`DEVECO_HOME`、`DEVECO_STUDIO_HOME`、`DIOXUS_OHOS_ABILITY_SRC`、`DIOXUS_OHOS_BFTPD_PORT`、`DIOXUS_OHOS_DEBUGGER_HOST_PORT`、`DIOXUS_OHOS_BFTPD_TIMEOUT_MS`；不含个人绝对路径或私钥/签名材料

### Requirement: README 与 AGENTS OHOS 段落收口
仓库 `README.md` 与 `AGENTS.md` 的 OHOS 相关段落 SHALL 反映 r6 现状：companion 仓 `ljy9812/dioxus-ohos-deps` 布局与 muda/tray-icon fork pin、改名 path 依赖、OHOS 环境变量（含 `DIOXUS_OHOS_BFTPD_PORT`/`DIOXUS_OHOS_DEBUGGER_HOST_PORT`）、补丁校验命令；两文档 MUST NOT 包含个人绝对路径或引用 `signing/`。

#### Scenario: README/AGENTS OHOS 段落一致
- **WHEN** 检查 `README.md` 与 `AGENTS.md` 的 OHOS 段落
- **THEN** 含 `ljy9812/dioxus-ohos-deps`、`muda_ohos`/`tray_icon_ohos`、`validate-patches.ps1` 与端口环境变量；不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`
