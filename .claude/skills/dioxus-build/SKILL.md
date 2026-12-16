---
name: dioxus-build
description: 为 Dioxus OHOS 分支构建、部署与自动测试 OpenHarmony HAP。使用场景：(1) `dx build --platform ohos` 构建 example/runner 的 HAP，(2) 安装到设备并在真机跑 example-ohos-runner 测试套件，(3) 回收测试报告与 hilog 分析，(4) 构建失败排查（ohpm 404、签名 bundleName 不匹配、openssl、dx/dioxus 版本告警）。
---

# dioxus-build

本 skill 位于 `D:\xuqiu\dioxus-ohos\dioxus\.claude\skills\dioxus-build`。
以下 `$REPO` 指 `D:\xuqiu\dioxus-ohos`（dioxus 与依赖 fork 的共同父目录），`$DIOXUS` 指
`$REPO\dioxus`。

关键依赖（同 checkout 使用，不要混用注册表版本）：

| 目录 | 内容 |
|---|---|
| `$DIOXUS` | dioxus workspace（含 `packages/cli`、`examples/ohos/hello-ohos`、`examples/ohos/example-ohos-runner`） |
| `$REPO\deps-eulogize\tao`、`wry` | OHOS 适配的窗口/WebView |
| `$REPO\deps-eulogize\openharmony-ability` | ArkTS 运行时 + Rust 插件 + `#[ability]` 宏 |
| `$REPO\signing\example-ohos-runner` | runner 的 DevEco 调试签名材料（仓库副本）+ `signing-config.json5` |
| `$REPO\scripts` | `env.ps1`、`host-check.ps1`、`ohos-autotest.ps1`、`run-ut-ohos.ps1`、`coverage-ohos.ps1`、`save-ohos-signing.ps1`、`ohos-signing.ps1` |
| `$REPO\notes\manual-tests-ohos.md` | 手动用例归档（runner `Category::Manual` 用例的人工步骤与执行记录） |
| `$REPO\notes\ohos-native-build-guide.md` | 鸿蒙原生编译指导（编译链路、应用结构、dx/cargo 两种构建方式、签名与排错） |

## 一键自动测试（example-ohos-runner）

```powershell
# 全量
D:\xuqiu\dioxus-ohos\scripts\ohos-autotest.ps1

# 只跑 id 前缀为 window. 的用例
D:\xuqiu\dioxus-ohos\scripts\ohos-autotest.ps1 -Filter window.

# 复用已构建 HAP、保留应用
D:\xuqiu\dioxus-ohos\scripts\ohos-autotest.ps1 -NoBuild -KeepApp
```

脚本流程（对应 `notes/example-ohos-runner-design.md` §9）：

1. dot-source `scripts\env.ps1`，设置 `DIOXUS_OHOS_ABILITY_SRC=$REPO\deps-eulogize\openharmony-ability`
2. 构建前把 `$REPO\signing\example-ohos-runner\signing-config.json5` 写入生成工程的
   `build-profile.json5`（`scripts\ohos-signing.ps1`），随后
   `DIOXUS_AUTOTEST=1`（有 `-Filter` 时另设 `DIOXUS_AUTOTEST_FILTER=<前缀>`）后
   `dx build --platform ohos --package example-ohos-runner --features autotest`
3. 若 `target\dx` 是全新工程（首轮只有 unsigned HAP），自动补签并重跑一次构建
3. `hdc install -r <signed HAP>`（失败时自动 `bm uninstall` 后重试一次）
4. `hilog -r` 清日志 → `aa force-stop` → `aa start -a EntryAbility -b com.example.example_ohos_runner`
5. 轮询 `hdc shell "hilog -x | grep DioxusRunner"`，逐条打印 `TEST pass|fail|skip`，直到 `TEST SUMMARY`
6. 从 `OHOS_AUTOTEST report_dir=` 行发现报告目录，`hdc file recv` 拉 `test-report.json` /
   `test-report.ndjson`（沙箱路径不可达时降级为仅 hilog，不失败）
