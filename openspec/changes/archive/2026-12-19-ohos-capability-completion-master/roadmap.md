# ohos-capability-completion roadmap

> 状态：已完成（2026-12-19）——P1–P8 全部完成并留验收记录；W6/p8 已交付并复跑 fork CI。范围与通知基线已由用户确认。
> 基线（2026-12-17 起）：`dioxus` 分支 `gate/ability-main`；deps-tauri3 锁 tao `ff4bd4ea` /
> wry `22b3af7` / ability `d723ff89`（2026-12-18 由 `a91be16b` rebase，见 `notes/ohos-setup.md`）；适配提交
> `6664fa131`；旧快照备份在 `target/deps-tauri3-prev`。
> 依据：`notes/dioxus-ohos差距分析.md`（31 项）、2026-12-16 三份只读探查、Tauri OHOS
> 分支的测试设施（`D:\xuqiu\pr-sync\tauri`）。

## Why

核心闭环（交叉编译 → 签名 HAP → 安装 → ArkWeb 渲染 → IPC → 资源 → 页面重载）已在真机
跑通，但离“可交付的桌面能力”还有五类缺口：

1. **工作区未提交**：约 30+ 项未提交改动（25 个已跟踪 M/D + 7 个未跟踪条目，含
   `examples/ohos/`、`.claude/`、`openspec/`、`.openspec.yaml` 等；以 `git status`
   逐文件清点为准）是当前唯一可运行状态，HEAD 本身不可运行；任何结论都只对工作区成立。
2. **跨平台 cfg 回归**：`dioxus` facade 关闭 desktop 默认特性；`any(not(android), not(ohos))`
   恒真把 native-tls 拉进 OHOS；openssl-vendored 引用不存在的 feature（工作区已删但未提交）。
   会伤到 win/mac/Linux。
3. **桌面能力只有底座**：dioxus-desktop 侧菜单/托盘/快捷键是 `()` 存根，文件框返回空
   `vec![]`，剪贴板无原生抽象，通知/深链/权限/自启无 API；ability 插件侧大多已具备
   （menu/statusbar/global-shortcut/files/clipboard/deep-link/url/autostart/permission），
   唯一缺失是 notification。
4. **测试与归档空白**：runner 的 Manual 用例被 harness 统一改写为通用 Skip（per-case
   说明是死代码）；没有手动用例文本归档；设备端 UT 无脚本；faultlog 未纳入报告回收。
5. **工程化空白**：dx init 无 OHOS scaffold、dx serve HMR 未真机验证、dx bundle 仅目录
   透传、版本校验误报、release 体积与 TLS 未评估、无 CI/多设备矩阵。

用户验收要求（2026-12-16 确认）：每个功能实现后必须有 UT 测试、example-ohos-runner
自动测试与手动用例，手动用例以文本归档；参考 Tauri 项目的测试设施。

## What

按差距分析 31 项 + 决策点拆成 8 个 phase，覆盖除以下明确排除项外的全部内容：

- **#27 Fullstack 服务端**：桌面形态只有客户端，不在本 roadmap（需独立部署方案）。
- **#31 §4.4 渲染路线**（winit-ohos / arkit / NSH 原生渲染）：单独立项评估，不并入
  能力补齐。

每个 phase 的共同交付物（缺一不可，写入各自 Success Criteria）：

1. 实现代码（OHOS 分支 + 非 OHOS 行为不变）；
2. 宿主机 UT（`cargo test`，纯逻辑/映射/校验层）；
3. example-ohos-runner 用例：能自动断言的一律 `Auto`/`SideEffect`，只能人看的标
   `Manual` 并由 harness 显示真实原因；
4. 手动用例追加到 `notes/manual-tests-ohos.md`（Tauri 9 列模板 + T0/T1 + 模块统计）；
5. 设备回归通过（有设备时 `scripts/ohos-autotest.ps1` exit 0）。

## 澄清决策

| # | 决策 | 结论 | 背景 / 影响 |
|---|---|---|---|
| D1 | roadmap 范围 | **全量 8 个 phase** | 用户 2026-12-16 确认；覆盖 P0/P1/P2 全部差距，phase 可单独验收 |
| D2 | 通知（#23） | **迁 ability 上游 main 并接入** | 用户确认。上游 main 有 notification 插件；先做 main 编译+设备冒烟对比门禁，再整体迁移，保留 Eulogize revision 回滚点 |
| D3 | 菜单/托盘形态 | 运行时 API（`Menu::new` / `window.set_menu` / `menu.popup`），托盘映射 `plugin-statusbar`，不照搬桌面托盘模型 | 差距分析 §13 已定；扩展 `Config` 的路线不采用 |
| D4 | 手动用例归档 | `notes/manual-tests-ohos.md`，照搬 Tauri 9 列模板（一级/二级/三级场景、用例名、T0/T1、预置条件、步骤、预期、备注）+ 每模块统计表 | 用户要求“手动用例需要文本归档”；所有 phase 的验收硬性项 |
| D5 | UT 分层 | 宿主机 `cargo test`（纯逻辑）+ 设备端 `#[cfg(test)]`（照 Tauri `ohos-rust-ut` 的 hdc 执行脚本） | Phase 2 建基础设施，后续 phase 使用 |
| D6 | 测试钩子形态 | 只在 `autotest` feature + `target_env="ohos"` 编译；`simulate_*` 注入真实事件同一入口；未实现必须 Skip；release 不含钩子 | 避免假 Pass 与发布泄漏 |
| D7 | 事件/异步 | OHOS 启动路径无 tokio runtime，超时一律 `futures-timer` | 已知缺陷约束（tokio::time/spawn 会 panic） |
| D8 | 三仓库版本 | tao/wry/ability 同组移动，禁止混用注册表版本；`DIOXUS_OHOS_ABILITY_SRC` 必须设置 | deps-eulogize 的 path 依赖链 |
| D9 | 设备与 CI | 设备测试保持手动脚本（`ohos-autotest.ps1` / 新增 UT 脚本）；CI 只做宿主机矩阵，设备层作为 Gate 2 人工执行 | Tauri 同策略：OHOS 设备测试不进 CI |

## Phase Details

### 切割策略

所选切割维度：**按依赖层 + 按风险隔离（组合）**。

- 依赖层：p1（基线固化）→ p2（测试设施）→ p3（ability 基线迁移门禁）是所有后续
  phase 的前置供料；p4–p7 各自在 `packages/desktop` 的不同能力模块（files/clipboard、
  menu/tray/shortcut、window/input、CLI）上独立可验证；p8 依赖全部能力的发布数据。
- 风险隔离：p3（ability 整体迁移）与 p8（rustls/LTO/多架构）单独成 phase，先行/后置
  验证，避免把高风险改动混入能力实现。
- 备选维度“按 crate”不选：dioxus 侧改动集中在 `packages/desktop` 一个 crate，按 crate
  切会产生大量跨 phase 的 `lib.rs` 冲突；用能力模块作缝更干净。

| Phase | 名称 | change | 状态 | 依赖 | 验证方式 | Wave |
|-------|------|--------|------|------|---------|------|
| p1 | 基线固化与跨平台回归 | ohos-capability-completion-p1 | ✅ 完成 2026-12-16 | — | host check 矩阵 + 设备 runner 回归 | W1 |
| p2 | 测试与归档基础设施 | ohos-capability-completion-p2 | ✅ 完成 2026-12-16 | p1 | host cargo test + 设备 UT 脚本 + 归档文件评审 | W2 |
| p3 | ability 基线迁移与通知 | ohos-capability-completion-p3 | ✅ 完成 2026-12-16 | p2 | main checkout 编译/冒烟门禁 + 设备 runner + 真机通知 | W3 |
| p4 | 文件对话框、剪贴板与系统集成 | ohos-capability-completion-p4 | ✅ 完成 2026-12-16 | p3 | host UT + runner auto/side-effect + manual | W4 |
| p5 | 菜单、托盘、全局快捷键 | ohos-capability-completion-p5 | ✅ 完成 2026-12-17 | p3 | host UT + runner 钩子注入 + manual | W5 |
| p6 | 窗口、多窗口与输入复验 | ohos-capability-completion-p6 | ✅ 完成 2026-12-16 | p3 | host UT + runner side-effect + manual | W4 |
| p7 | dx 工具链与设备自动化 | ohos-capability-completion-p7 | ✅ 完成 2026-12-17 | p2 | CLI 单测 + dx init 冒烟 + HMR 真机验证 | W5 |
| p8 | 发布工程与上游化 | ohos-capability-completion-p8 | ✅ 完成 2026-12-19 | p4,p5,p6,p7 | release 冒烟 + rustls 矩阵 + 体积对比 | W6 |

