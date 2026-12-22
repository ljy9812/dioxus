# ohos-adaptation-fixes-r4 roadmap

## Why

`D:\xuqiu\dioxus-ohos\ohos-adaptation-gap-audit.md` 在 round3 修复后的代码（基线 tag `ohos-baseline-p10`，commit `acd0995a5`）上重新扫描主仓与 `deps-tauri3`，收敛出 92 条编号检视意见：P0 bug 11 条（#1–#11）、P1 功能未实现/降级 46 条（#12–#57）、P2 优化/卫生/死代码/注释 35 条（#58–#92），另有 §4 非问题、§5 死代码清单、§6 无法判定 8 项与 §7 撤回记录。

用户指示先同步上游 `ohdev` 分支（tao `f667d9d3`、wry `2abf093`、openharmony-ability `2a74f81d`）再核实问题是否仍存在。同步已完成（三方合并保留 round3 本地补丁，deps 各 crate host 测试与主仓 `host-check` 全绿，主仓工作区干净，同步前快照 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-prev-r4`，同步后基线快照 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`）。重新核实结论：

- **上游同步已解决**：#54 drag-drop overlay（新 wry 传递 `drag_drop_overlay`，ArkTS `WebviewBuilder.ets` 已实现 overlay Stack 与拖拽事件）——不再修复，仅在 p3 记录。
- **上游同步新增可用能力（主仓缺口仍在，由 p2 消费）**：plugin-deep-link `take_initial_uri`/`take_want_parameters`（#37、#45 设备侧解码）、plugin-clipboard `revision`/`read_mime`/`write_mime`/`read_records`/`write_records`/`write_uris`（#40）、plugin-menu `popup_commands`/`popup_menubar`（#41）、plugin-notification `actions/silent/group/sender_name/image/avatar/slot`（#36）。
- **deps 侧仍存在（归 p3）**：#16 tao `drag_window` no-op 返回 `Ok`、#17 wry `delete_cookie`/`focus_parent` no-op 返回 `Ok`、#18 tao `set_window_icon` 仅 warn、#25 tao `set_always_on_top` 子窗口失败仅 warn。
- **主仓条目仍存在**：除 #54 外，#1–#53、#55–#92 在主仓源码中均仍成立（主仓自 `acd0995a5` 未改动）。
- **§6 无法判定项核实**：
  1. #53 根窗口 `headless=true`：按设计（根窗先隐藏、WebView init 后 `visibility_after_init` 显示；`headless` 仅作为解释器初始化参数传入），不修复，p2 记录。
  2. #54 drag-drop overlay：上游同步已实现，不修复，p3 记录。
  3. #55 `window_id().unwrap_or(0)`：tao 所有窗口创建路径均赋 `Some(id)`（tao 注释亦标明 `window_id == None` 为当前不可达防御腿）；回退不触发，但主仓保留静默 `0` 仍作卫生项由 p2 处理。
  4. #56 subsecond OHOS 沙箱 dlopen：需真机验证，p2 记录核实计划与结论，无设备证据前不改代码。
  5. #57 `/data/local/tmp/dx/` 可写性：真机 `ls -ld /data/local/tmp` 为 `drwxrwx--x shell shell`（host 侧经 hdc shell 可写；app 沙箱独立 uid 只可遍历/读），常量无探测仍为缺口，由 p2 在 `cli-config` 增加探测/可配置化。
  6. 发布包 `@ohos-rs/ability*@beta.11` 二进制内容：仅 vendored 源码可反证，记录不修。
  7. #8 示例 `required-features`：已实跑 `cargo check --no-default-features --features mobile --example custom_menu --target aarch64-unknown-linux-ohos` 确认报错 `target 'custom_menu' in package 'dioxus-examples' requires the features: 'desktop'`，确为真 bug，归 p3。
  8. `wry/transparent`、`wry/devtools` OHOS 行为：新 wry 已有 transparent 传递与 devtools 状态机实现，记录不修。

