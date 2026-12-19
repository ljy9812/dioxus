//! Pure helpers for the generated OpenHarmony project: dependency
//! fingerprints, stale artifact cleanup, template rendering, ArkTS lint
//! opt-out and signing profile carry-over.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use handlebars::Handlebars;

use super::ohos_manifest::OhosSkill;
use super::request::{OhosAbilityDep, OhosAbilityModule};

/// Serialized data shared by every OHOS project template.
#[derive(serde::Serialize)]
pub(crate) struct OhosHandlebarsObjects {
    pub(crate) app_name: String,
    pub(crate) bundle_name: String,
    pub(crate) description: String,
    pub(crate) library_name: String,
    pub(crate) module_name: String,
    pub(crate) project_name: String,
    pub(crate) version: String,
    pub(crate) version_code: u64,
    pub(crate) ability_deps: Vec<OhosAbilityDep>,
    pub(crate) ability_modules: Vec<OhosAbilityModule>,
    pub(crate) request_permissions: Vec<String>,
    pub(crate) deep_link_skills: Vec<OhosSkill>,
    pub(crate) signing_configs_json: String,
    pub(crate) signing_config: Option<String>,
    pub(crate) compatible_sdk_version: String,
    pub(crate) runtime_os: String,
}

/// A Handlebars registry that never HTML-escapes project strings.
///
/// The OHOS templates render JSON5 manifests; HTML entities would corrupt
/// descriptions and paths containing `&`, `<`, quotes and similar characters.
pub(crate) fn new_ohos_handlebars() -> Handlebars<'static> {
    let mut hbs = Handlebars::new();
    hbs.register_escape_fn(handlebars::no_escape);
    hbs
}

/// Renders one OHOS template with [`new_ohos_handlebars`].
pub(crate) fn render_ohos_template(template: &str, data: &OhosHandlebarsObjects) -> Result<String> {
    new_ohos_handlebars()
        .render_template(template, data)
        .context("failed to render OHOS template")
}

/// Computes a stable 16-character lowercase hex fingerprint for the given
/// dependency manifests.
///
/// Paths are normalized to `/` separators and sorted lexicographically so the
/// result does not depend on directory enumeration order.
pub(crate) fn ohos_dependency_fingerprint(manifests: &[(PathBuf, String)]) -> String {
    let mut entries: Vec<(String, &str)> = manifests
        .iter()
        .map(|(path, contents)| (path.to_string_lossy().replace('\\', "/"), contents.as_str()))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (relative, contents) in entries {
        hash = fnv1a_update(hash, relative.as_bytes());
        hash = fnv1a_update(hash, b"\n");
        hash = fnv1a_update(hash, contents.as_bytes());
        hash = fnv1a_update(hash, b"\n");
    }
    format!("{hash:016x}")
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Collects the root, entry and vendored `oh-package.json5` manifests.
pub(crate) fn collect_ohos_dependency_manifests(root: &Path) -> Result<Vec<(PathBuf, String)>> {
    let mut manifests = Vec::new();
    for relative in [
        PathBuf::from("oh-package.json5"),
        PathBuf::from("entry").join("oh-package.json5"),
    ] {
        let path = root.join(&relative);
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read OHOS manifest {}", path.display()))?;
        manifests.push((relative, contents));
    }

    let vendor = root.join("vendor");
    if vendor.is_dir() {
        let mut vendor_manifests = Vec::new();
        collect_vendor_manifests(root, &vendor, &mut vendor_manifests)?;
        vendor_manifests.sort_by(|left, right| left.0.cmp(&right.0));
        manifests.extend(vendor_manifests);
    }
    Ok(manifests)
}

fn collect_vendor_manifests(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("failed to read OHOS vendor directory {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| {
            format!(
                "failed to enumerate OHOS vendor directory {}",
                dir.display()
            )
        })?;
    let mut entries = entries;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let path = entry.path();
        let file_type = entry
            .file_type()
            .with_context(|| format!("failed to inspect {}", path.display()))?;
        if file_type.is_dir() {
            collect_vendor_manifests(root, &path, out)?;
        } else if file_type.is_file() && entry.file_name() == "oh-package.json5" {
            let relative = match path.strip_prefix(root) {
                Ok(relative) => relative.to_path_buf(),
                Err(_) => path.clone(),
            };
            let contents = std::fs::read_to_string(&path)
                .with_context(|| format!("failed to read OHOS manifest {}", path.display()))?;
            out.push((relative, contents));
        }
    }
    Ok(())
}

