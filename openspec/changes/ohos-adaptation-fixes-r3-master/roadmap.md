# ohos-adaptation-fixes-r3 roadmap

## Why

`D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit-round3.md` 在 round1 修复后的代码（基线 tag `ohos-baseline-p9`，commit `f4419d25a`）上重新扫描主仓与 `deps-tauri3`（tao/wry/openharmony-ability），收敛出 21 条 bug、22 条功能未实现、24 条优化、2 条注释失实、12 条卫生、4 条零消费方与 11 条无法判定项（报告摘要为 10 条）。用户确认按**全部范围（含 deps-tauri3 与所有功能未实现项）**修复；无法判定项仅记录不修。修复前已将当前实现状态归档（tag `ohos-baseline-p9`，openspec p1–p3/master 已归档，patch series 校验通过）。

## What

1. 主仓 CLI 构建/部署/脚手架/补丁/脚本/配置修复（报告 §1 + §2 相关项）：`.cargo/config.toml` armv7 三元组、脚手架模板与 Cargo 依赖改写、`args` 透传、热重载资源失败不推送旧文件、`ohos_deploy` `[Fail]` 判定与文案、端口常量、`OHOS_NDK_HOME` 语义统一、依赖版本/workspace 改写/目录复制清理、统一权限映射到 OHOS、host 校验、hot-patch 架构门控与锚点能力一致、多架构脚本 sysroot/target 与输出目录探测、hello-ohos 产物清理。
2. 主仓桌面/资源/FFI/示例修复（报告 §3 + §4 + §2 中 desktop/examples 项）：`QueryResult` 反序列化失败回错、`MonitorBackend::release` 回滚、托盘图标缩放、`events.rs` downcast 去 unwrap、目录多选与 MIME 过滤器、冗余检查与零消费方清理、`url` 校验与 detached 错误、`launch_ohos` `Box::leak`、`Shutdown` 死代码、`expect/unwrap` 卫生、关闭事件结果、子窗口 `background_color` 接线、FFI 类型扩展（Bool/整数/浮点/Option/Result 等）、asset-resolver 存在性检查不读整文件、subsecond 锚点清理、示例与测试载体修复、悬空文档引用与仓外路径依赖说明。
3. `deps-tauri3`（wry/tao/openharmony-ability）修复与 companion 同步（报告 §5 + §1/§2 中涉及 deps 的项）：wry 多项 builder 字段/新窗口/拖拽/脚本拼接/打印文件名/cookie 上下文与 HttpOnly/HTTPS 拦截 body/JS 求值错误/bridge expect/请求字段消费；tao 窗口属性消费、标题缓存与锁中毒、异步 setter 降级与队列一致性、子窗口可见性回滚、`WindowResize` 派发、IME 事件、按键 Action 映射、NewWant 解析、monitor 回退、rwh_04/05 非 panic 降级；ability scheme handler 重复注册/回滚、`https_protocol_for_url`、响应体、js_proxy/拦截回滚、无痕/HTTP 认证显式拒绝、剪贴板 HTML/图片解码、accessibility 退订回滚、资源读取错误、几何/布局回退、软键盘降级；改动同步到 companion 仓 `ljy9812/dioxus-ohos-deps`。

## 澄清决策

