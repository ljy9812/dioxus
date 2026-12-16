//! First batch of automated tests (P0). Content is intentionally small: the
//! point is to prove the harness loop (run -> assert -> report -> hilog) and
//! the `document::eval` IPC round trip on device.

pub mod core;
pub mod harness;
pub mod notification;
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
            timeout: Duration::from_secs(5),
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
