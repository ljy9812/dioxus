//! OpenHarmony/HarmonyOS SDK discovery and toolchain helpers.
//!
//! The OHOS target (`*-unknown-linux-ohos`) is built with the LLVM toolchain
//! shipped in the DevEco Studio SDK. We locate the SDK either from the
//! environment (`OHOS_SDK_NATIVE`, `OHOS_NDK_HOME`, `OHOS_SDK_HOME`,
//! `DEVECO_SDK_HOME`) or by autodetecting a default install.

use crate::Result;
use anyhow::Context;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use target_lexicon::{Architecture, Triple};

/// The tools for OpenHarmony (DevEco SDK + native sysroot).
#[derive(Debug, Clone)]
pub(crate) struct OhosTools {
    /// Directory containing `native/` (e.g. `<sdk>/<version>`).
    pub(crate) sdk_root: PathBuf,
    /// The native toolchain directory (`<sdk_root>/native`).
    pub(crate) native_root: PathBuf,
}

pub(crate) fn resolve_ohos_native_root_with(
    env: impl Fn(&str) -> Option<PathBuf>,
    autodetect: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    for name in [
        "OHOS_SDK_NATIVE",
        "OHOS_NDK_HOME",
        "OHOS_SDK_HOME",
        "DEVECO_SDK_HOME",
    ] {
        if let Some(path) = env(name).and_then(|path| resolve_ohos_native_root(&path)) {
            return Some(path);
        }
    }
    autodetect()
}

/// Compatibility SDK directory kept in sync with local `.meat` tooling.
const MEAT_SDK_DIR: &str = ".meat";

/// Parse an `hdc shell param get const.product.cpu.abilist` response into the
/// first recognizable OHOS Rust triple.
pub(crate) fn parse_ohos_abilist_triple(abilist: &str) -> Option<Triple> {
    for token in abilist.split(|c: char| c.is_whitespace() || c == ',') {
        let target = match token.trim() {
            "arm64-v8a" => "aarch64-unknown-linux-ohos",
            "armeabi-v7a" => "armv7-unknown-linux-ohos",
            "x86_64" => "x86_64-unknown-linux-ohos",
            "x86" => "i686-unknown-linux-ohos",
            _ => continue,
        };
        if let Ok(triple) = target.parse() {
            return Some(triple);
        }
    }
    None
}

/// Arguments selecting an `hdc` target serial, empty when no device is given.
pub(crate) fn ohos_hdc_target_args(device: Option<&str>) -> Vec<String> {
    match device.map(str::trim).filter(|serial| !serial.is_empty()) {
        Some(serial) => vec!["-t".to_string(), serial.to_string()],
        None => Vec::new(),
    }
}

fn ohos_abilist_query_args(device: Option<&str>) -> Vec<String> {
    let mut args = ohos_hdc_target_args(device);
    args.extend(
        ["shell", "param", "get", "const.product.cpu.abilist"]
            .into_iter()
            .map(str::to_string),
    );
    args
}

/// Select the explicit triple, then a probed device triple, then the host one.
pub(crate) fn choose_ohos_triple(
    explicit: Option<Triple>,
    probed: Option<Triple>,
    host: impl FnOnce() -> Triple,
) -> Triple {
    explicit.or(probed).unwrap_or_else(host)
}

/// ABI subdirectory of `entry/libs` for the given OHOS triple.
pub(crate) fn ohos_lib_dir(triple: &Triple) -> Result<&'static str> {
    match triple.architecture {
        Architecture::Aarch64(_) => Ok("arm64-v8a"),
        Architecture::Arm(_) => Ok("armeabi-v7a"),
        Architecture::X86_64 => Ok("x86_64"),
        Architecture::X86_32(_) => Ok("x86"),
        _ => anyhow::bail!("Unsupported OpenHarmony architecture: {triple}"),
    }
}

pub(crate) fn get_ohos_tools() -> Option<Arc<OhosTools>> {
    let native_root = resolve_ohos_native_root_with(var_or_debug, autodetect_ohos_native_root)?;

    let sdk_root = native_root.parent()?.to_path_buf();

    Some(Arc::new(OhosTools {
        sdk_root,
        native_root,
    }))
}

