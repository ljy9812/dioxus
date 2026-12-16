//! Mounts of `dioxus/examples/08-apis/*.rs` — no source is copied.
//!
//! Each example is wrapped in its own component (`*Example`) so switching
//! examples unmounts one hook scope and mounts another; calling `app()`
//! directly from the page component would merge hook lists and break the
//! hooks order when the selection changes.
//!
//! Upstream change required per example: `fn app` -> `pub fn app`.

use dioxus::prelude::*;

#[allow(dead_code)]
#[path = "../../../../08-apis/title.rs"]
pub mod title;

#[allow(dead_code)]
#[path = "../../../../08-apis/form.rs"]
pub mod form;

#[allow(dead_code)]
#[path = "../../../../08-apis/scroll_to_top.rs"]
pub mod scroll_to_top;

#[allow(dead_code)]
#[path = "../../../../08-apis/scroll_to_offset.rs"]
pub mod scroll_to_offset;

#[allow(dead_code)]
#[path = "../../../../08-apis/drag_and_drop.rs"]
pub mod drag_and_drop;

#[allow(dead_code)]
#[path = "../../../../08-apis/eval.rs"]
pub mod eval;

#[allow(dead_code)]
#[path = "../../../../08-apis/notification.rs"]
pub mod notification;

macro_rules! example_view {
    ($name:ident, $module:ident) => {
        #[component]
        pub fn $name() -> Element {
            $module::app()
        }
    };
}

example_view!(TitleExample, title);
example_view!(FormExample, form);
example_view!(ScrollToTopExample, scroll_to_top);
example_view!(ScrollToOffsetExample, scroll_to_offset);
example_view!(DragAndDropExample, drag_and_drop);
example_view!(EvalExample, eval);
example_view!(NotificationExample, notification);
