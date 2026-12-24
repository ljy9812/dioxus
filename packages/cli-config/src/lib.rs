//! <div align="center">
//!     <img
//!         src="https://github.com/user-attachments/assets/6c7e227e-44ff-4e53-824a-67949051149c"
//!         alt="Build web, desktop, and mobile apps with a single codebase."
//!         width="100%"
//!         class="darkmode-image"
//!     >
//! </div>
//!
//! # Dioxus CLI configuration
//!
//! This crate exposes the various configuration options that the Dioxus CLI sets when running the
//! application during development.
//!
//! Note that these functions will return a different value when running under the CLI, so make sure
//! not to rely on them when running in a production environment.
//!
//! ## Constants
//!
//! The various constants here are the names of the environment variables that the CLI sets. We recommend
//! using the functions in this crate to access the values of these environment variables indirectly.
//!
//! The CLI uses this crate and the associated constants to *set* the environment variables, but as
//! a consumer of the CLI, you would want to read the values of these environment variables using
//! the provided functions.
//!
//! ## Example Usage
//!
//! We recommend using the functions here to access the values of the environment variables set by the CLI.
//! For example, you might use the [`fullstack_address_or_localhost`] function to get the address that
//! the CLI is requesting the application to be served on.
//!
//! ```rust, ignore
//! async fn launch_axum(app: axum::Router<()>) {
//!     // Read the PORT and ADDR environment variables set by the CLI
//!     let addr = dioxus_cli_config::fullstack_address_or_localhost();
//!
//!     // Bind to the address and serve the application
//!     let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
//!     axum::serve(listener, app.into_make_service())
//!         .await
//!         .unwrap();
//! }
//! ```
//!
//! ## Stability
//!
//! The *values* that these functions return are *not* guaranteed to be stable between patch releases
//! of Dioxus. At any time, we might change the values that the CLI sets or the way that they are read.
//!
//! We also don't guarantee the stability of the env var names themselves. If you want to rely on a
//! particular env var, use the defined constants in your code.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const CLI_ENABLED_ENV: &str = "DIOXUS_CLI_ENABLED";
pub const SERVER_IP_ENV: &str = "IP";
pub const SERVER_PORT_ENV: &str = "PORT";
pub const DEVSERVER_IP_ENV: &str = "DIOXUS_DEVSERVER_IP";
pub const DEVSERVER_PORT_ENV: &str = "DIOXUS_DEVSERVER_PORT";
pub const ALWAYS_ON_TOP_ENV: &str = "DIOXUS_ALWAYS_ON_TOP";
pub const ASSET_ROOT_ENV: &str = "DIOXUS_ASSET_ROOT";
pub const APP_TITLE_ENV: &str = "DIOXUS_APP_TITLE";
pub const PRODUCT_NAME_ENV: &str = "DIOXUS_PRODUCT_NAME";

#[deprecated(since = "0.6.0", note = "The CLI currently does not set this.")]
#[doc(hidden)]
pub const OUT_DIR: &str = "DIOXUS_OUT_DIR";
pub const SESSION_CACHE_DIR: &str = "DIOXUS_SESSION_CACHE_DIR";
pub const BUILD_ID: &str = "DIOXUS_BUILD_ID";
/// Device-side temporary session cache directory used on OpenHarmony.
///
/// Shell-writable staging directory on device; the device-side writability probe targets this
/// path and the host CLI stages files here by default via [`ohos_remote_staging_dir`].
pub const OHOS_SESSION_CACHE_DIR: &str = "/data/local/tmp/dx/";
/// Device-side sandbox session cache fallback used on OpenHarmony.
///
/// Used when [`OHOS_SESSION_CACHE_DIR`] is not writable by the app process. Kept separate from
/// [`OHOS_ASSET_OVERRIDE_DIR`] so session files (such as `.env`) and asset overrides do not share
/// a directory.
pub const OHOS_SESSION_CACHE_FALLBACK_DIR: &str = "/data/storage/el2/base/files/dx/session/";
/// Device-side sandbox directory where OpenHarmony debug builds can read asset overrides.
pub const OHOS_ASSET_OVERRIDE_DIR: &str = "/data/storage/el2/base/files/dx/";
/// Environment variable overriding the OpenHarmony session cache directory.
pub const OHOS_SESSION_CACHE_DIR_ENV: &str = "DIOXUS_OHOS_SESSION_CACHE_DIR";
/// Environment variable overriding the OpenHarmony asset override directory.
pub const OHOS_ASSET_OVERRIDE_DIR_ENV: &str = "DIOXUS_OHOS_ASSET_OVERRIDE_DIR";

