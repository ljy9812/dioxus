# ohos-adaptation-fixes roadmap

## Why

`D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit.md` 对 OHOS 适配现状做了两轮纯代码证据检视，收敛出 7 条「必须优先修」（默认 launch 必然 panic、desktop feature 触发 tokio_runtime panic、打开浏览器取错后端、asset-resolver spawn_blocking panic、disable_dma_buf cfg 外溢、快捷键泄漏、CLI CFLAGS/Handlebars 缺陷），另有遍布启动配置链、桌面 API、资源/FFI、CLI、模板、脚本的 bug/卫生/配置漂移/功能未实现项。用户确认按**全部覆盖（含所有功能未实现项）**修复，修复前已将 P4–P8 实现状态归档（commit `50952bfc7`，tag `ohos-baseline-p8`）。

## What

- p1 启动链与桌面运行时修复：报告 §1、§2、§3（除 manganis FFI）、§8（运行时侧死代码）
- p2 CLI 构建/部署/模板/脚手架/脚本修复：报告 §4、§5、§6（含 DeepLink hosts/paths、bundle identifier、dx bundle OHOS、debugger attach OHOS）
- p3 资源 FFI 与热重载功能补齐：manganis OHOS FFI 导出、subsecond / dx serve hotpatch OHOS 接入

## 澄清决策

1. **修复覆盖范围**：全部——§0 七条必须优先修 + §1–§6 的 bug/panic/泄漏/cfg 外溢/配置漂移/卫生项 + 所有功能未实现项（manganis FFI、HotKeyState::Released、DeepLink hosts/paths、dx bundle、hotpatch、debugger attach 等）。背景：用户在 rb-propose 澄清中选择「全部（含所有功能未实现项）」。
2. **平台无 API 的能力**（主窗口 WindowHides、AlwaysOnBottom/SetCursorPosition/StatePersistence、non-decorated title、`ctrl++` 加速器等）：保持显式 `Unsupported`/`Err`，不伪造成功，在文档中记录。背景：平台不存在对应 API，报告判定「平台没有，显式 reject，合理」。
3. **§9 无法判定项**：只记录到文档，不做代码改动。背景：仓库内无证据，需真机/ArkTS 源码才能判定。
4. **Phase 拆分**：3 phase，p1 与 p2 可并行（W1），p3 依赖 p1（W2）。背景：用户在拆分确认中选择 3 phase 方案。
5. **历史实现归档**：ohos-capability-completion p4–p8 与 master 已归档合并进 `openspec/specs/`（commit `50952bfc7`），本次修复作为新的 master change 推进。
6. **OHOS 启动函数返回 `()` 例外（D10）**：p1 设计确认 OHOS `launch`/`launch_virtual_dom_blocking` 保持 `()`，不伪装为 `!`（panic/exit/阻塞）；在 design、manual-tests、notes 记录与桌面 `!` 的差异。背景：OHOS tao `EventLoop::run` 注册回调后立即返回，derive NAPI `init` 必须返回 `ApplicationLifecycle`。
7. **HotKeyState::Released**：OHOS 插件无按键释放事件，按现有 Pressed-only 规格显式记录结论并加测试，不伪造 Released。背景：p1 设计调查 multi-modal-input-binding 回调模型后确认。

## Phase Details

### 切割策略

所选切割维度：按 crate + 依赖层（组合）。
理由：p1 只改运行时 crate（`packages/desktop`、`packages/dioxus`、`packages/asset-resolver` 及按需 `deps-tauri3`），p2 只改 CLI/模板/脚本层（`packages/cli`、`packages/cli-config`、`assets/ohos`、`scripts/ohos`），两者文件集合不相交，可并行；p3 的 manganis FFI 与 hotpatch 需要 p1 的可刷新全局句柄与启动链基础设施，故放 W2。备选维度「按报告章节」会把同一文件（webview.rs、request.rs）拆到多个 phase，造成耦合，不选。

