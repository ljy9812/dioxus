# Spec Delta — ohos-cli-template-rendering

## ADDED Requirements

### Requirement: PRINT 与 WINDOW_TOPMOST 默认权限
生成 OHOS 工程的请求权限列表 SHALL 默认包含 `ohos.permission.INTERNET`、`ohos.permission.PRINT`、`ohos.permission.WINDOW_TOPMOST`（按此顺序，位于背景模式 `ohos.permission.KEEP_BACKGROUND_RUNNING` 之前）；显式 `[ohos] permissions` 中重复的权限 MUST 去重且不改变首次出现顺序。`PRINT` 与 `WINDOW_TOPMOST` 的 reason 资源 SHALL 默认取 `<app_name> needs this permission to run`（与既有默认 reason 格式一致，`<app_name>` 为解析后的应用名），并可由 `[ohos.permission_reasons]` 覆盖。

#### Scenario: 默认权限列表与默认 reason
- **WHEN** 未配置 `[ohos] permissions`、未配置 `[ohos.permission_reasons]` 且未配置背景模式，应用名为 `MyApp`，渲染 `module.json5` 与 `entry/src/main/resources/base/element/string.json`
- **THEN** `requestPermissions` 依次为 `ohos.permission.INTERNET`、`ohos.permission.PRINT`、`ohos.permission.WINDOW_TOPMOST`，每项 reason 指向对应 `$string:permission_reason_*` 资源且 `string.json` 中 `PRINT` 与 `WINDOW_TOPMOST` 的 reason 值均为 `MyApp needs this permission to run`

#### Scenario: 显式重复去重与 reason 覆盖
- **WHEN** `[ohos] permissions` 再次列出 `ohos.permission.PRINT`，且 `[ohos.permission_reasons]` 配置 `"ohos.permission.WINDOW_TOPMOST": "Keep on top"`
- **THEN** `ohos.permission.PRINT` 在 `requestPermissions` 中仅出现一次；`WINDOW_TOPMOST` 的 reason 资源值为 `Keep on top`

### Requirement: 应用名与 versionName 模板来源
生成 OHOS 工程的 `AppScope/app.json5`、`AppScope/resources/base/element/string.json` 与 `entry/oh-package.json5` SHALL 使用解析后的应用名与版本名：`app_name` 标签取解析后的应用名（`[ohos] app_name` → `[application] name` → 可执行名 PascalCase），`versionName` 与 `oh-package.json5` 的 `version` 取解析后的版本名（`[ohos] version_name` → `[bundle] version` → crate 版本）；模板字段集合不变。

#### Scenario: 模板渲染解析后的值
- **WHEN** 配置 `[ohos] app_name = "My OHOS App"` 与 `[ohos] version_name = "2.3.0"` 并生成工程
- **THEN** `AppScope/resources/base/element/string.json` 的 `app_name` 值为 `My OHOS App`；`app.json5` 的 `versionName` 为 `"2.3.0"`；`entry/oh-package.json5` 的 `version` 为 `"2.3.0"`；`versionCode` 仍按既有公式计算

### Requirement: 权限 usedScene.when 统一与审核记录
生成的 `module.json5` 中每个请求权限的 `usedScene.when` SHALL 统一为 `inuse`；`usedScene.when` 取值与 `PRINT`/`WINDOW_TOPMOST` 的权限级别（normal 级、无需弹窗/ACL 的假设缺仓内/SDK 定义证据）SHALL 在状态报告与手动测试章节中记录为审核待验/待真机验证项，真机验证前 MUST NOT 标记为已验证通过。

#### Scenario: usedScene.when 统一为 inuse
- **WHEN** 渲染 `entry/src/main/module.json5`
- **THEN** 每个 `requestPermissions` 条目的 `usedScene.when` 均为 `inuse`，`abilities` 为 `["EntryAbility"]`

#### Scenario: 审核待验记录
- **WHEN** 检查 `notes/dioxus-ohos-adaptation-status-report.md` 与 `notes/manual-tests-ohos.md` 的 r6 章节
- **THEN** 存在 `usedScene`/`when` 审核待验条目及 `PRINT`/`WINDOW_TOPMOST` 权限级别与真机验证项，未标记为 PASS
