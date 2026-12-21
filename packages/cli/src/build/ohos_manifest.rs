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
/// The result always starts with `ohos.permission.INTERNET`, followed by the
/// unified permissions mapped through [`crate::config::ManifestMapper`], then
/// the explicit `[ohos] permissions`. Each configured permission is trimmed,
/// validated, and appended when not already present.
pub(crate) fn ohos_request_permissions(config: &DioxusConfig) -> Result<Vec<String>> {
    fn push_unique(permissions: &mut Vec<String>, seen: &mut HashSet<String>, name: &str) {
        if seen.insert(name.to_string()) {
            permissions.push(name.to_string());
        }
    }

    let mut permissions = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    push_unique(&mut permissions, &mut seen, INTERNET_PERMISSION);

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
        request_permissions: Vec<String>,
        deep_link_skills: Vec<OhosSkill>,
    }

    fn render(request_permissions: Vec<String>, deep_link_skills: Vec<OhosSkill>) -> String {
        let hbs = handlebars::Handlebars::new();
        hbs.render_template(
            MODULE_TEMPLATE,
            &HbsData {
                request_permissions,
                deep_link_skills,
            },
        )
        .expect("render module.json5")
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

    /// UT: unified permissions map to OHOS names after INTERNET, before
    /// explicit OHOS permissions, with duplicates removed in order.
    #[test]
    fn ohos_request_permissions_maps_unified_permissions() {
        let permissions = ohos_request_permissions(&config_with_unified_permissions()).unwrap();
        assert_eq!(
            permissions,
            vec![
                "ohos.permission.INTERNET",
                "ohos.permission.LOCATION",
                "ohos.permission.APPROXIMATELY_LOCATION",
                "ohos.permission.CAMERA",
                "ohos.permission.READ_IMAGEVIDEO",
                "ohos.permission.WRITE_IMAGEVIDEO",
                "ohos.permission.READ_PASTEBOARD",
            ]
        );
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
