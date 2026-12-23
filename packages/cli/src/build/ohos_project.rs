//! Pure helpers for the generated OpenHarmony project: dependency
//! fingerprints, stale artifact cleanup, template rendering, ArkTS lint
//! opt-out and signing profile carry-over.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use handlebars::Handlebars;

use super::ohos_manifest::{OhosPermissionEntry, OhosPermissionReason, OhosSkill};
use super::request::{OhosAbilityDep, OhosAbilityModule};

/// Serialized data shared by every OHOS project template.
#[derive(serde::Serialize)]
pub(crate) struct OhosHandlebarsObjects {
    pub(crate) app_name: String,
    pub(crate) bundle_name: String,
    pub(crate) description: String,
    pub(crate) module_name: String,
    pub(crate) version: String,
    pub(crate) version_code: u64,
    pub(crate) ability_deps: Vec<OhosAbilityDep>,
    pub(crate) ability_modules: Vec<OhosAbilityModule>,
    pub(crate) request_permissions: Vec<OhosPermissionEntry>,
    pub(crate) permission_reasons: Vec<OhosPermissionReason>,
    pub(crate) ohos_background_modes: Vec<String>,
    pub(crate) notification_scheme: String,
    pub(crate) deep_link_skills: Vec<OhosSkill>,
    pub(crate) signing_configs_json: String,
    pub(crate) signing_config: Option<String>,
    pub(crate) compatible_sdk_version: String,
    pub(crate) runtime_os: String,
}

/// Escapes a string for insertion between double quotes in JSON/JSON5 while
/// leaving non-ASCII and HTML-looking characters untouched.
///
/// Double quotes, backslashes and all control characters are escaped per
/// RFC 8259 so template output is always valid JSON.
pub(crate) fn escape_ohos_json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{0008}' => escaped.push_str("\\b"),
            '\u{000c}' => escaped.push_str("\\f"),
            ch if ch.is_control() => {
                use std::fmt::Write;
                let _ = write!(escaped, "\\u{:04x}", u32::from(ch));
            }
            ch => escaped.push(ch),
        }
    }
    escaped
}

/// A Handlebars registry that JSON-escapes project strings instead of
/// HTML-escaping them.
///
/// The OHOS templates render JSON5 manifests; HTML entities would corrupt
/// descriptions and paths, while raw quotes or newlines would produce invalid
/// JSON.
pub(crate) fn new_ohos_handlebars() -> Handlebars<'static> {
    let mut hbs = Handlebars::new();
    hbs.register_escape_fn(escape_ohos_json_string);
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

/// Directory names skipped when vendoring packages and collecting manifests.
pub(crate) const OHOS_VENDOR_SKIP_DIRS: &[&str] =
    &["oh_modules", "node_modules", "build", ".hvigor"];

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
            let name = entry.file_name();
            if OHOS_VENDOR_SKIP_DIRS.contains(&name.to_string_lossy().as_ref()) {
                continue;
            }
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

/// PNG file signature.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Writes the OHOS application icons to the five generated targets.
///
/// Targets: `AppScope/resources/base/media/{background,foreground}.png` and
/// `entry/src/main/resources/base/media/{background,foreground,startIcon}.png`.
///
/// When `icon` is `Some(path)`:
/// - A valid PNG (starts with the PNG signature) is copied byte-for-byte to
///   all five targets, overwriting any existing content.
/// - A missing/unreadable path or a file that is empty/not a PNG warns and
///   falls back to the placeholder PNG on all targets. This intentionally
///   overwrites any custom PNG already present in the generated directory:
///   the configured icon is the source of truth.
///
/// When `icon` is `None`, each target is handled by
/// [`write_ohos_placeholder_png`], preserving custom content.
pub(crate) fn write_ohos_app_icons_with(
    root: &Path,
    icon: Option<&Path>,
    warn: &mut dyn FnMut(&str),
) -> Result<()> {
    let targets = [
        root.join("AppScope")
            .join("resources")
            .join("base")
            .join("media")
            .join("background.png"),
        root.join("AppScope")
            .join("resources")
            .join("base")
            .join("media")
            .join("foreground.png"),
        root.join("entry")
            .join("src")
            .join("main")
            .join("resources")
            .join("base")
            .join("media")
            .join("background.png"),
        root.join("entry")
            .join("src")
            .join("main")
            .join("resources")
            .join("base")
            .join("media")
            .join("foreground.png"),
        root.join("entry")
            .join("src")
            .join("main")
            .join("resources")
            .join("base")
            .join("media")
            .join("startIcon.png"),
    ];

    if let Some(icon) = icon {
        match std::fs::read(icon) {
            Ok(bytes) if bytes.starts_with(PNG_SIGNATURE) => {
                for target in &targets {
                    std::fs::write(target, &bytes).with_context(|| {
                        format!("failed to write OHOS app icon {}", target.display())
                    })?;
                }
                return Ok(());
            }
            Ok(_) => {
                warn(&format!(
                    "OHOS app icon {} is not a valid PNG; falling back to placeholder",
                    icon.display()
                ));
            }
            Err(_) => {
                warn(&format!(
                    "OHOS app icon {} not found/unreadable; falling back to placeholder",
                    icon.display()
                ));
            }
        }
        // A configured but invalid icon intentionally overwrites existing
        // custom PNGs in the generated directory with the placeholder.
        for target in &targets {
            write_placeholder_png(target)?;
        }
        return Ok(());
    }

    for target in &targets {
        write_ohos_placeholder_png(target)?;
    }
    Ok(())
}

/// Writes the default 1x1 transparent placeholder icon unless the destination
/// already holds custom content.
///
/// A file is written when it is missing (`NotFound`), empty (treated as
/// missing) or its bytes still equal [`PLACEHOLDER_PNG`]. Any other non-empty
/// content is custom and preserved on later builds. IO errors other than
/// `NotFound` are propagated. To replace an icon without configuration,
/// overwrite the target with any non-placeholder bytes (for example a real
/// `background.png` / `foreground.png`), or configure `[ohos] icon` /
/// `[bundle] icon`.
pub(crate) fn write_ohos_placeholder_png(path: &Path) -> Result<()> {
    match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            write_placeholder_png(path)
        }
        Err(error) => Err(error).with_context(|| {
            format!(
                "failed to read OHOS placeholder icon {}",
                path.display()
            )
        }),
        Ok(bytes) if bytes.is_empty() || bytes == PLACEHOLDER_PNG => {
            write_placeholder_png(path)
        }
        Ok(_) => Ok(()),
    }
}

fn write_placeholder_png(path: &Path) -> Result<()> {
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
        bail!(
            "{}: previous build-profile.json5 has signingConfigs without a valid first `name`; fix or delete build-profile.json5",
            path.display()
        );
    };
    let json =
        serde_json::to_string(configs).context("failed to serialize previous signingConfigs")?;
    Ok(Some((json, first_name.to_string())))
}

#[cfg(test)]
mod tests;
