//! Notification bridge tests (`dioxus_desktop::notification`).
//!
//! `show` raises the system permission dialog the first time, so it is a
//! `Manual` case; the URI round trip and dismissal need no permission and run
//! automatically.

use crate::harness::{TestFuture, TestOutcome};

#[cfg(target_env = "ohos")]
use std::time::Duration;

#[cfg(target_env = "ohos")]
use crate::harness::timeout;

#[cfg(feature = "mobile")]
#[allow(unused_imports)]
use dioxus::mobile as platform;
#[cfg(all(not(feature = "mobile"), feature = "desktop"))]
#[allow(unused_imports)]
use dioxus::desktop as platform;

/// The EntryAbility template registers `NotificationPlugin({ scheme: "dioxus" })`;
/// a tap response URI using that scheme must resolve back to its tag/action,
/// and URIs from other schemes must not match.
pub fn parse_response() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            let parsed = timeout::with_timeout(Duration::from_secs(10), async {
                let matched = platform::notification::parse_response(
                    "dioxus://response?tag=demo-tag&action=open",
                )
                .await
                .map_err(|error| error.to_string())?;
                let other_scheme = platform::notification::parse_response(
                    "other://response?tag=demo-tag",
                )
                .await
                .map_err(|error| error.to_string())?;
                Ok::<_, String>((matched, other_scheme))
            })
            .await;

            match parsed {
                Some(Ok((matched, other_scheme))) => {
                    if !matched.matched || matched.tag != "demo-tag" || matched.action != "open" {
                        return TestOutcome::Fail(format!(
                            "response URI did not round trip: {matched:?}"
                        ));
                    }
                    if other_scheme.matched {
                        return TestOutcome::Fail(
                            "a foreign response scheme must not match".to_string(),
                        );
                    }
                    TestOutcome::Pass
                }
                Some(Err(error)) => TestOutcome::Fail(format!("parse-response error: {error}")),
                None => {
                    TestOutcome::Fail("parse-response did not return within 10s".to_string())
                }
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the notification bridge is OHOS-only".to_string())
        }
    })
}

/// Cancelling the deterministic tag (and every tag) must be acknowledged even
/// when nothing was posted.
pub fn dismiss() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            let result = timeout::with_timeout(Duration::from_secs(10), async {
                let dismissed = platform::notification::dismiss("example-ohos-runner")
                    .await
                    .map_err(|error| error.to_string())?;
                let all = platform::notification::dismiss_all()
                    .await
                    .map_err(|error| error.to_string())?;
                Ok::<_, String>((dismissed, all))
            })
            .await;

            match result {
                Some(Ok((true, true))) => TestOutcome::Pass,
                Some(Ok((dismissed, all))) => TestOutcome::Fail(format!(
                    "dismiss acknowledgements were false: tag={dismissed} all={all}"
                )),
                Some(Err(error)) => TestOutcome::Fail(format!("dismiss error: {error}")),
                None => TestOutcome::Fail("dismiss did not return within 10s".to_string()),
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the notification bridge is OHOS-only".to_string())
        }
    })
}