Wave 说明：p4 与 p6 同 Wave（文件/剪贴板 vs 窗口/输入，共享 `lib.rs`/`Cargo.toml` 的
小冲突由 PM 合并）；p5 与 p7 同 Wave（desktop vs CLI，文件面基本不重叠）。Wave 间严格
串行，merge + 门控通过才进下一 Wave；并行 subagent 上限 4。p7 最早可 W3，置于 W5 是
与 p5 并行的排期选择。

路径基准：`scripts/`、`notes/`、`signing/` 指工作区根 `D:\xuqiu\dioxus-ohos\` 下的目录；
`packages/...`、`examples/ohos/...`、`openspec/...`、根 `Cargo.toml`、`.github/` 相对
`dioxus` 仓库根（`D:\xuqiu\dioxus-ohos\dioxus\`）。

### Phase 1: 基线固化与跨平台回归

- **目标**: 把当前工作区变成可回退、可复现的 baseline，并修掉会伤到 win/mac/Linux 的
  cfg 回归。
- **范围**: 差距 #2（未提交运行期接线）、#28（四项 cfg 回归）、#6 的环境引导脚本化、
  P0-1/P0-2。
- **预估文件**: ~30 个既有未提交文件分组提交 + 新增
  `scripts/host-check.ps1`、`notes/ohos-example-patches.md`；
  `packages/dioxus/Cargo.toml`、根 `Cargo.toml`、`packages/desktop/Cargo.toml` 的
  feature 修正。
- **预估代码量**: ~200–400 行 Rust（cfg/feature 修正），其余为脚本（~150 行 PowerShell）
  与文档；无新业务逻辑。低于 §3.1③ 的 <1000 行下限参考，但 HEAD 当前不可运行，属紧急
  基线且必须最先独立验收/可回退，故单独成 phase。
- **Success Criteria**:
  1. 约 30+ 项未提交改动分组入库（以实现时 `git status` 逐文件清点为准确；运行期接线 /
     CLI / desktop / examples / 测试载体 / 工具配置）；`.claude/`、`openspec/`、
     `.openspec.yaml` 入库，`.cargo/config.toml`、`.botbrain/` 等个人路径/生成产物不入库。
  2. `packages/dioxus/Cargo.toml:26` 恢复 desktop 默认特性，`packages/desktop/Cargo.toml:87`
     `any(not(android), not(ohos))` → `all(...)`，`:61` 的 `all(linux, not(ohos))` 与
     openssl-vendored 删除一并提交。
  3. `scripts/host-check.ps1` 五组检查全绿：默认 / mobile / desktop / `--features autotest` /
     `aarch64-unknown-linux-ohos --features mobile`。
  4. 设备 runner 现有 6 条用例回归（4 auto pass / 2 manual skip），
     `ohos-autotest.ps1` exit 0。
  5. `notes/ohos-example-patches.md` 就位，记录 08-apis 的全部 OHOS 改动。
- **依赖**: 无
- **关键风险**: 31 项改动混有个人配置，提交前逐文件分类；cfg 修复可能暴露新的宿主机
  编译错误。
- **验收记录 (2026-12-16)**:
  - SC1 ✅ 5 个主题提交入库（fbf918a41 gitignore / a92058f57 workspace+examples /
    91a8b50cf 运行期接线 / bc62b2944 CLI+模板 / 21918d825 `.claude`+openspec），
    工作树干净；`.cargo/config.toml`、`.botbrain/` 未入库。基线 tag `ohos-baseline-p1`。
  - SC2 ✅ `dioxus/Cargo.toml` 恢复 desktop 默认特性；`desktop/Cargo.toml` 的
    `any(not(android), not(ohos))` → `all(...)`；另修 tungstenite 在 OHOS 缺失导致
    宿主检查失败（host 保留 native-tls，android/ohos 用 plain ws://）。
  - SC3 ✅ `scripts/host-check.ps1` 六项全绿（runner 默认/mobile/desktop/autotest、
    dioxus desktop facade、OHOS target）。
  - SC4 ✅ 设备 runner 回归 exit 0（见 p2 验收记录，7 条用例）。
  - SC5 ✅ `notes/ohos-example-patches.md` 就位。

### Phase 2: 测试与归档基础设施

- **目标**: 把“UT + runner 自动/手动 + 文本归档”固化成后续所有 phase 可复用的设施。
- **范围**: 差距 #29 的脚本化部分；runner harness 修复；Tauri 测试设施移植。
- **预估文件**: `examples/ohos/example-ohos-runner/src/harness/mod.rs`（+ report/timeout/
  filter 单测）、`notes/manual-tests-ohos.md`、`scripts/run-ut-ohos.ps1`、
  `scripts/ohos-autotest.ps1`（faultlog 回收）、`tests/harness_manual_reason.rs`（或
  harness 内联用例）、`dioxus-build` skill 引用更新。
- **预估代码量**: ~400–700 行 Rust（harness 修复 + 单测 + 新用例），~250–350 行
  PowerShell（UT 脚本 + faultlog 回收）。低于 §3.1③ 的 <1000 行下限参考，但它是 p3–p7
  全部复用的测试/归档设施，需独立门控（一条命令 UT + runner + 归档模板就位）后才供料，
  故单独成 phase。
- **Success Criteria**:
  1. harness Manual 用例使用自带 reason，不再被统一改写为
     `"manual test: verify by hand"`（去掉 `harness/mod.rs:219-221` 死代码）。
  2. `notes/manual-tests-ohos.md` 含 Tauri 9 列模板、T0/T1 定义、模块章节、统计表，
     并落档现有 `menu.runtime` / `tray.statusbar` 两条 manual 用例。
  3. `scripts/run-ut-ohos.ps1` 可一条命令完成：`cargo test --target
     aarch64-unknown-linux-ohos --lib --no-run` → 解析可执行文件 → `hdc file send` →
     设备执行 `--test-threads=1` → 回收退出码；支持 `-Package` / `-Filter` / `-Device`。
  4. `ohos-autotest.ps1` 失败时自动回收 faultlog（jscrash/cppcrash/appfreeze 最新文件）
     到 `-OutDir`；报告 schema 固定为 NDJSON + JSON + hilog 三通道。
  5. harness 宿主机单测覆盖 report（NDJSON 行/汇总）、timeout（futures-timer）、filter
     （前缀匹配）；新增 `harness.manual_reason` 用例断言 Manual 输出携带自定义 reason。
  6. 覆盖率可度量：`scripts/coverage-ohos.ps1` 一条命令输出 harness 范围的行覆盖
     （`summary.txt` + `lcov.info`，默认排除只能在设备上跑的 `views/`、`examples/`、
     `main.rs`）；新增 harness/纯逻辑代码行覆盖率 ≥ 90%，`-FailUnderLines 90` 可接 CI 门禁。
     设备专属 `#[cfg(target_env = "ohos")]` 分支由 runner auto/side-effect 用例覆盖，
     不计入宿主机覆盖率。
- **依赖**: p1
- **关键风险**: 设备端测试二进制依赖 OpenSSL 等动态库路径，需把缺失项随 `hdc file send`
  一并推送（Tauri 脚本未覆盖，属新增点）。
