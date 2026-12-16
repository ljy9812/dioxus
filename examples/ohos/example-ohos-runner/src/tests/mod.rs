//! First batch of automated tests (P0). Content is intentionally small: the
//! point is to prove the harness loop (run -> assert -> report -> hilog) and
//! the `document::eval` IPC round trip on device.

pub mod clipboard;
pub mod core;
pub mod files;
pub mod harness;
pub mod input;
pub mod notification;
pub mod system;
pub mod webview;
pub mod window;

use std::time::Duration;

use crate::harness::{Category, TestCase};

pub fn all() -> Vec<TestCase> {
    vec![
        TestCase {
            id: "core.eval_roundtrip",
            name: "document::eval round trip",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: core::eval_roundtrip,
            manual_reason: None,
        },
        TestCase {
            id: "core.document_title",
            name: "document.title write/read",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: core::document_title,
            manual_reason: None,
        },
        TestCase {
            id: "eval.click_roundtrip",
            name: "DOM click round trip",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: core::click_roundtrip,
            manual_reason: None,
        },
        TestCase {
            id: "harness.manual_reason",
            name: "manual skip carries the case reason",
            category: Category::Auto,
            timeout: Duration::from_secs(5),
            run: harness::manual_reason,
            manual_reason: None,
        },
        TestCase {
            id: "window.title",
            name: "window title set/read",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: window::title,
            manual_reason: None,
        },
        TestCase {
            id: "window.inner_size",
            name: "window inner size vs CSS viewport",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: window::inner_size,
            manual_reason: None,
        },
        TestCase {
            id: "window.minimize_restore",
            name: "sub-window minimize/maximize/restore/toggle/close",
            category: Category::SideEffect,
            timeout: Duration::from_secs(15),
            run: window::minimize_restore,
            manual_reason: None,
        },
        TestCase {
            id: "window.visible",
            name: "main window constraints and sub-window visibility",
            category: Category::SideEffect,
            timeout: Duration::from_secs(15),
            run: window::visible,
            manual_reason: None,
        },
        TestCase {
            id: "notification.parse_response",
            name: "notification response URI round trip",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: notification::parse_response,
            manual_reason: None,
        },
        TestCase {
            id: "notification.dismiss",
            name: "notification dismiss / dismiss-all",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: notification::dismiss,
            manual_reason: None,
        },
        TestCase {
            id: "notification.show",
            name: "notification publish runs unobstructed",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: needs the user to grant notification permission and confirm \
                         the entry in the notification center"
                            .to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: open the Notification example, allow notifications, tap Show, then \
                 verify the entry in the notification center and that tapping it brings the \
                 app forward (response URI)",
            ),
        },
        TestCase {
            id: "files.options_validation",
            name: "file dialog rejects invalid options before the picker",
            category: Category::Auto,
            timeout: Duration::from_secs(15),
            run: files::options_validation,
            manual_reason: None,
        },
        TestCase {
            id: "clipboard.write_read_text",
            name: "clipboard text/HTML/image write-read and clear",
            category: Category::SideEffect,
            timeout: Duration::from_secs(25),
            run: clipboard::write_read_text,
            manual_reason: None,
        },
        TestCase {
            id: "url.open_url_validation",
            name: "external URL rejects invalid input",
            category: Category::Auto,
            timeout: Duration::from_secs(15),
            run: system::open_url_validation,
            manual_reason: None,
        },
        TestCase {
            id: "deep_link.initial_none",
            name: "normal launch has no initial deep-link URI",
            category: Category::Auto,
            timeout: Duration::from_secs(15),
            run: system::initial_none,
            manual_reason: None,
        },
        TestCase {
            id: "webview.cookie_roundtrip",
            name: "Domain cookie write and cookies_for_url read-back",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: webview::cookie_roundtrip,
            manual_reason: None,
        },
        TestCase {
            id: "webview.pdf_export",
            name: "PDF export to report directory",
            category: Category::SideEffect,
            timeout: Duration::from_secs(30),
            run: webview::pdf_export,
            manual_reason: None,
        },
        TestCase {
            id: "window.operations_manual",
            name: "window operations manual checks",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: window::operations_manual,
            manual_reason: Some(window::OPERATIONS_MANUAL_REASON),
        },
        TestCase {
            id: "window.multiwindow_manual",
            name: "multi-window example manual checks",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: window::multiwindow_manual,
            manual_reason: Some(window::MULTIWINDOW_MANUAL_REASON),
        },
        TestCase {
            id: "input.ime_manual",
            name: "keyboard / Chinese IME / soft keyboard manual checks",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: input::ime_manual,
            manual_reason: Some(input::IME_MANUAL_REASON),
        },
        TestCase {
            id: "input.file_drop_manual",
            name: "external file drop manual check",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: input::file_drop_manual,
            manual_reason: Some(input::FILE_DROP_MANUAL_REASON),
        },
        TestCase {
            id: "webview.devtools_manual",
            name: "devtools open/close manual check",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: webview::devtools_manual,
            manual_reason: Some(webview::DEVTOOLS_MANUAL_REASON),
        },
        TestCase {
            id: "webview.print_pdf_manual",
            name: "system print dialog and PDF output manual check",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: webview::print_pdf_manual,
            manual_reason: Some(webview::PRINT_PDF_MANUAL_REASON),
        },
        TestCase {
            id: "files.dialog_manual",
            name: "system file picker flows",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: open the picker from the Manual panel".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: from the Manual panel open a file, several files, a folder and a save \
                 dialog; verify the returned URIs/paths and that the app stays responsive while \
                 the picker is open",
            ),
        },
        TestCase {
            id: "clipboard.cross_app_paste",
            name: "clipboard round trip with another app",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: needs a second app and READ_PASTEBOARD".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: copy text in another app and read it here, then write here and paste in \
                 the other app; grant READ_PASTEBOARD first",
            ),
        },
        TestCase {
            id: "deep_link.launch_manual",
            name: "deep link initial/latest URI on external launch",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: launch through hdc aa start with a URI".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: `hdc shell aa start -a EntryAbility -b <bundle> -U \
                 \"dioxusrunner://demo\"`; initial_uri keeps the first URI while latest_uri \
                 follows later wants",
            ),
        },
        TestCase {
            id: "system.autostart_permission_manual",
            name: "reveal / autostart settings / permission dialog",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: needs the system settings and permission dialogs".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: from the Manual panel reveal the Documents directory, open the autostart \
                 settings page (enable/disable/is_enabled) and request READ_PASTEBOARD; verify \
                 the system dialog lists the requested permission",
            ),
        },
        TestCase {
            id: "menu.runtime",
            name: "menu runtime API (plugin-menu)",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: requires plugin-menu wiring (p5)".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: verify the menu bar renders and click events reach the app (p5)",
            ),
        },
        TestCase {
            id: "tray.statusbar",
            name: "status bar tray icon (plugin-statusbar)",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: || {
                Box::pin(async {
                    crate::harness::TestOutcome::Skip(
                        "manual: requires plugin-statusbar wiring (p5)".to_string(),
                    )
                })
            },
            manual_reason: Some(
                "manual: verify the status bar icon/menu shows and reacts to clicks (p5)",
            ),
        },
    ]
}
