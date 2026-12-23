use dioxus::prelude::*;

use crate::examples;
use crate::views::{Page, RunnerState};

#[component]
pub fn ExamplePage(id: &'static str) -> Element {
    let mut state = use_context::<RunnerState>();
    let entry = crate::catalog::find(id);
    let title = entry.map(|entry| entry.title).unwrap_or(id);

    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            button {
                onclick: move |_| state.page.set(Page::Home),
                "← 返回"
            }
            h2 { "{title}" }
            if let Some(entry) = entry {
                p { style: "color: #666;", "{entry.group} · {entry.note}" }
            }

            // Static match: each arm mounts a distinct component, so switching
            // examples swaps hook scopes instead of reusing one.
            {match id {
                "title" => rsx! { examples::TitleExample {} },
                "form" => rsx! { examples::FormExample {} },
                "scroll_to_top" => rsx! { examples::ScrollToTopExample {} },
                "scroll_to_offset" => rsx! { examples::ScrollToOffsetExample {} },
                "drag_and_drop" => rsx! { examples::DragAndDropExample {} },
                "eval" => rsx! { examples::EvalExample {} },
                "notification" => rsx! { examples::NotificationExample {} },
                "file_upload" => rsx! { examples::FileUploadExample {} },
                "logging" => rsx! { examples::LoggingExample {} },
                "on_visible" => rsx! { examples::OnVisibleExample {} },
                "read_size" => rsx! { examples::ReadSizeExample {} },
                "control_focus" => rsx! { examples::ControlFocusExample {} },
                "on_resize" => rsx! { examples::OnResizeExample {} },
                #[cfg(any(target_env = "ohos", feature = "desktop"))]
                "multiwindow" => rsx! { examples::MultiwindowExample {} },
                #[cfg(any(target_env = "ohos", feature = "desktop"))]
                "custom_menu" => rsx! { examples::CustomMenuExample {} },
                #[cfg(any(target_env = "ohos", feature = "desktop"))]
                "shortcut" => rsx! { examples::ShortcutExample {} },
                #[cfg(any(target_env = "ohos", feature = "desktop"))]
                "multiwindow_with_tray_icon" => rsx! { examples::MultiwindowWithTrayIconExample {} },
                _ => rsx! { p { "该 example 尚未挂载。" } },
            }}
        }
    }
}
