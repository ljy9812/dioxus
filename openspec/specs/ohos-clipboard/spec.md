# ohos-clipboard Specification

## Purpose
让 OpenHarmony 应用读写系统剪贴板的文本、HTML 与图片，支持清空，并在读权限缺失时
安全降级为空结果。

## Requirements

### Requirement: 文本读写

OHOS 应用 SHALL 能把文本写入系统剪贴板并从系统剪贴板读回同一文本。

#### Scenario: 文本写后读回
- **WHEN** 先写入文本 `dioxus-p4-text`，随后读取文本
- **THEN** 读回的值等于 `dioxus-p4-text`

### Requirement: HTML 读写

OHOS 应用 SHALL 能把 HTML 写入系统剪贴板并从系统剪贴板读回同一 HTML。

#### Scenario: HTML 写后读回
- **WHEN** 先写入 HTML `<b>dioxus</b>`，随后读取 HTML
- **THEN** 读回的值等于 `<b>dioxus</b>`

### Requirement: 图片读写

OHOS 应用 SHALL 能把 PNG 或 RGBA 图片写入系统剪贴板，并以 PNG 形式读回图片。

#### Scenario: PNG 写后读回
- **WHEN** 写入 1×1 的 RGBA `[255,0,0,255]`（内部编码为 PNG），随后读取图片
- **THEN** 读回非空 PNG 字节，且以 PNG magic `89 50 4E 47` 开头

### Requirement: 清空剪贴板

OHOS 应用 SHALL 能清空系统剪贴板，清空后读取文本 SHALL 得到空结果。

#### Scenario: 清空移除内容
- **WHEN** 写入文本后调用清空，再次读取文本
- **THEN** 读回 `None`

### Requirement: 跨应用文本共享

OHOS 应用 SHALL 能读取其他应用写入系统剪贴板的文本，并让其他应用粘贴本应用写入的
文本。

#### Scenario: 跨应用粘贴
- **WHEN** 在另一应用复制文本 `cross-app-p4` 后切回本应用读取，或本应用写入
  `from-dioxus-p4` 后在另一应用粘贴
- **THEN** 本应用读回 `cross-app-p4`，另一应用粘贴得到 `from-dioxus-p4`

### Requirement: 非法图片尺寸被拒绝

写入 RGBA 图片前 SHALL 校验宽高与字节长度；宽或高为 0、字节数不等于
`width*height*4` 或乘法溢出 SHALL 返回错误。

#### Scenario: 非法 RGBA 长度报错
- **WHEN** 传入 `(width=2,height=2,rgba.len()=15)` 或 `(0,0,[])`
- **THEN** 返回错误；传入 `(2,2,[0;16])` 时通过校验

### Requirement: 读权限缺失返回可识别权限错误
当系统剪贴板读取因缺少 `READ_PASTEBOARD` 权限或签名 ACL 被拒绝时，OHOS 读取 API SHALL 返回可识别的错误（`ClipboardPermissionDenied`），MUST NOT 返回 `Ok(None)`；真实空剪贴板 SHALL 返回 `Ok(None)`；其他读取错误 SHALL 继续返回普通错误。

#### Scenario: 读权限缺失返回权限错误
- **WHEN** 剪贴板读取错误消息表明缺少 `READ_PASTEBOARD`、AuthorizationRequired 或 Permission denied/201 token
- **THEN** 读取 API 返回 `Err`，且 `is_permission_denied(&err)` 返回 `true`

#### Scenario: 空剪贴板返回 None
- **WHEN** 插件成功读取且剪贴板没有内容
- **THEN** 读取 API 返回 `Ok(None)`

#### Scenario: 其他错误不被标记为权限错误
- **WHEN** 返回 `API 18` 不足或 `1..512` 记录数错误
- **THEN** 读取 API 返回 `Err` 且 `is_permission_denied(&err)` 为 `false`
