//! OHOS `module.json5` input resolution: requested permissions and deep-link
//! URL schemes derived from [`DioxusConfig`].
//!
//! The generated ability always declares `ohos.permission.INTERNET`,
//! `ohos.permission.PRINT` and `ohos.permission.WINDOW_TOPMOST`; projects
//! add extra permissions through `[ohos] permissions`. Deep-link schemes from
//! `[deep_links] schemes` and `[ohos] url_schemes` are merged and deduplicated
//! before being rendered as browsable `skills`.
//!
//! Both resolvers are pure and reject invalid names at build time so a bad
//! `Dioxus.toml` fails the build instead of producing a broken manifest.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::DioxusConfig;

/// One URI entry rendered into a browsable `skills` item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct OhosUri {
    pub(crate) scheme: String,
    pub(crate) host: Option<String>,
    pub(crate) path: Option<String>,
    pub(crate) path_start_with: Option<String>,
}

/// One browsable `skills` item in `module.json5`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct OhosSkill {
    pub(crate) uris: Vec<OhosUri>,
}

/// One requested permission and the string resource naming its reason.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct OhosPermissionEntry {
    pub(crate) name: String,
    pub(crate) reason_resource: String,
}

/// One `string.json` resource carrying a permission reason.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct OhosPermissionReason {
    pub(crate) name: String,
    pub(crate) value: String,
}

/// The permission every generated app declares exactly once.
const INTERNET_PERMISSION: &str = "ohos.permission.INTERNET";

/// Permission always declared so window printing works out of the box.
const PRINT_PERMISSION: &str = "ohos.permission.PRINT";

/// Permission always declared so always-on-top windows work out of the box.
const WINDOW_TOPMOST_PERMISSION: &str = "ohos.permission.WINDOW_TOPMOST";

/// Permission required by OHOS when `backgroundModes` is declared.
const KEEP_BACKGROUND_RUNNING_PERMISSION: &str = "ohos.permission.KEEP_BACKGROUND_RUNNING";

/// OHOS `backgroundModes` values accepted from `[ohos] background_modes`.
const OHOS_BACKGROUND_MODES: &[&str] = &[
    "dataTransfer",
    "audioPlayback",
    "audioRecording",
    "location",
    "bluetoothInteraction",
    "multiDeviceConnection",
    "wifiInteraction",
    "voip",
    "taskKeeping",
];

/// Default notification tap URL scheme.
const DEFAULT_NOTIFICATION_SCHEME: &str = "dioxus";

/// Default `compatibleSdkVersion` rendered into `build-profile.json5`.
pub(crate) const DEFAULT_OHOS_COMPATIBLE_SDK_VERSION: &str = "5.0.0(12)";

/// Default `runtimeOS` rendered into `build-profile.json5`.
pub(crate) const DEFAULT_OHOS_RUNTIME_OS: &str = "HarmonyOS";

/// Validated `[ohos]` settings rendered into `build-profile.json5`.
#[derive(Debug)]
pub(crate) struct OhosTemplateSettings {
    pub(crate) compatible_sdk_version: String,
    pub(crate) runtime_os: String,
}

/// Resolves and validates the SDK version and runtime OS template variables.
pub(crate) fn ohos_template_settings(config: &DioxusConfig) -> Result<OhosTemplateSettings> {
    Ok(OhosTemplateSettings {
        compatible_sdk_version: resolve_ohos_setting(
            "compatible_sdk_version",
            config.ohos.compatible_sdk_version.as_deref(),
            DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
        )?,
        runtime_os: resolve_ohos_setting(
            "runtime_os",
            config.ohos.runtime_os.as_deref(),
            DEFAULT_OHOS_RUNTIME_OS,
        )?,
    })
}

fn resolve_ohos_setting(field: &str, configured: Option<&str>, default: &str) -> Result<String> {
    let Some(raw) = configured else {
        return Ok(default.to_string());
    };
    let value = raw.trim();
    if value.is_empty()
        || value.contains('"')
        || value.contains('\'')
        || value.contains('\\')
        || value.chars().any(char::is_control)
    {
        bail!(
            "invalid [ohos] {field}: value must be non-empty and contain no quotes, backslashes or control characters"
        );
    }
    Ok(value.to_string())
}

/// Resolves the ordered, deduplicated list of `requestPermissions` names.
///
/// The result always starts with `ohos.permission.INTERNET`,
/// `ohos.permission.PRINT` and `ohos.permission.WINDOW_TOPMOST`, followed by
/// `ohos.permission.KEEP_BACKGROUND_RUNNING` when background modes are active,
/// then the unified permissions mapped through [`crate::config::ManifestMapper`],
/// then the explicit `[ohos] permissions`. Each configured permission is
/// trimmed, validated, and appended when not already present.
pub(crate) fn ohos_request_permissions(config: &DioxusConfig) -> Result<Vec<String>> {
    fn push_unique(permissions: &mut Vec<String>, seen: &mut HashSet<String>, name: &str) {
        if seen.insert(name.to_string()) {
            permissions.push(name.to_string());
        }
    }

    let mut permissions = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    push_unique(&mut permissions, &mut seen, INTERNET_PERMISSION);
    push_unique(&mut permissions, &mut seen, PRINT_PERMISSION);
    push_unique(&mut permissions, &mut seen, WINDOW_TOPMOST_PERMISSION);

    if !ohos_background_modes(config)?.is_empty() {
        push_unique(
            &mut permissions,
            &mut seen,
            KEEP_BACKGROUND_RUNNING_PERMISSION,
        );
    }

    let mapped = crate::config::ManifestMapper::from_config(
        &config.permissions,
        &config.deep_links,
        &config.background,
        &config.android,
        &config.ios,
        &config.macos,
    );
    for name in &mapped.ohos_permissions {
        push_unique(&mut permissions, &mut seen, name);
    }

    for raw in &config.ohos.permissions {
        let name = raw.trim();
        validate_permission_name(name)?;
        push_unique(&mut permissions, &mut seen, name);
    }

    Ok(permissions)
}

/// Resolves the ordered, deduplicated OHOS `backgroundModes` list.
///
/// Unified `[background]` flags come first, followed by validated
/// `[ohos] background_modes` entries. Values are case-sensitive.
pub(crate) fn ohos_background_modes(config: &DioxusConfig) -> Result<Vec<String>> {
    let mapped = crate::config::ManifestMapper::from_config(
        &config.permissions,
        &config.deep_links,
        &config.background,
        &config.android,
        &config.ios,
        &config.macos,
    );
    let mut modes = mapped.ohos_background_modes;
    for raw in &config.ohos.background_modes {
        let mode = raw.trim();
        if !OHOS_BACKGROUND_MODES.contains(&mode) {
            bail!(
                "invalid [ohos] background_modes value '{raw}'; allowed values are: {}",
                OHOS_BACKGROUND_MODES.join(", ")
            );
        }
        if !modes.iter().any(|existing| existing == mode) {
            modes.push(mode.to_string());
        }
    }
    Ok(modes)
}

