//! # [`BuildRequest`] - the core of the build process
//!
//! The [`BuildRequest`] object is the core of the build process. It contains all the resolved arguments
//! flowing in from the CLI, dioxus.toml, env vars, and the workspace.
//!
//! Every BuildRequest is tied to a given workspace and BuildArgs. For simplicity's sake, the BuildArgs
//! struct is used to represent the CLI arguments and all other configuration is basically just
//! extra CLI arguments, but in a configuration format.
//!
//! When [`BuildRequest::build`] is called, it will prepare its work directory in the target folder
//! and then start running the build process. A [`BuildContext`] is required to customize this
//! build process, containing a channel for progress updates and the build mode.
//!
//! The [`BuildMode`] is extremely important since it influences how the build is performed. Most
//! "normal" builds just use [`BuildMode::Base`], but we also support [`BuildMode::Fat`] and
//! [`BuildMode::Thin`]. These builds are used together to power the hot-patching and fast-linking
//! engine.
//! - BuildMode::Base: A normal build generated using `cargo rustc`
//! - BuildMode::Fat: A "fat" build where all dependency rlibs are merged into a static library
//! - BuildMode::Thin: A "thin" build that dynamically links against the artifacts produced by the "fat" build
//!
//! The BuildRequest is also responsible for writing the final build artifacts to disk. This includes
//!
//! - Writing the executable
//! - Processing assets from the artifact
//! - Writing any metadata or configuration files (Info.plist, AndroidManifest.xml)
//! - Bundle splitting (for wasm) and wasm-bindgen
//!
//! In some cases, the BuildRequest also handles the linking of the final executable. Specifically,
//! - For Android, we use `dx` as an opaque linker to dynamically find the true android linker
//! - For hotpatching, the CLI manually links the final executable with a stub file
//!
//! ## Build formats:
//!
//! We support building for the most popular platforms:
//! - Web via wasm-bindgen
//! - macOS via app-bundle
//! - iOS via app-bundle
//! - Android via gradle
//! - Linux via app-image
//! - Windows via exe, msi/msix
//!
//! Note that we are missing some setups that we *should* support:
//! - PWAs, WebWorkers, ServiceWorkers
//! - Web Extensions
//! - Linux via flatpak/snap
//!
//! There are some less popular formats that we might want to support eventually:
//! - TVOS, watchOS
//! - OpenHarmony
//!
//! Also, some deploy platforms have their own bespoke formats:
//! - Cloudflare workers
//! - AWS Lambda
//!
//! Currently, we defer most of our deploy-based bundling to Tauri bundle, though we should migrate
//! to just bundling everything ourselves. This would require us to implement code-signing which
//! is a bit of a pain, but fortunately a solved process (<https://github.com/rust-mobile/xbuild>).
//!
//! ## Build Structure
//!
//! Builds generally follow the same structure everywhere:
//! - A main executable
//! - Sidecars (alternate entrypoints, framewrok plugins, etc)
//! - Assets (images, fonts, etc)
//! - Metadata (Info.plist, AndroidManifest.xml)
//! - Glue code (java, kotlin, javascript etc)
//! - Entitlements for code-signing and verification
//!
//! We need to be careful to not try and put a "round peg in a square hole," but most platforms follow
//! the same pattern.
//!
//! As such, we try to assemble a build directory that's somewhat sensible:
//! - A main "staging" dir for a given app
//! - Per-profile dirs (debug/release)
//! - A platform dir (ie web/desktop/android/ios)
//! - The "bundle" dir which is basically the `.app` format or `wwww` dir.
//! - The "executable" dir where the main exe is housed
//! - The "assets" dir where the assets are housed
//! - The "meta" dir where stuff like Info.plist, AndroidManifest.xml, etc are housed
//!
//! There's also some "quirky" folders that need to be stable between builds but don't influence the
//! bundle itself:
//! - session_cache_dir which stores stuff like window position
//!
//! ### Windows / Linux:
//! <https://superuser.com/questions/749447/creating-a-single-file-executable-from-a-directory-in-windows>
//! Windows does not provide an AppImage format, so instead we're going build the same folder
//! structure as an AppImage, but when distributing, we'll create a .exe that embeds the resources
//! as an embedded .zip file. When the app runs, it will implicitly unzip its resources into the
//! Program Files folder. Any subsequent launches of the parent .exe will simply call the AppRun.exe
//! entrypoint in the associated Program Files folder.
//!
//! This is, in essence, the same as an installer, so we might eventually just support something like msi/msix
//! which functionally do the same thing but with a sleeker UI.
//!
//! This means no installers are required and we can bake an updater into the host exe.
//!
//! ## Handling asset lookups:
//! current_exe.join("assets")
//! ```
//! app.appimage/
//!     main.exe
//!     main.desktop
//!     package.json
//!     assets/
//!         logo.png
//! ```
//!
//! Since we support just a few locations, we could just search for the first that exists
//! - usr
//! - ../Resources
//! - assets
//! - Assets
//! - $cwd/assets
//!
//! ```
//! assets::root() ->
//!     mac -> ../Resources/
//!     ios -> ../Resources/
//!     android -> assets/
//!     server -> assets/
//!     liveview -> assets/
//!     web -> /assets/
//! root().join(bundled)
//! ```
//!
//! Every dioxus app can have an optional server executable which will influence the final bundle.
//! This is built in parallel with the app executable during the `build` phase and the progres/status
//! of the build is aggregated.
//!
//! The server will *always* be dropped into the `web` folder since it is considered "web" in nature,
//! and will likely need to be combined with the public dir to be useful.
//!
//! We do our best to assemble read-to-go bundles here, such that the "bundle" step for each platform
//! can just use the build dir
//!
//! When we write the AppBundle to a folder, it'll contain each bundle for each platform under the app's name:
//! ```
//! dog-app/
//!   build/
//!       web/
//!         server.exe
//!         assets/
//!           some-secret-asset.txt (a server-side asset)
//!         public/
//!           index.html
//!           assets/
//!             logo.png
//!       desktop/
//!          App.app
//!          App.appimage
//!          App.exe
//!          server/
//!              server
//!              assets/
//!                some-secret-asset.txt (a server-side asset)
//!       ios/
//!          App.app
//!          App.ipa
//!       android/
//!          App.apk
//!   bundle/
//!       build.json
//!       Desktop.app
//!       Mobile_x64.ipa
//!       Mobile_arm64.ipa
//!       Mobile_rosetta.ipa
//!       web.appimage
//!       web/
//!         server.exe
//!         assets/
//!             some-secret-asset.txt
//!         public/
//!             index.html
//!             assets/
//!                 logo.png
//!                 style.css
//! ```
//!
//! When deploying, the build.json file will provide all the metadata that dx-deploy will use to
//! push the app to stores, set up infra, manage versions, etc.
//!
//! The format of each build will follow the name plus some metadata such that when distributing you
//! can easily trim off the metadata.
//!
//! The idea here is that we can run any of the programs in the same way that they're deployed.
//!
//! ## Bundle structure links
//! - apple: <https://developer.apple.com/documentation/bundleresources/placing_content_in_a_bundle>
//! - appimage: <https://docs.appimage.org/packaging-guide/manual.html#ref-manual>
//!
//! ## Extra links
//! - xbuild: <https://github.com/rust-mobile/xbuild/blob/master/xbuild/src/command/build.rs>

use super::HotpatchModuleCache;
use crate::{
    opt::{process_file_to, AppManifest},
    WorkspaceRustcArgs,
};
use crate::{
    AndroidTools, BuildContext, BuildId, BundleFormat, DioxusConfig, LinkAction, Platform,
    Renderer, Result, RustcArgs, TargetArgs, Workspace, DX_RUSTC_WRAPPER_ENV_VAR,
};
use anyhow::{bail, Context};
use cargo_metadata::diagnostic::Diagnostic;
use cargo_toml::{Profile, Profiles, StripSetting};
use depinfo::RustcDepInfo;
use dioxus_cli_config::PRODUCT_NAME_ENV;
use dioxus_cli_config::{APP_TITLE_ENV, ASSET_ROOT_ENV};
use krates::{cm::TargetKind, NodeId};
use manganis::BundledAsset;
use rayon::prelude::{IntoParallelRefIterator, ParallelIterator};
use serde::Deserialize;
use std::{borrow::Cow, collections::VecDeque, ffi::OsString};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::SystemTime,
};
use target_lexicon::{Architecture, OperatingSystem, Triple};
use tempfile::TempDir;
use tokio::{io::AsyncBufReadExt, process::Command};

/// Default `--target`/`--sysroot` compiler flags for the `cc` crate.
fn default_target_flags_for(is_windows: bool, triple: &Triple, sysroot: &Path) -> Result<String> {
    if !is_windows {
        return Ok(String::new());
    }
    Ok(format!(
        "--target={} --sysroot=\"{}\"",
        super::OhosTools::sysroot_target(triple)?,
        sysroot.display()
    ))
}

/// Merge generated default compiler flags with a user-provided value.
///
/// Defaults come first and user flags come last so the compiler's last-wins
/// behaviour lets users override conflicting options.
fn merge_compiler_flags(default_flags: &str, user_value: Option<&str>) -> Option<String> {
    let default = default_flags.trim();
    let user = user_value.map(str::trim).filter(|value| !value.is_empty());
    match (default.is_empty(), user) {
        (false, Some(user)) => Some(format!("{default} {user}")),
        (false, None) => Some(default.to_string()),
        (true, Some(user)) => Some(user.to_string()),
        (true, None) => None,
    }
}

fn cc_env_key_with(
    var_base: &str,
    triple: &str,
    lookup: &impl Fn(&str) -> Option<String>,
) -> String {
    let triple_u = triple.replace('-', "_");
    let candidates = [
        format!("{var_base}_{triple}"),
        format!("{var_base}_{triple_u}"),
        format!("TARGET_{var_base}"),
        var_base.to_string(),
    ];
    candidates
        .iter()
        .find(|key| lookup(key).is_some())
        .cloned()
        .unwrap_or_else(|| format!("{var_base}_{triple}"))
}

fn cc_env_value_with(
    var_base: &str,
    triple: &str,
    lookup: &impl Fn(&str) -> Option<String>,
) -> (String, Option<String>) {
    let key = cc_env_key_with(var_base, triple, lookup);
    let value = lookup(&key);
    (key, value)
}

struct OhosEnvToolPaths {
    linker: PathBuf,
    cc: PathBuf,
    cxx: PathBuf,
    ar: PathBuf,
    ranlib: PathBuf,
    sdk_root: PathBuf,
    sdk_native: PathBuf,
    sysroot: PathBuf,
}

fn cargo_env_target_cfg(triple: &str, key: &str) -> String {
    format!("CARGO_TARGET_{}_{}", &triple.replace('-', "_"), key).to_uppercase()
}

fn ohos_env_vars_with(
    triple: &Triple,
    paths: &OhosEnvToolPaths,
) -> Result<Vec<(Cow<'static, str>, OsString)>> {
    ohos_env_vars_with_lookup(triple, paths, &|key| std::env::var(key).ok())
}

fn ohos_env_vars_with_lookup(
    triple: &Triple,
    paths: &OhosEnvToolPaths,
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<(Cow<'static, str>, OsString)>> {
    let triple_string = triple.to_string();

    tracing::debug!(
        r#"Using OpenHarmony:
        linker: {:?}
        target_cc: {:?}
        target_cxx: {:?}
        target_ar: {:?}
        target_ranlib: {:?}
        sdk_root: {:?}
        sdk_native: {:?}
        sysroot: {:?}
        "#,
        paths.linker,
        paths.cc,
        paths.cxx,
        paths.ar,
        paths.ranlib,
        paths.sdk_root,
        paths.sdk_native,
        paths.sysroot,
    );

    let cc_key = cc_env_key_with("CC", &triple_string, lookup);
    let cxx_key = cc_env_key_with("CXX", &triple_string, lookup);
    let ar_key = cc_env_key_with("AR", &triple_string, lookup);
    let ranlib_key = cc_env_key_with("RANLIB", &triple_string, lookup);
    let (cflags_key, cflags_value) = cc_env_value_with("CFLAGS", &triple_string, lookup);
    let (cxxflags_key, cxxflags_value) = cc_env_value_with("CXXFLAGS", &triple_string, lookup);

    let bindgen_clang_args_key = format!(
        "BINDGEN_EXTRA_CLANG_ARGS_{}",
        &triple_string.replace('-', "_")
    );
    let cargo_ar_key = cargo_env_target_cfg(&triple_string, "ar");
    let cargo_linker_key = cargo_env_target_cfg(&triple_string, "linker");
    let sysroot_target = crate::OhosTools::sysroot_target(triple)?;
    let bindgen_args = format!(
        "--sysroot={} -I{} -I{}",
        paths.sysroot.display(),
        paths
            .sysroot
            .join("usr")
            .join("include")
            .join(sysroot_target)
            .display(),
        paths.sysroot.join("usr").join("include").display(),
    );

    // On Windows `clang.exe` is a generic driver, so crates compiled through
    // the `cc` crate need the target/sysroot flags passed explicitly. Unix
    // setups use the SDK's target-prefixed wrapper scripts instead.
    let default_target_flags = default_target_flags_for(cfg!(windows), triple, &paths.sysroot)?;

    let mut env_vars: Vec<(Cow<'static, str>, OsString)> = vec![
        (cc_key.into(), paths.cc.clone().into_os_string()),
        (cxx_key.into(), paths.cxx.clone().into_os_string()),
        (ar_key.into(), paths.ar.clone().into_os_string()),
        (ranlib_key.into(), paths.ranlib.clone().into_os_string()),
        (cargo_ar_key.into(), paths.ar.clone().into_os_string()),
        (
            cargo_linker_key.into(),
            paths.linker.clone().into_os_string(),
        ),
        (
            "OHOS_NDK_HOME".into(),
            paths.sdk_native.clone().into_os_string(),
        ),
        (
            "OHOS_SDK_NATIVE".into(),
            paths.sdk_native.clone().into_os_string(),
        ),
        ("CLANG_PATH".into(), paths.cc.clone().into_os_string()),
        (bindgen_clang_args_key.into(), bindgen_args.into()),
    ];

    if let Some(flags) = merge_compiler_flags(&default_target_flags, cflags_value.as_deref()) {
        env_vars.push((cflags_key.into(), flags.into()));
    }
    if let Some(flags) = merge_compiler_flags(&default_target_flags, cxxflags_value.as_deref()) {
        env_vars.push((cxxflags_key.into(), flags.into()));
    }

    Ok(env_vars)
}

fn is_ohos_target_for(bundle: BundleFormat, triple: &Triple) -> bool {
    bundle == BundleFormat::Ohos || triple.to_string().ends_with("-ohos")
}

/// Resolve the build platform from `--platform`, `--bundle`, and `--target`.
///
/// `--bundle ohos` or a `*-ohos` target derives `Platform::Ohos` when no
/// explicit platform is given. Conflicting combinations (for example
/// `--platform ohos --bundle web`, or a non-OHOS platform with an OHOS target)
/// are rejected instead of being silently ignored.
pub(crate) fn resolve_build_platform(
    platform: Platform,
    bundle: Option<BundleFormat>,
    target: Option<&Triple>,
) -> Result<Platform> {
    let target_text = target.map(ToString::to_string);
    let target_ohos = target_text
        .as_deref()
        .is_some_and(|target| target.ends_with("-ohos"));
    let target_other = target_text
        .as_deref()
        .is_some_and(|target| !target.ends_with("-ohos"));
    let target_display = target_text.as_deref().unwrap_or_default();

    if platform == Platform::Ohos {
        if let Some(bundle) = bundle {
            if bundle != BundleFormat::Ohos {
                bail!(
                    "--platform ohos conflicts with --bundle {bundle}; use --bundle ohos or omit --bundle"
                );
            }
        }
        if target_other {
            bail!("--platform ohos conflicts with --target {target_display}; use a *-ohos target");
        }
    }
    if platform != Platform::Unknown && platform != Platform::Ohos && target_ohos {
        bail!(
            "--target {target_display} is an OpenHarmony target; use --platform ohos or omit --platform"
        );
    }
    if bundle == Some(BundleFormat::Ohos) && target_other {
        bail!(
            "--bundle ohos conflicts with --target {target_display}; use a *-ohos target or omit --bundle"
        );
    }
    if platform == Platform::Unknown {
        if let Some(bundle) = bundle {
            if bundle != BundleFormat::Ohos && target_ohos {
                bail!(
                    "--bundle {bundle} conflicts with --target {target_display}; use --bundle ohos or omit --bundle"
                );
            }
        }
    }
    if platform == Platform::Unknown
        && (bundle == Some(BundleFormat::Ohos) || (bundle.is_none() && target_ohos))
    {
        return Ok(Platform::Ohos);
    }
    Ok(platform)
}

fn linux_rpath_link_args(is_ohos: bool) -> Vec<String> {
    if is_ohos {
        return Vec::new();
    }
    vec![
        "-Clink-arg=-Wl,-rpath,$ORIGIN/../lib".to_string(),
        "-Clink-arg=-Wl,-rpath,$ORIGIN".to_string(),
    ]
}

/// Build the host-derived OpenHarmony triple used when neither an explicit
/// target nor a connected device determines the target.
///
/// Only architectures with a published OHOS target are accepted; unsupported
/// hosts return an error instead of silently falling back to the host triple.
pub(crate) fn host_ohos_triple(arch: Architecture) -> Result<Triple> {
    let target = super::ohos::ohos_host_target(arch)
        .ok_or_else(|| anyhow::anyhow!("Unsupported OpenHarmony host architecture: {arch:?}"))?;
    target
        .parse::<Triple>()
        .with_context(|| format!("failed to parse OpenHarmony triple {target}"))
}

/// This struct is used to plan the build process.
///
/// The point here is to be able to take in the user's config from the CLI without modifying the
/// arguments in place. Creating a buildplan "resolves" their config into a build plan that can be
/// introspected. For example, the users might not specify a "Triple" in the CLI but the triple will
/// be guaranteed to be resolved here.
///
/// Creating a buildplan also lets us introspect build requests and modularize our build process.
/// This will, however, lead to duplicate fields between the CLI and the build engine. This is fine
/// since we have the freedom to evolve the schema internally without breaking the API.
///
/// All updates from the build will be sent on a global "BuildProgress" channel.
#[derive(Clone)]
pub(crate) struct BuildRequest {
    pub(crate) workspace: Arc<Workspace>,
    pub(crate) config: DioxusConfig,
    pub(crate) crate_package: NodeId,
    pub(crate) crate_target: krates::cm::Target,
    pub(crate) profile: String,
    pub(crate) release: bool,
    pub(crate) bundle: BundleFormat,
    pub(crate) triple: Triple,
    pub(crate) device_name: Option<String>,
    pub(crate) should_codesign: bool,
    pub(crate) package: String,
    pub(crate) main_target: String,
    pub(crate) features: Vec<String>,
    pub(crate) rustflags: cargo_config2::Flags,
    pub(crate) extra_cargo_args: Vec<String>,
    pub(crate) extra_rustc_args: Vec<String>,
    pub(crate) all_features: bool,
    pub(crate) target_dir: PathBuf,
    pub(crate) skip_assets: bool,
    pub(crate) wasm_split: bool,
    pub(crate) debug_symbols: bool,
    pub(crate) keep_names: bool,
    pub(crate) inject_loading_scripts: bool,
    pub(crate) custom_linker: Option<PathBuf>,
    pub(crate) base_path: Option<String>,
    pub(crate) using_dioxus_explicitly: bool,
    pub(crate) apple_entitlements: Option<PathBuf>,
    pub(crate) apple_team_id: Option<String>,
    pub(crate) session_cache_dir: PathBuf,
    pub(crate) raw_json_diagnostics: bool,
    pub(crate) windows_subsystem: Option<String>,
}

/// dx can produce different "modes" of a build. A "regular" build is a "base" build. The Fat and Thin
/// modes are used together to achieve binary patching and linking.
///
/// Guide:
/// ----------
/// - Base: A normal build generated using `cargo rustc`, intended for production use cases
///
/// - Fat: A "fat" build with -Wl,-all_load and no_dead_strip, keeping *every* symbol in the binary.
///        Intended for development for larger up-front builds with faster link times and the ability
///        to binary patch the final binary. On WASM, this also forces wasm-bindgen to generate all
///        JS-WASM bindings, saving us the need to re-wasmbindgen the final binary.
///
/// - Thin: A "thin" build that dynamically links against the dependencies produced by the "fat" build.
///         This is generated by calling rustc *directly* and might be more fragile to construct, but
///         generates *much* faster than a regular base or fat build.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum BuildMode {
    /// A normal build generated using `cargo rustc`
    ///
    /// "run" indicates whether this build is intended to be run immediately after building.
    /// This means we try to capture the build environment, saving vars like `CARGO_MANIFEST_DIR`
    /// for the running executable.
    Base { run: bool },

    /// A "Fat" build generated with cargo rustc and dx as a custom linker without -Wl,-dead-strip
    Fat,

    /// A "thin" build generated with `rustc` directly and dx as a custom linker
    Thin {
        /// List of changed files causing this rebuild. Mostly used for diagnostics
        changed_files: Vec<PathBuf>,

        /// The ASLR slide of the running program, used to hardcode symbol jumps
        aslr_reference: u64,

        /// The captured RustcArgs for every crate in the workspace, collected by RUSTC_WORKSPACE_WRAPPER
        /// This is used for replaying rustc invocations for workspace hotpatching
        workspace_rustc_args: WorkspaceRustcArgs,

        /// Cumulative set of all workspace crates modified since the fat build.
        modified_crates: HashSet<String>,

        /// Cache of initial binary parsing which speeds up stub creation
        cache: Arc<HotpatchModuleCache>,
    },
}

/// The end result of a build.
///
/// Contains the final asset manifest, the executable, and metadata about the build.
/// Note that the `exe` might be stale and/or overwritten by the time you read it!
///
/// The patch cache is only populated on fat builds and then used for thin builds (see `BuildMode::Thin`).
#[derive(Clone, Debug)]
pub struct BuildArtifacts {
    pub(crate) root_dir: PathBuf,
    pub(crate) exe: PathBuf,
    pub(crate) workspace_rustc: WorkspaceRustcArgs,
    pub(crate) time_start: SystemTime,
    pub(crate) time_end: SystemTime,
    pub(crate) assets: AppManifest,
    pub(crate) mode: BuildMode,
    pub(crate) patch_cache: Option<Arc<HotpatchModuleCache>>,
    pub(crate) depinfo: RustcDepInfo,
    pub(crate) build_id: BuildId,
}

/// Validate a bundle identifier override: it must contain at least one `.`
/// and must not start or end with `.`, nor contain `..`.
fn valid_bundle_identifier(identifier: &str) -> bool {
    identifier.contains('.')
        && !identifier.starts_with('.')
        && !identifier.ends_with('.')
        && !identifier.contains("..")
}

