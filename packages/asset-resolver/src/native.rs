//! Native specific utilities for resolving assets in a bundle. This module is intended for use in renderers that
//! need to resolve asset bundles for resources like images, and fonts.

use http::{status::StatusCode, Response};
use std::path::{Path, PathBuf};

use crate::{AssetPathError, NativeAssetResolveError};

/// An error that can occur when serving an asset.
#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum AssetServeError {
    /// The asset path could not be resolved.
    #[error("Failed to resolve asset: {0}")]
    ResolveError(#[from] NativeAssetResolveError),

    /// An error occurred while constructing the HTTP response.
    #[error("Failed to construct response: {0}")]
    ResponseError(#[from] http::Error),
}

/// Try to resolve the path of an asset from a given URI path.
pub(crate) fn resolve_native_asset_path(path: &str) -> Result<PathBuf, AssetPathError> {
    #[allow(clippy::unnecessary_lazy_evaluations)]
    resolve_asset_path_from_filesystem(path).ok_or_else(|| {
        #[cfg(target_os = "android")]
        {
            // If the asset exists in the Android asset manager, return the can't be represented as a path
            // error instead
            if to_java_load_asset(path).is_some() {
                return AssetPathError::CannotRepresentAsPath;
            }
        }

        #[cfg(target_env = "ohos")]
        {
            // If the asset exists in the OpenHarmony resource manager, return the can't be represented as a path
            // error instead
            if to_ohos_load_asset_exists(path) {
                return AssetPathError::CannotRepresentAsPath;
            }
        }

        AssetPathError::NotFound
    })
}

/// Normalizes a URI path into an OpenHarmony rawfile path.
///
/// Returns `None` when the decoded path is empty, a directory, not valid UTF-8,
/// or contains a `..` path component (parent traversal).
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn normalize_ohos_asset_path(filepath: &str) -> Option<String> {
    let normalized = percent_encoding::percent_decode_str(filepath)
        .decode_utf8()
        .ok()?
        .replace('\\', "/");
    let normalized = normalized.trim();
    let normalized = normalized
        .trim_start_matches("/assets/")
        .trim_start_matches('/');
    if normalized.is_empty() || normalized.ends_with('/') {
        return None;
    }
    if normalized.split('/').any(|component| component == "..") {
        return None;
    }
    Some(normalized.to_string())
}

/// Selects the first OpenHarmony rawfile candidate that `contains` reports as present.
///
/// Checks the normalized path first, then the `assets/`-prefixed fallback.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn find_rawfile_candidate(
    normalized: &str,
    contains: impl Fn(&str) -> bool,
) -> Option<String> {
    [normalized.to_string(), format!("assets/{normalized}")]
        .into_iter()
        .find(|candidate| contains(candidate))
}

/// Try to resolve the path of an asset from a given URI path.
#[cfg(not(target_env = "ohos"))]
fn resolve_asset_path_from_filesystem(path: &str) -> Option<PathBuf> {
    // If the user provided a custom asset handler, then call it and return the response if the request was handled.
    // The path is the first part of the URI, so we need to trim the leading slash.
    let mut uri_path = PathBuf::from(
        percent_encoding::percent_decode_str(path)
            .decode_utf8()
            .expect("expected URL to be UTF-8 encoded")
            .as_ref(),
    );

    // If the asset doesn't exist, or starts with `/assets/`, then we'll try to serve out of the bundle
    // This lets us handle both absolute and relative paths without being too "special"
    // It just means that our macos bundle is a little "special" because we need to place an `assets`
    // dir in the `Resources` dir.
    //
    // If there's no asset root, we use the cargo manifest dir as the root, or the current dir
    if !uri_path.exists() || uri_path.starts_with("/assets/") {
        let bundle_root = get_asset_root();
        let relative_path = uri_path.strip_prefix("/").unwrap();
        uri_path = bundle_root.join(relative_path);
    }

    // If the asset exists, return it
    uri_path.exists().then_some(uri_path)
}

/// Try to resolve the path of an asset from a given URI path.
#[cfg(target_env = "ohos")]
fn resolve_asset_path_from_filesystem(path: &str) -> Option<PathBuf> {
    // If the user provided a custom asset handler, then call it and return the response if the request was handled.
    // The path is the first part of the URI, so we need to trim the leading slash.
    let decoded = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    let mut uri_path = PathBuf::from(decoded.as_ref());

    // If the asset doesn't exist, or starts with `/assets/`, then we'll try to serve out of the bundle
    // This lets us handle both absolute and relative paths without being too "special"
    // It just means that our macos bundle is a little "special" because we need to place an `assets`
    // dir in the `Resources` dir.
    //
    // If there's no asset root, we use the cargo manifest dir as the root, or the current dir
    if !uri_path.exists() || uri_path.starts_with("/assets/") {
        let bundle_root = get_asset_root()?;
        let relative_path = uri_path
            .strip_prefix("/")
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| uri_path.clone());
        uri_path = bundle_root.join(relative_path);
    }

    // If the asset exists, return it
    uri_path.exists().then_some(uri_path)
}