/// Resolves the validated per-permission reason map keyed by permission name.
fn resolve_permission_reason_map(config: &DioxusConfig) -> Result<BTreeMap<String, String>> {
    let mut reasons = BTreeMap::new();
    for (raw_name, raw_value) in &config.ohos.permission_reasons {
        let name = raw_name.trim();
        validate_permission_name(name).map_err(|error| {
            anyhow::anyhow!("invalid [ohos] permission_reasons key '{raw_name}': {error}")
        })?;
        let value = raw_value.trim();
        if value.is_empty() || value.chars().any(char::is_control) {
            bail!(
                "invalid [ohos] permission_reasons value for '{raw_name}': value must be non-empty and contain no control characters"
            );
        }
        reasons.insert(name.to_string(), value.to_string());
    }
    Ok(reasons)
}

/// Generates the `string.json` resource name for a permission reason.
pub(crate) fn permission_reason_resource_name(permission: &str) -> String {
    let mut resource = String::from("permission_reason_");
    for ch in permission.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' {
            resource.push(lower);
        } else {
            resource.push('_');
        }
    }
    resource
}

fn permission_reason_value(
    permission: &str,
    reasons: &BTreeMap<String, String>,
    app_name: &str,
) -> String {
    reasons
        .get(permission)
        .cloned()
        .unwrap_or_else(|| format!("{app_name} needs this permission to run"))
}

/// Resolves requested permissions as `OhosPermissionEntry { name, reason_resource }`
/// pairs; the human-readable reason text is produced by [`ohos_permission_reasons`].
pub(crate) fn ohos_permission_entries(config: &DioxusConfig) -> Result<Vec<OhosPermissionEntry>> {
    resolve_permission_reason_map(config)?;
    let permissions = ohos_request_permissions(config)?;
    Ok(permissions
        .into_iter()
        .map(|name| OhosPermissionEntry {
            reason_resource: permission_reason_resource_name(&name),
            name,
        })
        .collect())
}

/// Resolves the `string.json` reason resources for every requested permission.
pub(crate) fn ohos_permission_reasons(
    config: &DioxusConfig,
    app_name: &str,
) -> Result<Vec<OhosPermissionReason>> {
    let reasons = resolve_permission_reason_map(config)?;
    let permissions = ohos_request_permissions(config)?;
    Ok(permissions
        .into_iter()
        .map(|name| OhosPermissionReason {
            name: permission_reason_resource_name(&name),
            value: permission_reason_value(&name, &reasons, app_name),
        })
        .collect())
}

/// Resolves and validates the notification tap URL scheme.
pub(crate) fn ohos_notification_scheme(config: &DioxusConfig) -> Result<String> {
    let Some(raw) = config.ohos.notification_scheme.as_deref() else {
        return Ok(DEFAULT_NOTIFICATION_SCHEME.to_string());
    };
    let scheme = raw.trim();
    let mut chars = scheme.chars();
    let valid_start = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let valid_rest = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid_start || !valid_rest {
        bail!(
            "invalid [ohos] notification_scheme '{raw}': expected an RFC 3986 scheme starting with an ASCII letter and containing only letters, digits, '+', '-' or '.'"
        );
    }
    Ok(scheme.to_string())
}

/// Resolves the OHOS application display name.
///
/// Precedence: `[ohos] app_name` → `[application] name` → `bundled_app_name`.
/// Configured values are trimmed and must be non-empty without control
/// characters; errors name the offending field.
pub(crate) fn ohos_app_name(config: &DioxusConfig, bundled_app_name: &str) -> Result<String> {
    if let Some(raw) = config.ohos.app_name.as_deref() {
        return validate_ohos_metadata_value("ohos.app_name", raw);
    }
    if let Some(raw) = config.application.name.as_deref() {
        return validate_ohos_metadata_value("application.name", raw);
    }
    Ok(bundled_app_name.to_string())
}

/// Resolves the OHOS version name.
///
/// Precedence: `[ohos] version_name` → `[bundle] version` → `crate_version`.
/// Configured values are trimmed and must be non-empty without control
/// characters; errors name the offending field.
pub(crate) fn ohos_version_name(config: &DioxusConfig, crate_version: &str) -> Result<String> {
    if let Some(raw) = config.ohos.version_name.as_deref() {
        return validate_ohos_metadata_value("ohos.version_name", raw);
    }
    if let Some(raw) = config.bundle.version.as_deref() {
        return validate_ohos_metadata_value("bundle.version", raw);
    }
    Ok(crate_version.to_string())
}

/// Resolves the OHOS application icon source path.
///
/// Precedence: `[ohos] icon` → the first `[bundle] icon` entry. Relative paths
/// are resolved against `crate_dir`; absolute paths are preserved. Configured
/// values are trimmed and must be non-empty without control characters. PNG
/// validation happens when the icon is written.
pub(crate) fn ohos_icon_source(
    config: &DioxusConfig,
    crate_dir: &Path,
) -> Result<Option<PathBuf>> {
    let (field, raw) = if let Some(raw) = config.ohos.icon.as_deref() {
        ("ohos.icon", raw)
    } else if let Some(raw) = config.bundle.icon.as_ref().and_then(|icons| icons.first()) {
        ("bundle.icon", raw.as_str())
    } else {
        return Ok(None);
    };
    let value = validate_ohos_metadata_value(field, raw)?;
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(Some(path))
    } else {
        Ok(Some(crate_dir.join(path)))
    }
}

fn validate_ohos_metadata_value(field: &str, raw: &str) -> Result<String> {
    let value = raw.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        bail!(
            "invalid {field}: value must be non-empty and contain no control characters"
        );
    }
    Ok(value.to_string())
}

/// Resolves the OHOS shared library name, defaulting to the executable name
/// with `-` replaced by `_`.
pub(crate) fn resolve_ohos_lib_name(
    configured: Option<&str>,
    executable_name: &str,
) -> Result<String> {
    let name = match configured {
        Some(value) => value.trim().to_string(),
        None => executable_name.replace('-', "_"),
    };
    validate_ohos_lib_name(&name)?;
    Ok(name)
}

/// Validates an OHOS shared library name.
pub(crate) fn validate_ohos_lib_name(name: &str) -> Result<()> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".so") {
        bail!("invalid [ohos] lib_name '{name}': must not end with '.so'");
    }
    let mut chars = name.chars();
    let valid = match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    };
    if !valid {
        bail!(
            "invalid [ohos] lib_name '{name}': must be non-empty, start with an ASCII letter and contain only ASCII letters, digits or '_'"
        );
    }
    if lower.starts_with("lib") {
        bail!(
            "invalid [ohos] lib_name '{name}': must not start with 'lib' (the generated library is prefixed with lib automatically)"
        );
    }
    Ok(())
}

/// Resolves the ordered, deduplicated list of deep-link URL schemes.
///
/// `[deep_links] schemes` come first, followed by `[ohos] url_schemes`. Values
/// are compared case-insensitively while the first spelling is preserved.
pub(crate) fn ohos_url_schemes(config: &DioxusConfig) -> Result<Vec<String>> {
    let mut schemes = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for raw in config
        .deep_links
        .schemes
        .iter()
        .chain(config.ohos.url_schemes.iter())
    {
        let scheme = raw.trim();
        validate_url_scheme(scheme)?;
        if seen.insert(scheme.to_ascii_lowercase()) {
            schemes.push(scheme.to_string());
        }
    }

    Ok(schemes)
}

