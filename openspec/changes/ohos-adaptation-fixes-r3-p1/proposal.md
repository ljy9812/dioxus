# Proposal — ohos-adaptation-fixes-r3-p1

## Why

round3 差距审计（`D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit-round3.md`）
在 `ohos-baseline-p9` 上发现主仓 CLI 构建/部署/脚手架/脚本链仍有 8 条 bug、若干优化/卫生/
功能未实现项：脚手架把 inner attribute 注入到用户 item 之后导致生成工程无法编译、
`workspace = true` 与 `path` 合并成非法 Cargo 依赖、OHOS dev 启动丢弃 `args`、热重载资源
处理失败后仍推送旧文件、`ohos_deploy` 只检查退出码忽略 `[Fail]`、`OHOS_NDK_HOME` 在 CLI
与脚本中语义相反、armv7 sysroot 与 clang target 映射不一致、hot-patch 架构门控与锚点能力
不一致。同时统一 `permissions` 未映射到 OHOS、`vendor` 清单/清理范围不一致、hello-ohos
默认 feature 缺平台层且生成产物/日志残留。这些问题会在生成工程编译、真机启动参数、
热重载正确性、多架构构建与权限声明上产生可复现故障，需在 p1 集中修复。

## What Changes

- **脚手架（`packages/cli/src/cli/ohos_scaffold.rs`）**：把
  `#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]` 从管理块模板拆出，始终置于
  `src/lib.rs` 文件顶部且仅一次；`rewrite_dioxus_dependency` 移除 `workspace`/`version`/
  `git` 等冲突源键后再写 `path`；`update_ohos_main_rs` 改为 syn 语法解析识别顶层 `App`
  并补齐可见性（覆盖属性/宏/`async`/受限可见性）；`is_ohos_project` 用 `toml_edit` 精确
  判断 `Dioxus.toml` 顶层 `ohos` 表。
- **OHOS 部署与启动（`packages/cli/src/build/{ohos_deploy.rs,builder.rs}`）**：
  `ensure_hdc_success` 统一按退出码 + `[Fail]`/`error:` 判定并覆盖 mkdir/send/ftpget/
  sandbox 全部 hdc 调用；staging 错误文案通用化；bftpd 端口使用 `OHOS_BFTPD_PORT` 常量；
  `AppBuilder::open` → `open_ohos` → `ohos_open_command_plan` 透传 `args`（编码为
  `--ps dioxus.args <hex>`）；热重载资源处理失败跳过推送且不加入 bundled names；
  lldb-server 子进程保留句柄并后台等待退出、记录状态。
- **构建配置与依赖（`packages/cli/src/build/{request.rs,ohos_project.rs}`）**：
  `OHOS_NDK_HOME` 导出为 native root；能力包版本集中为常量并保持与 vendored 清单一致；
  `rewrite_ohos_workspace_spec` 结构化改写 `workspace:*`/`workspace:^` 等所有 `workspace:`
  依赖并拒绝未知包；`copy_ohos_package_dir` 复制前清理目标残留（保留 `oh_modules`）；
  `collect_vendor_manifests` 跳过 `oh_modules|node_modules|build|.hvigor` 与复制/清理范围
  对齐。
- **清单与配置（`packages/cli/src/build/ohos_manifest.rs`、
  `packages/cli/src/config/{manifest_mapper.rs,dioxus_config.rs}`）**：统一 `permissions`
  映射到 OHOS `requestPermissions`（位置/相机/麦克风/照片/蓝牙/后台定位/联系人/日历/
  生物识别/NFC/运动/健康/语音/媒体库/附近 Wi-Fi），无 OHOS 对应权限的字段不声明；
  DeepLink host 校验收紧（拒绝 `-` 位于标签首尾、空标签/`..`/首尾点等）。
- **Hot-patch 门控（`packages/cli/src/serve/runner.rs`、`packages/cli/src/build/patch.rs`、
  `packages/cli/src/cli/hotpatch.rs` 调用点）**：保留 bundle 级支持矩阵，新增按 triple
  的架构门控：OHOS 仅 aarch64/x86_64 通过，armv7/i686 在前置检查即报错；与
  `anchor_instruction_bytes` 能力一致。
