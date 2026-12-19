# Proposal — ohos-capability-completion-p7

## Why

Phase 7 对应 master roadmap 的“dx 工具链与设备自动化”，范围差距 #3（签名/版本/bundle id 收尾）、
#4（run/serve/new/init/bundle）、#13/#14（HMR）与 #29 的 CI 收尾。当前工具链存在以下缺口：

- `dx init` 只在空路径/新路径下可用且没有冲突检查；生成工程的 `dioxus` 依赖默认指向
  crates.io / 模板值，不能直接以本地 OHOS fork 执行 `dx build --platform ohos`。
- `dx serve --platform ohos` 的 HMR 链路（devserver WS、`.env` 推送、rport、安装、启动、
  资产 bftp 推送、RSX 热重载/全量重建）只散落在代码中，没有端到端真机验证流程；重建时
  `open_ohos` 未停止旧进程（`soft_kill` 对 OHOS 为空操作）；`--hot-patch` 在 OHOS 上
  没有明确拒绝，会落入无意义的 Fat/Thin 构建路径。
- `dx bundle --platform ohos` 不报错却把 `root_dir` 当 bundle 复制，产生误导性输出。
- `check_dioxus_version_against_cli` 对上游本来的 workspace 0.7.10 / CLI 0.7.11 误报不兼容。
- `scripts/ohos-autotest.ps1 -Device` 只支持单设备；缺少多设备矩阵、聚合汇总与失败退出码契约。
- 仓库没有 host 层 CI：fmt/check/clippy/test 只能靠本地 `scripts/host-check.ps1` 与
  `.botgate-gate`，且工作区依赖 sibling `deps-tauri3` 快照（无 git 元数据）。

## What Changes

- **`dx init` OHOS scaffold**（`packages/cli/src/cli/{init.rs,create.rs}`）：
  - `Init::init` 复用 `create::post_create` → `adapt_ohos_scaffold`；新增 `check_init_path`
    冲突策略（拒绝已存在文件、拒绝含非 VCS 条目的目录；允许不存在/空目录/仅含
    `.git`/`.hg`/`.svn`/`.jj` 的目录；不覆盖、不提供 `--force`，错误列出冲突条目）。
  - `dx init` 与 `dx new` 新增可选 `--dioxus-path <PATH>`（指向 `packages/dioxus`）：校验
    `Cargo.toml` 的 `package.name == "dioxus"` 后，把生成工程 `[dependencies].dioxus`
    改写为 path 依赖并保留既有 features；若在此 fork 布局中找到 sibling
    `deps-tauri3/openharmony-ability/crates/{ability,derive}`，OHOS target 依赖用 path，
    否则保持现有 git 仓库依赖。
  - 修复 `post_create` 忽略 `adapt_ohos_scaffold` 错误的问题（`?` 传播）。
  - 新增 `scripts/ohos-init-smoke.ps1`：本地最小模板 + `--dioxus-path` + `dx init --yes
    --vcs none` + 冲突复跑拒绝 + `dx build --platform ohos` HAP 产物断言。
- **`dx serve` HMR 真机验证与 `--hot-patch` 裁决**（`packages/cli/src/serve/*`、
  `packages/cli/src/build/builder.rs`、`packages/cli/src/cli/hotpatch.rs`）：
  - `--hot-patch` 在 OHOS 明确拒绝：新增纯函数 `validate_hotpatch_support(bundle, enabled)`，
    `AppServer::new`（targets 解析后、构建前）与 `HotpatchTip::run` 调用，固定错误文案；
    `dx run` 已强制 `hot_patch=false` 保持不变。非 OHOS 行为不变。
  - `open_ohos` 安装前执行 `hdc shell aa force-stop <bundle>`（容忍失败），并把启动流程
    抽为 `launch_ohos_app` 记录固定成功/失败日志；`serve_all` 新连接日志固定为
    `Devtools client connected`（用于脚本化验证）。
  - 新增 `scripts/ohos-serve-hmr-smoke.ps1`：自动完成签名预置、启动 serve、断言首次
    启动/WS 连接、RSX 模板热重载（不重装）、非 RSX Rust 修改触发全量重建/重装/重连、
    恢复源文件与清理；写入日志/summary，失败 exit 1，不伪造 PASS；人工目视结果入档。
- **`dx bundle` OHOS 明确错误**（`packages/cli/src/cli/bundle.rs`）：
  - 构建前调用 `ensure_bundle_supported` 拒绝 OHOS，错误文本包含
    `dx build --platform ohos` 与 `entry-default-signed.hap` 指引；`--package-types`
    不改变结论；其余格式行为不变。