跨 crate 必要性说明：p1 内 `desktop`、`dioxus`、`asset-resolver` 由默认 launch 调用链（`dioxus::launch` → `desktop::Config/launch_ohos` → `asset-resolver::PROVIDER`）强耦合，拆开会把同一启动链和同一接口改到多个 phase，故同 phase；`deps-tauri3` 仅在默认 launch 需要 Ability 全局句柄时按需改动。p2 内 `cli-config` 的改动仅限 DeepLink/bundle identifier 解析等被 `cli` 直接消费的配置结构，属同一 crate 层小改动，与 `cli` 同 phase 避免接口跨 phase 漂移。

预估 Rust 代码量（合计 ≈5400 行 ≥5000；脚本/模板等非 Rust 改动另计）：p1 ≈2200 行（生产 ~1200 + UT ~1000），p2 ≈1800 行（生产 ~1000 + UT ~800，另有脚本/模板/HBS 非 Rust 改动约 400 行），p3 ≈1400 行（生产 ~800 + UT ~600）。各 phase 均在 2000~8000 参考区间内，无 <1000 或 >10000 项。

| Phase | 名称 | change | 状态 | 依赖 | 验证方式 | Wave |
|-------|------|--------|------|------|---------|------|
| p1 | 启动链与桌面运行时修复 | ohos-adaptation-fixes-p1 | 📦 已归档 2026-12-19 | — | host-check + cargo test（cli/desktop/runner）+ llvm-cov + 真机 smoke | W1 |
| p2 | CLI 构建/部署/模板/脚手架/脚本修复 | ohos-adaptation-fixes-p2 | 📦 已归档 2026-12-19 | — | cargo test -p dioxus-cli + clippy -D warnings + 脚本 SelfTest + 覆盖率 | W1 |
| p3 | 资源 FFI 与热重载功能补齐 | ohos-adaptation-fixes-p3 | 📦 已归档 2026-12-19 | p1 | cargo test + manganis 宏 UT + 真机热更新/资源 FFI smoke | W2 |

### Phase 1: 启动链与桌面运行时修复
- **目标**: 修复报告 §1（启动与配置链）、§2（桌面 API）、§3（asset-resolver 部分，除 manganis FFI）、§8（运行时死代码）的全部 bug/panic/泄漏/cfg 外溢/卫生项及 HotKeyState::Released、file_dialog parent_window_id 等运行时功能项。
- **预估 Rust 代码量**: ≈2200 行（生产 ~1200 + UT ~1000）
- **预估文件**: `packages/desktop/src/{config.rs, launch_ohos.rs, launch.rs, webview.rs, app.rs, ipc.rs, url.rs, shortcut.rs, menubar.rs, trayicon.rs, clipboard.rs, file_dialog.rs, file_upload.rs, desktop_context.rs, window_ops.rs, document.rs}`、`packages/desktop/Cargo.toml`、`packages/dioxus/Cargo.toml`、`packages/asset-resolver/src/{lib.rs, native.rs}`、按需 `deps-tauri3/openharmony-ability/crates/{ability,derive}`（同步 companion repo）与 `examples/ohos/**`
- **Success Criteria**:
  1. OHOS 上默认 `dioxus::launch(App)` 与 `LaunchBuilder::new().launch(App)` 不 panic：启动链自动取得当前 Ability 的 `OpenHarmonyApp` 并完成全部 13 个插件注册、`menubar/trayicon/notification::init`、`set_ohos_resource_manager_provider`；`event_loop=None` 不再提前返回跳过初始化。
  2. `dioxus/desktop` feature 在 OHOS 不启用 `tokio_runtime`，`webview.rs` 的 `tokio::runtime::Handle::current()` 路径不会在 OHOS 编译或触发 panic。
  3. 打开浏览器（`app.rs`/`webview.rs`/`ipc.rs`）统一走 `url::open_url`，OHOS 不再调用 `webbrowser::open`。
  4. `asset-resolver::read_asset_bytes` 在无 tokio runtime 时不 panic（不依赖 `tokio::task::spawn_blocking`）；有 host UT。
  5. `disable_dma_buf` 仅 Linux 桌面生效（`cfg(all(target_os="linux", not(target_env="ohos")))`），OHOS 不编译该路径。
  6. 快捷键 `unregister`/`remove_all`/`unregister_all` 无 monitor 泄漏、失败可回滚、本地表与 monitor 状态一致；`key_from_dioxus` 补齐 Numpad0..9/Pause/CapsLock/Clear；`HotKeyState::Released` 语义按设计落地（插件无释放事件时给出设计结论并测试）；有 UT。
  7. 进程级句柄（`OHOS_APP`、asset-resolver `PROVIDER`、notification `CLIENT`、menubar/trayicon/clipboard 静态）可随 Ability 重建刷新，重复 setup 不再静默保留旧句柄；插件注册探测仅 `Ok(None)` 视为未注册。
  8. 以下桌面 API 缺陷修复并有 UT：`DesktopFileData::name()` 不 unwrap panic；`PendingDesktopContext::resolve` 不 panic；`clipboard` 读权限被拒与空剪贴板可区分；默认菜单自动初始化与用户 `set_menubar` 无时序竞争；`menubar::simulate_menu_click` 不硬编码 window id；托盘 `TrayQuickOperation` 默认 `ability_name` 与示例契约一致、init spawn 失败状态复位、`rightClick` 内置路径有消费或明确文档化；`file_dialog` 的 `parent_window_id` 透传到 `PluginOptions`；`document::set_title` 走能力矩阵或 `window_ops::set_title` 有明确消费边界；`url::validate_reveal_path` 校验增强；记录 OHOS 启动入口返回 `()` 与桌面阻塞模型 `!` 的返回差异（D10 例外：OHOS tao `EventLoop::run` 回调模型要求 NAPI `init` 返回，不能改为 `!`）；§8 中 OHOS 死代码（`launch_ohos` 非 OHOS cfg 分支、`WindowsDrag*` OHOS 分支、无消费者的 `set_title/title_support` 等）清理。
  9. 门控通过：host-check、`cargo test -p dioxus-cli --bin dx`、`cargo test -p dioxus-desktop --lib`、`cargo test -p example-ohos-runner --all-targets`、`cargo clippy -p dioxus-cli --all-targets -- -D warnings` 全绿；llvm-cov 增量覆盖率报告；受影响启动链在真机 smoke（hello-ohos / example-ohos-runner）。