- **验收记录 (2026-12-16)**:
  - SC1–2 ✅ Manual 用例携带各自 `manual_reason`；`notes/manual-tests-ohos.md` 含 9 列模板、
    T0/T1、module 章节（menu/tray）、统计表与执行记录。
  - SC3 ✅ `scripts/run-ut-ohos.ps1` 真机实测：49 MB 测试二进制推送 `/data/local/tmp`
    执行，9/9 通过；默认 `-Features mobile`（dx 构建同款）。
  - SC4 ✅ `ohos-autotest.ps1` 第 10 步回收 faultlog；报告三通道（NDJSON/JSON/hilog）
    已在设备验证（`ohos-autotest\20261216-095854`）。
  - SC5 ✅ 宿主机 UT 12 个（harness/report/timeout/hilog），`cargo test -p
    example-ohos-runner --lib` 全绿。
  - SC6 ✅ `coverage-ohos.ps1 -FailUnderLines 90` 通过：harness 行覆盖
    **432 行 / 覆盖 96.5%**（hilog 100%、mod 96.8%、report 94.8%、timeout 97.0%）。
    注：cargo-llvm-cov 的 report 会自动忽略 `<workspace>\examples\`，脚本改用
    `--no-report` + 直接调 llvm-profdata/llvm-cov。

### Phase 3: ability 基线迁移与通知

- **目标**: 把 ability 基线从 Eulogize `ohdev-git@396896d1` 迁到上游 main，打通
  notification，并重新验证所有已注册插件（D2）。
- **范围**: 差距 #5（vendoring 同 checkout）、#23（通知）、#31 中的 ability 基线部分。
- **预估文件**: `deps-eulogize/openharmony-ability`（revision）、`packages/desktop/Cargo.toml`、
  `packages/cli/src/build/request.rs`（vendoring 模块清单与 ArkTS 模板）、
  `packages/desktop/src/lib.rs`（通知 API）、`notes/ability-baseline-migration.md`、
  runner 新增 notification 用例 2–3 个。
- **预估代码量**: ~800–1500 行 Rust（通知 API + 插件注册 + payload 校验 + 用例），
  ArkTS 模板为配置性改动。
- **Success Criteria**:
  1. 门禁：独立 checkout 编译上游 main ability + 现有 dioxus，hello-ohos 设备冒烟
     （启动 → ArkWeb 渲染 → eval → 资源）通过；插件工厂名/NAPI 版本/ArkTS 模板差异
     有对比记录；回滚 tag 已打。
  2. 迁移：`DIOXUS_OHOS_ABILITY_SRC` 指向新 revision；desktop 路径依赖、CLI vendoring
     模块清单、ArkTS 模板（`build-profile.json5` 模块声明、`module.json5`、bridgePlugins
     工厂列表）同步更新。
  3. 通知：Rust/ArkTS 两侧插件注册成对完成；`#[cfg(target_env = "ohos")]` 通知 API
     （show/close、标题/正文/图标）可用，权限按上游要求声明。
  4. UT：通知 payload 校验、插件注册清单一致性检查（Rust 注册项 vs ArkTS 工厂数组）。
  5. runner：`notification.show`（auto）、`notification.dismiss`（side-effect）；
     真机显示/点击/清除写入 manual 归档。
  6. p1/p2 的 runner 用例在新基线上全绿。
- **依赖**: p2
- **关键风险**: 上游 main 与 Eulogize 的插件协议/API 漂移；ArkTS 模板重写；
  `Api11ArkTSCheck` 跳过 lint 的临时手段可能需重做；门禁失败时须回到 D2 复核。
- **验收记录 (2026-12-16)**:
  - SC1 ⚠️ 偏差闭环：按 D2 先用上游 main ability（beta.6）独立门禁，tao/wry fork 依赖的
    62 个窗口生命周期 API 在 main 中已删除，门禁失败（证据 `notes/gate-beta6-errors.txt`）；
    复核后改用 **Tauri 3.0 栈**（tao `52d816ecb` / wry `9c3e64ce5` / ability `c89f971ba`，
    即 main beta.6 的后继）：同栈 `dx build` + runner 设备冒烟（启动 → ArkWeb 渲染 →
    eval → 资源）通过；旧基线保留为回退点。
  - SC2 ✅ `DIOXUS_OHOS_ABILITY_SRC` 指向 `deps-tauri3/openharmony-ability`；vendor 改为
    “合并已知包 + 删除清单外旧包”（保留各模块 `oh_modules/`）；`build-profile.json5`
    声明 `native_ability` + 5 个插件源模块，entry 用 `file:../vendor/...`；`bridgePlugins`
    含 `WebviewSyncPlugin`（wry 的同步 `ohos.webview-sync`）与 `NotificationPlugin({scheme:"dioxus"})`。
  - SC3 ✅ 通知桥两侧成对注册：Rust `packages/desktop/src/notification.rs`
    （`show`/`dismiss`/`dismiss_all`/`set_badge`/`parse_response`）+ ArkTS
    `@ohos-rs/ability-plugin-notification`；dismiss 按幂等语义捕获 `1600007`。
  - SC4 ✅ UT：通知 payload 校验单测；CLI 模板一致性断言
    `every_bridge_factory_is_registered`（含 WebviewSync）、
    `every_vendored_package_is_imported_by_the_entry_ability`、
    `prune_drops_stale_vendor_packages_only`；`cargo test -p dioxus-cli` 相关用例全绿。
  - SC5 ⚠️ 偏差：`notification.show` 首次展示会弹系统授权对话框，**按 Manual 归档**而非
    auto（`notes/manual-tests-ohos.md` 四）；自动化改为 `notification.parse_response`
    （auto）与 `notification.dismiss`（side-effect）。真机全量 **total=10 passed=7
    failed=0 skipped=3**，exit 0，产物 `ohos-autotest/p3-beta8-full/`。
  - SC6 ✅ p1/p2 runner 用例在新基线全绿；tag `ohos-baseline-p3`。

### Phase 4: 文件对话框、剪贴板与系统集成

- **目标**: 消除 `get_file_event*` 空实现与“剪贴板只有 WebView 内可用”，并接入
  deep-link / url / autostart / permission。
- **范围**: 差距 #21、#22、#24（深链/自启/权限/单实例的插件部分）。
- **预估文件**: `packages/desktop/src/file_upload.rs`、新增 clipboard 模块、
  `packages/desktop/src/lib.rs`（open_url/reveal/deep-link/autostart/permission API）、
  `packages/desktop/Cargo.toml`（ability 插件依赖）、CLI `module.json5` 模板、runner
  用例 4–6 个、`notes/manual-tests-ohos.md` 增补。
- **预估代码量**: ~1500–2500 行 Rust（六类能力插件接线 + 校验 + 用例，单类能力约
  200–400 行），远低于单 phase 10000 行上限，无需再切。
- **Success Criteria**:
  1. `file_upload.rs` OHOS 分支调用 `plugin-files` `show_file_dialog`（open/save/folder、
     filters、allow_many 与 folder 互斥校验），返回 URI 列表；非 OHOS 行为不变。
  2. 剪贴板读写文本/HTML/图片、clear 映射 `plugin-clipboard`；`READ_PASTEBOARD` 缺失时
     降级为空而不是报错；`module.json5` 的权限声明按配置开关写入（不硬编码影响所有应用）。
  3. `open_url`/`reveal_in_dir`（plugin-url）、深链初始/最新 URI（plugin-deep-link）、
     自启 enable/disable/is_enabled（plugin-autostart）、权限申请（plugin-permission）
     均有运行时 API。
  4. UT：`FileDialogOptions` 校验（folder 不接受 allowMany、pattern 非空）、URI→PathBuf、
     剪贴板 payload 校验、URL 必须带 scheme。
  5. runner：`files.options_validation`（auto）、`clipboard.write_read_text`（side-effect，
     权限缺失 Skip）、`url.open_url_validation`（auto）、`deep_link.initial_none`（auto）。
  6. manual：真实 open/save/folder 对话框、多选、跨应用粘贴、外部拉起深链、自启设置页
     跳转，全部落档。
- **依赖**: p3
- **关键风险**: folder 选择仅 2in1 + FolderSelection；剪贴板读权限在非 PC 设备可能不可用
  （Skip 而非 Fail）；六类插件同写 `module.json5`，权限声明与 bridgePlugins 注册可能
  互相覆盖，实现时需合并校验并在 p3 插件注册一致性检查中覆盖。
