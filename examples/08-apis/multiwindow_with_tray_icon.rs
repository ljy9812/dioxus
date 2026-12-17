//! Multiwindow with tray icon example
//!
//! This example shows how to implement a simple multiwindow application and tray icon using dioxus.
//! This works by spawning a new window when the user clicks a button. We have to build a new virtualdom which has its
//! own context, root elements, etc.
//!
//! This is useful for apps that incorporate settings panels or persistent windows like Raycast.

use dioxus::prelude::*;

#[cfg(not(target_env = "ohos"))]
use dioxus::desktop::{
    WindowCloseBehaviour,
    trayicon::{default_tray_icon, init_tray_icon},
    window,
};

#[cfg(not(target_env = "ohos"))]
fn main() {
    dioxus::launch(app);
}

#[cfg(target_env = "ohos")]
fn main() {
    dioxus::LaunchBuilder::mobile().launch(app);
}

pub fn app() -> Element {
    use_hook(|| {
        // Set the close behavior for the main window
        // This will hide the window instead of closing it when the user clicks the close button
        #[cfg(not(target_env = "ohos"))]
        {
            window().set_close_behavior(WindowCloseBehaviour::WindowHides);

            // Initialize the tray icon with a default icon and no menu
            // This will provide the tray into context for the application
            init_tray_icon(default_tray_icon(), None)
        }

        #[cfg(target_env = "ohos")]
        {
            use dioxus::mobile::trayicon::{TrayIconImage, TrayItem, TrayQuickOperation};
            use dioxus::mobile::{WindowCloseBehaviour, window};

            window().set_close_behavior(WindowCloseBehaviour::WindowHides);

            // The status bar tray is global, so the add future is not tied to a
            // component lifetime; failures are reported to the log.
            // Empty abilityName: no QuickOperation panel (legacy contract),
            // clicking fires statusBarIconClick instead of hitting the main
            // UIAbility singleton (platform rejects that with 401).
            let item = TrayItem::new(
                TrayIconImage::new(1)
                    .with_white(vec![255; 4])
                    .with_black(vec![0; 4]),
            )
            .with_quick_operation(TrayQuickOperation {
                ability_name: String::new(),
                ..TrayQuickOperation::default()
            })
            .with_hover_tips("Dioxus tray");
            spawn(async move {
                if let Err(error) = dioxus::mobile::trayicon::add(item).await {
                    eprintln!("failed to add tray icon: {error}");
                }
            });
        }
    });

    rsx! {
        button {
            onclick: move |_| {
                #[cfg(target_env = "ohos")]
                let window = dioxus::mobile::window();
                #[cfg(not(target_env = "ohos"))]
                let window = dioxus::desktop::window();
                window.new_window(VirtualDom::new(popup), Default::default());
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