- **依赖**: 无
- **关键风险**: 默认 launch 若需在 `deps-tauri3/openharmony-ability` 暴露当前 Ability 全局句柄或 tao 默认 app 回退，需同步 companion repo `ljy9812/dioxus-ohos-deps` 并维护 patch/manifest 契约；`HotKeyState::Released` 可能受 multi-modal-input-binding 插件事件模型限制，设计阶段需确认可获取释放事件的路径或明确降级。

### Phase 2: CLI 构建/部署/模板/脚手架/脚本修复
- **目标**: 修复报告 §4（CLI 构建/部署）、§5（模板与脚手架）、§6（脚本与补丁）的全部 bug/卫生/配置漂移/功能未实现项，含 DeepLink hosts/paths、bundle identifier、dx bundle OHOS、debugger attach OHOS。
- **预估 Rust 代码量**: ≈1800 行（生产 ~1000 + UT ~800；另有脚本/模板/HBS 非 Rust 改动约 400 行）
- **预估文件**: `packages/cli/src/build/{request.rs, ohos.rs, ohos_manifest.rs, builder.rs}`、`packages/cli/src/cli/{create.rs, bundle.rs}`、`packages/cli/src/config/manifest.rs`、`packages/cli/src/workspace.rs`、`packages/cli-config/src/lib.rs`、`assets/ohos/gen/**`、`scripts/ohos/{release-smoke.ps1, perf-baseline.ps1, build-multiarch.ps1, scan-release-hooks.ps1, measure-size.ps1, check-tls-matrix.ps1}`
- **Success Criteria**:
  1. 用户设置 `CFLAGS/CXXFLAGS` 时仍保留 `--target --sysroot`（默认 flags 与用户值合并而非覆盖）；`cc_env` 不再丢弃返回值或显式说明；有 UT。
  2. Handlebars 模板关闭默认 HTML 转义（`no_escape`），JSON5/C++ 等模板输出 `&lt;`/`&amp;` 不再出现；模板渲染 UT 含 `<>&"'` 字符。
  3. `ohos.rs`：`OHOS_SDK_NATIVE` 校验路径有效；`OHOS_NDK_HOME` 无效时继续回退 `OHOS_SDK_HOME/DEVECO_SDK_HOME` 再 autodetect；autodetect 增加 Linux 候选；`sysroot_target` 未知架构返回 Err 不静默默认；`ohos_lib_dir` 未知架构返回 Err 不 panic；UT 覆盖。
  4. `--device` 参与 OHOS triple/设备推导（与 `open_ohos` 的 `hdc -t` 语义一致）；`verify_tooling_ohos` 校验 hvigorw/ohpm 可执行，报错文案补 `OHOS_SDK_HOME`；`ohos_tools` 报错文案补漏环境变量。
  5. `skip_arkts_api11_check` 以 JSON5 结构解析插入 metadata（已有 metadata 不产生重复键），读/解析失败不再静默；Linux `rpath` 不注入 OHOS；空分支清理；ohpm install 判定与清理旧产物逻辑按设计修复。
  6. `builder.rs`：`soft_kill` OHOS 路径实现或显式记录；`ensure_ohos_bftpd` 校验 `ps -ef` 输出；`.env` 写入、`hdc rport`、热重载拷贝错误不再被吞；`debugger attach` OHOS 实现（或设计确认不可行时显式报错+文档+UT）。
  7. `dx bundle` OHOS 支持：移除 `BUNDLE_UNSUPPORTED_OHOS`，复用已组装 HAP 产物打包到 bundle 输出目录；有 UT。
  8. `DeepLinkConfig` 的 `hosts/paths` 透传进 `ohos_manifest.json5` 与 `ohos_url_schemes`；OHOS bundle identifier 解析实现；UT。
  9. `create.rs` 脚手架：`adapt_ohos_scaffold` 仅在 OHOS 项目/显式选项下执行；`crate-type` 合并补 `cdylib` 而不丢弃 `rlib`；已有用户 `src/lib.rs`/`build.rs` 不被覆盖（保留/追加并提示）；`ensure_child_table` 不 panic；外部依赖（ability repo / napi 版本）锁定到 rev；有 UT。
  10. 模板：`build-profile.json5.hbs` 的 `signingConfigs`/`signingConfig` 引用一致，SDK/运行时版本可配置不硬编码漂移；清理无消费方模板（demo cpp addon/ohosTest/types/float.json 等）或按设计保留并说明；占位图标策略明确；UT。
  11. 脚本：`release-smoke.ps1` crash 标记检测恢复有效（对未过滤 hilog 或跨 tag 检测）；`perf-baseline.ps1` 在 `ok=false` 时非零退出；`build-multiarch.ps1` 加载 env.ps1 并注入 `DIOXUS_OHOS_ABILITY_SRC`；`scan-release-hooks.ps1` 清理死变量并去硬编码 features；`measure-size.ps1` 基线判定逻辑修复；`check-tls-matrix.ps1` 子串匹配健壮性复核；各脚本 SelfTest 通过。
  12. 门控通过：`cargo test -p dioxus-cli --bin dx` 全绿、`cargo clippy -p dioxus-cli --all-targets -- -D warnings` 全绿、llvm-cov 增量覆盖率报告、脚本 SelfTest 全通过。