1. **修复范围：全部（含 deps-tauri3）**：主仓与 `deps-tauri3` 的全部 bug/功能未实现/优化/卫生/注释失实/零消费方项均修复；`deps-tauri3` 改动同步 companion 仓。背景：用户在 rb-propose 澄清中选择「全部（含 deps-tauri3）」。
2. **无法判定项仅记录不修**：报告 §8 的无法判定项（报告表共 11 行）不修改，由归属 phase 在设计文档/notes 中记录核实结论与卡点——归属 p1 的 CLI release 环境变量读取，归属 p2 的 hot-patch 同步锁（`packages/desktop/src/app.rs`）与 `custom_menu` eprintln，归属 p3 的无痕/HTTP 认证、native-event controller、`create_pdf` 回调、RGBA 格式、`run_return`、composite 缩放、`clear_all_browsing_data`、`ensure_engine` 等。背景：与 round1 的 §9 record-only 处理一致。
3. **3 phase 拆分：主仓 CLI ∥ 主仓桌面/运行时 ∥ deps-tauri3**：三者文件集合不相交、可独立验证；Phase Details 表 Wave 列均为标准 `W1`（仅表示依赖关系上无前后依赖、设计可并行），**实现**因本机构建并发约束由 PM 按 p1 → p2 → p3 串行派遣执行，不按 Wave 并行实现。背景：用户确认 3 phase 方案。
4. **当前状态已归档**：round1 修复结果在 `ohos-baseline-p9`（`f4419d25a`），本 change 以该 tag 为基线。背景：用户要求「先归档当前状态」。
5. **安全与提交约束**：`D:\xuqiu\dioxus-ohos\signing\` 私钥与加密密码不得提交/外发；`.cargo/config.toml` 含个人绝对路径，不得提交（修复项需改为不依赖入库路径或文档化）；仅本地提交，不 push（companion 仓同步沿用既有授权）。背景：会话既有约束。

## Phase Details

### 切割策略

所选切割维度：按 crate + 仓库边界（主仓 CLI 链 / 主仓桌面运行时链 / 路径依赖 deps-tauri3）+ 风险隔离（deps 外部依赖与 companion 同步单独成 phase）。
理由：报告条目天然按模块归属落在三块互不相交的文件集合：CLI/脚手架/脚本与 desktop/asset/FFI 分属不同 crate，`deps-tauri3` 是独立路径依赖仓需额外 companion 同步与 patch 重生成验证。备选「2 phase 主仓 ∥ deps」会把主仓内 40+ 文件压进单个 phase（文件数超 15 且语义混杂 CLI 构建链与桌面运行时）；「按管线阶段」会迫使 CLI 与 desktop 共享同一文件/接口，耦合更高。三块跨 crate 无环依赖：p1 与 p2 不互相修改对方文件，p3 仅修改 `deps-tauri3` 与 companion 仓；p1/p2 对 `deps-tauri3` 只读引用（若发现接口缺口由 p3 提供并在其设计文档中声明交接，不修改对方产物）。

跨 crate 必要性说明：p1 全部 Rust 条目位于 `dioxus-cli` 单一 crate（其内嵌模板/脚本非独立 crate），另仅涉及示例 crate 的小规模配置/build 脚本（`examples/ohos/hello-ohos/{Cargo.toml,build.rs}`）及本地 `.cargo/config.toml`/`scripts/ohos/**`，不构成独立 phase。p2 条目分布在 `dioxus-desktop`、`asset-resolver`、`subsecond`、`manganis-macro`/`manganis`、`cli-config` 及示例，但它们共享同一条「桌面运行时 + 资源/FFI」语义边界：FFI 宏类型扩展（manganis-macro）与其 ArkTS 模板（`packages/cli/assets/ohos/ffi/**`）及 `ohos_ffi.rs` 校验强耦合，必须同 phase 修改以免契约漂移；desktop 的 `window_ops`/`file_dialog`/`events` 等与示例/runner 测试载体直接验证同一批 API；拆成更细 phase 会把同一 FFI 契约或同一 API 表面分到两个 phase。p3 全部条目位于 `deps-tauri3` 三个 crate（wry/tao/openharmony-ability），按仓库边界独立成 phase。因此在用户确认的 3 phase 前提下不再按 crate 细分。

预估 Rust 代码量（合计 ≈7000 行 ≥5000；脚本/配置/模板非 Rust 改动另计）：p1 ≈2200 行（生产 ~1100 + UT ~1100）；p2 ≈2100 行（生产 ~1100 + UT ~1000）；p3 ≈2700 行（生产 ~1650 + UT ~1050）。各 phase 均在 2000~8000 区间内。

| Phase | 名称 | change | 状态 | 依赖 | 验证方式 | Wave |
|-------|------|--------|------|------|---------|------|
| p1 | 主仓 CLI 构建/部署/脚手架/脚本修复 | ohos-adaptation-fixes-r3-p1 | 📦 已归档 | — | cargo test -p dioxus-cli + clippy -D warnings + 脚本 SelfTest + llvm-cov 增量覆盖率 | W1 |
| p2 | 主仓桌面/资源/FFI/示例修复 | ohos-adaptation-fixes-r3-p2 | 📦 已归档 | — | cargo test（desktop/asset-resolver/manganis 宏/subsecond/runner）+ clippy + llvm-cov | W1 |
| p3 | deps-tauri3（tao/wry/ability）修复与 companion 同步 | ohos-adaptation-fixes-r3-p3 | 📦 已归档 | — | deps 各 crate cargo test/clippy + 主仓 host-check + companion 同步 + llvm-cov | W1 |

### Phase 1: 主仓 CLI 构建/部署/脚手架/脚本修复
- **目标**: 修复报告 §1（除纯 deps 项）与 §2 中 CLI/示例构建相关全部 bug/优化/卫生/功能未实现项：`.cargo/config.toml` armv7 三元组与个人路径治理、脚手架 `app.rs` inner attribute 注入位置与 `rewrite_dioxus_dependency` workspace 合并、`update_ohos_main_rs` App 入口识别、`is_ohos_project` 判定、OHOS dev 启动 `args` 透传、热重载资源失败不推送旧文件、server 子进程结果处理、`ohos_deploy` 复用 `[Fail]` 错误判定与文案修正、端口常量、`OHOS_NDK_HOME` 语义与脚本统一、能力包版本漂移、`rewrite_ohos_workspace_spec` 范围、`copy_ohos_package_dir` 清理、vendor 清单范围、统一权限映射到 OHOS、host 校验收紧、hot-patch 架构门控与锚点能力一致、`build-multiarch.ps1` armv7 sysroot/target 与 `Find-MultiarchHap` 探测、hello-ohos 默认 feature 包含平台层、hello-ohos 8MB 产物与日志清理。
- **预估文件**: `packages/cli/src/cli/ohos_scaffold.rs`、`packages/cli/src/build/{ohos_deploy.rs,builder.rs,request.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、`packages/cli/src/serve/runner.rs`、`packages/cli/src/config/{manifest_mapper.rs,dioxus_config.rs}`、`packages/cli/assets/ohos/gen/**`（按需）、`scripts/ohos/build-multiarch.ps1`、`.cargo/config.toml`（不入库治理）、`examples/ohos/hello-ohos/{build.rs,Cargo.toml,.gitignore,assets/large-8mb.bin,build-ohos.log}`、`packages/cli/src/build/request.rs` 测试、notes 记录。p1 **不**修改 `packages/cli/assets/ohos/ffi/**`（归 p2）。
- **Success Criteria**:
  1. 脚手架生成/改写的 OHOS 工程可 `cargo check`：inner attribute 位于文件顶部，`workspace = true` 与 `path` 不再同时出现非法组合，`App` 入口识别覆盖常见可见性/宏修饰，`is_ohos_project` 不再因子串误判。
  2. OHOS dev 启动透传 `args`；热重载资源编译失败时不推送旧产物；`ohos_deploy` 所有 hdc 调用统一按退出码+`[Fail]`/`error:` 判定并给出准确日志文案；端口 9021 使用常量。
  3. `OHOS_NDK_HOME` 在 CLI 与脚本中语义一致（仅设该变量时多架构脚本路径正确）；armv7 sysroot 与 clang target 映射一致；`Find-MultiarchHap` 不硬编码输出目录；能力包版本与 workspace 依赖改写覆盖一致；包目录复制清理目标残留；vendor 清单递归与清理范围一致；hello-ohos 默认 feature 包含平台层。
  4. 统一 `permissions` 配置映射到 OHOS `module.json5` 权限；host 校验拒绝非法 `-` 位置与 `..`；hot-patch 前置检查按架构锚点能力放行（armv7/i686 明确拒绝而非运行期必败）。
  5. 门控通过：host-check、`cargo test -p dioxus-cli --bin dx` 全绿、`cargo clippy -p dioxus-cli --all-targets -- -D warnings` 全绿、脚本 SelfTest 通过、llvm-cov 增量覆盖率报告（目标 ≥80% host 可插桩增量行，不可达分支列明）。
- **依赖**: 无
- **跨 phase 交接接口**: 无直接代码交接；p1 修改的 `serve/runner.rs` hot-patch 门控与 `build/patch.rs` 锚点能力均为 `dioxus-cli` 内部实现（subsecond 在 `packages/subsecond`、锚点常量在 `build/patch.rs`），对 `deps-tauri3` 仅作只读引用、不要求 p3 改接口；`examples/ohos/hello-ohos/Cargo.toml` 默认 feature 归 p1（p2 不修改该文件）；`packages/cli/assets/ohos/ffi/**` 与 `packages/cli/src/build/ohos_ffi.rs` 归 p2（p1 不修改）。
- **关键风险**: `.cargo/config.toml` 属本地个人配置不入库，修复需以脚本/文档/生成方式落地并验证不提交。

### Phase 2: 主仓桌面/资源/FFI/示例修复
- **目标**: 修复报告 §3（桌面 API）、§4（资源/FFI/subsecond）、§2 中 desktop/examples/tests 相关项及 §7 零消费方：`QueryResult` 反序列化失败返回错误、`MonitorBackend::release` 失败回滚、托盘图标指定尺寸缩放、`events.rs` 21 处 downcast 去 unwrap、目录多选与 MIME 过滤器、`file_dialog` 冗余检查、`DesktopDataTransfer`/`resource_dir`/`pre_rendered`/`Shutdown` OHOS 分支零消费方清理或接线、`url` 双重校验与 detached 错误返回、`launch_ohos` `Box::leak` 治理、webview/document/element/protocol `expect/unwrap` 卫生、关闭事件结果处理、子窗口 `background_color` 接线到 `WindowBuilder`、ArkTS FFI 类型支持扩展（Bool/整数/浮点/Option/Result 等，按设计确定最小完整集合）、`asset_path` 存在性检查不读整文件、subsecond OHOS 不查 `main` 符号、`signal-hook` cfg 收窄、runner menu/tray autotest 与文案失实、悬空 `notes/manual-tests-ohos.md` 引用治理、多窗口示例丢弃 context、仓外路径依赖说明。
- **预估文件**: `packages/desktop/src/{app.rs,shortcut.rs,default_icon.rs,events.rs,file_upload.rs,file_dialog.rs,url.rs,launch_ohos.rs,webview.rs,document.rs,element.rs,protocol.rs,desktop_context.rs,window_ops.rs,config.rs,lib.rs}`、`packages/desktop/Cargo.toml`、`packages/asset-resolver/src/native.rs`、`packages/subsecond/subsecond/src/lib.rs`、`packages/manganis/manganis-macro/src/{ffi.rs,ffi/ohos.rs}`、`packages/manganis/manganis/src/{ohos.rs,lib.rs}`、`examples/ohos/example-ohos-runner/src/{tests/menu.rs,tests/tray.rs,views/manual.rs}`、`examples/08-apis/{multiwindow.rs,notification.rs}`、`packages/cli-config/src/lib.rs`（注释引用）、`packages/cli/assets/ohos/ffi/{ffi_registry.ets,ManganisFfiPlugin.ets,plugins.ets}`、`packages/cli/src/build/ohos_ffi.rs`（仅 FFI 类型校验与模板契约联动）、`README`/文档引用。p2 **不**修改 p1 拥有的 `packages/cli/src/build/{builder.rs,request.rs,ohos_deploy.rs,ohos_project.rs,ohos_manifest.rs,patch.rs}`、`cli/ohos_scaffold.rs`、`serve/runner.rs`、`scripts/**`。
- **Success Criteria**:
  1. 桌面 API 错误路径可观测且不静默吞错：`QueryResult` 反序列化失败返回错误响应、`MonitorBackend::release` 失败恢复已注册状态、`url::open_url_detached` 错误可返回、关闭事件发送结果被处理；`events.rs` 无 downcast `.unwrap()` panic 面。
  2. 目录多选不再被 `validate()` 拒绝并产生正确选择结果；MIME-only 过滤器在 OHOS/桌面实现中有明确映射或受控降级并测试；子窗口 `background_color` 透传到 tao `WindowBuilder`；零消费方项按设计清理或完成接线。
  3. FFI 宏支持设计确定的扩展类型集合并生成正确 ArkTS 绑定（宏 UT 覆盖各类型与不支持类型错误）；asset-resolver 存在性检查不读取整个文件内容；subsecond OHOS 不查询 `main` 符号。
  4. 示例与测试载体修正：runner menu/tray 默认构建不再恒 Skip（或明确说明并修复文案）、`manual.rs` 文案与 cfg 一致、悬空文档引用有明确处置、多窗口示例消费 `PendingDesktopContext`、仓外路径依赖有说明/可选覆盖方式。
  5. 门控通过：host-check、`cargo test`（desktop / asset-resolver / manganis 系列 `--lib --tests` / subsecond / devtools / example-ohos-runner）、`cargo clippy` `-D warnings` 全绿、llvm-cov 增量覆盖率报告（目标 ≥80% host 可插桩增量行，不可达分支列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p2 内部 FFI 契约**：`manganis-macro` 生成的 ArkTS 绑定与 `packages/cli/assets/ohos/ffi/{ffi_registry.ets,ManganisFfiPlugin.ets}`、`packages/cli/src/build/ohos_ffi.rs` 同属 p2，模板与校验改动由 p2 负责，避免跨 phase 契约漂移。
  2. **p2 → p3（只读依赖）**：p2 的 `window_ops.rs` 调用 `deps-tauri3/tao` 既有 `WindowBuilder::with_background_color`（`tao/src/window.rs:661`）与 `normalize_ohos_child_config` 字段；p3 不得修改该 builder 签名/语义；若 p3 发现必须变更，需在 p3 设计文档声明交接并保持向后兼容。
  3. **p2 → p3（只读依赖）**：p2 的 FFI/热重载改动不改 `deps-tauri3` wry/ability 接口，p3 的 wry/ability 改动不得破坏主仓现有调用面（主仓 host-check 为验收门）。
- **关键风险**: FFI 类型扩展需保持与 CLI ArkTS 模板/宏生成契约一致；`window_ops` 与 tao `WindowBuilder` 接口需与 p3 设计声明交接。

### Phase 3: deps-tauri3（tao/wry/ability）修复与 companion 同步
- **目标**: 修复报告 §5 全部可判定条目（wry §5.1、tao §5.2、openharmony-ability §5.3）并同步 companion 仓（§1/§2 无 deps 代码修复项，仅 `patches/upstream/tao-wry-ability.md` pin 记录与 notes）：wry 消费 `WebViewAttributes` 字段、`NewWindowFeatures`/拖拽路径、脚本拼接、打印文件名、`close_devtools` 错误、cookie URL 上下文与 HttpOnly、`dispose_child` 结果、响应头转换、HTTPS 拦截 body 与长度头、JS 求值失败错误、bridge runtime `expect`、`WebviewCreateRequest` 字段消费；tao 窗口属性消费（含 `set_window_icon`、`set_cursor_position`、scancode 转换、`SaveState`/`Pause` 日志、首个 UIAbility 窗口 `create_os_window` 路径）、标题缓存初始化与锁中毒处理、`set_cursor_grab`/`set_ignore_cursor_events`/`set_cursor_visible`/`set_content_protection` 降级与队列一致性、子窗口 `set_visible` 回滚、`WindowResize` 派发、IME 事件、按键 Action 映射、`EventLoop::new` expect、`Box::leak`、NewWant 解析失败不派发空 URLs、monitor 回退、rwh_04/rwh_05 非 panic 降级；ability scheme handler 重复注册覆盖/失败回滚、`clear_scheme_handlers` 结果处理、`https_protocol_for_url` IPv6、响应体 `to_str`、请求体契约、js_proxy/拦截回滚、`set_web_debugging_access`、置顶降级、`request_user_attention`、自启动、剪贴板 HTML/图片解码、accessibility 退订回滚、资源读取错误、几何/布局回退、软键盘降级。报告 §8 的无法判定项（报告表共 11 行；含 §5.3/§8 重复的「无痕模式/HTTP 认证」与「native-event controller 校验」、wry `create_pdf` 回调语义与 RGBA 格式、tao `run_return` 返回值与 composite 缩放口径、`clear_all_browsing_data` 范围、`ensure_engine` 等）按澄清决策 2 **仅核实并记录结论，不修改代码**（归属 p1/p2 的 CLI 环境变量读取、hot-patch 同步锁、`custom_menu` eprintln 由对应 phase 在设计文档/notes 记录）。
- **预估文件**: `deps-tauri3/wry/src/ohos/mod.rs`（及按需 `deps-tauri3/wry/src/ohos/*`）、`deps-tauri3/tao/src/platform_impl/ohos/{window.rs,event_loop.rs,monitor.rs}`、`deps-tauri3/openharmony-ability/crates/{plugin-webview/src/{protocol.rs,contracts.rs,js_proxy.rs,client.rs,cookies.rs,handle.rs,events.rs,callbacks.rs},plugin-window/src/client.rs,plugin-clipboard/src/lib.rs,plugin-accessibility/src/lib.rs,plugin-resource/src/lib.rs,plugin-autostart/src/lib.rs,ability/src/app/{geometry.rs,display_layout.rs,surfaces.rs}}`、`patches/upstream/tao-wry-ability.md`（pin 更新记录）、companion 仓 `ljy9812/dioxus-ohos-deps`。
- **Success Criteria**:
  1. wry/tao/ability 全部 §5 可判定条目的 bug 与功能未实现项修复（§8 无法判定项按决策 2 仅核实记录、不改代码）：scheme handler 重复注册可覆盖旧回调、失败回滚；accessibility 退订失败回插；tao 标题缓存正确初始化且无锁中毒 panic、子窗口可见性失败回滚、`WindowResize` 正常派发、按键未知 Action 不误判 Released、NewWant 解析失败不派发空 URLs、rwh_04/rwh_05 返回明确不支持错误而非 `unreachable!`；wry HTTPS 拦截保留 body 与长度头、cookie HttpOnly 可读、bridge runtime 错误可传播。
  2. deps 各 crate 在宿主可测部分有 UT（`cargo test` 通过）、`cargo clippy` `-D warnings` 清洁；主仓 `scripts/host-check.ps1` 通过（含 OHOS target check）。
  3. companion 仓 `ljy9812/dioxus-ohos-deps` 同步更新（记录新 commit 到 `D:\xuqiu\dioxus-ohos\notes\ohos-setup.md`）；`patches/upstream/tao-wry-ability.md` pin 记录更新；patch series 在全部 phase 提交后重生成并 `validate-patches.ps1` 校验通过（由 Final/PM 执行）。
  4. llvm-cov 增量覆盖率报告（deps 仓内可插桩增量行目标 ≥80%，宿主不可达/平台专属分支列明）；真机相关项记录到 `notes/manual-tests-ohos.md` 新章节并标注「待真机验证」。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p3 → p1/p2（只读兼容）**：p1 的 `serve/runner.rs` hot-patch 门控与 `build/patch.rs` 锚点能力（subsecond/锚点均在主仓 `packages/`）及 p2 的 `window_ops.rs`（依赖 `tao::WindowBuilder::with_background_color` 既有签名）、FFI 模板（依赖 wry 既有 JS 桥接口）仅只读引用 `deps-tauri3` 既有公开接口；p3 保持这些公开接口/行为兼容；若确需变更，在 p3 设计文档声明并在 SC 中给出兼容验证（主仓 host-check + 相关 UT）。
  2. **p3 外部交接**：companion 仓 `ljy9812/dioxus-ohos-deps` 同步（记录新 commit 到 notes/ohos-setup.md）；`patches/upstream/tao-wry-ability.md` pin 记录由 p3 更新；patch series 重生成由 PM 在全部 phase 提交后执行。
- **关键风险**: `deps-tauri3` 位于主仓之外且 companion 同步需 GitHub API；ArkTS 侧契约不在仓内（§8 无法判定项不得臆改）。

## 跨 phase 架构约束

- OHOS 判定统一用 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`；不得把 OHOS 代码写进非 OHOS 平台分支。
- p1/p2 不修改 `deps-tauri3`；p3 不修改主仓 `packages/**`（仅更新 `patches/upstream` 记录与 notes）；三 phase 文件集合互不相交，跨 phase 接口需求在设计阶段通过 roadmap 交接接口说明声明。
- 所有新行为必须有 host UT（按既有覆盖率口径：排除 `#[cfg(test)]` 模块、仅统计 host 可插桩新增/修改生产行，目标 ≥80%，不可达分支列明）。
- 禁止新增 `unwrap()/expect()` panic 面；既有 panic 面按报告逐项消除或给出受控降级。
- 安全约束：`D:\xuqiu\dioxus-ohos\signing\` 私钥与加密密码仅限本地，不得提交/外发；`.cargo/config.toml` 含个人绝对路径不得提交；安装/克隆/系统变更需用户同意；仅本地 git 提交，不 push（companion 仓同步沿用既有授权）。
- 并发约束：本机有其他对话在构建 rust 程序，任何 cargo/dx 构建前检查 `Get-Process cargo,rustc,link` 并等待空闲，任何时刻只运行一条构建命令；虽然 roadmap Wave 列均为 W1，**实现阶段不并行**——PM 按 p1 → p2 → p3 串行派遣 Developer（设计阶段可并行）。
- 真机/手动验证项记录到 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md` 新章节，状态如实标注「待真机验证」，不得伪造 PASS。
- 全部 phase 提交后由 PM 运行 `scripts/ohos/generate-patches.ps1` 重生成 patch series 并 `validate-patches.ps1` 全量校验（manifest + freshness + replay）。
