# Spec Delta

## ADDED Requirements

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
