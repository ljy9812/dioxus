//! OHOS system clipboard: text, HTML and image read/write, clear, and graceful
//! degradation when the read permission is missing.
//!
//! Built on the `ohos.clipboard` bridge plugin. Reading requires
//! `ohos.permission.READ_PASTEBOARD` (or a matching signing-profile ACL); when
//! the native read is refused for that reason the read APIs return `Ok(None)`
//! instead of an error, so callers can treat the clipboard as empty.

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
/// Matches a `READ_PASTEBOARD` hint, an `authorization` error, `permission
/// denied`, or a standalone `201` token (split on non-digits, so `4201` does
/// not match).
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub(crate) fn read_error_degrades(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    if lower.contains("read_pasteboard")
        || lower.contains("authorization")
        || lower.contains("permission denied")
    {
        return true;
    }
    lower
        .split(|c: char| !c.is_ascii_digit())
        .any(|token| token == "201")
}

#[cfg(target_env = "ohos")]
pub use imp::*;

#[cfg(target_env = "ohos")]
mod imp {
    use openharmony_ability_plugin_clipboard::ClipboardClient;

    use super::read_error_degrades;

    fn client() -> anyhow::Result<ClipboardClient> {
        let app = crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
        ClipboardClient::new(app).map_err(|error| anyhow::anyhow!(error.to_string()))
    }

    /// Converts a read error into `Ok(None)` when it indicates a missing
    /// permission, otherwise propagates it.
    fn degrade_or_err<T>(error: impl std::fmt::Display) -> anyhow::Result<Option<T>> {
        let message = error.to_string();
        if read_error_degrades(&message) {
            tracing::warn!("OHOS clipboard read degraded to empty: {message}");
            Ok(None)
        } else {
            Err(anyhow::anyhow!(message))
        }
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

    /// Reads HTML from the system clipboard.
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
            "1..512 records",
            "4201",
        ] {
            assert!(!read_error_degrades(message), "{message}");
        }
    }
}
