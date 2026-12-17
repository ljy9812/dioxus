//! This example shows how to use a custom menu bar with Dioxus desktop.
//! This example is not supported on the mobile or web renderers.

use dioxus::prelude::*;

#[cfg(not(target_env = "ohos"))]
use dioxus::desktop::{muda::*, use_muda_event_handler};

#[cfg(not(target_env = "ohos"))]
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
    let config = dioxus::desktop::Config::new().with_menu(menu);

    // Launch the app with the custom menu
    dioxus::LaunchBuilder::new().with_cfg(config).launch(app)
}

#[cfg(target_env = "ohos")]
fn main() {
    dioxus::LaunchBuilder::mobile().launch(app);
}

pub fn app() -> Element {
    let mut text = use_signal(String::new);

    #[cfg(not(target_env = "ohos"))]
    {
        // You can use the `use_muda_event_handler` hook to run code when a menu event is triggered.
        use_muda_event_handler(move |muda_event| {
            if muda_event.id() == "switch-text" {
                text.set("Switched to text".to_string());
            }
        });
    }

    #[cfg(target_env = "ohos")]
    {
        use dioxus::mobile::menubar::{
            Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu, set_menubar,
        };
        use dioxus::mobile::{use_menu_event_handler, window};

        // OHOS uses the in-process menu model instead of muda's native menu bar.
        use_menu_event_handler(move |event| {
            if let MenuEvent::ItemClick { menu_id, .. } = event {
                if menu_id == "switch-text" {
                    text.set("Switched to text".to_string());
                }
            }
        });

        use_hook(|| {
            let mut menu = Menu::new();
            let mut edit_menu = Submenu::new("Edit", true);
            edit_menu
                .append(PredefinedMenuItem::undo())
                .append(PredefinedMenuItem::redo())
                .append(PredefinedMenuItem::separator())
                .append(PredefinedMenuItem::cut())
                .append(PredefinedMenuItem::copy())
                .append(PredefinedMenuItem::paste())
                .append(PredefinedMenuItem::select_all())
                .append(MenuItem::with_id("switch-text", "Switch text", true, None));
            menu.append(edit_menu);

            spawn(async move {
                if let Err(error) = set_menubar(&menu, &window()).await {
                    eprintln!("failed to install custom menu: {error}");
                }
            });
        });
    }

    rsx! {
        div {
            h1 { "Custom Menu" }
            p { "Text: {text}" }
        }
    }
}
