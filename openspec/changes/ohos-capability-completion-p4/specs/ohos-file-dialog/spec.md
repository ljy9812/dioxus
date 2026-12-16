# ohos-file-dialog Specification

## Purpose

让 OpenHarmony 应用通过系统文件选择器完成打开、保存与目录选择，并把选择结果接入 Dioxus
的 HTML 文件输入与运行时 API；其他平台保持现有行为。

## ADDED Requirements

### Requirement: OHOS 文件选择调用系统 files 插件

在 OHOS 上，文件对话请求 SHALL 通过 `ohos.files` bridge 插件的
`show_file_dialog` 完成，选择结果 SHALL 以 file URI 列表返回；非 OHOS 平台 SHALL 保持
现有的 rfd 或空实现行为不变。

#### Scenario: 打开单个文件
- **WHEN** 对话框类型为 `open-file` 且 `allow_many=false`，用户选择一个文件并确认
- **THEN** 返回结果包含恰好一个 file URI

#### Scenario: 打开多个文件
- **WHEN** 对话框类型为 `open-file` 且 `allow_many=true`，用户选择 N（N>1）个文件并确认
- **THEN** 返回结果包含 N 个 file URI

#### Scenario: 选择目录
- **WHEN** 对话框类型为 `open-folder`，用户选择一个目录并确认
- **THEN** 返回结果包含该目录的 file URI

#### Scenario: 保存文件
- **WHEN** 对话框类型为 `save-file` 且提供 `suggested_name`，用户确认保存位置
- **THEN** 返回结果包含目标文件的 file URI

#### Scenario: 非 OHOS 行为不变
- **WHEN** 在宿主机、Android 或 iOS 上构建
- **THEN** OHOS 分支不被编译，桌面平台继续使用 rfd，其他平台继续返回空选择

### Requirement: 文件对话选项在调用桥前校验

文件对话选项 SHALL 在发起系统对话前校验；非法组合 SHALL 返回错误且 SHALL NOT 打开
系统选择器。

#### Scenario: 目录与多选互斥
- **WHEN** 对话框类型为 `open-folder` 且 `allow_many=true`
- **THEN** 校验失败，错误说明目录选择不支持多选

#### Scenario: 保存与多选互斥
- **WHEN** 对话框类型为 `save-file` 且 `allow_many=true`
- **THEN** 校验失败，错误说明保存对话框不支持多选

#### Scenario: 空过滤器模式被拒绝
- **WHEN** 任一过滤器的 pattern 为空字符串或仅含空白
- **THEN** 校验失败，错误说明过滤器模式不能为空

#### Scenario: 空白建议文件名被拒绝
- **WHEN** 对话框类型为 `save-file` 且 `suggested_name` 为空字符串或仅含空白
- **THEN** 校验失败，错误说明建议文件名不能为空

#### Scenario: 过滤器模式含分隔符被拒绝
- **WHEN** 过滤器 pattern 含 `|`、`,` 或空白字符
- **THEN** 校验失败，错误说明模式不能包含这些分隔符

#### Scenario: 空白过滤器名被拒绝
- **WHEN** 过滤器的 `name` 为 `Some` 且仅含空白
- **THEN** 校验失败，错误说明过滤器名不能为空

#### Scenario: 空白默认位置被拒绝
- **WHEN** `default_location` 为 `Some` 且仅含空白
- **THEN** 校验失败，错误说明默认位置不能为空

#### Scenario: 打开对话框不接受建议文件名
- **WHEN** 对话框类型不是 `save-file` 且提供了 `suggested_name`
- **THEN** 校验失败，错误说明 `suggested_name` 仅用于保存对话框

#### Scenario: 负父窗口被拒绝
- **WHEN** `parent_window_id` 为负数
- **THEN** 校验失败，错误说明父窗口 id 不能为负

#### Scenario: 合法保存选项通过
- **WHEN** 对话框类型为 `save-file`，`suggested_name` 非空，且过滤器 pattern 非空
- **THEN** 校验通过，允许发起系统保存对话框

### Requirement: 选择结果 URI 转换为文件系统路径

选择结果中的 `file://docs/` URI SHALL 转换为百分号解码后的文件系统路径；无法映射的
URI SHALL 被剔除并记录诊断，不得清空其余有效选择。

#### Scenario: docs URI 转换
- **WHEN** 选择结果包含 `file://docs/storage/Users/currentUser/Documents/My%20File.txt`
- **THEN** 转换得到 `/storage/Users/currentUser/Documents/My File.txt`

#### Scenario: 媒体 URI 与非文件 URI 被剔除
- **WHEN** 选择结果同时包含 `file://media/Photo/1.jpg`、`http://example.com/a` 与
  `file://docs/a.txt`
- **THEN** 前两项被剔除并记录诊断，`file://docs/a.txt` 被转换为 `/a.txt`

#### Scenario: 空 URI 被剔除
- **WHEN** 选择结果包含空字符串 URI
- **THEN** 该空项被剔除，其余有效项照常返回

### Requirement: HTML accept 映射为选择器过滤器

HTML `<input accept>` SHALL 按共享的扩展名表映射为选择器的后缀过滤器；没有可映射
后缀的 accept SHALL 不产生过滤器。

#### Scenario: accept 映射为后缀过滤器
- **WHEN** `accept=".png,image/*"`
- **THEN** 生成一个名为 `Files` 的过滤器，pattern 为 `png;jpg;jpeg;gif;webp`

#### Scenario: 无后缀 accept 不产生过滤器
- **WHEN** `accept` 只含 MIME 类型（如 `image/png,text/plain`）或为空
- **THEN** 不生成任何过滤器

### Requirement: 系统选择器等待不阻塞主线程

OHOS 上等待系统选择结果的异步操作 SHALL 在非主线程执行，主线程 SHALL 继续处理 UI 事件。

#### Scenario: 等待期间 UI 可响应
- **WHEN** 系统文件选择器处于打开状态
- **THEN** 应用的其他按钮和滚动仍能响应用户操作