/// Whether `ohpm install` must run again for the given fingerprint state.
pub(crate) fn ohos_install_needed(
    oh_modules_exists: bool,
    installed_fingerprint: Option<&str>,
    current: &str,
) -> bool {
    !oh_modules_exists || installed_fingerprint != Some(current)
}

/// Removes the `ohpm` install outputs and lockfiles before a fresh install.
pub(crate) fn clean_ohos_ohpm_state(root: &Path) -> Result<()> {
    for dir in [
        root.join("oh_modules"),
        root.join("entry").join("oh_modules"),
    ] {
        remove_existing_dir(&dir)?;
    }
    for lock in [
        root.join("oh-package-lock.json5"),
        root.join("entry").join("oh-package-lock.json5"),
    ] {
        remove_existing_file(&lock)?;
    }
    Ok(())
}

/// Removes all native libraries and previous HAP outputs during the first
/// initialization of the build directory for a process.
pub(crate) fn ohos_reset_ohos_build_outputs(root: &Path) -> Result<()> {
    remove_existing_dir(&root.join("entry").join("libs"))?;
    remove_existing_dir(&ohos_outputs_dir(root))?;
    Ok(())
}

/// Removes stale ABI directories, stray files in `entry/libs` and previous HAP
/// outputs before each `hvigorw assembleApp` run, keeping the current ABI.
pub(crate) fn ohos_clean_stale_artifacts(root: &Path, current_abi: &str) -> Result<()> {
    let libs = root.join("entry").join("libs");
    if libs.is_dir() {
        let entries = std::fs::read_dir(&libs)
            .with_context(|| format!("failed to read {}", libs.display()))?;
        for entry in entries {
            let entry = entry.with_context(|| format!("failed to enumerate {}", libs.display()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .with_context(|| format!("failed to inspect {}", path.display()))?;
            if file_type.is_dir() {
                if entry.file_name().to_string_lossy() == current_abi {
                    continue;
                }
                std::fs::remove_dir_all(&path)
                    .with_context(|| format!("failed to remove stale {}", path.display()))?;
            } else {
                std::fs::remove_file(&path)
                    .with_context(|| format!("failed to remove stale {}", path.display()))?;
            }
        }
    }
    remove_existing_dir(&ohos_outputs_dir(root))?;
    Ok(())
}

fn ohos_outputs_dir(root: &Path) -> PathBuf {
    root.join("entry")
        .join("build")
        .join("default")
        .join("outputs")
}

fn remove_existing_dir(path: &Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_dir_all(path)
            .with_context(|| format!("failed to remove {}", path.display()))?;
    }
    Ok(())
}

fn remove_existing_file(path: &Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_file(path)
            .with_context(|| format!("failed to remove {}", path.display()))?;
    }
    Ok(())
}

/// Default 1x1 transparent placeholder PNG.
pub(crate) const PLACEHOLDER_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Writes the default 1x1 transparent placeholder icon unless the destination
/// already holds custom content.
///
/// The default icon is written to `AppScope/resources/base/media/{background,
/// foreground}.png` and the entry media folder. Replacing those files (for
/// example with `background.png` / `foreground.png`) is preserved on later
/// builds; only the placeholder bytes are ever overwritten.
pub(crate) fn write_ohos_placeholder_png(path: &Path) -> Result<()> {
    if let Ok(existing) = std::fs::read(path) {
        if existing != PLACEHOLDER_PNG {
            return Ok(());
        }
    }
    std::fs::write(path, PLACEHOLDER_PNG)
        .with_context(|| format!("failed to write placeholder icon {}", path.display()))
}

