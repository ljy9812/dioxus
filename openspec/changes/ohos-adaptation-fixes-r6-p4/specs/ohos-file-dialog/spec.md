# Spec Delta: ohos-file-dialog

## ADDED Requirements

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
