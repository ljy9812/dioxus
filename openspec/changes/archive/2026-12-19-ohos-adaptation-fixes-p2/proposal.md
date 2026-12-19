## Why
Phase 2 修复 CLI 构建/部署/模板/脚手架/脚本层的全部缺口（报告 §4、§5、§6）。这些缺陷直接影响 OHOS 用户的日常构建与部署：用户设置的 `CFLAGS/CXXFLAGS` 会覆盖默认 `--target --sysroot`，Handlebars 默认转义会把 `&`/`<` 写进 JSON5，`OHOS_SDK_NATIVE` 未校验且 `OHOS_NDK_HOME` 无效时不回退，Linux rpath 注入外溢到 OHOS，`dx bundle` 对 OHOS 直接拒绝，新项目脚手架无条件改写且会覆盖用户已有的 `src/lib.rs`/`build.rs`，6 个脚本中的校验与退出码存在失效或卫生问题。跳过本 phase 会使 `dx build/serve/bundle/new/init` 在 OHOS 上继续产生错误配置、不可复现依赖与错误的发布验证结论。

## What Changes
- `packages/cli/src/build/ohos.rs`：SDK 环境变量逐项校验与回退、Linux autodetect 候选（含可注入 `list_versions`/`list_entries`）、`sysroot_target`/`ohos_lib_dir` 返回 `Result`、`--device` 感知的设备 triple 探测（`autodetect_device_triple_for_with`/`choose_ohos_triple`）与 hdc 目标参数辅助（`ohos_hdc_target_args`）。
- `packages/cli/src/build/request.rs`、`build/frameworks` 调用点（`apple.rs`/`link.rs`）：`frameworks_folder` 返回 `Result` 并传播错误、`verify_tooling_ohos` 完整校验（含 `OHOS_SDK_HOME` 指引）、CFLAGS/CXXFLAGS 合并与 `cc_env` 清理、Linux rpath 对 OHOS 排除、空分支清理、`link_or_copy_dir` 回退复制、`versionCode` 文档化。
- 新模块 `packages/cli/src/build/ohos_project.rs`：ohpm 依赖指纹与状态清理、`prepare_build_dir` 首次初始化重置 `entry/libs` 与 outputs、`assemble` 每次组装前清理旧 ABI/旧 HAP、Handlebars `no_escape`、`skip_arkts_api11_check` JSON5 结构化写入、签名配置结构化解析与版本模板设置、占位图标不覆盖用户资源、模板清理。
- `packages/cli/src/build/ohos_manifest.rs`、`packages/cli/src/config/{manifest.rs,dioxus_config.rs}`：`[ohos] identifier`、SDK/runtime 配置项、DeepLink `hosts/paths` → `module.json5` `skills[].uris` 透传与校验。
- `packages/dx-wire-format/src/lib.rs`：`BuildStage` 新增 `RunningOhpm` 变体（doc 注释），工作区内展示 match（`cli/run.rs`、`serve/output.rs`）与状态辅助（`build/context.rs` `status_running_ohpm`）同步更新，文案使用 `ohpm` 而非 `Gradle`。
- 新模块 `packages/cli/src/build/ohos_deploy.rs` 与 `packages/cli/src/build/builder.rs`：`soft_kill` OHOS 路径、`ensure_ohos_bftpd` 输出校验与启动确认、`.env`/`hdc rport`/热重载拷贝错误不再吞掉、`open_ohos` 支持 `hdc -t`、`open_debugger` OHOS 命令计划（`fport tcp:10086` + 精确 CodeLLDB attach URL）与显式错误。
- `packages/cli/src/cli/bundle.rs`：移除 `BUNDLE_UNSUPPORTED_OHOS`，`dx bundle --platform ohos` 复用已组装 HAP 输出到 bundle 目录。
- 新模块 `packages/cli/src/cli/ohos_scaffold.rs` 与 `cli/{create.rs,init.rs}`：`--ohos` 显式选项或已识别 OHOS 项目才执行 scaffold；`crate-type` 合并 `cdylib`；保留/追加用户已有 `src/lib.rs`/`build.rs` 并提示，旧版生成 `src/lib.rs` 整体重写；`ensure_child_table` 不 panic；`OHOS_ABILITY_REV` 锁定 `rev`、napi 版本锁定 `=1.2.0`。
- `packages/cli/src/workspace.rs`、`packages/cli-config/src/lib.rs`：错误文案补齐 `OHOS_SDK_HOME`；注释与硬编码路径常量（`OHOS_SESSION_CACHE_DIR`/`OHOS_ASSET_OVERRIDE_DIR`）文档化。
- `packages/cli/assets/ohos/gen/**`：`build-profile.json5.hbs` 签名配置一致化与版本可配置；删除无消费方模板（demo cpp addon、ohosTest target、类型声明、float.json、hypium/hamock）。
- `scripts/ohos/{release-smoke.ps1, perf-baseline.ps1, build-multiarch.ps1, scan-release-hooks.ps1, measure-size.ps1, check-tls-matrix.ps1}`：修复 5 个脚本 bug 与可配置化，并补齐各脚本 SelfTest。
- `patches/README.md`：记录 8MB openssl 预编译二进制保留决策（不删除）。

## Capabilities
### New Capabilities
- `ohos-cli-build-config`：OHOS 工具链解析、编译器环境、模板渲染配置、DeepLink 与 bundle identifier。
- `ohos-cli-device-deploy`：OHOS 设备侧 kill、bftpd、错误传播与 debugger attach。
- `ohos-cli-scripts`：OHOS release/多架构/钩子/体积/TLS 脚本的行为与 SelfTest。

### Modified Capabilities
- `ohos-cli-bundle`：OHOS `dx bundle` 从明确拒绝改为复用 HAP 产物打包。
- `ohos-cli-scaffold`：OHOS scaffold 门控、用户文件保留与旧版生成文件重写、crate-type 合并、外部依赖锁定。

## Impact
- 无前序 phase 依赖，与 Phase 1 文件集合不相交（仅 CLI/模板/脚本层与 `dx-wire-format` 的 `BuildStage` 新增变体）。
- `packages/dx-wire-format` 的 `BuildStage` 新增 `RunningOhpm` 属同 crate 内 `pub enum` 扩展，无新依赖与循环；工作区内 `BuildStage` 全部 match 站点（`cli/run.rs`、`serve/output.rs`）同 change 更新。
- 为 Phase 3 提供：稳定的 OHOS 构建环境变量与 `--device` 设备选择语义（`ohos_hdc_target_args`）、`dx bundle` 可复用的 HAP 定位（`ohos_hap_path`）；Phase 3 的 `dx serve` hotpatch 门控不在本 phase。
- 受影响门控：`cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-cli-config`、`cargo clippy -p dioxus-cli --all-targets -- -D warnings`、llvm-cov 增量覆盖率、6 个脚本 `-SelfTest`。
