---
name: dioxus-ohos-init
description: Dioxus OHOS 首次环境初始化与体检。使用场景：(1) 新机器/新成员首次搭建 dx build --platform ohos 与真机测试环境，(2) 构建/安装失败时逐项排查环境，(3) 检查 deps-eulogize 三个仓库 revision 是否与 dioxus 分支匹配，(4) 本机重装 SDK/DevEco 后恢复构建能力。
---

# dioxus-ohos-init

目标：把一台新机器从"只有仓库"带到"能 `dx build --platform ohos` 出 HAP，并能跑
`ohos-autotest.ps1` 全链路"。

幂等：已满足的项跳过；本技能默认只检查与报告，任何安装/克隆/改动系统或仓库的操作
先征得用户同意。

路径约定（与 `dioxus-build` 技能一致）：

- `$REPO` = `D:\xuqiu\dioxus-ohos`（所有仓库的共同父目录）
- `$DIOXUS` = `$REPO\dioxus`

PowerShell 每次调用不保留变量，下面的命令直接写绝对路径，可逐条执行。

## 状态追踪

使用 Claude TaskList 追踪每个 Step：

- TaskList 非空 → 找到 `in_progress` 的 step 继续；从该 step 重跑检查（幂等），不重复已完成安装
- TaskList 为空 → 创建以下任务后开始：

```
Step 1: 工具链与 Rust target
Step 2: SDK / DevEco 路径
Step 3: env.ps1 与 env.local.ps1
Step 4: deps-eulogize 仓库与 revision
Step 5: dx 可执行文件
Step 6: 签名材料
Step 7: hello-ohos 构建冒烟
Step 8: 设备与全链路自动测试
Step 9: 可选协作设施
Step 10: 环境状态汇总
```

## Step 1 工具链与 Rust target

检查：

```powershell
git --version
rustc --version
cargo --version
rustup --version
rustup target list --installed
```

判定：

- `aarch64-unknown-linux-ohos` 必须在列（真机 arm64 唯一必需；其余两个目标可选）。
- 参考版本：Rust 1.95（cargo 1.95）。低于 1.89 时 Dioxus 0.7 workspace 可能编译失败。

缺失处理（征得用户同意后）：

```powershell
rustup target add aarch64-unknown-linux-ohos
```

- 无 rustup / 无 MSVC 构建工具 → 见 `references/setup-guide.md` §1。
- 无 git → 安装 Git for Windows（仓库脚本与本会话 Bash 工具都依赖）。

## Step 2 SDK / DevEco 路径

检查：

```powershell
$sdkNative = "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\native"
$deveco    = "$env:LOCALAPPDATA\Programs\DevEco Studio"
@(
  $sdkNative,
  "$sdkNative\sysroot",
  "$sdkNative\llvm\bin\clang.exe",
  "$deveco\sdk",
  "$deveco\tools\hvigor\bin\hvigorw.bat",
  "$deveco\tools\ohpm\bin\ohpm.bat",
  "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\toolchains\hdc.exe"
) | ForEach-Object { "{0}  {1}" -f (Test-Path $_), $_ }
```

关键点：

- `DEVECO_SDK_HOME` 必须指向 `...\DevEco Studio\sdk`，**不能**指向独立的
  `OpenHarmony\Sdk`，否则 hvigor 报 `00303312 Cannot find the corresponding SDK version`。
- Rust 交叉编译用独立 SDK 的 `native`（clang/sysroot），hvigor 打包用 DevEco 内置
  SDK，两套并存、各管一段。
- 自定义安装位置 → 走 Step 3 的 `env.local.ps1`，不要改 `env.ps1` 本体。

缺失 → `references/setup-guide.md` §2。

## Step 3 env.ps1 与 env.local.ps1

检查是否需要覆盖：

```powershell
Test-Path D:\xuqiu\dioxus-ohos\scripts\env.local.ps1
```

- SDK/DevEco 在非默认路径 → 复制 `scripts\env.local.ps1.example` 为
  `scripts\env.local.ps1`，设置 `$OhosSdkVersion` / `$OhosSdkRoot` / `$DevEcoHome`
  （ASCII，勿提交）。

