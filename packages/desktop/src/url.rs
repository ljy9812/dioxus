//! External URL handling shared by desktop platforms: open a URL with the
//! system handler and, on OpenHarmony, reveal a directory in the file manager.
//!
//! Validation mirrors the `ohos.url` bridge plugin so bad input fails on the
//! caller side before any system intent is started. OHOS routes opening through
//! the URL bridge plugin; other platforms use the `webbrowser` crate.

/// Validates that `url` is an absolute URL with a scheme and no whitespace.
///
/// The scheme must start with an ASCII letter and contain only letters,
/// digits, `+`, `-`, or `.`.
pub fn validate_url(url: &str) -> Result<(), String> {
    let Some((scheme, remainder)) = url.split_once(':') else {
        return Err(
            "url must be an absolute URL with a scheme (e.g. https://... or mailto:...)".into(),
        );
    };
    let scheme = scheme.trim();
    let mut chars = scheme.chars();
    let valid_scheme = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid_scheme {
        return Err(
            "URL scheme must start with a letter and contain only letters, digits, '+', '-' or '.'"
                .into(),
        );
    }
    if remainder.is_empty() {
        return Err("url must contain a non-empty URI value".into());
    }
    if url.chars().any(char::is_whitespace) {
        return Err("url must not contain whitespace".into());
    }
    Ok(())
}

/// Validates an absolute reveal path for the file manager.
///
/// The path must be non-empty, contain no NUL or ASCII control characters,
/// start with `/`, and contain no `..` path component.
pub fn validate_reveal_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("path must not be empty".into());
    }
    // ASCII control characters include NUL (`\0`).
    if path.chars().any(|c| c.is_ascii_control()) {
        return Err("path must not contain control characters".into());
    }
    if !path.starts_with('/') {
        return Err("path must be an absolute path starting with '/'".into());
    }
    if path.split('/').any(|component| component == "..") {
        return Err("path must not contain '..' components".into());
    }
    Ok(())
}

/// Opens `url` with the platform's default URL handler.
///
/// The URL is validated before dispatch. On OpenHarmony the URL bridge plugin
/// handles the request; on other desktop platforms `webbrowser` is used.
pub async fn open_url(url: impl Into<String>) -> anyhow::Result<()> {
    let url = url.into();
    validate_url(&url).map_err(anyhow::Error::msg)?;

    #[cfg(target_env = "ohos")]
    {
        imp::open_validated_url(url).await
    }
    #[cfg(not(target_env = "ohos"))]
    {
        webbrowser::open(&url)
            .map(|_| ())
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

/// Validates `url` and opens it without blocking the caller for the handle
/// result.
///
/// On OpenHarmony the validated URL is handed to a named background thread
/// (`dioxus-open-url`) that drives the bridge future with
/// `futures::executor::block_on`; failures are logged. On other desktop
/// platforms `webbrowser::open` runs synchronously. Invalid URLs return `Err`
/// before any platform dispatch.
pub fn open_url_detached(url: impl Into<String>) -> Result<(), String> {
    let url = url.into();
    validate_url(&url)?;

    #[cfg(target_env = "ohos")]
    {
        std::thread::Builder::new()
            .name("dioxus-open-url".into())
            .spawn(move || {
                if let Err(error) = futures::executor::block_on(open_url(url)) {
                    tracing::error!("failed to open URL: {error}");
                }
            })
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_env = "ohos"))]
    {
        webbrowser::open(&url)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

#[cfg(target_env = "ohos")]
pub use imp::reveal_in_dir;

#[cfg(target_env = "ohos")]
mod imp {
    use super::{validate_reveal_path, validate_url};
    use openharmony_ability_plugin_files::FilesExt;
    use openharmony_ability_plugin_url::UrlExt;

    fn app() -> anyhow::Result<openharmony_ability::OpenHarmonyApp> {
        crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))
    }

    pub(super) async fn open_validated_url(url: String) -> anyhow::Result<()> {
        validate_url(&url).map_err(anyhow::Error::msg)?;
        app()?
            .open_url(url)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Opens `path` (an absolute real directory path) in the file manager.
    pub async fn reveal_in_dir(path: impl Into<String>) -> anyhow::Result<()> {
        let path = path.into();
        validate_reveal_path(&path).map_err(anyhow::Error::msg)?;
        app()?
            .reveal_in_dir(path)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for valid URL schemes.
    /// # Brief: http/https/mailto/custom scheme URLs with a host or path pass validation.
    #[test]
    fn ut_absolute_urls_pass_validation() {
        for url in [
            "https://example.com",
            "mailto:a@b",
            "myapp://open/path",
            "http+unix://x",
        ] {
            assert_eq!(validate_url(url), Ok(()), "{url}");
        }
    }

    /// UT for URLs missing a scheme.
    /// # Brief: empty strings, bare hosts and a scheme without payload are rejected.
    #[test]
    fn ut_url_without_scheme_is_rejected() {
        for url in ["", "example.com", "https:"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    /// UT for URLs containing whitespace.
    /// # Brief: embedded and leading whitespace are rejected.
    #[test]
    fn ut_url_with_whitespace_is_rejected() {
        for url in ["https://exa mple.com", " https://x"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    /// UT for empty reveal paths.
    /// # Brief: empty/blank paths are rejected while an absolute storage path passes.
    #[test]
    fn ut_empty_reveal_path_is_rejected() {
        assert!(validate_reveal_path("").is_err());
        assert!(validate_reveal_path("   ").is_err());
        assert_eq!(
            validate_reveal_path("/storage/Users/currentUser/Documents"),
            Ok(())
        );
    }

    /// UT for unsafe reveal path components.
    /// # Brief: relative paths, parent traversal, control characters and trailing newlines are rejected; dotted hidden names pass.
    #[test]
    fn ut_reveal_path_rejects_control_chars_relative_and_parent_components() {
        for path in [
            "relative/dir",
            "storage/dir",
            "/a/../b",
            "/..",
            "/storage/\0dir",
            "/storage/\u{1}dir",
            "/storage/dir\n",
        ] {
            assert!(validate_reveal_path(path).is_err(), "{path:?}");
        }
        assert_eq!(
            validate_reveal_path("/storage/Users/currentUser/Documents/..hidden"),
            Ok(())
        );
    }

    /// UT for detached URL opening validation.
    /// # Brief: invalid URLs are rejected synchronously before any dispatch.
    #[test]
    fn ut_open_url_detached_rejects_invalid_url_before_dispatch() {
        for url in ["", "example.com", "https:", "https://exa mple.com"] {
            assert!(open_url_detached(url).is_err(), "{url}");
        }
    }
}