struct ResolvedAsset {
    mime_type: &'static str,
    body: Vec<u8>,
}

impl ResolvedAsset {
    fn new(mime_type: &'static str, body: Vec<u8>) -> Self {
        Self { mime_type, body }
    }

    fn into_response(self) -> Result<Response<Vec<u8>>, AssetServeError> {
        Ok(Response::builder()
            .header("Content-Type", self.mime_type)
            .header("Access-Control-Allow-Origin", "*")
            .body(self.body)?)
    }
}

/// Read the bytes for an asset
pub(crate) fn resolve_native_asset(path: &str) -> Result<Vec<u8>, NativeAssetResolveError> {
    // Attempt to serve from the asset dir on android using its loader
    #[cfg(target_os = "android")]
    {
        if let Some(asset) = to_java_load_asset(path) {
            return Ok(asset);
        }
    }

    #[cfg(target_env = "ohos")]
    {
        if let Some(asset) = to_ohos_load_asset(path) {
            return Ok(asset);
        }
    }

    let Some(uri_path) = resolve_asset_path_from_filesystem(path) else {
        return Err(NativeAssetResolveError::IoError(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Asset not found",
        )));
    };
    Ok(std::fs::read(uri_path)?)
}

/// Resolve the asset and its mime type
fn resolve_asset(path: &str) -> Result<Option<ResolvedAsset>, NativeAssetResolveError> {
    // Attempt to serve from the asset dir on android using its loader
    #[cfg(target_os = "android")]
    {
        if let Some(asset) = to_java_load_asset(path) {
            let extension = path.rsplit_once('.').and_then(|(_, ext)| Some(ext));
            let mime_type = get_mime_from_ext(extension);
            return Ok(Some(ResolvedAsset::new(mime_type, asset)));
        }
    }

    #[cfg(target_env = "ohos")]
    {
        if let Some(asset) = to_ohos_load_asset(path) {
            let extension = path.rsplit_once('.').map(|(_, ext)| ext);
            let mime_type = get_mime_from_ext(extension);
            return Ok(Some(ResolvedAsset::new(mime_type, asset)));
        }
    }

    let Some(uri_path) = resolve_asset_path_from_filesystem(path) else {
        return Ok(None);
    };
    let mime_type = get_mime_from_path(&uri_path)?;
    let body = std::fs::read(uri_path)?;
    Ok(Some(ResolvedAsset::new(mime_type, body)))
}

/// Serve an asset from the filesystem or a custom asset handler.
///
/// This method properly accesses the asset directory based on the platform and serves the asset
/// wrapped in an HTTP response.
///
/// Platform specifics:
/// - On the web, this returns AssetServerError since there's no filesystem access. Use `fetch` instead.
/// - On Android, it attempts to load assets using the Android AssetManager.
/// - On OpenHarmony, it attempts to load assets using the OpenHarmony ResourceManager.
/// - On other platforms, it serves assets from the filesystem.
pub fn serve_asset(path: &str) -> Result<Response<Vec<u8>>, AssetServeError> {
    match resolve_asset(path)? {
        Some(asset) => asset.into_response(),
        None => Ok(Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(String::from("Not Found").into_bytes())?),
    }
}

/// Get the asset directory, following tauri/cargo-bundles directory discovery approach
///
/// Currently supports:
/// - [x] macOS
/// - [x] iOS
/// - [x] Windows
/// - [x] Linux (appimage)
/// - [x] Linux (rpm)
/// - [x] Linux (deb)
/// - [x] Android (returns current exe.)
#[cfg(not(target_env = "ohos"))]
#[allow(unreachable_code)]
fn get_asset_root() -> PathBuf {
    let cur_exe = std::env::current_exe().unwrap();

    // In macOS bundles, the assets are in the `Resources` directory
    if cfg!(target_os = "macos") {
        return cur_exe
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("Resources");
    }

    // In linux bundles, the assets are placed in the lib/$product_name directory
    // bin/
    //   main
    // lib/
    //   $product_name/
    //     assets/
    if cfg!(target_os = "linux") {
        if let Some(lib_dir) = cur_exe
            .parent()
            .and_then(|parent| parent.parent())
            .map(|root| root.join("lib"))
        {
            // Try the product name from the compile-time env var first
            if let Some(product_name) = dioxus_cli_config::product_name() {
                let path = lib_dir.join(&product_name);
                if path.exists() {
                    return path;
                }
            }

            // Fall back to scanning lib/ for a directory containing an `assets/` subfolder.
            // This handles debug builds where DIOXUS_PRODUCT_NAME isn't baked in.
            if let Ok(entries) = std::fs::read_dir(&lib_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() && path.join("assets").is_dir() {
                        return path;
                    }
                }
            }
        }
    }

    // For all others, the structure looks like this:
    // app.(exe/appimage)
    //   main.exe
    //   assets/
    cur_exe.parent().unwrap().to_path_buf()
}