自检：

```powershell
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
$env:DEVECO_SDK_HOME
$env:OHOS_SDK_NATIVE
Get-Command hvigorw, ohpm, hdc -ErrorAction SilentlyContinue | Select-Object Name, Source
```

判定：`DEVECO_SDK_HOME` 指向 DevEco `sdk`；三个命令都能解析到 DevEco/SDK 下的可执行
文件。`env.ps1` 在路径缺失时会 `Write-Error` 并给出缺失目录。

## Step 4 deps-eulogize 仓库与 revision

检查：

```powershell
foreach ($r in "tao","wry","openharmony-ability") {
  $p = "D:\xuqiu\dioxus-ohos\deps-eulogize\$r"
  if (Test-Path $p) { "{0} {1}" -f $r, (git -C $p rev-parse --short=9 HEAD) }
  else { "{0} MISSING" -f $r }
}
```

期望 revision（与当前 dioxus 分支成组，**不可单独更换**）：

| 仓库 | 期望 HEAD | crate 版本 |
|---|---|---|
| tao | `df31c27d8` | 0.35.0 |
| wry | `a05828a46` | 0.55.0 |
| openharmony-ability | `396896d1` | Rust 1.0.0-beta.0 / ArkTS beta.3 |

判定与处理：

- 三个都必须存在且 revision 匹配；ability 为 detached HEAD 属正常。
- 缺失 → `references/setup-guide.md` §3 的克隆命令（Eulogizethesun 远端，`ohdev-git`
  分支，再 checkout 钉住的 revision）。
- revision 不匹配 → 不要只动一个：tao/wry 通过 path 引用 ability，三者必须同步升级；
  切换前记录当前 revision 以便回滚。
- dioxus 侧 path 依赖：`$DIOXUS\Cargo.toml` 应指向 `../deps-eulogize/{wry,tao}`，
  `packages\desktop\Cargo.toml` 应指向 `../deps-eulogize/openharmony-ability/crates/*`。

## Step 5 dx 可执行文件

检查：

```powershell
Test-Path D:\xuqiu\dioxus-ohos\dioxus\target\debug\dx.exe
& D:\xuqiu\dioxus-ohos\dioxus\target\debug\dx.exe --version
```

缺失，或 `packages/cli` 有改动后未重建时：

```powershell
Set-Location D:\xuqiu\dioxus-ohos\dioxus
cargo build -p dioxus-cli
```

- 产物：`target\debug\dx.exe`（`dioxus-cli` 包，bin 名为 `dx`）。首次编译较慢。
- `dx --version` 与 build 时出现 `dx and dioxus versions are incompatible` 属预期
  告警（dx 0.7.11 / dioxus 0.7.10），只打日志，不阻断构建。
- 需要发布版 dx：`cargo build -p dioxus-cli --release`。

## Step 6 签名材料

检查：

```powershell
$sign = "D:\xuqiu\dioxus-ohos\signing\example-ohos-runner"
Get-ChildItem $sign -Recurse -File | Select-Object -ExpandProperty FullName
```

必须包含：`signing-config.json5`、`.cer`、`.p7b`、`.p12`，以及
`material\fd`、`material\ac`、`material\ce`。

