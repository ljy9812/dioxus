//! OHOS system clipboard: text, HTML and image read/write, clear, and typed
//! degradation when the read permission is missing.
//!
//! Built on the `ohos.clipboard` bridge plugin. Reading requires
//! `ohos.permission.READ_PASTEBOARD` (or a matching signing-profile ACL); when
//! the native read is refused for that reason the read APIs return an error
//! whose payload downcasts to [`ClipboardPermissionDenied`], so callers can
//! distinguish missing permission from other failures with
//! [`is_permission_denied`].
//!
//! # HTML read semantics
//!
//! `read_html` reads the `text/html` MIME representation from the system
//! clipboard. The platform may only return plain text or omit the HTML
//! fragment entirely (a platform limitation), so callers must handle `None`
//! and plain-text degradation; HTML bytes that are not valid UTF-8 return an
//! error instead of being lossily decoded.

use std::fmt;

/// Error returned when a clipboard read is refused for missing permission.
///
/// Match on this type (or call [`is_permission_denied`]) to treat the
/// clipboard as unavailable rather than failing hard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardPermissionDenied {
    /// Human-readable platform message explaining the refusal.
    pub message: String,
}

impl fmt::Display for ClipboardPermissionDenied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ClipboardPermissionDenied {}

/// Returns `true` when the error payload is a [`ClipboardPermissionDenied`].
pub fn is_permission_denied(error: &anyhow::Error) -> bool {
    error.downcast_ref::<ClipboardPermissionDenied>().is_some()
}

/// Builds a clipboard read error, using [`ClipboardPermissionDenied`] for
/// permission-class messages and a plain `anyhow` error otherwise.
pub fn clipboard_read_error(message: impl Into<String>) -> anyhow::Error {
    let message = message.into();
    if read_error_degrades(&message) {
        anyhow::Error::new(ClipboardPermissionDenied { message })
    } else {
        anyhow::anyhow!(message)
    }
}

/// Validates RGBA image dimensions against the byte length.
///
/// `rgba.len()` must equal `width * height * 4` for a non-zero size. Overflow
/// during the multiplication is reported as an error rather than wrapping.
pub fn validate_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|size| size.checked_mul(4));
    let Some(expected) = expected else {
        return Err("clipboard image dimensions overflow".to_string());
    };
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err("clipboard RGBA length must equal nonzero width * height * 4".to_string());
    }
    Ok(())
}

/// Returns `true` when a clipboard read error means "permission missing".
///
/// Matches a `READ_PASTEBOARD` hint, `permission denied`, an `authorization`
/// error that also mentions `clipboard`/`pasteboard`, or a standalone `201`
/// token (split on non-digits, so `4201` does not match) accompanied by an
/// API 13 context. The API 13 context uses standalone tokens split on
/// non-alphanumeric characters: either `api` immediately followed by `13`
/// (`API 13`, `API-13`, `API_13`) or the single token `api13`, so `API 130`
/// does not match. A bare `authorization` or isolated `201` is not treated
/// as a permission refusal.
pub(crate) fn read_error_degrades(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    if lower.contains("read_pasteboard")
        || lower.contains("permission denied")
        || (lower.contains("authorization")
            && (lower.contains("clipboard") || lower.contains("pasteboard")))
    {
        return true;
    }
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let has_201 = lower
        .split(|c: char| !c.is_ascii_digit())
        .any(|token| token == "201");
    let has_api_13_context =
        tokens.windows(2).any(|window| window == ["api", "13"]) || tokens.contains(&"api13");
    has_201 && has_api_13_context
}

#[cfg(target_env = "ohos")]
pub use imp::*;

#[cfg(target_env = "ohos")]
mod imp {
    use openharmony_ability_plugin_clipboard::ClipboardClient;

    use super::clipboard_read_error;

    pub use openharmony_ability_plugin_clipboard::{
        ClipboardMimeContent, ClipboardMimeSnapshot, ClipboardRecord,
    };

