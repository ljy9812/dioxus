# ohos-ability-bootstrap Specification

## Purpose
让 `dx build --platform ohos` 生成的工程一致地 vendor、导入、注册并声明所需插件，
避免漏注册、工厂重复或权限声明冲突。

## Requirements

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

### Requirement: 统一 permissions 映射到 OHOS requestPermissions
生成的 OHOS `module.json5` 的 `requestPermissions` SHALL 依次包含 `ohos.permission.INTERNET`、由统一 `permissions` 配置映射得到的 OHOS 权限（按固定字段顺序）、以及 `[ohos] permissions` 显式声明的权限，并全局保序去重；没有 OHOS 对应权限的统一字段 SHALL 不产生声明；显式非法权限名 SHALL 仍返回错误。

#### Scenario: 默认仅声明 INTERNET
- **WHEN** 统一 `permissions` 为空且 `[ohos] permissions` 为空
- **THEN** 生成的权限列表为 `["ohos.permission.INTERNET"]`

#### Scenario: 无 OHOS 对应权限的字段不声明
- **WHEN** 仅开启 notifications、siri、homekit、local-network
- **THEN** 权限列表仍仅为 `["ohos.permission.INTERNET"]`

#### Scenario: 显式 OHOS 权限追加并去重
- **WHEN** 统一 permissions 开启 camera，且 `[ohos] permissions` 为 `["ohos.permission.CAMERA", "ohos.permission.READ_PASTEBOARD"]`
- **THEN** 权限列表为 `["ohos.permission.INTERNET", "ohos.permission.CAMERA", "ohos.permission.READ_PASTEBOARD"]`；显式非法权限名仍返回错误

#### Scenario: 渲染的 module.json5 包含映射权限且去重
- **WHEN** 开启 camera 与 microphone 并渲染 module 模板
- **THEN** 解析后的 `requestPermissions` 名称序列为 `["ohos.permission.INTERNET", "ohos.permission.CAMERA", "ohos.permission.MICROPHONE"]`，每项包含 `reason` 与 `usedScene`，无重复项

### Requirement: 统一 permissions 的 OHOS 核心字段映射
统一 `permissions` 的核心字段 SHALL 映射到 OHOS 权限：位置 fine 映射 `ohos.permission.LOCATION` 与 `ohos.permission.APPROXIMATELY_LOCATION`，coarse 仅映射 `APPROXIMATELY_LOCATION`；camera 映射 `CAMERA`；microphone 与 speech 映射 `MICROPHONE`；bluetooth 映射 `ACCESS_BLUETOOTH`；background-location 映射 `LOCATION_IN_BACKGROUND`；biometrics 映射 `ACCESS_BIOMETRIC`；nfc 映射 `NFC_TAG`；motion 映射 `ACTIVITY_MOTION`。

#### Scenario: 位置精度映射
- **WHEN** 统一 `permissions.location.precision` 为 `fine` 或 `coarse`
- **THEN** fine 得到 `["ohos.permission.INTERNET", "ohos.permission.LOCATION", "ohos.permission.APPROXIMATELY_LOCATION"]`；coarse 得到 `["ohos.permission.INTERNET", "ohos.permission.APPROXIMATELY_LOCATION"]`

#### Scenario: 相机、麦克风、语音、蓝牙、后台定位、生物识别、NFC 与运动映射
- **WHEN** 分别单独开启 camera、microphone、speech、bluetooth、background-location、biometrics、nfc、motion，以及同时开启 microphone 与 speech
- **THEN** 依次追加 `ohos.permission.CAMERA`、`MICROPHONE`、`ACCESS_BLUETOOTH`、`LOCATION_IN_BACKGROUND`、`ACCESS_BIOMETRIC`、`NFC_TAG`、`ACTIVITY_MOTION`；microphone 与 speech 同时开启时 `MICROPHONE` 仅出现一次

### Requirement: 统一 permissions 的 OHOS 存储与媒体字段映射
统一 `permissions` 的存储与媒体字段 SHALL 映射到 OHOS 权限：photos 映射 `READ_IMAGEVIDEO`/`WRITE_IMAGEVIDEO`；contacts 映射 `READ_CONTACTS`/`WRITE_CONTACTS`；calendar 映射 `READ_CALENDAR`/`WRITE_CALENDAR`；health 映射 `READ_HEALTH_DATA`/`WRITE_HEALTH_DATA`；media-library 映射 `READ_AUDIO`；nearby-wifi 映射 `GET_WIFI_INFO`；读写字段配置值为 `read` 时仅读权限、`write` 时仅写权限、`read-write` 时两者且读在前。

#### Scenario: 存储读写精度映射
- **WHEN** photos、contacts、calendar、health 的 access 配置值分别为 `read`、`write`、`read-write`
- **THEN** 分别得到 `READ_IMAGEVIDEO`/`WRITE_IMAGEVIDEO`、`READ_CONTACTS`/`WRITE_CONTACTS`、`READ_CALENDAR`/`WRITE_CALENDAR`、`READ_HEALTH_DATA`/`WRITE_HEALTH_DATA`；`read-write` 同时包含读与写且读在前

#### Scenario: 媒体库与附近 Wi-Fi 映射
- **WHEN** 开启 media-library 或 nearby-wifi
- **THEN** 分别追加 `ohos.permission.READ_AUDIO` 与 `ohos.permission.GET_WIFI_INFO`
