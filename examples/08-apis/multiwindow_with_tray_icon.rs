//! Multiwindow with tray icon example
//!
//! This example shows how to implement a simple multiwindow application and tray icon using dioxus.
//! This works by spawning a new window when the user clicks a button. We have to build a new virtualdom which has its
//! own context, root elements, etc.
//!
//! This is useful for apps that incorporate settings panels or persistent windows like Raycast.

use dioxus::prelude::*;

#[cfg(target_env = "ohos")]
use dioxus::mobile as platform;
#[cfg(not(target_env = "ohos"))]
use dioxus::desktop as platform;

use platform::trayicon::{default_tray_icon, init_tray_icon};
use platform::use_tray_icon_event_handler;

fn main() {
    #[cfg(target_env = "ohos")]
    dioxus::LaunchBuilder::mobile().launch(app);
    #[cfg(not(target_env = "ohos"))]
    dioxus::launch(app);
}

pub fn app() -> Element {
    use_hook(|| {
        // Set the close behavior for the main window
        // This will hide the window instead of closing it when the user clicks the close button
        platform::window()
            .set_close_behavior(platform::WindowCloseBehaviour::WindowHides);

        // Initialize the tray icon with a default icon and no menu
        // This will provide the tray into context for the application
        let _ = init_tray_icon(default_tray_icon(), None);
    });

    use_tray_icon_event_handler(move |event| {
        if let platform::trayicon::TrayIconEvent::Click { button, .. } = event {
            println!("tray icon clicked: {button:?}");
        }
    });

    rsx! {
        button {
            onclick: move |_| {
                let window = platform::window();
                // OpenHarmony allows only one sub-window per OS-level window name; give
                // each window a distinct label so repeated clicks create new windows.
                #[cfg(target_env = "ohos")]
                let cfg = {
                    use std::sync::atomic::{AtomicUsize, Ordering};
                    static NEXT_WINDOW: AtomicUsize = AtomicUsize::new(1);
                    let label = format!(
                        "multiwindow-tray-{}",
                        NEXT_WINDOW.fetch_add(1, Ordering::Relaxed)
                    );
                    platform::Config::new().with_ohos_window_label(label)
                };
                #[cfg(not(target_env = "ohos"))]
                let cfg = Default::default();
                let pending = window.new_window(VirtualDom::new(popup), cfg);
                spawn(async move {
                    if let Err(err) = pending.resolve().await {
                        dioxus::logger::tracing::warn!("failed to create popup window: {err}");
                    }
                });
            },
            "New Window"
        }
    }
}

fn popup() -> Element {
    rsx! {
        div { "This is a popup window!" }
    }
}
