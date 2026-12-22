//! WebView capability cases: cookie round trip and PDF export (OHOS only),
//! plus manual devtools/print verification placeholders.
//!
//! On OHOS `WebView::delete_cookie` returns an explicit
//! `OpenHarmonyWebviewError` (the platform cookie store has no per-cookie
//! deletion); `set_cookie` + `cookies_for_url` is the covered round trip.

use crate::harness::{TestFuture, TestOutcome};

pub const DEVTOOLS_MANUAL_REASON: &str = "manual: debug build open/close devtools and verify \
    is_devtools_open() and the devtools UI; release records devtools as disabled";

pub const PRINT_PDF_MANUAL_REASON: &str = "manual: trigger print and verify the system print \
    dialog, then open report_dir/webview-export.pdf from webview.pdf_export";

/// Manual: devtools open/close visibility.
pub fn devtools_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(DEVTOOLS_MANUAL_REASON.to_string()) })
}

/// Manual: system print dialog and PDF output visual check.
pub fn print_pdf_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(PRINT_PDF_MANUAL_REASON.to_string()) })
}

/// Writes a Domain cookie and polls `cookies_for_url` until it is visible.
#[cfg(target_env = "ohos")]
pub fn cookie_roundtrip() -> TestFuture {
    Box::pin(async {
        use crate::harness::timeout;
        use dioxus::mobile::wry::cookie::Cookie;
        use std::time::Duration;

        let outcome = timeout::with_timeout(Duration::from_secs(10), async {
            let cookie = Cookie::build(("runner_cookie", "runner-value"))
                .domain("runner.invalid")
                .path("/")
                .build();

            let window = dioxus::mobile::window();
            if let Err(error) = window.webview.set_cookie(&cookie) {
                return TestOutcome::Fail(format!("set_cookie failed: {error}"));
            }

            for _ in 0..50 {
                match window.webview.cookies_for_url("https://runner.invalid/") {
                    Ok(cookies) => {
                        if cookies.iter().any(|cookie| {
                            cookie.name() == "runner_cookie" && cookie.value() == "runner-value"
                        }) {
                            return TestOutcome::Pass;
                        }
                    }
                    Err(error) => {
                        return TestOutcome::Fail(format!("cookies_for_url error: {error}"))
                    }
                }
                futures_timer::Delay::new(Duration::from_millis(100)).await;
            }

            TestOutcome::Fail("cookie runner_cookie=runner-value not observed".to_string())
        })
        .await;

        match outcome {
            Some(outcome) => outcome,
            None => TestOutcome::Fail("cookie roundtrip did not return within 10s".to_string()),
        }
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn cookie_roundtrip() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}

/// Exports the current page with OHOS `create_pdf`, retrying while the page is
/// not loaded, then validates the `%PDF-` header and non-empty size.
#[cfg(target_env = "ohos")]
pub fn pdf_export() -> TestFuture {
    Box::pin(async {
        use crate::harness::{report_dir, timeout};
        use dioxus::mobile::wry::WebViewExtOhos;
        use std::io::Read;
        use std::sync::mpsc;
        use std::time::Duration;

        let outcome = timeout::with_timeout(Duration::from_secs(30), async {
            let path = report_dir().join("webview-export.pdf");
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let path_str = path.to_string_lossy().to_string();

            let window = dioxus::mobile::window();
            let (tx, rx) = mpsc::channel::<bool>();
            let mut last_error: Option<String> = None;
            let mut last_callback: Option<bool> = None;
            let mut exported = false;

            for _ in 0..20 {
                match rx.try_recv() {
                    Ok(true) => {
                        exported = true;
                        break;
                    }
                    Ok(false) => {
                        last_callback = Some(false);
                        last_error = Some("create_pdf callback reported false".to_string());
                    }
                    Err(_) => {}
                }

                let tx = tx.clone();
                if let Err(error) = window.webview.create_pdf(
                    &path_str,
                    None,
                    Box::new(move |ok| {
                        let _ = tx.send(ok);
                    }),
                ) {
                    last_error = Some(format!("create_pdf error: {error}"));
                }

                futures_timer::Delay::new(Duration::from_millis(250)).await;
            }

            if !exported {
                if let Ok(true) = rx.try_recv() {
                    exported = true;
                } else if let Ok(false) = rx.try_recv() {
                    last_callback = Some(false);
                }
            }

            if !exported {
                return TestOutcome::Fail(format!(
                    "PDF export did not succeed: last_error={last_error:?} last_callback={last_callback:?}"
                ));
            }

            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.len() > 0 => {}
                Ok(metadata) => {
                    return TestOutcome::Fail(format!(
                        "exported PDF is empty: {} bytes",
                        metadata.len()
                    ))
                }
                Err(error) => {
                    return TestOutcome::Fail(format!(
                        "exported PDF missing at {}: {error}",
                        path.display()
                    ))
                }
            }

            let mut header = [0u8; 5];
            match std::fs::File::open(&path).and_then(|mut file| file.read_exact(&mut header)) {
                Ok(()) if &header == b"%PDF-" => TestOutcome::Pass,
                Ok(()) => TestOutcome::Fail(format!(
                    "exported PDF header mismatch: {:?}",
                    &header
                )),
                Err(error) => TestOutcome::Fail(format!(
                    "failed to read exported PDF {}: {error}",
                    path.display()
                )),
            }
        })
        .await;

        match outcome {
            Some(outcome) => outcome,
            None => TestOutcome::Fail("pdf export did not return within 30s".to_string()),
        }
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn pdf_export() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}