- **依赖**: 无
- **关键风险**: 模板与脚手架改动影响所有新生成项目，需用 create 流程 UT 回归；`dx bundle`/debugger attach OHOS 涉及 hvigor/hdc 真机命令，设计阶段需定义可 host 测试边界。

### Phase 3: 资源 FFI 与热重载功能补齐
- **目标**: 补齐报告 §3 的 manganis OHOS FFI 导出缺口与 §4 的 `dx serve` hotpatch OHOS 支持缺口。
- **预估 Rust 代码量**: ≈1400 行（生产 ~800 + UT ~600）；另计可能的 ArkTS/插件非 Rust 改动。
- **与 p1 的交接接口**: 复用 p1 交付的可刷新 `OHOS_APP` 句柄（`launch_ohos::ohos_app()`）+ `setup_ohos_runtime` 插件注册链（manganis FFI 插件注册钩子由 p3 在该链上追加）、asset-resolver `PROVIDER` 刷新入口（FFI 资源解析挂接点）；p3 如需改 asset-resolver，优先新增独立模块，不重写 p1 的 `read_asset_bytes`/`native.rs` 实现。
- **预估文件**: `packages/manganis/manganis-core/src/ffi.rs`、`packages/manganis/manganis/src/{lib.rs, ohos.rs, ohos/tests.rs}`、`packages/manganis/manganis-macro/src/{ffi.rs, ffi/ohos.rs, ffi/ohos/tests.rs, lib.rs}`、`packages/cli/src/build/{assets.rs, ohos_ffi.rs, ohos_ffi/tests.rs, patch.rs, link.rs, request.rs, ohos_deploy.rs, builder.rs}`、`packages/cli/src/{serve/runner.rs, serve/mod.rs, opt/mod.rs, cli/hotpatch.rs}`、`packages/cli/assets/ohos/ffi/*` 与 `assets/ohos/gen/**/EntryAbility.ets.hbs`、`packages/desktop/src/{ffi_ohos.rs, launch_ohos.rs, lib.rs, hot_reload.rs, app.rs}`、`packages/desktop/Cargo.toml`、`packages/devtools/src/lib.rs`、`packages/subsecond/subsecond/src/lib.rs`、`examples/ohos/ohos-ffi-demo/**` 与根 `Cargo.toml`（不修改 `deps-tauri3`）
- **Success Criteria**:
  1. `manganis-core` 平台模型加入 OHOS 平台表示（`Platform::Ohos`、flags、权限/路径标识），序列化与判定有 UT。
  2. `#[ffi]` 宏支持 OHOS 平台：`generate()` 分派 OHOS 导出代码（NAPI/FFI 契约由设计阶段确定），并用 cfg 门控只对 OHOS 编译；宏 UT 覆盖生成结果与其他平台 no-op。
  3. OHOS 运行时能注册 manganis FFI 资源并解析资源路径（Asset 加载端到端路径打通），host UT + 真机示例验证。
  4. `dx serve` OHOS hotpatch 门控移除，`subsecond` OHOS 路径可用（dlopen/symbol 方案按设计）；host UT 覆盖 support 判定；真机热更新 smoke 通过，或真机不可行时给出明确设计结论与降级路径并记录 manual-tests。
  5. 门控通过：host 全量测试（cli/desktop/runner/manganis）、`cargo clippy -D warnings`、llvm-cov 增量覆盖率报告。