/// Adds `Api11ArkTSCheck` to a vendored module's `module.json5`, using
/// structured JSON5 parsing and serialization.
pub(crate) fn skip_arkts_api11_check(module_dir: &Path) -> Result<()> {
    let manifest = module_dir.join("src").join("main").join("module.json5");
    let source = std::fs::read_to_string(&manifest)
        .with_context(|| format!("failed to read {}", manifest.display()))?;
    let mut value: serde_json::Value = serde_json5::from_str(&source)
        .with_context(|| format!("failed to parse {}", manifest.display()))?;

    let Some(module) = value.get_mut("module").and_then(|v| v.as_object_mut()) else {
        bail!("{}: missing `module` object", manifest.display());
    };

    let entry = serde_json::json!({
        "name": "Api11ArkTSCheck",
        "value": "SkipArkTSCheckInApi11",
    });
    match module.get_mut("metadata") {
        None => {
            module.insert(
                "metadata".to_string(),
                serde_json::Value::Array(vec![entry]),
            );
        }
        Some(serde_json::Value::Array(items)) => {
            if items.iter().any(|item| {
                item.get("name").and_then(|name| name.as_str()) == Some("Api11ArkTSCheck")
            }) {
                return Ok(());
            }
            items.push(entry);
        }
        Some(_) => {
            bail!("{}: `module.metadata` must be an array", manifest.display());
        }
    }

    let rendered =
        serde_json::to_string_pretty(&value).context("failed to serialize module.json5")?;
    std::fs::write(&manifest, format!("{rendered}\n"))
        .with_context(|| format!("failed to write {}", manifest.display()))
}