/// Get the asset directory, following tauri/cargo-bundles directory discovery approach
///
/// On OpenHarmony, assets live in the app's `rawfile` resource root and are
/// read through the resource manager (or the debug override directory), not
/// through a filesystem path. The returned directory is therefore only a
/// best-effort filesystem root for desktop-style bundles and must not be
/// treated as the OpenHarmony rawfile root.
///
/// Currently supports:
/// - [x] macOS
/// - [x] iOS
/// - [x] Windows
/// - [x] Linux (appimage)
/// - [x] Linux (rpm)
/// - [x] Linux (deb)
/// - [x] Android (returns current exe.)
#[cfg(target_env = "ohos")]
fn get_asset_root() -> Option<PathBuf> {
    let cur_exe = std::env::current_exe().ok()?;

    // In macOS bundles, the assets are in the `Resources` directory
    #[cfg(target_os = "macos")]
    {
        return Some(cur_exe.parent()?.parent()?.join("Resources"));
    }

    // For all others, the structure looks like this:
    // app.(exe/appimage)
    //   main.exe
    //   assets/
    cur_exe.parent().map(Path::to_path_buf)
}

/// Get the mime type from a path-like string
#[cfg(not(target_env = "ohos"))]
fn get_mime_from_path(asset: &Path) -> std::io::Result<&'static str> {
    if asset.extension().is_some_and(|ext| ext == "svg") {
        return Ok("image/svg+xml");
    }

    match infer::get_from_path(asset)?.map(|f| f.mime_type()) {
        Some(f) if f != "text/plain" => Ok(f),
        _other => Ok(get_mime_by_ext(asset)),
    }
}

/// Get the mime type from a URI using its extension
#[cfg(not(target_env = "ohos"))]
fn get_mime_by_ext(trimmed: &Path) -> &'static str {
    let ext = trimmed.extension().as_ref().and_then(|ext| ext.to_str());
    get_mime_from_ext(ext)
}

/// Get the mime type from a path-like string.
///
/// Paths with an extension always go through [`get_mime_from_ext`] so they
/// match the extension table exactly (including `svg`). Paths without an
/// extension are sniffed with `infer`; when sniffing yields nothing more
/// specific than `text/plain` the unknown-extension fallback
/// (`application/octet-stream`) is returned.
#[cfg(target_env = "ohos")]
fn get_mime_from_path(asset: &Path) -> std::io::Result<&'static str> {
    if let Some(ext) = asset.extension().and_then(|ext| ext.to_str()) {
        return Ok(get_mime_from_ext(Some(ext)));
    }

    match infer::get_from_path(asset)?.map(|f| f.mime_type()) {
        Some(mime) if mime != "text/plain" => Ok(mime),
        _ => Ok(get_mime_from_ext(None)),
    }
}

/// Get the mime type from a URI using its extension
#[cfg(not(target_env = "ohos"))]
pub fn get_mime_from_ext(ext: Option<&str>) -> &'static str {
    match ext {
        // The common assets are all utf-8 encoded
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",

        // the rest... idk? probably not
        Some("mjs") => "text/javascript; charset=utf-8",
        Some("bin") => "application/octet-stream",
        Some("csv") => "text/csv",
        Some("ico") => "image/vnd.microsoft.icon",
        Some("jsonld") => "application/ld+json",
        Some("rtf") => "application/rtf",
        Some("mp4") => "video/mp4",
        // Assume HTML when a TLD is found for eg. `dioxus:://dioxuslabs.app` | `dioxus://hello.com`
        Some(_) => "text/html; charset=utf-8",
        // https://developer.mozilla.org/en-US/docs/Web/HTTP/Basics_of_HTTP/MIME_types/Common_types
        // using octet stream according to this:
        None => "application/octet-stream",
    }
}

/// Get the mime type from a URI using its extension on OpenHarmony.
///
/// Text-like types keep their UTF-8 charset; `ico` keeps its historical
/// `image/vnd.microsoft.icon` value. Unknown extensions (including TLD-like
/// fallbacks) and `None` return `application/octet-stream`.
#[cfg(target_env = "ohos")]
pub fn get_mime_from_ext(ext: Option<&str>) -> &'static str {
    get_mime_from_ext_ohos(ext)
}