- **依赖**: p1
- **关键风险**: manganis OHOS FFI 可能需要新增 ArkTS 插件或 NAPI 导出约定，跨 deps-tauri3/companion repo；subsecond 在 OHOS 的 dlopen/`main` 符号行为属报告 §9 无法判定项，需真机验证或降级设计。

## 跨 phase 架构约束

- OHOS 判定统一使用 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`，禁止裸 `target_os = "linux"` 把 OHOS 归入 Linux 桌面路径（`disable_dma_buf`、rpath、asset-resolver lib 扫描等）。
- OHOS 无 tokio runtime：运行时路径不得使用 `tokio::time`、`tokio::spawn`、`tokio::task::spawn_blocking`、`Handle::current()`；改用 std thread / `futures-timer` / `futures::executor::block_on`。
- 进程级全局句柄（Ability、ResourceManager provider、Notification client 等）一律可刷新（`RwLock<Option<T>>` 或等价），不得新增 `OnceLock` 保存 Ability 会话对象。
- 任何 `deps-tauri3` 改动必须同步 companion repo `ljy9812/dioxus-ohos-deps`，并更新对应的 patches/manifest 契约；不得提交 `D:\xuqiu\dioxus-ohos\signing\` 私钥材料、`.mcp.json`、`.cargo/config.toml`。
- 平台无 API 的能力（WindowHides、AlwaysOnBottom、SetCursorPosition、StatePersistence、non-decorated title、`ctrl++` 加速器）保持显式 `Unsupported`/`Err`，不伪造成功；§9 无法判定项不做代码改动，只记录。
- 所有新行为必须有可在 host 运行的 UT（含 cfg 门控测试）；必须真机才能验证的项写入 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md` 并纳入门控待办。
- 脚本修复沿用 `scripts/ohos/*.ps1` 既有 SelfTest 模式，不引入新的外部工具依赖；模板改动需有渲染 UT。