/// Reads an environment variable at runtime in debug mode or at compile time in
/// release mode. When bundling in release mode, we will not be running under the
/// environment variables that the CLI sets, so we need to read them at compile time.
macro_rules! read_env_config {
    ($name:expr) => {{
        #[cfg(debug_assertions)]
        {
            // In debug mode, read the environment variable set by the CLI at runtime
            std::env::var($name).ok()
        }

        #[cfg(not(debug_assertions))]
        {
            // In release mode, read the environment variable set by the CLI at compile time
            // This means the value will still be available when running the application
            // standalone.
            // We don't always read the environment variable at compile time to avoid rebuilding
            // this crate when the environment variable changes.
            option_env!($name).map(ToString::to_string)
        }
    }};
}

/// Get the address of the devserver for use over a raw socket
///
/// This returns a [`SocketAddr`], meaning that you still need to connect to it using a socket with
/// the appropriate protocol and path.
///
/// For reference, the devserver typically lives on `127.0.0.1:8080` and serves the devserver websocket
/// on `127.0.0.1:8080/_dioxus`.
pub fn devserver_raw_addr() -> Option<SocketAddr> {
    let port = std::env::var(DEVSERVER_PORT_ENV).ok();

    if cfg!(target_os = "android") {
        // Since `adb reverse` is used for Android, the 127.0.0.1 will always be
        // the correct IP address.
        let port = port.unwrap_or("8080".to_string());
        return Some(format!("127.0.0.1:{}", port).parse().unwrap());
    }

    if cfg!(target_env = "ohos") {
        // OpenHarmony uses `hdc rport` reverse port forwarding, so the device
        // always reaches the devserver through `127.0.0.1:<port>`.
        let port = port.unwrap_or("8080".to_string());
        let raw = format!("127.0.0.1:{}", port);
        return raw.parse().ok();
    }

    let port = port?;
    let ip = std::env::var(DEVSERVER_IP_ENV).ok()?;

    format!("{}:{}", ip, port).parse().ok()
}

/// Get the address of the devserver for use over a websocket
///
/// This is meant for internal use, though if you are building devtools around Dioxus, this would be
/// useful to connect as a "listener" to the devserver.
///
/// Unlike [`devserver_raw_addr`], this returns a string that can be used directly to connect to the
/// devserver over a websocket. IE `ws://127.0.0.1:8080/_dioxus`.
pub fn devserver_ws_endpoint() -> Option<String> {
    let addr = devserver_raw_addr()?;
    Some(format!("ws://{addr}/_dioxus"))
}

/// Get the IP that the server should be bound to.
///
/// This is set by the CLI and is used to bind the server to a specific address.
/// You can manually set the ip by setting the `IP` environment variable.
///
/// ```sh
/// IP=0.0.0.0 ./server
/// ```
pub fn server_ip() -> Option<IpAddr> {
    std::env::var(SERVER_IP_ENV)
        .ok()
        .and_then(|s| s.parse().ok())
}

/// Get the port that the server should listen on.
///
/// This is set by the CLI and is used to bind the server to a specific port.
/// You can manually set the port by setting the `PORT` environment variable.
///
/// ```sh
/// PORT=8081 ./server
/// ```
pub fn server_port() -> Option<u16> {
    std::env::var(SERVER_PORT_ENV)
        .ok()
        .and_then(|s| s.parse().ok())
}

