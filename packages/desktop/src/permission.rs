//! OHOS runtime permission requests.
//!
//! The `ohos.permission` bridge plugin returns one result code per requested
//! permission, in the same order. Input is validated on the caller side so an
//! empty or blank request fails before the system dialog is shown.

/// One permission result from a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionResult {
    /// The permission name that was requested.
    pub permission: String,
    /// The system result code (0 = granted).
    pub code: i32,
}

/// Validates a permission request list.
///
/// The list must contain at least one entry and no whitespace-only names.
pub fn validate_permissions(permissions: &[String]) -> Result<(), String> {
    if permissions.is_empty()
        || permissions
            .iter()
            .any(|permission| permission.trim().is_empty())
    {
        return Err(
            "Permission requests must contain one or more non-empty permission names".into(),
        );
    }
    Ok(())
}

#[cfg(target_env = "ohos")]
pub use imp::*;

#[cfg(target_env = "ohos")]
mod imp {
    use openharmony_ability_plugin_permission::{PermissionExt, PermissionRequest};

    use super::{validate_permissions, PermissionResult};

    /// Requests a set of permissions and returns the results in request order.
    pub async fn request_permissions(
        permissions: Vec<String>,
    ) -> anyhow::Result<Vec<PermissionResult>> {
        validate_permissions(&permissions).map_err(anyhow::Error::msg)?;

        let app = crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
        let results = app
            .request_permission(PermissionRequest::from(permissions))
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))?;

        Ok(results
            .into_iter()
            .map(|result| PermissionResult {
                permission: result.permission,
                code: result.code,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_request_rejects_empty_list() {
        assert!(validate_permissions(&[]).is_err());
        assert!(validate_permissions(&[" ".to_string()]).is_err());
        assert_eq!(
            validate_permissions(&["ohos.permission.CAMERA".to_string()]),
            Ok(())
        );
    }
}