- `material\` 是 hvigor 解密签名密码的密钥目录，**必须与 `.p12` 同目录**；缺了会报
  `SignHap ENOENT ...\material`（00308018），只拷三件套最容易踩。
- 材料按 bundleName 绑定（00303074），只对 `com.example.example_ohos_runner` 有效。

缺失或过期 → 在 DevEco 为 runner 的 bundle 重新生成签名，然后导出：

```powershell
D:\xuqiu\dioxus-ohos\scripts\save-ohos-signing.ps1
```

（默认从 `$DIOXUS\target\dx\example_ohos_runner\debug\ohos` 读取，需先用 dx
生成一次该工程。）日常构建不需要开 DevEco：`ohos-autotest.ps1` 会自动注入仓库副本；
手工构建流程见 `dioxus-build` 技能。

## Step 7 hello-ohos 构建冒烟

```powershell
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-eulogize\openharmony-ability"
Set-Location D:\xuqiu\dioxus-ohos\dioxus
.\target\debug\dx.exe build --platform ohos --package hello-ohos
```

判定：产物存在。

```powershell
Test-Path D:\xuqiu\dioxus-ohos\dioxus\target\dx\hello_ohos\debug\ohos\entry\build\default\outputs\default\entry-default-unsigned.hap
```

- 本仓库只固化了 runner 的签名材料，hello-ohos 冒烟以 **unsigned HAP** 为准；
  signed 需为 `com.example.hello_ohos` 单独生成过签名。
- `DIOXUS_OHOS_ABILITY_SRC` 必须设置，否则 ohpm 拉
  `@ohos-rs/ability-plugin-webview-cookie@1.0.0-beta.5` 404。
- 常见失败对照 `dioxus-build` 技能的"常见错误速查"（ohpm 404、00303312、
  openssl/pkg-config）。

## Step 8 设备与全链路自动测试

检查设备：

```powershell
$hdc = "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\toolchains\hdc.exe"
& $hdc list targets
```

- 设备需开启开发者模式 + USB 调试；多台设备时后续脚本用 `-Device <serial>`。

全链路（构建 → 签名 → 安装 → 自动测试 → 拉报告）：

```powershell
D:\xuqiu\dioxus-ohos\scripts\ohos-autotest.ps1
```

判定：exit 0，输出 `TEST SUMMARY`，报告落到
`D:\xuqiu\dioxus-ohos\ohos-autotest\<时间戳>\`。

- 失败先看脚本打印的 `TEST fail/skip` hilog 行，再看同目录 `hilog.txt`；
  崩溃/卡死查 faultlog（`dioxus-build` 技能"设备日志与报告"）。

## Step 9 可选协作设施

- OpenSpec（本仓库已初始化 `openspec/`）：

```powershell
openspec --version
Set-Location D:\xuqiu\dioxus-ohos\dioxus
openspec list --json
```

- arkts-helper MCP（ArkTS 插件文档检索 / 华为官方 AI 问答）：确认本会话
  `arkts-helper` 工具可用（`/mcp` 查看）；未配置见 `references/setup-guide.md` §6。
- RustBot 工作流（若团队使用）：`/rb-status` 能运行即可；依赖 openspec + bot-brain。

## Step 10 环境状态汇总

输出汇总表：

| 项 | 状态 | 详情 |
|------|------|------|
| Rust + OHOS target | ✅/❌ | rustc 版本；aarch64 target 是否安装 |
| OpenHarmony SDK / DevEco | ✅/❌ | `$env:DEVECO_SDK_HOME`、native 路径 |
| env.ps1 / env.local.ps1 | ✅/⚠️ | 是否使用覆盖配置 |
| deps-eulogize 三仓库 | ✅/❌ | 各自 revision，是否与钉住值一致 |
| dx | ✅/❌ | 路径与 `dx --version` |
| 签名材料 | ✅/⚠️ | 文件是否齐全（含 `material\`） |
| 构建冒烟 | ✅/❌ | hello-ohos HAP 是否存在 |
| 设备 | ✅/⚠️ | `hdc list targets` 结果 |
| 全链路自动测试 | ✅/⚠️ | `ohos-autotest.ps1` 退出码 |
| OpenSpec / MCP | ✅/➖ | 版本或未配置 |

全部就绪 → 开始使用 `dioxus-build` 技能里的构建/自动测试流程。
有 ❌/⚠️ → 按对应 Step 的指引处理，处理完重跑本技能（幂等）。

## 参考

- `references/setup-guide.md` — 安装细节与故障排查（本技能目录）
- `$REPO\notes\ohos-setup.md` — 仓库布局、revision、本地改动与验证记录
- `dioxus-build` 技能 — 构建、签名、自动测试、日志与常见错误速查
