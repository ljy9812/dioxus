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

/// Explicit opt-in pointing at a legacy `.meat/sdk` directory.
///
/// The historical `~/.meat/sdk` layout is non-standard and probing it
/// implicitly could pick up unrelated user directories, so it is only
/// considered when this environment variable is set.
pub(crate) const DIOXUS_OHOS_MEAT_SDK_DIR: &str = "DIOXUS_OHOS_MEAT_SDK_DIR";

/// Device-side `lldb-server` executable name.
pub(crate) const LLDB_SERVER_FILE: &str = "lldb-server";
/// Clang resource directory (relative to the native root) containing per-ABI
/// device `lldb-server` binaries.
pub(crate) const LLDB_CLANG_RESOURCE_ROOT: &str = "llvm/lib/clang";
/// HMS SDK lldb directory (relative to the SDK root) used as a fallback.
pub(crate) const LLDB_HMS_ROOT: &str = "hms/native/lldb";
/// Environment variable overriding the sibling ability crate source directory.
pub(crate) const OHOS_ABILITY_SRC_ENV: &str = "DIOXUS_OHOS_ABILITY_SRC";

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
    host: impl FnOnce() -> Result<Triple>,
) -> Result<Triple> {
    match explicit.or(probed) {
        Some(triple) => Ok(triple),
        None => host(),
    }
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

/// Device ABI subdirectory name for an OpenHarmony target triple.
///
/// Rejects triples that do not end in `-ohos`, 32-bit x86 (`i686`) targets
/// (there is no device `lldb-server` for them) and unknown architectures.
pub(crate) fn ohos_lldb_server_abi_dir(triple: &Triple) -> Result<&'static str> {
    if !triple.to_string().ends_with("-ohos") {
        anyhow::bail!(
            "OpenHarmony lldb-server requires an OpenHarmony target triple, got {triple}"
        );
    }
    match triple.architecture {
        Architecture::Aarch64(_) => Ok("aarch64-linux-ohos"),
        Architecture::Arm(_) => Ok("arm-linux-ohos"),
        Architecture::X86_64 => Ok("x86_64-linux-ohos"),
        Architecture::X86_32(_) => anyhow::bail!(
            "OpenHarmony lldb-server is not available for i686/32-bit x86 targets ({triple}); supported device ABIs: aarch64-linux-ohos, arm-linux-ohos, x86_64-linux-ohos"
        ),
        _ => anyhow::bail!("Unsupported OpenHarmony architecture for lldb-server: {triple}"),
    }
}

/// Build ordered device `lldb-server` candidate paths for `triple`.
///
/// Candidates are `native_root/llvm/lib/clang/<version>/bin/<abi>/lldb-server`
/// in the given `clang_versions` order, followed by the HMS fallback
/// `sdk_root/hms/native/lldb/<abi>/lldb-server`. The host
/// `native_root/llvm/bin/lldb-server` is never a candidate.
pub(crate) fn ohos_lldb_server_candidates_with(
    native_root: &Path,
    sdk_root: &Path,
    triple: &Triple,
    clang_versions: &[String],
) -> Result<Vec<PathBuf>> {
    let abi = ohos_lldb_server_abi_dir(triple)?;
    let mut candidates: Vec<PathBuf> = clang_versions
        .iter()
        .map(|version| {
            native_root
                .join(LLDB_CLANG_RESOURCE_ROOT)
                .join(version)
                .join("bin")
                .join(abi)
                .join(LLDB_SERVER_FILE)
        })
        .collect();
    candidates.push(
        sdk_root
            .join(LLDB_HMS_ROOT)
            .join(abi)
            .join(LLDB_SERVER_FILE),
    );
    Ok(candidates)
}

