//! Adjust the zoom of a desktop app
//!
//! This example shows how to adjust the zoom of a desktop app using the webview.zoom method.
//!
//! # Platform support
//!
//! This example is desktop-only: it requires the `desktop` feature and prints a fallback
//! hint when run without it. It is not mounted in `example-ohos-runner`, so OpenHarmony
//! builds only verify compilation with
//! `cargo check --no-default-features --features mobile --example window_zoom --target aarch64-unknown-linux-ohos`.
//! See `examples/ohos/README.md` for the OpenHarmony example matrix.

#[cfg(feature = "desktop")]
mod desktop_app {
    use dioxus::prelude::*;

    pub(super) fn run() {
        dioxus::LaunchBuilder::desktop().launch(app);
    }

    fn app() -> Element {
        let mut level = use_signal(|| 1.0);

        rsx! {
            h1 { "Zoom level: {level}" }
            p { "Change the zoom level of the webview by typing a number in the input below." }
            input {
                r#type: "number",
                value: "{level}",
                oninput: move |e| {
                    if let Ok(new_zoom) = e.value().parse::<f64>() {
                        level.set(new_zoom);
                        _ = dioxus::desktop::window().webview.zoom(new_zoom);
                    }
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
        "window_zoom example requires the `desktop` feature (cargo run --example window_zoom --features desktop)"
    );
}
