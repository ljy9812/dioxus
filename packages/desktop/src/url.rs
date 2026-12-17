//! OHOS external URL handling: open a URL in the system handler and reveal a
//! directory in the file manager.
//!
//! Validation mirrors the `ohos.url` bridge plugin so bad input fails on the
//! caller side before any system intent is started.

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

/// Validates a reveal path: it must not be empty or whitespace-only.
pub fn validate_reveal_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("path must not be empty".into());
    }
    Ok(())
}

#[cfg(target_env = "ohos")]
pub use imp::*;

#[cfg(target_env = "ohos")]
mod imp {
    use super::{validate_reveal_path, validate_url};
    use openharmony_ability_plugin_files::FilesExt;
    use openharmony_ability_plugin_url::UrlExt;

    fn app() -> anyhow::Result<&'static openharmony_ability::OpenHarmonyApp> {
        crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))
    }

    /// Opens `url` with the system URL handler.
    pub async fn open_url(url: impl Into<String>) -> anyhow::Result<()> {
        let url = url.into();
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

    #[test]
    fn absolute_urls_pass_validation() {
        for url in [
            "https://example.com",
            "mailto:a@b",
            "myapp://open/path",
            "http+unix://x",
        ] {
            assert_eq!(validate_url(url), Ok(()), "{url}");
        }
    }

    #[test]
    fn url_without_scheme_is_rejected() {
        for url in ["", "example.com", "https:"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn url_with_whitespace_is_rejected() {
        for url in ["https://exa mple.com", " https://x"] {
            assert!(validate_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn empty_reveal_path_is_rejected() {
        assert!(validate_reveal_path("").is_err());
        assert!(validate_reveal_path("   ").is_err());
        assert_eq!(
            validate_reveal_path("/storage/Users/currentUser/Documents"),
            Ok(())
        );
    }
}
