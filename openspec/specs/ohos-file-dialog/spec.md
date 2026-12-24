# ohos-file-dialog Specification

## Purpose
让 OpenHarmony 应用通过系统文件选择器完成打开、保存与目录选择，并把选择结果接入 Dioxus
的 HTML 文件输入与运行时 API；其他平台保持现有行为。

## Requirements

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
- **WHEN** 对话框类型为 `open-folder` 且 `allow_many=true`（目录选择），或对话框类型为 `save-file` 且 `allow_many=true`（保存选择）
- **THEN** 目录选择校验通过（`validate()` 返回 `Ok(())`）并允许发起（多选支持由 files 插件按 API 版本决定或降级）；保存选择校验失败，错误文本为 `save-file dialogs do not support allow_many`

#### Scenario: 保存与多选互斥
- **WHEN** 对话框类型为 `save-file` 且 `allow_many=true`
- **THEN** 校验失败，错误文本为 `save-file dialogs do not support allow_many`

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
- **THEN** 校验失败，错误文本为 `parent_window_id must not be negative`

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

HTML `<input accept>` SHALL 按共享的扩展名表映射为选择器的后缀过滤器；MIME 类型 SHALL
按共享 MIME 表映射为扩展名；未知 MIME 或无任何可映射后缀的 accept SHALL 不产生过滤器。

#### Scenario: accept 映射为后缀过滤器
- **WHEN** `accept=".png,image/*"`
- **THEN** 生成一个名为 `Files` 的过滤器，pattern 为 `png;jpg;jpeg;gif;webp`

#### Scenario: 仅 MIME accept 映射为扩展名过滤器
- **WHEN** `accept="image/png,text/plain"` 或 `accept=".txt,text/plain"`
- **THEN** 分别生成 pattern 为 `png;txt` 与 `txt` 的过滤器

#### Scenario: 无后缀 accept 不产生过滤器
- **WHEN** `accept` 为空或只含未知 MIME 类型（如 `application/x-unknown`）
- **THEN** 不生成任何过滤器；未知 MIME 被省略并记录告警

### Requirement: 系统选择器等待不阻塞主线程

OHOS 上等待系统选择结果的异步操作 SHALL 在非主线程执行，主线程 SHALL 继续处理 UI 事件。

#### Scenario: 等待期间 UI 可响应
- **WHEN** 系统文件选择器处于打开状态
- **THEN** 应用的其他按钮和滚动仍能响应用户操作

### Requirement: MIME 过滤器映射到扩展名

文件对话框 MIME 过滤器 SHALL 按固定映射表转换为扩展名过滤器；输入 SHALL 去空白、截断
`;` 参数并转小写后匹配；未知 MIME SHALL 被省略并记录告警，MUST NOT 产生空过滤器。

#### Scenario: 映射表逐值覆盖

- **WHEN** 对表中每个 MIME 调用 `mime_to_extensions`：`text/plain`、`text/html`、`text/css`、`text/csv`、`text/xml`、`application/xml`、`application/json`、`application/pdf`、`application/zip`、`application/gzip`、`application/rtf`、`image/png`、`image/jpeg`、`image/gif`、`image/webp`、`image/svg+xml`、`image/bmp`、`image/x-icon`、`audio/mpeg`、`audio/wav`、`audio/x-wav`、`audio/ogg`、`video/mp4`、`video/webm`
- **THEN** 依次得到 `txt`、`html;htm`、`css`、`csv`、`xml`、`xml`、`json`、`pdf`、`zip`、`gz`、`rtf`、`png`、`jpg;jpeg`、`gif`、`webp`、`svg`、`bmp`、`ico`、`mp3`、`wav`、`wav`、`ogg`、`mp4`、`webm`

#### Scenario: 大小写与参数归一化

- **WHEN** 调用 `mime_to_extensions("Image/PNG; charset=utf-8")`
- **THEN** 返回 `["png"]`

#### Scenario: 未知 MIME 返回空

- **WHEN** 调用 `mime_to_extensions("application/x-unknown")`
- **THEN** 返回空切片；`accept_to_filters` 省略该项并记录告警

### Requirement: 父窗口 ID 单次映射

文件对话框校验通过后 SHALL 直接以 `parent_window_id` 构造插件父窗口 id（映射 helper 返回 `i64`），
MUST NOT 在 `show` 中重复做负值拒绝或冗余复检；负值仍由校验阶段拒绝。

#### Scenario: 父窗口 ID 校验与映射

- **WHEN** `parent_window_id` 为 `-1`、`0` 或 `42` 并调用校验与展示映射
- **THEN** `-1` 在校验阶段返回错误（含 `parent_window_id must not be negative`）；`0` 与 `42` 校验通过且映射 helper 分别返回 `0` 与 `42`；`-1` 的映射返回 `-1` 但不进入 `show`

### Requirement: MIME-only 过滤扩展名表补全
`accept_to_filters(accept: Option<&str>)` SHALL 保持固定过滤器名 `Some("Files")`（避免把用户 MIME
文本中的 `|`/`,` 注入 ArkTS 过滤语法）；`mime_to_extensions` SHALL 覆盖常见 image/audio/video/text/
archive MIME 并映射为 `;` 分隔后缀串；未知 MIME SHALL 记录
`unsupported MIME type '{mime}' in accept filter; omitting` 告警并跳过。

#### Scenario: 常见 MIME 映射
- **WHEN** 以 `accept` 含 `image/png`、`image/jpeg`、`image/svg+xml`、`audio/mpeg`、`video/mp4`、`text/plain`、`application/pdf`、`application/zip` 调用 `accept_to_filters`
- **THEN** 返回单个过滤器 `name == Some("Files")`，后缀分别为 `png`、`jpg;jpeg`、`svg`、`mp3`、`mp4`、`txt`、`pdf`、`zip`；未知 `application/x-unknown` 被跳过且告警 1 次

#### Scenario: 新增扩展类型
- **WHEN** 以 `image/avif`、`image/tiff`、`audio/flac`、`video/quicktime`、`application/wasm`、`text/markdown` 调用 `mime_to_extensions`
- **THEN** 后缀分别为 `avif`、`tif;tiff`、`flac`、`mov`、`wasm`、`md`

### Requirement: 目录多选结论与 API<26 边界
`FileDialogOptions::validate` SHALL 保持仅拒绝 `SaveFile` + `allow_many`，允许 `OpenFolder` +
`allow_many`；注释 SHALL 说明 plugin-files 在 API 26+ 支持目录多选、API<26 系统仅单选目录
（平台限制）。`file_uri_to_path` 拒绝 `media` URI SHALL 作为平台限制文档化。

#### Scenario: 目录多选校验
- **WHEN** 以 `OpenFolder` + `allow_many = true` 调用 `validate`
- **THEN** 返回 `Ok(())`；以 `SaveFile` + `allow_many = true` 调用返回 `Err` 含拒绝文案；负 `parent_window_id` 返回 `Err`

#### Scenario: media URI 拒绝
- **WHEN** 调用 `file_uri_to_path` 传入 `media://authority/1` 与 `file:///data/a.txt`
- **THEN** `media` 返回 `None`（文档说明为平台限制）；`file` 返回 `Some("/data/a.txt")`

#### Scenario: 无无依据 allow
- **WHEN** 检查 `file_dialog.rs` 生产段
- **THEN** 每个 `allow(dead_code)` 均位于 `cfg_attr(not(target_env = "ohos"), ...)` 或 `cfg_attr(not(any(test, target_env = "ohos")), ...)` 且相邻注释说明 host 测试用途