/// OpenHarmony extension table used by [`get_mime_from_ext`].
///
/// Text-like types keep their UTF-8 charset; `ico` keeps its historical
/// `image/vnd.microsoft.icon` value. Unknown extensions (including TLD-like
/// fallbacks) and `None` return `application/octet-stream`.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn get_mime_from_ext_ohos(ext: Option<&str>) -> &'static str {
    match ext {
        // The common assets are all utf-8 encoded
        Some("js") => "text/javascript; charset=utf-8",
        Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("htm") => "text/html; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("bin") => "application/octet-stream",
        Some("csv") => "text/csv",
        Some("ico") => "image/vnd.microsoft.icon",
        Some("jsonld") => "application/ld+json",
        Some("rtf") => "application/rtf",
        Some("mp4") => "video/mp4",
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        Some("xml") => "application/xml",
        Some("pdf") => "application/pdf",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("webm") => "video/webm",
        Some("wasm") => "application/wasm",
        // Unknown extensions and TLD-like strings use the generic binary type.
        // https://developer.mozilla.org/en-US/docs/Web/HTTP/Basics_of_HTTP/MIME_types/Common_types
        Some(_) | None => "application/octet-stream",
    }
}

#[cfg(target_env = "ohos")]
mod ohos_resource {
    use std::sync::Mutex;

    use super::find_rawfile_candidate;
    use crate::util::RefreshableSlot;
    use openharmony_ability_plugin_resource::ResourceManager;

    /// Supplies the resource manager registered on the current `OpenHarmonyApp`.
    ///
    /// The runtime layer installs this during OHOS app setup (see
    /// `dioxus-desktop`'s `launch_ohos`); it is a closure instead of a value so
    /// it can be queried lazily — the ArkTS wrapper pushes the manager through
    /// the `ohos.resource` plugin only after the Ability is installed. A later
    /// `set_provider` call replaces the previous provider.
    pub type ResourceManagerProvider = Box<dyn Fn() -> Option<ResourceManager> + Send + Sync>;

    static PROVIDER: RefreshableSlot<ResourceManagerProvider> = RefreshableSlot::new();

    /// `NativeResourceManager` is not thread-safe, so all reads are serialized.
    static READ_LOCK: Mutex<()> = Mutex::new(());

    pub fn set_provider(provider: ResourceManagerProvider) {
        PROVIDER.replace(provider);
    }

    /// Checks whether `normalized` exists in the resource manager's rawfile directory.
    ///
    /// Only inspects the directory entry map; it never opens, sizes, or reads the file.
    pub fn rawfile_exists(normalized: &str) -> bool {
        let Some(manager) = PROVIDER.with(|provider| provider()).flatten() else {
            return false;
        };
        let _guard = READ_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        manager.with(|manager| {
            let Ok(raw_dir) = manager.open_dir("", true) else {
                return false;
            };
            find_rawfile_candidate(normalized, |candidate| {
                raw_dir.files.contains_key(candidate)
            })
            .is_some()
        })
    }

    pub fn read_rawfile(normalized: &str) -> Option<Vec<u8>> {
        // Take the manager under the provider lock, then release the provider
        // lock before acquiring the serialized read lock.
        let manager = PROVIDER.with(|provider| provider()).flatten()?;
        let _guard = READ_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // `openharmony_ability_plugin_resource::ResourceManager` synchronizes access
        // to the native manager internally; `with` exposes the binding manager.
        manager.with(|manager| {
            let raw_dir = manager.open_dir("", true).ok()?;
            let raw_path = find_rawfile_candidate(normalized, |candidate| {
                raw_dir.files.contains_key(candidate)
            })?;

            let raw_file = raw_dir.open_file64(raw_path);
            let file_size = raw_file.file_size();
            (file_size >= 0).then(|| raw_file.read(file_size))
        })
    }
}

/// Installs the runtime hook used to read `rawfile` assets from the HarmonyOS module.
///
/// Must be called by the OHOS runtime layer before any asset is resolved;
/// each call replaces the previously installed provider.
#[cfg(target_env = "ohos")]
pub fn set_ohos_resource_manager_provider(provider: ohos_resource::ResourceManagerProvider) {
    ohos_resource::set_provider(provider);
}

/// Reads a debug asset override from the OHOS asset override directory.
///
/// Only compiled for OHOS debug builds and tests, matching its sole caller in
/// `to_ohos_load_asset`'s `#[cfg(debug_assertions)]` block so release builds have no
/// dead function.
///
/// Returns `None` when no override file exists. When the override path exists
/// but is not a regular file (for example a directory), a warning containing
/// `not a file` is reported and `None` is returned. A read failure is reported
/// through `warn` and also returns `None` so the caller can fall back to
/// rawfile lookup.
#[cfg(any(all(target_env = "ohos", debug_assertions), test))]
pub(crate) fn read_ohos_debug_override(
    override_root: &Path,
    normalized: &str,
    warn: impl FnOnce(&str),
) -> Option<Vec<u8>> {
    let override_path = override_root.join(normalized);
    if !override_path.is_file() {
        if override_path.exists() {
            warn(&format!(
                "OHOS asset override path exists but is not a file; falling back to rawfile (path: {})",
                override_path.display()
            ));
        }
        return None;
    }
    match std::fs::read(&override_path) {
        Ok(bytes) => Some(bytes),
        Err(err) => {
            warn(&format!(
                "failed to read OHOS asset override {}: {err}; falling back to rawfile",
                override_path.display()
            ));
            None
        }
    }
}

