# Spec Delta — ohos-cli-build-config

## MODIFIED Requirements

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

## ADDED Requirements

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