/// Reads DevEco's auto-generated signing configs from an existing
/// `build-profile.json5`.
///
/// Returns the serialized `app.signingConfigs` array and the first config's
/// `name`, or `Ok(None)` when the file or the array is missing/empty. Invalid
/// JSON5, non-array values and a first entry without a non-empty `name` are
/// reported as errors so a stale profile cannot silently produce a broken
/// build.
pub(crate) fn previous_ohos_signing_profile(path: &Path) -> Result<Option<(String, String)>> {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| {
                format!(
                    "failed to read {}; fix or delete build-profile.json5 and rebuild",
                    path.display()
                )
            });
        }
    };
    let value: serde_json::Value = serde_json5::from_str(&source).with_context(|| {
        format!(
            "failed to parse {}; fix or delete build-profile.json5 and rebuild",
            path.display()
        )
    })?;
    let Some(configs) = value.get("app").and_then(|app| app.get("signingConfigs")) else {
        return Ok(None);
    };
    let Some(array) = configs.as_array() else {
        bail!(
            "{}: previous build-profile.json5 signingConfigs must be an array; fix or delete build-profile.json5",
            path.display()
        );
    };
    if array.is_empty() {
        return Ok(None);
    }
    let first_name = array[0]
        .get("name")
        .and_then(|name| name.as_str())
        .filter(|name| !name.is_empty());
    let Some(first_name) = first_name else {
        bail!("previous build-profile.json5 has signingConfigs without a valid first `name`");
    };
    let json =
        serde_json::to_string(configs).context("failed to serialize previous signingConfigs")?;
    Ok(Some((json, first_name.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::ohos_manifest::{
        ohos_template_settings, DEFAULT_OHOS_COMPATIBLE_SDK_VERSION, DEFAULT_OHOS_RUNTIME_OS,
    };
    use crate::DioxusConfig;
    use std::fs;

    const BUILD_PROFILE_TEMPLATE: &str =
        include_str!("../../assets/ohos/gen/build-profile.json5.hbs");

    fn hbs_data() -> OhosHandlebarsObjects {
        OhosHandlebarsObjects {
            app_name: "Demo".to_string(),
            bundle_name: "com.example.demo".to_string(),
            description: "Description".to_string(),
            library_name: "libdemo.so".to_string(),
            module_name: "demo".to_string(),
            project_name: "demo".to_string(),
            version: "0.1.0".to_string(),
            version_code: 100,
            ability_deps: Vec::new(),
            ability_modules: Vec::new(),
            request_permissions: Vec::new(),
            deep_link_skills: Vec::new(),
            signing_configs_json: "[]".to_string(),
            signing_config: None,
            compatible_sdk_version: DEFAULT_OHOS_COMPATIBLE_SDK_VERSION.to_string(),
            runtime_os: DEFAULT_OHOS_RUNTIME_OS.to_string(),
        }
    }

    fn render_build_profile(
        signing_configs_json: &str,
        signing_config: Option<&str>,
        compatible_sdk_version: &str,
        runtime_os: &str,
    ) -> String {
        let mut data = hbs_data();
        data.signing_configs_json = signing_configs_json.to_string();
        data.signing_config = signing_config.map(str::to_string);
        data.compatible_sdk_version = compatible_sdk_version.to_string();
        data.runtime_os = runtime_os.to_string();
        render_ohos_template(BUILD_PROFILE_TEMPLATE, &data).expect("render build profile")
    }

    fn write_module_json5(module_dir: &Path, content: &str) -> PathBuf {
        let manifest = module_dir.join("src").join("main").join("module.json5");
        fs::create_dir_all(manifest.parent().expect("manifest parent")).expect("create dirs");
        fs::write(&manifest, content).expect("write module.json5");
        manifest
    }

    fn write_file(path: &Path, contents: &[u8]) {
        fs::create_dir_all(path.parent().expect("file parent")).expect("create dirs");
        fs::write(path, contents).expect("write fixture");
    }

    /// UT: install is skipped only when oh_modules exists with the same
    /// fingerprint.
    #[test]
    fn ohos_install_needed_false_when_fingerprint_matches() {
        assert!(!ohos_install_needed(true, Some("abc"), "abc"));
        assert!(ohos_install_needed(true, Some("old"), "abc"));
        assert!(ohos_install_needed(true, None, "abc"));
        assert!(ohos_install_needed(false, Some("abc"), "abc"));
    }

    /// UT: fingerprints are stable, order-independent and include every
    /// vendored manifest.
    #[test]
    fn ohos_dependency_fingerprint_is_stable_and_order_independent() {
        let a = (
            PathBuf::from("vendor/a/oh-package.json5"),
            "{\"a\":1}".to_string(),
        );
        let b = (
            PathBuf::from("vendor/b/oh-package.json5"),
            "{\"b\":1}".to_string(),
        );
        let first = ohos_dependency_fingerprint(&[a.clone(), b.clone()]);
        let second = ohos_dependency_fingerprint(&[b.clone(), a.clone()]);
        assert_eq!(first, second);
        assert_eq!(first.len(), 16);
        assert!(first
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

        let changed_b = (b.0.clone(), "{\"b\":2}".to_string());
        assert_ne!(first, ohos_dependency_fingerprint(&[a.clone(), changed_b]));
        let changed_a = (a.0.clone(), "{\"a\":2}".to_string());
        assert_ne!(first, ohos_dependency_fingerprint(&[changed_a, b]));
    }

    /// UT: dependency manifest collection covers root, entry and vendored
    /// manifests recursively and reports unreadable required manifests.
    #[test]
    fn ohos_dependency_manifests_collect_root_entry_and_vendor() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(&root.join("oh-package.json5"), b"{\"root\":true}");
        write_file(
            &root.join("entry").join("oh-package.json5"),
            b"{\"entry\":true}",
        );
        write_file(
            &root.join("vendor").join("a").join("oh-package.json5"),
            b"{\"a\":1}",
        );
        write_file(
            &root
                .join("vendor")
                .join("nested")
                .join("b")
                .join("oh-package.json5"),
            b"{\"b\":1}",
        );

        let manifests = collect_ohos_dependency_manifests(root).expect("collect manifests");
        let paths: Vec<String> = manifests
            .iter()
            .map(|(path, _)| path.to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(
            paths,
            vec![
                "oh-package.json5",
                "entry/oh-package.json5",
                "vendor/a/oh-package.json5",
                "vendor/nested/b/oh-package.json5",
            ]
        );

        let before = ohos_dependency_fingerprint(&manifests);
        write_file(
            &root
                .join("vendor")
                .join("nested")
                .join("b")
                .join("oh-package.json5"),
            b"{\"b\":2}",
        );
        let after = ohos_dependency_fingerprint(
            &collect_ohos_dependency_manifests(root).expect("collect manifests"),
        );
        assert_ne!(before, after);

        fs::remove_file(root.join("entry").join("oh-package.json5")).expect("remove entry");
        let error = collect_ohos_dependency_manifests(root)
            .expect_err("missing entry manifest must fail")
            .to_string();
        assert!(error.contains("oh-package.json5"), "{error}");
    }

    /// UT: a changed fingerprint cleans all ohpm state before reinstalling.
    #[test]
    fn ohos_install_needed_and_clean_removes_state() {
        assert!(ohos_install_needed(true, Some("h1"), "h2"));

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(&root.join("oh_modules").join("pkg").join("a.txt"), b"a");
        write_file(
            &root
                .join("entry")
                .join("oh_modules")
                .join("pkg")
                .join("a.txt"),
            b"a",
        );
        write_file(&root.join("oh-package-lock.json5"), b"{}");
        write_file(&root.join("entry").join("oh-package-lock.json5"), b"{}");

        clean_ohos_ohpm_state(root).expect("clean state");
        assert!(!root.join("oh_modules").exists());
        assert!(!root.join("entry").join("oh_modules").exists());
        assert!(!root.join("oh-package-lock.json5").exists());
        assert!(!root.join("entry").join("oh-package-lock.json5").exists());
        clean_ohos_ohpm_state(root).expect("clean state is idempotent");
    }

    /// UT: stale ABI directories, stray files and old HAP outputs are removed
    /// while the current ABI survives.
    #[test]
    fn ohos_clean_stale_artifacts_keeps_current_abi_and_removes_other_abi_and_outputs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(&root.join("entry/libs/arm64-v8a/keep.so"), b"keep");
        write_file(&root.join("entry/libs/armeabi-v7a/stale.so"), b"stale");
        write_file(&root.join("entry/libs/stray.txt"), b"stray");
        write_file(
            &root.join("entry/build/default/outputs/default/entry-default-signed.hap"),
            b"hap",
        );

        ohos_clean_stale_artifacts(root, "arm64-v8a").expect("clean stale");
        assert!(root.join("entry/libs/arm64-v8a/keep.so").exists());
        assert!(!root.join("entry/libs/armeabi-v7a").exists());
        assert!(!root.join("entry/libs/stray.txt").exists());
        assert!(!root.join("entry/build/default/outputs").exists());
    }

    /// UT: first-build reset removes the whole libs and outputs directories.
    #[test]
    fn ohos_reset_ohos_build_outputs_removes_libs_and_outputs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(&root.join("entry/libs/arm64-v8a/old.so"), b"old");
        write_file(
            &root.join("entry/build/default/outputs/default/entry-default-signed.hap"),
            b"hap",
        );

        ohos_reset_ohos_build_outputs(root).expect("reset outputs");
        assert!(!root.join("entry/libs").exists());
        assert!(!root.join("entry/build/default/outputs").exists());
    }

    /// UT: special characters are rendered verbatim, never HTML-escaped.
    #[test]
    fn ohos_handlebars_does_not_html_escape() {
        let mut data = hbs_data();
        data.app_name = r#"A&B<C>"'"#.to_string();
        data.description = "x&y".to_string();
        let rendered =
            render_ohos_template("{{app_name}} {{description}}", &data).expect("render template");
        assert!(rendered.contains(r#"A&B<C>"'"#), "{rendered}");
        assert!(rendered.contains("x&y"), "{rendered}");
        for escaped in ["&amp;", "&lt;", "&gt;", "&quot;", "&#x27;"] {
            assert!(!rendered.contains(escaped), "{escaped} in {rendered}");
        }
    }

    /// UT: missing metadata gets a single Api11ArkTSCheck entry.
    #[test]
    fn skip_arkts_inserts_metadata_when_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = write_module_json5(dir.path(), r#"{"module":{"name":"x"}}"#);
        skip_arkts_api11_check(dir.path()).expect("insert metadata");
        let source = fs::read_to_string(&manifest).expect("read module.json5");
        assert_eq!(source.matches("\"metadata\"").count(), 1, "{source}");
        let value: serde_json::Value = serde_json5::from_str(&source).expect("valid json5");
        let metadata = value
            .get("module")
            .and_then(|module| module.get("metadata"))
            .and_then(|metadata| metadata.as_array())
            .expect("metadata array");
        assert_eq!(metadata.len(), 1);
        assert_eq!(
            metadata[0].get("name").and_then(|name| name.as_str()),
            Some("Api11ArkTSCheck")
        );
        assert_eq!(
            metadata[0].get("value").and_then(|value| value.as_str()),
            Some("SkipArkTSCheckInApi11")
        );
    }

    /// UT: existing metadata is appended to without duplicating the key.
    #[test]
    fn skip_arkts_appends_without_duplicate_key() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = write_module_json5(
            dir.path(),
            r#"{"module":{"metadata":[{"name":"other","value":"1"}]}}"#,
        );
        skip_arkts_api11_check(dir.path()).expect("append metadata");
        let source = fs::read_to_string(&manifest).expect("read module.json5");
        assert_eq!(source.matches("\"metadata\"").count(), 1, "{source}");
        let value: serde_json::Value = serde_json5::from_str(&source).expect("valid json5");
        let metadata = value
            .get("module")
            .and_then(|module| module.get("metadata"))
            .and_then(|metadata| metadata.as_array())
            .expect("metadata array");
        assert_eq!(metadata.len(), 2);
        assert!(metadata
            .iter()
            .any(|item| item.get("name").and_then(|name| name.as_str()) == Some("other")));
        assert!(metadata.iter().any(|item| {
            item.get("name").and_then(|name| name.as_str()) == Some("Api11ArkTSCheck")
        }));
    }

    /// UT: existing Api11ArkTSCheck is left byte-for-byte untouched.
    #[test]
    fn skip_arkts_is_idempotent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let original = r#"{"module":{"metadata":[{"name":"Api11ArkTSCheck","value":"SkipArkTSCheckInApi11"}]}}"#;
        let manifest = write_module_json5(dir.path(), original);
        skip_arkts_api11_check(dir.path()).expect("already opted out");
        assert_eq!(
            fs::read_to_string(&manifest).expect("read module.json5"),
            original
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = write_module_json5(dir.path(), r#"{"module":{"name":"x"}}"#);
        skip_arkts_api11_check(dir.path()).expect("first patch");
        let first = fs::read_to_string(&manifest).expect("read module.json5");
        skip_arkts_api11_check(dir.path()).expect("second patch");
        assert_eq!(
            fs::read_to_string(&manifest).expect("read module.json5"),
            first
        );
    }

    /// UT: malformed manifests and missing modules report errors containing the
    /// manifest path instead of silently succeeding.
    #[test]
    fn skip_arkts_propagates_invalid_json5_and_missing_module() {
        let dir = tempfile::tempdir().expect("tempdir");
        let manifest = write_module_json5(dir.path(), "{not json5");
        let error = skip_arkts_api11_check(dir.path())
            .expect_err("invalid json5 must fail")
            .to_string();
        assert!(error.contains("module.json5"), "{error}");

        write_module_json5(dir.path(), r#"{"module": 1}"#);
        let error = skip_arkts_api11_check(dir.path())
            .expect_err("non-object module must fail")
            .to_string();
        assert!(
            error.contains(&manifest.to_string_lossy().to_string()),
            "{error}"
        );

        write_module_json5(dir.path(), r#"{"module":{"metadata":"x"}}"#);
        let error = skip_arkts_api11_check(dir.path())
            .expect_err("non-array metadata must fail")
            .to_string();
        assert!(error.contains("metadata"), "{error}");
        assert!(error.contains("module.json5"), "{error}");

        let missing_dir = tempfile::tempdir().expect("tempdir");
        let error = skip_arkts_api11_check(missing_dir.path())
            .expect_err("missing manifest must fail")
            .to_string();
        assert!(error.contains("module.json5"), "{error}");
    }

    /// UT: default build-profile renders the default SDK/runtime and omits any
    /// signingConfig reference.
    #[test]
    fn build_profile_renders_default_sdk_runtime_and_no_signing_config() {
        let settings = ohos_template_settings(&DioxusConfig::default()).expect("default settings");
        assert_eq!(settings.compatible_sdk_version, "5.0.0(12)");
        assert_eq!(settings.runtime_os, "HarmonyOS");

        let rendered = render_build_profile(
            "[]",
            None,
            &settings.compatible_sdk_version,
            &settings.runtime_os,
        );
        assert!(
            rendered.contains("\"compatibleSdkVersion\": \"5.0.0(12)\""),
            "{rendered}"
        );
        assert!(
            rendered.contains("\"runtimeOS\": \"HarmonyOS\""),
            "{rendered}"
        );
        assert!(rendered.contains("\"signingConfigs\": []"), "{rendered}");
        assert!(!rendered.contains("\"signingConfig\":"), "{rendered}");
        let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
        let product = &value["app"]["products"][0];
        assert!(product.get("signingConfig").is_none());
    }

    /// UT: configured SDK/runtime values are rendered and validated.
    #[test]
    fn build_profile_uses_configured_sdk_runtime() {
        let mut config = DioxusConfig::default();
        config.ohos.compatible_sdk_version = Some("5.1.0(13)".to_string());
        config.ohos.runtime_os = Some("OpenHarmony".to_string());
        let settings = ohos_template_settings(&config).expect("configured settings");
        assert_eq!(settings.compatible_sdk_version, "5.1.0(13)");
        assert_eq!(settings.runtime_os, "OpenHarmony");
        let rendered = render_build_profile(
            "[]",
            None,
            &settings.compatible_sdk_version,
            &settings.runtime_os,
        );
        assert!(
            rendered.contains("\"compatibleSdkVersion\": \"5.1.0(13)\""),
            "{rendered}"
        );
        assert!(
            rendered.contains("\"runtimeOS\": \"OpenHarmony\""),
            "{rendered}"
        );

        for field in ["compatible_sdk_version", "runtime_os"] {
            for invalid in ["", " ", "bad\"value", "line\nbreak"] {
                let mut config = DioxusConfig::default();
                match field {
                    "compatible_sdk_version" => {
                        config.ohos.compatible_sdk_version = Some(invalid.to_string())
                    }
                    _ => config.ohos.runtime_os = Some(invalid.to_string()),
                }
                let error = ohos_template_settings(&config)
                    .expect_err("invalid setting must fail")
                    .to_string();
                assert!(error.contains(field), "{field} {invalid:?}: {error}");
            }
        }
    }

    /// UT: previous signing configs are merged and the rendered product
    /// references the first config name; a missing profile references nothing.
    #[test]
    fn build_profile_merges_signing_configs_and_references_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("build-profile.json5");
        fs::write(
            &path,
            r#"{"app":{"signingConfigs":[{"name":"myDebug","type":"HarmonyOS"}]}}"#,
        )
        .expect("write profile");
        let (json, name) = previous_ohos_signing_profile(&path)
            .expect("read previous profile")
            .expect("signing configs present");
        assert_eq!(name, "myDebug");
        let rendered = render_build_profile(
            &json,
            Some(&name),
            DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
            DEFAULT_OHOS_RUNTIME_OS,
        );
        let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
        let configs = value["app"]["signingConfigs"]
            .as_array()
            .expect("signingConfigs array");
        assert_eq!(configs.len(), 1);
        assert_eq!(
            configs[0].get("name").and_then(|name| name.as_str()),
            Some("myDebug")
        );
        assert_eq!(
            value["app"]["products"][0]
                .get("signingConfig")
                .and_then(|name| name.as_str()),
            Some("myDebug")
        );

        let missing = dir.path().join("missing.json5");
        assert!(previous_ohos_signing_profile(&missing)
            .expect("missing profile")
            .is_none());
        let rendered = render_build_profile(
            "[]",
            None,
            DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
            DEFAULT_OHOS_RUNTIME_OS,
        );
        let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
        assert!(value["app"]["products"][0].get("signingConfig").is_none());
    }

    /// UT: previous signing profiles with an invalid first `name`, non-array
    /// signingConfigs or invalid JSON5 are rejected.
    #[test]
    fn previous_signing_profile_rejects_missing_first_name() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("build-profile.json5");
        for content in [
            r#"{"app":{"signingConfigs":[{}]}}"#,
            r#"{"app":{"signingConfigs":[{"name":""}]}}"#,
        ] {
            fs::write(&path, content).expect("write profile");
            let error = previous_ohos_signing_profile(&path)
                .expect_err("missing name must fail")
                .to_string();
            assert!(error.contains("name"), "{error}");
        }

        fs::write(&path, r#"{"app":{"signingConfigs":{}}}"#).expect("write profile");
        assert!(previous_ohos_signing_profile(&path).is_err());

        fs::write(&path, "{not json5").expect("write profile");
        let error = previous_ohos_signing_profile(&path)
            .expect_err("invalid json5 must fail")
            .to_string();
        assert!(error.contains("build-profile.json5"), "{error}");

        fs::write(&path, r#"{"app":{"signingConfigs":[]}}"#).expect("write profile");
        assert!(previous_ohos_signing_profile(&path)
            .expect("empty array")
            .is_none());
    }

    /// UT: generated template assets no longer ship unused C++/test scaffolding.
    #[test]
    fn ohos_templates_drop_unused_cpp_and_ohos_test() {
        let gen = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ohos/gen");
        assert!(!gen.join("entry/src/main/cpp").exists());
        assert!(!gen
            .join("entry/src/main/resources/base/element/float.json")
            .exists());
        let entry_profile = include_str!("../../assets/ohos/gen/entry/build-profile.json5");
        assert!(!entry_profile.contains("ohosTest"));
        let entry_package = include_str!("../../assets/ohos/gen/entry/oh-package.json5.hbs");
        assert!(!entry_package.contains("src/main/cpp"));
        let root_package = include_str!("../../assets/ohos/gen/oh-package.json5.hbs");
        assert!(!root_package.contains("hypium"));
        assert!(!root_package.contains("hamock"));
    }

    /// UT: custom icons survive generation while missing files get the
    /// placeholder PNG.
    #[test]
    fn placeholder_icon_preserves_custom_png() {
        const CUSTOM_BYTES: &[u8] = b"CUSTOM_BYTES";
        let dir = tempfile::tempdir().expect("tempdir");
        let custom = dir.path().join("custom.png");
        fs::write(&custom, CUSTOM_BYTES).expect("write custom icon");
        write_ohos_placeholder_png(&custom).expect("preserve custom");
        assert_eq!(fs::read(&custom).expect("read custom"), CUSTOM_BYTES);

        let missing = dir.path().join("missing.png");
        write_ohos_placeholder_png(&missing).expect("write placeholder");
        let bytes = fs::read(&missing).expect("read placeholder");
        assert!(bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]));
        assert_eq!(bytes, PLACEHOLDER_PNG);

        let existing_placeholder = dir.path().join("placeholder.png");
        fs::write(&existing_placeholder, PLACEHOLDER_PNG).expect("write placeholder");
        write_ohos_placeholder_png(&existing_placeholder).expect("rewrite placeholder");
        assert_eq!(
            fs::read(&existing_placeholder).expect("read placeholder"),
            PLACEHOLDER_PNG
        );
    }
}
