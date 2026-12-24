# ohos-cli-build-config Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-p2. Update Purpose after archive.

## Requirements

### Requirement: OHOS SDK 环境变量逐项解析与回退
OHOS native 工具链根目录解析 SHALL 按 `OHOS_SDK_NATIVE`、`OHOS_NDK_HOME`、`OHOS_SDK_HOME`、`DEVECO_SDK_HOME` 的顺序逐项校验：每个变量指向的路径 SHALL 能解析为包含 `llvm/bin` 的 native 目录（直接是 native 目录、`<root>/native` 或 `<root>/default/openharmony/native`），无效或缺失时 SHALL 继续尝试下一个变量，全部失败后再回退自动探测。`OHOS_SDK_NATIVE` 指向无效路径时 SHALL NOT 原样采用。

#### Scenario: 有效 OHOS_SDK_NATIVE 优先采用
- **WHEN** `OHOS_SDK_NATIVE` 指向含 `llvm/bin` 的目录且 `OHOS_NDK_HOME` 指向另一有效目录
- **THEN** 解析结果使用 `OHOS_SDK_NATIVE` 对应目录

#### Scenario: 无效环境变量继续回退后续变量
- **WHEN** `OHOS_SDK_NATIVE` 指向无效路径，`OHOS_NDK_HOME` 指向无效路径，`OHOS_SDK_HOME` 指向含 `llvm/bin` 的目录
- **THEN** 解析结果使用 `OHOS_SDK_HOME` 归一化后的 native 目录

#### Scenario: 环境变量全部无效时回退 autodetect
- **WHEN** 四个环境变量全部无效或缺省，且 autodetect 返回有效 native 目录
- **THEN** 解析结果使用 autodetect 返回的目录

### Requirement: OHOS autodetect Linux 候选
自动探测 SHALL 在 macOS DevEco 与 Windows `%LOCALAPPDATA%\OpenHarmony\Sdk\<version>\native` 候选之外，包含：`<DEVECO_HOME>/sdk/default/openharmony/native`（DevEco Studio 内置 SDK，优先）、Linux 候选 `$HOME/OpenHarmony/Sdk/<version>/native`、`/opt/OpenHarmony/Sdk/<version>/native`、`/opt/Huawei/Sdk/<version>/native`，以及仅当设置环境变量 `DIOXUS_OHOS_MEAT_SDK_DIR`（指向 `.meat/sdk` 目录）时的 `<dir>/<entry>/default/openharmony/native`。`$HOME` SHALL 取 `HOME`，缺失或为空时回退 `USERPROFILE`。仅返回首个 `llvm/bin` 存在的候选；未设置 `DIOXUS_OHOS_MEAT_SDK_DIR` 时 MUST NOT 探测 `~/.meat`。

#### Scenario: DevEco 内置 SDK 被优先探测
- **WHEN** `DEVECO_HOME` 指向的目录下存在 `sdk/default/openharmony/native/llvm/bin`，且无其它候选存在
- **THEN** 自动探测返回 `<DEVECO_HOME>/sdk/default/openharmony/native`

#### Scenario: Windows USERPROFILE 回退与版本枚举
- **WHEN** `HOME` 未设置或为空、`USERPROFILE` 已设置，或 `LOCALAPPDATA` 下存在 `OpenHarmony/Sdk/<version>/native/llvm/bin`
- **THEN** `$HOME` 取 `USERPROFILE`；`LOCALAPPDATA` 版本候选被枚举并返回首个存在 `llvm/bin` 的 native 目录

#### Scenario: .meat 仅显式 opt-in
- **WHEN** 未设置 `DIOXUS_OHOS_MEAT_SDK_DIR`，或设置了指向 `.meat/sdk` 的目录
- **THEN** 未设置时候选列表不含 `.meat` 路径；设置时枚举 `<dir>/<entry>/default/openharmony/native`

