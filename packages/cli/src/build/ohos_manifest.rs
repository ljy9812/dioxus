//! OHOS `module.json5` input resolution: requested permissions and deep-link
//! URL schemes derived from [`DioxusConfig`].
//!
//! The generated ability always declares `ohos.permission.INTERNET`; projects
//! add extra permissions through `[ohos] permissions`. Deep-link schemes from
//! `[deep_links] schemes` and `[ohos] url_schemes` are merged and deduplicated
//! before being rendered as browsable `skills`.
//!
//! Both resolvers are pure and reject invalid names at build time so a bad
//! `Dioxus.toml` fails the build instead of producing a broken manifest.

use std::collections::HashSet;

use anyhow::{bail, Result};

use crate::DioxusConfig;

/// The permission every generated app declares exactly once.
const INTERNET_PERMISSION: &str = "ohos.permission.INTERNET";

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
        || value.chars().any(char::is_control)
    {
        bail!(
            "invalid [ohos] {field}: value must be non-empty and contain no quotes or control characters"
        );
    }
    Ok(value.to_string())
}

/// Resolves the ordered, deduplicated list of `requestPermissions` names.
///
/// The result always starts with `ohos.permission.INTERNET`. Each configured
/// permission is trimmed, validated, and appended when not already present.
pub(crate) fn ohos_request_permissions(config: &DioxusConfig) -> Result<Vec<String>> {
    let mut permissions = vec![INTERNET_PERMISSION.to_string()];
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(INTERNET_PERMISSION.to_string());

    for raw in &config.ohos.permissions {
        let name = raw.trim();
        validate_permission_name(name)?;
        if seen.insert(name.to_string()) {
            permissions.push(name.to_string());
        }
    }

    Ok(permissions)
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
        request_permissions: Vec<String>,
        url_schemes: Vec<String>,
    }

    fn render(request_permissions: Vec<String>, url_schemes: Vec<String>) -> String {
        let hbs = handlebars::Handlebars::new();
        hbs.render_template(
            MODULE_TEMPLATE,
            &HbsData {
                request_permissions,
                url_schemes,
            },
        )
        .expect("render module.json5")
    }

    fn config_with_permissions(permissions: &[&str]) -> DioxusConfig {
        let mut config = DioxusConfig::default();
        config.ohos.permissions = permissions.iter().map(|p| p.to_string()).collect();
        config
    }

    #[test]
    fn module_json_requests_internet_once_by_default() {
        let permissions = ohos_request_permissions(&DioxusConfig::default()).unwrap();
        assert_eq!(permissions, vec![INTERNET_PERMISSION.to_string()]);

        let rendered = render(permissions, Vec::new());
        assert_eq!(rendered.matches("ohos.permission.INTERNET").count(), 1);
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
            "ohos.permission.INTERNET",
            "ohos.permission.READ_PASTEBOARD",
        ]);
        assert_eq!(
            ohos_request_permissions(&config).unwrap(),
            vec![
                "ohos.permission.INTERNET".to_string(),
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

        let rendered = render(Vec::new(), schemes);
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

    /// Vendored plugin HARs must not declare their own `requestPermissions`;
    /// the entry manifest owns all permissions. `native_ability` carries window
    /// permissions and is intentionally excluded. The check needs the
    /// `DIOXUS_OHOS_ABILITY_SRC` checkout; without it the guard prints and
    /// returns instead of failing.
    #[test]
    fn vendored_plugins_do_not_declare_request_permissions() {
        let Some(source) = std::env::var_os("DIOXUS_OHOS_ABILITY_SRC") else {
            eprintln!(
                "skipping vendored_plugins_do_not_declare_request_permissions: \
                 DIOXUS_OHOS_ABILITY_SRC is not set"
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
