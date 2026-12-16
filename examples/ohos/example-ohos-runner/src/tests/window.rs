#![allow(unused_imports)]

use std::time::Duration;

use dioxus::prelude::*;

use crate::harness::{timeout, TestFuture, TestOutcome};

#[cfg(all(not(feature = "mobile"), feature = "desktop"))]
use dioxus::desktop as platform;
#[cfg(feature = "mobile")]
use dioxus::mobile as platform;

/// `tao` on OHOS has no synchronous title query: `title()` returns the last
/// `set_title` intent. This asserts the intent mirror, not the native bar text
/// (that remains a manual check).
pub fn title() -> TestFuture {
    Box::pin(async {
        #[cfg(any(feature = "mobile", feature = "desktop"))]
        {
            const MARKER: &str = "example-ohos-runner: title";
            let window = platform::window();
            let original = window.title();
            window.set_title(MARKER);
            let echoed = window.title();
            window.set_title(&original);

            if echoed == MARKER {
                TestOutcome::Pass
            } else {
                TestOutcome::Fail(format!("title read-back mismatch: {echoed:?}"))
            }
        }
        #[cfg(not(any(feature = "mobile", feature = "desktop")))]
        {
            TestOutcome::Skip("built without mobile/desktop renderer feature".to_string())
        }
    })
}

/// The tao window's physical inner size and the webview's CSS viewport must
/// both be non-zero; a zero on either side means the window/geometry bridge is
/// broken even though the DOM rendered.
pub fn inner_size() -> TestFuture {
    Box::pin(async {
        #[cfg(any(feature = "mobile", feature = "desktop"))]
        {
            let physical = platform::window().inner_size();
            let script = r#"return {
                w: window.innerWidth,
                h: window.innerHeight,
                dpr: window.devicePixelRatio
            };"#;

            match timeout::with_timeout(
                Duration::from_secs(10),
                document::eval(script).join::<serde_json::Value>(),
            )
            .await
            {
                Some(Ok(value)) => {
                    let css_width = value["w"].as_f64().unwrap_or(0.0);
                    let css_height = value["h"].as_f64().unwrap_or(0.0);
                    if physical.width > 0
                        && physical.height > 0
                        && css_width > 0.0
                        && css_height > 0.0
                    {
                        TestOutcome::Pass
                    } else {
                        TestOutcome::Fail(format!("physical={physical:?} css={value}"))
                    }
                }
                Some(Err(error)) => TestOutcome::Fail(format!("eval error: {error}")),
                None => TestOutcome::Fail("eval did not return within 10s".to_string()),
            }
        }
        #[cfg(not(any(feature = "mobile", feature = "desktop")))]
        {
            TestOutcome::Skip("built without mobile/desktop renderer feature".to_string())
        }
    })
}
