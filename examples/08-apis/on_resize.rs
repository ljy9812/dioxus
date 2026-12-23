//! # Platform support
//!
//! Runs on desktop (`desktop` feature) and on OpenHarmony (`--no-default-features --features mobile`,
//! which exposes the desktop runtime as `dioxus::mobile`). Verify the OpenHarmony build with:
//!
//! ```sh
//! cargo check --no-default-features --features mobile --target aarch64-unknown-linux-ohos --example on_resize
//! ```
//!

//! Run a callback
//!
//! Whenever an Element is finally mounted to the Dom, its data is available to be read.
//! These fields can typically only be read asynchronously, since various renderers need to release the main thread to
//! perform layout and painting.

use dioxus::prelude::*;
use dioxus_elements::geometry::euclid::Size2D;

fn main() {
    dioxus::launch(app);
}

pub fn app() -> Element {
    let mut dimensions = use_signal(Size2D::zero);

    rsx!(
        Stylesheet { href: asset!("/examples/assets/read_size.css") }
        div {
            width: "50%",
            height: "50%",
            background_color: "red",
            onresize: move |evt| dimensions.set(evt.data().get_content_box_size().unwrap()),
            "This element is {dimensions():?}"
        }
    )
}