- **脚本与本地配置（`scripts/ohos/build-multiarch.ps1`、
  `scripts/ohos/gen-cargo-config.ps1`（新增））**：四环境变量统一归一化；armv7 clang
  target 使用 sysroot 目标 `arm-linux-ohos`；`Find-MultiarchHap` 按输出树探测并选最新；
  新增生成器生成本地 `.cargo/config.toml`（含 armv7 修复），该文件保持不入库。
- **示例（`examples/ohos/hello-ohos/`）**：`default = ["mobile"]`；新增局部 `.gitignore`；
  删除未跟踪的 `assets/large-8mb.bin` 与 `build-ohos.log`。
- **仅记录不修改**：报告 §8 的 CLI release 环境变量读取方式不一致（`cli-config`）在设计
  与 notes 中记录核实结论，不修改代码。

## Capabilities

### New Capabilities
- `ohos-hello-example`: `hello-ohos` 示例的默认 feature（平台层）与生成产物/日志不入库约束。

### Modified Capabilities
- `ohos-cli-scaffold`: 脚手架 inner attribute 位置、`--dioxus-path` 依赖源键清理、`App`
  入口语法识别与可见性补齐、`is_ohos_project` 精确解析。
- `ohos-cli-device-deploy`: hdc 输出 `[Fail]`/`error:` 统一判定、staging 文案、bftpd 端口
  常量、dev 启动 `args` 透传、lldb-server 子进程退出跟踪。
- `ohos-cli-build-config`: `OHOS_NDK_HOME` 语义统一、能力包版本常量、workspace 依赖改写
  覆盖、包目录复制清理与 vendor 清单范围一致、DeepLink host 校验收紧。
- `ohos-ability-bootstrap`: 统一 `permissions` 映射到 OHOS `requestPermissions`。
- `ohos-cli-serve-hmr`: hot-patch 按架构门控与锚点能力一致、热重载资源处理失败不推送旧
  产物。
- `ohos-cli-scripts`: `build-multiarch.ps1` 环境变量归一化/armv7 clang target/
  `Find-MultiarchHap` 探测，以及 `gen-cargo-config.ps1` 生成器。

## Impact

- 代码：`packages/cli/src/cli/ohos_scaffold.rs`、`packages/cli/src/cli/hotpatch.rs`（仅
  `validate_hotpatch_support_for_triple` 调用点）、
  `packages/cli/src/build/{ohos_deploy.rs,builder.rs,request.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、
  `packages/cli/src/serve/runner.rs`、`packages/cli/src/config/{manifest_mapper.rs,dioxus_config.rs}`。
- 测试/范围补充：`packages/cli/src/cli/create.rs`（仅既有 scaffold 测试断言更新，测试代码，
  不改生产逻辑）。`packages/cli/Cargo.toml` 不改（`syn`/`proc-macro2` 已是直接依赖）；
  `packages/cli/src/config/manifest.rs` 不修改（仅只读引用类型定义）。
- 脚本/示例/文档：`scripts/ohos/build-multiarch.ps1`、`scripts/ohos/gen-cargo-config.ps1`
  （新增）、`examples/ohos/hello-ohos/{Cargo.toml,.gitignore}`、notes 记录
  （`../notes/ohos-setup.md`、`../notes/ohos-native-build-guide.md`、`../notes/manual-tests-ohos.md`）。
- 不修改：`packages/cli/assets/ohos/ffi/**`、`packages/cli/src/build/ohos_ffi.rs`（归 p2）、
  `deps-tauri3/**`（归 p3）、p2 的 desktop/asset-resolver/manganis/subsecond/examples 文件。
- 本地 `.cargo/config.toml` 由生成器重建且保持被 `.gitignore` 忽略，不提交个人绝对路径；
  `D:\xuqiu\dioxus-ohos\signing\` 不被读取或写入。
- 运行时消费 `dioxus.args` Want 参数的桌面/ability 侧不在 p1 范围（p1 仅完成 CLI 透传），
  作为交接说明记录。
