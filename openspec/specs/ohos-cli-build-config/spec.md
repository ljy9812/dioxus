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
自动探测 SHALL 在既有 macOS DevEco 与 Windows `%LOCALAPPDATA%\OpenHarmony\Sdk\<version>\native` 候选之外，包含 Linux 候选：`$HOME/OpenHarmony/Sdk/<version>/native`、`/opt/OpenHarmony/Sdk/<version>/native`、`/opt/Huawei/Sdk/<version>/native` 与 `$HOME/.meat/sdk/<entry>/default/openharmony/native`；仅返回首个 `llvm/bin` 存在的候选。

#### Scenario: Linux 标准安装目录被探测
- **WHEN** 自动探测在 Linux 布局下发现 `/opt/OpenHarmony/Sdk/12/native/llvm/bin` 存在且 macOS/Windows 候选不存在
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
生成 OHOS 工程 SHALL NOT 写入无消费方模板：删除 `entry/src/main/cpp/**`（含 types）、`float.json`、`ohosTest` target、cpp/types 依赖与 `hypium`/`hamock`；不生成 `entry/src/test` 或 `entry/src/ohosTest`；保留 `pages/Index.ets`。占位图标 SHALL 仅在 `background.png`/`foreground.png` 缺失或等于内置占位 PNG 时写入，用户自定义图标 SHALL 不被覆盖。

#### Scenario: 生成工程不含无用模板
- **WHEN** 执行 `dx build --platform ohos` 生成 OHOS 工程
- **THEN** 生成目录不存在 `entry/src/main/cpp`、`entry/src/test`、`entry/src/ohosTest` 目录与 `float.json`，`entry/build-profile.json5` 不含 `ohosTest` target，`entry/oh-package.json5` 不含 cpp/types 依赖，根 `oh-package.json5` 不含 `hypium`/`hamock`

#### Scenario: 用户自定义图标不被覆盖
- **WHEN** 生成目录已有非占位内容的 `AppScope/resources/base/media/background.png` 后再次构建
- **THEN** 该文件内容保持不变