7. 失败或超时时自动回收最新 `jscrash` / `cppcrash` / `appfreeze` dump 到
   `<OutDir>\faultlog\`（附 `listing.txt`；优先取文件名含 bundle 的 dump）
8. 打印汇总；**failed>0 或超时 → exit 1**，可直接接 CI

参数：

| 参数 | 默认 | 说明 |
|---|---|---|
| `-Device` | `hdc list targets` 第一台 | 多设备时指定序列号 |
| `-Filter` | 空（全部） | 测试 id 前缀；编译期烧进 HAP |
| `-NoBuild` | 关 | 跳过 dx build，复用现有 HAP |
| `-NoInstall` | 关 | 跳过构建与安装，只启动+收集 |
| `-KeepApp` | 关 | 结束后不卸载 |
| `-TimeoutSec` | 180 | 等待 `TEST SUMMARY` 的总时长 |
| `-OutDir` | `$REPO\ohos-autotest\<时间戳>` | 报告与 `hilog.txt` 落盘目录 |
| `-BundleName` | `com.example.example_ohos_runner` | bundle id |
| `-AbilityName` | `EntryAbility` | 入口 ability |
| `-SigningDir` | `$REPO\signing\example-ohos-runner` | 仓库内签名材料目录（含 `signing-config.json5`） |
| `-Dx` | `$DIOXUS\target\debug\dx.exe`，否则 PATH | dx 可执行文件 |

## 宿主机检查与设备 UT

```powershell
# 宿主机 5 组检查（默认 / mobile / desktop / autotest / aarch64+OHOS 目标）
D:\xuqiu\dioxus-ohos\scripts\host-check.ps1
D:\xuqiu\dioxus-ohos\scripts\host-check.ps1 -SkipTarget   # 无 OHOS 目标时

# 宿主机跑 runner 单测
Set-Location D:\xuqiu\dioxus-ohos\dioxus
cargo test -p example-ohos-runner --lib

# 覆盖率（harness 范围；views/examples/tests/main.rs 默认排除，-AllFiles 看全量）
D:\xuqiu\dioxus-ohos\scripts\coverage-ohos.ps1
D:\xuqiu\dioxus-ohos\scripts\coverage-ohos.ps1 -FailUnderLines 90

