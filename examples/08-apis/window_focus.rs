//! Listen for window focus events using a wry event handler
//!
//! This example shows how to use the use_wry_event_handler hook to listen for window focus events.
//! We can intercept any Wry event, but in this case we're only interested in the WindowEvent::Focused event.
//!
//! This lets you do things like backgrounding tasks, pausing animations, or changing the UI when the window is focused or not.
//!
//! # Platform support
//!
//! This example is desktop-only: it requires the `desktop` feature and prints a fallback
//! hint when run without it. It is not mounted in `example-ohos-runner`, so OpenHarmony
//! builds only verify compilation with
//! `cargo check --no-default-features --features mobile --example window_focus --target aarch64-unknown-linux-ohos`.
//! See `examples/ohos/README.md` for the OpenHarmony example matrix.

#[cfg(feature = "desktop")]
mod desktop_app {
    use dioxus::desktop::tao::event::Event as WryEvent;
    use dioxus::desktop::tao::event::WindowEvent;
    use dioxus::desktop::use_wry_event_handler;
    use dioxus::prelude::*;

    pub(super) fn run() {
        dioxus::launch(app);
    }

    fn app() -> Element {
        let mut focused = use_signal(|| true);

        use_wry_event_handler(move |event, _| {
            if let WryEvent::WindowEvent {
                event: WindowEvent::Focused(new_focused),
                ..
            } = event
            {
                focused.set(*new_focused)
            }
        });

        rsx! {
            div { width: "100%", height: "100%", display: "flex", flex_direction: "column", align_items: "center",
                if focused() {
                    "This window is focused!"
                } else {
                    "This window is not focused!"
                }
            }
        }
    }
}

#[cfg(feature = "desktop")]
fn main() {
    desktop_app::run();
}

#[cfg(not(feature = "desktop"))]
fn main() {
    eprintln!(
        "window_focus example requires the `desktop` feature (cargo run --example window_focus --features desktop)"
    );
}