/// Return why the OHOS test harness cannot run, or `None` when a complete
/// native toolchain directory is available.
pub(crate) fn ohos_harness_skip_reason_with(
    env: impl Fn(&str) -> Option<PathBuf>,
    autodetect: impl FnOnce() -> Option<PathBuf>,
    is_dir: impl Fn(&Path) -> bool,
) -> Option<&'static str> {
    const REASON: &str = "OHOS SDK toolchain not available; set OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME, or DEVECO_SDK_HOME";

    match resolve_ohos_native_root_with(env, autodetect) {
        Some(root) if is_dir(&root.join("llvm").join("bin")) => None,
        _ => Some(REASON),
    }
}

/// Check whether the current process has a usable OHOS SDK native toolchain.
pub(crate) fn ohos_harness_skip_reason() -> Option<&'static str> {
    ohos_harness_skip_reason_with(var_or_debug, autodetect_ohos_native_root, |path| {
        path.is_dir()
    })
}

impl OhosTools {
    pub(crate) fn llvm_bin(&self) -> PathBuf {
        self.native_root.join("llvm").join("bin")
    }

    pub(crate) fn sysroot(&self) -> PathBuf {
        self.native_root.join("sysroot")
    }

    pub(crate) fn ohos_cc(&self, triple: &Triple) -> PathBuf {
        // The SDK's `<triple>-clang` driver is a POSIX shell script. It cannot be
        // executed on Windows, so use the plain driver and pass `--target` via
        // CFLAGS/CFLAGS_<triple> there.
        if cfg!(windows) {
            return self.llvm_bin().join("clang.exe");
        }

        self.llvm_bin().join(format!("{}-clang", triple))
    }

    pub(crate) fn ohos_cxx(&self, triple: &Triple) -> PathBuf {
        if cfg!(windows) {
            return self.llvm_bin().join("clang++.exe");
        }

        self.llvm_bin().join(format!("{}-clang++", triple))
    }

    /// The linker driver for the target.
    ///
    /// On Unix the SDK's target-prefixed `clang` wrapper bakes in
    /// `--target`/`--sysroot`. On Windows those wrappers are shell scripts, so
    /// generate an equivalent `.cmd` shim that forwards all arguments to
    /// `clang.exe`.
    pub(crate) fn ohos_linker(&self, triple: &Triple) -> Result<PathBuf> {
        if !cfg!(windows) {
            return Ok(self.llvm_bin().join(format!("{}-clang", triple)));
        }

        let shim = crate::Workspace::dioxus_data_dir()
            .join("ohos-toolchain")
            .join(format!("{}-clang.cmd", triple));
        let contents = format!(
            "@echo off\r\n\"{}\" --target={} --sysroot=\"{}\" %*\r\n",
            self.llvm_bin().join("clang.exe").display(),
            Self::sysroot_target(triple)?,
            self.sysroot().display(),
        );

        let current = std::fs::read_to_string(&shim).ok();
        if current.as_deref() != Some(contents.as_str()) {
            if let Some(parent) = shim.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("failed to create {}", parent.display()))?;
            }
            std::fs::write(&shim, contents)
                .with_context(|| format!("failed to write {}", shim.display()))?;
        }

        Ok(shim)
    }

    /// Locate the `hdc` device bridge, preferring the copy bundled with the SDK.
    pub(crate) fn hdc(&self) -> Result<PathBuf> {
        let toolchains = self.sdk_root.join("toolchains");
        for name in ["hdc", "hdc.exe"] {
            let bundled = toolchains.join(name);
            if bundled.exists() {
                return Ok(bundled);
            }
        }

        which::which("hdc").context("Failed to find `hdc` in PATH")
    }

    /// Locate DevEco Studio's `hvigorw` build tool.
    pub(crate) fn hvigorw(&self) -> Result<PathBuf> {
        deveco_tool(&["tools", "hvigor", "bin"], &["hvigorw.bat", "hvigorw"])
            .or_else(|| which::which("hvigorw").ok())
            .context(
                "Failed to find `hvigorw`. Set `DEVECO_HOME` to your DevEco Studio installation.",
            )
    }

    /// Locate DevEco Studio's `ohpm` package manager.
    pub(crate) fn ohpm(&self) -> Result<PathBuf> {
        deveco_tool(&["tools", "ohpm", "bin"], &["ohpm.bat", "ohpm"])
            .or_else(|| which::which("ohpm").ok())
            .context("Failed to find `ohpm`. Set `DEVECO_HOME` to your DevEco Studio installation.")
    }

    /// Probe a connected OHOS device (or the explicit `device` serial) and map
    /// its CPU ABI to a Rust triple.
    pub(crate) fn autodetect_device_triple_for(&self, device: Option<&str>) -> Option<Triple> {
        let hdc = self.hdc().ok()?;
        self.autodetect_device_triple_for_with(device, |args| {
            let output = std::process::Command::new(&hdc).args(args).output().ok()?;
            if !output.status.success() {
                return None;
            }
            Some(String::from_utf8_lossy(&output.stdout).into_owned())
        })
    }

    /// Injectable variant of [`Self::autodetect_device_triple_for`] for tests.
    pub(crate) fn autodetect_device_triple_for_with(
        &self,
        device: Option<&str>,
        run: impl FnOnce(&[String]) -> Option<String>,
    ) -> Option<Triple> {
        let serial = match device {
            Some(serial) => Some(serial.to_string()),
            None => self.first_device_serial(),
        };
        let args = ohos_abilist_query_args(serial.as_deref());
        let output = run(&args)?;
        parse_ohos_abilist_triple(&output)
    }

    /// Serial of the first connected OHOS device, if any.
    pub(crate) fn first_device_serial(&self) -> Option<String> {
        let hdc = self.hdc().ok()?;
        let targets = std::process::Command::new(&hdc)
            .args(["list", "targets"])
            .output()
            .ok()?;
        let stdout = String::from_utf8_lossy(&targets.stdout);
        stdout
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.eq_ignore_ascii_case("[empty]"))
            .map(str::to_string)
    }

    pub(crate) fn ar_path(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "llvm-ar.exe"
        } else {
            "llvm-ar"
        };

        self.llvm_bin().join(name)
    }

    pub(crate) fn ranlib(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "llvm-ranlib.exe"
        } else {
            "llvm-ranlib"
        };

        self.llvm_bin().join(name)
    }

    pub(crate) fn sysroot_target(triple: &Triple) -> Result<&'static str> {
        match triple.architecture {
            Architecture::Arm(_) => Ok("arm-linux-ohos"),
            Architecture::Aarch64(_) => Ok("aarch64-linux-ohos"),
            Architecture::X86_64 => Ok("x86_64-linux-ohos"),
            Architecture::X86_32(_) => Ok("i686-linux-ohos"),
            _ => anyhow::bail!("Unsupported OpenHarmony architecture: {triple}"),
        }
    }
}

