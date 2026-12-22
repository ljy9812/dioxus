# ohos-cli-background-modes Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: 统一 [background] 映射到 OHOS backgroundModes
`ManifestMapper` SHALL 将统一 `[background]` 布尔字段映射到 `ohos_background_modes`：`location`→`location`、`audio`→`audioPlayback`、`fetch`→`dataTransfer`、`voip`→`voip`、`bluetooth`→`bluetoothInteraction`、`processing`→`taskKeeping`；`remote_notifications` 与 `external_accessory` MUST 不映射任何值。输出顺序 MUST 按 `location`、`audio`、`fetch`、`voip`、`bluetooth`、`processing` 固定排列且仅包含为 `true` 的项。

#### Scenario: 统一 [background] 映射
- **WHEN** `[background]` 各字段全为 `true`，或仅 `remote_notifications`/`external_accessory` 为 `true`，或逐个字段单独为 `true`
- **THEN** 全 `true` 得 `["location","audioPlayback","dataTransfer","voip","bluetoothInteraction","taskKeeping"]`；仅通知/外接配件得空列表；逐字段得对应单个映射值

### Requirement: [ohos] background_modes 允许值集合
`[ohos] background_modes` SHALL 仅接受以下 9 个大小写敏感整值：`dataTransfer`、`audioPlayback`、`audioRecording`、`location`、`bluetoothInteraction`、`multiDeviceConnection`、`wifiInteraction`、`voip`、`taskKeeping`。每项先 trim；其他值 MUST 使构建失败并列出非法值与允许集合。合并顺序 MUST 为先统一映射值、再配置值，按首次出现去重。

#### Scenario: background_modes 允许集合
- **WHEN** 配置 9 个允许值之一，或配置 `Location`/`audio`/`task-keeping`/空串
- **THEN** 允许值通过校验；非法值构建失败且错误包含非法值与允许集合

### Requirement: backgroundModes 与 KEEP_BACKGROUND_RUNNING 输出
当生效的 OHOS background modes 非空时，生成的 `module.json5` SHALL 包含 `"backgroundModes"` 数组，且请求权限 MUST 在 `ohos.permission.INTERNET` 之后、映射权限之前加入 `ohos.permission.KEEP_BACKGROUND_RUNNING`（去重）；为空时 MUST NOT 输出 `backgroundModes` 键且 MUST NOT 加入该权限。

#### Scenario: 权限与模板输出
- **WHEN** 生效 background modes 非空（或为空）并生成权限列表与 `module.json5`
- **THEN** 非空时权限顺序为 `INTERNET`、`KEEP_BACKGROUND_RUNNING`、映射权限、`[ohos] permissions` 且不重复，模板含 `"backgroundModes": ["location"]`；空时无 `backgroundModes` 且无 `KEEP_BACKGROUND_RUNNING`