## What

1. 主仓 CLI 构建/部署/脚手架/配置/模板修复（#1、#10、#11、#45 CLI 侧、#47–#52、#69–#91 中 CLI 条目）：JSON5/JSON 模板转义、`open_ohos` 启动错误回传、非法 `ohos.identifier` 显式失败、want args 编码侧死代码治理、Linux `deveco_home` 探测、`dx doctor` OHOS 检查、`[background]` 映射、可配置库名、`soft_kill` 失败处理、热重载资源推送失败语义、`OHOS_ABILITY_REV`/sibling 布局治理、请求/部署/清单校验与卫生项。
2. 主仓桌面/运行时修复（#2–#7、#12–#44、#53/#55–#67、#68 desktop 侧）：快捷键键码碰撞与映射补齐、子窗口隐藏/插件注册错误传播、文件对话框 responder 必消费、资源路径穿越拒绝、manganis FFI 模块名唯一化、启动初始化失败可观测、桌面 API 降级与错误传播、通知/深链/剪贴板/菜单暴露上游新能力、cfg 与死代码卫生、tokio 依赖门控、asset-resolver 依赖门控、subsecond wasm dead_code。
3. `deps-tauri3` 剩余修复 + 示例修复 + companion 同步（#16/#17/#18/#25 deps 侧、#8、#9、#68 examples 侧、#92；#54 记录）：tao/wry 降级 API 显式化或实现、示例 `required-features` 与 OHOS 多窗口对齐、runner 报告清空错误不吞、同步 companion 仓 `ljy9812/dioxus-ohos-deps` 并更新 pin 记录（tao `f667d9d3`、wry `2abf093`、openharmony-ability `2a74f81d`）。

## 澄清决策

