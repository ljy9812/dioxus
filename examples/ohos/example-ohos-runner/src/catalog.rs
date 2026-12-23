//! Example registry shown on the home page.
//!
//! Only examples that are actually mounted in `examples/mod.rs` are listed;
//! the `views::example::ExamplePage` match is the source of truth for what can
//! be rendered. Keep both in sync when adding entries.
//!
//! # Unmounted 08-apis examples
//!
//! - `ssr`: non-UI example that renders HTML to stdout; it has no UI surface to mount.
//! - `custom_html`, `window_event`, `window_focus`, `window_popup`, `window_zoom`,
//!   `overlay`, `video_stream`, `wgpu_child_window`: desktop-only examples that rely on
//!   desktop window, popup, overlay, video or child-window APIs unavailable on OHOS.

pub struct ExampleEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub note: &'static str,
}

pub const EXAMPLES: &[ExampleEntry] = &[
    ExampleEntry {
        id: "title",
        title: "Title",
        group: "08-apis",
        note: "窗口 / 文档标题",
    },
    ExampleEntry {
        id: "form",
        title: "Form",
        group: "08-apis",
        note: "表单值与提交事件",
    },
    ExampleEntry {
        id: "scroll_to_top",
        title: "Scroll to top",
        group: "08-apis",
        note: "MountedData::scroll_to",
    },
    ExampleEntry {
        id: "scroll_to_offset",
        title: "Scroll to offset",
        group: "08-apis",
        note: "MountedData::scroll",
    },
    ExampleEntry {
        id: "drag_and_drop",
        title: "Drag and drop",
        group: "08-apis",
        note: "data_transfer API",
    },
    ExampleEntry {
        id: "eval",
        title: "Eval",
        group: "08-apis",
        note: "JS ↔ Rust 双向通道",
    },
    ExampleEntry {
        id: "notification",
        title: "Notification",
        group: "08-apis",
        note: "系统通知 / 角标（ohos.notification）",
    },
    ExampleEntry {
        id: "file_upload",
        title: "File upload",
        group: "08-apis",
        note: "文件上传 / 拖放（FormEvent/DragEvent file data）",
    },
    ExampleEntry {
        id: "logging",
        title: "Logging",
        group: "08-apis",
        note: "tracing 日志（logger）",
    },
    ExampleEntry {
        id: "on_visible",
        title: "On visible",
        group: "08-apis",
        note: "元素可见性事件（onvisible）",
    },
    ExampleEntry {
        id: "read_size",
        title: "Read size",
        group: "08-apis",
        note: "MountedData::get_client_rect",
    },
    ExampleEntry {
        id: "control_focus",
        title: "Control focus",
        group: "08-apis",
        note: "MountedData::set_focus",
    },
    ExampleEntry {
        id: "on_resize",
        title: "On resize",
        group: "08-apis",
        note: "onresize content box size",
    },
    #[cfg(any(target_env = "ohos", feature = "desktop"))]
    ExampleEntry {
        id: "multiwindow",
        title: "Multiwindow",
        group: "08-apis",
        note: "多窗口 / 子窗口（new_window）",
    },
    #[cfg(any(target_env = "ohos", feature = "desktop"))]
    ExampleEntry {
        id: "custom_menu",
        title: "Custom menu",
        group: "08-apis",
        note: "自定义菜单栏（menubar）",
    },
    #[cfg(any(target_env = "ohos", feature = "desktop"))]
    ExampleEntry {
        id: "shortcut",
        title: "Global shortcut",
        group: "08-apis",
        note: "全局快捷键（ctrl+s）",
    },
    #[cfg(any(target_env = "ohos", feature = "desktop"))]
    ExampleEntry {
        id: "multiwindow_with_tray_icon",
        title: "Multiwindow with tray icon",
        group: "08-apis",
        note: "多窗口 + 状态栏托盘",
    },
];

pub fn find(id: &str) -> Option<&'static ExampleEntry> {
    EXAMPLES.iter().find(|entry| entry.id == id)
}

#[cfg(test)]
mod tests {
    /// UT for unmounted example reasons.
    /// # Brief: catalog docs record why `ssr` and the eight desktop-only examples are not mounted.
    #[test]
    fn ut_unmounted_examples_have_reasons() {
        let source = include_str!("catalog.rs");
        for name in [
            "ssr",
            "custom_html",
            "window_event",
            "window_focus",
            "window_popup",
            "window_zoom",
            "overlay",
            "video_stream",
            "wgpu_child_window",
        ] {
            assert!(
                source.contains(name),
                "catalog docs must mention unmounted example {name}"
            );
        }
        assert!(
            source.contains("non-UI"),
            "catalog docs must explain the ssr non-UI reason"
        );
        assert!(
            source.contains("desktop-only"),
            "catalog docs must explain the desktop-only reason"
        );
    }
}