    fn client() -> anyhow::Result<ClipboardClient> {
        let app = crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
        ClipboardClient::new(&app).map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Converts a read error into a typed error without panicking; permission
    /// refusals become [`crate::clipboard::ClipboardPermissionDenied`].
    fn degrade_or_err<T>(error: impl std::fmt::Display) -> anyhow::Result<T> {
        let message = error.to_string();
        Err(clipboard_read_error(message))
    }

    /// Reads plain text from the system clipboard.
    pub async fn read_text() -> anyhow::Result<Option<String>> {
        match client()?.read_text().await {
            Ok(value) => Ok(value),
            Err(error) => degrade_or_err(error),
        }
    }

    /// Writes plain text to the system clipboard.
    pub async fn write_text(text: impl Into<String>) -> anyhow::Result<()> {
        client()?
            .write_text(text)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Reads HTML from the system clipboard via the `text/html` MIME type.
    ///
    /// The system clipboard may only provide plain text or omit the HTML
    /// fragment entirely (platform limitation); callers should handle `None`
    /// and plain-text degradation. Invalid UTF-8 returns an error.
    pub async fn read_html() -> anyhow::Result<Option<String>> {
        let client = client()?;
        match client.read_mime(vec!["text/html".to_string()], false).await {
            Ok(response) => match response.contents.into_iter().next() {
                Some(content) => {
                    let html = String::from_utf8(content.data)
                        .map_err(|_| anyhow::anyhow!("OHOS clipboard HTML is not valid UTF-8"))?;
                    Ok(Some(html))
                }
                None => Ok(None),
            },
            Err(error) => degrade_or_err(error),
        }
    }

    /// Writes HTML to the system clipboard.
    pub async fn write_html(html: impl Into<String>) -> anyhow::Result<()> {
        client()?
            .write_html(html)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Reads an image from the system clipboard as PNG bytes.
    pub async fn read_image_png() -> anyhow::Result<Option<Vec<u8>>> {
        match client()?.read_content().await {
            Ok(content) => Ok(content.png),
            Err(error) => degrade_or_err(error),
        }
    }

    /// Writes PNG bytes to the system clipboard.
    pub async fn write_image_png(png: &[u8]) -> anyhow::Result<()> {
        client()?
            .write_encoded_image(png)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Writes an RGBA image to the system clipboard (encoded as PNG).
    pub async fn write_image_rgba(rgba: &[u8], width: u32, height: u32) -> anyhow::Result<()> {
        super::validate_rgba(rgba, width, height).map_err(anyhow::Error::msg)?;
        client()?
            .write_image(rgba, width, height)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Clears the system clipboard.
    pub async fn clear() -> anyhow::Result<()> {
        client()?
            .clear()
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Returns the native pasteboard change counter (requires API 18+).
    ///
    /// This is not a subscription and is not globally monotonic; errors are
    /// reported as-is rather than degraded to permission refusals.
    pub fn revision() -> anyhow::Result<u32> {
        client()?
            .revision()
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Reads the requested MIME representations from the clipboard.
    pub async fn read_mime(
        mimes: Vec<String>,
        list: bool,
    ) -> anyhow::Result<ClipboardMimeSnapshot> {
        match client()?.read_mime(mimes, list).await {
            Ok(snapshot) => Ok(snapshot),
            Err(error) => degrade_or_err(error),
        }
    }

    /// Writes exact MIME representations to the clipboard.
    pub async fn write_mime(contents: Vec<ClipboardMimeContent>) -> anyhow::Result<()> {
        client()?
            .write_mime(contents)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Reads clipboard records.
    pub async fn read_records() -> anyhow::Result<Vec<ClipboardRecord>> {
        match client()?.read_records().await {
            Ok(records) => Ok(records),
            Err(error) => degrade_or_err(error),
        }
    }

    /// Writes clipboard records.
    pub async fn write_records(records: Vec<ClipboardRecord>) -> anyhow::Result<()> {
        client()?
            .write_records(records)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Writes file URIs to the clipboard.
    pub async fn write_uris(uris: Vec<String>) -> anyhow::Result<()> {
        client()?
            .write_uris(uris)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_rgba_dimensions_are_rejected() {
        assert!(validate_rgba(&[], 0, 0).is_err());
        assert!(validate_rgba(&[0u8; 15], 2, 2).is_err());
        assert!(validate_rgba(&[0u8; 16], 2, 2).is_ok());
    }

    #[test]
    fn read_permission_error_degrades_to_none() {
        for message in [
            "check READ_PASTEBOARD and the signing profile ACL",
            "clipboard authorization must be obtained by the application",
            "Permission denied while reading pasteboard",
            "native clipboard requires OpenHarmony API 13 or later (201)",
        ] {
            assert!(read_error_degrades(message), "{message}");
        }
        for message in [
            "native clipboard requires OpenHarmony API 18",
            "native clipboard requires OpenHarmony API 18 (201)",
            "authorization failed",
            "authorization token missing",
            "1..512 records",
            "4201",
        ] {
            assert!(!read_error_degrades(message), "{message}");
        }
    }

    /// UT for the 201 heuristic requiring API 13 context.
    /// # Brief: 201 only degrades when an API 13 context is also present; API 130 is not API 13.
    #[test]
    fn ut_201_requires_api13_context() {
        assert!(read_error_degrades(
            "native clipboard requires OpenHarmony API 13 or later (201)"
        ));
        assert!(read_error_degrades("OpenHarmony API-13 required (201)"));
        assert!(read_error_degrades("api13 (201)"));
        assert!(!read_error_degrades("OpenHarmony API 18 (201)"));
        assert!(!read_error_degrades("OpenHarmony API 130 (201)"));
        assert!(!read_error_degrades("API 130 (201)"));
        assert!(!read_error_degrades("API 13 without token"));
        assert!(!read_error_degrades("201"));
    }

    /// UT for `read_error_degrades` token and context boundaries.
    /// # Brief: API 13 context must be standalone adjacent tokens or `api13`; case and separators normalize; digit boundaries keep 201 exact.
    #[test]
    fn ut_clipboard_read_error_degrades_boundary_tokens() {
        for message in [
            "API 13 (201)",
            "OPENHARMONY API 13 (201)",
            "OpenHarmony API_13 (201)",
            "OpenHarmony API\t13 (201)",
            "OpenHarmony api-13 (201)",
            "api13 (201)",
            "API 13 (201) trailing text",
        ] {
            assert!(read_error_degrades(message), "{message}");
        }
        for message in [
            "OpenHarmony API 130 (201)",
            "API 130 (201)",
            "api13x (201)",
            "api 13 (2010)",
            "api 1301 (201)",
            "api 201 13",
            "api 1 3 (201)",
            "API 13 without token",
        ] {
            assert!(!read_error_degrades(message), "{message}");
        }
        assert!(!read_error_degrades("201"));
        assert!(!read_error_degrades("4201 api 13"));
    }

    /// UT for new clipboard API error mapping.
    /// # Brief: permission messages map to ClipboardPermissionDenied for read_mime/read_records.
    #[test]
    fn ut_clipboard_new_api_error_mapping() {
        for message in [
            "read_mime failed: Permission denied while reading pasteboard",
            "read_records failed: check READ_PASTEBOARD and the signing profile ACL",
        ] {
            let error = clipboard_read_error(message);
            assert!(is_permission_denied(&error), "{message}");
        }
        let revision_error = clipboard_read_error("revision requires OpenHarmony API 18");
        assert!(!is_permission_denied(&revision_error));
    }

    /// UT for `clipboard_read_error` and `is_permission_denied`.
    /// # Brief: permission-class messages downcast to `ClipboardPermissionDenied`; other messages do not.
    #[test]
    fn ut_clipboard_read_error_downcast_positive_and_negative() {
        let denied = clipboard_read_error("Permission denied while reading pasteboard");
        assert!(is_permission_denied(&denied));
        assert!(denied.downcast_ref::<ClipboardPermissionDenied>().is_some());
        assert_eq!(
            denied.to_string(),
            "Permission denied while reading pasteboard"
        );

        let other = clipboard_read_error("native clipboard requires OpenHarmony API 18");
        assert!(!is_permission_denied(&other));
        assert!(other.downcast_ref::<ClipboardPermissionDenied>().is_none());
        assert_eq!(
            other.to_string(),
            "native clipboard requires OpenHarmony API 18"
        );
    }

    /// Source assertion for clipboard HTML read semantics and revision docs.
    /// # Brief: production documents the `text/html` MIME read, plain-text/HTML degradation,
    /// invalid UTF-8 errors, and the API 18+ revision boundary.
    #[test]
    fn ut_clipboard_html_read_doc() {
        let production = include_str!("clipboard.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let compact: String = production
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '/')
            .collect();
        assert!(
            production.contains("text/html"),
            "docs must mention the text/html MIME type"
        );
        assert!(
            compact.contains("plaintextoromittheHTMLfragment")
                || compact.contains("plaintext/HTMLdegradation"),
            "docs must describe plain-text/HTML degradation"
        );
        assert!(
            compact.contains("InvalidUTF-8returnsanerror")
                || compact.contains("notvalidUTF-8returnanerror"),
            "docs must describe UTF-8 decode errors"
        );
        assert!(
            compact.contains("requiresAPI18+") || compact.contains("APIlevel18"),
            "revision docs must mention API 18"
        );
        assert!(
            production.contains("client.read_mime(vec![\"text/html\".to_string()], false)"),
            "read_html must read via the text/html MIME type"
        );
    }
}