/// Resolves the ordered browsable `skills` items rendered into `module.json5`.
///
/// Scheme entries come from [`ohos_url_schemes`]. Each `[deep_links] hosts`
/// entry produces an `https` skill containing its configured paths as
/// `path`/`pathStartWith` URIs.
pub(crate) fn ohos_deep_link_skills(config: &DioxusConfig) -> Result<Vec<OhosSkill>> {
    let mut skills = Vec::new();
    for scheme in ohos_url_schemes(config)? {
        skills.push(OhosSkill {
            uris: vec![OhosUri {
                scheme,
                host: None,
                path: None,
                path_start_with: None,
            }],
        });
    }

    let mut paths = Vec::new();
    for raw in &config.deep_links.paths {
        let path = raw.trim();
        validate_deep_link_path(path)?;
        paths.push(path.to_string());
    }

    let mut seen_hosts: HashSet<String> = HashSet::new();
    for raw in &config.deep_links.hosts {
        let host = raw.trim();
        validate_deep_link_host(host)?;
        if !seen_hosts.insert(host.to_string()) {
            continue;
        }

        let mut uris = Vec::new();
        let mut seen_uris: HashSet<(String, String)> = HashSet::new();
        if paths.is_empty() {
            uris.push(OhosUri {
                scheme: "https".to_string(),
                host: Some(host.to_string()),
                path: None,
                path_start_with: None,
            });
        } else {
            for path in &paths {
                let (kind, value, uri) = if let Some(prefix) = path.strip_suffix('*') {
                    (
                        "path_start_with".to_string(),
                        prefix.to_string(),
                        OhosUri {
                            scheme: "https".to_string(),
                            host: Some(host.to_string()),
                            path: None,
                            path_start_with: Some(prefix.to_string()),
                        },
                    )
                } else {
                    (
                        "path".to_string(),
                        path.clone(),
                        OhosUri {
                            scheme: "https".to_string(),
                            host: Some(host.to_string()),
                            path: Some(path.clone()),
                            path_start_with: None,
                        },
                    )
                };
                if seen_uris.insert((kind, value)) {
                    uris.push(uri);
                }
            }
        }
        skills.push(OhosSkill { uris });
    }

    Ok(skills)
}

fn validate_deep_link_host(host: &str) -> Result<()> {
    let rest = host.strip_prefix("*.").unwrap_or(host);
    let valid = !rest.is_empty()
        && !rest.starts_with('.')
        && !rest.ends_with('.')
        && rest.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        });
    if !valid {
        bail!("invalid OHOS deep link host '{host}' in [deep_links] hosts");
    }
    Ok(())
}

fn validate_deep_link_path(path: &str) -> Result<()> {
    let valid = path.starts_with('/')
        && !path
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\''));
    if !valid {
        bail!("invalid OHOS deep link path '{path}' in [deep_links] paths");
    }
    Ok(())
}

/// A permission name is valid when it is `ohos.permission.` followed by one or
/// more ASCII uppercase letters, digits, or underscores.
fn validate_permission_name(name: &str) -> Result<()> {
    let Some(suffix) = name.strip_prefix("ohos.permission.") else {
        bail!("invalid OHOS permission name '{name}'");
    };
    if suffix.is_empty()
        || !suffix
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
    {
        bail!("invalid OHOS permission name '{name}'");
    }
    Ok(())
}

