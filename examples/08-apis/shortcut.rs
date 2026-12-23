//! # Platform support
//!
//! Uses `dioxus::desktop` on desktop (`desktop` feature) and `dioxus::mobile` on OpenHarmony.
//! Build for OpenHarmony with `--no-default-features --features mobile`; verify with:
//!
//! ```sh
//! cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example shortcut
//! ```
//!

//! Add global shortcuts to your app while a component is active
//!
//! This demo shows how to add a global shortcut to your app that toggles a signal. You could use this to implement
//! a raycast-type app, or to add a global shortcut to your app that toggles a component on and off.
//!
//! These are *global* shortcuts, so they will work even if your app is not in focus.

use dioxus::prelude::*;

#[cfg(not(target_env = "ohos"))]
use dioxus::desktop as platform;

#[cfg(target_env = "ohos")]
use dioxus::mobile as platform;

#[cfg(not(target_env = "ohos"))]
fn main() {
    dioxus::LaunchBuilder::desktop().launch(app);
}

#[cfg(target_env = "ohos")]
fn main() {
    dioxus::LaunchBuilder::mobile().launch(app);
}

pub fn app() -> Element {
    let mut toggled = use_signal(|| false);

    _ = platform::use_global_shortcut("ctrl+s", move |state| {
        if state == platform::HotKeyState::Pressed {
            toggled.toggle();
        }
    });

    rsx!("toggle: {toggled}")
}