# 交叉编译单测并推到设备执行（--test-threads=1，默认 --features mobile）
D:\xuqiu\dioxus-ohos\scripts\run-ut-ohos.ps1 -Filter harness::tests
D:\xuqiu\dioxus-ohos\scripts\run-ut-ohos.ps1 -Package example-ohos-runner -Device <序列号>
```

`run-ut-ohos.ps1` 用 `--message-format=json` 解析 `profile.test` 的 artifact 得到测试
可执行文件，`hdc file send` 到 `/data/local/tmp` 后执行；动态库缺失时需随二进制一并推送
（脚本暂未自动处理，见 roadmap p2 风险项）。

手动用例（runner 中 `Category::Manual`，输出 Skip + `manual_reason`）的步骤与执行记录归档在
`$REPO\notes\manual-tests-ohos.md`，新增 Manual 用例必须同步更新该文件。

## 手动构建

```powershell
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-eulogize\openharmony-ability"
Set-Location D:\xuqiu\dioxus-ohos\dioxus
.\target\debug\dx.exe build --platform ohos --package example-ohos-runner
.\target\debug\dx.exe build --platform ohos --package hello-ohos
```

产物（每次 dx build 重新生成 `target\dx\<pkg_name>\debug\ohos\`）：

```
target\dx\<app>\debug\ohos\entry\build\default\outputs\default\
├── entry-default-signed.hap     # 已配置签名时才有
├── entry-default-unsigned.hap
└── app\entry-default.hap
```

bundle id 默认 `com.example.<crate 名>`（`request.rs::bundle_identifier`），可在
`Dioxus.toml` 的 `[application].identifier` 覆盖。

## 签名（已固化到仓库，直接复用）

runner 的 DevEco 调试签名材料已导出到 `$REPO\signing\example-ohos-runner\`
（`.cer` / `.p7b` / `.p12` + `material\` + `signing-config.json5`，含 DevEco 加密后的密码）。
日常构建**不需要**开 DevEco：

- `material\`（`fd/ac/ce`）是 DevEco 的密码解密密钥，hvigor 在 `<storeFile 目录>\material`
  找它解密 `signingConfig.json5` 里的密码，**必须与 `.p12` 同目录**；缺了会报
  `SignHap ENOENT ... stat '<签名目录>\material'`（00308018）。

- `scripts\ohos-autotest.ps1` 在构建前把 `signing-config.json5` 写入
  `$DIOXUS\target\dx\example_ohos_runner\debug\ohos\build-profile.json5`；
  `target\dx` 被删掉后的首轮构建只出 unsigned HAP 时，脚本会自动补签并重跑一次。
- dx 每次重渲染 `build-profile.json5` 时通过 `merge_ohos_signing_configs`
  （`packages/cli/src/build/request.rs:3087`）继承上一次的 `signingConfigs`，
  配置跨构建保留，因此正常 `dx build` 也能直出 signed HAP。
- 签名材料**按 bundleName 绑定**（`~\.ohos\config\*.p7b` 各含一个 bundleName），
  换 bundle id 必须重新生成，否则 SignHap 报
  `00303074 bundleName ... does not match`。
- 只有需要**新建或续期**签名时才用 DevEco：打开 `$DIOXUS\target\dx\<app>\debug\ohos`
  → File → Project Structure → Signing Configs → 自动生成签名，然后执行
  `scripts\save-ohos-signing.ps1` 把新材料重新导出到仓库（会同时回写生成工程）。
- 不想开 DevEco 也不能复用别的 bundle 的 profile；替代做法是把
  `[application].identifier` 临时改成已有 profile 的 bundle id（与那个 app 设备上互斥）。
- `signing\` 下是私钥与加密密码，仅限本机调试使用，不要提交或外发。

## 构建前置条件与环境

首次搭建新机器或构建失败需要体检环境时，先用同目录的 `dioxus-ohos-init` 技能
（检查 Rust target、SDK/DevEco、deps-eulogize revision、dx、签名材料、设备与全链路）。

`scripts\env.ps1` 设置 `OHOS_SDK_NATIVE` / `DEVECO_SDK_HOME` / clang 交叉工具链 /
PATH（hvigor、ohpm、hdc）；非默认安装路径可复制 `scripts\env.local.ps1.example`
为 `scripts\env.local.ps1` 覆盖。两个额外要求：

1. `DIOXUS_OHOS_ABILITY_SRC` 必须指向本地 `deps-eulogize\openharmony-ability`。
   否则 dx 在生成的 `entry/oh-package.json5` 写注册表版本，ohpm 拉
   `@ohos-rs/ability-plugin-webview-cookie@1.0.0-beta.5` 404（该版本未发布）。
   设置后 dx 把 `native_ability/` 与各 `plugins/` vendor 进生成工程，改用 `file:` 依赖。
2. `aarch64-unknown-linux-ohos` target 已安装；直接 `cargo check --target ...` 时若
   openssl-sys 报 pkg-config 失败，使用 dx 预编译产物：

```powershell
$pre = "$env:USERPROFILE\.dx\prebuilt\openssl-3.4.0-dev-ohos-1\ssl"
$env:OPENSSL_LIB_DIR     = "$pre\libs\ohos.arm64-v8a"
$env:OPENSSL_INCLUDE_DIR = "$pre\include"
$env:OPENSSL_LIBS        = "ssl:crypto"
```

## 常见错误速查

| 现象 | 原因 / 处理 |
|---|---|
| `ohpm ERROR 00617101 ... @ohos-rs/ability-plugin-webview-cookie@1.0.0-beta.5 NOTFOUND` | 未设 `DIOXUS_OHOS_ABILITY_SRC`，见上 |
| `hvigor ERROR 00303074 The bundleName ... does not match ... SigningConfigs` | `signingConfigs` 属于别的 bundle id；DevEco 为当前 bundle 重新生成 |
| `ERROR 🚫dx and dioxus versions are incompatible!` | dx 0.7.11 / dioxus 0.7.10；仅 `tracing::error` 日志，不阻断构建，可忽略或对齐版本 |
| `error: main function not found` / `cannot find views in crate` | `src/main.rs` 被 Cargo 当 bin target；确认 Cargo.toml `autobins = false` |
| hvigor 报 `targetSdkVersion` / SemVer / local module info 警告 | 本地 vendor 依赖的正常告警，不影响产物 |
| `openssl-sys` / `pkg-config` 失败 | 设置上面三个 `OPENSSL_*` 变量 |

## 设备日志与报告

- runner 日志：hilog **tag `DioxusRunner`**（domain 0x0000）。

```powershell
hdc shell "hilog -x | grep DioxusRunner"          # 缓冲区导出
hdc shell "hilog | grep -i DioxusRunner"          # 实时（Ctrl+C 退出）
```

格式：

```
TEST pass: core.eval_roundtrip (35ms)
TEST skip: menu.runtime (0ms) manual test: verify by hand
TEST fail: window.title (12ms) title read-back mismatch: ...
TEST SUMMARY: total=6 passed=4 failed=0 skipped=2 duration=812ms
OHOS_AUTOTEST report_dir=/data/storage/el2/base/files/ohos-autotest
```

- 报告目录：`{filesDir}/ohos-autotest/`，应用内路径形如
  `/data/storage/el2/base/files/ohos-autotest`；
  外部 hdc 访问通常是 `/data/app/el2/100/base/<bundle>/files/ohos-autotest`
  （`ohos-autotest.ps1` 已做映射，拉取失败不视为失败）。
- 崩溃 / 卡死排查：

```powershell
hdc shell "ls -lt /data/log/faultlog/faultlogger/ | head -5"
hdc shell "cat /data/log/faultlog/faultlogger/jscrash-...-最新文件"
```

## example-ohos-runner 内部结构与加测试

```
examples/ohos/example-ohos-runner/src/
├── lib.rs        # #[ability] 入口；harness::init_ability_context(&app)
├── main.rs       # App 根组件：Home / Example(id) / Tests 三页切换
├── catalog.rs    # 首页 example 注册表
├── examples/     # 对 examples/08-apis/*.rs 的 #[path] 挂载 + wrapper 组件
├── views/        # home / example / tests + RunnerState（context）
├── harness/      # TestCase / Category / run / report / timeout(futures-timer) / hilog
└── tests/        # all() 返回用例清单
```

新增自动用例：

1. 在 `src/tests/<area>.rs` 写 `pub fn name() -> TestFuture`（`Box::pin(async { ... })`），
   返回 `TestOutcome::{Pass,Skip(reason),Fail(msg)}`。
2. 在 `src/tests/mod.rs::all()` 注册：`id`（稳定、带区域前缀，如 `window.zoom`）、
   `Category::{Auto,SideEffect,Manual}`、`timeout`、`run`。
3. 未实现/平台不适用必须 `Skip`，禁止吞异常返回 Pass；Manual 由 harness 自动记 Skip。
4. 超时与异步等待只能用 `futures-timer` —— **OHOS 启动路径没有 tokio runtime**
   （`tokio::time/spawn` 会 panic）。
5. `-Filter` 走 `DIOXUS_AUTOTEST_FILTER` 编译期注入（`views::autostart`），
   与 `DIOXUS_AUTOTEST` 同理，改动后必须重新 `dx build`。

改完先做宿主机校验：

```powershell
cargo check -p example-ohos-runner                 # 默认（无渲染器 feature）
cargo check -p example-ohos-runner --features mobile
cargo check -p example-ohos-runner --features desktop
cargo check -p example-ohos-runner --features autotest
# OHOS 目标（需 OPENSSL_* 变量，见上）
cargo check -p example-ohos-runner --target aarch64-unknown-linux-ohos --features "mobile autotest"
```

## 注意事项

1. **自动测试开关全部是编译期**：`--features autotest` + `DIOXUS_AUTOTEST` /
   `DIOXUS_AUTOTEST_FILTER`。release 构建不带 `autotest` 时钩子不进入产物。
2. **example 挂载规则**：08-apis 的 example 只允许改 `fn app` → `pub fn app`
   和加 `#[cfg(target_env = "ohos")]` 分支，改动记录在 `notes/ohos-example-patches.md`；
   使用 `dioxus::desktop` 专属 API 或 `asset!` 绝对路径的 example 暂不挂载。
3. **不要依赖合成输入事件**：DOM 交互一律用 `document::eval`，原生能力走 P1 的
   `simulate_*` / `query_*` 钩子（与真实事件同一通道）。
4. **报告双通道**：NDJSON/JSON 文件 + hilog；文件拉取失败时以 hilog 为准，不丢可观测性。
5. **dx build 幂等**：`target\dx\...` 中的 vendor 依赖与 `signingConfigs` 会被
   下次构建合并保留；`target\dx` 整个删掉后无需重开 DevEco——`ohos-autotest.ps1`
   会从 `$REPO\signing\example-ohos-runner` 重新注入签名配置（首轮 unsigned 后自动重跑构建）。
   手动构建流程：先 `dx build` 生成工程 → 运行 `scripts\save-ohos-signing.ps1`
   （把仓库签名写回生成工程）→ 再 `dx build` 出 signed HAP，之后一直保留。
   `save-ohos-signing.ps1` 可重复执行：工程已指向仓库副本时不会自我复制。