/// Resolve the first existing device `lldb-server` candidate for `triple`.
///
/// Candidates are checked in [`ohos_lldb_server_candidates_with`] order using
/// `exists`. When none exists, the error lists the concrete candidates (or,
/// when no clang version directory exists, the clang pattern
/// `native_root/llvm/lib/clang/<version>/bin/<abi>/lldb-server`) together with
/// the HMS candidate path.
pub(crate) fn resolve_ohos_lldb_server_with(
    tools: &OhosTools,
    triple: &Triple,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf> {
    let candidates = tools.lldb_server_candidates(triple)?;
    if let Some(found) = candidates.iter().find(|path| exists(path)) {
        return Ok(found.clone());
    }

    let mut expected: Vec<String> = candidates
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    if candidates.len() == 1 {
        let abi = ohos_lldb_server_abi_dir(triple)?;
        let pattern = tools
            .native_root
            .join(LLDB_CLANG_RESOURCE_ROOT)
            .join("<version>")
            .join("bin")
            .join(abi)
            .join(LLDB_SERVER_FILE);
        expected.insert(0, pattern.display().to_string());
    }

    anyhow::bail!(
        "OpenHarmony lldb-server not found for {triple}; expected one of: {}. Install or update the OpenHarmony SDK native toolchain or set OHOS_SDK_HOME.",
        expected.join(", ")
    )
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
        let expected = self.expected_hdc_path();
        which::which("hdc").with_context(|| {
            format!(
                "Failed to find `hdc` at {} or in PATH; ensure {OHOS_SDK_ENV_HINT}",
                expected.display()
            )
        })
    }

    /// Expected `hdc` path used for error reporting when the tool is missing.
    pub(crate) fn expected_hdc_path(&self) -> PathBuf {
        let toolchains = self.sdk_root.join("toolchains");
        for name in ["hdc", "hdc.exe"] {
            let bundled = toolchains.join(name);
            if bundled.exists() {
                return bundled;
            }
        }
        toolchains.join(if cfg!(windows) { "hdc.exe" } else { "hdc" })
    }

    /// Locate DevEco Studio's `hvigorw` build tool.
    pub(crate) fn hvigorw(&self) -> Result<PathBuf> {
        const DIR: &[&str] = &["tools", "hvigor", "bin"];
        const NAMES: &[&str] = &["hvigorw.bat", "hvigorw"];
        let expected = deveco_tool_candidate(DIR, NAMES);
        deveco_tool(DIR, NAMES)
            .or_else(|| which::which("hvigorw").ok())
            .with_context(|| {
                format!(
                    "Failed to find `hvigorw` at {}; ensure {OHOS_SDK_ENV_HINT} and set `DEVECO_HOME` to your DevEco Studio installation",
                    expected.display()
                )
            })
    }

    /// Locate DevEco Studio's `ohpm` package manager.
    pub(crate) fn ohpm(&self) -> Result<PathBuf> {
        const DIR: &[&str] = &["tools", "ohpm", "bin"];
        const NAMES: &[&str] = &["ohpm.bat", "ohpm"];
        let expected = deveco_tool_candidate(DIR, NAMES);
        deveco_tool(DIR, NAMES)
            .or_else(|| which::which("ohpm").ok())
            .with_context(|| {
                format!(
                    "Failed to find `ohpm` at {}; ensure {OHOS_SDK_ENV_HINT} and set `DEVECO_HOME` to your DevEco Studio installation",
                    expected.display()
                )
            })
    }

    /// Expected DevEco tool path used for error reporting when the tool is missing.
    pub(crate) fn expected_deveco_tool_path(
        &self,
        relative_dir: &[&str],
        names: &[&str],
    ) -> PathBuf {
        deveco_tool_candidate(relative_dir, names)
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
        if !targets.status.success() {
            tracing::warn!(
                "hdc list targets failed: {}",
                String::from_utf8_lossy(&targets.stderr)
            );
            return None;
        }
        parse_ohos_hdc_targets(&String::from_utf8_lossy(&targets.stdout))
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

    /// Ordered device `lldb-server` candidates for `triple`.
    ///
    /// Clang resource versions are listed newest-first from
    /// `native_root/llvm/lib/clang`; a missing directory yields no clang
    /// candidates and the HMS fallback candidate is still appended.
    pub(crate) fn lldb_server_candidates(&self, triple: &Triple) -> Result<Vec<PathBuf>> {
        let clang_versions = list_versions_desc(&self.native_root.join(LLDB_CLANG_RESOURCE_ROOT));
        ohos_lldb_server_candidates_with(&self.native_root, &self.sdk_root, triple, &clang_versions)
    }

    /// Resolve the device `lldb-server` binary for `triple`.
    ///
    /// Uses [`resolve_ohos_lldb_server_with`] with `is_file()`, so directories
    /// named `lldb-server` are not accepted. Rejects `i686`/32-bit x86 and
    /// non-OpenHarmony triples.
    pub(crate) fn lldb_server(&self, triple: &Triple) -> Result<PathBuf> {
        resolve_ohos_lldb_server_with(self, triple, |path| path.is_file())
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
    let home = ohos_home_dir_with(&|name| std::env::var_os(name));
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let deveco = deveco_home();
    let meat_sdk = std::env::var_os(DIOXUS_OHOS_MEAT_SDK_DIR).map(PathBuf::from);
    let candidates = ohos_autodetect_candidate_roots(
        home.as_deref(),
        local_appdata.as_deref(),
        deveco.as_deref(),
        meat_sdk.as_deref(),
        list_versions_desc,
        list_entries_desc,
    );
    first_existing_native_root(&candidates, |path| path.join("llvm").join("bin").exists())
}

/// Resolve the user's home directory from `HOME`, falling back to the Windows
/// `USERPROFILE` variable.
///
/// Blank values are ignored; `None` is returned when neither variable yields a
/// non-empty path.
fn ohos_home_dir_with(get: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    for name in ["HOME", "USERPROFILE"] {
        if let Some(value) = get(name) {
            let text = value.to_string_lossy();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
    }
    None
}

/// Build the ordered list of candidate native roots for autodetection.
///
/// Order: DevEco Studio's bundled SDK, macOS DevEco installs, Windows
/// `%LOCALAPPDATA%\\OpenHarmony\\Sdk\\<version>`, Linux `$HOME`/`/opt` SDKs,
/// and finally the explicit `meat_sdk` opt-in. Duplicates keep their first
/// position.
fn ohos_autodetect_candidate_roots(
    home: Option<&Path>,
    local_appdata: Option<&Path>,
    deveco_home: Option<&Path>,
    meat_sdk: Option<&Path>,
    list_versions: impl Fn(&Path) -> Vec<String>,
    list_entries: impl Fn(&Path) -> Vec<String>,
) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut push_unique = |path: PathBuf| {
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    };

    // 1. DevEco Studio's bundled SDK (`<deveco>/sdk/default/openharmony/native`).
    if let Some(deveco_home) = deveco_home {
        push_unique(
            deveco_home
                .join("sdk")
                .join("default")
                .join("openharmony")
                .join("native"),
        );
    }

    // 2. macOS DevEco Studio installs.
    push_unique(PathBuf::from(
        "/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native",
    ));
    if let Ok(applications) = std::fs::read_dir("/Applications") {
        for entry in applications.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with("DevEco") && name.ends_with(".app") {
                push_unique(
                    path.join("Contents")
                        .join("sdk")
                        .join("default")
                        .join("openharmony")
                        .join("native"),
                );
            }
        }
    }

    // 3. Windows: DevEco Studio installs the OpenHarmony SDK under
    // `%LOCALAPPDATA%\OpenHarmony\Sdk\<version>\native`.
    if let Some(local_appdata) = local_appdata {
        let sdk_dir = local_appdata.join("OpenHarmony").join("Sdk");
        for version in list_versions(&sdk_dir) {
            push_unique(sdk_dir.join(version).join("native"));
        }
    }

    // 4. Linux: standard OpenHarmony and Huawei SDK locations.
    for sdk_dir in [
        home.map(|home| home.join("OpenHarmony").join("Sdk")),
        Some(PathBuf::from("/opt").join("OpenHarmony").join("Sdk")),
        Some(PathBuf::from("/opt").join("Huawei").join("Sdk")),
    ]
    .into_iter()
    .flatten()
    {
        for version in list_versions(&sdk_dir) {
            push_unique(sdk_dir.join(version).join("native"));
        }
    }

    // 5. Explicit opt-in for the legacy `.meat/sdk` layout.
    if let Some(meat_sdk) = meat_sdk {
        for entry in list_entries(meat_sdk) {
            push_unique(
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

/// Parse `hdc list targets` output into the first valid device serial.
///
/// Empty lines, `[empty]` (ASCII case-insensitive) and lines containing
/// whitespace (hdc error messages) are skipped.
pub(crate) fn parse_ohos_hdc_targets(output: &str) -> Option<String> {
    output
        .lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && !line.eq_ignore_ascii_case("[empty]")
                && !line.chars().any(char::is_whitespace)
        })
        .map(str::to_string)
}

/// The DevEco Studio installation directory, if it can be found.
fn deveco_home() -> Option<PathBuf> {
    deveco_home_with(var_or_debug, |path| path.exists())
}

/// Resolve the DevEco Studio home from environment overrides and platform
/// install locations.
fn deveco_home_with(
    env: impl Fn(&str) -> Option<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(path) = env("DEVECO_HOME") {
        return Some(path);
    }
    if let Some(path) = env("DEVECO_STUDIO_HOME") {
        return Some(path);
    }

    let mut candidates = Vec::new();
    if let Some(local_appdata) = env("LOCALAPPDATA") {
        candidates.push(local_appdata.join("Programs").join("DevEco Studio"));
    }
    candidates.push(PathBuf::from("/Applications/DevEco-Studio.app/Contents"));
    let home = ohos_home_dir_with(&|name| env(name).map(Into::into));
    if let Some(home) = home {
        candidates.push(home.join("deveco-studio"));
    }
    candidates.push(PathBuf::from("/opt/deveco-studio"));
    candidates.push(PathBuf::from("/usr/local/deveco-studio"));
    candidates.into_iter().find(|path| exists(path))
}

/// Guidance included in every OHOS SDK tool resolution error.
const OHOS_SDK_ENV_HINT: &str =
    "OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME or DEVECO_SDK_HOME points to a valid SDK";

/// Preferred DevEco tool path for error reporting when the tool is missing.
fn deveco_tool_candidate(relative_dir: &[&str], names: &[&str]) -> PathBuf {
    let preferred = if cfg!(windows) {
        names
            .iter()
            .find(|name| name.ends_with(".bat"))
            .or_else(|| names.first())
    } else {
        names
            .iter()
            .find(|name| !name.ends_with(".bat"))
            .or_else(|| names.first())
    }
    .copied()
    .unwrap_or("");
    match deveco_home() {
        Some(home) => relative_dir
            .iter()
            .fold(home, |path, part| path.join(part))
            .join(preferred),
        None => relative_dir
            .iter()
            .fold(PathBuf::from("<DEVECO_HOME>"), |path, part| path.join(part))
            .join(preferred),
    }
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
mod tests;