/// Get the full address that the server should listen on.
///
/// This is a convenience function that combines the `server_ip` and `server_port` functions and then
/// falls back to `localhost:8080` if the environment variables are not set.
///
/// ## Example
///
/// ```rust, ignore
/// async fn launch_axum(app: axum::Router<()>) {
///     // Read the PORT and ADDR environment variables set by the CLI
///     let addr = dioxus_cli_config::fullstack_address_or_localhost();
///
///     // Bind to the address and serve the application
///     let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
///     axum::serve(listener, app.into_make_service())
///         .await
///         .unwrap();
/// }
/// ```
///
/// ## Stability
///
/// In the future, we might change the address from 127.0.0.1 to 0.0.0.0.
pub fn fullstack_address_or_localhost() -> SocketAddr {
    let ip = server_ip().unwrap_or_else(|| IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
    let port = server_port().unwrap_or(8080);
    SocketAddr::new(ip, port)
}

/// Get the title of the application, usually set by the Dioxus.toml.
///
/// This is used to set the title of the desktop window if the app itself doesn't set it.
pub fn app_title() -> Option<String> {
    read_env_config!("DIOXUS_APP_TITLE")
}

/// Check if the application should forced to "float" on top of other windows.
///
/// The CLI sets this based on the `--always-on-top` flag and the settings system.
pub fn always_on_top() -> Option<bool> {
    std::env::var(ALWAYS_ON_TOP_ENV)
        .ok()
        .and_then(|s| s.parse().ok())
}

/// Check if the CLI is enabled when running the application.
///
/// The CLI *always* sets this value to true when running the application.
///
/// ## Note
///
/// On Android and the Web, this *might* not be reliable since there isn't always a consistent way to
/// pass off the CLI environment variables to the application.
pub fn is_cli_enabled() -> bool {
    // todo: (jon) - on android and web we should fix this...
    std::env::var(CLI_ENABLED_ENV).is_ok()
}

/// Get the path where the application will be served from.
///
/// This is used by the router to format the URLs. For example, an app with a base path of `dogapp` will
/// be served at `http://localhost:8080/dogapp`.
///
/// All assets will be served from this base path as well, ie `http://localhost:8080/dogapp/assets/logo.png`.
#[allow(unreachable_code)]
pub fn base_path() -> Option<String> {
    // This may trigger when compiling to the server if you depend on another crate that pulls in
    // the web feature. It might be better for the renderers to provide the current platform
    // as a global context
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    {
        return web_base_path();
    }

    read_env_config!("DIOXUS_ASSET_ROOT")
}

#[cfg(feature = "web")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
        export function getMetaContents(meta_name) {
            const selector = document.querySelector(`meta[name="${meta_name}"]`);
            if (!selector) {
                return null;
            }
            return selector.content;
        }
    "#)]
extern "C" {
    #[wasm_bindgen(js_name = getMetaContents)]
    pub fn get_meta_contents(selector: &str) -> Option<String>;
}

/// Get the path where the application is served from in the browser.
///
/// This uses wasm_bindgen on the browser to extract the base path from a meta element.
#[cfg(feature = "web")]
pub fn web_base_path() -> Option<String> {
    // In debug mode, we get the base path from the meta element which can be hot reloaded and changed without recompiling
    #[cfg(debug_assertions)]
    {
        thread_local! {
            static BASE_PATH: std::cell::OnceCell<Option<String>> = const { std::cell::OnceCell::new() };
        }
        BASE_PATH.with(|f| f.get_or_init(|| get_meta_contents(ASSET_ROOT_ENV)).clone())
    }

    // In release mode, we get the base path from the environment variable
    #[cfg(not(debug_assertions))]
    {
        option_env!("DIOXUS_ASSET_ROOT").map(ToString::to_string)
    }
}

/// Format a meta element for the base path to be used in the output HTML
#[doc(hidden)]
pub fn format_base_path_meta_element(base_path: &str) -> String {
    format!(r#"<meta name="{ASSET_ROOT_ENV}" content="{base_path}">"#,)
}

/// Get the path to the output directory where the application is being built.
///
/// This might not return a valid path - we don't recommend relying on this.
#[doc(hidden)]
#[deprecated(
    since = "0.6.0",
    note = "The does not set the OUT_DIR environment variable."
)]
pub fn out_dir() -> Option<PathBuf> {
    #[allow(deprecated)]
    {
        std::env::var(OUT_DIR).ok().map(PathBuf::from)
    }
}

/// Get the directory where this app can write to for this session that's guaranteed to be stable
/// between reloads of the same app. This is useful for emitting state like window position and size
/// so the app can restore it when it's next opened.
///
/// Note that this cache dir is really only useful for platforms that can access it. Web/Android
/// don't have access to this directory, so it's not useful for them.
///
/// Platform precedence: Android (`/data/local/tmp/dx/`) → OpenHarmony
/// ([`ohos_session_cache_dir`]) → `DIOXUS_SESSION_CACHE_DIR` (desktop only). On Android and
/// OpenHarmony the `DIOXUS_SESSION_CACHE_DIR` environment variable is ignored.
///
/// This is designed with desktop executables in mind.
pub fn session_cache_dir() -> Option<PathBuf> {
    session_cache_dir_from(
        cfg!(target_os = "android"),
        cfg!(target_env = "ohos"),
        std::env::var(SESSION_CACHE_DIR).ok().as_deref(),
        android_session_cache_dir(),
        ohos_session_cache_dir(),
    )
}