/// A scheme starts with an ASCII letter and continues with letters, digits,
/// `+`, `-`, or `.`.
fn validate_url_scheme(scheme: &str) -> Result<()> {
    let mut chars = scheme.chars();
    let valid_start = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let valid_rest = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid_start || !valid_rest {
        bail!("invalid OHOS URL scheme '{scheme}'");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE_TEMPLATE: &str =
        include_str!("../../assets/ohos/gen/entry/src/main/module.json5.hbs");

    #[derive(serde::Serialize)]
    struct HbsData {
        request_permissions: Vec<OhosPermissionEntry>,
        deep_link_skills: Vec<OhosSkill>,
        ohos_background_modes: Vec<String>,
    }

    #[derive(serde::Serialize)]
    struct StringHbsData {
        description: String,
        app_name: String,
        permission_reasons: Vec<OhosPermissionReason>,
    }

    fn entries_from_names(names: Vec<String>) -> Vec<OhosPermissionEntry> {
        names
            .into_iter()
            .map(|name| OhosPermissionEntry {
                reason_resource: permission_reason_resource_name(&name),
                name,
            })
            .collect()
    }

    fn render_with_modes(
        request_permissions: Vec<OhosPermissionEntry>,
        deep_link_skills: Vec<OhosSkill>,
        ohos_background_modes: Vec<String>,
    ) -> String {
        let hbs = handlebars::Handlebars::new();
        hbs.render_template(
            MODULE_TEMPLATE,
            &HbsData {
                request_permissions,
                deep_link_skills,
                ohos_background_modes,
            },
        )
        .expect("render module.json5")
    }

    fn render(request_permissions: Vec<String>, deep_link_skills: Vec<OhosSkill>) -> String {
        render_with_modes(
            entries_from_names(request_permissions),
            deep_link_skills,
            Vec::new(),
        )
    }

    fn config_with_ohos_and_deep_links(
        permissions: &[&str],
        schemes: &[&str],
        hosts: &[&str],
        paths: &[&str],
    ) -> DioxusConfig {
        let mut config = config_with_permissions(permissions);
        config.deep_links.schemes = schemes.iter().map(|value| value.to_string()).collect();
        config.deep_links.hosts = hosts.iter().map(|value| value.to_string()).collect();
        config.deep_links.paths = paths.iter().map(|value| value.to_string()).collect();
        config
    }

    fn render_skills(config: &DioxusConfig) -> String {
        let skills = ohos_deep_link_skills(config).expect("resolve deep link skills");
        render(Vec::new(), skills)
    }

    fn config_with_permissions(permissions: &[&str]) -> DioxusConfig {
        let mut config = DioxusConfig::default();
        config.ohos.permissions = permissions.iter().map(|p| p.to_string()).collect();
        config
    }

    fn config_with_unified_permissions() -> DioxusConfig {
        use crate::config::{
            LocationPermission, LocationPrecision, SimplePermission, StorageAccess,
            StoragePermission,
        };

        let mut config = DioxusConfig::default();
        config.permissions.location = Some(LocationPermission {
            precision: LocationPrecision::Fine,
            description: "loc".to_string(),
        });
        config.permissions.camera = Some(SimplePermission {
            description: "cam".to_string(),
        });
        config.permissions.photos = Some(StoragePermission {
            access: StorageAccess::ReadWrite,
            description: "photos".to_string(),
        });
        config.ohos.permissions = vec![
            "ohos.permission.CAMERA".to_string(),
            "ohos.permission.READ_PASTEBOARD".to_string(),
        ];
        config
    }

    /// UT: unified permissions map to OHOS names after INTERNET and the
    /// default permissions, before explicit OHOS permissions, with duplicates
    /// removed in order.
    #[test]
    fn ohos_request_permissions_maps_unified_permissions() {
        let permissions = ohos_request_permissions(&config_with_unified_permissions()).unwrap();
        assert_eq!(
            permissions,
            vec![
                "ohos.permission.INTERNET",
                "ohos.permission.PRINT",
                "ohos.permission.WINDOW_TOPMOST",
                "ohos.permission.LOCATION",
                "ohos.permission.APPROXIMATELY_LOCATION",
                "ohos.permission.CAMERA",
                "ohos.permission.READ_IMAGEVIDEO",
                "ohos.permission.WRITE_IMAGEVIDEO",
                "ohos.permission.READ_PASTEBOARD",
            ]
        );
    }

    /// UT: default permissions always include INTERNET, PRINT and WINDOW_TOPMOST.
    #[test]
    fn ohos_default_permissions_include_print_and_topmost() {
        let permissions = ohos_request_permissions(&DioxusConfig::default())
            .expect("default permissions");
        assert_eq!(
            permissions,
            vec![
                "ohos.permission.INTERNET".to_string(),
                "ohos.permission.PRINT".to_string(),
                "ohos.permission.WINDOW_TOPMOST".to_string(),
            ]
        );
        assert_eq!(PRINT_PERMISSION, "ohos.permission.PRINT");
        assert_eq!(WINDOW_TOPMOST_PERMISSION, "ohos.permission.WINDOW_TOPMOST");
    }

    /// UT: print/topmost reasons default to the app sentence and can be
    /// overridden through `[ohos.permission_reasons]`.
    #[test]
    fn ohos_permission_reason_overrides_print_and_topmost() {
        let config = DioxusConfig::default();
        let reasons = ohos_permission_reasons(&config, "Demo").expect("default reasons");
        for name in [
            "permission_reason_ohos_permission_internet",
            "permission_reason_ohos_permission_print",
            "permission_reason_ohos_permission_window_topmost",
        ] {
            let reason = reasons
                .iter()
                .find(|reason| reason.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(reason.value, "Demo needs this permission to run", "{name}");
        }

        let mut config = DioxusConfig::default();
        config
            .ohos
            .permission_reasons
            .insert("ohos.permission.PRINT".to_string(), "Print needed".to_string());
        config.ohos.permission_reasons.insert(
            "ohos.permission.WINDOW_TOPMOST".to_string(),
            "Keep on top".to_string(),
        );
        let reasons = ohos_permission_reasons(&config, "Demo").expect("overridden reasons");
        let value = |name: &str| {
            reasons
                .iter()
                .find(|reason| reason.name == name)
                .unwrap_or_else(|| panic!("missing {name}"))
                .value
                .as_str()
        };
        assert_eq!(value("permission_reason_ohos_permission_print"), "Print needed");
        assert_eq!(
            value("permission_reason_ohos_permission_window_topmost"),
            "Keep on top"
        );
    }

    /// UT: every rendered permission uses `usedScene.when = "inuse"`.
    #[test]
    fn module_json_permission_used_scene_is_inuse() {
        let permissions = ohos_request_permissions(&config_with_permissions(&[
            "ohos.permission.CAMERA",
        ]))
        .expect("permissions");
        let rendered = render(permissions, Vec::new());
        let value: serde_json::Value =
            serde_json5::from_str(&rendered).expect("valid json5");
        let requested = value["module"]["requestPermissions"]
            .as_array()
            .expect("requestPermissions array");
        assert_eq!(requested.len(), 4, "{rendered}");
        for entry in requested {
            let when = entry["usedScene"]["when"].as_str();
            assert_eq!(when, Some("inuse"), "{entry}");
        }
    }

    /// UT: `[ohos] background_modes` accepts the nine allowed values and
    /// rejects unknown, wrong-case or empty values with the offending input.
    #[test]
    fn ohos_background_modes_validates_enum_values() {
        for mode in [
            "dataTransfer",
            "audioPlayback",
            "audioRecording",
            "location",
            "bluetoothInteraction",
            "multiDeviceConnection",
            "wifiInteraction",
            "voip",
            "taskKeeping",
        ] {
            let mut config = DioxusConfig::default();
            config.ohos.background_modes = vec![mode.to_string()];
            assert_eq!(
                ohos_background_modes(&config).expect("allowed mode"),
                vec![mode.to_string()],
                "mode {mode} must be accepted"
            );
        }

        for invalid in ["Location", "audio", "task-keeping", ""] {
            let mut config = DioxusConfig::default();
            config.ohos.background_modes = vec![invalid.to_string()];
            let error = ohos_background_modes(&config)
                .expect_err("invalid background mode must be rejected")
                .to_string();
            assert!(
                error.contains(&format!("'{invalid}'")),
                "error must name the invalid value: {error}"
            );
            assert!(
                error.contains("dataTransfer"),
                "error must list the allowed values: {error}"
            );
        }

        let mut config = DioxusConfig::default();
        config.ohos.background_modes = vec!["location".to_string(), " location ".to_string()];
        assert_eq!(
            ohos_background_modes(&config).expect("trimmed duplicate"),
            vec!["location".to_string()]
        );
    }

    /// UT: active background modes inject KEEP_BACKGROUND_RUNNING in order and
    /// render `backgroundModes`; an empty list does neither.
    #[test]
    fn ohos_background_modes_adds_permission_and_template() {
        let mut config = DioxusConfig::default();
        config.background.location = true;
        config.ohos.background_modes = vec!["audioPlayback".to_string()];
        config.ohos.permissions = vec!["ohos.permission.CAMERA".to_string()];

        let modes = ohos_background_modes(&config).expect("modes");
        assert_eq!(modes, vec!["location", "audioPlayback"]);

        let permissions = ohos_request_permissions(&config).expect("permissions");
        assert_eq!(
            permissions,
            vec![
                INTERNET_PERMISSION,
                PRINT_PERMISSION,
                WINDOW_TOPMOST_PERMISSION,
                KEEP_BACKGROUND_RUNNING_PERMISSION,
                "ohos.permission.CAMERA",
            ]
        );

        let rendered = render_with_modes(
            entries_from_names(permissions.clone()),
            Vec::new(),
            modes.clone(),
        );
        assert!(
            rendered.contains(r#""backgroundModes": ["location","audioPlayback"],"#),
            "{rendered}"
        );
        assert!(
            rendered.contains("ohos.permission.KEEP_BACKGROUND_RUNNING"),
            "{rendered}"
        );

        let mut empty_config = DioxusConfig::default();
        empty_config.ohos.permissions = vec!["ohos.permission.CAMERA".to_string()];
        let empty_modes = ohos_background_modes(&empty_config).expect("no modes");
        assert!(empty_modes.is_empty());
        let permissions = ohos_request_permissions(&empty_config).expect("permissions");
        assert_eq!(
            permissions,
            vec![
                INTERNET_PERMISSION,
                PRINT_PERMISSION,
                WINDOW_TOPMOST_PERMISSION,
                "ohos.permission.CAMERA"
            ],
            "empty modes must not inject KEEP_BACKGROUND_RUNNING"
        );
        let rendered = render_with_modes(entries_from_names(permissions), Vec::new(), empty_modes);
        assert!(
            !rendered.contains("backgroundModes"),
            "empty modes must not render backgroundModes: {rendered}"
        );

        let mut dedup_config = DioxusConfig::default();
        dedup_config.ohos.background_modes = vec!["location".to_string()];
        dedup_config.ohos.permissions = vec![KEEP_BACKGROUND_RUNNING_PERMISSION.to_string()];
        let permissions = ohos_request_permissions(&dedup_config).expect("permissions");
        assert_eq!(
            permissions,
            vec![
                INTERNET_PERMISSION,
                PRINT_PERMISSION,
                WINDOW_TOPMOST_PERMISSION,
                KEEP_BACKGROUND_RUNNING_PERMISSION
            ],
            "explicit KEEP_BACKGROUND_RUNNING stays deduplicated"
        );

        let default_config = DioxusConfig::default();
        let permissions = ohos_request_permissions(&default_config).expect("default permissions");
        assert_eq!(
            permissions,
            vec![
                INTERNET_PERMISSION,
                PRINT_PERMISSION,
                WINDOW_TOPMOST_PERMISSION
            ]
        );
        let rendered = render_with_modes(entries_from_names(permissions), Vec::new(), Vec::new());
        assert!(!rendered.contains("backgroundModes"), "{rendered}");
        assert!(!rendered.contains("KEEP_BACKGROUND_RUNNING"), "{rendered}");
    }

    /// UT: rendered module.json5 declares each mapped permission exactly once.
    #[test]
    fn module_template_renders_mapped_permissions_once() {
        let permissions = ohos_request_permissions(&config_with_unified_permissions()).unwrap();
        let rendered = render(permissions, Vec::new());
        let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
        let requested = value["module"]["requestPermissions"]
            .as_array()
            .expect("requestPermissions array");
        let names: Vec<&str> = requested
            .iter()
            .filter_map(|entry| entry.get("name").and_then(|name| name.as_str()))
            .collect();
        for name in [
            "ohos.permission.INTERNET",
            "ohos.permission.LOCATION",
            "ohos.permission.APPROXIMATELY_LOCATION",
            "ohos.permission.CAMERA",
            "ohos.permission.READ_IMAGEVIDEO",
            "ohos.permission.WRITE_IMAGEVIDEO",
            "ohos.permission.READ_PASTEBOARD",
        ] {
            assert_eq!(
                names.iter().filter(|value| **value == name).count(),
                1,
                "{name} must be declared once: {names:?}"
            );
            assert_eq!(
                rendered.matches(name).count(),
                1,
                "{name} must render once in {rendered}"
            );
        }
    }

    /// UT: valid hosts (including wildcard and localhost) are accepted and
    /// invalid label shapes are rejected with the offending host.
    #[test]
    fn deep_link_host_rejects_invalid() {
        for host in [
            "example.com",
            "*.example.com",
            "a-b.example.com",
            "localhost",
            "127.0.0.1",
        ] {
            let config = config_with_ohos_and_deep_links(&[], &[], &[host], &[]);
            assert!(
                ohos_deep_link_skills(&config).is_ok(),
                "host {host} must be valid"
            );
        }

        for host in [
            "-bad.com",
            "bad-.com",
            "bad..com",
            ".example.com",
            "example.com.",
            "*.",
            "*..example.com",
            "*.*.example.com",
            "a.-b.com",
            "Example.com",
            "a b.com",
            "_x.com",
        ] {
            let config = config_with_ohos_and_deep_links(&[], &[], &[host], &[]);
            let error = ohos_deep_link_skills(&config)
                .expect_err("invalid host must fail")
                .to_string();
            assert!(error.contains(host), "{host}: {error}");
            assert!(error.contains("[deep_links] hosts"), "{host}: {error}");
        }
    }

    /// UT: a wildcard host renders as an https skill with the wildcard host.
    #[test]
    fn deep_link_wildcard_host_renders_skill() {
        let config = config_with_ohos_and_deep_links(&[], &[], &["*.example.com"], &[]);
        let skills = ohos_deep_link_skills(&config).unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].uris[0].host.as_deref(), Some("*.example.com"));
        let rendered = render(Vec::new(), skills);
        assert!(
            rendered.contains("\"host\": \"*.example.com\""),
            "{rendered}"
        );
        serde_json5::from_str::<serde_json::Value>(&rendered).expect("valid json5");
    }

    #[test]
    fn module_json_requests_internet_once_by_default() {
        let permissions = ohos_request_permissions(&DioxusConfig::default()).unwrap();
        assert_eq!(
            permissions,
            vec![
                INTERNET_PERMISSION.to_string(),
                PRINT_PERMISSION.to_string(),
                WINDOW_TOPMOST_PERMISSION.to_string(),
            ]
        );

        let rendered = render(permissions, Vec::new());
        for name in [INTERNET_PERMISSION, PRINT_PERMISSION, WINDOW_TOPMOST_PERMISSION] {
            assert_eq!(rendered.matches(name).count(), 1, "{name} in {rendered}");
        }
        serde_json::from_str::<serde_json::Value>(&rendered).expect("valid JSON");
    }

    #[test]
    fn valid_ohos_permission_names_pass() {
        let config = config_with_permissions(&[
            "ohos.permission.CAMERA",
            "ohos.permission.MICROPHONE",
            "ohos.permission.GET_FILE_ICON",
            "ohos.permission.READ_PASTEBOARD",
        ]);
        let permissions = ohos_request_permissions(&config).unwrap();
        let rendered = render(permissions, Vec::new());
        for name in [
            "ohos.permission.CAMERA",
            "ohos.permission.MICROPHONE",
            "ohos.permission.GET_FILE_ICON",
            "ohos.permission.READ_PASTEBOARD",
        ] {
            assert!(rendered.contains(name), "missing {name} in {rendered}");
        }
    }

    #[test]
    fn ohos_permissions_are_deduplicated() {
        let config = config_with_permissions(&[
            "ohos.permission.READ_PASTEBOARD",
            "ohos.permission.PRINT",
            "ohos.permission.INTERNET",
            "ohos.permission.PRINT",
            "ohos.permission.READ_PASTEBOARD",
        ]);
        assert_eq!(
            ohos_request_permissions(&config).unwrap(),
            vec![
                "ohos.permission.INTERNET".to_string(),
                "ohos.permission.PRINT".to_string(),
                "ohos.permission.WINDOW_TOPMOST".to_string(),
                "ohos.permission.READ_PASTEBOARD".to_string(),
            ]
        );
    }

    #[test]
    fn invalid_ohos_permission_name_fails() {
        for name in [
            "camera",
            "ohos.permission.",
            "ohos.permission.read_pasteboard",
            "ohos.permission.BAD-NAME",
        ] {
            let config = config_with_permissions(&[name]);
            let error = ohos_request_permissions(&config).unwrap_err().to_string();
            assert!(
                error.contains("invalid OHOS permission name"),
                "{name}: {error}"
            );
        }
    }

    #[test]
    fn module_json_declares_configured_url_schemes() {
        let mut config = DioxusConfig::default();
        config.ohos.url_schemes = vec!["myapp".to_string()];
        let schemes = ohos_url_schemes(&config).unwrap();
        assert_eq!(schemes, vec!["myapp".to_string()]);

        let rendered = render_skills(&config);
        assert!(rendered.contains(r#""scheme": "myapp""#), "{rendered}");
        assert!(
            rendered.contains("ohos.want.action.viewData"),
            "missing viewData action in {rendered}"
        );
        serde_json::from_str::<serde_json::Value>(&rendered).expect("valid JSON");
    }

    #[test]
    fn valid_ohos_url_schemes_pass() {
        for scheme in ["a", "app1", "com.example.my-app", "my+app"] {
            let mut config = DioxusConfig::default();
            config.ohos.url_schemes = vec![scheme.to_string()];
            assert_eq!(
                ohos_url_schemes(&config).unwrap(),
                vec![scheme.to_string()],
                "{scheme}"
            );
        }
    }

    #[test]
    fn ohos_url_schemes_are_deduplicated() {
        let mut config = DioxusConfig::default();
        config.deep_links.schemes = vec!["myapp".to_string(), "other".to_string()];
        config.ohos.url_schemes = vec!["myapp".to_string()];
        assert_eq!(
            ohos_url_schemes(&config).unwrap(),
            vec!["myapp".to_string(), "other".to_string()]
        );
    }

    #[test]
    fn invalid_ohos_url_scheme_fails() {
        for scheme in ["", "1app", "-app", "com.example app", "app:"] {
            let mut config = DioxusConfig::default();
            config.ohos.url_schemes = vec![scheme.to_string()];
            let error = ohos_url_schemes(&config).unwrap_err().to_string();
            assert!(
                error.contains("invalid OHOS URL scheme"),
                "{scheme}: {error}"
            );
        }
    }

    /// UT: hosts and paths render `https` browsable URIs with path patterns.
    #[test]
    fn deep_link_hosts_and_paths_render_uris() {
        let config = config_with_ohos_and_deep_links(
            &[],
            &["myapp"],
            &["example.com"],
            &["/app/*", "/share"],
        );
        let skills = ohos_deep_link_skills(&config).unwrap();
        let host_skill = skills
            .iter()
            .find(|skill| skill.uris.iter().any(|uri| uri.host.is_some()))
            .expect("host skill");
        assert_eq!(host_skill.uris.len(), 2);
        let start_with = &host_skill.uris[0];
        assert_eq!(start_with.scheme, "https");
        assert_eq!(start_with.host.as_deref(), Some("example.com"));
        assert_eq!(start_with.path, None);
        assert_eq!(start_with.path_start_with.as_deref(), Some("/app/"));
        let exact = &host_skill.uris[1];
        assert_eq!(exact.path.as_deref(), Some("/share"));
        assert_eq!(exact.path_start_with, None);

        let rendered = render(Vec::new(), skills);
        let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
        let skills_json = value["module"]["abilities"][0]["skills"]
            .as_array()
            .expect("skills array");
        let uris: Vec<&serde_json::Value> = skills_json
            .iter()
            .filter_map(|skill| skill.get("uris"))
            .flat_map(|uris| uris.as_array().expect("uris array").iter())
            .collect();
        assert!(uris.iter().any(|uri| *uri
            == &serde_json::json!({
                "scheme": "https",
                "host": "example.com",
                "pathStartWith": "/app/",
            })));
        assert!(uris.iter().any(|uri| *uri
            == &serde_json::json!({
                "scheme": "https",
                "host": "example.com",
                "path": "/share",
            })));
    }

    /// UT: hosts without paths render a host-only URI and no path keys.
    #[test]
    fn deep_link_host_only_renders_host_without_path() {
        let config = config_with_ohos_and_deep_links(&[], &[], &["example.com"], &[]);
        let skills = ohos_deep_link_skills(&config).unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].uris.len(), 1);
        let uri = &skills[0].uris[0];
        assert_eq!(uri.scheme, "https");
        assert_eq!(uri.host.as_deref(), Some("example.com"));
        assert_eq!(uri.path, None);
        assert_eq!(uri.path_start_with, None);

        let rendered = render(Vec::new(), skills);
        assert!(rendered.contains("\"host\": \"example.com\""), "{rendered}");
        assert!(!rendered.contains("pathStartWith"), "{rendered}");
        assert!(!rendered.contains("\"path\""), "{rendered}");
        serde_json5::from_str::<serde_json::Value>(&rendered).expect("valid json5");
    }

    /// UT: invalid hosts and paths are rejected with the offending value and
    /// field name.
    #[test]
    fn deep_link_invalid_host_or_path_fails_build() {
        let error = ohos_deep_link_skills(&config_with_ohos_and_deep_links(
            &[],
            &[],
            &["bad host/"],
            &[],
        ))
        .expect_err("invalid host must fail")
        .to_string();
        assert!(error.contains("bad host/"), "{error}");
        assert!(error.contains("hosts"), "{error}");

        let error = ohos_deep_link_skills(&config_with_ohos_and_deep_links(
            &[],
            &[],
            &["*.Example.com"],
            &[],
        ))
        .expect_err("uppercase host must fail")
        .to_string();
        assert!(error.contains("hosts"), "{error}");

        let error = ohos_deep_link_skills(&config_with_ohos_and_deep_links(
            &[],
            &[],
            &["example.com"],
            &["no-slash"],
        ))
        .expect_err("path without leading slash must fail")
        .to_string();
        assert!(error.contains("no-slash"), "{error}");
        assert!(error.contains("paths"), "{error}");

        let error = ohos_deep_link_skills(&config_with_ohos_and_deep_links(
            &[],
            &[],
            &["example.com"],
            &["/ok\"x"],
        ))
        .expect_err("quoted path must fail")
        .to_string();
        assert!(error.contains("paths"), "{error}");
    }

    /// UT: permission reason resources are unique per permission and default
    /// to an app-specific sentence.
    #[test]
    fn ohos_permission_reasons_generate_unique_resources() {
        let mut config =
            config_with_permissions(&["ohos.permission.INTERNET", "ohos.permission.CAMERA"]);
        config.ohos.permission_reasons.insert(
            "ohos.permission.CAMERA".to_string(),
            "Camera needed".to_string(),
        );

        let entries = ohos_permission_entries(&config).expect("permission entries");
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].name, "ohos.permission.INTERNET");
        assert_eq!(
            entries[0].reason_resource,
            "permission_reason_ohos_permission_internet"
        );
        assert_eq!(entries[1].name, "ohos.permission.PRINT");
        assert_eq!(entries[2].name, "ohos.permission.WINDOW_TOPMOST");
        assert_eq!(entries[3].name, "ohos.permission.CAMERA");
        assert_eq!(
            entries[3].reason_resource,
            "permission_reason_ohos_permission_camera"
        );

        let reasons = ohos_permission_reasons(&config, "Demo").expect("permission reasons");
        assert_eq!(
            reasons[0].name,
            "permission_reason_ohos_permission_internet"
        );
        assert_eq!(reasons[0].value, "Demo needs this permission to run");
        assert_eq!(
            reasons[3].name,
            "permission_reason_ohos_permission_camera"
        );
        assert_eq!(reasons[3].value, "Camera needed");

        let hbs = handlebars::Handlebars::new();
        let rendered_string = hbs
            .render_template(
                include_str!(
                    "../../assets/ohos/gen/entry/src/main/resources/base/element/string.json.hbs"
                ),
                &StringHbsData {
                    description: "Demo app".to_string(),
                    app_name: "Demo".to_string(),
                    permission_reasons: reasons,
                },
            )
            .expect("render string.json");
        let value: serde_json::Value =
            serde_json5::from_str(&rendered_string).expect("valid string.json");
        let strings = value["string"].as_array().expect("string array");
        for (name, expected) in [
            (
                "permission_reason_ohos_permission_internet",
                "Demo needs this permission to run",
            ),
            ("permission_reason_ohos_permission_camera", "Camera needed"),
        ] {
            let found = strings
                .iter()
                .find(|entry| entry.get("name").and_then(|n| n.as_str()) == Some(name))
                .unwrap_or_else(|| panic!("missing {name} in {rendered_string}"));
            assert_eq!(found["value"].as_str(), Some(expected));
        }

        let rendered_module = render_with_modes(entries, Vec::new(), Vec::new());
        let module: serde_json::Value =
            serde_json5::from_str(&rendered_module).expect("valid module.json5");
        let requested = module["module"]["requestPermissions"]
            .as_array()
            .expect("requestPermissions array");
        assert_eq!(requested.len(), 4);
        assert_eq!(
            requested[0]["reason"].as_str(),
            Some("$string:permission_reason_ohos_permission_internet")
        );
        assert_eq!(
            requested[3]["reason"].as_str(),
            Some("$string:permission_reason_ohos_permission_camera")
        );
    }

    /// UT: invalid permission reason keys/values fail and unrequested keys are
    /// ignored.
    #[test]
    fn ohos_permission_reasons_rejects_invalid() {
        let mut config = config_with_permissions(&["ohos.permission.CAMERA"]);
        config
            .ohos
            .permission_reasons
            .insert("ohos.permission.CAMERA".to_string(), "   ".to_string());
        let error = ohos_permission_entries(&config)
            .expect_err("empty reason must fail")
            .to_string();
        assert!(error.contains("ohos.permission.CAMERA"), "{error}");

        let mut config = config_with_permissions(&["ohos.permission.CAMERA"]);
        config.ohos.permission_reasons.insert(
            "ohos.permission.CAMERA".to_string(),
            "line\nbreak".to_string(),
        );
        let error = ohos_permission_entries(&config)
            .expect_err("control char reason must fail")
            .to_string();
        assert!(error.contains("ohos.permission.CAMERA"), "{error}");

        let mut config = config_with_permissions(&["ohos.permission.CAMERA"]);
        config
            .ohos
            .permission_reasons
            .insert("bad-name".to_string(), "Reason".to_string());
        let error = ohos_permission_entries(&config)
            .expect_err("invalid key must fail")
            .to_string();
        assert!(error.contains("bad-name"), "{error}");

        let mut config = config_with_permissions(&["ohos.permission.INTERNET"]);
        config.ohos.permission_reasons.insert(
            "ohos.permission.MICROPHONE".to_string(),
            "Mic needed".to_string(),
        );
        let entries = ohos_permission_entries(&config).expect("entries");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "ohos.permission.INTERNET");
        let reasons = ohos_permission_reasons(&config, "Demo").expect("reasons");
        assert_eq!(reasons.len(), 3);
        assert_eq!(
            reasons[0].name,
            "permission_reason_ohos_permission_internet"
        );
    }

    /// UT: permission entries need only the config and document their shape.
    #[test]
    fn ohos_permission_entries_requires_no_app_name() {
        let config = config_with_permissions(&["ohos.permission.INTERNET"]);
        let entries = ohos_permission_entries(&config).expect("permission entries");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "ohos.permission.INTERNET");
        assert_eq!(
            entries[0].reason_resource,
            "permission_reason_ohos_permission_internet"
        );

        let source = include_str!("ohos_manifest.rs").replace("\r\n", "\n");
        let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
        let start = production
            .find("pub(crate) fn ohos_permission_entries(")
            .expect("ohos_permission_entries must exist");
        let signature_end = production[start..]
            .find('{')
            .map(|offset| start + offset)
            .expect("signature end");
        let signature = &production[start..signature_end];
        assert!(!signature.contains("app_name"), "{signature}");
        let doc_end = production[..start].trim_end().len();
        let doc_start = production[..doc_end]
            .rfind("\n\n")
            .map(|index| index + 2)
            .unwrap_or(0);
        let doc = &production[doc_start..doc_end];
        assert!(
            doc.contains("OhosPermissionEntry { name, reason_resource }"),
            "{doc}"
        );
        assert!(!doc.contains("reason string resources"), "{doc}");
    }

    /// UT: notification scheme defaults to `dioxus` and rejects invalid values.
    #[test]
    fn ohos_notification_scheme_defaults_and_validates() {
        let config = DioxusConfig::default();
        assert_eq!(
            ohos_notification_scheme(&config).expect("default scheme"),
            "dioxus"
        );

        let mut config = DioxusConfig::default();
        config.ohos.notification_scheme = Some("my-app".to_string());
        assert_eq!(
            ohos_notification_scheme(&config).expect("configured scheme"),
            "my-app"
        );

        for invalid in ["1bad", "", "a b", "a/b"] {
            let mut config = DioxusConfig::default();
            config.ohos.notification_scheme = Some(invalid.to_string());
            let error = ohos_notification_scheme(&config)
                .expect_err("invalid notification scheme must fail")
                .to_string();
            assert!(error.contains("notification_scheme"), "{invalid}: {error}");
        }

        let entry_ability = include_str!(
            "../../assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs"
        );
        let hbs = handlebars::Handlebars::new();
        #[derive(serde::Serialize)]
        struct EntryAbilityData {
            module_name: String,
            notification_scheme: String,
        }
        let rendered = hbs
            .render_template(
                entry_ability,
                &EntryAbilityData {
                    module_name: "demo".to_string(),
                    notification_scheme: "my-app".to_string(),
                },
            )
            .expect("render EntryAbility.ets");
        assert!(
            rendered.contains("new NotificationPlugin({ scheme: \"my-app\" })"),
            "{rendered}"
        );
    }

    /// UT: app name precedence: [ohos] app_name -> [application] name -> bundled.
    #[test]
    fn ohos_app_name_precedence() {
        let config = DioxusConfig::default();
        assert_eq!(ohos_app_name(&config, "MyApp").expect("bundled fallback"), "MyApp");

        let mut config = DioxusConfig::default();
        config.application.name = Some("Application Name".to_string());
        assert_eq!(
            ohos_app_name(&config, "MyApp").expect("application fallback"),
            "Application Name"
        );

        config.ohos.app_name = Some("  Ohos Name  ".to_string());
        assert_eq!(
            ohos_app_name(&config, "MyApp").expect("ohos override"),
            "Ohos Name"
        );
    }

    /// UT: version name precedence: [ohos] version_name -> [bundle] version -> crate version.
    #[test]
    fn ohos_version_name_precedence() {
        let config = DioxusConfig::default();
        assert_eq!(
            ohos_version_name(&config, "0.1.0").expect("crate fallback"),
            "0.1.0"
        );

        let mut config = DioxusConfig::default();
        config.bundle.version = Some("2.0.0".to_string());
        assert_eq!(
            ohos_version_name(&config, "0.1.0").expect("bundle fallback"),
            "2.0.0"
        );

        config.ohos.version_name = Some(" 3.0.0 ".to_string());
        assert_eq!(
            ohos_version_name(&config, "0.1.0").expect("ohos override"),
            "3.0.0"
        );
    }

    /// UT: icon source prefers [ohos] icon, then the first [bundle] icon; relative paths
    /// resolve against the crate directory and absolute paths are preserved.
    #[test]
    fn ohos_icon_prefers_ohos_then_bundle_first() {
        let crate_dir = Path::new("/crate");
        let mut config = DioxusConfig::default();
        assert_eq!(
            ohos_icon_source(&config, crate_dir).expect("no icon"),
            None
        );

        config.bundle.icon = Some(vec![
            "assets/bundle.png".to_string(),
            "assets/second.png".to_string(),
        ]);
        assert_eq!(
            ohos_icon_source(&config, crate_dir).expect("bundle icon"),
            Some(crate_dir.join("assets/bundle.png"))
        );

        config.ohos.icon = Some("assets/ohos.png".to_string());
        assert_eq!(
            ohos_icon_source(&config, crate_dir).expect("ohos icon"),
            Some(crate_dir.join("assets/ohos.png"))
        );

        let absolute = std::env::temp_dir().join("ohos_icon.png");
        config.ohos.icon = Some(absolute.to_string_lossy().to_string());
        assert_eq!(
            ohos_icon_source(&config, crate_dir).expect("absolute icon"),
            Some(absolute)
        );

        config.ohos.icon = None;
        config.bundle.icon = Some(Vec::new());
        assert_eq!(
            ohos_icon_source(&config, crate_dir).expect("empty bundle icon list"),
            None
        );
    }

    /// UT: blank and control-character metadata is rejected with the field name.
    #[test]
    fn ohos_app_metadata_rejects_blank_and_control_chars() {
        for invalid in ["", "   ", "bad\u{7}name", "line\nbreak"] {
            let mut config = DioxusConfig::default();
            config.ohos.app_name = Some(invalid.to_string());
            let error = ohos_app_name(&config, "MyApp")
                .expect_err("invalid ohos app name")
                .to_string();
            assert!(error.contains("ohos.app_name"), "{invalid:?}: {error}");

            let mut config = DioxusConfig::default();
            config.application.name = Some(invalid.to_string());
            let error = ohos_app_name(&config, "MyApp")
                .expect_err("invalid application name")
                .to_string();
            assert!(error.contains("application.name"), "{invalid:?}: {error}");

            let mut config = DioxusConfig::default();
            config.ohos.version_name = Some(invalid.to_string());
            let error = ohos_version_name(&config, "0.1.0")
                .expect_err("invalid ohos version name")
                .to_string();
            assert!(error.contains("ohos.version_name"), "{invalid:?}: {error}");

            let mut config = DioxusConfig::default();
            config.bundle.version = Some(invalid.to_string());
            let error = ohos_version_name(&config, "0.1.0")
                .expect_err("invalid bundle version")
                .to_string();
            assert!(error.contains("bundle.version"), "{invalid:?}: {error}");
        }

        let mut config = DioxusConfig::default();
        config.ohos.icon = Some("   ".to_string());
        let error = ohos_icon_source(&config, Path::new("crate"))
            .expect_err("blank icon")
            .to_string();
        assert!(error.contains("ohos.icon"), "{error}");

        let mut config = DioxusConfig::default();
        config.ohos.icon = Some("bad\u{7}.png".to_string());
        let error = ohos_icon_source(&config, Path::new("crate"))
            .expect_err("control icon")
            .to_string();
        assert!(error.contains("ohos.icon"), "{error}");

        let mut config = DioxusConfig::default();
        config.bundle.icon = Some(vec!["  ".to_string()]);
        let error = ohos_icon_source(&config, Path::new("crate"))
            .expect_err("blank bundle icon")
            .to_string();
        assert!(error.contains("bundle.icon"), "{error}");
    }

    /// UT: [ohos] settings reject backslashes with the field name.
    #[test]
    fn ohos_setting_rejects_backslash() {
        let mut config = DioxusConfig::default();
        config.ohos.compatible_sdk_version = Some(r"5.0.0(12)\x".to_string());
        let error = ohos_template_settings(&config)
            .expect_err("backslash sdk version must fail")
            .to_string();
        assert!(error.contains("compatible_sdk_version"), "{error}");
        assert!(error.contains("backslash"), "{error}");

        let mut config = DioxusConfig::default();
        config.ohos.runtime_os = Some(r"Harmony\OS".to_string());
        let error = ohos_template_settings(&config)
            .expect_err("backslash runtime must fail")
            .to_string();
        assert!(error.contains("runtime_os"), "{error}");
        assert!(error.contains("backslash"), "{error}");

        let mut config = DioxusConfig::default();
        config.ohos.compatible_sdk_version = Some("5.0.0(12)".to_string());
        config.ohos.runtime_os = Some("HarmonyOS".to_string());
        assert!(ohos_template_settings(&config).is_ok());
    }

    /// Vendored plugin HARs must not declare their own `requestPermissions`;
    /// the entry manifest owns all permissions. `native_ability` carries window
    /// permissions and is intentionally excluded. The check needs the
    /// `DIOXUS_OHOS_ABILITY_SRC` checkout; without it the guard prints and
    /// returns instead of failing.
    #[test]
    fn vendored_plugins_do_not_declare_request_permissions() {
        let Some(source) = std::env::var_os(crate::build::OHOS_ABILITY_SRC_ENV) else {
            eprintln!(
                "skipping vendored_plugins_do_not_declare_request_permissions: \
                 {} is not set",
                crate::build::OHOS_ABILITY_SRC_ENV
            );
            return;
        };
        let source = std::path::PathBuf::from(source);

        let mut checked = 0usize;
        for (relative, package, _, _) in super::super::request::OHOS_ABILITY_PACKAGES {
            if !relative.starts_with("plugins/") {
                continue;
            }
            checked += 1;
            let manifest = source
                .join(relative)
                .join("src")
                .join("main")
                .join("module.json5");
            let contents = std::fs::read_to_string(&manifest).unwrap_or_else(|error| {
                panic!(
                    "failed to read {} for {package}: {error}",
                    manifest.display()
                )
            });
            assert!(
                !contents.contains("requestPermissions"),
                "{package} ({}) declares requestPermissions; the entry manifest must own it",
                manifest.display()
            );
        }
        assert_eq!(checked, 13, "expected 13 vendored plugin HARs");
    }
}
