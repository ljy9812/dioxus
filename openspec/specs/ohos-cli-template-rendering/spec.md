# ohos-cli-template-rendering Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r4-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 模板字符串转义
生成的 OHOS 项目模板 SHALL 对插入 JSON/JSON5/ArkTS 双引号字符串字面量的变量值做 JSON 字符串转义，使 `"`、`\`、换行、制表符及其他 U+0000..=U+001F 控制字符不会破坏输出文档；`&`、`<`、`>`、`'` 与非 ASCII UTF-8 字符 MUST 保持原样（不做 HTML 实体转义）。裸 JSON 变量 `signing_configs_json` MUST 不经过字符串转义直接插入，且 `signing_config` 名称 MUST 只转义一次。

#### Scenario: description 含引号反斜杠换行
- **WHEN** 项目 description 为 `A&B<C>"'\` 后接换行与 U+0001，并渲染 OHOS 模板
- **THEN** 输出中该值被 JSON 转义（`\"`、`\\`、`\n`、`\u0001`），`&<>` 原样保留，包入双引号后可被 JSON5/JSON 解析回原字符串

#### Scenario: 裸 signing_configs_json 不转义
- **WHEN** signing configs JSON 为 `[{"name":"a\"b"}]` 且 signing config name 为 `a"b`，渲染 `build-profile.json5.hbs`
- **THEN** `signingConfigs` 处输出原始 JSON 数组，`signingConfig` 处输出 `"a\"b"`（恰好一次转义）

#### Scenario: 控制字符转义
- **WHEN** 变量包含 U+0000、U+001F、`\t`、`\r`、U+0008、U+000C、`'`、`&`、`<`、`>` 与非 ASCII 文本
- **THEN** U+0000→`\u0000`、U+001F→`\u001f`、`\t`→`\t`、`\r`→`\r`、U+0008→`\b`、U+000C→`\f`，其余字符原样输出

### Requirement: OHOS 模板数据仅包含被消费字段
传给 OHOS 模板的数据对象 SHALL 不包含任何模板未引用的字段（移除 `library_name` 与 `project_name`），且 `packages/cli/assets/ohos/gen/**` 下所有模板 MUST 能用该数据对象成功渲染。

#### Scenario: 未消费字段移除
- **WHEN** 将 OHOS 模板数据序列化为 JSON 并用全部 OHOS 模板渲染
- **THEN** 数据对象不含 `library_name` 与 `project_name` 键，所有模板渲染成功

### Requirement: 默认应用 description
当 `Dioxus.toml` 未提供 description 时，生成的 OHOS 清单 SHALL 使用 `<executable> (Dioxus OHOS app)` 作为 description；提供时 MUST 原样使用（经模板转义）。生成结果 MUST NOT 包含占位文案 `Please describe the basic information.`。

#### Scenario: 默认 description
- **WHEN** package 无 description 且可执行名为 `my-app`，或 description 为 `Custom`
- **THEN** 无 description 时输出 `my-app (Dioxus OHOS app)`；有 description 时输出 `Custom`；均不含 `Please describe the basic information.`

### Requirement: 按权限生成 reason 资源
生成的 `module.json5` SHALL 为每个请求权限引用唯一的 `$string:<resource>`，并在 `entry/src/main/resources/base/element/string.json` 中为每个权限生成对应条目。资源名 MUST 为 `permission_reason_` 加权限名小写化并把 `[a-z0-9_]` 以外字符替换为 `_` 的结果；文案 MUST 取 `[ohos.permission_reasons]` 中该权限名的配置值（trim 后），未配置时取 `<app_name> needs this permission to run`。配置键 MUST 为合法权限名，配置值 trim 后 MUST 非空且不含控制字符，否则构建 MUST 失败；未出现在请求权限列表中的配置键 MUST 被忽略。

#### Scenario: 按权限 reason 资源
- **WHEN** 请求权限为 `ohos.permission.INTERNET`、`ohos.permission.CAMERA`，且 `permission_reasons` 为 `{"ohos.permission.CAMERA": "Camera needed"}`，应用名为 `MyApp`
- **THEN** 生成 `permission_reason_ohos_permission_internet`（值 `MyApp needs this permission to run`）与 `permission_reason_ohos_permission_camera`（值 `Camera needed`）；`module.json5` 每个权限的 `reason` 分别指向对应 `$string:` 资源

#### Scenario: permission_reasons 校验
- **WHEN** `permission_reasons` 含空值、含换行的值、非法权限名键，或含未请求权限的键
- **THEN** 前三种情况构建返回错误并指明键/字段；未请求权限的键被忽略且不生成资源

### Requirement: 可配置通知 scheme
`[ohos] notification_scheme` SHALL 控制生成的 `EntryAbility.ets` 中 `NotificationPlugin` 的 `scheme` 参数，默认值为 `dioxus`。取值 MUST 非空、以 ASCII 字母开头、仅含 ASCII 字母/数字/`+`/`-`/`.`，否则构建 MUST 失败。

#### Scenario: 通知 scheme 默认与覆盖
- **WHEN** 未配置、配置为 `my-app`，或配置为 `1bad`/空串/`a b`/`a/b`
- **THEN** 未配置渲染 `scheme: "dioxus"`；`my-app` 渲染 `scheme: "my-app"`；非法值构建失败且错误含 `notification_scheme`

### Requirement: 全屏设置失败日志
生成的 `EntryAbility.ets` SHALL 在 `setWindowLayoutFullScreen(true)` 的失败回调中记录错误日志（`console.error`），MUST NOT 使用空回调 `.catch(() => {})`。

#### Scenario: 全屏 catch 日志
- **WHEN** 渲染 `EntryAbility.ets.hbs`
- **THEN** 输出不含 `.catch(() => {})`，且含 `console.error` 与 `setWindowLayoutFullScreen`

### Requirement: 移除 legacy Index 页
生成流程 SHALL NOT 写出 `entry/src/main/ets/pages/Index.ets` 与 `entry/src/main/resources/base/profile/main_pages.json`，`module.json5` MUST NOT 声明 `pages` profile 引用；模板资产中 MUST 不再包含 `Index.ets.hbs` 与 `main_pages.json`。

#### Scenario: 移除 legacy Index
- **WHEN** 构建 OHOS 项目模板资产与生成路径
- **THEN** 不生成 `pages/Index.ets` 与 `main_pages.json`，`module.json5` 不含 `main_pages`，模板目录无 `Index.ets.hbs` 与 `main_pages.json`

### Requirement: OHOS 设置项拒绝反斜杠
`[ohos] compatible_sdk_version` 与 `[ohos] runtime_os` SHALL 拒绝包含反斜杠 `\` 的值（以及引号、控制字符、空值），构建 MUST 返回错误并指明字段名。

#### Scenario: 设置项反斜杠拒绝
- **WHEN** `compatible_sdk_version` 或 `runtime_os` 含 `\`
- **THEN** 构建返回错误，错误包含字段名与 `backslash`；合法值仍被接受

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