fn resolve_ohos_native_root(path: &Path) -> Option<PathBuf> {
    if path.join("llvm").join("bin").exists() {
        return Some(path.to_path_buf());
    }

    if path.join("native").join("llvm").join("bin").exists() {
        return Some(path.join("native"));
    }

    let default_sdk_root = path.join("default").join("openharmony");
    if default_sdk_root
        .join("native")
        .join("llvm")
        .join("bin")
        .exists()
    {
        return Some(default_sdk_root.join("native"));
    }

    None
}

fn autodetect_ohos_native_root() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let candidates = ohos_autodetect_candidate_roots(
        home.as_deref(),
        local_appdata.as_deref(),
        list_versions_desc,
        list_entries_desc,
    );
    first_existing_native_root(&candidates, |path| path.join("llvm").join("bin").exists())
}

/// Build the ordered list of candidate native roots for autodetection.
fn ohos_autodetect_candidate_roots(
    home: Option<&Path>,
    local_appdata: Option<&Path>,
    list_versions: impl Fn(&Path) -> Vec<String>,
    list_entries: impl Fn(&Path) -> Vec<String>,
) -> Vec<PathBuf> {
    let mut candidates = vec![PathBuf::from(
        "/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native",
    )];

    if let Ok(applications) = std::fs::read_dir("/Applications") {
        for entry in applications.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with("DevEco") && name.ends_with(".app") {
                candidates.push(
                    path.join("Contents")
                        .join("sdk")
                        .join("default")
                        .join("openharmony")
                        .join("native"),
                );
            }
        }
    }

    // Windows: DevEco Studio installs the OpenHarmony SDK under
    // `%LOCALAPPDATA%\OpenHarmony\Sdk\<version>\native`.
    if let Some(local_appdata) = local_appdata {
        let sdk_dir = local_appdata.join("OpenHarmony").join("Sdk");
        for version in list_versions(&sdk_dir) {
            candidates.push(sdk_dir.join(version).join("native"));
        }
    }

    // Linux: standard OpenHarmony and Huawei SDK locations.
    for sdk_dir in [
        home.map(|home| home.join("OpenHarmony").join("Sdk")),
        Some(PathBuf::from("/opt").join("OpenHarmony").join("Sdk")),
        Some(PathBuf::from("/opt").join("Huawei").join("Sdk")),
    ]
    .into_iter()
    .flatten()
    {
        for version in list_versions(&sdk_dir) {
            candidates.push(sdk_dir.join(version).join("native"));
        }
    }

    // Compatibility with the `.meat` HS toolchain layout.
    if let Some(home) = home {
        let meat_sdk = home.join(MEAT_SDK_DIR).join("sdk");
        for entry in list_entries(&meat_sdk) {
            candidates.push(
                meat_sdk
                    .join(entry)
                    .join("default")
                    .join("openharmony")
                    .join("native"),
            );
        }
    }

    candidates
}