/// Pure platform-precedence helper for [`session_cache_dir`].
///
/// Order: Android directory (`target_android`) → OpenHarmony directory (`target_ohos`) →
/// `session_cache_env` (`DIOXUS_SESSION_CACHE_DIR`, used verbatim). Returns `None` only when
/// neither mobile target matches and the environment variable is unset.
pub fn session_cache_dir_from(
    target_android: bool,
    target_ohos: bool,
    session_cache_env: Option<&str>,
    android_dir: PathBuf,
    ohos_dir: PathBuf,
) -> Option<PathBuf> {
    if target_android {
        return Some(android_dir);
    }
    if target_ohos {
        return Some(ohos_dir);
    }
    session_cache_env.map(PathBuf::from)
}

/// The session cache directory for Android.
pub fn android_session_cache_dir() -> PathBuf {
    PathBuf::from("/data/local/tmp/dx/")
}

/// The session cache directory for OpenHarmony.
///
/// On the OpenHarmony target (`target_env = "ohos"`): resolves [`OHOS_SESSION_CACHE_DIR_ENV`]
/// first, then probes the default device-side temporary path (`/data/local/tmp/dx/`) for
/// writability, falling back to [`OHOS_SESSION_CACHE_FALLBACK_DIR`] when the temporary path is
/// not writable.
///
/// On host targets: returns the planned device path via
/// [`resolve_ohos_planned_session_cache_dir`] and never probes or creates host paths.
pub fn ohos_session_cache_dir() -> PathBuf {
    #[cfg(target_env = "ohos")]
    {
        resolve_ohos_session_cache_dir(
            std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref(),
            probe_writable_dir,
        )
    }
    #[cfg(not(target_env = "ohos"))]
    {
        resolve_ohos_planned_session_cache_dir(
            std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref(),
        )
    }
}

/// Resolves the OpenHarmony session cache directory on device.
///
/// A non-blank trimmed `env_value` wins; otherwise `probe` decides between the default temporary
/// path ([`OHOS_SESSION_CACHE_DIR`]) and the sandbox session fallback
/// ([`OHOS_SESSION_CACHE_FALLBACK_DIR`], never [`OHOS_ASSET_OVERRIDE_DIR`]).
pub fn resolve_ohos_session_cache_dir(
    env_value: Option<&str>,
    probe: impl Fn(&Path) -> bool,
) -> PathBuf {
    if let Some(value) = env_value.map(str::trim).filter(|value| !value.is_empty()) {
        return PathBuf::from(value);
    }
    if probe(Path::new(OHOS_SESSION_CACHE_DIR)) {
        PathBuf::from(OHOS_SESSION_CACHE_DIR)
    } else {
        PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
    }
}

/// Resolves the planned (host-side) OpenHarmony session cache directory.
///
/// Pure computation without filesystem access: a non-blank trimmed `env_value`
/// (`DIOXUS_OHOS_SESSION_CACHE_DIR`) wins; otherwise [`OHOS_SESSION_CACHE_FALLBACK_DIR`] is
/// returned, mirroring the device-side fallback when `/data/local/tmp/dx/` is not writable.
pub fn resolve_ohos_planned_session_cache_dir(env_value: Option<&str>) -> PathBuf {
    match env_value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR),
    }
}

/// Planned OpenHarmony session cache directory for the host CLI.
///
/// Reads [`OHOS_SESSION_CACHE_DIR_ENV`] and delegates to
/// [`resolve_ohos_planned_session_cache_dir`]; never probes or creates host paths.
pub fn ohos_planned_session_cache_dir() -> PathBuf {
    resolve_ohos_planned_session_cache_dir(
        std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref(),
    )
}

/// Resolves the device directories that the host CLI uploads the OpenHarmony `.env` file to.
///
/// Pure computation without filesystem access: a non-blank trimmed `env_value` yields only that
/// override directory; otherwise the device may read `.env` from either the sandbox fallback
/// ([`OHOS_SESSION_CACHE_FALLBACK_DIR`]) or the temporary directory ([`OHOS_SESSION_CACHE_DIR`])
/// depending on its writability probe, so both are returned (fallback first, temporary second).
pub fn resolve_ohos_planned_env_dirs(env_value: Option<&str>) -> Vec<PathBuf> {
    match env_value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => vec![PathBuf::from(value)],
        None => vec![
            PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR),
            PathBuf::from(OHOS_SESSION_CACHE_DIR),
        ],
    }
}

/// Host-side planning directories for the OpenHarmony `.env` upload.
///
/// Reads [`OHOS_SESSION_CACHE_DIR_ENV`] and delegates to [`resolve_ohos_planned_env_dirs`];
/// never probes or creates host paths.
pub fn ohos_planned_env_dirs() -> Vec<PathBuf> {
    resolve_ohos_planned_env_dirs(std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref())
}

