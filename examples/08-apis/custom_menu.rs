//! This example shows how to use a custom menu bar with Dioxus desktop.
//! This example is not supported on the mobile or web renderers.

use dioxus::prelude::*;

#[cfg(target_env = "ohos")]
use dioxus::mobile as platform;
#[cfg(not(target_env = "ohos"))]
use dioxus::desktop as platform;

use platform::muda::*;
use platform::use_muda_event_handler;

fn main() {
    // Create a menu bar that only contains the edit menu
    let menu = Menu::new();
    let edit_menu = Submenu::new("Edit", true);

    edit_menu
        .append_items(&[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
            &MenuItem::with_id("switch-text", "Switch text", true, None),
        ])
        .unwrap();

    menu.append(&edit_menu).unwrap();

    // Create a desktop config that overrides the default menu with the custom menu
    let config = platform::Config::new().with_menu(menu);

    // Launch the app with the custom menu
    #[cfg(target_env = "ohos")]
    dioxus::LaunchBuilder::mobile().with_cfg(config).launch(app);
    #[cfg(not(target_env = "ohos"))]
    dioxus::LaunchBuilder::new().with_cfg(config).launch(app);
}

pub fn app() -> Element {
    let mut text = use_signal(String::new);

    // You can use the `use_muda_event_handler` hook to run code when a menu event is triggered.
    use_muda_event_handler(move |muda_event| {
        if muda_event.id() == "switch-text" {
            text.set("Switched to text".to_string());
        }
    });

    rsx! {
        div {
            h1 { "Custom Menu" }
            p { "Text: {text}" }
        }
    }
}
