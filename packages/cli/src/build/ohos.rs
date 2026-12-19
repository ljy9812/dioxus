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
    env("OHOS_SDK_NATIVE")
        .or_else(|| {
            env("OHOS_NDK_HOME")
                .or_else(|| env("OHOS_SDK_HOME"))
                .or_else(|| env("DEVECO_SDK_HOME"))
                .and_then(|path| resolve_ohos_native_root(&path))
        })
        .or_else(autodetect)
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
            Self::sysroot_target(triple),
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

    /// Probe the first connected OHOS device and map its CPU ABI to a Rust triple.
    ///
    /// Most Windows/Linux hosts are x86_64 while real OHOS devices are arm64, so
    /// defaulting the target to the host architecture produces .so files the
    /// device cannot load. Returns `None` when no device is connected.
    pub(crate) fn autodetect_device_triple(&self) -> Option<Triple> {
        // `HOS_HDC_SERVER_PORT`-style noise is harmless; any parse failure just
        // falls back to the host architecture.
        let hdc = self.hdc().ok()?;
        let serial = self.first_device_serial()?;

        let abi = std::process::Command::new(&hdc)
            .args([
                "-t",
                serial.as_str(),
                "shell",
                "param",
                "get",
                "const.product.cpu.abilist",
            ])
            .output()
            .ok()?;
        let abi = String::from_utf8_lossy(&abi.stdout).to_lowercase();

        let triple = if abi.contains("arm64") {
            "aarch64-unknown-linux-ohos"
        } else if abi.contains("armeabi") {
            "armv7-unknown-linux-ohos"
        } else if abi.contains("x86_64") {
            "x86_64-unknown-linux-ohos"
        } else {
            return None;
        };

        triple.parse().ok()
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

    pub(crate) fn sysroot_target(triple: &Triple) -> &'static str {
        match triple.architecture {
            Architecture::Arm(_) => "arm-linux-ohos",
            Architecture::Aarch64(_) => "aarch64-linux-ohos",
            Architecture::X86_64 => "x86_64-linux-ohos",
            Architecture::X86_32(_) => "i686-linux-ohos",
            _ => "aarch64-linux-ohos",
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
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let sdk_dir = local_app_data.join("OpenHarmony").join("Sdk");
        if let Ok(entries) = std::fs::read_dir(&sdk_dir) {
            for entry in entries.flatten() {
                candidates.push(entry.path().join("native"));
            }
        }
    }

    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let meat_sdk = home.join(".meat").join("sdk");
        if let Ok(entries) = std::fs::read_dir(&meat_sdk) {
            for entry in entries.flatten() {
                candidates.push(
                    entry
                        .path()
                        .join("default")
                        .join("openharmony")
                        .join("native"),
                );
            }
        }
    }

    candidates
        .into_iter()
        .find(|path| path.join("llvm").join("bin").exists())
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
        let env_root = PathBuf::from("env-native");
        let detected_root = PathBuf::from("autodetect-native");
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