#[cfg(target_env = "ohos")]
fn to_ohos_load_asset(filepath: &str) -> Option<Vec<u8>> {
    let Some(normalized) = normalize_ohos_asset_path(filepath) else {
        tracing::warn!("rejecting invalid OHOS asset path: {filepath}");
        return None;
    };

    #[cfg(debug_assertions)]
    {
        let override_root = dioxus_cli_config::ohos_asset_override_dir();
        if let Some(bytes) =
            read_ohos_debug_override(&override_root, &normalized, |msg| tracing::warn!("{msg}"))
        {
            return Some(bytes);
        }
    }

    ohos_resource::read_rawfile(&normalized)
}

/// Checks whether an asset exists without reading its contents.
///
/// Uses `is_file()` for the debug override so the existence check matches
/// [`read_ohos_debug_override`]'s `is_file()` rule (directories are ignored).
#[cfg(target_env = "ohos")]
fn to_ohos_load_asset_exists(filepath: &str) -> bool {
    let Some(normalized) = normalize_ohos_asset_path(filepath) else {
        tracing::warn!("rejecting invalid OHOS asset path: {filepath}");
        return false;
    };

    #[cfg(debug_assertions)]
    {
        if dioxus_cli_config::ohos_asset_override_dir()
            .join(&normalized)
            .is_file()
        {
            return true;
        }
    }

    ohos_resource::rawfile_exists(&normalized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_test_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "dioxus-asset-resolver-{}-{}-{}",
            std::process::id(),
            name,
            unique
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    /// UT for invalid percent-encoded UTF-8 in the filesystem path resolver.
    /// # Brief: on OpenHarmony invalid encoding resolves to `None` without panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_resolve_path_invalid_percent_utf8_returns_none() {
        assert_eq!(resolve_asset_path_from_filesystem("%FF"), None);
    }

    /// UT for invalid percent-encoded UTF-8 in the filesystem path resolver.
    /// # Brief: on non-OHOS targets upstream panics with the UTF-8 expectation message.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    #[should_panic(expected = "expected URL to be UTF-8 encoded")]
    fn ut_resolve_path_invalid_percent_utf8_panics_upstream() {
        let _ = resolve_asset_path_from_filesystem("%FF");
    }

    /// UT for the asset root discovery helper.
    /// # Brief: on OpenHarmony returns `Some` without panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_get_asset_root_is_available() {
        assert!(get_asset_root().is_some());
    }

    /// UT for the asset root discovery helper.
    /// # Brief: on non-OHOS targets returns the existing upstream `PathBuf` root.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    fn ut_get_asset_root_is_available() {
        assert!(get_asset_root().exists());
    }

    /// UT for `normalize_ohos_asset_path`.
    /// # Brief: leading slash variants normalize to the same relative path while blank, directory and invalid UTF-8 inputs return None.
    #[test]
    fn ut_normalize_ohos_asset_path_variants() {
        for input in [
            "/assets/img/logo.png",
            "\\assets\\img\\logo.png",
            "/img/logo.png",
            "img/logo.png",
        ] {
            assert_eq!(
                normalize_ohos_asset_path(input).as_deref(),
                Some("img/logo.png"),
                "input {input:?}"
            );
        }

        for input in [" ", "/", "dir/", "%FF"] {
            assert_eq!(normalize_ohos_asset_path(input), None, "input {input:?}");
        }
    }

    /// UT for `normalize_ohos_asset_path` rejecting parent-directory traversal.
    /// # Brief: any `..` component after percent-decoding and backslash normalization returns None.
    #[test]
    fn ut_normalize_ohos_asset_path_rejects_parent_traversal() {
        for input in [
            "../secret",
            "/assets/../secret",
            "a/../b",
            "..\\secret",
            "%2e%2e/secret",
            "/assets/%2E%2E/x",
            "assets/../",
        ] {
            assert_eq!(normalize_ohos_asset_path(input), None, "input {input:?}");
        }
        assert_eq!(
            normalize_ohos_asset_path("a/b.txt").as_deref(),
            Some("a/b.txt")
        );
        assert_eq!(
            normalize_ohos_asset_path("/assets/a/b.txt").as_deref(),
            Some("a/b.txt")
        );
    }

    /// UT for `find_rawfile_candidate`.
    /// # Brief: the normalized candidate wins over the assets-prefixed fallback and no match returns None.
    #[test]
    fn ut_find_rawfile_candidate_selection() {
        assert_eq!(
            find_rawfile_candidate("img.png", |candidate| candidate == "assets/img.png").as_deref(),
            Some("assets/img.png")
        );
        assert_eq!(
            find_rawfile_candidate("img.png", |candidate| candidate == "img.png").as_deref(),
            Some("img.png")
        );
        assert_eq!(
            find_rawfile_candidate("img.png", |candidate| {
                candidate == "img.png" || candidate == "assets/img.png"
            })
            .as_deref(),
            Some("img.png")
        );
        assert_eq!(find_rawfile_candidate("img.png", |_| false), None);
    }

    /// UT for `read_ohos_debug_override` with an existing override file.
    /// # Brief: existing override bytes are returned and the warn callback is not invoked.
    #[test]
    fn ut_read_ohos_debug_override_reads_existing_file() {
        let dir = temp_test_dir("read-existing");
        let nested = dir.join("nested");
        std::fs::create_dir_all(&nested).expect("create nested dir");
        std::fs::write(nested.join("hello.txt"), b"hi").expect("write override file");

        let mut warnings: Vec<String> = Vec::new();
        let bytes = read_ohos_debug_override(&dir, "nested/hello.txt", |msg| {
            warnings.push(msg.to_string())
        });
        assert_eq!(bytes, Some(b"hi".to_vec()));
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `read_ohos_debug_override` when no override file exists.
    /// # Brief: a missing override returns `None` without invoking the warn callback.
    #[test]
    fn ut_read_ohos_debug_override_missing_returns_none() {
        let dir = temp_test_dir("missing");

        let mut warnings: Vec<String> = Vec::new();
        let bytes =
            read_ohos_debug_override(&dir, "hello.txt", |msg| warnings.push(msg.to_string()));
        assert_eq!(bytes, None);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `read_ohos_debug_override` when the override path exists but is not a file.
    /// # Brief: a directory at the override path triggers exactly one warning containing
    /// `not a file` and falls back to `None`.
    #[test]
    fn ut_read_ohos_debug_override_directory_warns_not_a_file() {
        let dir = temp_test_dir("not-a-file");
        let override_path = dir.join("hello.txt");
        std::fs::create_dir_all(&override_path).expect("create directory at override path");

        let mut warnings: Vec<String> = Vec::new();
        let bytes =
            read_ohos_debug_override(&dir, "hello.txt", |msg| warnings.push(msg.to_string()));
        assert_eq!(bytes, None);
        assert_eq!(warnings.len(), 1, "warnings: {warnings:?}");
        let message = &warnings[0];
        assert!(message.contains("not a file"), "message: {message}");
        assert!(
            message.contains(&override_path.display().to_string()),
            "message: {message}"
        );
        assert!(
            message.contains("falling back to rawfile"),
            "message: {message}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for the OHOS MIME extension table.
    /// # Brief: every documented extension maps to its expected MIME type; unknown
    /// extensions and `None` map to `application/octet-stream`.
    #[test]
    fn ut_get_mime_from_ext_ohos_table() {
        let table: &[(&str, &str)] = &[
            ("js", "text/javascript; charset=utf-8"),
            ("mjs", "text/javascript; charset=utf-8"),
            ("css", "text/css; charset=utf-8"),
            ("json", "application/json; charset=utf-8"),
            ("svg", "image/svg+xml; charset=utf-8"),
            ("html", "text/html; charset=utf-8"),
            ("htm", "text/html; charset=utf-8"),
            ("txt", "text/plain; charset=utf-8"),
            ("bin", "application/octet-stream"),
            ("csv", "text/csv"),
            ("ico", "image/vnd.microsoft.icon"),
            ("jsonld", "application/ld+json"),
            ("rtf", "application/rtf"),
            ("mp4", "video/mp4"),
            ("png", "image/png"),
            ("jpg", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("gif", "image/gif"),
            ("webp", "image/webp"),
            ("bmp", "image/bmp"),
            ("avif", "image/avif"),
            ("xml", "application/xml"),
            ("pdf", "application/pdf"),
            ("mp3", "audio/mpeg"),
            ("wav", "audio/wav"),
            ("webm", "video/webm"),
            ("wasm", "application/wasm"),
        ];
        assert_eq!(table.len(), 27);
        let mut seen = std::collections::BTreeSet::new();
        for (ext, expected) in table {
            assert!(seen.insert(*ext), "duplicate extension: {ext}");
            assert_eq!(
                get_mime_from_ext_ohos(Some(ext)),
                *expected,
                "extension: {ext}"
            );
        }
        assert_eq!(
            get_mime_from_ext_ohos(Some("unknownext")),
            "application/octet-stream"
        );
        assert_eq!(
            get_mime_from_ext_ohos(Some("com")),
            "application/octet-stream"
        );
        assert_eq!(get_mime_from_ext_ohos(None), "application/octet-stream");
    }

    /// UT for the upstream MIME extension mapping on non-OHOS targets.
    /// # Brief: unknown extensions and TLD-like strings fall back to HTML, and svg keeps its charset.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    fn ut_get_mime_from_ext_matches_upstream() {
        assert_eq!(
            get_mime_from_ext(Some("js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            get_mime_from_ext(Some("svg")),
            "image/svg+xml; charset=utf-8"
        );
        assert_eq!(get_mime_from_ext(Some("png")), "text/html; charset=utf-8");
        assert_eq!(get_mime_from_ext(Some("com")), "text/html; charset=utf-8");
        assert_eq!(
            get_mime_from_ext(Some("unknownext")),
            "text/html; charset=utf-8"
        );
        assert_eq!(get_mime_from_ext(None), "application/octet-stream");
    }

    /// UT for `get_mime_from_path` consistency with the OHOS extension table.
    /// # Brief: files with an extension use the extension table directly (including svg),
    /// unknown extensions fall back to octet-stream, and extension-less files are sniffed
    /// by content with `text/plain`/unknown sniff results falling back to octet-stream.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_get_mime_from_path_matches_ext_table() {
        let dir = temp_test_dir("mime-path");
        let png_bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

        let cases: &[(&str, &[u8])] = &[
            ("a.png", b"not really png"),
            ("a.js", b"console.log(1)"),
            ("a.css", b"body{}"),
            ("a.html", b"<p>x</p>"),
            ("a.svg", b"<svg/>"),
            ("a.unknownext", b"opaque"),
        ];
        let mime = |path: &Path| get_mime_from_path(path).expect("mime type should resolve");
        for (name, contents) in cases {
            let path = dir.join(name);
            std::fs::write(&path, contents).expect("write fixture");
            let ext = path.extension().and_then(|ext| ext.to_str());
            assert_eq!(mime(&path), get_mime_from_ext(ext), "fixture: {name}");
        }
        assert_eq!(mime(&dir.join("a.png")), "image/png");
        assert_eq!(mime(&dir.join("a.unknownext")), "application/octet-stream");
        assert_eq!(mime(&dir.join("a.svg")), "image/svg+xml; charset=utf-8");

        let noext_png = dir.join("noext_png");
        std::fs::write(&noext_png, png_bytes).expect("write png fixture");
        assert_eq!(mime(&noext_png), "image/png");

        let noext_txt = dir.join("noext_txt");
        std::fs::write(&noext_txt, b"hello world").expect("write txt fixture");
        assert_eq!(mime(&noext_txt), "application/octet-stream");

        let noext_bin = dir.join("noext_bin");
        std::fs::write(&noext_bin, [0u8, 1, 2, 3, 4, 5]).expect("write bin fixture");
        assert_eq!(mime(&noext_bin), "application/octet-stream");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// UT for `get_mime_from_path` on non-OHOS targets.
    /// # Brief: svg short-circuits to `image/svg+xml`, unknown extensions fall back to the
    /// upstream HTML mapping, and extension-less files are sniffed by content.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    fn ut_get_mime_from_path_matches_upstream() {
        let dir = temp_test_dir("mime-path");
        let png_bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

        let cases: &[(&str, &[u8], &str)] = &[
            ("a.png", b"not really png", "text/html; charset=utf-8"),
            ("a.js", b"console.log(1)", "text/javascript; charset=utf-8"),
            ("a.css", b"body{}", "text/css; charset=utf-8"),
            ("a.html", b"<p>x</p>", "text/html"),
            ("a.svg", b"<svg/>", "image/svg+xml"),
            ("a.unknownext", b"opaque", "text/html; charset=utf-8"),
        ];
        let mime = |path: &Path| get_mime_from_path(path).expect("mime type should resolve");
        for (name, contents, expected) in cases {
            let path = dir.join(name);
            std::fs::write(&path, contents).expect("write fixture");
            assert_eq!(mime(&path), *expected, "fixture: {name}");
        }

        let noext_png = dir.join("noext_png");
        std::fs::write(&noext_png, png_bytes).expect("write png fixture");
        assert_eq!(mime(&noext_png), "image/png");

        let noext_txt = dir.join("noext_txt");
        std::fs::write(&noext_txt, b"hello world").expect("write txt fixture");
        assert_eq!(mime(&noext_txt), "application/octet-stream");

        let noext_bin = dir.join("noext_bin");
        std::fs::write(&noext_bin, [0u8, 1, 2, 3, 4, 5]).expect("write bin fixture");
        assert_eq!(mime(&noext_bin), "application/octet-stream");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Source assertion for `get_asset_root` documentation.
    /// # Brief: docs explain that OpenHarmony rawfile assets are not filesystem paths
    /// and the returned directory is not the rawfile root.
    #[test]
    fn ut_get_asset_root_doc() {
        let production = include_str!("native.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production
            .find("/// On OpenHarmony, assets live in the app's `rawfile`")
            .expect("OHOS get_asset_root docs present");
        let end = production[start..]
            .find("fn get_asset_root(")
            .map(|offset| start + offset)
            .expect("OHOS get_asset_root follows docs");
        let docs = &production[start..end];
        assert!(docs.contains("OpenHarmony"), "docs: {docs}");
        assert!(docs.contains("rawfile"), "docs: {docs}");
        assert!(docs.contains("filesystem path"), "docs: {docs}");
    }

    /// UT source guard for the OHOS debug override load path.
    /// # Brief: `to_ohos_load_asset` uses the warning helper, `tracing::warn!`, and the rawfile fallback.
    #[test]
    fn ut_ohos_load_asset_uses_debug_override_helper() {
        let source = include_str!("native.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        let start = production
            .find("fn to_ohos_load_asset(")
            .expect("to_ohos_load_asset present");
        let rest = &production[start..];
        let end = rest.find("\n}").expect("function end");
        let function = &rest[..end];
        assert!(
            function.contains("read_ohos_debug_override"),
            "function: {function}"
        );
        assert!(function.contains("tracing::warn!"), "function: {function}");
        assert!(
            function.contains("ohos_resource::read_rawfile"),
            "function: {function}"
        );
        assert!(
            !function.contains("if let Ok(bytes) = std::fs::read"),
            "silent override read still present: {function}"
        );
    }

    /// UT source guard for dead-code allowances and OHOS cfg gating.
    /// # Brief: lib/util/native production segments contain no `allow(dead_code)`, `mod util` is cfg-gated,
    /// both OHOS helpers use `#[cfg(any(target_env = "ohos", test))]`, and the debug-only override
    /// helper is additionally gated on `debug_assertions` to avoid OHOS release dead code.
    #[test]
    fn ut_asset_resolver_has_no_dead_code_allow() {
        fn production_source(source: &'static str) -> String {
            source
                .split("#[cfg(test)]")
                .next()
                .expect("production segment")
                .replace("\r\n", "\n")
        }

        let lib = production_source(include_str!("lib.rs"));
        let util = production_source(include_str!("util.rs"));
        let native = production_source(include_str!("native.rs"));

        for (name, source) in [("lib.rs", &lib), ("util.rs", &util), ("native.rs", &native)] {
            assert!(
                !source.contains("allow(dead_code)"),
                "{name} still contains allow(dead_code)"
            );
        }

        assert!(
            lib.contains(
                "#[cfg(all(feature = \"native\", any(target_env = \"ohos\", test)))]\nmod util;"
            ),
            "lib.rs mod util cfg missing"
        );

        for helper in ["normalize_ohos_asset_path", "find_rawfile_candidate"] {
            let needle =
                format!("#[cfg(any(target_env = \"ohos\", test))]\npub(crate) fn {helper}(");
            assert!(native.contains(&needle), "native.rs {helper} cfg missing");
        }

        assert!(
            native.contains(
                "#[cfg(any(all(target_env = \"ohos\", debug_assertions), test))]\npub(crate) fn read_ohos_debug_override("
            ),
            "native.rs read_ohos_debug_override cfg missing debug_assertions gate"
        );
    }
}

#[cfg(target_os = "android")]
pub(crate) fn to_java_load_asset(filepath: &str) -> Option<Vec<u8>> {
    let normalized = filepath
        .trim_start_matches("/assets/")
        .trim_start_matches('/');

    // in debug mode, the asset might be under `/data/local/tmp/dx/` - attempt to read it from there if it exists
    #[cfg(debug_assertions)]
    {
        let path = dioxus_cli_config::android_session_cache_dir().join(normalized);
        if path.exists() {
            return std::fs::read(path).ok();
        }
    }

    use std::ptr::NonNull;

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();

    // Query the Asset Manager
    let asset_manager_ptr = env
        .call_method(
            unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) },
            "getAssets",
            "()Landroid/content/res/AssetManager;",
            &[],
        )
        .expect("Failed to get asset manager")
        .l()
        .expect("Failed to get asset manager as object");

    unsafe {
        let asset_manager =
            ndk_sys::AAssetManager_fromJava(env.get_native_interface(), *asset_manager_ptr);

        let asset_manager = ndk::asset::AssetManager::from_ptr(
            NonNull::new(asset_manager).expect("Invalid asset manager"),
        );

        let cstr = std::ffi::CString::new(normalized).unwrap();

        let mut asset = asset_manager.open(&cstr)?;
        Some(asset.buffer().unwrap().to_vec())
    }
}
