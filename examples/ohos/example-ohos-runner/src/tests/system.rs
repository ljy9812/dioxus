//! System integration tests: URL/reveal argument validation and deep-link
//! initial URI (`dioxus_desktop::{url, deep_link}`).
//!
//! The URL case only proves invalid input is rejected before any system intent
//! starts; opening a real page and the settings-driven flows stay manual.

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

/// Relative URLs, empty schemes and whitespace must all be rejected without
/// launching an external application.
pub fn open_url_validation() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            let result = timeout::with_timeout(Duration::from_secs(10), async {
                let mut accepted = Vec::new();
                for url in ["example.com", "https:", "https://exa mple.com"] {
                    if platform::url::open_url(url).await.is_ok() {
                        accepted.push(url);
                    }
                }
                let empty_reveal = platform::url::reveal_in_dir("  ").await.is_ok();
                (accepted, empty_reveal)
            })
            .await;

            match result {
                Some((accepted, false)) if accepted.is_empty() => TestOutcome::Pass,
                Some((accepted, empty_reveal)) => TestOutcome::Fail(format!(
                    "invalid URL input was accepted (urls={accepted:?}, empty reveal={empty_reveal})"
                )),
                None => TestOutcome::Fail("URL validation did not return within 10s".to_string()),
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the URL bridge is OHOS-only".to_string())
        }
    })
}

/// A normal launch carries no `want.uri`, so the cold-start deep link must be
/// `None`. If the runner was pulled up through a deep link this reports a
/// failure, since `deep_link.launch_manual` covers that path.
pub fn initial_none() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            let result =
                timeout::with_timeout(Duration::from_secs(10), platform::deep_link::initial_uri())
                    .await;

            match result {
                Some(Ok(None)) => TestOutcome::Pass,
                Some(Ok(Some(uri))) => TestOutcome::Fail(format!(
                    "a normal launch must not carry an initial deep-link URI, got {uri:?}"
                )),
                Some(Err(error)) => TestOutcome::Fail(format!("initial_uri error: {error}")),
                None => TestOutcome::Fail("initial_uri did not return within 10s".to_string()),
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the deep-link bridge is OHOS-only".to_string())
        }
    })
}