#### Scenario: Linux 标准安装目录被探测
- **WHEN** 自动探测在 Linux 布局下发现 `/opt/OpenHarmony/Sdk/12/native/llvm/bin` 存在且其它候选不存在
- **THEN** 返回该 native 目录

### Requirement: 未知架构不静默降级
`sysroot_target` 与 `ohos_lib_dir` SHALL 仅接受 `Architecture::Arm(_)`、`Architecture::Aarch64(_)`、`Architecture::X86_64`、`Architecture::X86_32(_)`；未知架构 SHALL 返回带目标三元组与架构信息的错误，SHALL NOT 静默回退到 `aarch64-linux-ohos`/`arm64-v8a`，也 SHALL NOT panic。已知架构映射保持不变：`Arm`→`arm-linux-ohos`/`armeabi-v7a`，`Aarch64`→`aarch64-linux-ohos`/`arm64-v8a`，`X86_64`→`x86_64-linux-ohos`/`x86_64`，`X86_32`→`i686-linux-ohos`/`x86`。

#### Scenario: 已知架构映射保持不变
- **WHEN** 对 `aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、`x86_64-unknown-linux-ohos`、`i686-unknown-linux-ohos` 调用架构映射
- **THEN** 分别得到 `aarch64-linux-ohos`/`arm64-v8a`、`arm-linux-ohos`/`armeabi-v7a`、`x86_64-linux-ohos`/`x86_64`、`i686-linux-ohos`/`x86`

#### Scenario: 未知架构返回错误
- **WHEN** 对 `riscv64-unknown-linux-ohos` 调用 `sysroot_target` 或 `ohos_lib_dir`
- **THEN** 返回 `Err`，错误信息包含目标三元组或架构

### Requirement: `--device` 参与 OHOS triple 推导与 hdc 目标选择
OHOS 构建 SHALL 在显式 `--device <serial>` 时用 `hdc -t <serial> shell param get const.product.cpu.abilist` 推导 triple（`--device` 为 `hdc list targets` 的精确序列号）；未指定时沿用探测首个设备，再回退 host 架构映射。`hdc` 调用（安装、启动、force-stop、调试器、文件推送）在指定设备时 SHALL 统一带 `-t <serial>`，未指定时不带 `-t`。abilist 映射：`arm64-v8a`→`aarch64-unknown-linux-ohos`，`armeabi-v7a`→`armv7-unknown-linux-ohos`，`x86_64`→`x86_64-unknown-linux-ohos`，`x86`→`i686-unknown-linux-ohos`（取首个可识别项）。

#### Scenario: 指定设备使用该设备 ABI 推导 triple
- **WHEN** 构建参数含 `--device SERIAL` 且该设备 abilist 返回 `armeabi-v7a`（或 `arm64-v8a`/`x86_64`/`x86`）
- **THEN** triple 分别为 `armv7-unknown-linux-ohos`（`aarch64-unknown-linux-ohos`/`x86_64-unknown-linux-ohos`/`i686-unknown-linux-ohos`），后续 hdc 命令参数以 `-t SERIAL` 开头

#### Scenario: 未指定设备时 hdc 参数不含 -t
- **WHEN** 未指定 `--device`
- **THEN** hdc 目标参数为空列表

### Requirement: 工具链校验完整
`verify_tooling_ohos` SHALL 校验 linker、`hdc`、`hvigorw`、`ohpm` 均存在（Unix 上还须可执行位）；缺失或不可执行时 SHALL 返回错误，错误信息包含缺失工具路径与全部环境变量名 `OHOS_SDK_NATIVE`、`OHOS_NDK_HOME`、`OHOS_SDK_HOME`、`DEVECO_SDK_HOME`。`Workspace::ohos_tools` 的缺失报错 SHALL 同样包含上述四个变量名。build 阶段状态文案 SHALL 使用 `ohpm`/OpenHarmony 表述而非 `Gradle`（`dx-wire-format` 的 `BuildStage` 新增 `RunningOhpm`，CLI 与 serve 输出展示 `Running ohpm install`）。

#### Scenario: 缺少 hvigorw 时报错包含环境变量指引
- **WHEN** linker 与 hdc 存在但 hvigorw 不存在
- **THEN** 返回错误，错误包含 hvigorw 路径与 `OHOS_SDK_HOME`

#### Scenario: ohpm 不可执行时报错
- **WHEN** ohpm 文件存在但 Unix 执行位缺失
- **THEN** 返回错误并指明 ohpm 不可执行

### Requirement: CFLAGS/CXXFLAGS 与默认目标 flags 合并
OHOS 构建环境变量 SHALL 将默认目标 flags（Windows 下 `--target=<sysroot_target> --sysroot="<sysroot>"`，其它平台为空）与用户 `CFLAGS`/`CXXFLAGS`（或其 triple 特化键）合并：默认非空且用户值非空时为 `"<默认> <用户值>"`；默认非空且用户值缺失/空白时仅默认；默认为空且用户值非空时仅用户值；两者皆空时不设置该变量。用户 `CC`/`CXX`/`AR`/`RANLIB` 仍由 SDK 工具覆盖，`cc_env` 不再读取后丢弃其值。

#### Scenario: Windows 默认 flags 与用户 CFLAGS 合并
- **WHEN** 默认目标 flags 为 `--target=aarch64-linux-ohos --sysroot="S"` 且用户 `CFLAGS=-O2 -DFOO=1`
- **THEN** 生成的 CFLAGS 同时包含默认 flags 与 `-O2 -DFOO=1`，默认 flags 在前

#### Scenario: 用户 flags 缺失时保留默认 flags
- **WHEN** 用户未设置 CFLAGS 且默认目标 flags 非空
- **THEN** 生成的 CFLAGS 等于默认目标 flags

### Requirement: OHOS 不注入 Linux rpath
`cargo_build_arguments` 中 Linux 分支的 `-Clink-arg=-Wl,-rpath,$ORIGIN/../lib` 与 `$ORIGIN` 注入 SHALL 仅用于 Linux 桌面目标；OHOS 目标（`BundleFormat::Ohos` 或 triple 以 `-ohos` 结尾）SHALL NOT 注入上述 rpath 参数。空 match 分支 SHALL 合并清理为显式无操作，不改变其它平台行为。

#### Scenario: OHOS 链接参数无 rpath
- **WHEN** 为 OHOS 目标生成 cargo 链接参数
- **THEN** 参数中不含 `rpath` 与 `$ORIGIN`

#### Scenario: Linux 桌面仍保留 rpath
- **WHEN** 为 Linux 桌面目标生成 cargo 链接参数
- **THEN** 参数包含 `-Clink-arg=-Wl,-rpath,$ORIGIN/../lib` 与 `-Clink-arg=-Wl,-rpath,$ORIGIN`

### Requirement: ohpm install 判定与旧产物清理
`assemble` OHOS 分支 SHALL 以 root/entry/`vendor/**` `oh-package.json5` 的有序路径+内容指纹判定 `ohpm install`：`oh_modules` 存在且指纹一致则跳过；否则删除 `oh_modules`、`entry/oh_modules` 与两份 lockfile，执行 `ohpm install` 后写入 `oh_modules/.dioxus-deps-fingerprint`。`prepare_build_dir` 首次初始化 SHALL 删除 `entry/libs` 与 `entry/build/default/outputs` 并重建当前 ABI；每次 `assemble` 前 SHALL 保留 `entry/libs/<current_abi>`、删除其它 ABI 目录/文件与 `entry/build/default/outputs`。读取或写入失败 SHALL 传播错误。

#### Scenario: 指纹一致跳过 ohpm install
- **WHEN** `oh_modules` 存在且依赖清单指纹与保存值一致
- **THEN** 不执行 `ohpm install` 且不删除 `oh_modules`

#### Scenario: 指纹变化清理旧产物并重装
- **WHEN** 清单指纹与保存值不一致（含 `vendor` 下新增或修改的模块清单）
- **THEN** 删除 `oh_modules`、`entry/oh_modules`、两份 lockfile 后执行 `ohpm install`，成功后保存新指纹

#### Scenario: 初始化清理多 ABI 残留与旧 HAP
- **WHEN** 生成的 OHOS 项目 `entry/libs` 下同时存在 `arm64-v8a`、`armeabi-v7a` 与其他文件，`entry/build/default/outputs/default` 存在旧 HAP
- **THEN** `prepare_build_dir` 首次初始化后 `entry/libs` 整体不存在并重建当前 ABI 目录，旧 HAP 输出目录被清理；`assemble` 每次组装前保留 `entry/libs/<current_abi>` 内容并删除其它 ABI 目录、非目录项与 `entry/build/default/outputs`

### Requirement: Handlebars OHOS 模板关闭 HTML 转义
`build_ohos_app_dir` 渲染 OHOS JSON5/C++ 模板 SHALL 注册 `handlebars::no_escape`，模板变量中的 `<`、`>`、`&`、`"`、`'` SHALL 按原字符输出，不产生 `&lt;`、`&gt;`、`&amp;`、`&quot;`、`&#x27;` 等 HTML 实体。

#### Scenario: 特殊字符原样渲染
- **WHEN** 模板数据中 `app_name`/`description` 含 `A&B<C>"'`
- **THEN** 渲染结果包含原始 `A&B<C>"'` 且不含任何 HTML 实体

### Requirement: `skip_arkts_api11_check` 结构化 JSON5 写入
`skip_arkts_api11_check` SHALL 使用 JSON5 解析 `module.json5`，在 `module.metadata` 数组中确保存在 `{ "name": "Api11ArkTSCheck", "value": "SkipArkTSCheckInApi11" }`：已有同名项时不重复添加且保留其它 metadata 项；`metadata` 已存在则追加到数组；`module.json5` 读取失败、JSON5 解析失败、缺少 `module` 对象或 `metadata` 不是数组时 SHALL 返回错误，SHALL NOT 静默忽略或产生重复键。写回结果必须是合法 JSON5（使用 JSON 输出亦可）且不含重复 `metadata` 键。

#### Scenario: 无 metadata 时新增
- **WHEN** `module.json5` 的 `module` 对象无 `metadata` 字段
- **THEN** 写回后 `module.metadata` 恰有一项名称 `Api11ArkTSCheck`、值 `SkipArkTSCheckInApi11`

#### Scenario: 已有 metadata 时不产生重复键
- **WHEN** `module.json5` 的 `module.metadata` 已含 `{"name":"other","value":"1"}` 且无 `Api11ArkTSCheck`
- **THEN** 写回后 `module.metadata` 有 2 项且仅有一个 `metadata` 键

#### Scenario: 已有 Api11ArkTSCheck 幂等
- **WHEN** `module.metadata` 已含 `Api11ArkTSCheck`
- **THEN** 不修改文件内容且返回成功

#### Scenario: 解析失败返回错误
- **WHEN** `module.json5` 内容不是合法 JSON5 或缺少 `module` 对象
- **THEN** 返回 `Err`，错误包含模块路径

### Requirement: DeepLink hosts/paths 透传进 OHOS manifest
`[deep_links] hosts` 与 `paths` SHALL 与 `schemes` 一同渲染进生成的 `module.json5` `abilities[].skills`：每个 scheme 生成沿用既有 `{ "scheme": "<scheme>" }` 的可浏览 skill；每个 host 生成 `scheme` 固定为 `"https"`、`host` 为配置值的 URI，`paths` 为空时仅 `host`，路径以 `*` 结尾时映射为 `pathStartWith`（去掉结尾 `*`），否则映射为 `path`。条目按配置顺序去重。host 校验：非空、仅含 ASCII 字母数字、`.`、`-`，可选 `*.` 前缀，不得含空白或 `/`；path 校验：以 `/` 开头且不含空白/引号/控制字符；非法值 SHALL 使构建失败并指出字段。生成的 `skills` 在无 DeepLink 配置时仍须为合法 JSON5（无尾逗号）。

#### Scenario: hosts 与 paths 生成 skills uris
- **WHEN** 配置 `[deep_links] hosts = ["example.com"]`、`paths = ["/app/*", "/share"]`
- **THEN** 生成的 `module.json5` 对应 skill 的 `uris` 含 `{"scheme":"https","host":"example.com","pathStartWith":"/app/"}` 与 `{"scheme":"https","host":"example.com","path":"/share"}`

#### Scenario: 仅 host 无 paths
- **WHEN** 配置 `[deep_links] hosts = ["example.com"]` 且 `paths` 为空
- **THEN** 生成的 uri 含 `"scheme":"https"` 与 `"host":"example.com"` 且不含 `path`/`pathStartWith`

#### Scenario: 非法 host 或 path 构建失败
- **WHEN** `hosts` 含 `"bad host/"` 或 `paths` 含 `"no-slash"`
- **THEN** 构建返回错误，错误信息包含对应 host/path 值与字段名

### Requirement: OHOS bundle identifier 解析
`[ohos] identifier` SHALL 作为 OHOS bundle identifier 的平台覆盖值，优先于 `[bundle] identifier`；两者皆缺省时使用 `com.example.<executable_name 小写并把 '-' 换成 '_'>`。覆盖值 SHALL 满足 OHOS bundleName 规则：以 `.` 分隔的至少 2 段，每段以 ASCII 字母开头、后续仅 ASCII 字母/数字/下划线；不满足时记录 error 并回退默认值。非 OHOS 平台行为不变。

#### Scenario: ohos.identifier 覆盖生效
- **WHEN** 配置 `[ohos] identifier = "com.example.demo"` 且 `[bundle] identifier = "com.other.app"`
- **THEN** OHOS `bundle_identifier()` 返回 `com.example.demo`

#### Scenario: 无配置时使用默认小写下划线名
- **WHEN** 未配置任何 identifier 且 executable 名为 `MyApp-v2`
- **THEN** OHOS bundle identifier 为 `com.example.MyApp_v2` 的小写形式 `com.example.myapp_v2`

#### Scenario: 非法覆盖值回退默认
- **WHEN** `[ohos] identifier = "com.bad-name.app"`
- **THEN** 回退默认值且记录 error 日志

### Requirement: OHOS 模板版本与签名配置一致
`build-profile.json5.hbs` 的 `compatibleSdkVersion`/`runtimeOS` SHALL 取 `[ohos] compatible_sdk_version`（默认 `5.0.0(12)`）/`runtime_os`（默认 `HarmonyOS`），空白或含引号/控制字符时报错。上次 `build-profile.json5` 含非空 `signingConfigs` 时 SHALL 合并该数组并让首个配置 `name` 作为 product `signingConfig`；否则空数组且不输出 `signingConfig`。文件解析失败、数组非数组或首项缺非空 `name` 时 SHALL 报错并使构建失败。

#### Scenario: 默认版本渲染
- **WHEN** `[ohos]` 未配置 SDK/runtime
- **THEN** 生成的 `build-profile.json5` 含 `"compatibleSdkVersion": "5.0.0(12)"`、`"runtimeOS": "HarmonyOS"`、`"signingConfigs": []` 且 product 无 `signingConfig` 键

#### Scenario: 版本配置覆盖
- **WHEN** 配置 `[ohos] compatible_sdk_version = "5.1.0(13)"`、`runtime_os = "OpenHarmony"`
- **THEN** 渲染结果使用该两个值

#### Scenario: 已有签名配置时引用一致
- **WHEN** 上次 `build-profile.json5` 的 `signingConfigs` 含 `{"name":"myDebug", ...}`
- **THEN** 新渲染结果保留该数组且 product 的 `signingConfig` 为 `myDebug`；若首项缺少非空 `name` 或文件非法则构建失败并给出路径

### Requirement: 模板清理与占位图标策略
生成 OHOS 工程 SHALL NOT 写入无消费方模板：删除 `entry/src/main/cpp/**`（含 types）、`float.json`、`ohosTest` target、cpp/types 依赖与 `hypium`/`hamock`；不生成 `entry/src/test` 或 `entry/src/ohosTest`；保留 `pages/Index.ets`。无配置图标时，占位图标 SHALL 仅在 `background.png`/`foreground.png`/`startIcon.png` 缺失、为 0 字节空文件或等于内置占位 PNG 时写入；非空自定义图标 SHALL 不被覆盖。

#### Scenario: 生成工程不含无用模板
- **WHEN** 执行 `dx build --platform ohos` 生成 OHOS 工程
- **THEN** 生成目录不存在 `entry/src/main/cpp`、`entry/src/test`、`entry/src/ohosTest` 目录与 `float.json`，`entry/build-profile.json5` 不含 `ohosTest` target，`entry/oh-package.json5` 不含 cpp/types 依赖，根 `oh-package.json5` 不含 `hypium`/`hamock`

#### Scenario: 用户自定义图标不被覆盖
- **WHEN** 生成目录已有非占位、非空内容的 `AppScope/resources/base/media/background.png` 后再次构建且未配置图标
- **THEN** 该文件内容保持不变

#### Scenario: 空文件被占位替换
- **WHEN** 生成目录存在 0 字节的 `AppScope/resources/base/media/background.png` 且未配置图标
- **THEN** 该文件被写入内置占位 PNG

### Requirement: OHOS_NDK_HOME 导出语义与脚本一致
CLI 为 OHOS 构建导出的环境变量 SHALL 将 `OHOS_NDK_HOME` 与 `OHOS_SDK_NATIVE` 均设为 native root；多架构脚本 SHALL 按 `OHOS_SDK_NATIVE`、`OHOS_NDK_HOME`、`OHOS_SDK_HOME`、`DEVECO_SDK_HOME` 顺序对每个变量值归一化（接受 native root 本身、`<root>/native`、`<root>/default/openharmony/native`，以 `llvm/bin` 存在为准），无效值继续回退，全部无效后执行既有 autodetect。

#### Scenario: CLI 将 OHOS_NDK_HOME 导出为 native root
- **WHEN** 以 sdk root `/sdk/12` 与 native root `/sdk/12/native` 生成 OHOS 构建环境变量
- **THEN** `OHOS_NDK_HOME` 为 `/sdk/12/native`，`OHOS_SDK_NATIVE` 为 `/sdk/12/native`

#### Scenario: 脚本对四个环境变量统一归一化
- **WHEN** 多架构脚本在以下环境组合下解析 native root：仅 `OHOS_NDK_HOME` 为 `<tmp>/sdk/native` 或 `<tmp>/sdk`（其下含 `native/llvm/bin`）；`OHOS_SDK_NATIVE=<tmp>/a/native` 且 `OHOS_NDK_HOME=<tmp>/b/native`；无效 `OHOS_NDK_HOME` 且 `OHOS_SDK_HOME=<tmp>/sdk`；无效 `OHOS_SDK_HOME` 且 `DEVECO_SDK_HOME=<tmp>/sdk`
- **THEN** 解析结果依次为 `<tmp>/sdk/native`、`<tmp>/sdk/native`、`<tmp>/a/native`（SDK_NATIVE 优先）、`<tmp>/sdk/native`（回退 SDK_HOME）、`<tmp>/sdk/native`（回退 DEVECO_SDK_HOME）

### Requirement: 能力包版本常量与 vendored 清单一致
能力包版本 SHALL 由集中常量定义：通用发布版本为 `1.0.0-beta.11`，`plugins/webview` 为 `1.0.0-beta.12`；能力包表 SHALL 引用这些常量；常量值 SHALL 与 vendored 包的 `oh-package.json5` 版本一致。

#### Scenario: 版本常量值与表项一致
- **WHEN** 读取能力包版本常量与 14 项能力包表
- **THEN** 通用常量为 `1.0.0-beta.11`，webview 常量为 `1.0.0-beta.12`，表中 webview 项使用 webview 常量，其余 13 项使用通用常量

#### Scenario: 版本常量与 vendored 清单一致
- **WHEN** 存在 vendored 能力包清单时比较其 `version` 与对应常量
- **THEN** 每个 vendored 清单版本与对应常量相等（无 vendored 目录时该检查跳过）

### Requirement: OHOS workspace 依赖改写覆盖所有 workspace: 协议
改写 `oh-package.json5` 时 SHALL 结构化解析 JSON5，对 `dependencies` 与 `devDependencies` 中值以 `workspace:` 开头的条目统一改写：`@ohos-rs/ability` 映射为 `file:../../native_ability`，`@ohos-rs/ability-plugin-<name>` 映射为 `file:../<name>`；未知包名 SHALL 返回包含包名与清单路径的错误；无 `workspace:` 条目时 SHALL 不重写文件（字节不变）；清单缺失 SHALL 视为成功；非法 JSON5 SHALL 返回错误；改写结果 SHALL 为合法 JSON（pretty 加换行）且再次执行保持字节不变。

#### Scenario: dependencies 与 devDependencies 的 workspace 前缀映射到本地 file 路径
- **WHEN** 清单的 `dependencies` 含 `@ohos-rs/ability: "workspace:*"`、`@ohos-rs/ability-plugin-menu: "workspace:^"`、`@ohos-rs/ability-plugin-webview: "workspace:~"`，且 `devDependencies` 含 `@ohos-rs/ability: "workspace:1.0.0"`
- **THEN** 对应值分别改写为 `file:../../native_ability`、`file:../menu`、`file:../webview`、`file:../../native_ability`

#### Scenario: 未知 workspace 依赖返回含包名与清单路径的错误
- **WHEN** 清单含 `"lodash": "workspace:*"`
- **THEN** 返回错误，消息包含 `lodash` 与清单文件名 `oh-package.json5`

#### Scenario: 无 workspace 条目字节不变而缺失清单成功、非法 JSON5 报错
- **WHEN** 清单只含普通 `file:` 依赖，或清单文件不存在，或清单内容为非法 JSON5 `{ bad`
- **THEN** 普通清单字节不变并成功；缺失清单成功；非法 JSON5 返回包含清单路径的错误

#### Scenario: workspace 改写幂等
- **WHEN** 对含 `workspace:` 依赖的清单连续执行两次改写
- **THEN** 首次输出可被解析为 JSON 且包含本地 file 路径，第二次输出与首次字节相同

### Requirement: 复制包目录清理目标残留且与 vendor 清单范围一致
复制 vendored 包到目标目录前 SHALL 清理目标目录中除 `oh_modules` 之外的全部文件与子目录，复制时 SHALL 跳过 `oh_modules`、`node_modules`、`build`、`.hvigor`；vendor 清单收集 SHALL 递归时跳过同名四类目录；OHPM 状态清理 SHALL 保持只清理根目录与 entry 目录的 `oh_modules` 与 lockfile，不清理 vendor 内 `oh_modules`。

#### Scenario: 复制前清理目标残留并保留 oh_modules
- **WHEN** 目标目录预置 `stale.txt`、`old/`、`oh_modules/keep.txt`，源目录含 `a.txt`、`sub/b.txt`、`oh_modules/dep.txt`、`node_modules/n.txt`、`build/b.txt`、`.hvigor/h.txt`
- **THEN** 复制后 `stale.txt` 与 `old/` 不存在，`oh_modules/keep.txt`、`a.txt`、`sub/b.txt` 存在，`oh_modules/dep.txt`、`node_modules/n.txt`、`build/b.txt`、`.hvigor/h.txt` 不存在

#### Scenario: vendor 清单递归跳过依赖与构建目录
- **WHEN** `vendor/a/` 下存在正常 `oh-package.json5`，并在 `oh_modules/x/`、`node_modules/y/`、`build/z/`、`.hvigor/w/` 下存在 `oh-package.json5`
- **THEN** 依赖清单集合仅包含正常 `vendor/a/oh-package.json5`；修改被跳过目录中的清单不改变依赖指纹

#### Scenario: clean_ohos_ohpm_state 仍只清理根与 entry
- **WHEN** 存在根与 entry 的 `oh_modules`、lockfile 及 `vendor/a/oh_modules/keep.txt`
- **THEN** 根与 entry 的 `oh_modules` 与 lockfile 被删除，`vendor/a/oh_modules/keep.txt` 保留

### Requirement: OHOS DeepLink host 标签校验
DeepLink host 校验 SHALL 允许可选的单个 `*.` 前缀；去除前缀后 host 必须非空、不以 `.` 开头或结尾、按 `.` 分割的每个标签非空且首尾字符不为 `-`、所有字符仅为 ASCII 小写字母、数字或 `-`；非法 host SHALL 返回包含原 host 值与 `[deep_links] hosts` 的错误；合法 host 渲染到 deep link skills 时 SHALL 保留原值。

#### Scenario: 合法 host 通过校验
- **WHEN** 校验 `example.com`、`*.example.com`、`a-b.example.com`、`localhost`、`127.0.0.1`
- **THEN** 全部通过

#### Scenario: 非法 host 被拒绝且错误包含原值
- **WHEN** 校验 `-bad.com`、`bad-.com`、`bad..com`、`.example.com`、`example.com.`、`*.`、`*..example.com`、`*.*.example.com`、`a.-b.com`、`Example.com`、`a b.com`、`_x.com`
- **THEN** 全部返回错误，消息包含对应原 host 与 `[deep_links] hosts`

#### Scenario: deep link skills 渲染透传 host 与错误
- **WHEN** 配置 `hosts = ["*.example.com"]` 生成 deep link skills，或配置 `hosts = ["-bad.com"]`
- **THEN** 前者渲染结果的 host 为 `*.example.com`；后者返回包含 `-bad.com` 的错误

### Requirement: 应用图标配置优先与告警回退
生成 OHOS 工程 SHALL 按 `[ohos] icon`、`[bundle] icon` 首项的顺序取图标源；配置有效 PNG 时 SHALL 将该文件内容写入全部 5 个图标目标（`AppScope/resources/base/media/{background,foreground}.png`、`entry/src/main/resources/base/media/{background,foreground,startIcon}.png`）。配置路径缺失/不可读、0 字节或非 PNG 时 SHALL 记录警告并回退占位图标；未配置图标时不告警。

#### Scenario: 配置 PNG 写入全部目标
- **WHEN** `[ohos] icon` 指向有效 PNG 并执行生成
- **THEN** 5 个图标目标字节均等于该 PNG；`[ohos] icon` 优先于 `[bundle] icon`

#### Scenario: 无效配置告警并回退
- **WHEN** 配置图标路径不存在、为空文件或非 PNG
- **THEN** 记录包含 `OHOS app icon` 的警告，5 个目标写入占位 PNG

### Requirement: RunningOhpm 阶段文案准确
OHOS 构建的 `RunningOhpm` 阶段在 TUI 与日志输出中的文案 SHALL 同时反映 `ohpm install` 与 `hvigorw assembleApp`（`Running ohpm install and hvigorw assembleApp`）；构建阶段枚举不变。

#### Scenario: TUI 与日志文案一致
- **WHEN** 渲染 `RunningOhpm` 阶段的 TUI 行与日志行
- **THEN** 两者均为 `Running ohpm install and hvigorw assembleApp`
