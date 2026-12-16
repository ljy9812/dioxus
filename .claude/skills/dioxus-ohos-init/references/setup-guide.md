# Dioxus OHOS 环境安装详细指南

> 配套 `SKILL.md` 的诊断步骤使用。路径约定：`$REPO` = `D:\xuqiu\dioxus-ohos`，
> `$DIOXUS` = `$REPO\dioxus`。安装类操作先征得用户同意。

## 1. Rust 工具链

### Windows 前置

- **Git for Windows**：仓库脚本、`hdc` 路径处理与本会话 Bash 工具都依赖它。
- **MSVC 构建工具**：Visual Studio 2022 Build Tools（“使用 C++ 的桌面开发”）。
- **PowerShell 5.1+**（系统自带即可）。

### 安装 Rust

1. 安装 rustup（https://rustup.rs，Windows 选 `x86_64-pc-windows-msvc`）。
2. 安装 OHOS 目标（`aarch64` 必需，其余可选）：

```powershell
rustup target add aarch64-unknown-linux-ohos
rustup target add armv7-unknown-linux-ohos
rustup target add x86_64-unknown-linux-ohos
```

3. 验证：

```powershell
rustc --version
cargo --version
rustup target list --installed
```

参考版本：Rust 1.95 / cargo 1.95。低于 1.89 时 Dioxus 0.7 workspace 可能无法编译。

## 2. OpenHarmony SDK、DevEco Studio 与交叉链接

### 两套 SDK，用途不同