- **版本校验对齐**（`packages/cli/src/workspace.rs`）：
  - 抽纯函数 `dioxus_version_is_compatible` / `dioxus_versions_are_compatible`：同
    major.minor、dioxus ≤ dx、pre 一致才兼容；空列表兼容；不兼容仍走 `tracing::error!`
    不静默。保持上游版本号 0.7.10/0.7.11 不变，策略与取舍写入 notes。
- **设备自动化多设备矩阵**（`scripts/ohos-autotest.ps1`）：
  - `-Device` 支持多值/逗号分隔，新增 `-AllDevices`；单设备保持原平铺布局，多设备使用
    `<OutDir>\<serial>\{hilog.txt,test-report.*,faultlog\}` 与顶层 `summary.json`；
    构建一次复用；任一设备失败最终 exit 1 且跑完其余设备；签名材料只读复用
    `signing/example-ohos-runner`，不改签名；文档补 CI/Gate 2 接入说明。
- **CI host 层**（新增 `.github/workflows/ohos-host.yml`）：
  - `ubuntu-latest` 上的 `fmt` / `check` / `clippy` / `test` 矩阵；checkout dioxus 到
    `ws/dioxus` 并从仓库变量提供的 companion 仓库或归档物化 `ws/deps-tauri3`，缺失时
    快速失败并给出明确说明；不修改上游 `main.yml`，不运行设备、不依赖 OHOS SDK；
    Ubuntu-only（Windows 本地 host-check + bot-gate 保持 Gate 1/2）。
- **UT 补齐**：`dx init`/scaffold 冲突与快照、`bundle_identifier` 推导、
  `merge_ohos_signing_configs`、版本兼容分支、`dx bundle` OHOS 错误、`--hot-patch` 校验。
- **文档与手动归档**：`notes/manual-tests-ohos.md` 追加“九、Toolchain”章节（6 行，
  T0=3/T1=3）并重排统计/执行记录；更新 `notes/ohos-setup.md`（多设备自动化、CI 前置、
  签名复用）与 `notes/dioxus-ohos-implementation.md`（版本策略、p7 决策摘要）。

## Capabilities

### New Capabilities

- `ohos-cli-scaffold`: `dx init` OHOS 工程脚手架、路径冲突策略、`--dioxus-path` 本地 fork
  依赖接线与生成工程可 `dx build --platform ohos` 的行为契约。
- `ohos-cli-serve-hmr`: `dx serve --platform ohos` 真机 HMR 全链路（WS 连接、RSX 热重载、
  Rust 全量重建/重装/重启）、`--hot-patch` 明确拒绝、重建前停止旧进程与脚本化手动验证。
- `ohos-cli-bundle`: `dx bundle` 对 OHOS 的明确拒绝错误与引导，不产生误导性 bundle 输出。
- `ohos-cli-version-compat`: `dx` 与 `dioxus` 版本兼容判定规则、告警不静默与策略文档。
- `ohos-device-automation`: `ohos-autotest.ps1` 多设备选择、每设备产物目录/报告、聚合
  summary 与失败退出码，签名复用与 Gate 2 文档。
- `ohos-ci-host`: 新增 host 层 GitHub Actions 矩阵、sibling 依赖物化契约、Ubuntu/Windows
  取舍与本地 bot-gate/设备 Gate 2 的关系。

### Modified Capabilities

- 无（前序 p1–p6 行为不变；仅新增 CLI 工具链契约与归档章节）。

## Impact

- Rust 代码：`packages/cli/src/cli/{init.rs,create.rs,bundle.rs,hotpatch.rs}`、
  `packages/cli/src/workspace.rs`、`packages/cli/src/serve/{runner.rs,mod.rs}`、
  `packages/cli/src/build/builder.rs`、`packages/cli/src/build/request.rs`（仅抽纯函数与
  UT，不改 OHOS 输出行为）。
- 脚本（工作区根，不在 dioxus git 仓库内）：新增 `scripts/ohos-init-smoke.ps1`、
  `scripts/ohos-serve-hmr-smoke.ps1`；扩展 `scripts/ohos-autotest.ps1`。
- CI：新增 `.github/workflows/ohos-host.yml`；不修改 `main.yml`/`merge.yml`/`publish.yml`。
- 文档：`../notes/manual-tests-ohos.md`、`../notes/ohos-setup.md`、
  `../notes/dioxus-ohos-implementation.md`。
- 非目标/约束：不修改签名材料（`signing/example-ohos-runner` 只读复用）、不提交
  `.botgate-gate/` 或本地 `.cargo/config.toml`、不改 deps-tauri3 快照、不改 crate 边界/
  trait 层级、不加设备 CI job、不改 runner 用例与报告 schema、不依赖 tokio 于 OHOS 启动
  路径。