- **验收记录 (2026-12-16)**:
  - SC1 ✅ `file_dialog.rs` 公共类型 + `validate`（V1–V9，含 folder/save 与 allow_many
    互斥）+ OHOS `show` 接 `plugin-files`；`file_upload.rs` 重组 cfg 组并走 OHOS 异步选择；
    `protocol.rs` 用专用 `std::thread` + `futures::executor::block_on` 分发（绕开 tokio），
    OHOS 侧 `append_ohos_file_entries` 逐项容错。非 OHOS 分支保持原 `?` 行为与 rfd。
  - SC2 ✅ `clipboard.rs` 文本/HTML/PNG 读写 + clear 接 `plugin-clipboard`；读错误按
    `read_error_degrades` 判定 `READ_PASTEBOARD`/授权缺失降级 `Ok(None)`；权限改由
    `Dioxus.toml [ohos] permissions` 配置写入（默认仅 `INTERNET`，不再硬编码）。
  - SC3 ✅ `url.rs`（open_url/reveal_in_dir，含 URL/reveal 校验）、`deep_link.rs`
    （initial/latest URI）、`autostart.rs`（enable/disable/is_enabled）、`permission.rs`
    （validate + request_permissions）均为 `#[cfg(target_env="ohos")]` 运行时 API；
    `launch_ohos.rs` 共享 `OHOS_APP` 并幂等注册六个插件。
  - SC4 ✅ UT：desktop 新增 23 个（file_dialog 15 / url 4 / clipboard 2 / permission 1 /
    protocol 1）；CLI 新增模板/配置单测（`ohos_manifest.rs` 9、`manifest.rs` 配置解析、
    `request.rs` 扩展三注册面一致性测试与 prune 用例）。宿主机 164 测试全绿
    （CLI 125 / desktop 27 / runner 12）；`cargo check --all-targets` 与 host-check 矩阵通过。
  - SC5 ✅ runner 新增 8 条：`files.options_validation` / `url.open_url_validation` /
    `deep_link.initial_none`（auto，设备 pass）、`clipboard.write_read_text`
    （side-effect；本机豁免运行因无读权限降级 Skip 并写明原因）；4 条 Manual
    （`files.dialog_manual`、`clipboard.cross_app_paste`、`deep_link.launch_manual`、
    `system.autostart_permission_manual`）。**设备执行豁免**：最终 `Dioxus.toml` 声明
    `READ_PASTEBOARD` 后，固定调试签名 profile 的 `allowed-acls` 为空，安装报
    `9568289 grant request permissions failed`；签名材料不可改，设备验证改用临时无
    permissions 配置（保留 scheme）完成：**total=18 passed=10 failed=0 skipped=8**，
    产物 `ohos-autotest/20261216-154750/`。补签含该 ACL 的调试 profile 后再执行带权限读回。
  - SC6 ✅ `notes/manual-tests-ohos.md` 新增「五、Files / Clipboard」「六、System」章节、
    9 列模板与统计表（合计 14 条用例）+ 9.2 豁免说明；`examples/08-apis/` 无改动。
  - 覆盖率（`cargo llvm-cov`，宿主机 27+125 测试）：P4 新增/改动**生产行**中宿主机可插桩
    232 行、命中 191 行 = **82.3%**；其中新模块 203 行命中 188 行 = **92.6%**
    （file_dialog 89.4% / clipboard 95.5% / url 86.2% / permission 100% /
    ohos_manifest 100%）。`#[cfg(target_env="ohos")]` 专属代码（autostart/deep_link/
    launch_ohos 等）宿主机不编译，由设备 runner 用例覆盖。已识别未覆盖点：`protocol.rs`
    `serialized_file_entry` 重构 20 行（原逻辑即无单测）、`request.rs` 模板填充 4 行
    （仅真实 `dx build --platform ohos` 路径执行）、`file_dialog` 的 `as_str`/若干边界
    分支 10 行。
  - bot-gate：`dioxus-cli`/`dioxus-desktop` 的 clippy（`-D warnings`）与 test 步骤通过；
    metric 步骤因仓库既有债务（BM004 复杂度 / BM003 文件大小 / BM001 函数大小 /
    BM005 平均圈复杂度 / desktop BM002 unsafe）失败，记为既有债务豁免（`request.rs`
    4341 行等，p4 未重构）。

### Phase 5: 菜单、托盘、全局快捷键

- **目标**: 把 `()` 存根换成运行时 API，事件走插件真实通道（D3）。
- **范围**: 差距 #18、#19、#20。
- **预估文件**: `packages/desktop/src/accelerator.rs`、`menu_model.rs`（新增纯逻辑）、
  `menubar.rs`、`trayicon.rs`、`shortcut.rs`（删除 `mobile_shortcut.rs` 的 OHOS 空实现）、
  `app.rs`/`ipc.rs`/`hooks.rs`/`launch_ohos.rs`/`config.rs`/`webview.rs`（事件与菜单接线）、
  `lib.rs`、`packages/desktop/Cargo.toml`、`packages/cli/src/build/{request.rs,ohos_manifest.rs}`
  与 `packages/cli/assets/ohos/gen/.../EntryAbility.ets.hbs`（menu/statusbar 三注册面）、
  08-apis 三个 example 的 cfg 分支、runner 用例与 Manual 面板、
  `notes/manual-tests-ohos.md`、`notes/ohos-example-patches.md`、`notes/ohos-setup.md`。
- **预估代码量**: ~1200–2000 行 Rust（菜单/托盘/快捷键三套运行时 API + 钩子 + 用例）。
- **Success Criteria**:
  1. 菜单：OHOS 分支实现 `Menu`（构建/设置/弹窗/可见性/预定义项），映射 `plugin-menu`
     的 `MenuItemData`；`set-menubar` 在窗口已挂载 MenuBarComponent 时可用。
  2. 托盘：映射 `plugin-statusbar`（add/remove/update_menu/update_icon、icon-click/
     menu-click 事件），API 14+ 与 2in1 检查有明确错误。
  3. 快捷键：上游 #140 已移除 `plugin-global-shortcut`，改为基于
     `ohos-multi-modal-input-binding`（0.1.3，`api-14`）的 `HotkeySpec`/`HotkeyMonitor`/
     `system_hotkeys()` 实现 1–2 个修饰键、仅 Pressed 的全局快捷键；错误码 801/4200002/
     4200003/401 转译为 dioxus 稳定错误（设计 D2/D3 已裁决）。
  4. `app.rs` 不再跳过 OHOS 的 menubar/tray/hotkey 事件；`()` 存根全部移除。
  5. 测试钩子 `simulate_menu_click(item_id)` 经 `register_menu_event_sender` 同一通道注入；
     `query_menu_items()` / `query_statusbar_items()` 可查询。
  6. UT：菜单树→`MenuItemData` 转换（嵌套/勾选/加速键）、HotKey 修饰键校验、tray item
     映射。runner：`menu.simulate_click`（auto）、`menu.visible`（side-effect）、
     `shortcut.register`（auto，不支持时 Skip）、`tray.add`（side-effect）。manual：菜单栏
     显示/点击、状态栏图标/菜单、系统级快捷键触发，全部落档。
- **依赖**: p3
- **关键风险**: 菜单需 ui-context 与窗口挂载时序；快捷键 4200002/4200003 受系统与其他
  应用影响，自动用例只断言注册成功；InputKit `api-14` 为直接符号引用，低于 API 14 的设备
  可能加载失败（目标设备 API 26）。