| 套装 | 默认位置 | 用途 |
|---|---|---|
| OpenHarmony SDK（独立） | `%LOCALAPPDATA%\OpenHarmony\Sdk\26.0.0` | Rust 交叉编译：`native\`（clang、sysroot）、`toolchains\hdc.exe` |
| DevEco Studio 内置 SDK | `%LOCALAPPDATA%\Programs\DevEco Studio\sdk` | hvigor 打包、签名、ohpm |

- `DEVECO_SDK_HOME` 必须指向 **DevEco 内置 SDK**，指向独立 SDK 会报
  `00303312 Cannot find the corresponding SDK version under the specified SDK path`。
- `scripts\env.ps1` 已按上表导出变量与 PATH（hvigor、ohpm、node、hdc）。
- 安装位置不同 → 不改脚本，复制 `scripts\env.local.ps1.example` 为
  `scripts\env.local.ps1`，设置 `$OhosSdkVersion` / `$OhosSdkRoot` / `$DevEcoHome`。

### 安装步骤

1. 从 developer.huawei.com 下载并安装 DevEco Studio（默认路径即可）。
2. 首次启动时按提示安装 **HarmonyOS SDK（API 26）** 与 OpenHarmony SDK 组件，
   保持默认目录；SDK 许可协议需接受。
3. 确认下列文件存在：

```powershell
$sdkNative = "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\native"
$deveco    = "$env:LOCALAPPDATA\Programs\DevEco Studio"
@(
  "$sdkNative\llvm\bin\clang.exe",
  "$sdkNative\sysroot",
  "$deveco\sdk",
  "$deveco\tools\hvigor\bin\hvigorw.bat",
  "$deveco\tools\ohpm\bin\ohpm.bat",
  "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\toolchains\hdc.exe"
) | ForEach-Object { "{0}  {1}" -f (Test-Path $_), $_ }
```

### Rust 交叉链接配置（`.cargo\config.toml`）

`$DIOXUS\.cargo\config.toml` 是**本机个人配置**（未提交），给直接
`cargo check/build --target aarch64-unknown-linux-ohos` 提供 linker 与 sysroot。
`dx build` 自己会传这些参数，不依赖该文件；只做宿主/目标 `cargo check` 时需要。

换机器或换 SDK 路径后按此模板重建（把 `<SDK>` 替换为
`C:/Users/<name>/AppData/Local/OpenHarmony/Sdk/26.0.0/native`）：

```toml
[target.aarch64-unknown-linux-ohos]
linker = "<SDK>/llvm/bin/clang.exe"
rustflags = [
  "-C", "link-arg=--target=aarch64-linux-ohos",
  "-C", "link-arg=--sysroot=<SDK>/sysroot",
  "-L", "native=<SDK>/sysroot/usr/lib/aarch64-linux-ohos",
]
```

（`armv7-...`、`x86_64-...` 同理，见 `$REPO\notes\ohos-setup.md`。）

## 3. deps-tauri3 关联仓库

三个仓库通过 path 依赖成组引用（tao/wry 内部也引用 ability），**revision 必须匹配**。
当前基线取自开发机上的 Tauri 3.0 工作树 `D:\xuqiu\tauri-3.0`（分支均为 `ohdev`），
复制到仓库 `deps-tauri3/` 后作为 path 依赖使用：

| 仓库 | 远端 | 分支 | 钉住 HEAD | crate 版本 |
|---|---|---|---|---|
| tao | https://github.com/ljy9812/tao.git | `ohdev` | `52d816ecb` | 0.35.0 |
| wry | https://github.com/ljy9812/wry.git | `ohdev` | `9c3e64ce5` | 0.55.0 |
| openharmony-ability | harmony-contrib 镜像（开发机为本地镜像） | `ohdev` | `c89f971ba` | Rust crates 1.0.0-beta.6 / ArkTS 包 1.0.0-beta.8 |

> 版本错位是预期：Rust crate 标 beta.6、ArkTS 包标 beta.8。关键是两侧都来自
> **同一个 checkout**（`DIOXUS_OHOS_ABILITY_SRC`），不要混注册表版本。
>
> 该栈是 P3 门禁后的结论：上游 main beta.6 删除了 tao/wry fork 依赖的窗口生命周期
> API（62 个编译错误，见 `notes/gate-beta6-errors.txt`），而 Tauri 3.0 的 tao/wry
> 正是该 fork 跟到上游 main/beta.8 的适配结果。旧 Eulogizethesun 栈仍在
> `deps-eulogize/` 作为回退点。

取法（已复制到仓库时跳过）：

```powershell
Set-Location D:\xuqiu\dioxus-ohos
# 开发机：D:\xuqiu\tauri-3.0 已按上表 checkout；新机器从团队共享位置取同样 revision
# 复制时排除 .git / target* / demo/ 等大目录，只保留三棵源码树
New-Item -ItemType Directory -Force deps-tauri3 | Out-Null
robocopy D:\xuqiu\tauri-3.0\tao               deps-tauri3\tao               /E /XD .git target target-* demo
robocopy D:\xuqiu\tauri-3.0\wry               deps-tauri3\wry               /E /XD .git target target-*
robocopy D:\xuqiu\tauri-3.0\openharmony-ability deps-tauri3\openharmony-ability /E /XD .git target target-* demo
```

说明：

- 本地副本已包含 dioxus 需要的唯一改动：`deps-tauri3/tao/src/platform/ohos.rs`
  给 `EventLoopExtOpenHarmony` 补了 `openharmony_app()` 访问器（重新复制后要补回）。
- `openharmony-ability` 在开发机的 `origin` 是本地镜像，新机器需从团队确认远端；
  tao/wry 用 `ljy9812` 的 GitHub 远端。
- dioxus 仓库本身（`$DIOXUS`）的 origin 是 `DioxusLabs/dioxus`，OHOS 适配提交是
  本地提交（当前分支 `spike/eulogize-stack`，与本地 `ours/ohos/v0.7.11` 同指向）。
  **没有可直接克隆的公开远端**，新机器需从团队共享位置获取整个 checkout。
- 更新三者中的任何一个都属于整体升级：先三方对照 upstream，再同时切换 revision，
  切换前记录旧值以便回滚。

## 4. 设备与签名

### 设备

1. 设置 → 关于本机 → 连点版本号进入开发者模式。
2. 开发者选项 → 打开 USB 调试，USB 连接后授权调试。
3. 验证：

```powershell
& "$env:LOCALAPPDATA\OpenHarmony\Sdk\26.0.0\toolchains\hdc.exe" list targets
```

无设备时检查：USB 线/口、HiSuite 驱动、`hdc kill` 后重试、设备端授权弹窗。

### 签名（每个 bundle 一次性）

HarmonyOS 设备只接受华为签发的调试证书，且证书按 **bundleName + UDID** 绑定。

1. 先用 dx 生成一次工程（否则没有可打开的项目目录）：

```powershell
. D:\xuqiu\dioxus-ohos\scripts\env.ps1
$env:DIOXUS_OHOS_ABILITY_SRC = "D:\xuqiu\dioxus-ohos\deps-tauri3\openharmony-ability"
Set-Location D:\xuqiu\dioxus-ohos\dioxus
.\target\debug\dx.exe build --platform ohos --package example-ohos-runner
```

2. DevEco 打开 `$DIOXUS\target\dx\example_ohos_runner\debug\ohos` →
   File → Project Structure → Signing Configs → 勾选 *Automatically generate signature*
   （需登录华为账号；设备 UDID 需已连接或手动添加）。
3. 导出到仓库（**含 `material` 密钥目录**）：

```powershell
D:\xuqiu\dioxus-ohos\scripts\save-ohos-signing.ps1
```

4. 之后日常构建全部复用仓库副本：`ohos-autotest.ps1` 自动注入；
   `dx` 的 `merge_ohos_signing_configs` 跨构建保留 `signingConfigs`。

注意事项：

- `material\`（fd/ac/ce）是 hvigor 解密 `signing-config.json5` 密码的密钥，必须与
  `.p12` 同目录；只拷三件套会报 `SignHap ENOENT ...\material`（00308018）。
- 别的 bundle 的证书拷过来会报 `00303074 bundleName ... does not match`。
- `signing\` 是私钥与加密密码，仅限本机调试，不要提交或外发。
- hello-ohos 若需真机安装，也要为 `com.example.hello_ohos` 单独走一次上面的流程。

## 5. 常见错误速查

| 现象 | 原因 / 处理 |
|---|---|
| `ohpm ERROR 00617101 ... @ohos-rs/ability-plugin-… NOTFOUND` | 依赖未安装：确认 `DIOXUS_OHOS_ABILITY_SRC` 指向 `deps-tauri3\openharmony-ability`；dx 在 entry 清单变化时会自动重装，仍失败则删生成工程的 `oh_modules` 重建 |
| hvigor `00303312 Cannot find the corresponding SDK version` | `DEVECO_SDK_HOME` 指错；应指向 `DevEco Studio\sdk` |
| hvigor `00303074 bundleName ... does not match` | `signingConfigs` 属于别的 bundle；为目标 bundle 重新生成 |
| `SignHap ENOENT stat ...\material`（00308018） | 签名目录缺 `material\`，或它不在 `.p12` 同目录 |
| `openssl-sys` / `pkg-config` 失败 | 设 `OPENSSL_LIB_DIR` / `OPENSSL_INCLUDE_DIR` / `OPENSSL_LIBS`，指向 `%USERPROFILE%\.dx\prebuilt\openssl-3.4.0-dev-ohos-1\ssl`（见设置命令于 `dioxus-build` 技能） |
| `ERROR dx and dioxus versions are incompatible` | dx 0.7.11 / dioxus 0.7.10，仅日志，不阻断；需要时对齐版本 |
| `error: main function not found` / `cannot find views in crate` | `src/main.rs` 被当 bin；Cargo.toml 设 `autobins = false` |
| `hdc list targets` 为空 | 开发者模式/USB 调试/授权/驱动问题，见 §4 |
| 改了 vendor 的 ArkTS 依赖但构建仍用旧包 | dx 按 entry `oh-package.json5` 的变化自动重装（清 `oh_modules` + lockfile）；仍有问题则手动删除生成工程的 `oh_modules` 与 `oh-package-lock.json5` 后重建 |
| 窗口空白 / `SetUIContent timeout` | 先看 hilog 是否有 `no matching ArkTS factory`：beta.8 版 wry 还注册 `ohos.webview-sync`，模板须包含 `new LazyPlugin(() => new WebviewSyncPlugin())`。其余历史问题（`defaultPage`、`bridgeSessionId`）已在模板修复；若复现对照 `$REPO\notes\ohos-setup.md` “Local changes” |

## 6. arkts-helper MCP（可选）

用于 ArkTS/ArkUI 文档检索与华为官方 AI 问答，做 ability 插件层适配时很有用。

1. 获取并构建（仓库地址可按团队约定替换）：

```powershell
git clone https://github.com/LongLiveY96/arkts-helper-mcp.git D:\xuqiu\dioxus-ohos\arkts-helper-mcp
Set-Location D:\xuqiu\dioxus-ohos\arkts-helper-mcp
npm install
npm run build
```

2. 在项目根目录 `.mcp.json` 添加（绝对路径，勿提交）：

```json
{
  "mcpServers": {
    "arkts-helper": {
      "command": "node",
      "args": ["D:/xuqiu/dioxus-ohos/arkts-helper-mcp/dist/index.js"]
    }
  }
}
```

3. 匿名模式有次数限制；需要时登录 developer.huawei.com 复制 Cookie，用
   `set_ai_auth` 设置，过期用 `refresh_ai_auth` 续期。

## 7. OpenSpec（可选）

```powershell
npm install -g @fission-ai/openspec@latest
openspec --version
```

本仓库已在 `$DIOXUS` 初始化 `openspec/` 与 `.openspec.yaml`；验证：

```powershell
Set-Location D:\xuqiu\dioxus-ohos\dioxus
openspec list --json
```
