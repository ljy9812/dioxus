//! OpenHarmony/HarmonyOS SDK discovery and toolchain helpers.
//!
//! The OHOS target (`*-unknown-linux-ohos`) is built with the LLVM toolchain
//! shipped in the DevEco Studio SDK. We locate the SDK either from the
//! environment (`OHOS_SDK_NATIVE`, `OHOS_NDK_HOME`, `OHOS_SDK_HOME`,
//! `DEVECO_SDK_HOME`) or by autodetecting a default install.

use crate::Result;
use anyhow::Context;
use std::{path::PathBuf, sync::Arc};
use target_lexicon::{Architecture, Triple};

/// The tools for OpenHarmony (DevEco SDK + native sysroot).
#[derive(Debug, Clone)]
pub(crate) struct OhosTools {
    /// Directory containing `native/` (e.g. `<sdk>/<version>`).
    pub(crate) sdk_root: PathBuf,
    /// The native toolchain directory (`<sdk_root>/native`).
    pub(crate) native_root: PathBuf,
}

pub(crate) fn get_ohos_tools() -> Option<Arc<OhosTools>> {
    let native_root = var_or_debug("OHOS_SDK_NATIVE")
        .or_else(|| {
            var_or_debug("OHOS_NDK_HOME")
                .or_else(|| var_or_debug("OHOS_SDK_HOME"))
                .or_else(|| var_or_debug("DEVECO_SDK_HOME"))
                .and_then(|path| resolve_ohos_native_root(&path))
        })
        .or_else(autodetect_ohos_native_root)?;

    let sdk_root = native_root.parent()?.to_path_buf();

    Some(Arc::new(OhosTools {
        sdk_root,
        native_root,
    }))
}

impl OhosTools {
    const OPENSSL_PREBUILT_NAME: &str = "openssl-3.4.0-dev-ohos-1";

    pub(crate) fn openssl_prebuilt_archive() -> &'static [u8] {
        include_bytes!("../../assets/ohos/prebuilt/openssl-3.4.0-dev-ohos-1.tar.gz")
    }

    pub(crate) fn openssl_prebuilt_dest() -> PathBuf {
        crate::Workspace::dioxus_data_dir()
            .join("prebuilt")
            .join(Self::OPENSSL_PREBUILT_NAME)
    }

    pub(crate) fn openssl_lib_dir(arch: &Triple) -> PathBuf {
        let libs_dir = Self::openssl_prebuilt_dest().join("ssl").join("libs");

        match arch.architecture {
            Architecture::Arm(_) => libs_dir.join("ohos.armeabi-v7a"),
            Architecture::Aarch64(_) => libs_dir.join("ohos.arm64-v8a"),
            Architecture::X86_64 => libs_dir.join("ohos.x86_64"),
            _ => libs_dir.join("ohos.arm64-v8a"),
        }
    }

    pub(crate) fn openssl_include_dir() -> PathBuf {
        Self::openssl_prebuilt_dest().join("ssl").join("include")
    }

    pub(crate) fn unpack_prebuilt_openssl() -> Result<()> {
        let archive_bytes = Self::openssl_prebuilt_archive();
        let archive_dest = Self::openssl_prebuilt_dest();

        if archive_dest.exists() {
            tracing::trace!("Prebuilt OpenSSL already exists at {:?}", archive_dest);
            return Ok(());
        }

        std::fs::create_dir_all(archive_dest.parent().context("no parent for archive")?)
            .context("failed to create prebuilt OpenSSL directory")?;

        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive_bytes as &[u8]));
        archive
            .unpack(
                archive_dest
                    .parent()
                    .context("no parent for archive dest")?,
            )
            .context("failed to unpack prebuilt OpenSSL archive")?;

        tracing::debug!("Unpacked prebuilt OpenSSL to {:?}", archive_dest);

        Ok(())
    }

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

        self.llvm_bin().join(format!("{}-clang", triple.to_string()))
    }

    pub(crate) fn ohos_cxx(&self, triple: &Triple) -> PathBuf {
        if cfg!(windows) {
            return self.llvm_bin().join("clang++.exe");
        }

        self.llvm_bin()
            .join(format!("{}-clang++", triple.to_string()))
    }

    /// The linker driver for the target.
    ///
    /// On Unix the SDK's target-prefixed `clang` wrapper bakes in
    /// `--target`/`--sysroot`. On Windows those wrappers are shell scripts, so
    /// generate an equivalent `.cmd` shim that forwards all arguments to
    /// `clang.exe`.
    pub(crate) fn ohos_linker(&self, triple: &Triple) -> Result<PathBuf> {
        if !cfg!(windows) {
            return Ok(self
                .llvm_bin()
                .join(format!("{}-clang", triple.to_string())));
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
            .context(
                "Failed to find `ohpm`. Set `DEVECO_HOME` to your DevEco Studio installation.",
            )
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
        let targets = std::process::Command::new(&hdc)
            .args(["list", "targets"])
            .output()
            .ok()?;
        let stdout = String::from_utf8_lossy(&targets.stdout);
        let serial = stdout
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.eq_ignore_ascii_case("[empty]"))?;

        let abi = std::process::Command::new(&hdc)
            .args([
                "-t",
                serial,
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

fn resolve_ohos_native_root(path: &PathBuf) -> Option<PathBuf> {
    if path.join("llvm").join("bin").exists() {
        return Some(path.clone());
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
    let dir = relative_dir
        .iter()
        .fold(home, |path, part| path.join(part));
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
}