- **验收记录 (2026-12-17)**:
  - SC1 ✅ 新增纯逻辑 `menu_model.rs`（`Menu`/`MenuItem`/`CheckMenuItem`/`Submenu`/
    `PredefinedMenuItem`/`PredefinedType`(22 值)/`AboutMetadata`/`default_menu`/
    `window_key`/`classify_menu_error`/`MenuEvent`，preorder 合成 id、`MenuItemData` 转换，
    OHOS `to_plugin_menu_item`）；`menubar.rs` OHOS 分支实现 `init`/
    `register_menu_event_sender`（click/open sender + `crossbeam_channel::select!` 线程）/
    `set_menubar`/`popup_menu`（坐标 finite 校验）/`set_menubar_visible`/`menubar_visible`/
    `execute_predefined`/`default_menu_bar`/`init_menu_bar`（std 线程 + futures executor，
    无 tokio）；`config.rs`/`webview.rs` 菜单分支纳入 OHOS 并调用 `init_menu_bar`；`lib.rs`
    OHOS `pub mod menubar` 并导出模型类型。
  - SC2 ✅ `trayicon.rs` OHOS 分支实现 `TrayIconImage`/`TrayQuickOperation`/`TrayMenuAction`/
    `TrayMenuItemOptions`/`TraySubMenuItem`/`TrayMenuItem`/`TrayItem` 校验与映射、
    `init`（`StatusBarClient::new` + `subscribe_events` 线程转发）/`add`/`remove`/
    `update_icon`/`update_menu`/`update_tips`/`execute_predefined`，`classify_statusbar_error`
    覆盖 API<14/能力不支持/ownership/session 等 ArkTS 错误，`TrayAddPayload` 映射
    `StatusBarAddRequest`（API 26 设备契约：white/black 图标必填；空 abilityName 走 legacy
    无 QuickOperation 点击路径，已写入 design D10–D12 与 notes）。
  - SC3 ✅ `accelerator.rs` 纯逻辑（`Accelerator` 解析/规范顺序/别名/固定错误文案、
    OHOS keycode 全表含 `Backspace→2055`/`Del→2071`、pre_keys 顺序、`HotkeySpecData`、
    `HotKey::id` 公式、801/4200002/4200003/401 与 `CommonError` 转译、`ShortcutFailure`）；
    `shortcut.rs` OHOS 分支基于 `ohos-multi-modal-input-binding 0.1.3`（`api-14`）实现
    `HotKey`/`HotKeyState`/`HotkeyError`/`GlobalHotKeyManager::{new,register(by value),
    unregister,unregister_all}`/`GlobalHotKeyEvent`/`set_event_handler`（仅 Pressed），
    `ShortcutRegistry::{Unsupported,Conflict}` 映射；`mobile_shortcut.rs` 仅 ios/android。
  - SC4 ✅ 删除 OHOS `()` 存根；`ipc.rs` 新增 4 个 OHOS 事件变体；`launch_ohos.rs`
    `setup_ohos_runtime` 幂等注册 `MenuBridgePlugin`→`StatusBarBridgePlugin` 并初始化
    menubar/trayicon，分发 OHOS 变体；`app.rs` 新增 `handle_ohos_menu_event`（内置
    float-top/devtools）、`handle_ohos_tray_icon_event`（左键显示/聚焦）、
    `handle_ohos_tray_menu_event`、`handle_ohos_hotkey`；`hooks.rs` OHOS 菜单/托盘 hooks
    与桌面互斥。
  - SC5 ✅ `simulate_menu_click`/`query_menu_items`/`query_statusbar_items` 仅
    `cfg(all(feature = "autotest", target_env = "ohos"))`，事件经 `MENU_CLICK_SENDER`
    同一通道注入；三注册面同步：`OHOS_ABILITY_PACKAGES`/vendor（menu/statusbar beta.10，
    workspace spec 重写含 menu），`EntryAbility.ets.hbs` 注册 `MenuPlugin`、
    `StatusbarPlugin`，`packages/desktop/Cargo.toml` 增加两插件 +
    `ohos-multi-modal-input-binding 0.1.3 (api-14)` + `crossbeam-channel`；desktop  facade
    Cargo 暴露。
  - SC6 ✅ 宿主机测试全绿：223 = CLI 125 / desktop 77 / runner 21（P6 基线 184，新增 39）；
    `cargo check --all-targets` 通过；`scripts/host-check.ps1` PASS（含 aarch64 OHOS target
    check）；bot-gate report.json passed（clippy -D warnings 通过；metric 阶段 11 条
    非阻塞既有 BM002 unsafe 警告）。增量覆盖率（host-instrumented added production
    lines）：1000 行中 834 命中 = **83.4%**；新纯逻辑 `accelerator.rs` 204/195 = 95.6%、
    `menu_model.rs` 358/346 = 96.6%、`trayicon.rs` 213/205 = 96.2%、`shortcut.rs`
    224/88 = 39.3%（其余为 OHOS-only cfg 行，宿主机不编译）；`app.rs`/`hooks.rs`/`ipc.rs`/
    `launch_ohos.rs`/`lib.rs`/`menubar.rs`/`webview.rs`/`request.rs` 新增行 0 行在宿主机
    插桩（全是 `#[cfg(target_env="ohos")]` 运行时接线，未计为宿主机覆盖）。
  - 真机 `3QC0124C11000038`（API 26，产物 `ohos-autotest\20261217-p5e\`）：runner
    `total=34 passed=19 failed=0 skipped=15` —— 新增 4 条自动/副作用用例
    `menu.simulate_click`、`menu.visible`、`shortcut.register`、`tray.add` 通过，既有 15 条
    通过；14 条 Manual（含 `menu.runtime`、`tray.statusbar`、`shortcut.manual`）预期 Skip；
    `clipboard.write_read_text` 因临时去 `READ_PASTEBOARD` 权限安装（签名 profile
    `9568289` 既有豁免，`Dioxus.toml` 已恢复）降级 Skip。
  - Manual 面板人工交互项（菜单栏显示/隐藏/弹窗、状态栏图标/菜单、系统级快捷键前台/失焦
    触发）已归档到 `notes/manual-tests-ohos.md` §七/§八，待在真机上人工逐项点击复核
    （本轮未伪造 PASS）。
  - 已知偏差：SC3 按上游 #140 重构改用 `ohos-multi-modal-input-binding`（已在设计 D2/D3
    与 roadmap 同步）；设计 D11 表有少量计划测试名与实际 UT 名未一一对应（审计 minor）。

### Phase 6: 窗口、多窗口与输入复验

- **目标**: 补齐窗口运行时操作与多窗口 API，消掉“已实现未验证”清单（输入、devtools、
  cookie、print/PDF、多窗口）。
- **范围**: 差距 #8、#9、#16、#17、#25。
- **预估文件**: `packages/desktop/src/webview.rs`（窗口操作映射）、`window.rs`/
  `config.rs`（子窗口配置）、`app.rs`（NewWindow 路径）、`lib.rs`、08-apis 多窗口 example、
  runner 用例 4–5 个、`notes/manual-tests-ohos.md` 增补。
- **预估代码量**: ~800–1500 行 Rust（窗口操作 + 多窗口 + 钩子 + 用例）。
- **Success Criteria**:
  1. minimize/maximize/restore/show/hide/close 映射 `plugin-window`；`set_visible` 与无
     装饰窗口标题行为按插件能力实现或明确返回不支持。
  2. 多窗口/子窗口：`DesktopService::new_window` 的 OHOS 路径完善，子窗口配置映射；
     “首个窗口必须 UIAbility”约束写入 API 文档。
  3. 输入复验：点击/键盘/IME/拖拽按“能 eval 就 eval、原生就钩子、其余 manual”分流并
     给出结论。
  4. devtools/cookie/print/PDF 逐项设备验证，结果入档。
  5. UT：窗口配置映射（child window、size/DPI 换算）、窗口状态枚举转换。
  6. runner：`window.minimize_restore`/`window.visible`（side-effect）、`window.title`
     回归、`eval.click_roundtrip`（auto，不依赖合成输入）。manual：中文 IME、devtools
     开关、print/PDF、外部文件拖入、多窗口视觉，全部落档。
- **依赖**: p3
- **关键风险**: tao OHOS 空实现多（always_on_bottom、set_cursor_position、状态持久化），
  只能标记不支持；子窗口 enableDrag 需 API 20+。
- **验收记录 (2026-12-16)**:
  - SC1 ✅ 新增 `packages/desktop/src/window_ops.rs`：`WindowKind`/`WindowState`/`RestoreAction`/
    `WindowOp`/`WindowOpSupport`/`WindowOpError`/`WindowFeature` 纯逻辑 + OHOS 运行时
    `kind_of`/`state_of`/`perform`/`set_title`/`to_ohos_window_kind`（`#[cfg(target_env="ohos")]`）。
    minimize/maximize/restore/show/hide/toggle/close 映射 tao `WindowExtOpenHarmony`；
    `always_on_bottom`/`set_cursor_position`/窗口状态持久化显式标记 `Unsupported` 并在 app.rs
    关闭 OHOS 持久化写入与 debug `always_on_top`；主窗 `Hide` 返回不支持并仅告警；
    无装饰窗口 `set_title` 返回 `UnsupportedTitle`；主窗关闭走应用退出、子窗走
    hide/destroy 路径。
  - SC2 ✅ `Config` 增加 OHOS 专用 `with_ohos_window_label`/`with_ohos_window_kind`
    （`#[cfg(target_env="ohos")]`）；`webview.rs` 新增可失败 `try_new(..., is_root)` +
    `normalize_ohos_child_config`（label/kind/物理尺寸与位置/可见性/装饰/透明/maximized +
    校验）与 `PendingWebview::try_create_window`，`app.rs` OHOS 路径不因建窗失败崩溃
    （log + continue）；每窗 `visibility_after_init` 保证隐藏子窗 initialize 后仍隐藏；
    `desktop_context.rs` 文档写明「首窗必须 UIAbility」、子窗默认 SubWindow、状态持久化禁用、
    主窗不可窗口级隐藏、无装饰窗无标题、cookie delete 为 no-op。
  - SC3 ✅ 输入复验分流结论：`eval.click_roundtrip`（auto，经 DOM 真实点击入口，不依赖合成
    输入）设备通过；物理键鼠输入以 `uitest uiInput inputText` 注入验证（`ab` 输入与
    `input: "a"/"ab"` 日志）；`webview.rs` 在非禁用分支为 OHOS 启用
    `with_drag_drop_overlay(true)`（源检查断言仅 enabled 分支接线）；中文 IME 组合/软键盘/
    `set_ime_position`/外部 OS 拖拽/滚轮/真物理键盘在 `manual-tests-ohos.md` §七 明确记录
    未验证或形态豁免，未伪造 PASS。未新增合成输入测试钩子。
  - SC4 ✅ devtools/cookie/print/PDF 设备验证入档：`webview.cookie_roundtrip`（Domain cookie
    写入 + `cookies_for_url` 读回）与 `webview.pdf_export`（产物 `webview-export.pdf`
    89655 字节、`%PDF-1.4`，pypdf 可打开并提取页面文本）通过；`webview.devtools_manual`
    部分 PASS/平台差异豁免（OHOS wry 映射 ArkWeb `setWebDebuggingAccess`，`is_devtools_open`
    true/false 已验证，无独立 UI，完整 CDP 为 non-goal）；`webview.print_pdf_manual`
    记为 FAIL/权限豁免：HAP 按 non-goal 未声明 `ohos.permission.PRINT`，hilog 记录
    `WebviewPrint: printPdf: PRINT permission denied`，证据 `ohos-autotest/20261216-p6e/
    print-permission.hilog.txt`，后续需声明权限并更新签名 profile 复验。
  - SC5 ✅ UT：desktop 新增 16 个 `window_ops` 测试（状态真值表、restore 动作、支持矩阵、
    标题/特性支持、背景色、错误 Display、子窗配置映射与 NaN/±∞/0/负 scale/空 name 边界），
    desktop 共 43；宿主机 184 测试全绿（CLI 125 / desktop 43 / runner 16，其中 runner 新增
    4 条源检查断言 OHOS cfg gating）；`cargo check --all-targets` 与 host-check 矩阵通过。
  - SC6 ✅ runner 新增 11 条（共 29）：auto `eval.click_roundtrip`；side-effect
    `window.minimize_restore`、`window.visible`、`webview.cookie_roundtrip`、
    `webview.pdf_export`；`window.title` 回归（超时放宽 10s，含 OHOS `set_title`）；
    manual 6 条（`window.operations_manual`、`window.multiwindow_manual`、`input.ime_manual`、
    `input.file_drop_manual`、`webview.devtools_manual`、`webview.print_pdf_manual`）。
    设备 `3QC0124C11000038`（API 26）：**total=29 passed=15 failed=0 skipped=14**，产物
    `ohos-autotest/20261216-p6e/`（13 条 Manual 预期 Skip，`clipboard.write_read_text`
    沿用 §9.2 临时无 permissions 豁免降级 Skip）；p6d/p6e 手动执行最小化/恢复/最大化/
    恢复/主窗关闭/Hide 不支持/子窗创建拖动缩放关闭/两子窗独立计数/devtools 开关/PDF
    产物校验，逐行记录于 `notes/manual-tests-ohos.md` §七（共 15 行，T0=6/T1=9，统计
    14/15/29）。
  - `examples/08-apis/multiwindow.rs` 改 `pub fn app` + OHOS cfg 分支（`mobile::window()`
    与递增 `with_ohos_window_label("multiwindow-N")` 规避 OHOS 同名子窗唯一约束），已挂入
    runner 并记录于 `notes/ohos-example-patches.md`；三注册面与 Cargo 依赖无改动。
  - 覆盖率（`cargo llvm-cov -p dioxus-desktop --lib`，43 测试）：P6 新增/改动**生产行**
    中宿主机可插桩 169 行、命中 102 行 = **60.4%**；新纯逻辑模块 `window_ops.rs`
    宿主机可插桩 102 行命中 102 行 = **100%**（其余 272 行为 `cfg(ohos)` 运行时胶水，
    宿主机不编译，由设备 runner 覆盖）；未命中的 67 行为 `app.rs` 38（事件循环/窗口生命周期）、
    `config.rs` 8（`Config::new` 默认分支）、`webview.rs` 21（建窗路径重构）——均需真实
    窗口/设备，宿主机无 UT 构造 `App`/`WebviewInstance`。`launch_ohos.rs` 在宿主机不编译。
  - bot-gate（developer 报告）：`dioxus-desktop` clippy `-D warnings` 与 test 通过；
    metric 仍报 p4 既有基线 BM002/BM004 债务（无 P6 新增），按 p4 先例豁免。