fn first_existing_native_root(
    candidates: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    candidates.iter().find(|path| exists(path)).cloned()
}

fn list_versions_desc(dir: &Path) -> Vec<String> {
    let mut versions = list_entries_desc(dir);
    versions.sort_by_key(|version| std::cmp::Reverse(version_sort_key(version)));
    versions
}

fn list_entries_desc(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names.reverse();
    names
}

fn version_sort_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

/// The DevEco Studio installation directory, if it can be found.
fn deveco_home() -> Option<PathBuf> {
    var_or_debug("DEVECO_HOME")
        .or_else(|| var_or_debug("DEVECO_STUDIO_HOME"))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|path| path.join("Programs").join("DevEco Studio"))
                .filter(|path| path.exists())
        })
        .or_else(|| {
            let mac = PathBuf::from("/Applications/DevEco-Studio.app/Contents");
            mac.exists().then_some(mac)
        })
}

/// Look for a DevEco-bundled tool at `<home>/<relative_dir>/<name>`.
fn deveco_tool(relative_dir: &[&str], names: &[&str]) -> Option<PathBuf> {
    let home = deveco_home()?;
    let dir = relative_dir.iter().fold(home, |path, part| path.join(part));
    names
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.exists())
}

fn var_or_debug(name: &str) -> Option<PathBuf> {
    use std::env::var;

    var(name)
        .inspect_err(|_| tracing::trace!("{name} not set"))
        .ok()
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target_dependency_block(manifest: &str, cfg: &str) -> String {
        let header = format!("[target.'cfg({cfg})'.dependencies]");
        let start = manifest
            .find(&header)
            .unwrap_or_else(|| panic!("missing target dependency block: {header}"))
            + header.len();
        let rest = &manifest[start..];
        let end = rest.find("\n[").unwrap_or(rest.len());
        rest[..end]
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn tungstenite_line(block: &str) -> &str {
        block
            .lines()
            .find(|line| line.trim_start().starts_with("tungstenite"))
            .expect("target dependency block must declare tungstenite")
    }

    /// UT for OHOS desktop TLS dependency contract.
    #[test]
    fn ohos_cargo_target_uses_rustls_without_native_tls() {
        let desktop = include_str!("../../../desktop/Cargo.toml");

        let ohos = target_dependency_block(desktop, r#"target_env = "ohos""#);
        assert!(ohos.contains("rustls-tls-webpki-roots"));
        assert!(ohos.contains("rustls = { workspace = true }"));
        assert!(!ohos.contains("native-tls"));

        let host_cfg = r#"all(not(target_os = "android"), not(target_env = "ohos"))"#;
        let host = target_dependency_block(desktop, host_cfg);
        let host_tungstenite = tungstenite_line(&host);
        assert!(host_tungstenite.contains("native-tls"));

        let android = target_dependency_block(desktop, r#"target_os = "android""#);
        let android_tungstenite = tungstenite_line(&android);
        assert!(!android_tungstenite.contains("features"));
        assert!(!android.contains("rustls"));
        assert!(!android.contains("native-tls"));
    }

    /// UT for OHOS devtools TLS dependency contract.
    #[test]
    fn devtools_cargo_target_uses_rustls() {
        let devtools = include_str!("../../../devtools/Cargo.toml");

        let ohos = target_dependency_block(devtools, r#"target_env = "ohos""#);
        assert!(ohos.contains("rustls-tls-webpki-roots"));
        assert!(ohos.contains("rustls = { workspace = true }"));
        assert!(!ohos.contains("native-tls"));

        let host_cfg = r#"all(not(target_arch = "wasm32"), not(target_env = "ohos"))"#;
        let host = target_dependency_block(devtools, host_cfg);
        let host_tungstenite = tungstenite_line(&host);
        assert!(!host_tungstenite.contains("features"));
        assert!(!host.contains("native-tls"));
    }

    /// UT for removed OHOS OpenSSL prebuilt archive.
    #[test]
    fn ohos_openssl_prebuilt_asset_removed() {
        let prebuilt_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("ohos")
            .join("prebuilt");
        let archive = prebuilt_dir.join("openssl-3.4.0-dev-ohos-1.tar.gz");
        assert!(
            !archive.exists(),
            "prebuilt OpenSSL archive must be removed: {}",
            archive.display()
        );
        assert!(
            !prebuilt_dir.exists(),
            "prebuilt OpenSSL directory must be removed: {}",
            prebuilt_dir.display()
        );
    }

    /// UT for OHOS harness skip reason formatting.
    #[test]
    fn ohos_harness_skip_reason_missing_sdk_is_reported() {
        let reason = ohos_harness_skip_reason_with(|_| None, || None, |_| true);
        assert!(reason.unwrap_or_default().contains("OHOS_SDK_NATIVE"));
    }

    /// UT for OHOS harness skip detection through the SDK env var.
    #[test]
    fn ohos_harness_skip_reason_detects_ohos_sdk_env() {
        let temp = tempfile::tempdir().unwrap();
        let native = temp.path().join("native");
        std::fs::create_dir_all(native.join("llvm/bin")).unwrap();

        let native_for_env = native.clone();
        let reason = ohos_harness_skip_reason_with(
            move |name| {
                if name == "OHOS_SDK_NATIVE" {
                    Some(native_for_env.clone())
                } else {
                    None
                }
            },
            || None,
            |path| path.is_dir(),
        );
        assert_eq!(reason, None);
    }

    /// UT for OHOS harness skip detection through autodetection.
    #[test]
    fn ohos_harness_skip_reason_autodetect_path() {
        let temp = tempfile::tempdir().unwrap();
        let native = temp.path().join("native");
        std::fs::create_dir_all(native.join("llvm/bin")).unwrap();

        let native_for_detect = native.clone();
        let reason = ohos_harness_skip_reason_with(
            |_| None,
            move || Some(native_for_detect.clone()),
            |path| path.is_dir(),
        );
        assert_eq!(reason, None);
    }

    /// UT for incomplete SDK detection.
    #[test]
    fn ohos_harness_skip_reason_ignores_incomplete_sdk() {
        let temp = tempfile::tempdir().unwrap();
        let incomplete = temp.path().join("native");
        std::fs::create_dir_all(&incomplete).unwrap();

        let incomplete_for_env = incomplete.clone();
        let reason = ohos_harness_skip_reason_with(
            move |name| {
                if name == "OHOS_SDK_NATIVE" {
                    Some(incomplete_for_env.clone())
                } else {
                    None
                }
            },
            || None,
            |path| path.is_dir(),
        );
        assert!(reason.is_some());
    }

    /// UT for env over autodetect precedence.
    #[test]
    fn resolve_ohos_native_root_prefers_env_over_autodetect() {
        let temp = tempfile::tempdir().unwrap();
        let env_root = temp.path().join("env-native");
        std::fs::create_dir_all(env_root.join("llvm/bin")).unwrap();
        let detected_root = temp.path().join("autodetect-native");
        let resolved = resolve_ohos_native_root_with(
            |name| {
                if name == "OHOS_SDK_NATIVE" {
                    Some(env_root.clone())
                } else {
                    None
                }
            },
            || Some(detected_root),
        );
        assert_eq!(resolved, Some(env_root));
    }

    fn create_native(root: &std::path::Path) -> PathBuf {
        std::fs::create_dir_all(root.join("llvm").join("bin")).unwrap();
        root.to_path_buf()
    }

    /// UT: each env var is validated in order and normalized to its native dir.
    #[test]
    fn resolve_native_root_accepts_each_env_var_in_order() {
        let temp = tempfile::tempdir().unwrap();
        let a = create_native(&temp.path().join("a"));
        let b = create_native(&temp.path().join("b"));
        let c_root = temp.path().join("c");
        let c_native = create_native(&c_root.join("native"));
        let d_root = temp.path().join("d");
        let d_native = create_native(&d_root.join("default/openharmony/native"));

        let env_with = |pairs: Vec<(&'static str, PathBuf)>| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, path)| path.clone())
            }
        };

        assert_eq!(
            resolve_ohos_native_root_with(
                env_with(vec![
                    ("OHOS_SDK_NATIVE", a.clone()),
                    ("OHOS_NDK_HOME", b.clone())
                ]),
                || None,
            ),
            Some(a.clone())
        );
        assert_eq!(
            resolve_ohos_native_root_with(env_with(vec![("OHOS_NDK_HOME", b.clone())]), || None),
            Some(b)
        );
        assert_eq!(
            resolve_ohos_native_root_with(
                env_with(vec![("OHOS_SDK_HOME", c_root.clone())]),
                || None
            ),
            Some(c_native)
        );
        assert_eq!(
            resolve_ohos_native_root_with(
                env_with(vec![("DEVECO_SDK_HOME", d_root.clone())]),
                || None
            ),
            Some(d_native)
        );
    }

    /// UT: invalid env vars fall back to the next candidate.
    #[test]
    fn resolve_native_root_falls_back_when_ndk_home_invalid() {
        let temp = tempfile::tempdir().unwrap();
        let invalid_a = temp.path().join("invalid-a");
        let invalid_b = temp.path().join("invalid-b");
        let sdk_root = temp.path().join("sdk");
        let sdk_native = create_native(&sdk_root.join("native"));
        let deveco_root = temp.path().join("deveco");
        let deveco_native = create_native(&deveco_root.join("default/openharmony/native"));

        let resolved = resolve_ohos_native_root_with(
            |name| match name {
                "OHOS_SDK_NATIVE" => Some(invalid_a.clone()),
                "OHOS_NDK_HOME" => Some(invalid_b.clone()),
                "OHOS_SDK_HOME" => Some(sdk_root.clone()),
                "DEVECO_SDK_HOME" => Some(deveco_root.clone()),
                _ => None,
            },
            || None,
        );
        assert_eq!(resolved, Some(sdk_native));

        let resolved = resolve_ohos_native_root_with(
            |name| match name {
                "OHOS_SDK_NATIVE" => Some(invalid_a.clone()),
                "OHOS_NDK_HOME" => Some(invalid_b.clone()),
                "OHOS_SDK_HOME" => Some(invalid_b.clone()),
                "DEVECO_SDK_HOME" => Some(deveco_root.clone()),
                _ => None,
            },
            || None,
        );
        assert_eq!(resolved, Some(deveco_native));
    }

    /// UT: all invalid env vars fall back to autodetection.
    #[test]
    fn resolve_native_root_uses_autodetect_when_env_invalid() {
        let temp = tempfile::tempdir().unwrap();
        let invalid = temp.path().join("invalid");
        let detected = create_native(&temp.path().join("detected"));
        let resolved =
            resolve_ohos_native_root_with(|_| Some(invalid.clone()), || Some(detected.clone()));
        assert_eq!(resolved, Some(detected));
    }

    /// UT: Linux SDK candidates are generated from the standard install paths.
    #[test]
    fn autodetect_candidates_include_linux_sdk_paths() {
        let home = PathBuf::from("/home/ohos-user");
        let list_versions = |dir: &Path| -> Vec<String> {
            if dir == home.join("OpenHarmony").join("Sdk")
                || dir == Path::new("/opt/OpenHarmony/Sdk")
                || dir == Path::new("/opt/Huawei/Sdk")
            {
                vec!["12".to_string()]
            } else {
                Vec::new()
            }
        };
        let list_entries = |dir: &Path| -> Vec<String> {
            if dir == home.join(".meat").join("sdk") {
                vec!["s1".to_string()]
            } else {
                Vec::new()
            }
        };

        let candidates =
            ohos_autodetect_candidate_roots(Some(&home), None, list_versions, list_entries);
        let expected = [
            home.join("OpenHarmony/Sdk/12/native"),
            PathBuf::from("/opt/OpenHarmony/Sdk/12/native"),
            PathBuf::from("/opt/Huawei/Sdk/12/native"),
            home.join(".meat/sdk/s1/default/openharmony/native"),
        ];
        let positions: Vec<usize> = expected
            .iter()
            .map(|path| {
                candidates
                    .iter()
                    .position(|candidate| candidate == path)
                    .unwrap_or_else(|| panic!("missing candidate {}", path.display()))
            })
            .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "candidate order must follow Linux paths: {positions:?}"
        );
    }

    /// UT: Windows SDK versions under `%LOCALAPPDATA%` are listed as candidates.
    #[test]
    fn autodetect_candidates_include_windows_sdk_paths() {
        let local_appdata = PathBuf::from("C:/Users/ohos/AppData/Local");
        let sdk_dir = local_appdata.join("OpenHarmony").join("Sdk");
        let list_versions = |dir: &Path| -> Vec<String> {
            if dir == sdk_dir {
                vec!["12".to_string()]
            } else {
                Vec::new()
            }
        };
        let list_entries = |_: &Path| -> Vec<String> { Vec::new() };

        let candidates = ohos_autodetect_candidate_roots(
            None,
            Some(&local_appdata),
            list_versions,
            list_entries,
        );
        assert!(
            candidates.contains(&sdk_dir.join("12").join("native")),
            "missing Windows candidate: {candidates:?}"
        );
    }

    /// UT: every candidate kind is selectable when it is the first existing one.
    #[test]
    fn autodetect_finds_each_candidate_kind() {
        let home = PathBuf::from("/home/ohos-user");
        let list_versions = |dir: &Path| -> Vec<String> {
            if dir == home.join("OpenHarmony").join("Sdk")
                || dir == Path::new("/opt/OpenHarmony/Sdk")
                || dir == Path::new("/opt/Huawei/Sdk")
            {
                vec!["12".to_string()]
            } else {
                Vec::new()
            }
        };
        let list_entries = |dir: &Path| -> Vec<String> {
            if dir == home.join(".meat").join("sdk") {
                vec!["s1".to_string()]
            } else {
                Vec::new()
            }
        };
        let candidates =
            ohos_autodetect_candidate_roots(Some(&home), None, list_versions, list_entries);
        for candidate in &candidates {
            let selected = first_existing_native_root(&candidates, |path| path == candidate);
            assert_eq!(selected.as_ref(), Some(candidate));
        }

        let opt_oh = PathBuf::from("/opt/OpenHarmony/Sdk/12/native");
        let selected = first_existing_native_root(&candidates, |path| path == opt_oh.as_path());
        assert_eq!(selected, Some(opt_oh));
    }

    /// UT: known OHOS architectures keep their sysroot target and ABI dir mapping.
    #[test]
    fn sysroot_target_and_lib_dir_map_known_architectures() {
        let cases = [
            (
                "aarch64-unknown-linux-ohos",
                "aarch64-linux-ohos",
                "arm64-v8a",
            ),
            ("armv7-unknown-linux-ohos", "arm-linux-ohos", "armeabi-v7a"),
            ("x86_64-unknown-linux-ohos", "x86_64-linux-ohos", "x86_64"),
            ("i686-unknown-linux-ohos", "i686-linux-ohos", "x86"),
        ];
        for (triple, target, lib_dir) in cases {
            let parsed: Triple = triple.parse().unwrap();
            assert_eq!(
                OhosTools::sysroot_target(&parsed).unwrap(),
                target,
                "{triple}"
            );
            assert_eq!(ohos_lib_dir(&parsed).unwrap(), lib_dir, "{triple}");
        }
    }

    /// UT: unknown OHOS architectures return errors instead of silent fallback.
    #[test]
    fn unknown_architecture_returns_error() {
        let triple: Triple = "riscv64-unknown-linux-ohos".parse().unwrap();
        let target_err = OhosTools::sysroot_target(&triple).unwrap_err().to_string();
        assert!(target_err.contains("riscv64"), "{target_err}");
        let lib_err = ohos_lib_dir(&triple).unwrap_err().to_string();
        assert!(lib_err.contains("riscv64"), "{lib_err}");
    }

    /// UT: device probing passes the target serial and maps the abilist output.
    #[test]
    fn ohos_device_probe_uses_target_serial_and_returns_abilist_triple() {
        let tools = OhosTools {
            sdk_root: PathBuf::from("/sdk"),
            native_root: PathBuf::from("/sdk/native"),
        };
        let seen = std::cell::RefCell::new(Vec::new());
        let probed = tools
            .autodetect_device_triple_for_with(Some("SERIAL"), |args| {
                *seen.borrow_mut() = args.to_vec();
                Some("armeabi-v7a".to_string())
            })
            .unwrap();
        assert_eq!(probed, "armv7-unknown-linux-ohos".parse().unwrap());
        assert_eq!(
            seen.into_inner(),
            vec![
                "-t".to_string(),
                "SERIAL".to_string(),
                "shell".to_string(),
                "param".to_string(),
                "get".to_string(),
                "const.product.cpu.abilist".to_string(),
            ]
        );

        let cases = [
            ("arm64-v8a", "aarch64-unknown-linux-ohos"),
            ("x86_64", "x86_64-unknown-linux-ohos"),
            ("x86", "i686-unknown-linux-ohos"),
        ];
        for (abilist, expected) in cases {
            let probed = tools
                .autodetect_device_triple_for_with(Some("SERIAL"), |_| Some(abilist.to_string()))
                .unwrap();
            assert_eq!(probed, expected.parse().unwrap(), "{abilist}");
        }
        assert!(tools
            .autodetect_device_triple_for_with(Some("SERIAL"), |_| Some("unknown".to_string()))
            .is_none());
    }

    /// UT: triple selection prefers explicit, then probed, then host.
    #[test]
    fn choose_ohos_triple_prefers_explicit_then_probed_then_host() {
        let explicit: Triple = "aarch64-unknown-linux-ohos".parse().unwrap();
        let probed: Triple = "armv7-unknown-linux-ohos".parse().unwrap();
        let host: Triple = "x86_64-unknown-linux-ohos".parse().unwrap();

        assert_eq!(
            choose_ohos_triple(Some(explicit.clone()), Some(probed.clone()), || host
                .clone()),
            explicit
        );
        assert_eq!(
            choose_ohos_triple(None, Some(probed.clone()), || host.clone()),
            probed
        );
        assert_eq!(choose_ohos_triple(None, None, || host.clone()), host);
    }

    /// UT: hdc target args are omitted without a device serial.
    #[test]
    fn ohos_hdc_target_args_none_is_empty() {
        assert!(ohos_hdc_target_args(None).is_empty());
        assert!(ohos_hdc_target_args(Some("  ")).is_empty());
        assert_eq!(
            ohos_hdc_target_args(Some("SERIAL")),
            vec!["-t".to_string(), "SERIAL".to_string()]
        );
    }

    #[test]
    fn ohos_tools_prefers_bundled_hdc() {
        let temp = tempfile::tempdir().unwrap();
        let sdk_root = temp.path().join("sdk");
        let native_root = sdk_root.join("native");
        let bundled_hdc = sdk_root.join("toolchains").join("hdc");

        std::fs::create_dir_all(bundled_hdc.parent().unwrap()).unwrap();
        std::fs::create_dir_all(native_root.join("llvm/bin")).unwrap();
        std::fs::write(&bundled_hdc, b"").unwrap();

        let tools = OhosTools {
            sdk_root,
            native_root,
        };

        assert_eq!(tools.hdc().unwrap(), bundled_hdc);
    }

    /// UT for the generated OHOS patch manifest contract (design D4).
    #[test]
    fn ohos_patch_manifest_contract() {
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("patches")
            .join("manifest.json");
        let raw = std::fs::read_to_string(&manifest_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", manifest_path.display()));
        let manifest: serde_json::Value =
            serde_json::from_str(&raw).expect("patch manifest must be valid JSON");

        assert_eq!(
            manifest["schemaVersion"].as_u64(),
            Some(1),
            "manifest schemaVersion must be 1"
        );
        assert_eq!(
            manifest["seriesDir"].as_str(),
            Some("patches/v0.7.11"),
            "manifest seriesDir must be patches/v0.7.11"
        );

        let matrix = manifest["upstreamMatrix"]
            .as_array()
            .expect("manifest upstreamMatrix must be an array");
        let v0711 = matrix
            .iter()
            .find(|entry| entry["version"].as_str() == Some("v0.7.11"))
            .expect("upstreamMatrix must contain v0.7.11");
        assert_eq!(
            v0711["status"].as_str(),
            Some("supported"),
            "v0.7.11 must be supported"
        );

        let unsupported = manifest["unsupportedFeatures"]
            .as_array()
            .expect("manifest unsupportedFeatures must be an array");
        let features: Vec<&str> = unsupported
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert!(
            features.contains(&"rwh_04"),
            "unsupportedFeatures must contain rwh_04: {features:?}"
        );
        assert!(
            features.contains(&"rwh_05"),
            "unsupportedFeatures must contain rwh_05: {features:?}"
        );

        let patches = manifest["patches"]
            .as_array()
            .expect("manifest patches must be an array");
        assert!(!patches.is_empty(), "manifest patches must be non-empty");
    }
}
