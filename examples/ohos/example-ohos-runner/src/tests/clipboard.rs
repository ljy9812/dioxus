//! Clipboard bridge tests (`dioxus_desktop::clipboard`).
//!
//! Reading needs `ohos.permission.READ_PASTEBOARD` (or a signing-profile ACL).
//! Writes are expected to succeed regardless; when a read is refused with
//! `ClipboardPermissionDenied` or comes back empty, the case degrades to
//! `Skip` with the reason instead of a false `Fail`. Cross-app paste stays
//! manual.

use crate::harness::{TestFuture, TestOutcome};

#[cfg(target_env = "ohos")]
use std::time::Duration;

#[cfg(target_env = "ohos")]
use crate::harness::timeout;

#[cfg(all(not(feature = "mobile"), feature = "desktop"))]
#[allow(unused_imports)]
use dioxus::desktop as platform;
#[cfg(feature = "mobile")]
#[allow(unused_imports)]
use dioxus::mobile as platform;

#[cfg(target_env = "ohos")]
const TEXT: &str = "example-ohos-runner clipboard";
#[cfg(target_env = "ohos")]
const HTML: &str = "<b>example-ohos-runner</b>";

/// Text, HTML and image writes must read back, and `clear` must empty the
/// clipboard. A refused read (missing read permission) degrades to `Skip`.
pub fn write_read_text() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            enum Step {
                Done,
                Degraded(String),
            }

            let result = timeout::with_timeout(Duration::from_secs(20), async {
                platform::clipboard::write_text(TEXT)
                    .await
                    .map_err(|error| error.to_string())?;
                let text = match platform::clipboard::read_text().await {
                    Ok(value) => value,
                    Err(error) if platform::clipboard::is_permission_denied(&error) => {
                        return Ok(Step::Degraded(format!(
                            "clipboard read permission denied: {error}; grant READ_PASTEBOARD \
                             to run the read-back checks"
                        )))
                    }
                    Err(error) => return Err(error.to_string()),
                };
                match text {
                    Some(text) if text == TEXT => {}
                    Some(text) => return Err(format!("text mismatch: {text:?}")),
                    None => {
                        return Ok(Step::Degraded(
                            "clipboard read returned empty: grant READ_PASTEBOARD to run \
                             the read-back checks"
                                .to_string(),
                        ))
                    }
                }

                platform::clipboard::write_html(HTML)
                    .await
                    .map_err(|error| error.to_string())?;
                let html = match platform::clipboard::read_html().await {
                    Ok(value) => value,
                    Err(error) if platform::clipboard::is_permission_denied(&error) => {
                        return Ok(Step::Degraded(format!(
                            "clipboard HTML read permission denied: {error}"
                        )))
                    }
                    Err(error) => return Err(error.to_string()),
                };
                match html {
                    Some(html) if html.contains("example-ohos-runner") => {}
                    Some(html) => return Err(format!("html mismatch: {html:?}")),
                    None => {
                        return Ok(Step::Degraded(
                            "clipboard HTML read returned empty".to_string(),
                        ))
                    }
                }

                platform::clipboard::write_image_rgba(&[255, 0, 0, 255], 1, 1)
                    .await
                    .map_err(|error| error.to_string())?;
                let png = match platform::clipboard::read_image_png().await {
                    Ok(value) => value,
                    Err(error) if platform::clipboard::is_permission_denied(&error) => {
                        return Ok(Step::Degraded(format!(
                            "clipboard image read permission denied: {error}"
                        )))
                    }
                    Err(error) => return Err(error.to_string()),
                };
                match png {
                    Some(png) if !png.is_empty() => {}
                    Some(_) => return Err("clipboard image read back empty PNG".to_string()),
                    None => {
                        return Ok(Step::Degraded(
                            "clipboard image read returned empty".to_string(),
                        ))
                    }
                }

                platform::clipboard::clear()
                    .await
                    .map_err(|error| error.to_string())?;
                let text = match platform::clipboard::read_text().await {
                    Ok(value) => value,
                    Err(error) if platform::clipboard::is_permission_denied(&error) => {
                        return Ok(Step::Degraded(format!(
                            "clipboard read permission denied after clear: {error}"
                        )))
                    }
                    Err(error) => return Err(error.to_string()),
                };
                match text {
                    None => {}
                    Some(text) => {
                        return Err(format!("clipboard still holds text after clear: {text:?}"))
                    }
                }

                Ok(Step::Done)
            })
            .await;

            match result {
                Some(Ok(Step::Done)) => TestOutcome::Pass,
                Some(Ok(Step::Degraded(reason))) => TestOutcome::Skip(reason),
                Some(Err(error)) => TestOutcome::Fail(error),
                None => {
                    TestOutcome::Fail("clipboard round trip did not return within 20s".to_string())
                }
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the clipboard bridge is OHOS-only".to_string())
        }
    })
}
