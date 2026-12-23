//! This example demonstrates how to create an overlay window with dioxus.
//!
//! Basically, we just create a new window with a transparent background and no decorations, size it to the screen, and
//! then we can draw whatever we want on it. In this case, we're drawing a simple overlay with a draggable header.
//!
//! We also add a global shortcut to toggle the overlay on and off, so you could build a raycast-type app with this.
//!
//! # Platform support
//!
//! This example is desktop-only: it requires the `desktop` feature and prints a fallback
//! hint when run without it. It is not mounted in `example-ohos-runner`, so OpenHarmony
//! builds only verify compilation with
//! `cargo check --no-default-features --features mobile --example overlay --target aarch64-unknown-linux-ohos`.
//! See `examples/ohos/README.md` for the OpenHarmony example matrix.

#[cfg(feature = "desktop")]
mod desktop_app {
    use dioxus::desktop::{
        HotKeyState, LogicalSize, WindowBuilder, tao::dpi::PhysicalPosition, use_global_shortcut,
    };
    use dioxus::prelude::*;

    pub(super) fn run() {
        dioxus::LaunchBuilder::desktop()
            .with_cfg(make_config())
            .launch(app);
    }

    fn app() -> Element {
        let mut show_overlay = use_signal(|| true);

        _ = use_global_shortcut("cmd+g", move |state| {
            if state == HotKeyState::Pressed {
                show_overlay.toggle();
            }
        });

        rsx! {
            Stylesheet { href: asset!("/examples/assets/overlay.css") }
            if show_overlay() {
                div {
                    width: "100%",
                    height: "100%",
                    background_color: "red",
                    border: "1px solid black",

                    div {
                        width: "100%",
                        height: "10px",
                        background_color: "black",
                        onmousedown: move |_| dioxus::desktop::window().drag(),
                    }

                    "This is an overlay!"
                }
            }
        }
    }

    fn make_config() -> dioxus::desktop::Config {
        dioxus::desktop::Config::default().with_window(make_window())
    }

    fn make_window() -> WindowBuilder {
        WindowBuilder::new()
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_position(PhysicalPosition::new(0, 0))
            .with_max_inner_size(LogicalSize::new(100000, 50))
    }
}

#[cfg(feature = "desktop")]
fn main() {
    desktop_app::run();
}

#[cfg(not(feature = "desktop"))]
fn main() {
    eprintln!(
        "overlay example requires the `desktop` feature (cargo run --example overlay --features desktop)"
    );
}
