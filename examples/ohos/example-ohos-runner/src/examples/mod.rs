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

// Multiwindow uses `dioxus::desktop::window()` on non-OHOS targets, and the
// desktop re-export is only available when the desktop feature is enabled.
// Host `mobile`/default checks therefore mount it only when the path resolves.
#[cfg(any(target_env = "ohos", feature = "desktop"))]
#[allow(dead_code)]
#[path = "../../../../08-apis/multiwindow.rs"]
pub mod multiwindow;

#[cfg(any(target_env = "ohos", feature = "desktop"))]
#[allow(dead_code)]
#[path = "../../../../08-apis/custom_menu.rs"]
pub mod custom_menu;

#[cfg(any(target_env = "ohos", feature = "desktop"))]
#[allow(dead_code)]
#[path = "../../../../08-apis/shortcut.rs"]
pub mod shortcut;

#[cfg(any(target_env = "ohos", feature = "desktop"))]
#[allow(dead_code)]
#[path = "../../../../08-apis/multiwindow_with_tray_icon.rs"]
pub mod multiwindow_with_tray_icon;

#[allow(dead_code)]
#[path = "../../../../08-apis/file_upload.rs"]
pub mod file_upload;

#[allow(dead_code)]
#[path = "../../../../08-apis/logging.rs"]
pub mod logging;

#[allow(dead_code)]
#[path = "../../../../08-apis/on_visible.rs"]
pub mod on_visible;

#[allow(dead_code)]
#[path = "../../../../08-apis/read_size.rs"]
pub mod read_size;

#[allow(dead_code)]
#[path = "../../../../08-apis/control_focus.rs"]
pub mod control_focus;

#[allow(dead_code)]
#[path = "../../../../08-apis/on_resize.rs"]
pub mod on_resize;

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
#[cfg(any(target_env = "ohos", feature = "desktop"))]
example_view!(MultiwindowExample, multiwindow);
#[cfg(any(target_env = "ohos", feature = "desktop"))]
example_view!(CustomMenuExample, custom_menu);
#[cfg(any(target_env = "ohos", feature = "desktop"))]
example_view!(ShortcutExample, shortcut);
#[cfg(any(target_env = "ohos", feature = "desktop"))]
example_view!(MultiwindowWithTrayIconExample, multiwindow_with_tray_icon);
example_view!(FileUploadExample, file_upload);
example_view!(LoggingExample, logging);
example_view!(OnVisibleExample, on_visible);
example_view!(ReadSizeExample, read_size);
example_view!(ControlFocusExample, control_focus);
example_view!(OnResizeExample, on_resize);
