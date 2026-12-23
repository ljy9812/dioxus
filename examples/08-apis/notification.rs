//! # Platform support
//!
//! The notification UI is functional only on OpenHarmony, where `dioxus::mobile` (the OHOS alias
//! of `dioxus-desktop` under `--no-default-features --features mobile`) provides the `notification`
//! module. Desktop builds without the `desktop`/`mobile` feature render the unavailable message.
//! Verify the OpenHarmony build with:
//!
//! ```sh
//! cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example notification
//! ```
//!

//! This example posts system notifications on OpenHarmony.
//!
//! The bridge is set up by `dioxus::launch` (the `ohos.notification` plugin is
//! registered on both sides automatically). The first `show` may raise the
//! system permission dialog; afterwards notifications appear in the notification
//! center and tapping one brings the app forward.

use dioxus::prelude::*;

fn main() {
    dioxus::launch(app);
}

pub fn app() -> Element {
    let status = use_signal(|| "idle".to_string());

    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            h3 { "Notification" }
            p { "status: {status}" }
            {controls(status)}
        }
    }
}

/// Returns the message shown when system notifications are unavailable.
#[cfg_attr(
    all(target_env = "ohos", any(feature = "mobile", feature = "desktop")),
    allow(dead_code)
)]
pub(crate) fn notification_unavailable_message(is_ohos: bool) -> &'static str {
    if is_ohos {
        "System notifications are unavailable in this OHOS build; enable the `mobile` or `desktop` platform feature."
    } else {
        "System notifications are only available on OpenHarmony."
    }
}

#[cfg(all(target_env = "ohos", any(feature = "mobile", feature = "desktop")))]
use ohos::controls;

#[cfg(not(all(target_env = "ohos", any(feature = "mobile", feature = "desktop"))))]
fn controls(_status: Signal<String>) -> Element {
    let message = notification_unavailable_message(cfg!(target_env = "ohos"));
    rsx! {
        p { style: "color: #666;", "{message}" }
    }
}

#[cfg(all(target_env = "ohos", any(feature = "mobile", feature = "desktop")))]
mod ohos {
    use super::*;

    // `dioxus::mobile` is the OHOS alias for `dioxus-desktop`; the runner
    // enables it, the desktop example target uses `dioxus::desktop`.
    #[cfg(not(feature = "mobile"))]
    use dioxus::desktop::notification::{self, Notification};
    #[cfg(feature = "mobile")]
    use dioxus::mobile::notification::{self, Notification};

    const TAG: &str = "example-notification";

    pub(super) fn controls(mut status: Signal<String>) -> Element {
        rsx! {
            div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                button {
                    onclick: move |_| {
                        let notification =
                            Notification::new(TAG, "Dioxus", "Posted from a Dioxus OpenHarmony app");
                        spawn(async move {
                            status.set(match notification.show().await {
                                Ok(true) => "shown".to_string(),
                                Ok(false) => "not accepted".to_string(),
                                Err(err) => format!("show failed: {err}"),
                            });
                        });
                    },
                    "Show notification"
                }
                button {
                    onclick: move |_| {
                        spawn(async move {
                            status.set(match notification::dismiss(TAG).await {
                                Ok(_) => "dismissed".to_string(),
                                Err(err) => format!("dismiss failed: {err}"),
                            });
                        });
                    },
                    "Dismiss"
                }
                button {
                    onclick: move |_| {
                        spawn(async move {
                            status.set(match notification::dismiss_all().await {
                                Ok(_) => "all dismissed".to_string(),
                                Err(err) => format!("dismiss-all failed: {err}"),
                            });
                        });
                    },
                    "Dismiss all"
                }
                button {
                    onclick: move |_| {
                        spawn(async move {
                            status.set(match notification::set_badge(1).await {
                                Ok(_) => "badge set".to_string(),
                                Err(err) => format!("badge failed: {err}"),
                            });
                        });
                    },
                    "Set badge"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::notification_unavailable_message;

    /// UT for `notification_unavailable_message`.
    /// # Brief: non-OHOS builds get the original message while OHOS builds without a platform feature mention mobile and desktop.
    #[test]
    fn ut_notification_unavailable_message() {
        assert_eq!(
            notification_unavailable_message(false),
            "System notifications are only available on OpenHarmony."
        );
        let ohos = notification_unavailable_message(true);
        assert!(ohos.contains("unavailable"), "unexpected message: {ohos}");
        assert!(ohos.contains("mobile"), "unexpected message: {ohos}");
        assert!(ohos.contains("desktop"), "unexpected message: {ohos}");
    }
}