### Phase 7: dx 工具链与设备自动化

- **目标**: 补齐 CLI 缺口，设备验证 serve HMR，版本告警闭环。
- **范围**: 差距 #3（签名/版本/bundle id 收尾）、#4（run/serve/new/init/bundle）、
  #13/#14（HMR）、#29 的 CI 收尾。
- **预估文件**: `packages/cli/src/init.rs`（或 create.rs 复用 scaffold）、`serve.rs`、
  `bundle.rs`、`workspace.rs`（版本校验）、`.github/workflows/*`（host 矩阵）、
  `scripts/ohos-autotest.ps1`（多设备）、CLI 单测若干。
- **预估代码量**: ~600–1200 行 Rust（init/serve/bundle/版本校验 + 单测），CI 为 YAML。
- **Success Criteria**:
  1. `dx init` OHOS scaffold：复用 `dx new` 的 `adapt_ohos_scaffold`（`create.rs:247-252`），
     生成工程可直接 `dx build --platform ohos`。
  2. `dx serve` HMR 真机验证：WS 升级、文件监听、重建/重装/刷新全链路；`--hot-patch`
     OHOS 分支实现或明确报“不支持”。
  3. `dx bundle` OHOS 返回明确错误（HAP 由 dx build 产出）或定义 package type。
  4. dx/dioxus 版本校验对齐（0.7.10 vs 0.7.11）或降级为书面豁免。
  5. 设备自动化：`ohos-autotest.ps1 -Device` 多设备矩阵；签名复用已由
     `signing/example-ohos-runner` 完成（2026-12-15），本 phase 只补 CI 接入与文档。
  6. CI host 层（fmt/check/clippy/test 矩阵）可运行；设备层保持 Gate 2 人工脚本。
  7. UT：CLI 模板生成快照、bundle id 推导、`merge_ohos_signing_configs` 单测、版本校验
     分支；runner 部分以 HMR 手动脚本化流程与 `dx init` 冒烟归档。
