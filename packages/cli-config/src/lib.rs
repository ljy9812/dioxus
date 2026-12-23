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

    if cfg!(any(target_os = "android", target_env = "ohos")) {
        // Android uses `adb reverse` and OpenHarmony uses `hdc rport` reverse port forwarding, so
        // the device always reaches the devserver through `127.0.0.1:<port>`.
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
mod tests {
    use super::*;

    fn unique_temp_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "dioxus_cli_config_{tag}_{}_{}",
            std::process::id(),
            id
        ))
    }

    fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("missing function `{signature}` in source"));
        let rest = &source[start..];
        let end = rest.find("\n}\n").map(|index| index + 3).unwrap_or(rest.len());
        &rest[..end]
    }

    /// UT: OpenHarmony directories return the documented device-side constants.
    #[test]
    fn ohos_dirs_return_documented_constants() {
        assert_eq!(OHOS_SESSION_CACHE_DIR, "/data/local/tmp/dx/");
        assert_eq!(
            OHOS_SESSION_CACHE_FALLBACK_DIR,
            "/data/storage/el2/base/files/dx/session/"
        );
        assert_eq!(OHOS_ASSET_OVERRIDE_DIR, "/data/storage/el2/base/files/dx/");
        assert_eq!(OHOS_SESSION_CACHE_DIR_ENV, "DIOXUS_OHOS_SESSION_CACHE_DIR");
        assert_eq!(
            OHOS_ASSET_OVERRIDE_DIR_ENV,
            "DIOXUS_OHOS_ASSET_OVERRIDE_DIR"
        );
        let session_env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
        let resolved = ohos_session_cache_dir();
        assert_eq!(
            resolved,
            resolve_ohos_planned_session_cache_dir(session_env.as_deref()),
            "unexpected session cache dir: {resolved:?}"
        );
        let asset_env = std::env::var(OHOS_ASSET_OVERRIDE_DIR_ENV).ok();
        let override_dir = ohos_asset_override_dir();
        assert_eq!(
            override_dir,
            resolve_ohos_asset_override_dir(asset_env.as_deref())
        );
    }

    /// UT for `resolve_ohos_session_cache_dir` with a custom environment value.
    /// # Brief: non-blank env value wins regardless of the probe; blank values are ignored.
    #[test]
    fn ut_resolve_ohos_session_cache_dir_prefers_env() {
        assert_eq!(
            resolve_ohos_session_cache_dir(Some("/tmp/custom"), |_| false),
            PathBuf::from("/tmp/custom")
        );
        assert_eq!(
            resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| false),
            PathBuf::from("/tmp/custom")
        );
        assert_eq!(
            resolve_ohos_session_cache_dir(Some("   "), |_| true),
            PathBuf::from(OHOS_SESSION_CACHE_DIR)
        );
    }

    /// UT for `resolve_ohos_session_cache_dir` when the default path is writable.
    /// # Brief: probe true selects the documented default path.
    #[test]
    fn ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true() {
        assert_eq!(
            resolve_ohos_session_cache_dir(None, |dir| dir == Path::new(OHOS_SESSION_CACHE_DIR)),
            PathBuf::from(OHOS_SESSION_CACHE_DIR)
        );
    }

    /// UT for `resolve_ohos_session_cache_dir` when the default path is not writable.
    /// # Brief: probe false falls back to the sandbox session directory, not the asset override
    /// directory.
    #[test]
    fn ut_resolve_ohos_session_cache_dir_falls_back_to_session_dir() {
        let fallback = resolve_ohos_session_cache_dir(None, |_| false);
        assert_eq!(fallback, PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR));
        assert_ne!(fallback, PathBuf::from(OHOS_ASSET_OVERRIDE_DIR));
    }

    /// UT for `resolve_ohos_asset_override_dir`.
    /// # Brief: env override wins, blank env is ignored and None returns the sandbox default.
    #[test]
    fn ut_resolve_ohos_asset_override_dir_env_override() {
        assert_eq!(
            resolve_ohos_asset_override_dir(Some("/tmp/assets")),
            PathBuf::from("/tmp/assets")
        );
        assert_eq!(
            resolve_ohos_asset_override_dir(Some("  ")),
            PathBuf::from(OHOS_ASSET_OVERRIDE_DIR)
        );
        assert_eq!(
            resolve_ohos_asset_override_dir(None),
            PathBuf::from(OHOS_ASSET_OVERRIDE_DIR)
        );
    }

    /// UT for the planned session cache directory resolver.
    /// # Brief: non-blank trimmed env wins; blank/None return the sandbox session fallback.
    #[test]
    fn ut_resolve_ohos_planned_session_cache_dir_env_and_fallback() {
        assert_eq!(
            resolve_ohos_planned_session_cache_dir(Some("  /tmp/custom  ")),
            PathBuf::from("/tmp/custom")
        );
        assert_eq!(
            resolve_ohos_planned_session_cache_dir(Some("   ")),
            PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
        );
        assert_eq!(
            resolve_ohos_planned_session_cache_dir(None),
            PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
        );
        let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
        assert_eq!(
            ohos_planned_session_cache_dir(),
            resolve_ohos_planned_session_cache_dir(env.as_deref())
        );
    }

    /// UT for the multi-target `.env` planning directories.
    /// # Brief: without an override both device probe outcomes (temp and fallback) are covered.
    #[test]
    fn ut_resolve_ohos_planned_env_dirs_cover_both_device_probe_outcomes() {
        let dirs = resolve_ohos_planned_env_dirs(None);
        assert_eq!(
            dirs,
            vec![
                PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR),
                PathBuf::from(OHOS_SESSION_CACHE_DIR)
            ]
        );
        let probe_true = resolve_ohos_session_cache_dir(None, |_| true);
        let probe_false = resolve_ohos_session_cache_dir(None, |_| false);
        assert_eq!(probe_true, PathBuf::from(OHOS_SESSION_CACHE_DIR));
        assert_eq!(probe_false, PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR));
        assert!(dirs.contains(&probe_true));
        assert!(dirs.contains(&probe_false));
        assert_eq!(resolve_ohos_planned_env_dirs(Some("   ")), dirs);
        let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
        assert_eq!(
            ohos_planned_env_dirs(),
            resolve_ohos_planned_env_dirs(env.as_deref())
        );
    }

    /// UT for the multi-target `.env` planning directories with an explicit override.
    /// # Brief: an override yields a single target that both device probe outcomes resolve to.
    #[test]
    fn ut_resolve_ohos_planned_env_dirs_env_override_single_target() {
        let dirs = resolve_ohos_planned_env_dirs(Some("  /tmp/custom  "));
        assert_eq!(dirs, vec![PathBuf::from("/tmp/custom")]);
        let probe_true = resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| true);
        let probe_false = resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| false);
        assert_eq!(probe_true, PathBuf::from("/tmp/custom"));
        assert_eq!(probe_false, PathBuf::from("/tmp/custom"));
        assert!(dirs.contains(&probe_true));
        assert!(dirs.contains(&probe_false));
    }

    /// UT for the remote staging directory resolver.
    /// # Brief: non-blank env wins; blank/None return the shell-writable temporary directory.
    #[test]
    fn ut_resolve_ohos_remote_staging_dir_env_and_default() {
        assert_eq!(
            resolve_ohos_remote_staging_dir(Some("/custom")),
            PathBuf::from("/custom")
        );
        assert_eq!(
            resolve_ohos_remote_staging_dir(Some("  /custom  ")),
            PathBuf::from("/custom")
        );
        assert_eq!(
            resolve_ohos_remote_staging_dir(None),
            PathBuf::from("/data/local/tmp/dx/")
        );
        assert_eq!(
            resolve_ohos_remote_staging_dir(Some("   ")),
            PathBuf::from("/data/local/tmp/dx/")
        );
        let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
        assert_eq!(
            ohos_remote_staging_dir(),
            resolve_ohos_remote_staging_dir(env.as_deref())
        );
    }

    /// UT for the pure platform-precedence helper backing `session_cache_dir`.
    /// # Brief: android -> ohos -> DIOXUS_SESSION_CACHE_DIR; mobile platforms ignore the desktop
    /// variable.
    #[test]
    fn ut_session_cache_dir_from_platform_precedence() {
        let android = PathBuf::from("/android");
        let ohos = PathBuf::from("/ohos");
        assert_eq!(
            session_cache_dir_from(
                true,
                false,
                Some("/x"),
                android.clone(),
                ohos.clone()
            ),
            Some(android.clone())
        );
        assert_eq!(
            session_cache_dir_from(true, true, Some("/x"), android.clone(), ohos.clone()),
            Some(android)
        );
        assert_eq!(
            session_cache_dir_from(false, true, Some("/x"), PathBuf::from("/a"), ohos.clone()),
            Some(ohos.clone())
        );
        assert_eq!(
            session_cache_dir_from(false, true, None, PathBuf::from("/a"), ohos.clone()),
            Some(ohos)
        );
        assert_eq!(
            session_cache_dir_from(
                false,
                false,
                Some("/x"),
                PathBuf::from("/a"),
                PathBuf::from("/b")
            ),
            Some(PathBuf::from("/x"))
        );
        assert_eq!(
            session_cache_dir_from(
                false,
                false,
                None,
                PathBuf::from("/a"),
                PathBuf::from("/b")
            ),
            None
        );
    }

    /// UT: on host targets `ohos_session_cache_dir` returns the planned device path
    /// without probing or creating host filesystem paths.
    #[test]
    fn ut_ohos_session_cache_dir_host_uses_planned_value() {
        #[cfg(not(target_env = "ohos"))]
        {
            let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
            let expected = resolve_ohos_planned_session_cache_dir(env.as_deref());
            let default_path = Path::new(OHOS_SESSION_CACHE_DIR);
            let existed_before = default_path.exists();
            let resolved = ohos_session_cache_dir();
            assert_eq!(resolved, expected);
            assert_eq!(resolved, ohos_planned_session_cache_dir());
            if env
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .is_none()
            {
                assert_eq!(
                    resolved,
                    PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
                );
            }
            if !existed_before {
                assert!(
                    !default_path.exists(),
                    "ohos_session_cache_dir must not create host paths"
                );
            }
        }
    }

    /// UT (source): host planning helpers never touch the host filesystem and the
    /// host branch of `ohos_session_cache_dir` uses the planned resolver.
    #[test]
    fn ohos_planned_helpers_do_not_touch_host_fs() {
        const SOURCE: &str = include_str!("lib.rs");
        let prod = SOURCE.split("#[cfg(test)]").next().unwrap();

        for signature in [
            "pub fn resolve_ohos_planned_session_cache_dir(",
            "pub fn ohos_planned_session_cache_dir(",
            "pub fn resolve_ohos_planned_env_dirs(",
            "pub fn ohos_planned_env_dirs(",
            "pub fn resolve_ohos_remote_staging_dir(",
            "pub fn ohos_remote_staging_dir(",
            "pub fn session_cache_dir_from(",
        ] {
            let body = function_body(prod, signature);
            for forbidden in [
                "std::fs",
                "probe_writable_dir",
                "create_dir_all",
                "remove_file",
                "remove_dir",
            ] {
                assert!(
                    !body.contains(forbidden),
                    "{signature} must not reference `{forbidden}`: {body}"
                );
            }
        }

        let ohos_session = function_body(prod, "pub fn ohos_session_cache_dir(");
        assert!(ohos_session.contains("#[cfg(target_env = \"ohos\")]"));
        assert!(ohos_session.contains("resolve_ohos_session_cache_dir("));
        assert!(ohos_session.contains("#[cfg(not(target_env = \"ohos\"))]"));
        assert!(ohos_session.contains("resolve_ohos_planned_session_cache_dir("));
        assert!(!ohos_session.contains("std::fs"));
    }

    /// UT for `probe_writable_dir`.
    /// # Brief: a fresh temp directory is writable and leaves no probe file behind.
    #[test]
    fn ut_probe_writable_dir_temp_dir() {
        let dir = unique_temp_dir("probe_temp");
        assert!(probe_writable_dir(&dir));
        let probe_leftovers: Vec<_> = std::fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .starts_with(".dioxus_write_probe_")
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert!(probe_leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `probe_writable_dir`.
    /// # Brief: stale probe files from other processes or with unparseable names are removed,
    /// unrelated files are preserved and no current-process probe remains.
    #[test]
    fn ut_probe_writable_dir_cleans_stale_probe_files() {
        let dir = unique_temp_dir("probe_clean_stale");
        std::fs::create_dir_all(&dir).unwrap();
        let stale_pid = std::process::id() + 1;
        let stale_pid_probe = dir.join(format!("{PROBE_FILE_PREFIX}{stale_pid}_0"));
        let stale_garbage = dir.join(format!("{PROBE_FILE_PREFIX}garbage"));
        let keep = dir.join("keep.txt");
        std::fs::write(&stale_pid_probe, b"stale").unwrap();
        std::fs::write(&stale_garbage, b"stale").unwrap();
        std::fs::write(&keep, b"keep").unwrap();

        assert!(probe_writable_dir(&dir));

        assert!(
            !stale_pid_probe.exists(),
            "stale pid probe should be removed"
        );
        assert!(
            !stale_garbage.exists(),
            "unparseable probe should be removed"
        );
        assert!(keep.exists(), "unrelated file must be preserved");
        let current_prefix = format!("{PROBE_FILE_PREFIX}{}_", std::process::id());
        let current_leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&current_prefix)
            })
            .collect();
        assert!(current_leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `probe_writable_dir_with`.
    /// # Brief: a successful write is still considered writable when removing the probe fails.
    #[test]
    fn ut_probe_writable_dir_removal_failure_is_still_writable() {
        let dir = unique_temp_dir("probe_removal_failure");
        assert!(probe_writable_dir_with(&dir, |_| true, |_| false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `probe_writable_dir_with`.
    /// # Brief: a failed write is not writable.
    #[test]
    fn ut_probe_writable_dir_write_failure_is_not_writable() {
        let dir = unique_temp_dir("probe_write_failure");
        assert!(!probe_writable_dir_with(&dir, |_| false, |_| true));
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .starts_with(PROBE_FILE_PREFIX)
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `probe_writable_dir`.
    /// # Brief: when the directory cannot be created (parent path is a file), probing returns
    /// false.
    #[test]
    fn ut_probe_writable_dir_create_dir_failure_is_not_writable() {
        let file_path = unique_temp_dir("probe_parent_file");
        std::fs::write(&file_path, b"not a dir").unwrap();
        assert!(!probe_writable_dir(&file_path));
        assert!(file_path.is_file());
        let _ = std::fs::remove_file(&file_path);
    }

    /// UT for `next_probe_file_name`.
    /// # Brief: consecutive probe names differ and encode the current process id after the
    /// prefix.
    #[test]
    fn ut_probe_file_name_is_unique_and_pid_parseable() {
        let first = next_probe_file_name();
        let second = next_probe_file_name();
        assert_ne!(first, second);
        for name in [&first, &second] {
            assert!(name.starts_with(PROBE_FILE_PREFIX));
            let pid = name
                .strip_prefix(PROBE_FILE_PREFIX)
                .unwrap()
                .split('_')
                .next()
                .unwrap()
                .parse::<u32>()
                .unwrap();
            assert_eq!(pid, std::process::id());
        }
    }

    /// UT: Android keeps its own session cache path after the doc fix.
    #[test]
    fn android_session_cache_dir_keeps_its_path() {
        assert_eq!(
            android_session_cache_dir(),
            PathBuf::from("/data/local/tmp/dx/")
        );
    }

    /// UT: the mobile devserver address always uses the reverse-forwarded localhost.
    #[test]
    fn devserver_raw_addr_parses_port_without_panicking() {
        let addr = devserver_raw_addr();
        if cfg!(any(target_os = "android", target_env = "ohos")) {
            assert!(addr.is_some());
        }
    }

    /// UT: `session_cache_dir` delegates to the pure precedence helper on the current target.
    #[test]
    fn ut_session_cache_dir_matches_platform_precedence() {
        let env = std::env::var(SESSION_CACHE_DIR).ok();
        let expected = session_cache_dir_from(
            cfg!(target_os = "android"),
            cfg!(target_env = "ohos"),
            env.as_deref(),
            android_session_cache_dir(),
            ohos_session_cache_dir(),
        );
        assert_eq!(session_cache_dir(), expected);
    }

    /// UT: stale probe cleanup is a no-op when the directory cannot be read.
    #[test]
    fn ut_cleanup_stale_probe_files_ignores_unreadable_dir() {
        let missing = unique_temp_dir("cleanup_missing");
        cleanup_stale_probe_files(&missing, std::process::id());
        assert!(!missing.exists());
    }
}
