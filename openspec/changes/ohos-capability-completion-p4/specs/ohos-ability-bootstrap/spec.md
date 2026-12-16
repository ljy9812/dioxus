# ohos-ability-bootstrap Specification

## Purpose

让 `dx build --platform ohos` 生成的工程一致地 vendor、导入、注册并声明所需插件，
避免漏注册、工厂重复或权限声明冲突。

## ADDED Requirements

### Requirement: 插件包 vendoring 与 import 一致

生成的工程 SHALL 在 `OHOS_ABILITY_PACKAGES` 中列出的每个 ArkTS 包都被 vendor 到
`vendor/`，并在 EntryAbility 模板中以 `from '<package>'` 导入；过期目录 SHALL 被清理，
已知包及其 `oh_modules/` SHALL 保留。

#### Scenario: vendoring 与 import
- **WHEN** 执行 OHOS 工程生成
- **THEN** 12 个包（native_ability 与 11 个插件包）均可从 `vendor/` 解析，且各自出现在
  EntryAbility 的 import 中

#### Scenario: 清理过期包
- **WHEN** vendor 目录中存在 `plugins/webview-cookie` 或 `plugins/files-old` 等不在清单内
  的目录
- **THEN** 过期目录被删除，`plugins/files` 中的 `oh_modules/` 与 `native_ability` 保留

#### Scenario: 包名/模块名唯一
- **WHEN** 检查 `OHOS_ABILITY_PACKAGES`
- **THEN** 包名与 hvigor 模块名各自没有重复项

### Requirement: EntryAbility 工厂注册一致

EntryAbility 模板 SHALL 为每个 Rust bridge 插件导入对应工厂，并在 `bridgePlugins`
中恰好注册一次。

#### Scenario: 每个工厂恰好一次
- **WHEN** 检查 `EntryAbility.ets.hbs`
- **THEN** Window、AppControl、Webview、WebviewSync、Resource、Notification、Files、
  Clipboard、Url、DeepLink、Autostart、Permission 的工厂各出现恰好一次

### Requirement: Rust 依赖与 ArkTS 包成对

`dioxus-desktop` 的 OHOS target 依赖 SHALL 包含每个新 bridge 插件 crate 的 path 依赖，
以及异步等待所需的 `futures`。

#### Scenario: 每个 crate 是 OHOS 依赖
- **WHEN** 检查 `packages/desktop/Cargo.toml` 的 OHOS target 段
- **THEN** 六个插件 crate 均以 path 依赖出现，且 `futures = { workspace = true }` 存在

### Requirement: 权限声明按配置去重

生成的 `module.json5` SHALL 始终声明一次 `ohos.permission.INTERNET`，并按
`[ohos] permissions` 追加去重后的额外权限；非法权限名 SHALL 使构建失败。

#### Scenario: 默认只声明 INTERNET 一次
- **WHEN** 项目没有 `[ohos]` 配置
- **THEN** 渲染出的 `requestPermissions` 只含一项 `ohos.permission.INTERNET`

#### Scenario: 合法权限名语法
- **WHEN** 配置 `ohos.permission.CAMERA`、`ohos.permission.MICROPHONE`、
  `ohos.permission.GET_FILE_ICON` 与 `ohos.permission.READ_PASTEBOARD`
- **THEN** 全部通过校验并写入 `requestPermissions`

#### Scenario: 额外权限去重
- **WHEN** `[ohos] permissions` 为
  `["ohos.permission.READ_PASTEBOARD","ohos.permission.INTERNET","ohos.permission.READ_PASTEBOARD"]`
- **THEN** 渲染结果为 `["ohos.permission.INTERNET","ohos.permission.READ_PASTEBOARD"]`

#### Scenario: 非法权限名构建失败
- **WHEN** 配置的权限名为 `camera`、`ohos.permission.`、`ohos.permission.read_pasteboard`
  或 `ohos.permission.BAD-NAME`
- **THEN** OHOS 工程生成失败，错误指出非法权限名

### Requirement: 深链 scheme 写入 skills

生成的 `module.json5` SHALL 把 `[ohos] url_schemes` 与 `[deep_links] schemes` 合并
去重后写入 EntryAbility 的 `skills`，使用 `ohos.want.action.viewData` action；非法
scheme SHALL 使构建失败。

#### Scenario: 配置的 scheme 写入 skills
- **WHEN** 配置 `url_schemes = ["myapp"]`
- **THEN** 渲染出的 skills 含 action `ohos.want.action.viewData` 与 uri scheme `myapp`

#### Scenario: 合法 scheme 语法
- **WHEN** 配置 scheme 为 `a`、`app1`、`com.example.my-app` 与 `my+app`
- **THEN** 全部通过校验并写入 skills

#### Scenario: scheme 合并去重
- **WHEN** `[deep_links] schemes = ["myapp","other"]` 且 `[ohos] url_schemes = ["myapp"]`
- **THEN** skills 中 `myapp` 与 `other` 各出现一次

#### Scenario: 非法 scheme 构建失败
- **WHEN** 配置的 scheme 为 `""`、`1app`、`-app`、`com.example app` 或 `app:`
- **THEN** OHOS 工程生成失败，错误指出非法 scheme

### Requirement: 新增插件 HAR 不声明权限

`OHOS_ABILITY_PACKAGES` 中 `plugins/` 下的 HAR SHALL NOT 声明 `requestPermissions`；
entry 的权限由生成的 `module.json5` 统一声明（`native_ability` 自带的窗口权限不在此
约束内）。

#### Scenario: 插件 HAR 不声明权限
- **WHEN** 检查 vendor 目录中 `plugins/` 下的 11 个包的 `src/main/module.json5`
- **THEN** 均不含 `requestPermissions`