- **依赖**: p2
- **关键风险**: HMR 依赖 bftp 推送与 WS 升级，可能暴露 wry/tao 层问题；CI 无设备。
- **验收记录 (2026-12-17)**:
  - SC1 ✅ `create.rs` 新增 `check_init_path`（`INIT_ALLOWED_VCS_ENTRIES`，拒绝已存在文件与
    含非 VCS 条目目录、列出排序后冲突条目、无 `--force`）、`resolve_dioxus_path`（dunce
    canonicalize + `package.name == "dioxus"` 校验）、`find_sibling_ability_crates`、
    `toml_path_string`、`rewrite_dioxus_dependency`、`adapt_ohos_scaffold_with_options`
    （`--dioxus-path` 本地 fork 依赖接线，保留 features/default-features；sibling
    `deps-tauri3/openharmony-ability/crates/{ability,derive}` 存在时用 path 否则 git 回退）；
    `Init`/`Create` 新增 `--dioxus-path`，`post_create` 传播 `adapt_ohos_scaffold` 错误；
    `scripts/ohos-init-smoke.ps1` 生成最小模板 + `dx init --yes --vcs none` + 冲突复跑拒绝
    + `dx build --platform ohos` 产物断言；真机冒烟 `result=passed`、`hapBuilt=true`
    （`ohos-autotest\20261217-init-smoke-final3\`，HAP 为 `entry-default-unsigned.hap`）。
  - SC2 ✅ `serve/runner.rs` 新增 `HOTPATCH_UNSUPPORTED_OHOS` / `validate_hotpatch_support`
    （`AppServer::new` 与 `HotpatchTip::run` 调用），`dx serve --platform ohos --hot-patch`
    与 `dx tools hotpatch` 均在构建前退出 1 并输出固定文案；`build/builder.rs` 新增
    `ohos_force_stop_args`/`ohos_launched_log`/`ohos_launch_failed_log`，`open_ohos` 安装前
    `hdc shell aa force-stop <bundle>`（容忍失败），serve 新连接日志
    `Devtools client connected`；`scripts/ohos-serve-hmr-smoke.ps1` 真机通过：
    `rsxHotReload=true`（`Hotreloading:` + `home.rs`，launch/connect 计数不增）、
    `fullRebuild=true`（`launchedCount=2`/`connectedCount=2`，各 +1），产物
    `ohos-autotest\20261217-hmr-smoke-p7b\`；`visualRsx`/`visualRebuild` 保持
    `pending-manual`（未做人工目视，未声明人工 PASS）；release 构建 HMR 限制已写入 notes。
  - SC3 ✅ `cli/bundle.rs` 新增 `BUNDLE_UNSUPPORTED_OHOS` / `ensure_bundle_supported`，
    `Bundle::bundle` 在 `into_targets` 后、`AppBuilder::started` 前拒绝 OHOS，错误含
    `dx bundle`、`does not support OpenHarmony`、`dx build --platform ohos`、
    `entry-default-signed.hap`；`--package-types` 不改变结论；真机 CLI 运行退出 1 且无
    bundle 输出目录（`ohos-autotest\20261217-cli-bundle.log`）。
  - SC4 ✅ `workspace.rs` 新增纯函数 `dioxus_version_is_compatible` /
    `dioxus_versions_are_compatible`（同 major.minor、`dioxus <= dx`、pre 一致、空列表兼容），
    `check_dioxus_version_against_cli` 改用 helper 且保留 `tracing::error!` 不静默；上游
    0.7.10/0.7.11 保持不变，策略与取舍写入 `notes/dioxus-ohos-implementation.md`；init/HMR/
    autotest 日志均无不兼容告警。
  - SC5 ✅ `scripts/ohos-autotest.ps1`：`-Device [string[]]`（多值/逗号分隔）+ `-AllDevices`，
    `Get-ConnectedDevices`/`Resolve-TargetDevices`/`Get-DeviceDirName`/`Invoke-DeviceRun`
    （显式 `hdc -t <serial>`、install 重试、`result` 分类 `passed|timeout|failed`）、单设备
    平铺布局保留、多设备 `<OutDir>\<serial>\` + 顶层 `summary.json`（`devices[]`），任一失败
    exit 1 且跑完其余设备；签名材料只读复用 `signing/example-ohos-runner` 未修改；单设备
    回归真机 `devices[0].result=passed`、`total=34/passed=19/failed=0/skipped=15`、`exitCode=0`
    （`ohos-autotest\20261217-autotest-p7d\`，运行期临时移除 `READ_PASTEBOARD` 后还原）；
    多设备矩阵因仅一台设备在线按 Gate 2 豁免记录；Gate 2 无 hosted device job 已写入 notes。
  - SC6 ✅ 新增 `.github/workflows/ohos-host.yml`（`ubuntu-latest`，`fmt|check|clippy|test`
    矩阵，`ws/dioxus` + `ws/deps-tauri3` companion 物化、缺失 `::error::` 快失败，rust 1.94.0
    与 upstream `main.yml` 一致，无 `hdc`/SDK/设备步骤）；`main.yml`/`merge.yml`/`publish.yml`
    未修改；YAML 解析通过，矩阵命令的本地等价命令通过（clippy `-D warnings`、CLI/desktop/
    runner 测试）；远程 Actions 未运行，首次运行待 maintainer push 并配置
    `OHOS_DEPS_REPO`/`OHOS_DEPS_REF` 或 `OHOS_DEPS_ARCHIVE_URL`。
  - SC7 ✅ 新增 UT：`cli::create::tests`（scaffold 快照/幂等/缺 `App` `compile_error!`/
    `check_init_path` 各分支/`--dioxus-path` 各分支/sibling ability path vs git 回退）、
    `workspace.rs` 版本兼容 8 例、`bundle.rs` 4 例、`serve/runner.rs` 4 例、
    `build/builder.rs` 2 例、`build/request.rs` `valid_bundle_identifier`/
    `resolve_bundle_identifier` 9 例 + 既有 `merge_ohos_signing_configs` 用例；manual 归档
    `notes/manual-tests-ohos.md` 新增“九、Toolchain”6 行（T0=3/T1=3），统计更新为 18/18/36，
    执行记录追加 p7 行，init 冒烟与 HMR 流程已归档。
  - 门控（PM 复核）：`scripts\host-check.ps1` PASS；host 测试 CLI 170 + desktop 77 + runner
    21 = 268 通过 / 0 失败；`openspec validate ohos-capability-completion-p7 --strict` 通过；
    tasks.md 43/43 `[x]`；增量 UT 覆盖率（CLI LCOV，新增生产行 198 行中 139 行命中）
    **70.2%**（create.rs 80.8%、workspace.rs 100%、request.rs 84.6%、bundle.rs 69.2%、
    runner.rs 60.0%；builder.rs 39.4% 的未命中为真机 hdc `open_ohos` 路径，init.rs
    `Init::init` 6 行与 hotpatch/serve 日志 2 行为网络/IO 入口行）。已知偏差：bot-gate
    metric 阶段 15 条既有基线债务（BM001/BM003/BM004/BM005，与既有 finding 集合同类，无
    p7 新增类型）按既有豁免记录；本地 rustfmt 1.95 与 pinned 1.94.0 的无关基线格式差异；
    HMR 目视与多设备矩阵待人工/硬件复验。

### Phase 8: 发布工程与上游化

- **目标**: release 体积/TLS/多架构评估落地，补丁可重放。
- **范围**: 差距 #1（dioxus 补丁栈整理为可自动重放的 patch 系列）、#15、#26、#30、
  #31、#29 的收尾。
- **预估文件**: `Cargo.toml`（release profile）、`packages/desktop/Cargo.toml`（rustls/
  TLS feature）、`scripts/`（体积/补丁校验）、`patches/` 系列、
  `notes/release-ohos.md`、`.github/workflows/*`。
- **预估代码量**: ~300–800 行 Rust（TLS feature 调整 + 校验脚本），另有大量构建配置与
  补丁文件；低于单 phase 下限参考，但因依赖全部能力与独立验收价值单独成 phase。
- **Success Criteria**:
  1. release profile：strip、LTO、`panic=abort` 组合评估，记录 HAP 体积基线（debug
     33.5 MB / cdylib 67.7 MiB）。
  2. rustls 替换 native-tls/openssl（含 hot reload 链路），去掉约 8 MB OpenSSL 与 ABI
     风险；feature 矩阵验证通过。
  3. 多架构：armv7 / x86_64 构建流水线（设备仅 arm64，其他架构做构建冒烟）。
  4. `patches/`：dioxus 自身 OHOS 补丁栈（差距 #1）整理为 `git format-patch` 可自动重放
     的系列 + 支持的上游版本矩阵；tao/wry/ability 上游化素材（cfg 用标准 target 判定）；
     rwh_04/05 明确不支持并文档化。
  5. release 钩子泄漏验证：不带 `autotest` 构建，扫描产物确保 `simulate_*`/`query_*`
     不出现。
  6. UT：rustls feature 矩阵 check、补丁清单校验脚本。runner：release HAP 安装 + T0
     冒烟（不跑钩子）、体积/启动时间对比记录。manual：release 核心功能清单（启动、
     渲染、输入、文件、剪贴板、菜单、托盘），全部落档。
  7. 轻量性能基线（可选项，不做门控）：记录首帧渲染、IPC 往返、asset 批量加载的可对比
     指标，供后续回归对比。
- **依赖**: p4, p5, p6, p7
- **关键风险**: rustls 与 wry 的 TLS 接口适配；LTO 编译时间；上游 rebase 工作量。
  - **验收记录（2026-12-19）**：
  - SC1 ✅ 根 `Cargo.toml` 新增 `[profile.ohos-release]`（`lto="thin"`、`codegen-units=1`、
    `strip="symbols"`、默认 unwind）、`ohos-release-fat`（fat LTO）、`ohos-release-abort`
    （`panic="abort"`）；`scripts/ohos/measure-size.ps1` 实测四组并落表
    （`artifacts/size/size-table.md`、`notes/release-ohos.md` §1）：debug HAP 26438769 B /
    cdylib 23660568 B / 60117 ms；release 7889649 / 6832880 / 59133；fat 7172081 / 6129224 /
    407512；abort 6722433 / 5673712 / 331645。
  - SC2 ✅ `packages/desktop/Cargo.toml` 与 `packages/devtools/Cargo.toml` 的
    `cfg(target_env = "ohos")` 块改用 `tungstenite` 的 `rustls-tls-webpki-roots` + 直接
    `rustls`（ring），host 块保留 `native-tls`，Android 保持 plain；CLI OHOS 预编译 OpenSSL
    资产与解包/注入分支移除（Android 路径保留）；`scripts/ohos/check-tls-matrix.ps1` 四 case
    （desktop-ohos/devtools-ohos/desktop-host/desktop-android）本地与 fork CI 均 PASS。
  - SC3 ✅ `scripts/ohos/build-multiarch.ps1` build-only 冒烟：armv7 `armeabi-v7a`
    （`e_machine=40`，HAP 21547282 B，37589 ms）与 x86_64（`e_machine=62`，HAP 27428280 B，
    30765 ms），unsigned 且每 HAP 仅含目标 ABI `.so`（`artifacts/multiarch/summary.{json,md}`）；
    `ohos-release.yml` 的 `release-sdk` job 由 `vars.OHOS_SELF_HOSTED == 'true'` 守卫（未配置
    时 skipped）。
  - SC4 ✅ `patches/v0.7.11/` 23 个 `git format-patch --no-signature --full-index` 补丁 +
    `manifest.json`（schemaVersion 1、upstream v0.7.11 `0527dab1...`、sourceCommit
    `96e98ccad...`、includedPaths `Cargo.toml`/`Cargo.lock`/`.gitignore`/`packages`/
    `examples`、unsupportedFeatures `rwh_04`/`rwh_05`）+ `README.md`/`UPSTREAM_MATRIX.md`/
    `upstream/{tao-wry-ability,rwh-04-05}.md`；`generate-patches.ps1` 对 dirty includedPaths
    报错；`validate-patches.ps1`（manifest + freshness + worktree `git am --3way --empty=drop`
    replay）本地与 CI `patch-validation` 均 PASS。
  - SC5 ✅ `simulate_click_error` 收敛到 autotest+OHOS/test 门控；
    `scripts/ohos/scan-release-hooks.ps1` 静态（`-StaticOnly`，CI）与 release HAP 产物扫描
    （tokens 含 `simulate_*`/`query_*`/`DIOXUS_AUTOTEST`/`libssl.so`/`libcrypto.so`）均
    `hits=[]`、`ok=true`（`artifacts/hook-scan/`、`artifacts/hook-scan-release/`）。
  - SC6 ✅ UT：`ohos_patch_manifest_contract`（manifest 契约）+
    `resolve_ohos_native_root_with`/`ohos_harness_skip_reason_with` 等；runner
    `release-smoke.ps1`（无 autotest）：install/launch/pidAlive/首帧 `firstFrameMs=501`/`534`
    ms、无 `TEST SUMMARY:`/崩溃标记、hook 扫描通过；`notes/manual-tests-ohos.md` 新增
    “十、Release”7 条 T0/T1 手工用例（保持 `pending-manual`，未声明人工 PASS）；fork CI
    复跑：`ohos-host.yml` run 50433565102 四 job 全绿（fmt/check/clippy/test；CLI 181、
    desktop 77，无 SDK runner 打印 `SKIP harness-*`），`ohos-release.yml` run 50433565242
    `patch-validation` + `static-release-checks` 全绿（`release-sdk` skipped）。
  - SC7 ✅ 轻量性能基线 `scripts/ohos/perf-baseline.ps1`：`firstFrameMs=501` ms；IPC 往返与
    asset 批量加载记为 skipped（原因随 `artifacts/perf/perf-summary.json` 落盘），不作门控。
  - 门控（PM 复核）：`scripts\host-check.ps1` PASS；host 测试 CLI 180 + desktop 77 + runner
    22 = 279 通过 / 0 失败；`cargo clippy -p dioxus-cli --all-targets -- -D warnings` 无告警；
    增量 UT 覆盖率（CLI + desktop LCOV，新增生产行 44 行中 34 行命中）**77.3%**（ohos.rs
    100%、notification.rs 100%、test_harnesses.rs 69.2%；request.rs 6 行未命中为 Android-only
    OpenSSL 分支/资源写入行；menu_model.rs 1 行受 cfg 门控在 host 未插桩）；
    `openspec validate ohos-capability-completion-p8 --strict` 通过；tasks.md 43/43 `[x]`；
    `patches/manifest.json` 提交后 `-CheckOnly` 通过。已知偏差：Release 7 条手工目视用例保持
    `pending-manual`；`release-sdk` 自建 runner job 未运行（`OHOS_SELF_HOSTED` 未配置，多架构
    /产物 hook 扫描以本地证据留档）。

## 跨 phase 架构约束

1. **能力接线一律走 `#[cfg(target_env = "ohos")]` 分支调用 ability 插件**，不恢复
   muda/rfd/global-hotkey 的 OHOS 分支；非 OHOS 桌面与移动端行为不得变化。
2. **测试钩子**只在 `autotest` feature + ohos 下编译；`simulate_*` 必须注入真实事件
   同一入口；未实现/平台不适用必须 `TestOutcome::Skip`，禁止假 Pass；release 不含钩子
   （p8 验证）。
3. **每个功能实现的验收 = 宿主机 UT + runner auto/side-effect 用例 + manual 用例文本
   归档**（Tauri 9 列模板、T0/T1、模块统计）。只写代码不归档视为未完成。
4. **无 tokio**：OHOS 启动路径与异步测试用 `futures-timer`。
5. **三仓库同组**：tao/wry/ability revision 同步移动；ability 迁移保留回滚 tag；
   `DIOXUS_OHOS_ABILITY_SRC` 必须指向同 checkout。
6. **08-apis 只允许两类改动**（`pub fn app`、`#[cfg(target_env="ohos")]` 分支），逐条
   记录 `notes/ohos-example-patches.md`。
7. **报告 schema 稳定**：`test-report.ndjson`（增量）+ `test-report.json`（汇总）+ hilog
   `DioxusRunner` 三通道，字段不破坏；失败自动回收 faultlog。
8. **每个 phase merge 前门控**：宿主机 check 矩阵 + aarch64 `cargo check` + 设备 runner
   （有设备时）；无设备时记录豁免。
9. **版本告警不许静默**：dx/dioxus 版本不一致要么对齐、要么书面豁免并写明原因。
10. **范围外**：Fullstack 服务端（#27）、原生渲染路线（§4.4）不进入本 roadmap。
11. **Wave 纪律**：Wave 间串行，merge + 门控通过才进下一 Wave；同一 Wave 内并行
    subagent 上限 4；`packages/desktop/src/lib.rs`、`Cargo.toml`、`app.rs` 为共享冲突面，
    由 PM 统一合并。

## 完成定义（整体）

- 差距分析 31 项中除 #27 与渲染路线外全部关闭或标注“明确不支持 + 文档化”。
- 每个能力都有：UT、runner 覆盖（auto/side-effect 或 Skip 理由）、manual 归档。
- 新机器按 `dioxus-ohos-init` 技能可在一小时内从仓库走到真机自动测试通过。
- 跨平台（win/mac/Linux）check 矩阵无回归；release 体积与 TLS 有数据结论。
