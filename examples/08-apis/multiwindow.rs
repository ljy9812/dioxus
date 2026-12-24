//! # Platform support
//!
//! Uses `dioxus::desktop::window()` on desktop (`desktop` feature) and `dioxus::mobile::window()`
//! on OpenHarmony. Build for OpenHarmony with `--no-default-features --features mobile`; verify with:
//!
//! ```sh
//! cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example multiwindow
//! ```
//!

//! Multiwindow example
//!
//! This example shows how to implement a simple multiwindow application using dioxus.
//! This works by spawning a new window when the user clicks a button. We have to build a new virtualdom which has its
//! own context, root elements, etc.

use dioxus::prelude::*;

fn main() {
    dioxus::launch(app);
}

pub fn app() -> Element {
    let onclick = move |_| {
        #[cfg(target_env = "ohos")]
        let window = dioxus::mobile::window();
        #[cfg(not(target_env = "ohos"))]
        let window = dioxus::desktop::window();
        // OpenHarmony allows only one sub-window per OS-level window name; give
        // each window a distinct label so repeated clicks create new windows.
        #[cfg(target_env = "ohos")]
        let cfg = {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT_WINDOW: AtomicUsize = AtomicUsize::new(1);
            let label = format!(
                "multiwindow-{}",
                NEXT_WINDOW.fetch_add(1, Ordering::Relaxed)
            );
            dioxus::mobile::Config::new().with_ohos_window_label(label)
        };
        #[cfg(not(target_env = "ohos"))]
        let cfg = Default::default();
        let pending = window.new_window(VirtualDom::new(popup), cfg);
        spawn(async move {
            if let Err(err) = pending.try_resolve().await {
                dioxus::logger::tracing::warn!("failed to create popup window: {err:?}");
            }
        });
    };

    rsx! {
        button { onclick, "New Window" }
    }
}

fn popup() -> Element {
    let mut count = use_signal(|| 0);
    rsx! {
        div {
            h1 { "Popup Window" }
            p { "Count: {count}" }
            button { onclick: move |_| count += 1, "Increment" }
        }
    }
}