/// Resolves the device-side staging directory used when pushing files to OpenHarmony devices.
///
/// Pure computation without filesystem access: a non-blank trimmed `env_value`
/// (`DIOXUS_OHOS_SESSION_CACHE_DIR`) wins; otherwise the shell-writable temporary directory
/// [`OHOS_SESSION_CACHE_DIR`] is used.
pub fn resolve_ohos_remote_staging_dir(env_value: Option<&str>) -> PathBuf {
    match env_value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => PathBuf::from(OHOS_SESSION_CACHE_DIR),
    }
}

/// Device-side staging directory used when pushing files to OpenHarmony devices.
///
/// Reads [`OHOS_SESSION_CACHE_DIR_ENV`] and delegates to [`resolve_ohos_remote_staging_dir`];
/// never probes or creates host paths.
pub fn ohos_remote_staging_dir() -> PathBuf {
    resolve_ohos_remote_staging_dir(std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok().as_deref())
}

/// The OpenHarmony runtime asset override directory that the app process can read in debug mode.
pub fn ohos_asset_override_dir() -> PathBuf {
    resolve_ohos_asset_override_dir(std::env::var(OHOS_ASSET_OVERRIDE_DIR_ENV).ok().as_deref())
}

/// Resolves the OpenHarmony asset override directory.
///
/// A non-blank `env_value` wins over the sandbox default.
pub fn resolve_ohos_asset_override_dir(env_value: Option<&str>) -> PathBuf {
    match env_value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => PathBuf::from(OHOS_ASSET_OVERRIDE_DIR),
    }
}

/// Prefix of temporary probe files created by [`probe_writable_dir`].
const PROBE_FILE_PREFIX: &str = ".dioxus_write_probe_";
/// Monotonic counter making concurrent probe file names unique within a process.
static NEXT_PROBE_ID: AtomicU64 = AtomicU64::new(0);

/// Generates a probe file name unique within this process: `<prefix><pid>_<counter>`.
fn next_probe_file_name() -> String {
    let id = NEXT_PROBE_ID.fetch_add(1, Ordering::Relaxed);
    format!("{PROBE_FILE_PREFIX}{}_{}", std::process::id(), id)
}

/// Best-effort removal of probe files left behind by other processes.
///
/// Entries whose name starts with [`PROBE_FILE_PREFIX`] and whose embedded pid is missing,
/// unparseable, or differs from `current_pid` are removed. Probe files owned by the current
/// process are kept because concurrent probes may still be in flight.
fn cleanup_stale_probe_files(dir: &Path, current_pid: u32) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(rest) = name.strip_prefix(PROBE_FILE_PREFIX) else {
            continue;
        };
        let pid = rest
            .split('_')
            .next()
            .and_then(|pid| pid.parse::<u32>().ok());
        if pid != Some(current_pid) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Returns `true` when `dir` can be created and a uniquely named probe file can be written
/// inside it.
///
/// Creates `dir` if needed and best-effort removes stale probe files left by other processes
/// (unrelated files and other probes owned by the current process are kept). A successful write
/// counts as writable even when removing the probe fails; a leftover probe is kept while its
/// owning process lives and is removed by a later probe from another process. A failed write
/// removes any partially written file and returns `false`.
pub fn probe_writable_dir(dir: &Path) -> bool {
    probe_writable_dir_with(
        dir,
        |probe| std::fs::write(probe, b"probe").is_ok(),
        |probe| std::fs::remove_file(probe).is_ok(),
    )
}

/// Testable core of [`probe_writable_dir`] with injectable write/remove operations.
///
/// Returns `true` when `write_probe` succeeds for the unique probe path, regardless of whether
/// `remove_probe` succeeds. Returns `false` when creating `dir` or writing the probe fails.
fn probe_writable_dir_with(
    dir: &Path,
    write_probe: impl Fn(&Path) -> bool,
    remove_probe: impl Fn(&Path) -> bool,
) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    cleanup_stale_probe_files(dir, std::process::id());
    let probe = dir.join(next_probe_file_name());
    if !write_probe(&probe) {
        let _ = remove_probe(&probe);
        return false;
    }
    let _ = remove_probe(&probe);
    true
}

/// The unique build id for this application, used to disambiguate between different builds of the same
/// application.
pub fn build_id() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        0
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var(BUILD_ID)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
}

/// The product name of the bundled application.
pub fn product_name() -> Option<String> {
    read_env_config!("DIOXUS_PRODUCT_NAME")
}

#[cfg(test)]
mod tests;