1. **先同步上游 ohdev 再核实**：用户要求同步 tao/wry/openharmony-ability 的 `ohdev` 分支后重查问题是否仍存在。同步已完成，结论见 Why；本轮修复范围为同步后仍存在的条目（#54 已由上游解决，不修）。背景：用户答复「tao wry 和 openharmony-ability的ohdev分支均已更新，你同步一下，看看问题是否还在存在」。
2. **3 phase 拆分：主仓 CLI ∥ 主仓桌面/运行时 ∥ deps+示例**：p1 主仓 CLI 链、p2 主仓桌面/运行时链、p3 `deps-tauri3` + `examples/**` + companion 同步。三块文件集合不相交、可独立验证；Phase Details 表 Wave 均为 `W1`（仅表示依赖关系上无前后依赖、设计可并行），**实现**按 p1 → p2 → p3 串行派遣（用户要求「设计并行、实现串行」）。背景：用户确认 3 phase 方案。
3. **§6 无法判定项先核实再决定**：#53/#54/#55 已核实（见 Why）；#56/#57 按核实结论处理（#57 由 p2 加探测/可配置化，#56 记录真机验证计划）；`@ohos-rs/ability*@beta.11` 二进制与 `wry/transparent`/`wry/devtools` 记录不修；#8 实跑 cargo 确认是真 bug 并修复。背景：用户答复「先核实再决定」。
4. **基线**：主仓基线 `ohos-baseline-p10`（`acd0995a5`）；deps 覆盖基线快照 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`（同步后、本轮修复前）。背景：round3 收尾归档后开始新轮次。
5. **安全与提交约束**：`D:\xuqiu\dioxus-ohos\signing\` 私钥与加密密码仅限本地调试，不得提交/外发；`.mcp.json`、`.cargo/config.toml` 含个人绝对路径，不得提交；安装/克隆/系统变更需用户同意；仅本地提交，不 push（companion 仓 `ljy9812/dioxus-ohos-deps` 同步沿用既有授权）。背景：会话既有约束。

## Phase Details

### 切割策略

所选切割维度：按仓库边界 + crate（主仓 CLI 链 / 主仓桌面运行时链 / 路径依赖 `deps-tauri3` + 示例）+ 风险隔离（deps 与 companion 同步单独成 phase）。
理由：报告条目按文件归属天然落在三块互不相交的集合：`packages/cli/**`、`scripts/**` 与 CLI 模板归 p1；`packages/desktop`、`asset-resolver`、`manganis`、`subsecond`、`cli-config` 归 p2；`deps-tauri3/{tao,wry,openharmony-ability}`、`examples/**` 与根 `Cargo.toml` 示例声明归 p3。备选「按管线阶段」会让 CLI 与 desktop 共享 `cli-config`/请求协议而耦合；「2 phase 主仓 ∥ deps」会把主仓 80+ 条目压进单 phase 超出 10000 行上限。p1 与 p2 互不修改对方文件：p2 消费 `cli-config` 常量/函数（p2 自己拥有该 crate），p1 不修改 `packages/cli-config`；p3 的 `deps-tauri3` 仅被 p1/p2 只读引用，若 p3 需改变公开接口须在 p3 设计文档声明并保持主仓 `host-check` 通过。p2 跨多个 crate 不再按 crate 细分：`desktop` 的窗口/协议/快捷键改动依赖 `cli-config` 路径与 `manganis-macro`/`manganis-core` FFI 契约、`asset-resolver` 的 OHOS 覆盖路径与 `desktop` 资源协议共享同一 `..` 规范化语义、`subsecond` 与 `desktop` 热重载耦合；按 crate 拆会拆散同一 FFI/路径契约并把单 phase 压到 <1000 行。

预估 Rust 代码量（合计 ≈7600 行 ≥5000；模板/脚本/配置非 Rust 改动另计）：p1 ≈2600 行（生产 ~1400 + UT ~1200）；p2 ≈3600 行（生产 ~1900 + UT ~1700）；p3 ≈1400 行（生产 ~700 + UT ~700；另含 companion 同步与示例非 Rust 改动）。各 phase 均在 1000~8000 区间内。

| Phase | 名称 | change | 状态 | 依赖 | 验证方式 | Wave |
|-------|------|--------|------|------|---------|------|
| p1 | 主仓 CLI 构建/部署/脚手架/模板修复 | ohos-adaptation-fixes-r4-p1 | ✓ 设计完成 | — | cargo test -p dioxus-cli + clippy -D warnings + 脚本 SelfTest + llvm-cov 增量覆盖率 | W1 |
| p2 | 主仓桌面/运行时能力与卫生修复 | ohos-adaptation-fixes-r4-p2 | ✓ 设计完成 | — | cargo test（desktop/asset-resolver/manganis/subsecond/cli-config）+ clippy + llvm-cov | W1 |
| p3 | deps-tauri3 剩余修复 + 示例 + companion 同步 | ohos-adaptation-fixes-r4-p3 | ✓ 设计完成 | — | deps 各 crate cargo test/clippy + 主仓 host-check + 示例 cargo check + companion 同步 + llvm-cov | W1 |

### Phase 1: 主仓 CLI 构建/部署/脚手架/模板修复

- **目标**: 修复报告主仓 CLI 条目：
  - P0：#1（`ohos_project.rs`/`request.rs`/`assets/ohos/gen/{oh-package.json5.hbs,entry/oh-package.json5.hbs,entry/src/main/resources/base/element/string.json.hbs}` description 转义）、#10（`builder.rs` `open_ohos` 启动失败回传）、#11（`request.rs` 非法 `ohos.identifier` 显式失败）。
  - P1：#45 CLI 侧（`ohos_deploy.rs` 仅测试的 `decode_ohos_want_args`/`hex_nibble` 死代码治理，与 p2 设备侧解码对齐）、#46（hot-patch 仅 aarch64/x86_64 的显式 reject 复核/文档化，不扩大架构支持除非设计证明可行）、#47（`build/ohos.rs` `deveco_home` Linux 路径）、#48（`cli/doctor.rs` OHOS SDK/hdc/ohpm/hvigorw/OHOS target 检查）、#49（`config/manifest_mapper.rs` + `manifest.rs` `[background]` 映射与 `OhosConfig` 字段）、#50（`request.rs` OHOS 库名可配置）、#51（`builder.rs` `soft_kill` 失败处理）、#52（`builder.rs` + `ohos_deploy.rs` 热重载资源推送失败语义）。
  - P2：#69（`ohos_project.rs`/`request.rs` 未消费 `library_name`/`project_name`）、#70（默认 description 占位）、#71（模板权限 reason 占位）、#72（`EntryAbility.ets.hbs` 通知 scheme 硬编码）、#73（全屏 catch 空日志）、#74（legacy `Index.ets` 占位页）、#75（`request.rs` `rewrite_ohos_workspace_spec` 读取失败静默）、#76（`request.rs` 回退宿主 triple）、#77（`build/ohos.rs` `first_device_serial` 不查退出码）、#78（`ohos_deploy.rs` bftpd 端口子串匹配）、#79（`ohos_deploy.rs` + `serve/runner.rs` hdc 端口转发清理）、#80（`request.rs` 补校验 cc/cxx/ar/ranlib/sysroot）、#81（signed HAP 路径存在性检查）、#82（`.env` 转义）、#83（`pidof` 多 PID）、#84（`builder.rs` `open_debugger` pidof 退出码/stderr）、#85（版本编码上限校验）、#86（`ohos_manifest.rs` 反斜杠拒绝）、#87（`request.rs` 过期注释）、#88（`ohos_scaffold.rs` 硬编码 sibling 布局与 rev：可配置/更新到同步后 rev）、#89（`validate_hotpatch_support` 死代码）、#90（`BundleFormat::Ohos => true` 不可达臂）、#91（`test_harnesses.rs` 补 i686）。
- **预估文件**: `packages/cli/src/build/{ohos_project.rs,request.rs,builder.rs,ohos_deploy.rs,ohos.rs,ohos_manifest.rs,patch.rs}`、`packages/cli/src/serve/runner.rs`、`packages/cli/src/cli/{ohos_scaffold.rs,doctor.rs}`、`packages/cli/src/config/{manifest_mapper.rs,manifest.rs}`、`packages/cli/src/platform.rs`（仅 #8 上下文核对，不修改除非设计声明交接）、`packages/cli/assets/ohos/gen/**`（模板）、`packages/cli/src/build/test_harnesses.rs`、`scripts/ohos/**`（如涉及）。p1 **不**修改 `packages/desktop`、`packages/cli-config`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`。
- **Success Criteria**:
  1. description 含 `"`/`\`/换行时生成的 `oh-package.json5`/`string.json` 仍为合法 JSON5/JSON（模板渲染 UT 覆盖）。
  2. `open_ohos` 任务失败可被调用方感知（或启动前同步校验失败返回错误）；非法 `ohos.identifier` 显式 `bail!`。
  3. `dx doctor` 输出 OHOS SDK/hdc/ohpm/hvigorw/target 检查项；`[background]` 配置映射到 OHOS 产物；`deveco_home` 支持 Linux 默认路径。
  4. 模板/清单/部署/版本编码/校验/清理等 §2.5 与 P2 条目逐条修复并有 host UT；#45 死代码治理与 p2 设备侧解码分工清晰（CLI 编码格式不变）。
  5. 门控通过：`scripts/host-check.ps1`、`cargo test -p dioxus-cli --bin dx`、`cargo clippy -p dioxus-cli --all-targets -- -D warnings`、脚本 SelfTest、llvm-cov 增量覆盖率报告（主仓基线 `acd0995a5`，目标 ≥80% host 可插桩增量行，不可达分支列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p1 ↔ p2（#45）**：CLI 侧 `encode_ohos_want_args` 编码格式（`length:hex` 冒号分隔）是设备侧解码的契约；p2 在 `launch_ohos.rs` 通过 plugin-deep-link `take_want_parameters` 读取 `dioxus.args` 并解码。p1 不改编码格式、不删除 `OHOS_WANT_ARGS_KEY` 常量；p2 不修改 `ohos_deploy.rs`。
  2. **p1 ↔ p3（#88 rev）**：`ohos_scaffold.rs` 的 `OHOS_ABILITY_REV` 与 companion 同步后的 ability commit（`2a74f81d`）对齐；p3 在完成 companion 同步后在 notes/pin 记录新 commit，p1 只更新常量/配置化，不改 `deps-tauri3`。
  3. **p1 → p3（只读）**：`packages/cli/src/platform.rs` 的 OHOS feature 注入（仅 `mobile`，`--no-default-features`）是 p3 修复 #8 的前提；p1 不改变注入策略。
- **关键风险**: 模板转义修改可能影响现有模板渲染 UT 快照；`dx doctor` 新检查需在无 SDK 环境下不误报失败（降级提示）。

### Phase 2: 主仓桌面/运行时能力与卫生修复

- **目标**: 修复报告主仓桌面/运行时条目：
  - P0：#2（`accelerator.rs`/`shortcut.rs` `Clear`/`Numpad5` 键码碰撞与 `hotkey_id` 冲突）、#3（`webview.rs` 子窗口隐藏失败仅 debug）、#4（`launch_ohos.rs` + `webview.rs` 插件注册失败吞错后根窗口 panic）、#5（`protocol.rs` 文件对话框解析失败 responder 不消费）、#6（`asset-resolver/src/native.rs` `..` 路径穿越拒绝）、#7（`manganis-macro/src/ffi/ohos.rs` 固定 `mod __ffi_ohos` 重复定义；Android/iOS 家族同构问题一并处理或记录边界）。
  - P1 2.1：#12–#15 初始化/菜单/通知/新建窗口/`.env` 失败可观测。
  - P1 2.2：#16–#25 中主仓侧（`desktop_context.rs` `drag()`/`delete_cookie`/`focus_parent` 不再静默 `Ok`，改为显式错误或按 p3 接口实现；`webview.rs` 默认图标调用与 tao 能力对齐；`app.rs` `WindowHides` 主窗口、状态持久化、debug 置顶、`document.rs` 标题、`window_ops.rs` 显式拒绝保持清晰、print/zoom/query 失败传播）。deps 侧实现归 p3，p2 在主仓侧做显式错误/降级并消费 p3 兼容接口。
  - P1 2.3：#26（Released 派发）、#27（补齐 Shift/Ctrl/Alt/NumLock/ScrollLock/Multiply/Add/DecimalPoint/Divide 与 Subtract 映射）、#28（repeat 可配置/透传）、#29（`unwrap_or(0)` 卫生）。
  - P1 2.4：#30（父窗口 ID）、#31（失败与取消可区分）、#32（异步/非阻塞 I/O 与 size 失败处理）、#33（不可读条目容错语义）、#34（托盘占位类型清理/文档化）、#35（未知点击类型不静默丢弃）、#36（通知消费上游新字段）、#37（深链 `take_initial_uri`/`take_want_parameters` 封装与事件推送）、#38（自启动平台限制记录/显式错误）、#39（剪贴板错误启发式收紧）、#40（剪贴板暴露上游新 API）、#41（暴露 `popup_commands`/`popup_menubar`）、#42（`DioxusMenuIcon = ()` 清理/文档化）、#43（`accelerator_display_only` setter 或移除）、#44（muda API 一致性）。
  - P1 2.6：#53 记录不修；#55 `window_id().unwrap_or(0)` 卫生；#56 真机 dlopen 验证计划与记录（无设备证据不改代码）；#57 `cli-config` 路径探测/可配置化。
  - P2：#58（`Shutdown` cfg 漂移）、#59（`launch_virtual_dom`/`launch` 返回类型）、#60（`file_upload.rs` 文件级 `allow(unused)` 与死导入）、#61（tokio 依赖门控，`packages/desktop/Cargo.toml`/`edits.rs`/`packages/dioxus/Cargo.toml`）、#62（`HotKey::from_str` 延迟校验）、#63（`GlobalHotKeyManager::new().unwrap()`）、#64（`manganis-core` `Platform::Ohos` 零消费方）、#65（OHOS 专用类型 cfg 外溢）、#66（asset-resolver 依赖 optional 门控）、#67（subsecond wasm dead_code）、#68 desktop `Cargo.toml` 路径依赖布局说明（examples 侧归 p3）。
- **预估文件**: `packages/desktop/src/{accelerator.rs,shortcut.rs,webview.rs,launch_ohos.rs,protocol.rs,desktop_context.rs,app.rs,config.rs,document.rs,window_ops.rs,query.rs,file_upload.rs,file_dialog.rs,menubar.rs,menu_model.rs,notification.rs,deep_link.rs,autostart.rs,clipboard.rs,trayicon.rs,permission.rs,lib.rs,ipc.rs,edits.rs,default_icon.rs}`、`packages/desktop/Cargo.toml`、`packages/dioxus/Cargo.toml`、`packages/asset-resolver/{src/native.rs,Cargo.toml}`、`packages/manganis/manganis-macro/src/ffi/{ohos.rs,ffi.rs}`、`packages/manganis/manganis-core/src/ffi.rs`、`packages/manganis/manganis/src/{ohos.rs,lib.rs}`、`packages/subsecond/subsecond/src/lib.rs`、`packages/cli-config/src/lib.rs`。p2 **不**修改 `packages/cli/**`、`examples/**`、根 `Cargo.toml`、`deps-tauri3/**`。
- **Success Criteria**:
  1. `Clear`/`Numpad5` 注册不再冲突（或显式拒绝并测试）；快捷键映射表覆盖报告列出的全部键；Released 可派发；repeat 可配置。
  2. 插件注册/窗口创建/隐藏/文件对话框解析失败均向上传播或返回与取消一致的空结果；资源覆盖路径拒绝 `..`；`#[manganis::ffi]` 同模块多块不再 E0428（宏 UT 覆盖 OHOS/Android/iOS 或记录边界）。
  3. 通知/深链/剪贴板/菜单暴露上游新 API 并有 UT；`cli-config` OHOS 路径有探测/可配置与 UT；cfg/依赖门控/死代码卫生项逐条修复。
  4. #53/#54/#56 核实结论与 #56 真机验证计划写入 p2 自身设计文档（`notes/manual-tests-ohos.md` 由 p3 统一写入，p2 不修改该 notes 文件）；不伪造 PASS。
  5. 门控通过：`scripts/host-check.ps1`、`cargo test`（desktop / asset-resolver / manganis-macro / manganis / manganis-core / subsecond / cli-config / dioxus）、`cargo clippy` `-D warnings` 全绿、llvm-cov 增量覆盖率报告（主仓基线 `acd0995a5`，目标 ≥80% host 可插桩增量行，不可达分支列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p2 → p3（只读依赖）**：p2 消费新 ohdev 的 plugin-deep-link/clipboard/menu/notification API（已同步到 `deps-tauri3`）；p3 修复 tao/wry 时不得破坏这些公开接口与签名；主仓 `host-check` 为验收门。
  2. **p2 ↔ p1（#45）**：见 p1 交接接口 1；p2 实现 `launch_ohos.rs` 设备侧解码并复用 `OHOS_WANT_ARGS_KEY`（字符串常量字面值 `"dioxus.args"` 保持一致）。
  3. **p2 ↔ p3（#16/#17/#18/#25）**：p2 在 `desktop_context.rs`/`webview.rs` 按当前 deps 行为做显式错误传播；p3 若将 tao/wry 的 no-op/warn 改为实现或返回 `Err`，需保持签名兼容并在 p3 设计文档声明，p2 的测试不得依赖旧的静默 `Ok(())` 语义。
- **关键风险**: 暴露上游新 API 涉及插件版本/类型签名核对（以同步后源码为准）；cfg 收窄可能影响非 OHOS 构建，需全 host-check 验证。

### Phase 3: deps-tauri3 剩余修复 + 示例 + companion 同步

- **目标**:
  - deps-tauri3（同步后仍存在的 deps 侧条目）：#16 tao `drag_window` 不再静默 no-op 返回 `Ok`（实现或返回明确 `Err`/降级）、#17 wry `delete_cookie`/`focus_parent` 不再 no-op 返回 `Ok`（实现或明确 `Err`）、#18 tao `set_window_icon` 行为与主仓调用对齐（明确不支持错误或实现）、#25 tao `set_always_on_top` 子窗口失败处理；#54 已由上游同步解决，仅记录。
  - 示例：#8（`examples/08-apis/custom_menu.rs` + 根 `Cargo.toml` `required-features` 与 dx OHOS `--no-default-features --features mobile` 兼容，13 个 `required-features = ["desktop"]` 示例逐一验证 `cargo check --no-default-features --features mobile --example <name> --target aarch64-unknown-linux-ohos`）、#9（`multiwindow_with_tray_icon.rs` 对齐 `multiwindow.rs` 的递增 label 与 `pending.resolve().await`）、#68 examples 侧（`examples/ohos/*/Cargo.toml` 路径依赖布局说明/治理）、#92（`example-ohos-runner/src/harness/report.rs` 报告清空失败不吞错）。
  - companion 同步与记录：把同步后的 `deps-tauri3`（新 ohdev + 保留的 round3 本地补丁 + 本轮 deps 修复）同步到 companion 仓 `ljy9812/dioxus-ohos-deps`（`tao/`、`wry/`、`openharmony-ability/`），记录新 commit 到 `D:\xuqiu\dioxus-ohos\notes\ohos-setup.md`；更新 `patches/upstream/tao-wry-ability.md` pin 记录（tao `f667d9d3`、wry `2abf093`、openharmony-ability `2a74f81d` 及同步说明）；记录 #54 已解决与 §6 核实结论到 `notes/manual-tests-ohos.md` 新章节（#56 真机验证计划标注「待真机验证」）。
- **预估文件**: `deps-tauri3/tao/src/platform_impl/ohos/window.rs`、`deps-tauri3/wry/src/ohos/mod.rs`（及按需 `ohos_pure.rs`）、`examples/08-apis/{custom_menu.rs,multiwindow_with_tray_icon.rs}`、`Cargo.toml`（根，仅 `[[example]]` required-features）、`examples/ohos/*/Cargo.toml`、`examples/ohos/example-ohos-runner/src/harness/report.rs`、`patches/upstream/tao-wry-ability.md`、`D:\xuqiu\dioxus-ohos\notes\{ohos-setup.md,manual-tests-ohos.md}`（仓外记录）、companion 仓 `ljy9812/dioxus-ohos-deps`。p3 **不**修改主仓 `packages/**`。
- **Success Criteria**:
  1. #16/#17/#18/#25 deps 行为修复并有 host UT（deps 各 crate 按 crate `cargo test -p <crate> --lib` 通过，需 `LIB` 指向 `D:\xuqiu\dioxus-ohos\p3-host-stubs\target\host-stub-libs`）；`cargo clippy` `-D warnings` 清洁。
  2. #8 实跑 cargo：全部涉及示例在 OHOS `--no-default-features --features mobile` 下 `cargo check --example <name> --target aarch64-unknown-linux-ohos` 通过（或明确设计理由的例外并记录）；#9/#92/#68 examples 侧修复并有验证。
  3. companion 仓同步完成并记录新 commit；`patches/upstream/tao-wry-ability.md` 与 `notes/ohos-setup.md` pin 更新；`notes/manual-tests-ohos.md` 新章节记录 #54 已解决、§6 核实结论与待真机验证项。
  4. 主仓 `scripts/host-check.ps1` 通过；llvm-cov 增量覆盖率报告（deps 基线 `D:\xuqiu\dioxus-ohos\target\deps-tauri3-baseline-r4`，目标 ≥80% host 可插桩增量行，平台专属分支列明）。
- **依赖**: 无
- **跨 phase 交接接口**:
  1. **p3 → p1/p2（只读兼容）**：p3 保持主仓 p1/p2 依赖的 `deps-tauri3` 公开接口兼容（plugin-deep-link/clipboard/menu/notification、`tao::WindowBuilder`、wry `with_drag_drop_overlay`/`with_window_id` 等）；若 #16/#17/#18/#25 行为变更涉及签名，须在设计文档声明并保证主仓 `host-check` 通过。
  2. **p1 ↔ p3（#88 rev）**：p1 更新 `ohos_scaffold.rs` `OHOS_ABILITY_REV` 到同步后 ability commit；p3 companion 同步后记录最终 commit 供 notes 对齐。
  3. **p3 外部交接**：companion 仓 `ljy9812/dioxus-ohos-deps` 同步（沿用既有授权）；patch series 重生成与 `validate-patches.ps1` 校验由 PM 在全部 phase 提交后执行。
- **关键风险**: companion 同步经 GitHub API，需处理大文件/二进制与分支基线一致性；#8 修改根 `Cargo.toml` 可能影响桌面默认构建，需同时跑桌面 `cargo check --example` 验证。

## 跨 phase 架构约束

- OHOS 判定统一用 `cfg(target_env = "ohos")` 或 `cfg(all(target_os = "linux", not(target_env = "ohos")))`；不得把 OHOS 代码写进非 OHOS 平台分支。
- 文件归属互斥：p1 只改 `packages/cli/**`、`packages/cli/assets/**`、`scripts/**`；p2 只改 `packages/{desktop,dioxus,asset-resolver,manganis,subsecond,cli-config}/**`；p3 只改 `deps-tauri3/**`、`examples/**`、根 `Cargo.toml` 示例声明与 `patches/upstream`/notes（仓外）。跨 phase 需求通过 roadmap 交接接口声明，不得越界修改。
- 所有新行为必须有 host UT（覆盖率口径：排除 `#[cfg(test)]` 模块与测试文件，仅统计 host 可插桩新增/修改生产行，目标 ≥80%，不可达/平台专属分支列明）；不新增 `unwrap()/expect()` panic 面，既有 panic 面按报告逐项消除或受控降级。
- 新上游能力（deep-link/clipboard/menu/notification）消费以同步后 `deps-tauri3` 源码签名为准；不得凭文档臆测 API。
- 安全约束：`D:\xuqiu\dioxus-ohos\signing\` 私钥与加密密码仅限本地调试，不得提交/外发；`.mcp.json`、`.cargo/config.toml` 含个人绝对路径不得提交；安装/克隆/系统变更需用户同意；仅本地 git 提交，不 push（companion 仓同步沿用既有授权）。
- 并发约束：本机允许与其他对话并行构建（用户已放宽），但同一 agent 内任何时刻只运行一条 cargo/dx 命令；**实现阶段不并行**——PM 按 p1 → p2 → p3 串行派遣 Developer（设计阶段同 Wave 可并行）。
- 真机/手动验证项记录到 `D:\xuqiu\dioxus-ohos\notes\manual-tests-ohos.md` 新章节，状态如实标注「待真机验证」，不得伪造 PASS；#56 subsecond dlopen 与 #57 路径可写性记录核实计划。
- 全部 phase 提交后由 PM 运行 `scripts/ohos/generate-patches.ps1` 重生成 patch series 并 `validate-patches.ps1` 全量校验（manifest + freshness + replay），并完成 companion 仓同步确认。