/// OHOS bundle names require at least two dot-separated segments; each segment
/// must start with an ASCII letter and contain only ASCII letters, digits or
/// underscores.
fn valid_ohos_bundle_name(identifier: &str) -> bool {
    let segments: Vec<&str> = identifier.split('.').collect();
    if segments.len() < 2 {
        return false;
    }
    segments.iter().all(|segment| {
        let mut chars = segment.chars();
        match chars.next() {
            Some(start) if start.is_ascii_alphabetic() => {
                chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            _ => false,
        }
    })
}

/// Resolve the bundle identifier from an optional user override and the
/// platform-specific default.
///
/// Invalid OHOS overrides return an error so request planning fails early;
/// other platforms keep their logging fallback behavior.
fn resolve_bundle_identifier(
    override_id: Option<&str>,
    bundle: BundleFormat,
    executable_name: &str,
) -> Result<String> {
    use convert_case::{Case, Casing};

    if let Some(identifier) = override_id {
        if bundle == BundleFormat::Ohos {
            if valid_ohos_bundle_name(identifier) {
                return Ok(identifier.to_string());
            }
            bail!(
                "Invalid OpenHarmony bundle identifier {identifier:?}; expected at least two dot-separated segments starting with an ASCII letter and containing only ASCII letters, digits or '_'"
            );
        } else if valid_bundle_identifier(identifier) {
            return Ok(identifier.to_string());
        } else {
            tracing::error!(
                "Invalid bundle identifier: {identifier:?}. Must contain at least one '.' and not start/end with '.'. E.g. `com.example.app`"
            );
        }
    }

    if matches!(bundle, BundleFormat::Ohos) {
        // HarmonyOS bundle names are lower-case package identifiers; the
        // generic PascalCase default can fail bundle validation and signing.
        Ok(format!(
            "com.example.{}",
            executable_name.replace('-', "_").to_lowercase()
        ))
    } else {
        Ok(format!(
            "com.example.{}",
            executable_name.to_case(Case::Pascal)
        ))
    }
}

/// Resolve the platform-specific executable file name.
fn platform_exe_name_for(
    bundle: BundleFormat,
    operating_system: OperatingSystem,
    executable_name: &str,
    android_lib_name: impl FnOnce() -> String,
    ohos_lib_name: impl FnOnce() -> Result<String>,
) -> Result<String> {
    match bundle {
        // mac/ios are unixy and dont have an exe extension
        BundleFormat::MacOS | BundleFormat::Ios => Ok(executable_name.to_string()),

        // the server binary is always called "server" to avoid antivirus issues when the
        // binary name changes between builds (the folder name already identifies the project)
        BundleFormat::Server => Ok(match operating_system {
            OperatingSystem::Windows => "server.exe".to_string(),
            _ => "server".to_string(),
        }),

        BundleFormat::Windows => Ok(match operating_system {
            OperatingSystem::Windows => format!("{executable_name}.exe"),
            _ => executable_name.to_string(),
        }),

        // from the apk spec, the root exe is a shared library
        // defaults to "main" (libmain.so) per NativeActivity convention, overridable in Dioxus.toml
        BundleFormat::Android => {
            let lib_name = android_lib_name();
            Ok(format!("lib{lib_name}.so"))
        }
        BundleFormat::Ohos => Ok(format!("lib{}.so", ohos_lib_name()?)),

        // this will be wrong, I think, but not important?
        BundleFormat::Web => Ok(format!("{executable_name}_bg.wasm")),

        // todo: maybe this should be called AppRun?
        BundleFormat::Linux => Ok(executable_name.to_string()),
    }
}

/// Resolved OHOS template fields derived from the config and package metadata.
struct OhosManifestFields {
    description: String,
    app_name: String,
    version_name: String,
    icon: Option<PathBuf>,
    request_permissions: Vec<super::ohos_manifest::OhosPermissionEntry>,
    permission_reasons: Vec<super::ohos_manifest::OhosPermissionReason>,
    ohos_background_modes: Vec<String>,
    notification_scheme: String,
}

/// Resolve the config-driven fields rendered into the OHOS app templates.
fn resolve_ohos_manifest_fields(
    config: &DioxusConfig,
    package_description: Option<&str>,
    executable_name: &str,
    bundled_app_name: &str,
    crate_version: &str,
    crate_dir: &Path,
) -> Result<OhosManifestFields> {
    let app_name = super::ohos_manifest::ohos_app_name(config, bundled_app_name)?;
    let version_name = super::ohos_manifest::ohos_version_name(config, crate_version)?;
    let icon = super::ohos_manifest::ohos_icon_source(config, crate_dir)?;
    Ok(OhosManifestFields {
        description: ohos_default_description(package_description, executable_name),
        app_name: app_name.clone(),
        version_name,
        icon,
        request_permissions: super::ohos_manifest::ohos_permission_entries(config)?,
        permission_reasons: super::ohos_manifest::ohos_permission_reasons(config, &app_name)?,
        ohos_background_modes: super::ohos_manifest::ohos_background_modes(config)?,
        notification_scheme: super::ohos_manifest::ohos_notification_scheme(config)?,
    })
}

impl BuildRequest {
    /// Create a new build request.
    ///
    /// This method consolidates various inputs into a single source of truth. It combines:
    /// - Command-line arguments provided by the user.
    /// - The crate's `Cargo.toml`.
    /// - The `dioxus.toml` configuration file.
    /// - User-specific CLI settings.
    /// - The workspace metadata.
    /// - Host-specific details (e.g., Android tools, installed frameworks).
    /// - The intended target platform.
    ///
    /// Fields may be duplicated from the inputs to allow for autodetection and resolution.
    ///
    /// Autodetection is performed for unspecified fields where possible.
    ///
    /// Note: Build requests are typically created only when the CLI is invoked or when significant
    /// changes are detected in the `Cargo.toml` (e.g., features added or removed).
    pub(crate) async fn new(args: &TargetArgs, workspace: Arc<Workspace>) -> Result<Self> {
        let target_arg = args.target.clone();
        let platform = resolve_build_platform(args.platform, args.bundle, target_arg.as_ref())?;
        let crate_package = workspace.find_main_package(args.package.clone())?;

        let target_kinds = if args.example.is_some() {
            vec![TargetKind::Example]
        } else if matches!(platform, Platform::Ohos) {
            vec![TargetKind::CDyLib, TargetKind::Bin]
        } else {
            vec![TargetKind::Bin]
        };

        let main_package = &workspace.krates[crate_package];

        let target_name = args
            .example
            .clone()
            .or(args.bin.clone())
            .or_else(|| {
                if let Some(default_run) = &main_package.default_run {
                    return Some(default_run.to_string());
                }

                if matches!(platform, Platform::Ohos) {
                    let mobile_libraries = main_package
                        .targets
                        .iter()
                        .filter(|target| target.kind.contains(&TargetKind::CDyLib))
                        .collect::<Vec<_>>();

                    if mobile_libraries.len() == 1 {
                        return Some(mobile_libraries[0].name.clone());
                    }
                }

                let bin_count = main_package
                    .targets
                    .iter()
                    .filter(|x| target_kinds.iter().any(|kind| x.kind.contains(kind)))
                    .count();

                if bin_count != 1 {
                    return None;
                }

                main_package.targets.iter().find_map(|x| {
                    if target_kinds.iter().any(|kind| x.kind.contains(kind)) {
                        Some(x.name.clone())
                    } else {
                        None
                    }
                })
            })
            .unwrap_or(workspace.krates[crate_package].name.clone());

        // Use the main_target for the client + server build if it is set, otherwise use the target name for this
        // specific build. This is important for @client @server syntax so we use the client's output directory for the bundle.
        let main_target = args.client_target.clone().unwrap_or(target_name.clone());

        let crate_target = if matches!(platform, Platform::Ohos) {
            target_kinds.iter().find_map(|kind| {
                main_package.targets.iter().find(|target| {
                    target_name == target.name.as_str() && target.kind.contains(kind)
                })
            })
        } else {
            let target_kind = if args.example.is_some() {
                TargetKind::Example
            } else {
                TargetKind::Bin
            };
            main_package.targets.iter().find(|target| {
                target_name == target.name.as_str() && target.kind.contains(&target_kind)
            })
        }
        .with_context(|| {
            let target_of_kind = |kind| -> String {
                let filtered_packages = main_package
                    .targets
                    .iter()
                    .filter_map(|target| {
                        target.kind.contains(kind).then_some(target.name.as_str())
                    })
                    .collect::<Vec<_>>();
                filtered_packages.join(", ")
            };
            if let Some(example) = &args.example {
                let examples = target_of_kind(&TargetKind::Example);
                format!("Failed to find example {example}. \nAvailable examples are:\n{examples}")
            } else if let Some(bin) = &args.bin {
                let binaries = target_of_kind(&TargetKind::Bin);
                format!("Failed to find binary {bin}. \nAvailable binaries are:\n{binaries}")
            } else if matches!(platform, Platform::Ohos) {
                let library_targets = target_of_kind(&TargetKind::CDyLib);
                format!(
                    "Failed to find target {target_name}. \nAvailable binaries are:\n{}\nAvailable mobile libraries are:\n{}",
                    target_of_kind(&TargetKind::Bin),
                    library_targets
                )
            } else {
                format!("Failed to find target {target_name}. \nIt looks like you are trying to build dioxus in a library crate. \
                You either need to run dx from inside a binary crate or build a specific example with the `--example` flag. \
                Available examples are:\n{}", target_of_kind(&TargetKind::Example))
            }
        })?
        .clone();

        // Load config from Dioxus.toml and/or inline config in the target's source file.
        // Inline config in doc comments takes precedence over Dioxus.toml.
        let config = workspace
            .load_dioxus_config(crate_package, Some(crate_target.src_path.as_std_path()))?
            .unwrap_or_default();

        // We usually use the simulator unless --device is passed *or* a device is detected by probing.
        // For now, though, since we don't have probing, it just defaults to false
        // Tools like xcrun/adb can detect devices
        let device = args.device.clone();

        let using_dioxus_explicitly = main_package
            .dependencies
            .iter()
            .any(|dep| dep.name == "dioxus");

        /*
        Determine which features, triple, profile, etc to pass to the build.

        Most of the time, users should use `dx serve --<platform>` where the platform name directly
        corresponds to the feature in their cargo.toml. So,
        - `dx serve --web` will enable the `web` feature
        - `dx serve --mobile` will enable the `mobile` feature
        - `dx serve --desktop` will enable the `desktop` feature

        In this case, we set default-features to false and then add back the default features that
        aren't renderers, and then add the feature for the given renderer (ie web/desktop/mobile).
        We call this "no-default-features-stripped."

        There are a few cases where the user doesn't need to pass a platform.
        - they selected one via `dioxus = { features = ["web"] }`
        - they have a single platform in their default features `default = ["web"]`
        - there is only a single non-server renderer as a feature `web = ["dioxus/web"], server = ["dioxus/server"]`
        - they compose the super triple via triple + bundleformat + features

        Note that we only use the names of the features to correspond with the platform.
        Platforms are "super triples", meaning they contain information about
        - bundle format
        - target triple
        - how to serve
        - enabled features

        By default, the --platform presets correspond to:
        - web:          bundle(web), triple(wasm32), serve(http-serve), features("web")
        - desktop:      alias to mac/win/linux
        - mac:          bundle(mac), triple(host), serve(appbundle-open), features("desktop")
        - windows:      bundle(exefolder), triple(host), serve(run-exe), features("desktop")
        - linux:        bundle(appimage), triple(host), serve(run-exe), features("desktop")
        - ios:          bundle(ios), triple(arm64-apple-ios), serve(ios-simulator/xcrun), features("mobile")
        - android:      bundle(android), triple(arm64-apple-ios), serve(android-emulator/adb), features("mobile")
        - server:       bundle(server), triple(host), serve(run-exe), features("server") (and disables the client)
        - liveview:     bundle(liveview), triple(host), serve(run-exe), features("liveview")
        - unknown:      <auto or default to desktop>

        Fullstack usage is inferred from the presence of the fullstack feature or --fullstack.
        */
        let mut features = args.features.clone();
        let no_default_features = args.no_default_features;
        let all_features = args.all_features;
        let mut triple = target_arg;
        let mut renderer = args.renderer;
        let mut bundle_format = args.bundle;
        let mut platform_choice = platform;

        // the crate might be selecting renderers but the user also passes a renderer. this is weird
        // ie dioxus = { features = ["web"] } but also --platform desktop
        // anyways, we collect it here in the event we need it if platform is not specified.
        let dioxus_direct_renderer = Self::renderer_enabled_by_dioxus_dependency(main_package);
        let known_features_as_renderers = Self::features_that_enable_renderers(main_package);

        // The crate might enable multiple platforms or no platforms at
        // We collect all the platforms it enables first and then select based on the --platform arg
        let enabled_renderers = if no_default_features {
            vec![]
        } else {
            Self::enabled_cargo_toml_default_features_renderers(main_package)
        };

        // Try the easy autodetects.
        // - if the user has `dioxus = { features = ["web"] }`
        // - if the `default =["web"]` or `default = ["dioxus/web"]`
        // - if there's only one non-server platform ie `web = ["dioxus/web"], server = ["dioxus/server"]`
        // Only do this if we're explicitly using dioxus
        if matches!(platform_choice, Platform::Unknown) && using_dioxus_explicitly {
            let auto = dioxus_direct_renderer
                .or_else(|| {
                    if enabled_renderers.len() == 1 {
                        Some(enabled_renderers[0].clone())
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    // If multiple renderers are enabled, pick the first non-server one
                    if enabled_renderers.len() == 2
                        && enabled_renderers
                            .iter()
                            .any(|f| matches!(f.0, Renderer::Server))
                    {
                        return Some(
                            enabled_renderers
                                .iter()
                                .find(|f| !matches!(f.0, Renderer::Server))
                                .cloned()
                                .unwrap(),
                        );
                    }
                    None
                })
                .or_else(|| {
                    // Pick the first non-server feature in the cargo.toml
                    let non_server_features = known_features_as_renderers
                        .iter()
                        .filter(|f| f.1.as_str() != "server")
                        .collect::<Vec<_>>();
                    if non_server_features.len() == 1 {
                        Some(non_server_features[0].clone())
                    } else {
                        None
                    }
                });

            if let Some((direct, feature)) = auto {
                match direct {
                    _ if feature == "mobile" || feature == "dioxus/mobile" => {
                        bail!(
                            "Could not autodetect mobile platform. Use --ios, --android, or --ohos instead."
                        );
                    }
                    Renderer::Webview | Renderer::Native => {
                        if cfg!(target_os = "macos") {
                            platform_choice = Platform::MacOS;
                        } else if cfg!(target_os = "linux") {
                            platform_choice = Platform::Linux;
                        } else if cfg!(target_os = "windows") {
                            platform_choice = Platform::Windows;
                        }
                    }
                    Renderer::Server => platform_choice = Platform::Server,
                    Renderer::Liveview => platform_choice = Platform::Liveview,
                    Renderer::Web => platform_choice = Platform::Web,
                }
                renderer = renderer.or(Some(direct));
            }
        }

        // Set the super triple from the platform if it's provided.
        // Otherwise, we attempt to guess it from the rest of their inputs.
        match platform_choice {
            Platform::Unknown => {}

            Platform::Web => {
                if main_package.features.contains_key("web") && renderer.is_none() {
                    features.push("web".into());
                }
                renderer = renderer.or(Some(Renderer::Web));
                bundle_format = bundle_format.or(Some(BundleFormat::Web));
                triple = triple.or(Some("wasm32-unknown-unknown".parse()?));
            }
            Platform::MacOS => {
                if main_package.features.contains_key("desktop") && renderer.is_none() {
                    features.push("desktop".into());
                }
                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::MacOS));
                triple = triple.or(Some(Triple::host()));
            }
            Platform::Windows => {
                if main_package.features.contains_key("desktop") && renderer.is_none() {
                    features.push("desktop".into());
                }
                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::Windows));
                triple = triple.or(Some(Triple::host()));
            }
            Platform::Linux => {
                if main_package.features.contains_key("desktop") && renderer.is_none() {
                    features.push("desktop".into());
                }
                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::Linux));
                triple = triple.or(Some(Triple::host()));
            }
            Platform::Ios => {
                if main_package.features.contains_key("mobile") && renderer.is_none() {
                    features.push("mobile".into());
                }
                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::Ios));
                match device.is_some() {
                    // If targeting device, we want to build for the device which is always aarch64
                    true => triple = triple.or(Some("aarch64-apple-ios".parse()?)),

                    // If the host is aarch64, we assume the user wants to build for iOS simulator
                    false if matches!(Triple::host().architecture, Architecture::Aarch64(_)) => {
                        triple = triple.or(Some("aarch64-apple-ios-sim".parse()?))
                    }

                    // Otherwise, it's the x86_64 simulator, which is just x86_64-apple-ios
                    _ => triple = triple.or(Some("x86_64-apple-ios".parse()?)),
                }
            }
            Platform::Android => {
                if main_package.features.contains_key("mobile") && renderer.is_none() {
                    features.push("mobile".into());
                }

                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::Android));

                // maybe probe adb?
                if let Some(_device_name) = device.as_ref() {
                    if triple.is_none() {
                        triple = Some(
                            AndroidTools::current()
                                .context("Failed to get android tools")?
                                .autodetect_android_device_triple()
                                .await,
                        );
                    }
                } else {
                    triple = triple.or(Some({
                        match Triple::host().architecture {
                            Architecture::X86_32(_) => "i686-linux-android".parse()?,
                            Architecture::X86_64 => "x86_64-linux-android".parse()?,
                            Architecture::Aarch64(_) => "aarch64-linux-android".parse()?,
                            _ => "aarch64-linux-android".parse()?,
                        }
                    }));
                }
            }
            Platform::Ohos => {
                if main_package.features.contains_key("mobile") && renderer.is_none() {
                    features.push("mobile".into());
                }

                renderer = renderer.or(Some(Renderer::Webview));
                bundle_format = bundle_format.or(Some(BundleFormat::Ohos));
                resolve_bundle_identifier(
                    config.resolved_identifier(crate::config::BundlePlatform::Ohos),
                    BundleFormat::Ohos,
                    &target_name,
                )?;
                super::ohos_manifest::resolve_ohos_lib_name(
                    config.ohos.lib_name.as_deref(),
                    &target_name,
                )?;
                // Prefer the connected device's CPU ABI: hosts are usually
                // x86_64 while OHOS phones are arm64. Fall back to the host
                // architecture (emulator on x86_64) when no device is attached.
                let probed = if triple.is_none() {
                    super::get_ohos_tools()
                        .and_then(|tools| tools.autodetect_device_triple_for(device.as_deref()))
                } else {
                    None
                };
                triple = Some(super::choose_ohos_triple(triple, probed, || {
                    host_ohos_triple(Triple::host().architecture)
                })?);
            }
            Platform::Server => {
                if main_package.features.contains_key("server") && renderer.is_none() {
                    features.push("server".into());
                }
                renderer = renderer.or(Some(Renderer::Server));
                bundle_format = bundle_format.or(Some(BundleFormat::Server));
                triple = triple.or(Some(Triple::host()));
            }
            Platform::Liveview => {
                if main_package.features.contains_key("liveview") && renderer.is_none() {
                    features.push("liveview".into());
                }
                renderer = renderer.or(Some(Renderer::Liveview));
                bundle_format = bundle_format.or(Some(BundleFormat::Server));
                triple = triple.or(Some(Triple::host()));
            }
        }

        // If default features are enabled, we need to add the default features
        // which don't enable a renderer
        if !no_default_features {
            features.extend(Self::rendererless_features(main_package));
            features.dedup();
            features.sort();
        }

        // The triple will be the triple passed or the host if using dioxus.
        let triple = if using_dioxus_explicitly {
            triple.context("Could not automatically detect target triple")?
        } else {
            triple.unwrap_or(Triple::host())
        };

        // The bundle format will be the bundle format passed or the host.
        let bundle = if using_dioxus_explicitly {
            bundle_format.context("Could not automatically detect bundle format")?
        } else {
            bundle_format.unwrap_or(BundleFormat::host())
        };

        // Add any features required to turn on the client
        if let Some(renderer) = renderer {
            if let Some(feature) =
                Self::feature_for_platform_and_renderer(main_package, &triple, renderer)
            {
                features.push(feature);
                features.dedup();
            }
        }

        // Set the profile of the build if it's not already set
        // This is mostly used for isolation of builds (preventing thrashing) but also useful to have multiple performance profiles
        // We might want to move some of these profiles into dioxus.toml and make them "virtual".
        let profile = match args.profile.clone() {
            Some(profile) => profile,
            None => bundle.profile_name(args.release),
        };

        // Determine if we should codesign
        let should_codesign =
            args.codesign || device.is_some() || args.apple_entitlements.is_some();

        // Determining release mode is based on the profile, actually, so we need to check that
        let release = workspace.is_release_profile(&profile);

        // Determine the --package we'll pass to cargo.
        // todo: I think this might be wrong - we don't want to use main_package necessarily...
        let package = args
            .package
            .clone()
            .unwrap_or_else(|| main_package.name.clone());

        // Somethings we override are also present in the user's config.
        // If we can't get them by introspecting cargo, then we need to get them from the config
        //
        // This involves specifically two fields:
        // - The linker since we override it for Android and hotpatching
        // - RUSTFLAGS since we also override it for Android and hotpatching
        let cargo_config = cargo_config2::Config::load().unwrap();
        let mut custom_linker = cargo_config.linker(triple.to_string()).ok().flatten();
        let mut rustflags = cargo_config2::Flags::default();

        // Make sure to take into account the RUSTFLAGS env var and the CARGO_TARGET_<triple>_RUSTFLAGS
        for env in [
            "RUSTFLAGS".to_string(),
            format!("CARGO_TARGET_{triple}_RUSTFLAGS"),
        ] {
            if let Ok(flags) = std::env::var(env) {
                rustflags
                    .flags
                    .extend(cargo_config2::Flags::from_space_separated(&flags).flags);
            }
        }

        // Use the user's linker if the specify it at the target level
        if let Ok(target) = cargo_config.target(triple.to_string()) {
            if let Some(flags) = target.rustflags {
                rustflags.flags.extend(flags.flags);
            }
        }

        // When we do android builds we need to make sure we link against the android libraries
        // We also `--export-dynamic` to make sure we can do shenanigans like `dlsym` the `main` symbol
        if matches!(bundle, BundleFormat::Android) {
            rustflags.flags.extend([
                "-Clink-arg=-landroid".to_string(),
                "-Clink-arg=-llog".to_string(),
                "-Clink-arg=-lOpenSLES".to_string(),
                "-Clink-arg=-lc++abi".to_string(),
                "-Clink-arg=-Wl,--export-dynamic".to_string(),
                format!(
                    "-Clink-arg=-Wl,--sysroot={}",
                    workspace.android_tools()?.sysroot().display()
                ),
            ]);
        }

        // Make sure we set the sysroot for ios builds in the event the user doesn't have it set
        if matches!(bundle, BundleFormat::Ios)
            && matches!(
                triple.operating_system,
                target_lexicon::OperatingSystem::IOS(_)
            )
        {
            let xcode_path = Workspace::get_xcode_path()
                .await
                .unwrap_or_else(|| "/Applications/Xcode.app".to_string().into());

            let sysroot_location = match triple.environment {
                target_lexicon::Environment::Sim => xcode_path
                    .join("Platforms/iPhoneSimulator.platform/Developer/SDKs/iPhoneSimulator.sdk"),
                _ => {
                    // If the target has been determined as the iOS x86 simulator above
                    if triple.to_string() == "x86_64-apple-ios" {
                        xcode_path.join(
                            "Platforms/iPhoneSimulator.platform/Developer/SDKs/iPhoneSimulator.sdk",
                        )
                    } else {
                        xcode_path.join("Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk")
                    }
                }
            };

            if sysroot_location.exists() && !rustflags.flags.iter().any(|f| f == "-isysroot") {
                rustflags.flags.extend([
                    "-Clink-arg=-isysroot".to_string(),
                    format!("-Clink-arg={}", sysroot_location.display()),
                ]);
            }
        }

        // automatically set the getrandom backend for web builds if the user requested it
        if matches!(bundle, BundleFormat::Web) && args.wasm_js_cfg {
            rustflags.flags.extend(
                cargo_config2::Flags::from_space_separated(r#"--cfg getrandom_backend="wasm_js""#)
                    .flags,
            );
        }

        // If no custom linker is set, then android falls back to us as the linker
        if custom_linker.is_none() && bundle == BundleFormat::Android {
            let min_sdk_version = config.application.android_min_sdk_version.unwrap_or(28);
            custom_linker = Some(
                workspace
                    .android_tools()?
                    .android_cc(&triple, min_sdk_version),
            );
        }

        if custom_linker.is_none() && bundle == BundleFormat::Ohos {
            custom_linker = Some(workspace.ohos_tools()?.ohos_linker(&triple)?);
        }

        let target_dir = std::env::var("CARGO_TARGET_DIR")
            .ok()
            .map(PathBuf::from)
            .or_else(|| cargo_config.build.target_dir.clone())
            .unwrap_or_else(|| workspace.workspace_root().join("target"));

        // If the user provided a profile and wasm_split is enabled, we should check that LTO=true and debug=true
        if args.wasm_split {
            if let Some(profile_data) = workspace.cargo_toml.profile.custom.get(&profile) {
                use cargo_toml::{DebugSetting, LtoSetting};
                if matches!(profile_data.lto, Some(LtoSetting::None) | None) {
                    tracing::warn!(
                        "wasm-split requires LTO to be enabled in the profile. \
                        Please set `lto = true` in the `[profile.{profile}]` section of your Cargo.toml"
                    );
                }
                if matches!(profile_data.debug, Some(DebugSetting::None) | None) {
                    tracing::warn!(
                        "wasm-split requires debug symbols to be enabled in the profile. \
                        Please set `debug = true` in the `[profile.{profile}]` section of your Cargo.toml"
                    );
                }
            }
        }

        #[allow(deprecated)]
        let session_cache_dir = args
            .session_cache_dir
            .clone()
            .unwrap_or_else(|| TempDir::new().unwrap().into_path());

        let extra_rustc_args = shell_words::split(&args.rustc_args.clone().unwrap_or_default())
            .context("Failed to parse rustc args")?;

        let extra_cargo_args = shell_words::split(&args.cargo_args.clone().unwrap_or_default())
            .context("Failed to parse cargo args")?;

        tracing::debug!(
            r#"Target Info:
                • features: {features:?}
                • triple: {triple}
                • bundle format: {bundle:?}
                • session cache dir: {session_cache_dir:?}
                • linker: {custom_linker:?}
                • target_dir: {target_dir:?}"#,
        );

        Ok(Self {
            features,
            bundle,
            all_features,
            crate_package,
            crate_target,
            profile,
            triple,
            device_name: device,
            workspace,
            config,
            target_dir,
            custom_linker,
            extra_rustc_args,
            extra_cargo_args,
            release,
            package,
            main_target,
            rustflags,
            using_dioxus_explicitly,
            should_codesign,
            session_cache_dir,
            skip_assets: args.skip_assets,
            base_path: args.base_path.clone(),
            wasm_split: args.wasm_split,
            debug_symbols: args.debug_symbols,
            keep_names: args.keep_names,
            inject_loading_scripts: args.inject_loading_scripts,
            apple_entitlements: args.apple_entitlements.clone(),
            apple_team_id: args.apple_team_id.clone(),
            raw_json_diagnostics: args.raw_json_diagnostics,
            windows_subsystem: args.windows_subsystem.clone(),
        })
    }

    pub(crate) async fn prebuild(&self, ctx: &BuildContext) -> Result<()> {
        ctx.profile_phase("Prebuild");

        // Create the session cache directory
        let cache_dir = self.session_cache_dir();
        _ = std::fs::create_dir_all(&cache_dir);
        _ = std::fs::create_dir_all(self.rustc_wrapper_args_dir());
        _ = std::fs::create_dir_all(self.rustc_wrapper_args_scope_dir(&ctx.mode)?);
        _ = std::fs::File::create(self.link_err_file());
        _ = std::fs::File::create(self.link_args_file());
        _ = std::fs::File::create(self.windows_command_file());

        if !matches!(ctx.mode, BuildMode::Thin { .. }) {
            self.prepare_build_dir(ctx)?;
        }

        if !ctx.is_primary_build() {
            return Ok(());
        }

        // Run the tailwind build before bundling anything else
        _ = crate::TailwindCli::run_once(
            self.package_manifest_dir(),
            self.config.application.tailwind_input.clone(),
            self.config.application.tailwind_output.clone(),
        )
        .await;

        // We want to copy over the prebuilt OpenSSL binaries to ~/.dx/prebuilt/openssl-<version>
        // (Android only; OHOS uses rustls and has no OpenSSL dependency).
        if self.bundle == BundleFormat::Android {
            AndroidTools::unpack_prebuilt_openssl()?;
        }

        // Compile the Windows resource (.res) so it's ready to be linked in later
        if matches!(self.triple.operating_system, OperatingSystem::Windows) {
            if let Err(err) = self.write_winres() {
                if self.using_dioxus_explicitly {
                    tracing::warn!("Application may not have an icon: {err}");
                }
            }
        }

        Ok(())
    }

    pub(crate) async fn build(&self, ctx: BuildContext) -> Result<BuildArtifacts> {
        match &ctx.mode {
            // In hotpatch mode, we use the dedicated hotpatch flow
            BuildMode::Thin { .. } => self.compile_workspace_hotpatch(&ctx).await,

            // In base/fat mode, we do the full chain with a root `cargo rustc`
            BuildMode::Base { .. } | BuildMode::Fat => {
                let mut artifacts = self.cargo_build(&ctx).await?;

                ctx.profile_phase("Post-processing executable");
                self.post_process_executable(&artifacts).await?;

                ctx.profile_phase("Writing executable");
                self.write_executable(&ctx, &mut artifacts)
                    .await
                    .context("Failed to write executable")?;

                ctx.profile_phase("Writing frameworks");
                self.write_frameworks(&artifacts)
                    .await
                    .context("Failed to write frameworks")?;

                ctx.profile_phase("Writing assets");
                self.write_assets(&ctx, &artifacts.assets)
                    .await
                    .context("Failed to write assets")?;

                ctx.profile_phase("Writing metadata");
                self.write_metadata()
                    .await
                    .context("Failed to write metadata")?;

                ctx.profile_phase("Writing ffi");
                self.write_ffi_plugins(&ctx, &artifacts).await?;

                ctx.profile_phase("Running optimizer");
                self.optimize(&ctx)
                    .await
                    .context("Failed to optimize build")?;

                ctx.profile_phase("Running assemble");
                self.assemble(&ctx)
                    .await
                    .context("Failed to assemble build")?;

                ctx.profile_phase("Populating cache");
                self.fill_caches(&ctx, &mut artifacts).await?;

                tracing::debug!("Bundle created at {}", self.root_dir().display());

                Ok(artifacts)
            }
        }
    }

    /// Run the cargo build by assembling the build command and executing it.
    ///
    /// This method needs to be very careful with processing output since errors being swallowed will
    /// be very confusing to the user.
    ///
    /// This method is only meant to be run by fat/full builds - not by hotpatch builds
    pub async fn cargo_build(&self, ctx: &BuildContext) -> Result<BuildArtifacts> {
        let time_start = SystemTime::now();

        // If we forget to do this, then we won't get the linker args since rust skips the full build
        // We need to make sure to not react to this though, so the filemap must cache it
        _ = self.bust_fingerprint(ctx);

        // Extract the unit count of the crate graph so build_cargo has more accurate data
        // "Thin" builds only build the final exe, so we only need to build one crate
        let crate_count = match ctx.mode {
            BuildMode::Thin { .. } => 1,
            _ => self.get_unit_count_estimate(&ctx.mode).await,
        };

        // Spawn the `cargo rustc` or `rustc` command
        let mut child = self
            .cargo_build_command(&ctx.mode)?
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to spawn cargo build")?;

        // Direct rustc thin builds don't emit Cargo-style unit progress messages, so if we don't
        // advance the profiler here the entire compile winds up attributed to "Starting Build".
        ctx.status_starting_build(crate_count);

        let stdout = tokio::io::BufReader::new(child.stdout.take().unwrap());
        let stderr = tokio::io::BufReader::new(child.stderr.take().unwrap());
        let mut output_location: Option<PathBuf> = None;
        let mut stdout = stdout.lines();
        let mut stderr = stderr.lines();
        let mut units_compiled = 0;
        let mut emitting_error = false;

        loop {
            use cargo_metadata::Message;

            let line = tokio::select! {
                Ok(Some(line)) = stdout.next_line() => line,
                Ok(Some(line)) = stderr.next_line() => line,
                else => break,
            };

            // If raw JSON diagnostics are requested, relay the line directly
            if self.raw_json_diagnostics {
                println!("{}", line);
            }

            let Some(Ok(message)) = Message::parse_stream(std::io::Cursor::new(line)).next() else {
                continue;
            };

            match message {
                Message::BuildScriptExecuted(_) => units_compiled += 1,
                Message::CompilerMessage(msg) => ctx.status_build_diagnostic(msg.message),
                Message::TextLine(line) => {
                    // Handle the case where we're getting lines directly from rustc.
                    // These are in a different format than the normal cargo output, though I imagine
                    // this parsing code is quite fragile/sensitive to changes in cargo, cargo_metadata, rustc, etc.
                    #[derive(Deserialize)]
                    struct RustcArtifact {
                        artifact: PathBuf,
                        emit: String,
                    }

                    // These outputs look something like:
                    //
                    // { "artifact":"target/debug/deps/libdioxus_core-4f2a0b3c1e5f8b7c.rlib", "emit":"link" }
                    //
                    // There are other outputs like depinfo that we might be interested in the future.
                    if let Ok(artifact) = serde_json::from_str::<RustcArtifact>(&line) {
                        if artifact.emit == "link" {
                            output_location = Some(artifact.artifact);
                        }
                    }

                    // Handle direct rustc diagnostics
                    if let Ok(diag) = serde_json::from_str::<Diagnostic>(&line) {
                        ctx.status_build_diagnostic(diag);
                    }

                    // For whatever reason, if there's an error while building, we still receive the TextLine
                    // instead of an "error" message. However, the following messages *also* tend to
                    // be the error message, and don't start with "error:". So we'll check if we've already
                    // emitted an error message and if so, we'll emit all following messages as errors too.
                    //
                    // todo: This can lead to some really ugly output though, so we might want to look
                    // into a more reliable way to detect errors propagating out of the compiler. If
                    // we always wrapped rustc, then we could store this data somewhere in a much more
                    // reliable format.
                    if line.trim_start().starts_with("error:") {
                        emitting_error = true;
                    }

                    // Note that previous text lines might have set emitting_error to true
                    match emitting_error {
                        true => ctx.status_build_error(line),
                        false => ctx.status_build_message(line),
                    }
                }

                // Here, we record
                Message::CompilerArtifact(artifact) => {
                    units_compiled += 1;
                    let target_name = artifact.target.name.clone();
                    ctx.status_build_progress(
                        units_compiled,
                        crate_count,
                        target_name,
                        artifact.fresh,
                    );
                    if self.bundle == BundleFormat::Ohos && artifact.executable.is_none() {
                        let artifact_output = self.platform_exe_name().ok().and_then(|expected| {
                            artifact.filenames.iter().find_map(|path| {
                                path.file_name()
                                    .filter(|name| *name == expected.as_str())
                                    .map(|_| path.clone().into_std_path_buf())
                            })
                        });
                        if artifact_output.is_some() {
                            output_location = artifact_output;
                        }
                    } else {
                        output_location = artifact.executable.map(Into::into);
                    }
                }

                // todo: this can occasionally swallow errors, so we should figure out what exactly is going wrong
                //       since that is a really bad user experience.
                Message::BuildFinished(finished) if !finished.success => {
                    bail!(
                        "cargo build finished with errors for target: {} [{}]",
                        self.main_target,
                        self.triple
                    );
                }
                _ => {}
            }
        }

        // If there's any warnings from the linker, we should print them out
        self.print_linker_warnings(&output_location);

        // Load the captured rustc args from the rustc_workspace_wrapper
        let workspace_rustc_args = self.load_rustc_argset()?;

        let prefer_raw_ohos_cdylib = self.bundle == BundleFormat::Ohos
            && matches!(self.executable_type(), TargetKind::Lib | TargetKind::CDyLib)
            && matches!(ctx.mode, BuildMode::Base { .. });

        let direct_output = || {
            if matches!(self.executable_type(), TargetKind::Lib | TargetKind::CDyLib) {
                let Ok(platform_exe_name) = self.platform_exe_name() else {
                    return None;
                };
                let profile_dir = self
                    .target_dir
                    .join(self.triple.to_string())
                    .join(&self.profile);
                let direct = profile_dir.join(&platform_exe_name);
                if direct.exists() {
                    return Some(direct);
                }

                let in_deps = profile_dir.join("deps").join(&platform_exe_name);
                if in_deps.exists() {
                    return Some(in_deps);
                }
            }

            None
        };

        let exe = if self.bundle == BundleFormat::Ohos {
            if prefer_raw_ohos_cdylib {
                direct_output().or(output_location)
            } else {
                output_location.or_else(direct_output)
            }
        } else {
            output_location
        }
        .context(
            "Cargo build failed - no output location. Toggle tracing mode (press `t`) for more information.",
        )?;

        // Fat builds need to be linked with the fat linker. Would also like to link here for thin builds
        if matches!(ctx.mode, BuildMode::Fat) {
            self.run_fat_link(ctx, &exe, &workspace_rustc_args).await?;
        }

        // Asset extraction is starts bundle
        ctx.status_start_bundle();

        // Extract all linker metadata (assets, Android/iOS plugins, widget extensions) in a single pass.
        let assets = self.collect_assets_and_metadata(&exe, ctx).await?;

        let time_end = SystemTime::now();
        let mode = ctx.mode.clone();
        let depinfo = RustcDepInfo::from_file(&exe.with_extension("d")).unwrap_or_default();

        Ok(BuildArtifacts {
            time_end,
            exe,
            workspace_rustc: workspace_rustc_args,
            time_start,
            assets,
            mode,
            depinfo,
            root_dir: self.root_dir(),
            patch_cache: None,
            build_id: ctx.build_id,
        })
    }

    /// with our hotpatching setup since it uses linker interception.
    ///
    /// This is sadly a hack. I think there might be other ways of busting the fingerprint (rustc wrapper?)
    /// but that would require relying on cargo internals.
    ///
    /// This might stop working if/when cargo stabilizes contents-based fingerprinting.
    ///
    /// `dx` compiles everything with `--target` which ends up with a structure like:
    /// `target/<triple>/<profile>/.fingerprint/<package_name>-<hash>`
    ///
    /// Normally you can't rely on this structure (ie with `cargo build`) but the explicit
    /// target arg guarantees this will work.
    ///
    /// Each binary target has a fingerprinted location which we place under
    /// `target/dx/.args/name-hash.lib.json`
    ///
    /// The hash includes the various args profile info that provide entropy to disambiguate the crate.
    /// You might see `.args/serde-123.lib.json` in the same folder as `.args/serde-456.json` because
    /// they might have different config flags, different target triples, different opt levels, etc.
    /// Bust cargo fingerprints to force recompilation during the fat build.
    ///
    /// The tip crate is always busted so we get a fresh linker invocation. For workspace
    /// dependency crates, we check whether we already have cached rustc args in the scope
    /// directory from a previous run. If a crate's `<name>.lib.json` exists, its args are
    /// still valid and we skip busting so cargo can reuse its incremental artifacts. If the
    /// file is missing, we bust that crate's fingerprint to force the rustc wrapper to
    /// re-capture its args.
    fn bust_fingerprint(&self, ctx: &BuildContext) -> Result<()> {
        // Ensure the rustc args capture directory exists - only in fat/base builds.
        // This ensures we always capture fresh rustc args provided we're not hotpatching. This could
        // be annoying for regular dx build/bundle commands, but should generally be fine.
        // todo: think about how CI might interact with this if it's not persisting the dx folder
        if matches!(ctx.mode, BuildMode::Thin { .. }) {
            return Ok(());
        }

        // Always make sure the rustc arg dir is ready to receive rustc_wrapper emits
        _ = std::fs::create_dir_all(&self.rustc_wrapper_args_scope_dir(&ctx.mode)?)
            .context("Failed to create rustc wrapper args scope dir");

        // Only remove args in fat mode
        if !matches!(ctx.mode, BuildMode::Fat) {
            return Ok(());
        }

        // Always bust the tip crate.
        let mut bust = HashSet::new();
        bust.insert(self.package().name.clone());

        // Walk workspace deps of the tip crate. If we're missing cached args for any of
        // them, bust their fingerprint so the wrapper re-captures during this fat build.
        // Use the raw path (not canonicalized) since the scope dir may not exist yet.
        let scope_dir = self
            .rustc_wrapper_args_dir()
            .join(self.rustc_wrapper_scope_dir_name(&BuildMode::Fat)?);

        for dep_name in self.workspace_crate_dep_names() {
            if !scope_dir.join(format!("{dep_name}.lib.json")).exists() {
                bust.insert(dep_name);
            }
        }

        let fingerprint_dir = self.cargo_fingerprint_dir();
        for entry in std::fs::read_dir(&fingerprint_dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Some(fname) = entry.file_name().to_str() {
                if let Some((name, _)) = fname.rsplit_once('-') {
                    if bust.contains(name) {
                        _ = std::fs::remove_dir_all(entry.path());
                    }
                }
            }
        }

        Ok(())
    }

    /// Take the output of rustc and make it into the main exe of the bundle
    ///
    /// For wasm, we'll want to run `wasm-bindgen` to make it a wasm binary along with some other optimizations
    /// Other platforms we might do some stripping or other optimizations
    /// Move the executable to the workdir
    async fn write_executable(
        &self,
        ctx: &BuildContext,
        artifacts: &mut BuildArtifacts,
    ) -> Result<()> {
        match self.bundle {
            // Run wasm-bindgen on the wasm binary and set its output to be in the bundle folder
            // Also run wasm-opt on the wasm binary, and sets the index.html since that's also the "executable".
            //
            // The wasm stuff will be in a folder called "wasm" in the workdir.
            BundleFormat::Web => {
                self.bundle_web(ctx, &artifacts.exe, &mut artifacts.assets)
                    .await?;
            }

            // this will require some extra oomf to get the multi architecture builds...
            // for now, we just copy the exe into the current arch (which, sorry, is hardcoded for my m1)
            // we'll want to do multi-arch builds in the future, so there won't be *one* exe dir to worry about
            // eventually `exe_dir` and `main_exe` will need to take in an arch and return the right exe path
            //
            // todo(jon): maybe just symlink this rather than copy it?
            // we might want to eventually use the objcopy logic to handle this
            //
            // https://github.com/rust-mobile/xbuild/blob/master/xbuild/template/lib.rs
            // https://github.com/rust-mobile/xbuild/blob/master/apk/src/lib.rs#L19
            //
            // These are all super simple, just copy the exe into the folder
            // eventually, perhaps, maybe strip + encrypt the exe?
            BundleFormat::Android
            | BundleFormat::MacOS
            | BundleFormat::Windows
            | BundleFormat::Linux
            | BundleFormat::Ios
            | BundleFormat::Ohos
            | BundleFormat::Server => {
                std::fs::create_dir_all(self.exe_dir()?)?;
                std::fs::copy(&artifacts.exe, self.main_exe()?)?;
            }
        }

        Ok(())
    }

    /// Bundle shared libraries into the app's frameworks folder so they sit next to the binary
    /// at runtime and the dynamic loader can find them.
    ///
    /// Scans the captured linker arguments for `.dylib` and `.so` paths and copies each one
    /// into `frameworks_folder()`. In dev builds on unix/windows the copy is a symlink so
    /// rebuilds don't re-copy large files; release builds do a real copy for distribution.
    ///
    /// Also handles platform-specific extras:
    /// - **Android**: always creates the jniLibs framework dir, copies `libc++_shared.so`
    ///   when `-lc++_shared` appears in the link args, and copies prebuilt OpenSSL libs
    ///   (`libssl.so`, `libcrypto.so`) when the link args reference the OpenSSL directory.
    ///
    /// Note: Windows `.dll` bundling is not yet implemented — system DLLs should not be
    /// bundled, and we don't yet distinguish user DLLs from system ones.
    async fn write_frameworks(&self, artifacts: &BuildArtifacts) -> Result<()> {
        let framework_dir = self.frameworks_folder()?;

        // We use the rustc args for the tip crate `main.rs` because that's where the linking happens
        let link_args = artifacts.workspace_rustc.link_args.clone();

        // We have some prebuilt stuff that needs to be copied into the framework dir
        let openssl_dir = AndroidTools::openssl_lib_dir(&self.triple);
        let openssl_dir_disp = openssl_dir.display().to_string();

        for arg in &link_args {
            // todo - how do we handle windows dlls? we don't want to bundle the system dlls
            // for now, we don't do anything with dlls, and only use .dylibs and .so files

            // Write dylibs and dlls to the frameworks folder
            if arg.ends_with(".dylib") | arg.ends_with(".so") {
                let from = PathBuf::from(arg);
                let to = framework_dir.join(from.file_name().unwrap());

                // The main bundle artifact is written separately by `write_executable`.
                // On mobile bundles the frameworks folder can be the same directory as the main
                // executable, so copying or symlinking it here would overwrite the patched output.
                if self.bundle == BundleFormat::Ohos && to == self.main_exe()? {
                    continue;
                }

                _ = std::fs::remove_file(&to);

                tracing::debug!("Copying framework from {from:?} to {to:?}");

                _ = std::fs::create_dir_all(&framework_dir);

                // in dev and on normal oses, we want to symlink the file
                // otherwise, just copy it (since in release you want to distribute the framework)
                if cfg!(any(windows, unix)) && !self.release {
                    if self.bundle == BundleFormat::Ohos {
                        link_or_copy_dir(&from, &to).with_context(|| {
                            format!("Failed to link framework into bundle: {from:?} -> {to:?}")
                        })?;
                    } else {
                        #[cfg(windows)]
                        std::os::windows::fs::symlink_file(from, to).with_context(|| {
                            "Failed to symlink framework into bundle: {from:?} -> {to:?}"
                        })?;

                        #[cfg(unix)]
                        std::os::unix::fs::symlink(from, to).with_context(|| {
                            "Failed to symlink framework into bundle: {from:?} -> {to:?}"
                        })?;
                    }
                } else {
                    std::fs::copy(from, to)?;
                }
            }

            // Always create the framework dir for mobile shared libraries.
            if matches!(self.bundle, BundleFormat::Android | BundleFormat::Ohos) {
                _ = std::fs::create_dir_all(&framework_dir);
            }

            // On android, the c++_shared flag means we need to copy the libc++_shared.so precompiled
            // library to the jniLibs folder
            if self.bundle == BundleFormat::Android && arg.contains("-lc++_shared") {
                std::fs::copy(
                    self.workspace.android_tools()?.libcpp_shared(&self.triple),
                    framework_dir.join("libc++_shared.so"),
                )
                .with_context(|| "Failed to copy libc++_shared.so into bundle")?;
            }

            // Copy over libssl and libcrypto if they are present in the link args
            if self.bundle == BundleFormat::Android && arg.contains(openssl_dir_disp.as_str()) {
                let libssl_source = openssl_dir.join("libssl.so");
                let libcrypto_source = openssl_dir.join("libcrypto.so");
                let libssl_target = framework_dir.join("libssl.so");
                let libcrypto_target = framework_dir.join("libcrypto.so");
                std::fs::copy(&libssl_source, &libssl_target).with_context(|| {
                    format!("Failed to copy libssl.so into bundle\nfrom {libssl_source:?}\nto {libssl_target:?}")
                })?;
                std::fs::copy(&libcrypto_source, &libcrypto_target).with_context(
                    || format!("Failed to copy libcrypto.so into bundle\nfrom {libcrypto_source:?}\nto {libcrypto_target:?}"),
                )?;
            }
        }

        Ok(())
    }

    /// Collect assets and plugin metadata from the final executable in one pass
    ///
    /// This method extracts assets and FFI plugin metadata (Android/Swift) from the
    /// binary. Permissions are now read from Dioxus.toml, not extracted from the binary.
    pub async fn collect_assets_and_metadata(
        &self,
        exe: &Path,
        ctx: &BuildContext,
    ) -> Result<AppManifest> {
        use super::assets::extract_symbols_from_file;

        let skip_assets = self.skip_assets;
        let needs_android_artifacts = self.bundle == BundleFormat::Android;
        let needs_swift_packages = matches!(self.bundle, BundleFormat::Ios | BundleFormat::MacOS);
        let needs_ohos_plugins = self.bundle == BundleFormat::Ohos;

        if skip_assets && !needs_android_artifacts && !needs_swift_packages && !needs_ohos_plugins {
            return Ok(AppManifest::new());
        }

        ctx.status_extracting_assets();

        let mut manifest = extract_symbols_from_file(exe).await?;

        if matches!(self.bundle, BundleFormat::Web)
            && matches!(ctx.mode, BuildMode::Base { .. } | BuildMode::Fat)
        {
            if let Some(dir) = self.user_public_dir() {
                for entry in walkdir::WalkDir::new(&dir)
                    .into_iter()
                    .filter_map(|e| e.ok())
                    .filter(|e| e.file_type().is_file())
                {
                    let from = entry.path().to_path_buf();
                    let relative_path = from.strip_prefix(&dir).unwrap();
                    let to = format!("../{}", relative_path.display());
                    manifest.insert_asset(BundledAsset::new(
                        from.to_string_lossy().as_ref(),
                        to.as_str(),
                        manganis_core::AssetOptions::builder()
                            .with_hash_suffix(false)
                            .into_asset_options(),
                    ));
                }
            }
        }

        Ok(manifest)
    }

    fn verify_tooling_ohos(&self) -> Result<()> {
        let tools = self.workspace.ohos_tools()?;
        let hdc = tools.hdc();
        let hvigorw = tools.hvigorw();
        let ohpm = tools.ohpm();
        verify_ohos_tooling_with(
            &tools,
            &self.triple,
            hdc,
            hvigorw,
            ohpm,
            is_executable_path,
            is_directory_path,
        )
    }

    /// Copy the assets out of the manifest and into the target location
    ///
    /// Should be the same on all platforms - just copy over the assets from the manifest into the output directory
    async fn write_assets(&self, ctx: &BuildContext, assets: &AppManifest) -> Result<()> {
        // Server doesn't need assets - web will provide them
        if !ctx.is_primary_build() {
            return Ok(());
        }

        let asset_dir = self.bundle_asset_dir();

        // First, clear the asset dir of any files that don't exist in the new manifest
        _ = std::fs::create_dir_all(&asset_dir);

        // Create a set of all the paths that new files will be bundled to
        let mut keep_bundled_output_paths: HashSet<_> = assets
            .unique_assets()
            .map(|a| asset_dir.join(a.bundled_path()))
            .collect();

        // The CLI creates a .manifest.json file in the asset dir to keep track of the assets and
        // other build metadata. If we can't parse this file (or the CLI version changed), then we
        // want to re-copy all the assets rather than trying to do an incremental update.
        let clear_cache = self
            .load_bundle_manifest()
            .map(|manifest| manifest.cli_version != crate::VERSION.as_str())
            .unwrap_or(true);
        if clear_cache {
            keep_bundled_output_paths.clear();
        }

        tracing::trace!(
            "Keeping bundled output paths: {:#?}",
            keep_bundled_output_paths
        );

        // todo(jon): we also want to eventually include options for each asset's optimization and compression, which we currently aren't
        let mut assets_to_transfer = vec![];

        // Queue the bundled assets (skip sidecar assets that require special processing)
        for bundled in assets.unique_assets() {
            let from = PathBuf::from(bundled.absolute_source_path());
            let to = asset_dir.join(bundled.bundled_path());

            // prefer to log using a shorter path relative to the workspace dir by trimming the workspace dir
            let from_ = from
                .strip_prefix(self.workspace_dir())
                .unwrap_or(from.as_path());
            let to_ = from
                .strip_prefix(self.workspace_dir())
                .unwrap_or(to.as_path());

            tracing::debug!("Copying asset {from_:?} to {to_:?}");
            assets_to_transfer.push((from, to, *bundled.options()));
        }

        let asset_count = assets_to_transfer.len();
        let started_processing = AtomicUsize::new(0);
        let copied = AtomicUsize::new(0);

        // Parallel Copy over the assets and keep track of progress with an atomic counter
        let progress = ctx.clone();
        let ws_dir = self.workspace_dir();
        let esbuild_path = crate::esbuild::Esbuild::path_if_installed();

        // Optimizing assets is expensive and blocking, so we do it in a tokio spawn blocking task
        tokio::task::spawn_blocking(move || {
            assets_to_transfer
                .par_iter()
                .try_for_each(|(from, to, options)| {
                    let processing = started_processing.fetch_add(1, Ordering::SeqCst);
                    let from_ = from.strip_prefix(&ws_dir).unwrap_or(from);
                    tracing::trace!(
                        "Starting asset copy {processing}/{asset_count} from {from_:?}"
                    );

                    let res = process_file_to(options, from, to, esbuild_path.as_deref());
                    if let Err(err) = res.as_ref() {
                        tracing::error!("Failed to copy asset {from:?}: {err}");
                    }

                    progress.status_copied_asset(
                        copied.fetch_add(1, Ordering::SeqCst),
                        asset_count,
                        from.to_path_buf(),
                    );

                    res.map(|_| ())
                })
        })
        .await
        .map_err(|e| anyhow::anyhow!("A task failed while trying to copy assets: {e}"))??;

        // Remove the wasm dir if we packaged it to an "asset"-type app
        if self.should_bundle_to_asset() {
            _ = std::fs::remove_dir_all(self.wasm_bindgen_out_dir());
        }

        // Write the version file so we know what version of the optimizer we used
        self.write_app_manifest(assets).await?;

        Ok(())
    }

    /// Assemble the `cargo rustc` / `rustc` command
    ///
    /// When building fat/base binaries, we use `cargo rustc`.
    /// When building thin binaries, we use `rustc` directly.
    ///
    /// When processing the output of this command, you need to make sure to handle both cases which
    /// both have different formats (but with json output for both).
    fn cargo_build_command(&self, build_mode: &BuildMode) -> Result<Command> {
        match build_mode {
            // We're assembling rustc directly, so we need to be *very* careful. Cargo sets rustc's
            // env up very particularly, and we want to match it 1:1 but with some changes.
            //
            // To do this, we reset the env completely, and then pass every env var that the original
            // rustc process had 1:1.
            //
            // We need to unset a few things, like the RUSTC wrappers and then our special env var
            // indicating that dx itself is the compiler. If we forget to do this, then the compiler
            // ends up doing some recursive nonsense and dx is trying to link instead of compiling.
            //
            // todo: maybe rustc needs to be found on the FS instead of using the one in the path?
            BuildMode::Thin {
                workspace_rustc_args,
                ..
            } => {
                let rustc_args = workspace_rustc_args
                    .rustc_args
                    .get(&format!("{}.bin", self.tip_crate_name()))
                    .context("Missing rustc args for tip crate")?;

                let mut cmd = Command::new("rustc");
                cmd.current_dir(self.workspace_dir());
                cmd.env_clear();
                cmd.args(rustc_args.args[1..].iter());
                cmd.env_remove("RUSTC_WORKSPACE_WRAPPER");
                cmd.env_remove("RUSTC_WRAPPER");
                cmd.env_remove(DX_RUSTC_WRAPPER_ENV_VAR);
                cmd.envs(
                    self.cargo_build_env_vars(build_mode)?
                        .iter()
                        .map(|(k, v)| (k.as_ref(), v)),
                );
                cmd.arg(format!("-Clinker={}", Workspace::path_to_dx()?.display()));

                if self.is_wasm_or_wasi() {
                    cmd.arg("-Crelocation-model=pic");
                }

                cmd.envs(rustc_args.envs.iter().cloned());

                Ok(cmd)
            }

            // For Base and Fat builds, we use a regular cargo setup, but we intercept rustc for
            // workspace member crates to capture their args/envs for hot-patching.
            //
            // We use RUSTC_WORKSPACE_WRAPPER which wraps only workspace member crates, letting us
            // capture per-crate args without interfering with external dependency compilation. Note
            // that this will also separate dx from cargo/clippy/check because the path to dx ends up
            // being used in the hash check. This means dx's output is always reliable!
            //
            // We've also had a number of issues with incorrect canonicalization when passing paths
            // through envs on windows, hence the frequent use of dunce::canonicalize.
            _ => {
                let mut cmd = Command::new("cargo");

                let env = self.cargo_build_env_vars(build_mode)?;
                let args = self.cargo_build_arguments(build_mode);

                tracing::trace!("Building with cargo rustc");
                for e in env.iter() {
                    tracing::trace!(": {}={}", e.0, e.1.to_string_lossy());
                }
                for a in args.iter() {
                    tracing::trace!(": {}", a);
                }

                cmd.arg("rustc")
                    .current_dir(self.crate_dir())
                    .arg("--message-format")
                    .arg("json-diagnostic-rendered-ansi")
                    .args(args)
                    .envs(env.iter().map(|(k, v)| (k.as_ref(), v)));

                // Set the folder where dx will write its captured rustc args for replay.
                // Use the scoped directory so different build configurations (triples,
                // profiles, etc.) don't collide.
                cmd.env(
                    DX_RUSTC_WRAPPER_ENV_VAR,
                    dunce::canonicalize(self.rustc_wrapper_args_scope_dir(build_mode)?)
                        .context("Failed to canonicalize rustc wrapper args dir")?,
                );

                // And then set the wrapper itself as dx. This will ensure both that dx captures the
                // rustc args and the output hashes will not conflict with non-dx tools (cargo includes
                // the RUSTC_WORKSPACE_WRAPPER value *in the artifact hash*)
                cmd.env("RUSTC_WORKSPACE_WRAPPER", Workspace::path_to_dx()?);

                Ok(cmd)
            }
        }
    }

    /// Create a list of arguments for cargo builds
    ///
    /// We always use `cargo rustc` *or* `rustc` directly. This means we can pass extra flags like
    /// `-C` arguments directly to the compiler.
    #[allow(clippy::vec_init_then_push)]
    pub(crate) fn cargo_build_arguments(&self, build_mode: &BuildMode) -> Vec<String> {
        let mut cargo_args = Vec::with_capacity(4);

        // Set the `--config profile.{profile}.{key}={value}` flags for the profile, filling in adhoc profile
        cargo_args.extend(self.profile_args());

        // Add required profile flags. --release overrides any custom profiles.
        cargo_args.push("--profile".to_string());
        cargo_args.push(self.profile.to_string());

        // Pass the appropriate target to cargo. We *always* specify a target which is somewhat helpful for preventing thrashing
        cargo_args.push("--target".to_string());
        cargo_args.push(self.triple.to_string());

        // We always run in verbose since the CLI itself is the one doing the presentation
        cargo_args.push("--verbose".to_string());

        // Always push --no-default-features
        cargo_args.push("--no-default-features".to_string());

        if self.all_features {
            cargo_args.push("--all-features".to_string());
        }

        if !self.features.is_empty() {
            cargo_args.push("--features".to_string());
            cargo_args.push(self.features.join(" "));
        }

        // We *always* set the package since that's discovered from cargo metadata
        cargo_args.push(String::from("-p"));
        cargo_args.push(self.package.clone());

        // Set the executable
        if self.bundle == BundleFormat::Ohos {
            match self.executable_type() {
                TargetKind::Bin => {
                    cargo_args.push("--bin".to_string());
                    cargo_args.push(self.executable_name().to_string());
                }
                TargetKind::Lib | TargetKind::CDyLib => {
                    cargo_args.push("--lib".to_string());
                }
                TargetKind::Example => {
                    cargo_args.push("--example".to_string());
                    cargo_args.push(self.executable_name().to_string());
                }
                _ => {}
            };
        } else {
            match self.executable_type() {
                TargetKind::Bin => cargo_args.push("--bin".to_string()),
                TargetKind::Lib => cargo_args.push("--lib".to_string()),
                TargetKind::Example => cargo_args.push("--example".to_string()),
                _ => {}
            };
            cargo_args.push(self.executable_name().to_string());
        }

        // Set offline/locked/frozen
        let lock_opts = crate::verbosity_or_default();
        if lock_opts.frozen {
            cargo_args.push("--frozen".to_string());
        }
        if lock_opts.locked {
            cargo_args.push("--locked".to_string());
        }
        if lock_opts.offline {
            cargo_args.push("--offline".to_string());
        }

        // Merge in extra args. Order shouldn't really matter.
        cargo_args.extend(self.extra_cargo_args.clone());
        cargo_args.push("--".to_string());
        cargo_args.extend(self.extra_rustc_args.clone());

        // On windows, we pass /SUBSYSTEM:WINDOWS to prevent a console from appearing
        if matches!(self.bundle, BundleFormat::Windows)
            && !self
                .rustflags
                .flags
                .iter()
                .any(|f| f.starts_with("-Clink-arg=/SUBSYSTEM:"))
        {
            let subsystem = self
                .windows_subsystem
                .clone()
                .unwrap_or_else(|| "WINDOWS".to_string());

            cargo_args.push(format!("-Clink-arg=/SUBSYSTEM:{}", subsystem));
            // We also need to set the entry point to mainCRTStartup to avoid windows looking
            // for a WinMain function
            cargo_args.push("-Clink-arg=/ENTRY:mainCRTStartup".to_string());
        }

        // The bundle splitter needs relocation data to create a call-graph.
        // This will automatically be erased by wasm-opt during the optimization step.
        if self.bundle == BundleFormat::Web && self.wasm_split {
            cargo_args.push("-Clink-args=--emit-relocs".to_string());
        }

        // dx links android, thin builds, and fat builds with a custom linker.
        // Note: We don't intercept Darwin Base builds since Swift plugins are compiled as dynamic
        // frameworks that load at runtime, not linked statically into the binary.
        //
        // OpenHarmony Base builds should use the platform clang directly. Wrapping them through
        // the dx linker currently produces a relinked `.so` that differs from Cargo's raw cdylib
        // output and drops the NAPI registration glue needed by `openharmony-ability`.
        let use_dx_linker = if self.bundle == BundleFormat::Ohos {
            matches!(build_mode, BuildMode::Thin { .. } | BuildMode::Fat)
        } else {
            self.custom_linker.is_some()
                || matches!(build_mode, BuildMode::Thin { .. } | BuildMode::Fat)
        };

        if use_dx_linker {
            cargo_args.push(format!(
                "-Clinker={}",
                Workspace::path_to_dx().expect("can't find dx").display()
            ));
        }

        // for debuggability, we need to make sure android studio can properly understand our build
        // https://stackoverflow.com/questions/68481401/debugging-a-prebuilt-shared-library-in-android-studio
        if self.bundle == BundleFormat::Android {
            cargo_args.push("-Clink-arg=-Wl,--build-id=sha1".to_string());
        }

        // Handle frameworks/dylibs by setting the rpath
        // This is dependent on the bundle structure - iOS uses a flat structure while macOS uses nested
        // todo: we need to figure out what to do for windows
        match self.triple.operating_system {
            OperatingSystem::Darwin(_) | OperatingSystem::MacOSX { .. } => {
                // macOS: App.app/Contents/MacOS/exe -> ../Frameworks/
                cargo_args.push("-Clink-arg=-Wl,-rpath,@executable_path/../Frameworks".to_string());
                cargo_args.push("-Clink-arg=-Wl,-rpath,@executable_path".to_string());
            }
            OperatingSystem::IOS(_) => {
                // iOS: App.app/exe -> Frameworks/ (flat bundle structure)
                cargo_args.push("-Clink-arg=-Wl,-rpath,@executable_path/Frameworks".to_string());
                cargo_args.push("-Clink-arg=-Wl,-rpath,@executable_path".to_string());
            }
            OperatingSystem::Linux => {
                cargo_args.extend(linux_rpath_link_args(self.is_ohos_target()));
            }
            OperatingSystem::Windows => {
                if let Some((search_path, link_spec)) = self.winres_linker_args() {
                    cargo_args.extend(["-L".to_string(), search_path, "-l".to_string(), link_spec]);
                }
            }
            _ => {}
        }

        // Our fancy hot-patching engine needs a lot of customization to work properly.
        //
        // These args are mostly intended to be passed when *fat* linking but are generally fine to
        // pass for both fat and thin linking.
        //
        // We need save-temps and no-dead-strip in both cases though. When we run `cargo rustc` with
        // these args, they will be captured and re-ran for the fast compiles in the future, so whatever
        // we set here will be set for all future hot patches too.
        if matches!(build_mode, BuildMode::Thin { .. } | BuildMode::Fat) {
            // rustc gives us some portable flags required:
            // - link-dead-code: prevents rust from passing -dead_strip to the linker since that's the default.
            // - save-temps=true: keeps the incremental object files around, which we need for manually linking.
            cargo_args.extend_from_slice(&[
                "-Csave-temps=true".to_string(),
                "-Clink-dead-code".to_string(),
            ]);

            // We need to set some extra args that ensure all symbols make it into the final output
            // and that the linker doesn't strip them out.
            //
            // This basically amounts of -all_load or --whole-archive, depending on the linker.
            // We just assume an ld-like interface on macos and a gnu-ld interface elsewhere.
            //
            // macOS/iOS use ld64 but through the `cc` interface.
            // cargo_args.push("-Clink-args=-Wl,-all_load".to_string());
            //
            // Linux and Android fit under this umbrella, both with the same clang-like entrypoint
            // and the gnu-ld interface.
            //
            // cargo_args.push("-Clink-args=-Wl,--whole-archive".to_string());
            //
            // If windows -Wl,--whole-archive is required since it follows gnu-ld convention.
            // There might be other flags on windows - we haven't tested windows thoroughly.
            //
            // cargo_args.push("-Clink-args=-Wl,--whole-archive".to_string());
            // https://learn.microsoft.com/en-us/cpp/build/reference/wholearchive-include-all-library-object-files?view=msvc-170
            //
            // ------------------------------------------------------------
            //
            // if web, -Wl,--whole-archive is required since it follows gnu-ld convention.
            //
            // We also use --no-gc-sections and --export-table and --export-memory  to push
            // said symbols into the export table.
            //
            // We use --emit-relocs to build up a solid call graph.
            //
            // rust uses its own wasm-ld linker which can be found here (it's just gcc-ld with a `-target wasm` flag):
            // - ~/.rustup/toolchains/stable-aarch64-apple-darwin/lib/rustlib/aarch64-apple-darwin/bin/gcc-ld
            // - ~/.rustup/toolchains/stable-aarch64-apple-darwin/lib/rustlib/aarch64-apple-darwin/bin/gcc-ld/wasm-ld
            //
            // Note that we can't use --export-all, unfortunately, since some symbols are internal
            // to wasm-bindgen and exporting them causes the JS generation to fail.
            //
            // We are basically replicating what emscripten does here with its dynamic linking
            // approach where the MAIN_MODULE is very "fat" and exports the necessary arguments
            // for the side modules to be linked in. This guide is really helpful:
            //
            // https://github.com/WebAssembly/tool-conventions/blob/main/DynamicLinking.md
            //
            // The tricky one is -Ctarget-cpu=mvp, which prevents rustc from generating externref
            // entries.
            //
            // https://blog.rust-lang.org/2024/09/24/webassembly-targets-change-in-default-target-features/#disabling-on-by-default-webassembly-proposals
            //
            // It's fine that these exist in the base module but not in the patch.
            if matches!(
                self.triple.architecture,
                target_lexicon::Architecture::Wasm32 | target_lexicon::Architecture::Wasm64
            ) || self.triple.operating_system == OperatingSystem::Wasi
            {
                // cargo_args.push("-Ctarget-cpu=mvp".into()); // disabled due to changes in wasm-bindgne
                cargo_args.push("-Clink-arg=--no-gc-sections".into());
                cargo_args.push("-Clink-arg=--growable-table".into());
                cargo_args.push("-Clink-arg=--export-table".into());
                cargo_args.push("-Clink-arg=--export-memory".into());
                cargo_args.push("-Clink-arg=--emit-relocs".into());
                cargo_args.push("-Clink-arg=--export=__stack_pointer".into());
                cargo_args.push("-Clink-arg=--export=__heap_base".into());
                cargo_args.push("-Clink-arg=--export=__data_end".into());
            }
        }

        cargo_args
    }

    pub(crate) fn cargo_build_env_vars(
        &self,
        build_mode: &BuildMode,
    ) -> Result<Vec<(Cow<'static, str>, OsString)>> {
        let mut env_vars = vec![];

        // Make sure to set all the crazy android flags. Cross-compiling is hard, man.
        if self.bundle == BundleFormat::Android {
            env_vars.extend(self.android_env_vars()?);
        };

        // Always bake the product name into the binary so bundled apps can find their assets
        // at runtime regardless of build profile (the asset directory structure uses the product name).
        env_vars.push((PRODUCT_NAME_ENV.into(), self.bundled_app_name().into()));

        if self.bundle == BundleFormat::Ohos {
            env_vars.extend(self.ohos_env_vars()?);
        };

        // If this is a release build, bake the base path and title into the binary with env vars.
        // todo: should we even be doing this? might be better being a build.rs or something else.
        if self.release {
            if let Some(base_path) = self.trimmed_base_path() {
                env_vars.push((ASSET_ROOT_ENV.into(), base_path.to_string().into()));
            }
            env_vars.push((
                APP_TITLE_ENV.into(),
                self.config.web.app.title.clone().into(),
            ));
        }

        // Assemble the rustflags by peering into the `.cargo/config.toml` file
        let rust_flags = self.rustflags.clone();

        // Set the rust flags for the build if they're not empty.
        if !rust_flags.flags.is_empty() {
            env_vars.push((
                "RUSTFLAGS".into(),
                rust_flags
                    .encode_space_separated()
                    .context("Failed to encode RUSTFLAGS")?
                    .into(),
            ));
        }

        // If we're either zero-linking or using a custom linker, make `dx` itself do the linking.
        // Note: We don't intercept Darwin Base builds since Swift plugins are compiled as dynamic
        // frameworks that load at runtime, not linked statically into the binary.
        //
        // OpenHarmony Base builds link directly with the platform clang; going through the dx
        // linker relinks the cdylib and drops the NAPI registration glue (see
        // `cargo_build_arguments`).
        let use_dx_linker = if self.bundle == BundleFormat::Ohos {
            matches!(build_mode, BuildMode::Thin { .. } | BuildMode::Fat)
        } else {
            self.custom_linker.is_some()
                || matches!(build_mode, BuildMode::Thin { .. } | BuildMode::Fat)
        };

        if use_dx_linker {
            // For Android, we pass the actual linker so cargo can still link normally.
            // For Fat/Thin builds, we use no-link mode (linker = None).
            LinkAction {
                triple: self.triple.clone(),
                linker: self.custom_linker.clone(),
                link_err_file: dunce::canonicalize(self.link_err_file())?,
                link_args_file: dunce::canonicalize(self.link_args_file())?,
            }
            .write_env_vars(&mut env_vars)?;

            if self.bundle == BundleFormat::Ohos {
                let cargo_target_linker_key = format!(
                    "CARGO_TARGET_{}_LINKER",
                    self.triple
                        .to_string()
                        .replace('-', "_")
                        .to_ascii_uppercase()
                );
                let dx_linker = Workspace::path_to_dx()?.into_os_string();
                if let Some((_, value)) = env_vars
                    .iter_mut()
                    .find(|(key, _)| key.as_ref() == cargo_target_linker_key)
                {
                    *value = dx_linker.clone();
                } else {
                    env_vars.push((cargo_target_linker_key.into(), dx_linker));
                }
            }
        }

        Ok(env_vars)
    }

    /// Post-process the final binary.
    /// Strip the final binary after extracting all assets with rustc-objcopy
    async fn post_process_executable(&self, artifacts: &BuildArtifacts) -> Result<()> {
        // Never strip the binary if we are going to bundle split it
        if self.wasm_split {
            return Ok(());
        }

        // Use the same format that rust itself does
        // https://github.com/rust-lang/rust/blob/cb80ff132a0e9aa71529b701427e4e6c243b58df/compiler/rustc_codegen_ssa/src/back/linker.rs#L1433-L1443
        let strip_arg = match self.get_strip_setting() {
            StripSetting::Debuginfo => Some("--strip-debug"),
            StripSetting::Symbols => Some("--strip-all"),
            StripSetting::None => None,
        };

        if let Some(strip_arg) = strip_arg {
            let rustc_objcopy = self.workspace.rustc_objcopy();
            let dylib_path = self.workspace.rustc_objcopy_dylib_path();

            // Use rustc_objcopy in place.
            // todo: actually use this to copy over the binary to our staging
            let mut command = Command::new(rustc_objcopy);
            command.env("LD_LIBRARY_PATH", &dylib_path);
            command
                .arg(strip_arg)
                .arg(&artifacts.exe)
                .arg(&artifacts.exe);
            let output = command.output().await?;
            if !output.status.success() {
                if let Ok(stdout) = std::str::from_utf8(&output.stdout) {
                    tracing::error!("{}", stdout);
                }
                if let Ok(stderr) = std::str::from_utf8(&output.stderr) {
                    tracing::error!("{}", stderr);
                }
                bail!("Failed to strip binary");
            }
        }

        Ok(())
    }

    /// todo(jon): use handlebars templates instead of these prebaked templates
    async fn write_metadata(&self) -> Result<()> {
        // write the Info.plist file
        match self.bundle {
            BundleFormat::MacOS => {
                let dest = self.root_dir().join("Contents").join("Info.plist");
                let plist = self.info_plist_contents(self.bundle)?;
                std::fs::write(dest, plist)?;
            }

            BundleFormat::Ios => {
                let dest = self.root_dir().join("Info.plist");
                let plist = self.info_plist_contents(self.bundle)?;
                std::fs::write(dest, plist)?;
            }

            // These platforms emit no standalone plist/manifest metadata here.
            BundleFormat::Android
            | BundleFormat::Ohos
            | BundleFormat::Windows
            | BundleFormat::Linux
            | BundleFormat::Web
            | BundleFormat::Server => {}
        }

        Ok(())
    }

    /// Write out the manganis ffi plugins that we support
    /// - Kotlin / Java
    /// - Swift
    /// - TS: Todo
    /// - JS: Todo
    async fn write_ffi_plugins(
        &self,
        ctx: &BuildContext,
        artifacts: &BuildArtifacts,
    ) -> Result<()> {
        // Install prebuilt Android plugin artifacts (AARs + Gradle deps)
        if self.bundle == BundleFormat::Android && !artifacts.assets.android_artifacts.is_empty() {
            let names: Vec<_> = artifacts
                .assets
                .android_artifacts
                .iter()
                .map(|a| a.plugin_name.as_str().to_string())
                .collect();
            ctx.status_compiling_native_plugins(format!("Kotlin build: {}", names.join(", ")));
            self.install_android_artifacts(&artifacts.assets.android_artifacts)
                .context("Failed to install Android plugin artifacts")?;
        }

        if matches!(self.bundle, BundleFormat::Ios | BundleFormat::MacOS)
            && !artifacts.assets.swift_sources.is_empty()
        {
            let names: Vec<_> = artifacts
                .assets
                .swift_sources
                .iter()
                .map(|s| s.plugin_name.as_str().to_string())
                .collect();
            ctx.status_compiling_native_plugins(format!("Swift build: {}", names.join(", ")));

            // Compile Swift packages from source
            self.compile_swift_sources(&artifacts.assets.swift_sources)
                .await
                .context("Failed to compile Swift packages")?;

            // Then embed Swift standard libraries
            self.embed_swift_stdlibs(&artifacts.assets.swift_sources)
                .await
                .context("Failed to embed Swift standard libraries")?;
        }

        // Copy OHOS ArkTS FFI plugins into the generated project.
        if self.bundle == BundleFormat::Ohos {
            let entry_ets = self.ohos_entry_dir().join("src").join("main").join("ets");
            super::ohos_ffi::write_ohos_ffi_plugins(&entry_ets, &artifacts.assets.ohos_plugins)?;
        }

        // Compile and install Apple Widget Extensions from Dioxus.toml config
        if matches!(self.bundle, BundleFormat::Ios | BundleFormat::MacOS)
            && !self.config.ios.widget_extensions.is_empty()
        {
            let names: Vec<_> = self
                .config
                .ios
                .widget_extensions
                .iter()
                .map(|w| w.display_name.clone())
                .collect();
            ctx.status_compiling_native_plugins(format!("Widget build: {}", names.join(", ")));
            self.compile_widget_extensions()
                .await
                .context("Failed to compile widget extensions")?;
        }

        Ok(())
    }

    /// Run the optimizers, obfuscators, minimizers, signers, etc
    async fn optimize(&self, ctx: &BuildContext) -> Result<()> {
        ctx.profile_phase("Optimizing Bundle");

        match self.bundle {
            BundleFormat::Web => {
                // Compress the asset dir
                // If pre-compressing is enabled, we can pre_compress the wasm-bindgen output
                let pre_compress = self.should_pre_compress_web_assets(self.release);

                if pre_compress {
                    ctx.status_compressing_assets();
                    let asset_dir = self.bundle_asset_dir();
                    tokio::task::spawn_blocking(move || {
                        crate::fastfs::pre_compress_folder(&asset_dir, pre_compress)
                    })
                    .await
                    .unwrap()?;
                }
            }

            // Native bundle formats have no post-link optimization step here.
            BundleFormat::MacOS
            | BundleFormat::Windows
            | BundleFormat::Linux
            | BundleFormat::Ios
            | BundleFormat::Android
            | BundleFormat::Ohos
            | BundleFormat::Server => {}
        }

        Ok(())
    }

    /// Run any final tools to produce apks or other artifacts we might need.
    ///
    /// This might include codesigning, zipping, creating an appimage, etc
    async fn assemble(&self, ctx: &BuildContext) -> Result<()> {
        ctx.profile_phase("Assembling Bundle");

        if let BundleFormat::Android = self.bundle {
            self.assemble_android(ctx).await?;
        }

        if let BundleFormat::Ohos = self.bundle {
            ctx.status_running_ohpm();

            let root = self.root_dir();
            let abi = super::ohos_lib_dir(&self.triple)?;
            super::ohos_project::ohos_clean_stale_artifacts(&root, abi)?;

            let tools = self.workspace.ohos_tools()?;
            let ohpm = tools.ohpm()?;
            let hvigorw = tools.hvigorw()?;

            // `ohpm install` only has to re-run when the generated dependency
            // set changed. The last installed fingerprint is kept inside
            // `oh_modules` and compared against the current manifests.
            let manifests = super::ohos_project::collect_ohos_dependency_manifests(&root)?;
            let fingerprint = super::ohos_project::ohos_dependency_fingerprint(&manifests);
            let oh_modules = root.join("oh_modules");
            let fingerprint_path = oh_modules.join(".dioxus-deps-fingerprint");
            let installed_fingerprint = std::fs::read_to_string(&fingerprint_path).ok();
            let install_needed = super::ohos_project::ohos_install_needed(
                oh_modules.exists(),
                installed_fingerprint.as_deref(),
                &fingerprint,
            );
            if install_needed {
                super::ohos_project::clean_ohos_ohpm_state(&root)?;

                let output = Command::new(&ohpm)
                    .arg("install")
                    .current_dir(&root)
                    .output()
                    .await
                    .context("Failed to run ohpm install")?;

                if !output.status.success() {
                    bail!(
                        "Failed to install OpenHarmony dependencies: {}{}",
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr)
                    );
                }

                std::fs::create_dir_all(&oh_modules).with_context(|| {
                    format!(
                        "failed to create OHOS dependency state {}",
                        oh_modules.display()
                    )
                })?;
                std::fs::write(&fingerprint_path, &fingerprint).with_context(|| {
                    format!(
                        "failed to write OHOS dependency fingerprint {}",
                        fingerprint_path.display()
                    )
                })?;
            }

            let build_mode = if self.release { "release" } else { "debug" };
            let output = Command::new(&hvigorw)
                .args([
                    "assembleApp",
                    "-p",
                    "product=default",
                    "-p",
                    &format!("buildMode={build_mode}"),
                ])
                .current_dir(&root)
                .output()
                .await
                .context("Failed to run hvigorw assembleApp")?;

            if !output.status.success() {
                bail!(
                    "Failed to assemble OpenHarmony app: {}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }

        // if the triple is a ios or macos target, we need to codesign the binary
        if self.is_apple_target() && self.should_codesign {
            self.codesign_apple(ctx).await?;
        }

        Ok(())
    }

    /// We only really currently care about:
    ///
    /// - app dir (.app, .exe, .apk, etc)
    /// - assetas dir
    /// - exe dir (.exe, .app, .apk, etc)
    /// - extra scaffolding
    ///
    /// It's not guaranteed that they're different from any other folder
    fn prepare_build_dir(&self, ctx: &BuildContext) -> Result<()> {
        use std::fs::{create_dir_all, remove_dir_all};
        use std::sync::OnceLock;

        static PRIMARY_INITIALIZED: OnceLock<Result<()>> = OnceLock::new();
        static SECONDARY_INITIALIZED: OnceLock<Result<()>> = OnceLock::new();

        let initializer = if ctx.is_primary_build() {
            &PRIMARY_INITIALIZED
        } else {
            &SECONDARY_INITIALIZED
        };

        let success = initializer.get_or_init(|| {
            if ctx.is_primary_build() {
                if self.bundle == BundleFormat::Ohos {
                    super::ohos_project::ohos_reset_ohos_build_outputs(&self.root_dir())?;
                } else {
                    _ = remove_dir_all(self.exe_dir()?);
                }
            }

            create_dir_all(self.root_dir())?;
            let exe_dir = self.exe_dir()?;
            create_dir_all(&exe_dir)?;
            create_dir_all(self.bundle_asset_dir())?;

            tracing::debug!(
                r#"Initialized build dirs:
               • root dir: {:?}
               • exe dir: {:?}
               • asset dir: {:?}"#,
                self.root_dir(),
                exe_dir,
                self.bundle_asset_dir(),
            );

            // we could download the templates from somewhere (github?) but after having banged my head against
            // cargo-mobile2 for ages, I give up with that. We're literally just going to hardcode the templates
            // by writing them here.
            if self.bundle == BundleFormat::Android {
                self.build_android_app_dir()?;
            } else if self.bundle == BundleFormat::Ohos {
                self.build_ohos_app_dir()?;
            }

            Ok(())
        });

        if let Err(e) = success.as_ref() {
            bail!("Failed to initialize build directory: {e}");
        }

        Ok(())
    }

    pub(crate) fn load_bundle_manifest(&self) -> Result<AppManifest> {
        let manifest_path = self.bundle_manifest_file();
        let manifest_data = std::fs::read_to_string(&manifest_path)
            .with_context(|| format!("Failed to read manifest at {:?}", &manifest_path))?;
        let manifest: AppManifest = serde_json::from_str(&manifest_data)
            .with_context(|| format!("Failed to parse manifest at {:?}", &manifest_path))?;
        Ok(manifest)
    }

    /// Check for tooling that might be required for this build.
    ///
    /// This should generally be only called on the first build since it takes time to verify the tooling
    /// is in place, and we don't want to slow down subsequent builds.
    pub(crate) async fn verify_tooling(&self, ctx: &BuildContext) -> Result<()> {
        ctx.profile_phase("Verify Tooling");
        ctx.status_installing_tooling();

        self.verify_toolchain_installed().await?;

        match self.bundle {
            BundleFormat::Web => self.verify_web_tooling().await?,
            BundleFormat::Ios => self.verify_ios_tooling().await?,
            BundleFormat::Android => self.verify_android_tooling().await?,
            BundleFormat::Ohos => self.verify_tooling_ohos()?,
            BundleFormat::Linux => self.verify_linux_tooling().await?,
            BundleFormat::MacOS | BundleFormat::Windows | BundleFormat::Server => {}
        }

        Ok(())
    }

    async fn verify_toolchain_installed(&self) -> Result<()> {
        let toolchain_dir = self.workspace.sysroot.join("lib/rustlib");
        let triple = self.triple.to_string();

        // Install target using rustup.
        if !toolchain_dir.join(&triple).exists() {
            tracing::info!(
                "{} platform requires {} to be installed. Installing...",
                self.bundle,
                triple
            );

            let mut child = tokio::process::Command::new("rustup")
                .args(["target", "add"])
                .arg(&triple)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true)
                .spawn()?;

            let stdout = tokio::io::BufReader::new(child.stdout.take().unwrap());
            let stderr = tokio::io::BufReader::new(child.stderr.take().unwrap());
            let mut stdout_lines = stdout.lines();
            let mut stderr_lines = stderr.lines();
            loop {
                tokio::select! {
                    line = stdout_lines.next_line() => {
                        match line {
                            Ok(Some(line)) => tracing::info!("{}", line),
                            Err(err) => tracing::error!("{}", err),
                            Ok(_) => break,
                        }
                    }
                    line = stderr_lines.next_line() => {
                        match line {
                            Ok(Some(line)) => tracing::info!("{}", line),
                            Err(err) => tracing::error!("{}", err),
                            Ok(_) => break,
                        }
                    }
                }
            }
        }

        // Ensure target is installed.
        if !toolchain_dir.join(&triple).exists() {
            bail!("Missing rust target {}", triple);
        }

        Ok(())
    }

    async fn write_app_manifest(&self, manifest: &AppManifest) -> Result<()> {
        std::fs::write(
            self.bundle_manifest_file(),
            serde_json::to_string_pretty(&manifest)?,
        )?;
        Ok(())
    }

    async fn fill_caches(&self, ctx: &BuildContext, artifacts: &mut BuildArtifacts) -> Result<()> {
        // Populate the patch cache if we're in fat mode
        if matches!(ctx.mode, BuildMode::Fat) {
            ctx.profile_phase("Creating Patch Cache");
            let patch_exe = match self.bundle {
                BundleFormat::Web => self.wasm_bindgen_wasm_output_file(),
                _ => artifacts.exe.to_path_buf(),
            };
            let hotpatch_module_cache = HotpatchModuleCache::new(&patch_exe, &self.triple)?;
            artifacts.patch_cache = Some(Arc::new(hotpatch_module_cache));
        }

        Ok(())
    }

    /// Recursively copy a directory and its contents.
    #[allow(clippy::only_used_in_recursion)]
    pub(crate) fn copy_build_dir_recursive(&self, src: &Path, dst: &Path) -> Result<()> {
        std::fs::create_dir_all(dst)?;

        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());

            if src_path.is_dir() {
                // Skip build directories and hidden folders
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str == "build" || name_str == ".gradle" || name_str.starts_with('.') {
                    continue;
                }

                self.copy_build_dir_recursive(&src_path, &dst_path)?;
            } else {
                std::fs::copy(&src_path, &dst_path)?;
            }
        }

        Ok(())
    }

    /// Ensure the right dependencies are installed for linux apps.
    /// This varies by distro, so we just do nothing for now.
    ///
    /// Eventually, we want to check for the prereqs for wry/tao as outlined by tauri:
    ///     <https://tauri.app/start/prerequisites/>
    async fn verify_linux_tooling(&self) -> Result<()> {
        Ok(())
    }

    fn ohos_env_vars(&self) -> Result<Vec<(Cow<'static, str>, OsString)>> {
        let tools = self.workspace.ohos_tools()?;
        let paths = OhosEnvToolPaths {
            linker: tools.ohos_linker(&self.triple)?,
            cc: tools.ohos_cc(&self.triple),
            cxx: tools.ohos_cxx(&self.triple),
            ar: tools.ar_path(),
            ranlib: tools.ranlib(),
            sdk_root: tools.sdk_root.clone(),
            sdk_native: tools.native_root.clone(),
            sysroot: tools.sysroot(),
        };
        ohos_env_vars_with(&self.triple, &paths)
    }

    /// Get an estimate of the number of units in the crate. If nightly rustc is not available, this
    /// will return an estimate of the number of units in the crate based on cargo metadata.
    ///
    /// TODO: always use <https://doc.rust-lang.org/nightly/cargo/reference/unstable.html#unit-graph> once it is stable
    async fn get_unit_count_estimate(&self, build_mode: &BuildMode) -> usize {
        // Try to get it from nightly
        if let Ok(count) = self.get_unit_count(build_mode).await {
            return count;
        }

        // Otherwise, use cargo metadata
        let units = self
            .workspace
            .krates
            .krates_filtered(krates::DepKind::Dev)
            .iter()
            .map(|k| k.targets.len())
            .sum::<usize>();

        (units as f64 / 3.5) as usize
    }

    /// Try to get the unit graph for the crate. This is a nightly only feature which may not be
    /// available with the current version of rustc the user has installed.
    ///
    /// It also might not be super reliable - I think in practice it occasionally returns 2x the units.
    async fn get_unit_count(&self, build_mode: &BuildMode) -> crate::Result<usize> {
        #[derive(Debug, Deserialize)]
        struct UnitGraph {
            units: Vec<serde_json::Value>,
        }

        let output = tokio::process::Command::new("cargo")
            .arg("+nightly")
            .arg("rustc")
            .arg("--unit-graph")
            .arg("-Z")
            .arg("unstable-options")
            .args(self.cargo_build_arguments(build_mode))
            .envs(
                self.cargo_build_env_vars(build_mode)?
                    .iter()
                    .map(|(k, v)| (k.as_ref(), v)),
            )
            .output()
            .await?;

        if !output.status.success() {
            tracing::trace!(
                "Failed to get unit count: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            bail!("Failed to get unit count");
        }

        let output_text = String::from_utf8(output.stdout).context("Failed to get unit count")?;
        let graph: UnitGraph =
            serde_json::from_str(&output_text).context("Failed to get unit count")?;

        Ok(graph.units.len())
    }

    fn print_linker_warnings(&self, exe_output_location: &Option<PathBuf>) {
        if let Ok(linker_warnings) = std::fs::read_to_string(self.link_err_file()) {
            if !linker_warnings.is_empty() {
                if exe_output_location.is_none() {
                    tracing::error!("Linker warnings: {}", linker_warnings);
                } else {
                    tracing::debug!("Linker warnings: {}", linker_warnings);
                }
            }
        }
    }

    /// Load per-crate rustc args from the wrapper directory.
    ///
    /// Each workspace crate compiled through the wrapper has its own JSON file:
    /// - "{crate_name}.lib.json" (key: "{crate_name}.lib") for lib targets and
    /// - "{crate_name}.bin.json" (key: "{crate_name}.bin") for bin targets.
    fn load_rustc_argset(&self) -> Result<WorkspaceRustcArgs> {
        let link_args = std::fs::read_to_string(self.link_args_file())
            .context("Failed to read link args from file")?
            .lines()
            .map(|s| s.to_string())
            .collect();

        let mut workspace_rustc_args = WorkspaceRustcArgs::new(link_args);

        // Always read from the fat build's scope dir — the rustc wrapper only captures
        // args during fat/base builds, not thin builds.
        let args_dir = self.rustc_wrapper_args_scope_dir(&BuildMode::Fat)?;
        if let Ok(entries) = std::fs::read_dir(&args_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "json") {
                    if let Ok(contents) = std::fs::read_to_string(&path) {
                        if let Ok(args) = serde_json::from_str::<RustcArgs>(&contents) {
                            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                                workspace_rustc_args
                                    .rustc_args
                                    .insert(stem.to_string(), args);
                            }
                        }
                    }
                }
            }
        }

        Ok(workspace_rustc_args)
    }

    pub(crate) fn all_target_features(&self) -> Vec<String> {
        let mut features = self.features.clone();
        features.dedup();
        features
    }

    /// Checks the strip setting for the package, resolving profiles recursively
    pub(crate) fn get_strip_setting(&self) -> StripSetting {
        let cargo_toml = &self.workspace.cargo_toml;
        let profile = &self.profile;
        let release = self.release;
        let profile = match (cargo_toml.profile.custom.get(profile), release) {
            (Some(custom_profile), _) => Some(custom_profile),
            (_, true) => cargo_toml.profile.release.as_ref(),
            (_, false) => cargo_toml.profile.dev.as_ref(),
        };

        let Some(profile) = profile else {
            return StripSetting::None;
        };

        // Get the strip setting from the profile or the profile it inherits from
        fn get_strip(profile: &Profile, profiles: &Profiles) -> Option<StripSetting> {
            profile.strip.as_ref().copied().or_else(|| {
                // If we can't find the strip setting, check if we inherit from another profile
                profile.inherits.as_ref().and_then(|inherits| {
                    let profile = match inherits.as_str() {
                        "dev" => profiles.dev.as_ref(),
                        "release" => profiles.release.as_ref(),
                        "test" => profiles.test.as_ref(),
                        "bench" => profiles.bench.as_ref(),
                        other => profiles.custom.get(other),
                    };
                    profile.and_then(|p| get_strip(p, profiles))
                })
            })
        }

        let Some(strip) = get_strip(profile, &cargo_toml.profile) else {
            // If the profile doesn't have a strip option, return None
            return StripSetting::None;
        };

        strip
    }

    /// returns the path to root build folder. This will be our working directory for the build.
    ///
    /// we only add an extension to the folders where it sorta matters that it's named with the extension.
    /// for example, on mac, the `.app` indicates we can `open` it and it pulls in icons, dylibs, etc.
    ///
    /// for our simulator-based platforms, this is less important since they need to be zipped up anyways
    /// to run in the simulator.
    ///
    /// For windows/linux, it's also not important since we're just running the exe directly out of the folder
    ///
    /// The idea of this folder is that we can run our top-level build command against it and we'll get
    /// a final build output somewhere. Some platforms have basically no build command, and can simply
    /// be ran by executing the exe directly.
    pub(crate) fn root_dir(&self) -> PathBuf {
        let platform_dir = self.platform_dir();

        match self.bundle {
            BundleFormat::Web => platform_dir.join("public"),
            BundleFormat::Server => platform_dir.clone(), // ends up *next* to the public folder

            // These might not actually need to be called `.app` but it does let us run these with `open`
            BundleFormat::MacOS => platform_dir.join(format!("{}.app", self.bundled_app_name())),
            BundleFormat::Ios => platform_dir.join(format!("{}.app", self.bundled_app_name())),
            BundleFormat::Ohos => platform_dir,

            // in theory, these all could end up directly in the root dir
            BundleFormat::Android => platform_dir.join("app"), // .apk (after bundling)
            BundleFormat::Linux => platform_dir.join("app"),   // .appimage (after bundling)
            BundleFormat::Windows => platform_dir.join("app"), // .exe (after bundling)
        }
    }

    /// Create a workdir for the given platform
    /// This can be used as a temporary directory for the build, but in an observable way such that
    /// you can see the files in the directory via `target`
    ///
    /// target/dx/build/app/web/
    /// target/dx/build/app/web/public/
    /// target/dx/build/app/web/server.exe
    pub(crate) fn platform_dir(&self) -> PathBuf {
        self.internal_out_dir()
            .join(&self.main_target)
            .join(if self.release { "release" } else { "debug" })
            .join(self.bundle.build_folder_name())
    }

    fn ohos_entry_dir(&self) -> PathBuf {
        self.root_dir().join("entry")
    }

    pub(crate) fn ohos_hap_path(&self) -> Result<PathBuf> {
        resolve_ohos_hap_path(&self.ohos_entry_dir())
    }

    pub(crate) fn platform_exe_name(&self) -> Result<String> {
        platform_exe_name_for(
            self.bundle,
            self.triple.operating_system,
            self.executable_name(),
            || self.android_lib_name(),
            || self.ohos_lib_name(),
        )
    }

    fn build_ohos_app_dir(&self) -> Result<()> {
        use std::fs::{create_dir_all, write};

        let root = self.root_dir();
        let hvigor_dir = root.join("hvigor");
        let app_scope = root.join("AppScope");
        let app_scope_resources = app_scope.join("resources").join("base");
        let app_scope_element = app_scope_resources.join("element");
        let app_scope_media = app_scope_resources.join("media");

        let entry = self.ohos_entry_dir();
        let entry_ets = entry.join("src").join("main").join("ets");
        let entry_resources = entry
            .join("src")
            .join("main")
            .join("resources")
            .join("base");
        let entry_element = entry_resources.join("element");
        let entry_media = entry_resources.join("media");
        let entry_profile = entry_resources.join("profile");

        create_dir_all(&app_scope_element)?;
        create_dir_all(&app_scope_media)?;
        create_dir_all(&hvigor_dir)?;
        create_dir_all(&entry)?;
        create_dir_all(entry.join("libs"))?;
        create_dir_all(entry_ets.join("entryability"))?;
        create_dir_all(entry_ets.join("entrybackupability"))?;
        create_dir_all(entry_ets.join("ffi"))?;
        create_dir_all(&entry_element)?;
        create_dir_all(&entry_media)?;
        create_dir_all(&entry_profile)?;

        let (ability_deps, ability_modules) = Self::ohos_ability_setup(&root)?;
        let bundled_app_name = self.bundled_app_name();
        let crate_version = self.crate_version();
        let crate_dir = self.crate_dir();
        let OhosManifestFields {
            description,
            app_name,
            version_name,
            icon,
            request_permissions,
            permission_reasons,
            ohos_background_modes,
            notification_scheme,
        } = resolve_ohos_manifest_fields(
            &self.config,
            self.package().description.as_deref(),
            self.executable_name(),
            &bundled_app_name,
            &crate_version,
            &crate_dir,
        )?;
        let deep_link_skills = super::ohos_deep_link_skills(&self.config)?;
        let settings = super::ohos_manifest::ohos_template_settings(&self.config)?;
        let (signing_configs_json, signing_config) =
            match super::ohos_project::previous_ohos_signing_profile(
                &root.join("build-profile.json5"),
            )? {
                Some((json, name)) => (json, Some(name)),
                None => ("[]".to_string(), None),
            };
        let hbs_data = super::ohos_project::OhosHandlebarsObjects {
            app_name,
            bundle_name: self.bundle_identifier()?,
            description,
            module_name: self.ohos_module_name()?,
            version: version_name,
            version_code: self.ohos_version_code()?,
            ability_deps,
            ability_modules,
            request_permissions,
            permission_reasons,
            ohos_background_modes,
            notification_scheme,
            deep_link_skills,
            signing_configs_json,
            signing_config,
            compatible_sdk_version: settings.compatible_sdk_version,
            runtime_os: settings.runtime_os,
        };

        write(
            root.join("build-profile.json5"),
            super::ohos_project::render_ohos_template(
                include_str!("../../assets/ohos/gen/build-profile.json5.hbs"),
                &hbs_data,
            )?,
        )?;
        write(
            root.join("code-linter.json5"),
            include_bytes!("../../assets/ohos/gen/code-linter.json5"),
        )?;
        write(
            root.join("hvigorfile.ts"),
            include_bytes!("../../assets/ohos/gen/hvigorfile.ts"),
        )?;
        write(
            root.join("hvigor").join("hvigor-config.json5"),
            include_bytes!("../../assets/ohos/gen/hvigor/hvigor-config.json5"),
        )?;
        write(
            root.join("oh-package.json5"),
            super::ohos_project::render_ohos_template(
                include_str!("../../assets/ohos/gen/oh-package.json5.hbs"),
                &hbs_data,
            )?,
        )?;

        write(
            app_scope.join("app.json5"),
            super::ohos_project::render_ohos_template(
                include_str!("../../assets/ohos/gen/AppScope/app.json5.hbs"),
                &hbs_data,
            )?,
        )?;
        write(
            app_scope_element.join("string.json"),
            super::ohos_project::render_ohos_template(
                include_str!(
                    "../../assets/ohos/gen/AppScope/resources/base/element/string.json.hbs"
                ),
                &hbs_data,
            )?,
        )?;
        write(
            app_scope_media.join("layered_image.json"),
            include_bytes!(
                "../../assets/ohos/gen/AppScope/resources/base/media/layered_image.json"
            ),
        )?;
        write(
            entry.join("build-profile.json5"),
            include_bytes!("../../assets/ohos/gen/entry/build-profile.json5"),
        )?;
        write(
            entry.join("obfuscation-rules.txt"),
            include_bytes!("../../assets/ohos/gen/entry/obfuscation-rules.txt"),
        )?;
        write(
            entry.join("hvigorfile.ts"),
            include_bytes!("../../assets/ohos/gen/entry/hvigorfile.ts"),
        )?;
        write(
            entry.join("oh-package.json5"),
            super::ohos_project::render_ohos_template(
                include_str!("../../assets/ohos/gen/entry/oh-package.json5.hbs"),
                &hbs_data,
            )?,
        )?;
        write(
            entry.join("src").join("main").join("module.json5"),
            super::ohos_project::render_ohos_template(
                include_str!("../../assets/ohos/gen/entry/src/main/module.json5.hbs"),
                &hbs_data,
            )?,
        )?;
        write(
            entry_ets.join("entryability").join("EntryAbility.ets"),
            super::ohos_project::render_ohos_template(
                include_str!(
                    "../../assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs"
                ),
                &hbs_data,
            )?,
        )?;
        write(
            entry_ets
                .join("entrybackupability")
                .join("EntryBackupAbility.ets"),
            include_bytes!(
                "../../assets/ohos/gen/entry/src/main/ets/entrybackupability/EntryBackupAbility.ets"
            ),
        )?;
        write(
            entry_ets.join("ffi").join("ffi_registry.ets"),
            super::ohos_ffi::OHOS_FFI_REGISTRY_ETS,
        )?;
        write(
            entry_ets.join("ffi").join("ManganisFfiPlugin.ets"),
            super::ohos_ffi::OHOS_FFI_BRIDGE_PLUGIN_ETS,
        )?;
        write(
            entry_ets.join("ffi").join("plugins.ets"),
            super::ohos_ffi::OHOS_FFI_PLUGINS_ETS,
        )?;

        write(
            entry_element.join("color.json"),
            include_bytes!(
                "../../assets/ohos/gen/entry/src/main/resources/base/element/color.json"
            ),
        )?;
        write(
            entry_element.join("string.json"),
            super::ohos_project::render_ohos_template(
                include_str!(
                    "../../assets/ohos/gen/entry/src/main/resources/base/element/string.json.hbs"
                ),
                &hbs_data,
            )?,
        )?;
        write(
            entry_profile.join("backup_config.json"),
            include_bytes!(
                "../../assets/ohos/gen/entry/src/main/resources/base/profile/backup_config.json"
            ),
        )?;
        write(
            entry_media.join("layered_image.json"),
            include_bytes!(
                "../../assets/ohos/gen/entry/src/main/resources/base/media/layered_image.json"
            ),
        )?;
        super::ohos_project::write_ohos_app_icons_with(&root, icon.as_deref(), &mut |message| {
            tracing::warn!("{message}")
        })?;

        Ok(())
    }

    /// Get the directory where this app can write to for this session that's guaranteed to be stable
    /// for the same app. This is useful for emitting state like window position and size.
    ///
    /// The directory is specific for this app and might be
    pub(crate) fn session_cache_dir(&self) -> PathBuf {
        self.session_cache_dir.join(self.bundle.to_string())
    }

    pub(crate) fn rustc_wrapper_args_dir(&self) -> PathBuf {
        self.target_dir.join("dx").join(".captured-args")
    }

    pub(crate) fn rustc_wrapper_args_scope_dir(&self, build_mode: &BuildMode) -> Result<PathBuf> {
        Ok(self
            .rustc_wrapper_args_dir()
            .join(self.rustc_wrapper_scope_dir_name(build_mode)?))
    }

    /// The crate name that rustc uses for the tip crate (hyphens replaced with underscores).
    pub(crate) fn tip_crate_name(&self) -> String {
        self.main_target.replace('-', "_")
    }

    /// The workspace package name of the tip crate (hyphens replaced with underscores).
    ///
    /// This can differ from `tip_crate_name()` when the binary target is named differently
    /// than its package (e.g. package `browser` with `[[bin]] name = "blitz"`). Use this for
    /// workspace-graph lookups (which are keyed by package name) and `tip_crate_name()` for
    /// rustc `--crate-name` keys like `{name}.bin`.
    pub(crate) fn tip_package_name(&self) -> String {
        self.package().name.replace('-', "_")
    }

    /// Stderr captured from the linker during the last build. Written by the linker
    /// interception in `rustcwrapper` and read back to surface warnings/errors to the user.
    fn link_err_file(&self) -> PathBuf {
        self.session_cache_dir().join("link_err.txt")
    }

    /// The linker arguments captured from the tip crate's final link invocation.
    /// Used to replay the link step during thin (hotpatch) builds.
    fn link_args_file(&self) -> PathBuf {
        self.session_cache_dir().join("link_args.json")
    }

    /// A response file for MSVC's `link.exe`. Windows command lines have a ~32k character
    /// limit, so we write linker arguments to this file and pass `@<path>` instead.
    pub(crate) fn windows_command_file(&self) -> PathBuf {
        self.session_cache_dir().join("windows_command.txt")
    }

    /// Get the outdir specified by the Dioxus.toml, relative to the crate directory.
    /// We don't support workspaces yet since that would cause a collision of bundles per project.
    pub(crate) fn crate_out_dir(&self) -> Option<PathBuf> {
        self.config
            .application
            .out_dir
            .as_ref()
            .map(|out_dir| self.crate_dir().join(out_dir))
    }

    /// Compose an out directory. Represents the typical "dist" directory that
    /// is "distributed" after building an application (configurable in the
    /// `Dioxus.toml`).
    fn internal_out_dir(&self) -> PathBuf {
        let dir = self.target_dir.join("dx");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// target/dx/bundle/app/
    /// target/dx/bundle/app/blah.app
    /// target/dx/bundle/app/blah.exe
    /// target/dx/bundle/app/public/
    pub(crate) fn bundle_dir(&self, bundle: BundleFormat) -> PathBuf {
        self.internal_out_dir()
            .join(&self.main_target)
            .join("bundle")
            .join(bundle.build_folder_name())
    }

    /// Get the workspace directory for the crate
    pub(crate) fn workspace_dir(&self) -> PathBuf {
        self.workspace
            .krates
            .workspace_root()
            .as_std_path()
            .to_path_buf()
    }

    /// Get the directory of the crate
    pub(crate) fn crate_dir(&self) -> PathBuf {
        self.package()
            .manifest_path
            .parent()
            .unwrap()
            .as_std_path()
            .to_path_buf()
    }

    /// Get the package we are currently in
    pub(crate) fn package(&self) -> &krates::cm::Package {
        &self.workspace.krates[self.crate_package]
    }

    /// Get the name of the package we are compiling
    pub(crate) fn executable_name(&self) -> &str {
        &self.crate_target.name
    }

    /// Get the type of executable we are compiling
    pub(crate) fn executable_type(&self) -> TargetKind {
        self.crate_target.kind[0].clone()
    }

    pub(crate) fn bundled_app_name(&self) -> String {
        use convert_case::{Case, Casing};
        self.executable_name().to_case(Case::Pascal)
    }

    fn ohos_lib_name(&self) -> Result<String> {
        super::ohos_manifest::resolve_ohos_lib_name(
            self.config.ohos.lib_name.as_deref(),
            self.executable_name(),
        )
    }

    fn ohos_module_name(&self) -> Result<String> {
        self.ohos_lib_name()
    }

    /// Encode a crate version as an OpenHarmony `versionCode`.
    ///
    /// Formula: `major * 1_000_000 + minor * 1_000 + patch`. The numeric
    /// semantics are kept stable so published packages keep increasing;
    /// components above 999 cannot be encoded and are rejected.
    fn ohos_version_code(&self) -> Result<u64> {
        let version = &self.package().version;
        encode_ohos_version_code(version.major, version.minor, version.patch)
    }

    /// Get the crate version from Cargo.toml (e.g., "0.1.0")
    pub(crate) fn crate_version(&self) -> String {
        self.workspace.krates[self.crate_package]
            .version
            .to_string()
    }

    /// Resolve the bundle identifier for this build.
    ///
    /// Returns an error when the identifier cannot be resolved (for example an
    /// invalid OpenHarmony identifier override) instead of falling back to a
    /// `com.example.*` value.
    pub(crate) fn bundle_identifier(&self) -> Result<String> {
        use crate::config::BundlePlatform;

        let platform: BundlePlatform = self.bundle.into();
        let identifier = resolve_bundle_identifier(
            self.config.resolved_identifier(platform),
            self.bundle,
            self.executable_name(),
        )?;
        Ok(identifier)
    }

    /// The item that we'll try to run directly if we need to.
    ///
    /// todo(jon): we should name the app properly instead of making up the exe name. It's kinda okay for dev mode, but def not okay for prod
    pub(crate) fn main_exe(&self) -> Result<PathBuf> {
        Ok(self.exe_dir()?.join(self.platform_exe_name()?))
    }

    pub(crate) fn is_wasm_or_wasi(&self) -> bool {
        matches!(
            self.triple.architecture,
            target_lexicon::Architecture::Wasm32 | target_lexicon::Architecture::Wasm64
        ) || self.triple.operating_system == target_lexicon::OperatingSystem::Wasi
    }

    fn is_ohos_target(&self) -> bool {
        is_ohos_target_for(self.bundle, &self.triple)
    }

    /// Does the app specify:
    ///
    /// - Dioxus with "fullstack" enabled? (access to serverfns, etc)
    /// - An explicit "fullstack" feature that enables said feature?
    ///
    /// Note that we don't detect if dependencies enable it transitively since we want to be explicit about it.
    ///
    /// The intention here is to detect if "fullstack" is enabled in the target's features list:
    /// ```toml
    /// [dependencies]
    /// dioxus = { version = "0.4", features = ["fullstack"] }
    /// ```
    ///
    /// or as an explicit feature in default:
    /// ```toml
    /// [features]
    /// default = ["dioxus/fullstack"]
    /// ```
    ///
    /// or as a default feature that enables the dioxus feature:
    /// ```toml
    /// [features]
    /// default = ["fullstack"]
    /// fullstack = ["dioxus/fullstack"]
    /// ```
    ///
    /// or as an explicit feature (that enables the dioxus feature):
    /// ```
    /// dx serve app --features "fullstack"
    /// ```
    pub(crate) fn fullstack_feature_enabled(&self) -> bool {
        let dioxus_dep = self
            .package()
            .dependencies
            .iter()
            .find(|dep| dep.name == "dioxus");

        // If we don't have a dioxus dependency, we can't be fullstack. This shouldn't impact non-dioxus projects
        let Some(dioxus_dep) = dioxus_dep else {
            return false;
        };

        // Check if the dioxus dependency has the "fullstack" feature enabled
        if dioxus_dep.features.iter().any(|f| f == "fullstack") {
            return true;
        }

        // Check if any of the features in our feature list enables a feature that enables "fullstack"
        let transitive = self
            .package()
            .features
            .iter()
            .filter(|(_name, list)| list.iter().any(|f| f == "dioxus/fullstack"));

        for (name, _list) in transitive {
            if self.features.contains(name) {
                return true;
            }
        }

        false
    }

    pub(crate) fn bundle_asset_dir(&self) -> PathBuf {
        match self.bundle {
            BundleFormat::MacOS => self
                .root_dir()
                .join("Contents")
                .join("Resources")
                .join("assets"),

            BundleFormat::Android => self
                .root_dir()
                .join("app")
                .join("src")
                .join("main")
                .join("assets"),

            BundleFormat::Ohos => self
                .ohos_entry_dir()
                .join("src")
                .join("main")
                .join("resources")
                .join("rawfile")
                .join("assets"),

            // We put assets in public/assets for server apps
            BundleFormat::Server => self.root_dir().join("public").join("assets"),

            // everyone else is soooo normal, just app/assets :)
            BundleFormat::Web | BundleFormat::Ios | BundleFormat::Windows | BundleFormat::Linux => {
                self.root_dir().join("assets")
            }
        }
    }

    /// The directory in which we'll put the main exe
    ///
    /// Mac, Android, Web are a little weird
    /// - mac wants to be in Contents/MacOS
    /// - android wants to be in jniLibs/arm64-v8a (or others, depending on the platform / architecture)
    /// - web wants to be in wasm (which... we don't really need to, we could just drop the wasm into public and it would work)
    ///
    /// I think all others are just in the root folder
    ///
    /// todo(jon): investigate if we need to put .wasm in `wasm`. It kinda leaks implementation details, which ideally we don't want to do.
    fn exe_dir(&self) -> Result<PathBuf> {
        Ok(match self.bundle {
            BundleFormat::MacOS => self.root_dir().join("Contents").join("MacOS"),
            BundleFormat::Web => self.root_dir().join("wasm"),

            // Android has a whole build structure to it
            BundleFormat::Android => self
                .root_dir()
                .join("app")
                .join("src")
                .join("main")
                .join("jniLibs")
                .join(AndroidTools::android_jnilib(&self.triple)),
            BundleFormat::Ohos => self
                .ohos_entry_dir()
                .join("libs")
                .join(super::ohos_lib_dir(&self.triple)?),

            // these are all the same, I think?
            BundleFormat::Windows
            | BundleFormat::Linux
            | BundleFormat::Ios
            | BundleFormat::Server => self.root_dir(),
        })
    }

    /// Get the path to the app manifest file
    ///
    /// This includes metadata about the build such as the bundle format, target triple, features, etc.
    /// Manifests are only written by the `PRIMARY` build.
    fn bundle_manifest_file(&self) -> PathBuf {
        self.platform_dir().join(".manifest.json")
    }

    /// Blow away the fingerprint for this package, forcing rustc to recompile it.
    ///
    /// This prevents rustc from using the cached version of the binary, which can cause issues
    /// Find workspace crates that directly depend on the given crate.
    ///
    /// Returns underscore-normalized crate names of workspace members that have `crate_name`
    /// as a dependency. Used for cascade detection — when a dep's public symbols change,
    /// its dependents need recompilation too.
    pub(crate) fn workspace_dependents_of(&self, crate_name: &str) -> Vec<String> {
        let krates = &self.workspace.krates;

        // Find the NodeId for the target crate
        let target_nid = krates.workspace_members().find_map(|member| {
            if let krates::Node::Krate { id, krate, .. } = member {
                if krate.name.replace('-', "_") == crate_name {
                    return krates.nid_for_kid(id);
                }
            }
            None
        });

        let Some(target_nid) = target_nid else {
            return Vec::new();
        };

        // Use krates' direct_dependents to find reverse deps, filter to workspace members
        let workspace_names: HashSet<String> = krates
            .workspace_members()
            .filter_map(|m| {
                if let krates::Node::Krate { krate, .. } = m {
                    Some(krate.name.replace('-', "_"))
                } else {
                    None
                }
            })
            .collect();

        krates
            .direct_dependents(target_nid)
            .into_iter()
            .filter_map(|dep| {
                let name = dep.krate.name.replace('-', "_");
                if workspace_names.contains(&name) {
                    Some(name)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Get the folder where Apple Widget Extensions (.appex bundles) are installed.
    /// This is only applicable to iOS and macOS bundles.
    pub(crate) fn plugins_folder(&self) -> PathBuf {
        match self.triple.operating_system {
            OperatingSystem::Darwin(_) | OperatingSystem::MacOSX(_) => {
                self.root_dir().join("Contents").join("PlugIns")
            }
            OperatingSystem::IOS(_) => self.root_dir().join("PlugIns"),
            _ => self.root_dir().join("PlugIns"),
        }
    }

    pub(crate) fn frameworks_folder(&self) -> Result<PathBuf> {
        Ok(match self.triple.operating_system {
            OperatingSystem::Darwin(_) | OperatingSystem::MacOSX(_) => {
                self.root_dir().join("Contents").join("Frameworks")
            }
            OperatingSystem::IOS(_) => self.root_dir().join("Frameworks"),
            OperatingSystem::Linux if self.bundle == BundleFormat::Android => {
                let arch = match self.triple.architecture {
                    Architecture::Aarch64(_) => "arm64-v8a",
                    Architecture::Arm(_) => "armeabi-v7a",
                    Architecture::X86_32(_) => "x86",
                    Architecture::X86_64 => "x86_64",
                    _ => panic!(
                        "Unsupported architecture for Android: {:?}",
                        self.triple.architecture
                    ),
                };

                self.root_dir()
                    .join("app")
                    .join("src")
                    .join("main")
                    .join("jniLibs")
                    .join(arch)
            }
            // OHOS packs everything under `entry/libs/<abi>/` into the HAP, so
            // extra shared libraries must land next to the app cdylib. Copying
            // them to the project root leaves them out of the HAP and the
            // native module fails to load on device.
            OperatingSystem::Linux if self.bundle == BundleFormat::Ohos => self
                .ohos_entry_dir()
                .join("libs")
                .join(super::ohos_lib_dir(&self.triple)?),
            OperatingSystem::Linux | OperatingSystem::Windows => self.root_dir(),
            _ => self.root_dir(),
        })
    }

    /// Resolve the configured public directory relative to the crate, if any.
    pub(crate) fn user_public_dir(&self) -> Option<PathBuf> {
        let path = self.config.application.public_dir.as_ref()?;

        if path.as_os_str().is_empty() {
            return None;
        }

        Some(if path.is_absolute() {
            path.clone()
        } else {
            self.crate_dir().join(path)
        })
    }

    /// Get the base path from the config or None if this is not a web or server build
    pub(crate) fn base_path(&self) -> Option<&str> {
        self.base_path
            .as_deref()
            .or(self.config.web.app.base_path.as_deref())
            .filter(|_| matches!(self.bundle, BundleFormat::Web | BundleFormat::Server))
    }

    /// Get the normalized base path for the application with `/` trimmed from both ends.
    pub(crate) fn trimmed_base_path(&self) -> Option<&str> {
        self.base_path()
            .map(|p| p.trim_matches('/'))
            .filter(|p| !p.is_empty())
    }

    /// Get the trimmed base path or `.` if no base path is set
    pub(crate) fn base_path_or_default(&self) -> &str {
        self.trimmed_base_path().unwrap_or(".")
    }

    /// Get the path to the package manifest directory
    pub(crate) fn package_manifest_dir(&self) -> PathBuf {
        self.workspace.krates[self.crate_package]
            .manifest_path
            .parent()
            .unwrap()
            .to_path_buf()
            .into()
    }

    pub(crate) async fn start_simulators(&self) -> Result<()> {
        if self.device_name.is_some() {
            return Ok(());
        }

        match self.bundle {
            // Boot an iOS simulator if one is not already running.
            //
            // We always choose the most recently opened simulator based on the xcrun list.
            // Note that simulators can be running but the simulator app itself is not open.
            // Calling `open::that` is always fine, even on running apps, since apps are singletons.
            BundleFormat::Ios => self.start_ios_sim().await?,

            BundleFormat::Android => self.start_android_sim()?,

            // These platforms have no simulator to boot.
            BundleFormat::Web
            | BundleFormat::MacOS
            | BundleFormat::Windows
            | BundleFormat::Linux
            | BundleFormat::Ohos
            | BundleFormat::Server => {}
        };

        Ok(())
    }

    /// Assemble a series of `--config key=value` arguments for the build command.
    ///
    /// This adds adhoc profiles that dx uses to isolate builds from each other. Normally if you ran
    /// `cargo build --feature desktop` and `cargo build --feature server`, then both binaries get
    /// the same name and overwrite each other, causing thrashing and locking issues.
    ///
    /// By creating adhoc profiles, we can ensure that each build is isolated and doesn't interfere with each other.
    ///
    /// The user can also define custom profiles in their `Cargo.toml` file, which will be used instead
    /// of the adhoc profiles.
    ///
    /// The names of the profiles are:
    /// - web-dev
    /// - web-release
    /// - desktop-dev
    /// - desktop-release
    /// - server-dev
    /// - server-release
    /// - ios-dev
    /// - ios-release
    /// - android-dev
    /// - android-release
    /// - liveview-dev
    /// - liveview-release
    ///
    /// Note how every platform gets its own profile, and each platform has a dev and release profile.
    fn profile_args(&self) -> Vec<String> {
        // Always disable stripping so symbols still exist for the asset system. We will apply strip manually
        // after assets are built
        let profile = self.profile.as_str();
        let mut args = Vec::new();
        args.push(format!(r#"profile.{profile}.strip=false"#));

        // If the user defined the profile in the Cargo.toml, we don't need to add it to our adhoc list
        if !self
            .workspace
            .cargo_toml
            .profile
            .custom
            .contains_key(&self.profile)
        {
            // Otherwise, we need to add the profile arguments to make it adhoc
            let inherits = if self.release { "release" } else { "dev" };

            // Add the profile definition first.
            args.push(format!(r#"profile.{profile}.inherits="{inherits}""#));

            // The default dioxus experience is to lightly optimize the web build, both in debug and release
            // Note that typically in release builds, you would strip debuginfo, but we actually choose to do
            // that with wasm-opt tooling instead.
            if matches!(self.bundle, BundleFormat::Web) {
                if self.release {
                    args.push(format!(r#"profile.{profile}.opt-level="s""#));
                }

                if self.wasm_split {
                    args.push(format!(r#"profile.{profile}.lto=true"#));
                    args.push(format!(r#"profile.{profile}.debug=true"#));
                }
            }
        }

        // Prepend --config to each argument
        args.into_iter()
            .flat_map(|arg| ["--config".to_string(), arg])
            .collect()
    }

    fn cargo_fingerprint_dir(&self) -> PathBuf {
        self.target_dir
            .join(self.triple.to_string())
            .join(&self.profile)
            .join(".fingerprint")
    }

    fn is_apple_target(&self) -> bool {
        matches!(
            self.triple.operating_system,
            OperatingSystem::Darwin(_) | OperatingSystem::IOS(_)
        )
    }

    /// All workspace crate names that the tip crate transitively depends on
    /// (underscore-normalized, excluding the tip itself).
    fn workspace_crate_dep_names(&self) -> Vec<String> {
        let krates = &self.workspace.krates;

        let workspace_names: HashSet<String> = krates
            .workspace_members()
            .filter_map(|m| match m {
                krates::Node::Krate { krate, .. } => Some(krate.name.replace('-', "_")),
                _ => None,
            })
            .collect();

        let tip = self.tip_package_name();
        let Some(tip_nid) = krates.workspace_members().find_map(|m| match m {
            krates::Node::Krate { id, krate, .. } if krate.name.replace('-', "_") == tip => {
                krates.nid_for_kid(id)
            }
            _ => None,
        }) else {
            return Vec::new();
        };

        // BFS forward through workspace deps.
        let mut visited = HashSet::new();
        let mut queue = VecDeque::from([tip_nid]);
        let mut deps = Vec::new();

        while let Some(nid) = queue.pop_front() {
            for dep in krates.direct_dependencies(nid) {
                let name = dep.krate.name.replace('-', "_");
                if workspace_names.contains(&name) && visited.insert(dep.node_id) {
                    deps.push(name);
                    queue.push_back(dep.node_id);
                }
            }
        }

        deps
    }
}

/// One `@ohos-rs/ability*` package pinned in the generated `entry/oh-package.json5`.
#[derive(serde::Serialize)]
pub(crate) struct OhosAbilityDep {
    pub(crate) name: &'static str,
    pub(crate) spec: String,
}

/// One local ability package declared as a source module in the project-level
/// `build-profile.json5`. hvigor only resolves `file:` dependencies whose
/// package is listed there.
#[derive(serde::Serialize)]
pub(crate) struct OhosAbilityModule {
    pub(crate) name: &'static str,
    pub(crate) src_path: &'static str,
}

/// Published `@ohos-rs/ability*` release pinned by the CLI unless
/// `DIOXUS_OHOS_ABILITY_SRC` vendors a local checkout.
pub(crate) const OHOS_ABILITY_PACKAGE_RELEASE: &str = "1.0.0-beta.11";
/// Webview ships one release ahead of the other ability packages.
pub(crate) const OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE: &str = "1.0.0-beta.12";

/// The ArkTS packages the generated ability needs: (path relative to the
/// ability repository root, package name, hvigor module name, published
/// version). Versions mirror the matching `oh-package.json5` manifests in
/// openharmony-ability (webview ships beta.12 while the rest are beta.11).
pub(crate) const OHOS_ABILITY_PACKAGES: &[(&str, &str, &str, &str)] = &[
    (
        "native_ability",
        "@ohos-rs/ability",
        "native_ability",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/app-control",
        "@ohos-rs/ability-plugin-app-control",
        "plugin_app_control",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/autostart",
        "@ohos-rs/ability-plugin-autostart",
        "plugin_autostart",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/clipboard",
        "@ohos-rs/ability-plugin-clipboard",
        "plugin_clipboard",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/deep-link",
        "@ohos-rs/ability-plugin-deep-link",
        "plugin_deep_link",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/files",
        "@ohos-rs/ability-plugin-files",
        "plugin_files",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/menu",
        "@ohos-rs/ability-plugin-menu",
        "plugin_menu",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/notification",
        "@ohos-rs/ability-plugin-notification",
        "plugin_notification",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/permission",
        "@ohos-rs/ability-plugin-permission",
        "plugin_permission",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/resource",
        "@ohos-rs/ability-plugin-resource",
        "plugin_resource",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/statusbar",
        "@ohos-rs/ability-plugin-statusbar",
        "plugin_statusbar",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/url",
        "@ohos-rs/ability-plugin-url",
        "plugin_url",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
    (
        "plugins/webview",
        "@ohos-rs/ability-plugin-webview",
        "plugin_webview",
        OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE,
    ),
    (
        "plugins/window",
        "@ohos-rs/ability-plugin-window",
        "plugin_window",
        OHOS_ABILITY_PACKAGE_RELEASE,
    ),
];

impl BuildRequest {
    /// Dependencies and local source modules for the generated ability.
    ///
    /// By default the published `@ohos-rs/ability*` packages are used. Setting
    /// `DIOXUS_OHOS_ABILITY_SRC` to an `openharmony-ability` checkout vendors
    /// its ArkTS layer (`native_ability/` plus the plugins above) into the
    /// generated project and wires `file:` dependencies at it instead. The
    /// native bridge protocol must match the `openharmony-ability` crate the
    /// cdylib links against, so a path-pinned tao/wry needs the matching
    /// checkout here as well.
    fn ohos_ability_setup(root: &Path) -> Result<(Vec<OhosAbilityDep>, Vec<OhosAbilityModule>)> {
        let Some(source) = std::env::var_os(super::OHOS_ABILITY_SRC_ENV).map(PathBuf::from) else {
            return Ok((
                OHOS_ABILITY_PACKAGES
                    .iter()
                    .map(|(_, name, _, version)| OhosAbilityDep {
                        name,
                        spec: (*version).to_string(),
                    })
                    .collect(),
                Vec::new(),
            ));
        };

        anyhow::ensure!(
            source.join("native_ability").is_dir(),
            "{}={} does not contain `native_ability`",
            super::OHOS_ABILITY_SRC_ENV,
            source.display()
        );

        // Drop packages from a previous checkout so the vendored set mirrors
        // DIOXUS_OHOS_ABILITY_SRC exactly (stale modules would otherwise stay
        // declared in build-profile.json5 from the previous generation).
        // Known packages are merged in place instead of replaced: each source
        // module owns an `ohpm`-installed `oh_modules/` inside `vendor/`, and
        // wiping the tree would leave their `@ohos-rs/ability` import
        // unresolved while the manifest stamp still reports the install as
        // up to date.
        let vendor_root = root.join("vendor");
        prune_ohos_vendor(&vendor_root)?;

        let mut deps = Vec::new();
        let mut modules = Vec::new();
        for (relative, name, module, _) in OHOS_ABILITY_PACKAGES {
            let src = source.join(relative);
            let dst = root.join("vendor").join(relative);
            copy_ohos_package_dir(&src, &dst)?;
            ensure_ohos_har_hvigorfile(&dst)?;
            super::ohos_project::skip_arkts_api11_check(&dst)?;
            rewrite_ohos_workspace_spec(&dst)?;
            deps.push(OhosAbilityDep {
                name,
                spec: format!("file:../vendor/{relative}"),
            });
            modules.push(OhosAbilityModule {
                name: module,
                src_path: relative,
            });
        }
        Ok((deps, modules))
    }
}

/// Resolve the final HAP path, preferring the signed artifact and failing when
/// neither candidate exists.
fn resolve_ohos_hap_path(entry_dir: &Path) -> Result<PathBuf> {
    let output_dir = entry_dir
        .join("build")
        .join("default")
        .join("outputs")
        .join("default");
    let signed = output_dir.join("entry-default-signed.hap");
    if signed.exists() {
        return Ok(signed);
    }
    let unsigned = output_dir.join("entry-default-unsigned.hap");
    if unsigned.exists() {
        return Ok(unsigned);
    }
    bail!(
        "OpenHarmony HAP not found; checked {} and {}",
        signed.display(),
        unsigned.display()
    )
}

/// Encode a crate version as an OpenHarmony `versionCode`.
fn encode_ohos_version_code(major: u64, minor: u64, patch: u64) -> Result<u64> {
    if major > 999 || minor > 999 || patch > 999 {
        bail!(
            "version {major}.{minor}.{patch} cannot be encoded as OpenHarmony versionCode; major, minor and patch must be <= 999"
        );
    }
    Ok(major * 1_000_000 + minor * 1_000 + patch)
}

/// Default app description used when `[package] description` is unset.
///
/// The executable name with the neutral `(Dioxus OHOS app)` suffix is the only
/// default; when a package description exists it is used verbatim.
pub(crate) fn ohos_default_description(description: Option<&str>, executable_name: &str) -> String {
    description
        .map(str::to_string)
        .unwrap_or_else(|| format!("{executable_name} (Dioxus OHOS app)"))
}

/// Upstream plugin packages declare their `@ohos-rs/ability` dependency as
/// `workspace:*` (an ohpm-workspace protocol older checkouts resolve via
/// `file:` specs). The generated project has no workspace, so rewrite it to
/// the sibling path inside `vendor/`.
fn rewrite_ohos_workspace_spec(module_dir: &Path) -> Result<()> {
    let manifest = module_dir.join("oh-package.json5");
    let source = match std::fs::read_to_string(&manifest) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).with_context(|| format!("failed to read {}", manifest.display()));
        }
    };
    let mut value: serde_json::Value = serde_json5::from_str(&source)
        .with_context(|| format!("failed to parse {}", manifest.display()))?;
    let mut changed = false;
    for section in ["dependencies", "devDependencies"] {
        let Some(dependencies) = value
            .get_mut(section)
            .and_then(serde_json::Value::as_object_mut)
        else {
            continue;
        };
        for (dependency, spec) in dependencies.iter_mut() {
            let Some(spec_text) = spec.as_str() else {
                continue;
            };
            if !spec_text.starts_with("workspace:") {
                continue;
            }
            let rewritten = if dependency == "@ohos-rs/ability" {
                "file:../../native_ability".to_string()
            } else if let Some(name) = dependency.strip_prefix("@ohos-rs/ability-plugin-") {
                if name.is_empty() {
                    bail!(
                        "{}: unsupported workspace dependency `{dependency}`",
                        manifest.display()
                    );
                }
                format!("file:../{name}")
            } else {
                bail!(
                    "{}: unsupported workspace dependency `{dependency}`",
                    manifest.display()
                );
            };
            *spec = serde_json::Value::String(rewritten);
            changed = true;
        }
    }
    if !changed {
        return Ok(());
    }
    let mut output = serde_json::to_string_pretty(&value)
        .with_context(|| format!("failed to serialize {}", manifest.display()))?;
    output.push('\n');
    std::fs::write(&manifest, output)
        .with_context(|| format!("failed to rewrite {}", manifest.display()))
}

/// Hvigor requires a `hvigorfile.ts` in every source module. Some upstream
/// plugin packages omit `hvigorfile.ts`, so the vendored copy gets the
/// standard HAR task file when the source lacks one.
fn ensure_ohos_har_hvigorfile(module_dir: &Path) -> Result<()> {
    let hvigorfile = module_dir.join("hvigorfile.ts");
    if hvigorfile.exists() {
        return Ok(());
    }
    std::fs::write(
        &hvigorfile,
        "import { harTasks } from \"@ohos/hvigor-ohos-plugin\";\n\nexport default {\n  system: harTasks,\n  plugins: [],\n};\n",
    )
    .with_context(|| format!("failed to write {}", hvigorfile.display()))
}

/// Resolve OHOS tool paths and verify them, falling back to the expected SDK
/// locations so missing tools report both a path and the SDK environment hints.
fn verify_ohos_tooling_with(
    tools: &super::OhosTools,
    triple: &Triple,
    hdc: Result<PathBuf>,
    hvigorw: Result<PathBuf>,
    ohpm: Result<PathBuf>,
    is_executable: impl Fn(&Path) -> bool,
    is_directory: impl Fn(&Path) -> bool,
) -> Result<()> {
    let linker = tools.ohos_linker(triple)?;
    let cc = tools.ohos_cc(triple);
    let cxx = tools.ohos_cxx(triple);
    let ar = tools.ar_path();
    let ranlib = tools.ranlib();
    let sysroot = tools.sysroot();
    let hdc = hdc.unwrap_or_else(|_| tools.expected_hdc_path());
    let hvigorw = hvigorw.unwrap_or_else(|_| {
        tools.expected_deveco_tool_path(&["tools", "hvigor", "bin"], &["hvigorw.bat", "hvigorw"])
    });
    let ohpm = ohpm.unwrap_or_else(|_| {
        tools.expected_deveco_tool_path(&["tools", "ohpm", "bin"], &["ohpm.bat", "ohpm"])
    });
    verify_ohos_tool_paths(
        &OhosToolPaths {
            linker: &linker,
            cc: &cc,
            cxx: &cxx,
            ar: &ar,
            ranlib: &ranlib,
            sysroot: &sysroot,
            hdc: &hdc,
            hvigorw: &hvigorw,
            ohpm: &ohpm,
        },
        is_executable,
        is_directory,
    )
}

/// Tool paths validated before an OpenHarmony build starts.
struct OhosToolPaths<'a> {
    linker: &'a Path,
    cc: &'a Path,
    cxx: &'a Path,
    ar: &'a Path,
    ranlib: &'a Path,
    sysroot: &'a Path,
    hdc: &'a Path,
    hvigorw: &'a Path,
    ohpm: &'a Path,
}

/// Validate the OpenHarmony toolchain binaries that `dx` invokes directly.
///
/// The check is ordered so the first missing tool is reported explicitly; on
/// Unix a tool must also carry an execute bit.
fn verify_ohos_tool_paths(
    tools: &OhosToolPaths<'_>,
    is_executable: impl Fn(&Path) -> bool,
    is_directory: impl Fn(&Path) -> bool,
) -> Result<()> {
    for (name, path) in [
        ("linker", tools.linker),
        ("cc", tools.cc),
        ("cxx", tools.cxx),
        ("ar", tools.ar),
        ("ranlib", tools.ranlib),
    ] {
        if !is_executable(path) {
            anyhow::bail!(
                "OpenHarmony tool {name} is missing or not executable at {}; ensure OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME or DEVECO_SDK_HOME points to a valid SDK",
                path.display()
            );
        }
    }
    if !is_directory(tools.sysroot) {
        anyhow::bail!(
            "OpenHarmony tool sysroot is missing or not a directory at {}; ensure OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME or DEVECO_SDK_HOME points to a valid SDK",
            tools.sysroot.display()
        );
    }
    for (name, path) in [
        ("hdc", tools.hdc),
        ("hvigorw", tools.hvigorw),
        ("ohpm", tools.ohpm),
    ] {
        if !is_executable(path) {
            anyhow::bail!(
                "OpenHarmony tool {name} is missing or not executable at {}; ensure OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME or DEVECO_SDK_HOME points to a valid SDK",
                path.display()
            );
        }
    }
    Ok(())
}

fn is_directory_path(path: &Path) -> bool {
    path.is_dir()
}

fn is_executable_path(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Recursively copy one ArkTS package directory, skipping build outputs and
/// installed dependencies so the vendored copy stays deterministic.
/// Removes vendored ability packages that are no longer part of
/// `OHOS_ABILITY_PACKAGES` (e.g. `plugins/webview-cookie` from an older
/// checkout). Everything else is left untouched so each module keeps its
/// `oh_modules/`.
fn prune_ohos_vendor(vendor_root: &Path) -> Result<()> {
    fn remove(path: &Path) -> Result<()> {
        let result = if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };
        result.with_context(|| format!("failed to remove stale vendor entry {}", path.display()))
    }

    if !vendor_root.is_dir() {
        return Ok(());
    }

    for entry in std::fs::read_dir(vendor_root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != "native_ability" && name != "plugins" {
            remove(&entry.path())?;
        }
    }

    let plugins_root = vendor_root.join("plugins");
    if plugins_root.is_dir() {
        for entry in std::fs::read_dir(&plugins_root)? {
            let entry = entry?;
            let relative = format!("plugins/{}", entry.file_name().to_string_lossy());
            if !OHOS_ABILITY_PACKAGES
                .iter()
                .any(|(known, _, _, _)| *known == relative)
            {
                remove(&entry.path())?;
            }
        }
    }

    Ok(())
}

/// Create a symlink at `dst` pointing to `src`, matching the source entry type.
#[cfg(windows)]
fn symlink_for_path(src: &Path, dst: &Path, is_dir: bool) -> std::io::Result<()> {
    if is_dir {
        std::os::windows::fs::symlink_dir(src, dst)
    } else {
        std::os::windows::fs::symlink_file(src, dst)
    }
}

/// Create a symlink at `dst` pointing to `src` (Unix does not distinguish file/dir symlinks).
#[cfg(unix)]
fn symlink_for_path(src: &Path, dst: &Path, _is_dir: bool) -> std::io::Result<()> {
    std::os::unix::fs::symlink(src, dst)
}

/// Other hosts have no symlink support; the caller falls back to copying.
#[cfg(not(any(windows, unix)))]
fn symlink_for_path(_src: &Path, _dst: &Path, _is_dir: bool) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "symlinks are unsupported on this platform",
    ))
}

/// Recursively copy a directory tree from `src` to `dst`, creating parent directories.
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Link a framework file or directory into the bundle, falling back to a copy
/// when symlink creation fails.
///
/// On Windows dev builds, `symlink_dir`/`symlink_file` need Developer Mode or
/// administrator privileges. When symlinking fails (for example on a locked-down
/// developer machine) we log at debug level and recursively copy the contents so
/// local OHOS/dev builds still succeed without elevated permissions.
fn link_or_copy_with(
    from: &Path,
    to: &Path,
    is_dir: bool,
    try_link: impl FnOnce(&Path, &Path, bool) -> std::io::Result<()>,
) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match try_link(from, to, is_dir) {
        Ok(()) => Ok(()),
        Err(error) => {
            tracing::debug!(
                error = %error,
                from = %from.display(),
                to = %to.display(),
                "Failed to symlink framework into bundle; copying instead"
            );
            if is_dir {
                copy_dir_recursive(from, to)?;
            } else {
                std::fs::copy(from, to)?;
            }
            Ok(())
        }
    }
}

/// Link a framework path into the bundle, falling back to a recursive copy on
/// symlink failure (Windows developer mode / privileges may be unavailable).
fn link_or_copy_dir(from: &Path, to: &Path) -> Result<()> {
    let is_dir = from.is_dir();
    link_or_copy_with(from, to, is_dir, symlink_for_path)
}

fn copy_ohos_package_dir(src: &Path, dst: &Path) -> Result<()> {
    fn clean_dst(dst: &Path) -> std::io::Result<()> {
        if !dst.exists() {
            return Ok(());
        }
        for entry in std::fs::read_dir(dst)? {
            let entry = entry?;
            if entry.file_name() == "oh_modules" {
                continue;
            }
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let name = entry.file_name();
            if super::ohos_project::OHOS_VENDOR_SKIP_DIRS.contains(&name.to_string_lossy().as_ref())
            {
                continue;
            }
            let ty = entry.file_type()?;
            if ty.is_dir() {
                copy_dir(&entry.path(), &dst.join(&name))?;
            } else if ty.is_file() {
                std::fs::copy(entry.path(), dst.join(&name))?;
            }
        }
        Ok(())
    }

    clean_dst(dst).with_context(|| {
        format!(
            "failed to clean OpenHarmony ability package destination {}",
            dst.display()
        )
    })?;
    copy_dir(src, dst).with_context(|| {
        format!(
            "failed to vendor OpenHarmony ability package {} to {}",
            src.display(),
            dst.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test-only registry of bridge plugin factories used by
    /// `every_bridge_factory_is_registered`. The `EntryAbility.ets.hbs`
    /// template must register each factory exactly once in `bridgePlugins`.
    const OHOS_PLUGIN_FACTORIES: &[(&str, &str)] = &[
        ("@ohos-rs/ability-plugin-window", "new WindowPlugin()"),
        (
            "@ohos-rs/ability-plugin-app-control",
            "new AppControlPlugin()",
        ),
        ("@ohos-rs/ability-plugin-webview", "new WebviewPlugin()"),
        ("@ohos-rs/ability-plugin-webview", "new WebviewSyncPlugin()"),
        ("@ohos-rs/ability-plugin-resource", "new ResourcePlugin()"),
        (
            "@ohos-rs/ability-plugin-notification",
            "new NotificationPlugin(",
        ),
        ("@ohos-rs/ability-plugin-files", "new FilesPlugin()"),
        ("@ohos-rs/ability-plugin-menu", "new MenuPlugin()"),
        ("@ohos-rs/ability-plugin-clipboard", "new ClipboardPlugin()"),
        ("@ohos-rs/ability-plugin-statusbar", "new StatusbarPlugin()"),
        ("@ohos-rs/ability-plugin-url", "new UrlPlugin()"),
        ("@ohos-rs/ability-plugin-deep-link", "new DeepLinkPlugin()"),
        ("@ohos-rs/ability-plugin-autostart", "new AutostartPlugin()"),
        (
            "@ohos-rs/ability-plugin-permission",
            "new PermissionPlugin()",
        ),
    ];

    const ENTRY_ABILITY_TEMPLATE: &str =
        include_str!("../../assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs");

    /// Every vendored ArkTS package must appear in the EntryAbility template:
    /// vendoring a package the template never imports silently disables that
    /// bridge at runtime.
    #[test]
    fn every_vendored_package_is_imported_by_the_entry_ability() {
        for (_, package, _, _) in OHOS_ABILITY_PACKAGES {
            assert!(
                ENTRY_ABILITY_TEMPLATE.contains(&format!("from '{package}'")),
                "EntryAbility.ets.hbs does not import {package}"
            );
        }
    }

    /// The Rust side registers the matching `*BridgePlugin`s; each needs the
    /// ArkTS factory to exist in the template's `bridgePlugins` list.
    #[test]
    fn every_bridge_factory_is_registered() {
        for (package, factory) in OHOS_PLUGIN_FACTORIES {
            assert!(
                ENTRY_ABILITY_TEMPLATE.contains(factory),
                "EntryAbility.ets.hbs does not register {factory} (from {package})"
            );
            assert_eq!(
                ENTRY_ABILITY_TEMPLATE.matches(factory).count(),
                1,
                "{factory} must be registered exactly once"
            );
        }
    }

    /// Package names, hvigor module names and relative source paths must each
    /// be unique; a duplicate would make the generated `build-profile.json5`
    /// ambiguous.
    #[test]
    fn ohos_ability_package_names_are_unique() {
        let paths: HashSet<&str> = OHOS_ABILITY_PACKAGES
            .iter()
            .map(|(relative, _, _, _)| *relative)
            .collect();
        let packages: HashSet<&str> = OHOS_ABILITY_PACKAGES
            .iter()
            .map(|(_, p, _, _)| *p)
            .collect();
        let modules: HashSet<&str> = OHOS_ABILITY_PACKAGES
            .iter()
            .map(|(_, _, m, _)| *m)
            .collect();
        assert_eq!(paths.len(), OHOS_ABILITY_PACKAGES.len());
        assert_eq!(packages.len(), OHOS_ABILITY_PACKAGES.len());
        assert_eq!(modules.len(), OHOS_ABILITY_PACKAGES.len());
        assert_eq!(
            OHOS_ABILITY_PACKAGES.len(),
            14,
            "expected native_ability plus 13 plugins"
        );
    }

    /// The published versions used without a local ability checkout must stay
    /// pinned to the current openharmony-ability release: webview ships
    /// beta.12, every other package beta.11.
    #[test]
    fn ohos_ability_package_versions_match_the_release_pin() {
        for (relative, package, _, version) in OHOS_ABILITY_PACKAGES {
            let expected = if *relative == "plugins/webview" {
                "1.0.0-beta.12"
            } else {
                "1.0.0-beta.11"
            };
            assert_eq!(
                *version, expected,
                "{package} ({relative}) must be pinned to {expected}"
            );
        }
    }

    /// UT: the release constants carry the pinned versions and every table
    /// entry references the matching constant.
    #[test]
    fn ability_version_constants_match_table() {
        assert_eq!(OHOS_ABILITY_PACKAGE_RELEASE, "1.0.0-beta.11");
        assert_eq!(OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE, "1.0.0-beta.12");
        for (relative, package, _, version) in OHOS_ABILITY_PACKAGES {
            let expected = if *relative == "plugins/webview" {
                OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE
            } else {
                OHOS_ABILITY_PACKAGE_RELEASE
            };
            assert_eq!(*version, expected, "{package} ({relative})");
        }
    }

    /// Resolve the ability checkout for host tests: `DIOXUS_OHOS_ABILITY_SRC`
    /// when set, otherwise the sibling `deps-tauri3/openharmony-ability`
    /// snapshot used by the workspace. Returns `None` when neither exists
    /// (e.g. Linux CI without the dependency archive).
    fn ohos_ability_source_for_test() -> Option<PathBuf> {
        if let Some(source) = std::env::var_os(crate::build::OHOS_ABILITY_SRC_ENV) {
            return Some(PathBuf::from(source));
        }
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        for ancestor in manifest_dir.ancestors() {
            let candidate = ancestor.join("deps-tauri3").join("openharmony-ability");
            if candidate
                .join("native_ability")
                .join("oh-package.json5")
                .is_file()
            {
                return Some(candidate);
            }
        }
        None
    }

    /// Every pinned version in `OHOS_ABILITY_PACKAGES` must match the
    /// `version` field of its vendored `oh-package.json5`. When no ability
    /// checkout can be resolved the guard prints and returns instead of
    /// failing the host suite.
    #[test]
    fn ohos_ability_package_versions_match_vendored_manifests() {
        let Some(source) = ohos_ability_source_for_test() else {
            eprintln!(
                "skipping ohos_ability_package_versions_match_vendored_manifests: \
                 no ability checkout (DIOXUS_OHOS_ABILITY_SRC or sibling deps-tauri3)"
            );
            return;
        };
        for (relative, package, _, version) in OHOS_ABILITY_PACKAGES {
            let manifest = source.join(relative).join("oh-package.json5");
            let contents = std::fs::read_to_string(&manifest).unwrap_or_else(|error| {
                panic!(
                    "failed to read {} for {package}: {error}",
                    manifest.display()
                )
            });
            let parsed: serde_json::Value = serde_json5::from_str(&contents)
                .unwrap_or_else(|error| panic!("failed to parse {}: {error}", manifest.display()));
            let manifest_version = parsed
                .get("version")
                .and_then(|value| value.as_str())
                .unwrap_or_else(|| panic!("{} has no string `version`", manifest.display()));
            assert_eq!(
                manifest_version,
                *version,
                "{package} ({relative}) version drift: table has {version}, {} has {manifest_version}",
                manifest.display()
            );
        }
    }

    /// Every ArkTS plugin that ships a Rust bridge must be a path dependency of
    /// `dioxus-desktop`; `futures` is required for the OHOS worker thread.
    #[test]
    fn every_bridge_crate_is_a_desktop_ohos_dependency() {
        const DESKTOP_MANIFEST: &str = include_str!("../../../desktop/Cargo.toml");
        let marker = r#"[target.'cfg(target_env = "ohos")'.dependencies]"#;
        let start = DESKTOP_MANIFEST
            .find(marker)
            .expect("desktop Cargo.toml has the OHOS target section");
        let section = &DESKTOP_MANIFEST[start..];
        let end = section[1..]
            .find("\n[")
            .map(|index| index + 1)
            .unwrap_or(section.len());
        let section = &section[..end];

        for crate_name in [
            "openharmony-ability-plugin-files",
            "openharmony-ability-plugin-clipboard",
            "openharmony-ability-plugin-url",
            "openharmony-ability-plugin-deep-link",
            "openharmony-ability-plugin-autostart",
            "openharmony-ability-plugin-permission",
            "openharmony-ability-plugin-menu",
            "openharmony-ability-plugin-statusbar",
        ] {
            assert!(
                section.contains(crate_name),
                "desktop OHOS dependencies are missing {crate_name}"
            );
        }
        assert!(
            section.contains("ohos-multi-modal-input-binding"),
            "desktop OHOS dependencies are missing ohos-multi-modal-input-binding"
        );
        let binding_line = section
            .lines()
            .find(|line| line.contains("ohos-multi-modal-input-binding"))
            .expect("ohos-multi-modal-input-binding entry");
        assert!(
            binding_line.contains("version = \"0.1.3\""),
            "ohos-multi-modal-input-binding must be pinned to 0.1.3"
        );
        assert!(
            binding_line.contains("features = [\"api-14\"]"),
            "ohos-multi-modal-input-binding must enable the api-14 feature"
        );
        assert!(
            section.contains("futures = { workspace = true }"),
            "desktop OHOS dependencies are missing futures"
        );
        assert!(
            !section.contains("crossbeam-channel"),
            "desktop OHOS dependencies must not include crossbeam-channel"
        );
        assert!(
            section.contains("muda_ohos") && section.contains("tray_icon_ohos"),
            "desktop OHOS dependencies are missing Route A muda_ohos/tray_icon_ohos"
        );
    }

    /// `notification::parse_response` on the Rust side and the
    /// `notification.parse_response` runner test both use the `dioxus` scheme.
    #[test]
    fn notification_scheme_matches_the_rust_side() {
        assert!(ENTRY_ABILITY_TEMPLATE
            .contains(r#"new NotificationPlugin({ scheme: "{{notification_scheme}}" })"#));
        let config = DioxusConfig::default();
        assert_eq!(
            crate::build::ohos_manifest::ohos_notification_scheme(&config).expect("default scheme"),
            "dioxus"
        );
    }

    /// Stale vendored packages (e.g. `plugins/webview-cookie` from an older
    /// checkout) are dropped, while known modules and the `ohpm`-installed
    /// `oh_modules/` inside them survive the re-vendor pass.
    #[test]
    fn prune_drops_stale_vendor_packages_only() {
        let dir = std::env::temp_dir().join(format!("dx-ohos-vendor-prune-{}", std::process::id()));
        let vendor = dir.join("vendor");
        let _ = std::fs::remove_dir_all(&dir);
        let known = vendor.join("plugins").join("webview");
        std::fs::create_dir_all(known.join("oh_modules").join("@ohos-rs")).unwrap();
        let stale = vendor.join("plugins").join("webview-cookie");
        std::fs::create_dir_all(&stale).unwrap();
        let files = vendor.join("plugins").join("files");
        std::fs::create_dir_all(files.join("oh_modules")).unwrap();
        let files_old = vendor.join("plugins").join("files-old");
        std::fs::create_dir_all(&files_old).unwrap();
        std::fs::create_dir_all(vendor.join("native_ability")).unwrap();
        std::fs::create_dir_all(vendor.join("legacy")).unwrap();

        prune_ohos_vendor(&vendor).unwrap();

        assert!(known.join("oh_modules").join("@ohos-rs").is_dir());
        assert!(!stale.exists());
        assert!(files.join("oh_modules").is_dir());
        assert!(!files_old.exists());
        assert!(!vendor.join("legacy").exists());
        assert!(vendor.join("native_ability").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Upstream plugin manifests declare `workspace:*`; the vendored copy must
    /// resolve `@ohos-rs/ability` to its sibling in `vendor/`.
    #[test]
    fn workspace_specs_are_rewritten_for_vendored_plugins() {
        let dir = std::env::temp_dir().join(format!("dx-ohos-workspace-{}", std::process::id()));
        let manifest = dir.join("oh-package.json5");
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(
            &manifest,
            "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"workspace:*\",\n  },\n}\n",
        )
        .unwrap();
        rewrite_ohos_workspace_spec(&dir).unwrap();
        let rewritten = std::fs::read_to_string(&manifest).unwrap();
        assert!(rewritten.contains("\"@ohos-rs/ability\": \"file:../../native_ability\""));
        assert!(!rewritten.contains("workspace:"));

        let plain = "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"file:../../native_ability\",\n  },\n}\n";
        std::fs::write(&manifest, plain).unwrap();
        rewrite_ohos_workspace_spec(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(&manifest).unwrap(), plain);

        // The statusbar plugin also depends on the menu plugin via workspace spec.
        std::fs::write(
            &manifest,
            "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"workspace:*\",\n    \"@ohos-rs/ability-plugin-menu\": \"workspace:*\",\n  },\n}\n",
        )
        .unwrap();
        rewrite_ohos_workspace_spec(&dir).unwrap();
        let rewritten = std::fs::read_to_string(&manifest).unwrap();
        assert!(rewritten.contains("\"@ohos-rs/ability\": \"file:../../native_ability\""));
        assert!(rewritten.contains("\"@ohos-rs/ability-plugin-menu\": \"file:../menu\""));
        assert!(!rewritten.contains("workspace:"));

        // Missing manifest: nothing to rewrite, not an error.
        std::fs::remove_file(&manifest).unwrap();
        rewrite_ohos_workspace_spec(&dir).unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT: every `workspace:` protocol variant in dependencies and
    /// devDependencies maps to its local `file:` path.
    #[test]
    fn workspace_specs_rewritten_for_all_workspace_protocols() {
        let dir = TempDir::new().expect("temp dir");
        let manifest = dir.path().join("oh-package.json5");
        std::fs::write(
            &manifest,
            "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"workspace:*\",\n    \"@ohos-rs/ability-plugin-menu\": \"workspace:^\",\n    \"@ohos-rs/ability-plugin-webview\": \"workspace:~\",\n  },\n  \"devDependencies\": {\n    \"@ohos-rs/ability\": \"workspace:1.0.0\",\n  },\n}\n",
        )
        .expect("write manifest");
        rewrite_ohos_workspace_spec(dir.path()).expect("rewrite workspace specs");
        let parsed: serde_json::Value = serde_json5::from_str(
            &std::fs::read_to_string(&manifest).expect("read rewritten manifest"),
        )
        .expect("rewritten manifest must be valid JSON5");
        assert_eq!(
            parsed["dependencies"]["@ohos-rs/ability"],
            serde_json::json!("file:../../native_ability")
        );
        assert_eq!(
            parsed["dependencies"]["@ohos-rs/ability-plugin-menu"],
            serde_json::json!("file:../menu")
        );
        assert_eq!(
            parsed["dependencies"]["@ohos-rs/ability-plugin-webview"],
            serde_json::json!("file:../webview")
        );
        assert_eq!(
            parsed["devDependencies"]["@ohos-rs/ability"],
            serde_json::json!("file:../../native_ability")
        );
    }

    /// UT: an unknown `workspace:` dependency reports the package and the
    /// manifest path.
    #[test]
    fn workspace_spec_unknown_dependency_errors() {
        let dir = TempDir::new().expect("temp dir");
        let manifest = dir.path().join("oh-package.json5");
        std::fs::write(
            &manifest,
            "{\n  \"dependencies\": {\n    \"lodash\": \"workspace:*\",\n  },\n}\n",
        )
        .expect("write manifest");
        let error = rewrite_ohos_workspace_spec(dir.path())
            .expect_err("unknown workspace dependency must fail")
            .to_string();
        assert!(error.contains("lodash"), "{error}");
        assert!(error.contains("oh-package.json5"), "{error}");
    }

    /// UT: a manifest without workspace specs stays byte-identical, a missing
    /// manifest succeeds, and invalid JSON5 reports the manifest path.
    #[test]
    fn workspace_spec_no_workspace_unchanged_missing_ok_invalid_err() {
        let dir = TempDir::new().expect("temp dir");
        let manifest = dir.path().join("oh-package.json5");
        let plain = "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"file:../../native_ability\",\n  },\n}\n";
        std::fs::write(&manifest, plain).expect("write manifest");
        rewrite_ohos_workspace_spec(dir.path()).expect("plain manifest succeeds");
        assert_eq!(
            std::fs::read_to_string(&manifest).expect("read manifest"),
            plain
        );

        let missing = TempDir::new().expect("temp dir");
        rewrite_ohos_workspace_spec(missing.path()).expect("missing manifest succeeds");

        std::fs::write(&manifest, "{ bad").expect("write invalid manifest");
        let error = rewrite_ohos_workspace_spec(dir.path())
            .expect_err("invalid JSON5 must fail")
            .to_string();
        assert!(error.contains("oh-package.json5"), "{error}");
    }

    /// UT: rewriting a manifest twice leaves the bytes unchanged.
    #[test]
    fn workspace_spec_rewrite_is_idempotent() {
        let dir = TempDir::new().expect("temp dir");
        let manifest = dir.path().join("oh-package.json5");
        std::fs::write(
            &manifest,
            "{\n  \"dependencies\": {\n    \"@ohos-rs/ability\": \"workspace:*\",\n  },\n}\n",
        )
        .expect("write manifest");
        rewrite_ohos_workspace_spec(dir.path()).expect("first rewrite");
        let first = std::fs::read_to_string(&manifest).expect("read first rewrite");
        serde_json5::from_str::<serde_json::Value>(&first).expect("rewritten manifest parses");
        rewrite_ohos_workspace_spec(dir.path()).expect("second rewrite");
        let second = std::fs::read_to_string(&manifest).expect("read second rewrite");
        assert_eq!(first, second);
    }

    /// UT: copying a package cleans stale destination entries, keeps an
    /// existing `oh_modules` directory, and skips dependency/build directories.
    #[test]
    fn copy_package_dir_cleans_stale_keeps_oh_modules() {
        let dir = TempDir::new().expect("temp dir");
        let src = dir.path().join("src");
        let dst = dir.path().join("dst");

        let write = |path: &Path, contents: &str| {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create parent");
            }
            std::fs::write(path, contents).expect("write fixture");
        };
        write(&dst.join("stale.txt"), "stale");
        write(&dst.join("old").join("x"), "old");
        write(&dst.join("oh_modules").join("keep.txt"), "keep");

        write(&src.join("a.txt"), "a");
        write(&src.join("sub").join("b.txt"), "b");
        write(&src.join("oh_modules").join("dep.txt"), "dep");
        write(&src.join("node_modules").join("n.txt"), "n");
        write(&src.join("build").join("b.txt"), "build");
        write(&src.join(".hvigor").join("h.txt"), "hvigor");

        copy_ohos_package_dir(&src, &dst).expect("copy package dir");

        assert!(!dst.join("stale.txt").exists());
        assert!(!dst.join("old").exists());
        assert!(dst.join("oh_modules").join("keep.txt").exists());
        assert!(dst.join("a.txt").exists());
        assert!(dst.join("sub").join("b.txt").exists());
        assert!(!dst.join("oh_modules").join("dep.txt").exists());
        assert!(!dst.join("node_modules").join("n.txt").exists());
        assert!(!dst.join("build").join("b.txt").exists());
        assert!(!dst.join(".hvigor").join("h.txt").exists());
    }

    /// UT: vendor manifest collection and fingerprinting skip dependency and
    /// build directories while still collecting normal vendor manifests.
    #[test]
    fn vendor_manifests_skip_dependency_and_build_dirs() {
        let dir = TempDir::new().expect("temp dir");
        let root = dir.path();
        let write = |relative: &str, contents: &str| {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create parent");
            }
            std::fs::write(path, contents).expect("write fixture");
        };
        write("oh-package.json5", "{}");
        write("entry/oh-package.json5", "{}");
        write("vendor/a/oh-package.json5", "{\"version\":\"1\"}");
        write(
            "vendor/a/oh_modules/x/oh-package.json5",
            "{\"version\":\"2\"}",
        );
        write(
            "vendor/a/node_modules/x/oh-package.json5",
            "{\"version\":\"3\"}",
        );
        write("vendor/a/build/x/oh-package.json5", "{\"version\":\"4\"}");
        write("vendor/a/.hvigor/x/oh-package.json5", "{\"version\":\"5\"}");

        let manifests = crate::build::ohos_project::collect_ohos_dependency_manifests(root)
            .expect("collect manifests");
        let paths: Vec<String> = manifests
            .iter()
            .map(|(path, _)| path.to_string_lossy().replace('\\', "/"))
            .collect();
        assert!(paths.iter().any(|p| p == "oh-package.json5"), "{paths:?}");
        assert!(
            paths.iter().any(|p| p == "entry/oh-package.json5"),
            "{paths:?}"
        );
        assert!(
            paths.iter().any(|p| p == "vendor/a/oh-package.json5"),
            "{paths:?}"
        );
        for skipped in ["oh_modules", "node_modules", "build", ".hvigor"] {
            assert!(
                !paths.iter().any(|p| p.contains(skipped)),
                "{skipped} manifest must be skipped: {paths:?}"
            );
        }

        let before = crate::build::ohos_project::ohos_dependency_fingerprint(&manifests);
        write(
            "vendor/a/oh_modules/x/oh-package.json5",
            "{\"version\":\"99\"}",
        );
        write("vendor/a/build/x/oh-package.json5", "{\"version\":\"99\"}");
        let after = crate::build::ohos_project::ohos_dependency_fingerprint(
            &crate::build::ohos_project::collect_ohos_dependency_manifests(root)
                .expect("collect manifests"),
        );
        assert_eq!(before, after);
    }

    /// UT: `resolve_build_platform` derives OHOS from `--bundle ohos` or a
    /// `*-ohos` target and rejects conflicting flag combinations.
    #[test]
    fn resolve_build_platform_matrix() {
        let ohos_target = "aarch64-unknown-linux-ohos"
            .parse::<Triple>()
            .expect("valid OHOS triple");
        let linux_target = "x86_64-unknown-linux-gnu"
            .parse::<Triple>()
            .expect("valid Linux triple");

        assert_eq!(
            resolve_build_platform(Platform::Unknown, Some(BundleFormat::Ohos), None).unwrap(),
            Platform::Ohos
        );
        assert_eq!(
            resolve_build_platform(Platform::Unknown, None, Some(&ohos_target)).unwrap(),
            Platform::Ohos
        );
        assert_eq!(
            resolve_build_platform(Platform::Ohos, Some(BundleFormat::Ohos), Some(&ohos_target))
                .unwrap(),
            Platform::Ohos
        );
        assert_eq!(
            resolve_build_platform(Platform::Web, Some(BundleFormat::Ohos), None).unwrap(),
            Platform::Web
        );
        assert_eq!(
            resolve_build_platform(Platform::Android, Some(BundleFormat::Ohos), None).unwrap(),
            Platform::Android
        );
        assert_eq!(
            resolve_build_platform(Platform::Unknown, Some(BundleFormat::Android), None).unwrap(),
            Platform::Unknown
        );
        assert_eq!(
            resolve_build_platform(Platform::Unknown, None, None).unwrap(),
            Platform::Unknown
        );
        assert_eq!(
            resolve_build_platform(Platform::Ohos, None, None).unwrap(),
            Platform::Ohos
        );
        assert_eq!(
            resolve_build_platform(Platform::Ohos, Some(BundleFormat::Ohos), None).unwrap(),
            Platform::Ohos
        );
        for platform in [
            Platform::MacOS,
            Platform::Windows,
            Platform::Linux,
            Platform::Ios,
            Platform::Server,
            Platform::Liveview,
        ] {
            assert_eq!(
                resolve_build_platform(platform, Some(BundleFormat::Ohos), None).unwrap(),
                platform,
                "{platform:?}"
            );
        }

        let error =
            resolve_build_platform(Platform::Ohos, Some(BundleFormat::Web), None).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("--platform ohos conflicts with --bundle web"),
            "{error}"
        );
        let error = resolve_build_platform(Platform::Ohos, None, Some(&linux_target)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("--platform ohos conflicts with --target"),
            "{error}"
        );
        let error = resolve_build_platform(Platform::Web, None, Some(&ohos_target)).unwrap_err();
        assert!(
            error.to_string().contains("is an OpenHarmony target"),
            "{error}"
        );
        let error = resolve_build_platform(
            Platform::Unknown,
            Some(BundleFormat::Ohos),
            Some(&linux_target),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("--bundle ohos conflicts with --target"),
            "{error}"
        );
        let error = resolve_build_platform(
            Platform::Unknown,
            Some(BundleFormat::Web),
            Some(&ohos_target),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("--bundle web conflicts with --target"),
            "{error}"
        );
    }

    /// UT (source): `BuildRequest::new` clones the target once and resolves
    /// the platform before any platform reads.
    #[test]
    fn build_request_new_resolves_platform_before_reads() {
        const SOURCE: &str = include_str!("request.rs");
        let source = SOURCE.replace("\r\n", "\n");
        let prod = source.split("#[cfg(test)]").next().unwrap();
        let signature = "pub(crate) async fn new(args: &TargetArgs, workspace: Arc<Workspace>) -> Result<Self> {";
        let start = prod.find(signature).expect("BuildRequest::new must exist");
        let rest = &prod[start..];
        let end = rest
            .find("\n    }\n")
            .map(|index| index + 7)
            .expect("BuildRequest::new body must end");
        let body = &rest[..end];
        assert!(
            body.contains("let target_arg = args.target.clone();"),
            "BuildRequest::new must clone args.target once"
        );
        assert!(
            body.contains(
                "let platform = resolve_build_platform(args.platform, args.bundle, target_arg.as_ref())?;"
            ),
            "BuildRequest::new must resolve the platform from platform/bundle/target"
        );
        assert_eq!(
            body.matches("args.platform").count(),
            1,
            "BuildRequest::new must read args.platform only in the resolve_build_platform binding"
        );
        assert_eq!(
            body.matches("args.target").count(),
            1,
            "BuildRequest::new must read args.target only when cloning target_arg"
        );
        assert!(
            body.contains("let mut triple = target_arg;"),
            "BuildRequest::new must reuse target_arg for the triple"
        );
        let resolve_at = body
            .find("let platform = resolve_build_platform(")
            .expect("resolve_build_platform binding");
        let first_read = body
            .find("matches!(platform,")
            .expect("platform must be read after resolution");
        assert!(
            resolve_at < first_read,
            "resolve_build_platform must run before platform reads"
        );
        assert!(prod.contains("pub(crate) fn resolve_build_platform("));
        assert!(!prod.contains("pub(crate) fn effective_platform("));
    }

    /// UT (source): `bundle_identifier` propagates resolver errors instead of
    /// falling back to a `com.example.*` identifier.
    #[test]
    fn bundle_identifier_does_not_swallow_errors() {
        const SOURCE: &str = include_str!("request.rs");
        let source = SOURCE.replace("\r\n", "\n");
        let prod = source.split("#[cfg(test)]").next().unwrap();
        let signature = "pub(crate) fn bundle_identifier(&self) -> Result<String>";
        let start = prod
            .find(signature)
            .expect("bundle_identifier must return Result<String>");
        let rest = &prod[start..];
        let end = rest
            .find("\n    }\n")
            .map(|index| index + 7)
            .unwrap_or(rest.len());
        let body = &rest[..end];
        assert!(body.contains("resolve_bundle_identifier("), "{body}");
        assert!(
            body.contains('?'),
            "bundle_identifier must propagate errors: {body}"
        );
        assert!(!body.contains("com.example."), "{body}");
        assert!(!body.contains("tracing::error!"), "{body}");
    }

    /// UT: OHOS default bundle id is lower-case and underscores dashes.
    #[test]
    fn bundle_identifier_default_ohos_is_lowercase_underscored() {
        assert_eq!(
            resolve_bundle_identifier(None, BundleFormat::Ohos, "example-ohos-runner")
                .expect("default OHOS id"),
            "com.example.example_ohos_runner"
        );
        assert_eq!(
            resolve_bundle_identifier(None, BundleFormat::Ohos, "MyApp-v2")
                .expect("default OHOS id"),
            "com.example.myapp_v2"
        );
    }

    /// UT: non-OHOS default bundle id keeps PascalCase.
    #[test]
    fn bundle_identifier_default_non_ohos_is_pascal_case() {
        assert_eq!(
            resolve_bundle_identifier(None, BundleFormat::Linux, "my-app").expect("default id"),
            "com.example.MyApp"
        );
    }

    /// UT: a valid override is returned verbatim for every bundle format.
    #[test]
    fn bundle_identifier_prefers_valid_override() {
        for bundle in [
            BundleFormat::Ohos,
            BundleFormat::Linux,
            BundleFormat::Web,
            BundleFormat::Windows,
            BundleFormat::MacOS,
            BundleFormat::Android,
            BundleFormat::Ios,
        ] {
            assert_eq!(
                resolve_bundle_identifier(Some("com.acme.app"), bundle, "my-app")
                    .expect("valid override"),
                "com.acme.app",
                "{bundle:?}"
            );
        }
    }

    /// UT: invalid non-OHOS overrides are logged and fall back to the defaults.
    #[test]
    fn bundle_identifier_ignores_invalid_override() {
        for invalid in [".a", "a.", "nodot", "a..b"] {
            assert!(!valid_bundle_identifier(invalid), "{invalid}");
            assert_eq!(
                resolve_bundle_identifier(Some(invalid), BundleFormat::Linux, "my-app")
                    .expect("fallback id"),
                "com.example.MyApp",
                "{invalid}"
            );
        }
        assert!(valid_bundle_identifier("com.acme.app"));
        assert!(valid_bundle_identifier("a.b"));
    }

    /// UT: invalid OHOS overrides fail planning instead of silently falling back.
    #[test]
    fn ohos_identifier_invalid_override_fails() {
        for invalid in ["com.bad-name.app", "com.1app", "com"] {
            let error = resolve_bundle_identifier(Some(invalid), BundleFormat::Ohos, "MyApp")
                .expect_err("invalid OHOS identifier must fail")
                .to_string();
            assert!(error.contains(invalid), "{invalid}: {error}");
        }
        assert_eq!(
            resolve_bundle_identifier(Some("com.acme_app.app"), BundleFormat::Ohos, "MyApp")
                .expect("valid OHOS override"),
            "com.acme_app.app"
        );
        assert_eq!(
            resolve_bundle_identifier(None, BundleFormat::Ohos, "MyApp")
                .expect("default OHOS identifier"),
            "com.example.myapp"
        );
    }

    /// UT: OHOS bundle names require two segments with letter-leading names.
    #[test]
    fn valid_ohos_bundle_name_accepts_and_rejects() {
        assert!(valid_ohos_bundle_name("com.example.app"));
        assert!(valid_ohos_bundle_name("com.exa_mple.app"));
        assert!(!valid_ohos_bundle_name("com"));
        assert!(!valid_ohos_bundle_name("com.1app"));
        assert!(!valid_ohos_bundle_name("com.exa-mple.app"));
        assert!(!valid_ohos_bundle_name("com..app"));
        assert!(!valid_ohos_bundle_name(".com.app"));
        assert!(!valid_ohos_bundle_name("com.app."));
    }

    /// UT: Windows compiler flags keep defaults and append user flags.
    #[test]
    fn ohos_flags_merge_default_with_user() {
        let triple: Triple = "aarch64-unknown-linux-ohos".parse().unwrap();
        let default = default_target_flags_for(true, &triple, Path::new("/sdk/sysroot")).unwrap();
        assert_eq!(
            default,
            r#"--target=aarch64-linux-ohos --sysroot="/sdk/sysroot""#
        );
        let merged = merge_compiler_flags(&default, Some("-O2 -DFOO=1")).unwrap();
        assert_eq!(merged, format!("{default} -O2 -DFOO=1"));
        assert!(merged.contains("--target=aarch64-linux-ohos"));
        assert!(merged.contains("--sysroot=\"/sdk/sysroot\""));
        assert!(merged.contains("-O2 -DFOO=1"));
        assert_eq!(
            default_target_flags_for(false, &triple, Path::new("/sdk/sysroot")).unwrap(),
            ""
        );
    }

    /// UT: missing or blank user flags keep defaults; both empty yields none.
    #[test]
    fn ohos_flags_default_when_user_missing() {
        let default = "--target=aarch64-linux-ohos";
        assert_eq!(
            merge_compiler_flags(default, None),
            Some(default.to_string())
        );
        assert_eq!(
            merge_compiler_flags(default, Some("")),
            Some(default.to_string())
        );
        assert_eq!(
            merge_compiler_flags(default, Some("  ")),
            Some(default.to_string())
        );
        assert_eq!(
            merge_compiler_flags("", Some("-O2")),
            Some("-O2".to_string())
        );
        assert_eq!(merge_compiler_flags("", None), None);
        assert_eq!(merge_compiler_flags("  ", Some(" ")), None);
    }

    /// UT: OHOS compiler env vars merge default target flags with user flags.
    #[test]
    fn ohos_env_vars_with_merges_flags_and_tool_paths() {
        let triple: Triple = "aarch64-unknown-linux-ohos".parse().unwrap();
        let sdk_root = PathBuf::from("/sdk/12");
        let native_root = sdk_root.join("native");
        let sysroot = native_root.join("sysroot");
        let paths = OhosEnvToolPaths {
            linker: PathBuf::from("/sdk/12/linker"),
            cc: PathBuf::from("/sdk/12/clang"),
            cxx: PathBuf::from("/sdk/12/clang++"),
            ar: PathBuf::from("/sdk/12/llvm-ar"),
            ranlib: PathBuf::from("/sdk/12/llvm-ranlib"),
            sdk_root: sdk_root.clone(),
            sdk_native: native_root.clone(),
            sysroot: sysroot.clone(),
        };

        let cflags_env = "CFLAGS_aarch64_unknown_linux_ohos";
        // Inject the environment so ambient `CFLAGS_*`/`CXXFLAGS_*` values from
        // developer shells do not affect the result.
        let env = [(cflags_env, "-O2 -DFOO=1")];
        let lookup = |key: &str| {
            env.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| (*value).to_string())
        };
        let vars = ohos_env_vars_with_lookup(&triple, &paths, &lookup).expect("compile env vars");

        let get = |key: &str| {
            vars.iter()
                .find(|(name, _)| name.as_ref() == key)
                .map(|(_, value)| value.to_string_lossy().replace('\\', "/"))
        };
        assert!(vars.iter().any(|(name, value)| name.as_ref().contains("CC")
            && value.to_string_lossy().replace('\\', "/") == "/sdk/12/clang"));
        assert_eq!(get("OHOS_NDK_HOME").as_deref(), Some("/sdk/12/native"));
        assert_eq!(get("OHOS_SDK_NATIVE").as_deref(), Some("/sdk/12/native"));
        assert_eq!(
            get("CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER").as_deref(),
            Some("/sdk/12/linker")
        );
        assert!(get("BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_ohos")
            .expect("bindgen args")
            .contains("--sysroot=/sdk/12/native/sysroot"));

        let cflags = get(cflags_env).expect("merged CFLAGS");
        assert!(cflags.contains("-O2 -DFOO=1"), "{cflags}");
        if cfg!(windows) {
            assert!(cflags.contains("--target=aarch64-linux-ohos"), "{cflags}");
            assert!(
                cflags.contains("--sysroot=\"/sdk/12/native/sysroot\""),
                "{cflags}"
            );
        } else {
            assert_eq!(cflags, "-O2 -DFOO=1");
        }
        assert!(get("CXXFLAGS_aarch64_unknown_linux_ohos").is_none());
    }

    /// UT: `cc_env_key` honors triple-specific and generic environment keys.
    #[test]
    fn cc_env_key_selects_first_matching_candidate() {
        let triple = "aarch64-unknown-linux-ohos";
        let base = "DIOXUS_TEST_CC_KEY";
        let dashed = format!("{base}_{triple}");
        let underscored = format!("{base}_aarch64_unknown_linux_ohos");

        let missing = |_: &str| None;
        assert_eq!(cc_env_key_with(base, triple, &missing), dashed);
        assert_eq!(
            cc_env_value_with(base, triple, &missing),
            (dashed.clone(), None)
        );

        let lookup = |key: &str| (key == underscored).then(|| "clang".to_string());
        assert_eq!(cc_env_key_with(base, triple, &lookup), underscored);
        assert_eq!(
            cc_env_value_with(base, triple, &lookup),
            (underscored.clone(), Some("clang".to_string()))
        );

        let lookup = |key: &str| (key == dashed).then(|| "clang".to_string());
        assert_eq!(cc_env_key_with(base, triple, &lookup), dashed);
        let lookup = |key: &str| (key == "TARGET_DIOXUS_TEST_CC_KEY").then(|| "clang".to_string());
        assert_eq!(
            cc_env_key_with(base, triple, &lookup),
            "TARGET_DIOXUS_TEST_CC_KEY"
        );
        let lookup = |key: &str| (key == base).then(|| "clang".to_string());
        assert_eq!(cc_env_key_with(base, triple, &lookup), base);
    }

    /// UT: the host-derived OHOS triple maps each supported host architecture
    /// and rejects unsupported ones instead of falling back to the host triple.
    #[test]
    fn host_ohos_triple_maps_architectures() {
        let parse_arch = |triple: &str| -> Architecture {
            triple
                .parse::<Triple>()
                .expect("valid host triple")
                .architecture
        };
        assert_eq!(
            host_ohos_triple(parse_arch("x86_64-unknown-linux-gnu"))
                .expect("x86_64")
                .to_string(),
            "x86_64-unknown-linux-ohos"
        );
        assert_eq!(
            host_ohos_triple(parse_arch("armv7-unknown-linux-gnueabihf"))
                .expect("arm")
                .to_string(),
            "armv7-unknown-linux-ohos"
        );
        assert_eq!(
            host_ohos_triple(parse_arch("aarch64-unknown-linux-gnu"))
                .expect("aarch64")
                .to_string(),
            "aarch64-unknown-linux-ohos"
        );
        assert_eq!(
            host_ohos_triple(parse_arch("i686-unknown-linux-gnu"))
                .expect("i686")
                .to_string(),
            "i686-unknown-linux-ohos"
        );
    }

    /// UT: unsupported host architectures fail without host fallback.
    #[test]
    fn host_ohos_triple_maps_architectures_without_host_fallback() {
        let parse_arch = |triple: &str| -> Architecture {
            triple
                .parse::<Triple>()
                .expect("valid host triple")
                .architecture
        };
        for host in ["riscv64gc-unknown-linux-gnu", "wasm32-unknown-unknown"] {
            let error = host_ohos_triple(parse_arch(host))
                .expect_err("unsupported host must fail")
                .to_string();
            assert!(
                error.contains("Unsupported OpenHarmony host architecture"),
                "{host}: {error}"
            );
        }
    }

    /// UT: `host_ohos_triple` agrees with the shared `ohos_host_target` table.
    #[test]
    fn host_ohos_triple_matches_ohos_host_target() {
        let parse_arch = |triple: &str| -> Architecture {
            triple
                .parse::<Triple>()
                .expect("valid host triple")
                .architecture
        };
        for host in [
            "aarch64-unknown-linux-gnu",
            "armv7-unknown-linux-gnueabihf",
            "x86_64-unknown-linux-gnu",
            "i686-unknown-linux-gnu",
            "riscv64gc-unknown-linux-gnu",
        ] {
            let arch = parse_arch(host);
            match super::super::ohos::ohos_host_target(arch) {
                Some(target) => {
                    assert_eq!(
                        host_ohos_triple(arch).expect("mapped").to_string(),
                        target,
                        "{host}"
                    );
                }
                None => {
                    assert!(host_ohos_triple(arch).is_err(), "{host}");
                }
            }
        }
    }

    /// UT: OHOS target detection covers bundle format and target triples.
    #[test]
    fn ohos_target_detection_uses_bundle_and_triple() {
        let ohos = "aarch64-unknown-linux-ohos".parse::<Triple>().unwrap();
        let linux = "x86_64-unknown-linux-gnu".parse::<Triple>().unwrap();
        assert!(is_ohos_target_for(BundleFormat::Ohos, &linux));
        assert!(is_ohos_target_for(BundleFormat::Linux, &ohos));
        assert!(!is_ohos_target_for(BundleFormat::Linux, &linux));
    }

    /// UT: OpenHarmony targets skip desktop rpath linker arguments.
    #[test]
    fn linux_rpath_args_skipped_for_ohos() {
        assert!(linux_rpath_link_args(true).is_empty());
    }

    /// UT: desktop Linux keeps its rpath linker arguments.
    #[test]
    fn linux_rpath_args_kept_for_linux_desktop() {
        assert_eq!(
            linux_rpath_link_args(false),
            vec![
                "-Clink-arg=-Wl,-rpath,$ORIGIN/../lib".to_string(),
                "-Clink-arg=-Wl,-rpath,$ORIGIN".to_string(),
            ]
        );
    }

    /// UT: OHOS library names default to the underscored executable name,
    /// accept an override and reject invalid values.
    #[test]
    fn ohos_lib_name_defaults_overrides_and_validates() {
        use crate::build::ohos_manifest::resolve_ohos_lib_name;

        assert_eq!(
            resolve_ohos_lib_name(None, "my-app").expect("default lib name"),
            "my_app"
        );
        assert_eq!(
            resolve_ohos_lib_name(Some("custom_app"), "my-app").expect("override lib name"),
            "custom_app"
        );
        let name = resolve_ohos_lib_name(Some("custom_app"), "my-app").expect("lib name");
        assert_eq!(format!("lib{name}.so"), "libcustom_app.so");

        for invalid in ["", "libfoo", "Libfoo", "foo.so", "1app", "a-b", "应用"] {
            let error = resolve_ohos_lib_name(Some(invalid), "my-app")
                .expect_err("invalid lib name must fail")
                .to_string();
            assert!(error.contains("lib_name"), "{invalid}: {error}");
        }
    }

    /// UT: OHOS template fields combine config values with package metadata.
    #[test]
    fn ohos_manifest_fields_resolve_config_and_metadata() {
        let mut config = DioxusConfig::default();
        config.ohos.permissions = vec!["ohos.permission.CAMERA".to_string()];
        config.ohos.background_modes = vec!["location".to_string()];
        config.ohos.notification_scheme = Some("custom".to_string());
        config.ohos.app_name = Some("Ohos App".to_string());
        config.ohos.version_name = Some("9.9.9".to_string());
        config.ohos.icon = Some("assets/icon.png".to_string());
        let crate_dir = Path::new("crate-root");
        let fields = resolve_ohos_manifest_fields(
            &config,
            Some("Custom"),
            "my-app",
            "MyApp",
            "0.1.0",
            crate_dir,
        )
        .expect("manifest fields");
        assert_eq!(fields.description, "Custom");
        assert_eq!(fields.app_name, "Ohos App");
        assert_eq!(fields.version_name, "9.9.9");
        assert_eq!(fields.icon, Some(crate_dir.join("assets/icon.png")));
        assert_eq!(fields.notification_scheme, "custom");
        assert_eq!(fields.ohos_background_modes, vec!["location"]);
        let names: Vec<&str> = fields
            .request_permissions
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "ohos.permission.INTERNET",
                "ohos.permission.PRINT",
                "ohos.permission.WINDOW_TOPMOST",
                "ohos.permission.KEEP_BACKGROUND_RUNNING",
                "ohos.permission.CAMERA",
            ]
        );
        assert!(
            fields
                .permission_reasons
                .iter()
                .any(|reason| reason.value.contains("Ohos App")),
            "default reason should name the resolved app"
        );

        let defaults = resolve_ohos_manifest_fields(
            &DioxusConfig::default(),
            None,
            "my-app",
            "MyApp",
            "0.1.0",
            crate_dir,
        )
        .expect("default fields");
        assert_eq!(defaults.description, "my-app (Dioxus OHOS app)");
        assert_eq!(defaults.app_name, "MyApp");
        assert_eq!(defaults.version_name, "0.1.0");
        assert_eq!(defaults.icon, None);
        assert_eq!(defaults.notification_scheme, "dioxus");
        assert!(defaults.ohos_background_modes.is_empty());
    }

    /// UT: platform executable names cover every bundle format and OS, and
    /// OHOS lib_name errors propagate.
    #[test]
    fn platform_exe_name_for_covers_bundle_formats() {
        let name = |bundle, os, exe: &str| {
            platform_exe_name_for(
                bundle,
                os,
                exe,
                || "main".to_string(),
                || Ok("custom".to_string()),
            )
            .expect("platform exe name")
        };
        assert_eq!(
            name(BundleFormat::MacOS, OperatingSystem::Linux, "my-app"),
            "my-app"
        );
        assert_eq!(
            name(BundleFormat::Ios, OperatingSystem::Linux, "my-app"),
            "my-app"
        );
        assert_eq!(
            name(BundleFormat::Server, OperatingSystem::Windows, "my-app"),
            "server.exe"
        );
        assert_eq!(
            name(BundleFormat::Server, OperatingSystem::Linux, "my-app"),
            "server"
        );
        assert_eq!(
            name(BundleFormat::Windows, OperatingSystem::Windows, "my-app"),
            "my-app.exe"
        );
        assert_eq!(
            name(BundleFormat::Windows, OperatingSystem::Linux, "my-app"),
            "my-app"
        );
        assert_eq!(
            name(BundleFormat::Android, OperatingSystem::Linux, "my-app"),
            "libmain.so"
        );
        assert_eq!(
            name(BundleFormat::Ohos, OperatingSystem::Linux, "my-app"),
            "libcustom.so"
        );
        assert_eq!(
            name(BundleFormat::Web, OperatingSystem::Linux, "my-app"),
            "my-app_bg.wasm"
        );
        assert_eq!(
            name(BundleFormat::Linux, OperatingSystem::Linux, "my-app"),
            "my-app"
        );

        let error = platform_exe_name_for(
            BundleFormat::Ohos,
            OperatingSystem::Linux,
            "my-app",
            String::new,
            || Err(anyhow::anyhow!("bad lib name")),
        )
        .expect_err("OHOS lib_name errors must propagate")
        .to_string();
        assert!(error.contains("bad lib name"), "{error}");
    }

    /// UT: HAP path resolution requires an existing artifact.
    #[test]
    fn ohos_hap_path_requires_existing_file() {
        let temp = TempDir::new().expect("temp dir");
        let entry = temp.path().join("entry");
        let output = entry
            .join("build")
            .join("default")
            .join("outputs")
            .join("default");
        std::fs::create_dir_all(&output).expect("create outputs");

        let error = resolve_ohos_hap_path(&entry)
            .expect_err("missing HAP must fail")
            .to_string();
        assert!(error.contains("not found"), "{error}");
        assert!(error.contains("entry-default-signed.hap"), "{error}");
        assert!(error.contains("entry-default-unsigned.hap"), "{error}");

        let unsigned = output.join("entry-default-unsigned.hap");
        std::fs::write(&unsigned, b"hap").expect("write unsigned");
        assert_eq!(
            resolve_ohos_hap_path(&entry).expect("unsigned HAP"),
            unsigned
        );

        let signed = output.join("entry-default-signed.hap");
        std::fs::write(&signed, b"hap").expect("write signed");
        assert_eq!(resolve_ohos_hap_path(&entry).expect("signed HAP"), signed);
    }

    /// UT: versionCode encoding accepts components up to 999 and rejects larger.
    #[test]
    fn ohos_version_code_rejects_components_over_999() {
        assert_eq!(
            encode_ohos_version_code(1, 2, 3).expect("version code"),
            1_002_003
        );
        assert_eq!(
            encode_ohos_version_code(0, 999, 999).expect("version code"),
            999_999
        );
        for (major, minor, patch, label) in [(1, 1000, 0, "1.1000.0"), (0, 0, 1000, "0.0.1000")] {
            let error = encode_ohos_version_code(major, minor, patch)
                .expect_err("out of range version must fail")
                .to_string();
            assert!(error.contains(label), "{error}");
            assert!(error.contains("999"), "{error}");
        }
    }

    /// UT: workspace spec rewriting ignores missing files but propagates other
    /// read errors and parse failures.
    #[test]
    fn rewrite_ohos_workspace_spec_propagates_read_errors() {
        let temp = TempDir::new().expect("temp dir");
        let missing = temp.path().join("missing");
        assert!(rewrite_ohos_workspace_spec(&missing).is_ok());

        let unreadable = temp.path().join("unreadable");
        std::fs::create_dir_all(unreadable.join("oh-package.json5")).expect("create dir fixture");
        let error = rewrite_ohos_workspace_spec(&unreadable)
            .expect_err("directory manifest must fail")
            .to_string();
        assert!(
            error.contains("oh-package.json5"),
            "read error must include path: {error}"
        );

        let invalid = temp.path().join("invalid");
        std::fs::create_dir_all(&invalid).expect("create dir");
        std::fs::write(invalid.join("oh-package.json5"), "{not json5").expect("write invalid");
        let error = rewrite_ohos_workspace_spec(&invalid)
            .expect_err("invalid json5 must fail")
            .to_string();
        assert!(error.contains("failed to parse"), "{error}");

        let valid = temp.path().join("valid");
        std::fs::create_dir_all(&valid).expect("create dir");
        std::fs::write(
            valid.join("oh-package.json5"),
            r#"{"dependencies":{"@ohos-rs/ability":"workspace:*"}}"#,
        )
        .expect("write valid");
        rewrite_ohos_workspace_spec(&valid).expect("rewrite workspace spec");
        let rewritten =
            std::fs::read_to_string(valid.join("oh-package.json5")).expect("read rewritten");
        assert!(
            rewritten.contains("file:../../native_ability"),
            "{rewritten}"
        );
    }

    /// UT: tooling verification checks every required tool path in order.
    #[test]
    fn verify_ohos_tool_paths_checks_cc_cxx_ar_ranlib_sysroot() {
        let paths = [
            ("linker", Path::new("/sdk/llvm/bin/clang")),
            ("cc", Path::new("/sdk/llvm/bin/clang-cc")),
            ("cxx", Path::new("/sdk/llvm/bin/clang++")),
            ("ar", Path::new("/sdk/llvm/bin/llvm-ar")),
            ("ranlib", Path::new("/sdk/llvm/bin/llvm-ranlib")),
            ("sysroot", Path::new("/sdk/native/sysroot")),
            ("hdc", Path::new("/sdk/toolchains/hdc")),
            ("hvigorw", Path::new("/deveco/hvigorw")),
            ("ohpm", Path::new("/deveco/ohpm")),
        ];
        for (missing, _) in paths {
            let error = verify_ohos_tool_paths(
                &OhosToolPaths {
                    linker: paths[0].1,
                    cc: paths[1].1,
                    cxx: paths[2].1,
                    ar: paths[3].1,
                    ranlib: paths[4].1,
                    sysroot: paths[5].1,
                    hdc: paths[6].1,
                    hvigorw: paths[7].1,
                    ohpm: paths[8].1,
                },
                |path| path != paths.iter().find(|(name, _)| *name == missing).unwrap().1,
                |path| missing != "sysroot" || path != paths[5].1,
            )
            .expect_err("missing tool must fail")
            .to_string();
            let expected_path = paths.iter().find(|(name, _)| *name == missing).unwrap().1;
            assert!(error.contains(missing), "{missing}: {error}");
            assert!(
                error.contains(&expected_path.display().to_string()),
                "{missing}: {error}"
            );
        }
        verify_ohos_tool_paths(
            &OhosToolPaths {
                linker: paths[0].1,
                cc: paths[1].1,
                cxx: paths[2].1,
                ar: paths[3].1,
                ranlib: paths[4].1,
                sysroot: paths[5].1,
                hdc: paths[6].1,
                hvigorw: paths[7].1,
                ohpm: paths[8].1,
            },
            |_| true,
            |_| true,
        )
        .expect("all tools present must pass");
    }

    /// UT: real executable files plus a sysroot directory pass, while a file
    /// named sysroot is rejected as not a directory.
    #[test]
    fn verify_ohos_tool_paths_accepts_real_sysroot_directory() {
        fn write_tool(path: &Path) -> std::io::Result<()> {
            std::fs::write(path, b"")?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
            }
            Ok(())
        }

        let dir = TempDir::new().expect("temp dir");
        let root = dir.path();
        let bin = root.join("llvm").join("bin");
        std::fs::create_dir_all(&bin).expect("create bin");
        let linker = bin.join("clang");
        let cc = bin.join("clang-cc");
        let cxx = bin.join("clang++");
        let ar = bin.join("llvm-ar");
        let ranlib = bin.join("llvm-ranlib");
        let hdc = root.join("hdc");
        let hvigorw = root.join("hvigorw");
        let ohpm = root.join("ohpm");
        for path in [&linker, &cc, &cxx, &ar, &ranlib, &hdc, &hvigorw, &ohpm] {
            write_tool(path).expect("write tool");
        }
        let sysroot = root.join("sysroot");
        std::fs::create_dir_all(&sysroot).expect("create sysroot");

        let paths = || OhosToolPaths {
            linker: &linker,
            cc: &cc,
            cxx: &cxx,
            ar: &ar,
            ranlib: &ranlib,
            sysroot: &sysroot,
            hdc: &hdc,
            hvigorw: &hvigorw,
            ohpm: &ohpm,
        };
        verify_ohos_tool_paths(&paths(), is_executable_path, is_directory_path)
            .expect("real tools and sysroot directory must pass");

        std::fs::remove_dir(&sysroot).expect("remove sysroot dir");
        std::fs::write(&sysroot, b"not a directory").expect("write sysroot file");
        let error = verify_ohos_tool_paths(&paths(), is_executable_path, is_directory_path)
            .expect_err("sysroot file must fail")
            .to_string();
        assert!(error.contains("sysroot"), "{error}");
        assert!(error.contains("not a directory"), "{error}");
    }

    /// UT: resolver failures fall back to expected SDK paths and still report
    /// every supported SDK environment variable.
    #[test]
    fn verify_ohos_tooling_with_reports_fallback_paths_and_env_hints() {
        let temp = TempDir::new().expect("temp dir");
        let sdk_root = temp.path().join("sdk");
        let tools = crate::build::OhosTools {
            native_root: sdk_root.join("native"),
            sdk_root,
        };
        let triple: Triple = "aarch64-unknown-linux-ohos".parse().expect("valid triple");
        let env_hints = [
            "OHOS_SDK_NATIVE",
            "OHOS_NDK_HOME",
            "OHOS_SDK_HOME",
            "DEVECO_SDK_HOME",
        ];
        let is_tool = |path: &Path| {
            path == tools.ohos_cc(&triple)
                || path == tools.ohos_cxx(&triple)
                || path == tools.ar_path()
                || path == tools.ranlib()
                || path == tools.sysroot()
                || path == Path::new("/deveco/hvigorw")
                || path == Path::new("/deveco/ohpm")
                || path.to_string_lossy().contains("clang")
        };

        let hdc_error = verify_ohos_tooling_with(
            &tools,
            &triple,
            Err(anyhow::Error::msg("hdc missing")),
            Ok(PathBuf::from("/deveco/hvigorw")),
            Ok(PathBuf::from("/deveco/ohpm")),
            |path| is_tool(path),
            |path| path == tools.sysroot(),
        )
        .expect_err("missing hdc must fail")
        .to_string();
        assert!(
            hdc_error.contains(&tools.expected_hdc_path().display().to_string()),
            "{hdc_error}"
        );
        for name in env_hints {
            assert!(hdc_error.contains(name), "{hdc_error}");
        }

        let hvigorw_error = verify_ohos_tooling_with(
            &tools,
            &triple,
            Ok(PathBuf::from("/sdk/toolchains/hdc")),
            Err(anyhow::Error::msg("hvigorw missing")),
            Ok(PathBuf::from("/deveco/ohpm")),
            |path| is_tool(path) || path == Path::new("/sdk/toolchains/hdc"),
            |path| path == tools.sysroot(),
        )
        .expect_err("missing hvigorw must fail")
        .to_string();
        let expected_hvigorw = tools
            .expected_deveco_tool_path(&["tools", "hvigor", "bin"], &["hvigorw.bat", "hvigorw"]);
        assert!(
            hvigorw_error.contains(&expected_hvigorw.display().to_string()),
            "{hvigorw_error}"
        );
        for name in env_hints {
            assert!(hvigorw_error.contains(name), "{hvigorw_error}");
        }

        let ohpm_error = verify_ohos_tooling_with(
            &tools,
            &triple,
            Ok(PathBuf::from("/sdk/toolchains/hdc")),
            Ok(PathBuf::from("/deveco/hvigorw")),
            Err(anyhow::Error::msg("ohpm missing")),
            |path| {
                is_tool(path)
                    || path == Path::new("/sdk/toolchains/hdc")
                    || path == Path::new("/deveco/hvigorw")
            },
            |path| path == tools.sysroot(),
        )
        .expect_err("missing ohpm must fail")
        .to_string();
        let expected_ohpm =
            tools.expected_deveco_tool_path(&["tools", "ohpm", "bin"], &["ohpm.bat", "ohpm"]);
        assert!(
            ohpm_error.contains(&expected_ohpm.display().to_string()),
            "{ohpm_error}"
        );
        for name in env_hints {
            assert!(ohpm_error.contains(name), "{ohpm_error}");
        }

        verify_ohos_tooling_with(
            &tools,
            &triple,
            Ok(PathBuf::from("/sdk/toolchains/hdc")),
            Ok(PathBuf::from("/deveco/hvigorw")),
            Ok(PathBuf::from("/deveco/ohpm")),
            |path| {
                is_tool(path)
                    || path == Path::new("/sdk/toolchains/hdc")
                    || path == Path::new("/deveco/hvigorw")
                    || path == Path::new("/deveco/ohpm")
            },
            |path| path == tools.sysroot(),
        )
        .expect("all tools present and executable must pass");
    }

    /// UT: a missing hvigorw reports its path and every supported SDK env var.
    #[test]
    fn verify_ohos_tool_paths_reports_missing_hvigorw() {
        let linker = Path::new("/sdk/llvm/bin/clang");
        let cc = Path::new("/sdk/llvm/bin/clang-cc");
        let cxx = Path::new("/sdk/llvm/bin/clang++");
        let ar = Path::new("/sdk/llvm/bin/llvm-ar");
        let ranlib = Path::new("/sdk/llvm/bin/llvm-ranlib");
        let sysroot = Path::new("/sdk/native/sysroot");
        let hdc = Path::new("/sdk/toolchains/hdc");
        let hvigorw = Path::new("/deveco/tools/hvigor/bin/hvigorw");
        let ohpm = Path::new("/deveco/tools/ohpm/bin/ohpm");
        let error = verify_ohos_tool_paths(
            &OhosToolPaths {
                linker,
                cc,
                cxx,
                ar,
                ranlib,
                sysroot,
                hdc,
                hvigorw,
                ohpm,
            },
            |path| path != hvigorw,
            |_| true,
        )
        .expect_err("missing hvigorw must fail");
        let message = error.to_string();
        assert!(message.contains("hvigorw"), "{message}");
        assert!(
            message.contains("/deveco/tools/hvigor/bin/hvigorw"),
            "{message}"
        );
        for name in [
            "OHOS_SDK_NATIVE",
            "OHOS_NDK_HOME",
            "OHOS_SDK_HOME",
            "DEVECO_SDK_HOME",
        ] {
            assert!(message.contains(name), "{message}");
        }
    }

    /// UT: missing or non-executable linker/hdc are reported in order.
    #[test]
    fn verify_ohos_tool_paths_reports_missing_linker_and_hdc() {
        let linker = Path::new("/sdk/llvm/bin/clang");
        let cc = Path::new("/sdk/llvm/bin/clang-cc");
        let cxx = Path::new("/sdk/llvm/bin/clang++");
        let ar = Path::new("/sdk/llvm/bin/llvm-ar");
        let ranlib = Path::new("/sdk/llvm/bin/llvm-ranlib");
        let sysroot = Path::new("/sdk/native/sysroot");
        let hdc = Path::new("/sdk/toolchains/hdc");
        let hvigorw = Path::new("/deveco/hvigorw");
        let ohpm = Path::new("/deveco/ohpm");
        let paths = || OhosToolPaths {
            linker,
            cc,
            cxx,
            ar,
            ranlib,
            sysroot,
            hdc,
            hvigorw,
            ohpm,
        };

        let error = verify_ohos_tool_paths(&paths(), |path| path != linker, |_| true)
            .expect_err("missing linker must fail");
        assert!(error.to_string().contains("linker"), "{error}");
        assert!(error.to_string().contains("/sdk/llvm/bin/clang"), "{error}");

        let error = verify_ohos_tool_paths(&paths(), |path| path != hdc, |_| true)
            .expect_err("missing hdc must fail");
        assert!(error.to_string().contains("hdc"), "{error}");
        assert!(error.to_string().contains("/sdk/toolchains/hdc"), "{error}");
    }

    /// UT: a present but non-executable ohpm is rejected.
    #[test]
    fn verify_ohos_tool_paths_rejects_non_executable_ohpm() {
        let linker = Path::new("/sdk/llvm/bin/clang");
        let cc = Path::new("/sdk/llvm/bin/clang-cc");
        let cxx = Path::new("/sdk/llvm/bin/clang++");
        let ar = Path::new("/sdk/llvm/bin/llvm-ar");
        let ranlib = Path::new("/sdk/llvm/bin/llvm-ranlib");
        let sysroot = Path::new("/sdk/native/sysroot");
        let hdc = Path::new("/sdk/toolchains/hdc");
        let hvigorw = Path::new("/deveco/hvigorw");
        let ohpm = Path::new("/deveco/ohpm");
        let error = verify_ohos_tool_paths(
            &OhosToolPaths {
                linker,
                cc,
                cxx,
                ar,
                ranlib,
                sysroot,
                hdc,
                hvigorw,
                ohpm,
            },
            |path| path != ohpm,
            |_| true,
        )
        .expect_err("non-executable ohpm must fail");
        let message = error.to_string();
        assert!(message.contains("ohpm"), "{message}");
        assert!(message.contains("not executable"), "{message}");
    }

    /// UT: symlink failure falls back to a recursive copy preserving nested files.
    #[test]
    fn link_or_copy_dir_falls_back_to_recursive_copy() {
        let workspace = TempDir::new().expect("temp dir");
        let src = workspace.path().join("src-framework");
        let nested = src.join("Versions").join("A");
        std::fs::create_dir_all(&nested).expect("create nested source");
        std::fs::write(src.join("Info.plist"), "plist").expect("write top-level file");
        std::fs::write(nested.join("Framework"), "binary").expect("write nested file");

        let dst = workspace.path().join("bundle").join("Framework.framework");
        link_or_copy_with(&src, &dst, true, |_, _, _| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "simulated missing symlink privilege",
            ))
        })
        .expect("fallback copy must succeed");

        assert_eq!(
            std::fs::read_to_string(dst.join("Info.plist")).expect("copied file"),
            "plist"
        );
        assert_eq!(
            std::fs::read_to_string(dst.join("Versions").join("A").join("Framework"))
                .expect("copied nested file"),
            "binary"
        );
    }

    /// UT: link_or_copy_dir produces a readable framework path on every host.
    #[test]
    fn link_or_copy_dir_makes_source_content_readable() {
        let workspace = TempDir::new().expect("temp dir");
        let src = workspace.path().join("libframework.so");
        std::fs::write(&src, "shared-library").expect("write source");
        let dst = workspace.path().join("frameworks").join("libframework.so");

        link_or_copy_dir(&src, &dst).expect("link or copy must succeed");
        assert_eq!(
            std::fs::read_to_string(&dst).expect("read destination"),
            "shared-library"
        );
    }

    /// UT: link_or_copy_dir creates a readable directory tree with or without symlink privileges.
    #[test]
    fn link_or_copy_dir_makes_directory_content_readable() {
        let workspace = TempDir::new().expect("temp dir");
        let src = workspace.path().join("src-dir");
        std::fs::create_dir_all(src.join("nested")).expect("create source dir");
        std::fs::write(src.join("nested").join("leaf.txt"), "leaf").expect("write source file");
        let dst = workspace.path().join("bundled").join("src-dir");

        link_or_copy_dir(&src, &dst).expect("link or copy directory must succeed");
        assert_eq!(
            std::fs::read_to_string(dst.join("nested").join("leaf.txt")).expect("read leaf"),
            "leaf"
        );
    }

    /// UT: link_or_copy_with returns Ok when symlink creation succeeds.
    #[test]
    fn link_or_copy_with_succeeds_when_link_succeeds() {
        let workspace = TempDir::new().expect("temp dir");
        let src = workspace.path().join("lib.so");
        std::fs::write(&src, "so").expect("write source");
        let dst = workspace.path().join("out").join("lib.so");
        link_or_copy_with(&src, &dst, false, |_, _, _| Ok(()))
            .expect("successful link must return Ok");
    }

    /// UT: copy_dir_recursive preserves nested directory contents.
    #[test]
    fn copy_dir_recursive_preserves_nested_contents() {
        let workspace = TempDir::new().expect("temp dir");
        let src = workspace.path().join("src");
        std::fs::create_dir_all(src.join("nested")).expect("create source");
        std::fs::write(src.join("root.txt"), "root").expect("write root");
        std::fs::write(src.join("nested").join("leaf.txt"), "leaf").expect("write leaf");
        let dst = workspace.path().join("dst");

        copy_dir_recursive(&src, &dst).expect("copy must succeed");
        assert_eq!(
            std::fs::read_to_string(dst.join("root.txt")).expect("root copied"),
            "root"
        );
        assert_eq!(
            std::fs::read_to_string(dst.join("nested").join("leaf.txt")).expect("leaf copied"),
            "leaf"
        );
    }

    #[test]
    fn ohos_entry_ability_registers_ffi_plugin() {
        assert!(
            ENTRY_ABILITY_TEMPLATE
                .contains("import { ManganisFfiPlugin } from '../ffi/ManganisFfiPlugin';"),
            "EntryAbility.ets.hbs does not import ManganisFfiPlugin"
        );
        assert_eq!(
            ENTRY_ABILITY_TEMPLATE
                .matches("new LazyPlugin(() => new ManganisFfiPlugin())")
                .count(),
            1,
            "ManganisFfiPlugin must be registered exactly once"
        );
        assert_eq!(
            ENTRY_ABILITY_TEMPLATE
                .matches("import '../ffi/plugins';")
                .count(),
            1,
            "EntryAbility.ets.hbs must import the generated ffi/plugins module once"
        );
    }

    #[test]
    fn ohos_ffi_registry_template_contents() {
        let registry = crate::build::ohos_ffi::OHOS_FFI_REGISTRY_ETS;
        for needle in [
            "registerFfiProvider",
            "invokeFfiProvider",
            "Duplicate ohos.ffi provider",
            "No ohos.ffi provider registered",
        ] {
            assert!(
                registry.contains(needle),
                "missing {needle} in registry template"
            );
        }
    }

    #[test]
    fn ohos_ffi_default_project_templates() {
        let default_plugins = "// Generated by dx. Do not edit.\nexport {};\n";
        assert_eq!(
            crate::build::ohos_ffi::OHOS_FFI_PLUGINS_ETS,
            default_plugins
        );
        assert_eq!(
            crate::build::ohos_ffi::render_ffi_plugins_ets(&[]),
            default_plugins
        );
        assert_eq!(
            ENTRY_ABILITY_TEMPLATE
                .matches("new LazyPlugin(() => new ManganisFfiPlugin())")
                .count(),
            1
        );
        assert!(crate::build::ohos_ffi::OHOS_FFI_BRIDGE_PLUGIN_ETS.contains("id = \"ohos.ffi\""));
    }

    #[test]
    fn ohos_ffi_bridge_plugin_template_contents() {
        let plugin = crate::build::ohos_ffi::OHOS_FFI_BRIDGE_PLUGIN_ETS;
        for needle in [
            "extends AsyncPluginBase",
            "id = \"ohos.ffi\"",
            "\"std.string\"",
            "invokeFfiProvider",
            "JSON.parse(request.value as string)",
            "Array.isArray(parsed)",
            "Invalid ohos.ffi arguments",
            "Invalid ohos.ffi action",
            "expected '<plugin>.<method>'",
        ] {
            assert!(
                plugin.contains(needle),
                "missing {needle} in bridge plugin template"
            );
        }
    }

    /// UT (source): the bridge factory registry is test-only and lives in `mod tests`.
    #[test]
    fn ohos_plugin_factories_in_test_module() {
        let source = include_str!("request.rs").replace("\r\n", "\n");
        let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
        assert!(
            !production.contains("OHOS_PLUGIN_FACTORIES"),
            "production request.rs must not contain OHOS_PLUGIN_FACTORIES"
        );
        let tests = source
            .split_once("mod tests {")
            .map(|(_, tests)| tests)
            .unwrap_or("");
        assert!(
            tests.contains("const OHOS_PLUGIN_FACTORIES"),
            "OHOS_PLUGIN_FACTORIES must live inside mod tests"
        );
        assert!(tests.contains("fn every_bridge_factory_is_registered("));
    }

    fn doc_block_before<'a>(source: &'a str, fn_name: &str) -> &'a str {
        let marker = format!("fn {fn_name}(");
        let pos = source.find(&marker).expect("function must exist");
        let prefix = &source[..pos];
        let mut start = prefix.len();
        for line in prefix.split_inclusive('\n').rev() {
            if line.trim_start().starts_with("///") {
                start -= line.len();
            } else {
                break;
            }
        }
        &source[start..pos]
    }

    /// UT (source): doc comments sit on the functions they describe.
    #[test]
    fn rewrite_ohos_workspace_spec_doc_matches_function() {
        let source = include_str!("request.rs").replace("\r\n", "\n");
        let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
        let rewrite_doc = doc_block_before(production, "rewrite_ohos_workspace_spec");
        assert!(
            rewrite_doc.contains("Upstream plugin packages declare"),
            "{rewrite_doc}"
        );
        assert!(rewrite_doc.contains("workspace:*"), "{rewrite_doc}");
        let hap_doc = doc_block_before(production, "resolve_ohos_hap_path");
        assert!(hap_doc.contains("Resolve the final HAP path"), "{hap_doc}");
        assert!(!hap_doc.contains("Upstream plugin packages"), "{hap_doc}");
    }

    /// UT: default description uses a neutral suffix and never a placeholder sentence.
    #[test]
    fn ohos_default_description_keeps_neutral_suffix() {
        let value = ohos_default_description(None, "my-app");
        assert_eq!(value, "my-app (Dioxus OHOS app)");
        assert!(!value.contains("Please describe the basic information."));
        assert_eq!(ohos_default_description(Some("Custom"), "my-app"), "Custom");
    }
}
