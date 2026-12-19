# Spec Delta

## REMOVED Requirements

### Requirement: 读权限缺失降级为空
**Reason**: 读权限被拒与剪贴板真实为空不可区分，调用方无法提示用户授权或修正签名 ACL；该行为改为返回可识别的权限错误。
**Migration**: 调用方原先将 `Ok(None)` 视为空结果或权限缺失；现在权限缺失返回 `Err`，可通过 `clipboard::is_permission_denied(&err)`（或 downcast 到 `ClipboardPermissionDenied`）区分，真实空结果仍为 `Ok(None)`。

## ADDED Requirements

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
