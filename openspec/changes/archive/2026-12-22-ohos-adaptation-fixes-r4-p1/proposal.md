## Why

`ohos-adaptation-fixes-r4-master` 的 Phase 1（主仓 CLI 构建/部署/脚手架/模板修复）承接检视报告 `D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 中归属 `packages/cli/**` 的 P0/P1/P2 条目（#1、#10、#11、#45 CLI 侧、#46–#52、#69–#91 CLI 条目）。不修复该 phase 会导致：

- description 含引号/反斜杠/换行时生成的 `oh-package.json5`/`string.json` 不是合法 JSON5/JSON（#1）；
- OHOS 启动命令失败被 spawn 吞掉、非法 `ohos.identifier` 静默回退默认值（#10、#11）；
- `dx doctor` 无 OHOS 检查、Linux 下找不到 DevEco 工具、`[background]` 不映射到 OHOS、库名不可配置（#47–#50）；
- 部署/调试链路的端口匹配、端口转发清理、`.env` 转义、`pidof` 解析、错误回传存在缺陷（#51、#52、#78、#79、#82–#84）；
- 模板与请求规划存在占位文案、死代码、过期注释与静默失败（#69–#77、#80、#81、#85–#91）。

## What Changes

仅修改 `packages/cli/**`、`packages/cli/assets/**`、`scripts/**`（本 phase 实际不涉及 `scripts/**` 变更）；不修改 `packages/desktop`、`packages/cli-config`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`。

### 修改的文件

- 模板渲染与配置
  - `packages/cli/src/build/ohos_project.rs`：JSON 字符串转义 escape fn 取代 `no_escape`；删除未消费字段 `library_name`/`project_name`（#69）；删除 `escape_json_string_content`。
  - `packages/cli/src/build/ohos_project/tests.rs`：更新转义与模板数据测试。
  - `packages/cli/src/build/ohos_manifest.rs`：`resolve_ohos_setting` 拒绝 `\`（#86）；新增 `ohos_background_modes`、`ohos_permission_reasons`、`ohos_notification_scheme`、`ohos_lib_name` 解析与校验（#49、#50、#71、#72）。
  - `packages/cli/src/config/manifest.rs`：`OhosConfig` 新增 `background_modes`、`lib_name`、`permission_reasons`、`notification_scheme`。
  - `packages/cli/src/config/manifest_mapper.rs`：`map_background_modes` 填充 `ohos_background_modes`（#49）。
  - `packages/cli/assets/ohos/gen/**`：`module.json5.hbs`（`backgroundModes`、按权限 reason、移除 `pages` profile）、`string.json.hbs`（按权限 reason 资源）、`EntryAbility.ets.hbs`（通知 scheme、全屏 catch 日志）、`build-profile.json5.hbs`（`{{{signing_configs_json}}}`）；删除 `entry/src/main/ets/pages/Index.ets.hbs` 与 `entry/src/main/resources/base/profile/main_pages.json`（#74）。
- 构建请求规划
  - `packages/cli/src/build/request.rs`：`resolve_bundle_identifier` 改 `Result`（#11）；`ohos_lib_name`/`platform_exe_name`/`ohos_module_name`（#50）；`ohos_hap_path` 改 `Result`（#81）；`host_ohos_triple` 去除宿主 triple 回退（#76）；`rewrite_ohos_workspace_spec` 读取错误传播（#75）；`ohos_version_code` 上限校验（#85）；`verify_ohos_tool_paths` 补 cc/cxx/ar/ranlib/sysroot（#80）；更新过期注释（#87）；默认 description 与模板字段（#69、#70、#71、#72）。
  - `packages/cli/src/build/apple.rs`：跟随 `platform_exe_name() -> Result<String>` 签名调整调用点。
  - `packages/cli/src/build/ohos.rs`：`deveco_home` Linux 候选路径（#47）；`first_device_serial` 检查退出码并跳过错误行（#77）。
  - `packages/cli/src/cli/bundle.rs`：跟随 `ohos_hap_path() -> Result<PathBuf>`。
  - `packages/cli/src/test_harnesses.rs`：补 `i686-unknown-linux-ohos`（#91）。
- 启动/部署/调试
  - `packages/cli/src/build/builder.rs`：`open_ohos` 同步执行命令计划并回传错误（#10）；`soft_kill` 返回 `Result<()>`（#51）；`hotreload_bundled_assets` 资源推送失败传播（#52）；`open_debugger` pidof 检查退出码与 stdout（#84）。
  - `packages/cli/src/build/ohos_deploy.rs`：`decode_ohos_want_args`/`hex_nibble` 移入 `#[cfg(test)]` 并补充 wire-format 文档与契约测试（#45）；bftpd 端口精确 token 匹配（#78）；`ohos_port_forward_cleanup_plan`（#79）；`.env` 值转义与键校验（#82）；pidof 多 PID 取首个（#83）；`ohos_asset_push_outcome` 返回 `Result<()>`（#52）。
  - `packages/cli/src/serve/runner.rs`：`shutdown` 传播 soft_kill 错误并清理 OHOS rport/fport（#51、#79）；`open_all` 记录 soft_kill 失败；热重载资源错误记录；删除死代码 `validate_hotpatch_support` 与 `hotpatch_target_supported` 的 OHOS 假分支（#89、#90）；#46 文档化。
- 脚手架与 doctor
  - `packages/cli/src/cli/ohos_scaffold.rs` 与 `ohos_scaffold/tests.rs`：`OHOS_ABILITY_REV = "2a74f81d"`；sibling 布局候选与 `DIOXUS_OHOS_ABILITY_SRC` 覆盖（#88）。
  - `packages/cli/src/cli/doctor.rs`：新增 OHOS 工具链段与 4 个 OHOS target 检查（#48）。

## Capabilities

### New Capabilities

- `ohos-cli-template-rendering`：OHOS 模板 JSON 字符串转义、description 默认值、按权限 reason 资源、通知 scheme、全屏日志、移除 legacy Index 页、设置项反斜杠校验。
- `ohos-cli-background-modes`：`[background]` 与 `[ohos] background_modes` 映射到 `module.json5` 的 `backgroundModes` 与 `KEEP_BACKGROUND_RUNNING` 权限。
- `ohos-cli-request-planning`：OHOS identifier/库名/HAP 路径校验、host triple 映射、workspace spec 读取错误传播、工具链完整性校验、versionCode 上限校验。
- `ohos-cli-launch-deploy`：启动失败回传、want args 编码契约、force-stop 错误传播、热重载资源推送失败传播、bftpd 端口匹配、端口转发清理、`.env` 转义、pidof 解析与调试器错误处理。
- `ohos-cli-tooling`：Linux `deveco_home` 候选、`dx doctor` OHOS 检查、`hdc list targets` 解析。
- `ohos-cli-scaffold`：脚手架 ability rev 对齐与 sibling 布局可配置。
- `ohos-cli-hotpatch-gate`：OHOS 热补丁仅 aarch64/x86_64 门控与死代码治理、harness i686 target。

### Modified Capabilities

- 无既有已归档 spec 能力需要语义修改；本 change 为 CLI 链路新增规格。

## Impact

- **依赖**：无前序 phase。只读引用 `D:\xuqiu\dioxus-ohos\deps-tauri3`（`openharmony-ability` commit `2a74f81d` 的 `NativeModuleLoader` 约束与 `NativeAbility` 默认页机制）。
- **为后续 phase 提供**：
  1. p1 ↔ p2（#45）：`encode_ohos_want_args` 编码格式（`decimal_byte_len ':' lowercase_hex_bytes` 连接）与 `OHOS_WANT_ARGS_KEY = "dioxus.args"` 保持不变；p2 在 `packages/desktop/src/launch_ohos.rs` 实现设备侧解码并复用该键名。
  2. p1 → p2（#82）：`write_ohos_env_file` 对值做 `\\`/`\n`/`\r` 转义；p2 的 `load_debug_env_file` 需按同一规则反转义（否则含特殊字符的值语义不同）。
  3. p1 ↔ p3（#88 rev）：`OHOS_ABILITY_REV` 更新为 `2a74f81d`；p3 companion 同步后记录最终 commit。
  4. p1 → p3（只读）：`packages/cli/src/platform.rs` 的 OHOS feature 注入策略不变。
- **门控**：`scripts/host-check.ps1`、`cargo test -p dioxus-cli --bin dx`、`cargo clippy -p dioxus-cli --all-targets -- -D warnings`、llvm-cov 增量覆盖率 ≥80% host 可插桩增量行。
