//! This example shows how to use a custom index.html and custom <HEAD> extensions
//! to add things like stylesheets, scripts, and third-party JS libraries.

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
