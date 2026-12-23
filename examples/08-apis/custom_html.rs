//! This example shows how to use a custom index.html and custom <HEAD> extensions
//! to add things like stylesheets, scripts, and third-party JS libraries.
//!
//! # Platform support
//!
//! This example is desktop-only: it requires the `desktop` feature and prints a fallback
//! hint when run without it. It is not mounted in `example-ohos-runner`, so OpenHarmony
//! builds only verify compilation with
//! `cargo check --no-default-features --features mobile --example custom_html --target aarch64-unknown-linux-ohos`.
//! See `examples/ohos/README.md` for the OpenHarmony example matrix.

#[cfg(feature = "desktop")]
mod desktop_app {
    use dioxus::prelude::*;

    pub(super) fn run() {
        dioxus::LaunchBuilder::new()
            .with_cfg(
                dioxus::desktop::Config::new().with_custom_index(
                    r#"
<!DOCTYPE html>
<html>
  <head>
    <title>Dioxus app</title>
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <style>body { background-color: olive; }</style>
  </head>
  <body>
    <h1>External HTML</h1>
    <div id="main"></div>
  </body>
</html>
        "#
                    .into(),
                ),
            )
            .launch(app);
    }

    fn app() -> Element {
        rsx! {
            h1 { "Custom HTML!" }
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
        "custom_html example requires the `desktop` feature (cargo run --example custom_html --features desktop)"
    );
}
