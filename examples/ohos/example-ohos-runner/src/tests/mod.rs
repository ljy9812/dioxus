//! First batch of automated tests (P0). Content is intentionally small: the
//! point is to prove the harness loop (run -> assert -> report -> hilog) and
//! the `document::eval` IPC round trip on device.

pub mod clipboard;
pub mod core;
pub mod files;
pub mod harness;
pub mod input;
pub mod menu;
pub mod notification;
pub mod shortcut;
pub mod system;
pub mod tray;
pub mod webview;
pub mod window;

use std::time::Duration;

use crate::harness::{Category, TestCase};

pub fn all() -> Vec<TestCase> {
    let mut cases = basic_cases();
    cases.extend(extended_cases());
    cases
}

fn basic_cases() -> Vec<TestCase> {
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
    ]
}

fn extended_cases() -> Vec<TestCase> {
    vec![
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
                "manual: verify the menu bar renders and click events reach the app (p5 wired)",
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
                "manual: verify the status bar icon/menu shows and reacts to clicks (p5 wired)",
            ),
        },
        TestCase {
            id: "menu.simulate_click",
            name: "menu click event round trip through test hook",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: menu::simulate_click,
            manual_reason: None,
        },
        TestCase {
            id: "menu.visible",
            name: "menu bar visibility toggle and popup position validation",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: menu::visible,
            manual_reason: None,
        },
        TestCase {
            id: "shortcut.register",
            name: "global shortcut register and remove",
            category: Category::Auto,
            timeout: Duration::from_secs(10),
            run: shortcut::register,
            manual_reason: None,
        },
        TestCase {
            id: "tray.add",
            name: "status bar tray add/query/remove",
            category: Category::SideEffect,
            timeout: Duration::from_secs(10),
            run: tray::add,
            manual_reason: None,
        },
        TestCase {
            id: "shortcut.manual",
            name: "global shortcut manual key-press check",
            category: Category::Manual,
            timeout: Duration::from_secs(5),
            run: shortcut::manual,
            manual_reason: Some(shortcut::SHORTCUT_MANUAL_REASON),
        },
    ]
}

#[cfg(test)]
mod registration_checks {
    use super::all;
    use crate::harness::Category;

    /// UT for runner case registration.
    /// # Brief: the runner exposes exactly 34 unique case ids.
    #[test]
    fn ut_runner_has_34_unique_cases() {
        let cases = all();
        assert_eq!(cases.len(), 34);
        let mut ids: Vec<_> = cases.iter().map(|case| case.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 34, "runner case ids must be unique");
    }

    /// UT for manual runner cases.
    /// # Brief: all 14 manual cases carry a non-empty manual reason.
    #[test]
    fn ut_manual_cases_have_reasons() {
        let cases = all();
        let manual: Vec<_> = cases
            .iter()
            .filter(|case| case.category == Category::Manual)
            .collect();
        assert_eq!(manual.len(), 14);
        for case in manual {
            assert!(
                case.manual_reason.is_some(),
                "manual case {} must carry a reason",
                case.id
            );
        }
    }

    /// UT for p5 case registration.
    /// # Brief: the five new cases have the expected category, timeout and reason.
    #[test]
    fn ut_p5_cases_are_registered_with_expected_shape() {
        let cases = all();
        let find = |id: &str| {
            cases
                .iter()
                .find(|case| case.id == id)
                .unwrap_or_else(|| panic!("missing runner case {id}"))
        };

        let simulate = find("menu.simulate_click");
        assert_eq!(simulate.category, Category::Auto);
        assert_eq!(simulate.timeout, std::time::Duration::from_secs(10));

        let visible = find("menu.visible");
        assert_eq!(visible.category, Category::SideEffect);
        assert_eq!(visible.timeout, std::time::Duration::from_secs(10));

        let register = find("shortcut.register");
        assert_eq!(register.category, Category::Auto);
        assert_eq!(register.timeout, std::time::Duration::from_secs(10));

        let add = find("tray.add");
        assert_eq!(add.category, Category::SideEffect);
        assert_eq!(add.timeout, std::time::Duration::from_secs(10));

        let manual = find("shortcut.manual");
        assert_eq!(manual.category, Category::Manual);
        assert_eq!(manual.timeout, std::time::Duration::from_secs(5));
        assert_eq!(
            manual.manual_reason,
            Some(super::shortcut::SHORTCUT_MANUAL_REASON)
        );
    }

    /// UT for p5 example adaptation and mounting.
    /// # Brief: the three examples expose pub app with OHOS cfg and are mounted.
    #[test]
    fn ut_p5_examples_are_adapted_and_mounted() {
        for (source, name) in [
            (
                include_str!("../../../../../examples/08-apis/custom_menu.rs"),
                "custom_menu",
            ),
            (
                include_str!("../../../../../examples/08-apis/shortcut.rs"),
                "shortcut",
            ),
            (
                include_str!("../../../../../examples/08-apis/multiwindow_with_tray_icon.rs"),
                "multiwindow_with_tray_icon",
            ),
        ] {
            assert!(
                source.contains("pub fn app"),
                "{name} must expose pub fn app"
            );
            assert!(
                source.contains("#[cfg(target_env = \"ohos\")]"),
                "{name} must have an OHOS branch"
            );
        }

        let mounts = include_str!("../examples/mod.rs");
        let views = include_str!("../views/example.rs");
        let catalog = include_str!("../catalog.rs");
        for id in ["custom_menu", "shortcut", "multiwindow_with_tray_icon"] {
            assert!(mounts.contains(id), "examples/mod.rs must mount {id}");
            assert!(
                views.contains(&format!("\"{id}\"")),
                "views/example.rs must match {id}"
            );
            assert!(
                catalog.contains(&format!("id: \"{id}\"")),
                "catalog must list {id}"
            );
        }
    }

    /// UT for non-OHOS runner behaviour of p5 cases.
    /// # Brief: the four new auto/side-effect cases skip and manual case stays skip.
    #[test]
    fn ut_non_ohos_host_runs_skip_new_cases() {
        let cases = all();
        for id in [
            "menu.simulate_click",
            "menu.visible",
            "shortcut.register",
            "tray.add",
        ] {
            let case = cases
                .iter()
                .find(|case| case.id == id)
                .unwrap_or_else(|| panic!("missing runner case {id}"));
            let outcome = crate::harness::timeout::block_on((case.run)());
            match outcome {
                crate::harness::TestOutcome::Skip(reason) => {
                    assert!(!reason.is_empty(), "{id} skip reason must be non-empty");
                }
                other => panic!("{id} should skip on host, got {other:?}"),
            }
        }
        let manual = cases
            .iter()
            .find(|case| case.id == "shortcut.manual")
            .expect("shortcut.manual case");
        let outcome = crate::harness::timeout::block_on((manual.run)());
        assert!(matches!(
            outcome,
            crate::harness::TestOutcome::Skip(reason) if reason == super::shortcut::SHORTCUT_MANUAL_REASON
        ));
    }
}

#[cfg(test)]
mod skip_reason_checks {
    use super::menu::{menu_simulate_click_skip_reason, menu_visible_skip_reason};
    use super::tray::tray_add_skip_reason;
    use crate::views::manual::manual_panel_unavailable_message;

    /// UT for menu and tray skip reasons.
    /// # Brief: skip helpers report the OHOS and autotest requirements in a fixed order.
    #[test]
    fn ut_menu_tray_skip_reasons() {
        assert_eq!(
            menu_simulate_click_skip_reason(false, false),
            "menu.simulate_click requires OHOS"
        );
        assert_eq!(
            menu_simulate_click_skip_reason(true, false),
            "menu.simulate_click requires the autotest feature"
        );
        assert_eq!(menu_simulate_click_skip_reason(true, true), "");
        assert_eq!(
            menu_visible_skip_reason(false),
            "menu.visible requires OHOS"
        );
        assert_eq!(menu_visible_skip_reason(true), "");
        assert_eq!(tray_add_skip_reason(false, false), "tray.add requires OHOS");
        assert_eq!(
            tray_add_skip_reason(true, false),
            "tray.add requires the autotest feature"
        );
        assert_eq!(tray_add_skip_reason(true, true), "");
    }

    /// UT for the manual panel unavailable message.
    /// # Brief: non-OHOS and OHOS without a platform feature get distinct guidance.
    #[test]
    fn ut_manual_panel_unavailable_message() {
        assert_eq!(
            manual_panel_unavailable_message(false, false),
            "Manual panel is only available on OHOS device builds."
        );
        assert_eq!(
            manual_panel_unavailable_message(false, true),
            "Manual panel is only available on OHOS device builds."
        );
        let ohos = manual_panel_unavailable_message(true, false);
        assert!(ohos.contains("mobile"), "unexpected message: {ohos}");
        assert!(ohos.contains("desktop"), "unexpected message: {ohos}");
        assert!(!ohos.contains("非 OHOS"), "unexpected message: {ohos}");
        assert_eq!(manual_panel_unavailable_message(true, true), "");
    }
}

#[cfg(test)]
mod p4_checks {
    const P4_EXAMPLES: &[(&str, &str, &str)] = &[
        (
            include_str!("../../../../../examples/08-apis/file_upload.rs"),
            "file_upload",
            "FileUploadExample",
        ),
        (
            include_str!("../../../../../examples/08-apis/logging.rs"),
            "logging",
            "LoggingExample",
        ),
        (
            include_str!("../../../../../examples/08-apis/on_visible.rs"),
            "on_visible",
            "OnVisibleExample",
        ),
        (
            include_str!("../../../../../examples/08-apis/read_size.rs"),
            "read_size",
            "ReadSizeExample",
        ),
        (
            include_str!("../../../../../examples/08-apis/control_focus.rs"),
            "control_focus",
            "ControlFocusExample",
        ),
        (
            include_str!("../../../../../examples/08-apis/on_resize.rs"),
            "on_resize",
            "OnResizeExample",
        ),
    ];

    const P4_DOC_FILES: &[(&str, &str)] = &[
        (
            "shortcut",
            include_str!("../../../../../examples/08-apis/shortcut.rs"),
        ),
        (
            "multiwindow",
            include_str!("../../../../../examples/08-apis/multiwindow.rs"),
        ),
        (
            "notification",
            include_str!("../../../../../examples/08-apis/notification.rs"),
        ),
        (
            "ssr",
            include_str!("../../../../../examples/08-apis/ssr.rs"),
        ),
        (
            "file_upload",
            include_str!("../../../../../examples/08-apis/file_upload.rs"),
        ),
        (
            "logging",
            include_str!("../../../../../examples/08-apis/logging.rs"),
        ),
        (
            "on_visible",
            include_str!("../../../../../examples/08-apis/on_visible.rs"),
        ),
        (
            "read_size",
            include_str!("../../../../../examples/08-apis/read_size.rs"),
        ),
        (
            "control_focus",
            include_str!("../../../../../examples/08-apis/control_focus.rs"),
        ),
        (
            "on_resize",
            include_str!("../../../../../examples/08-apis/on_resize.rs"),
        ),
    ];

    /// UT for p4 example adaptation and runner mounting.
    /// # Brief: the six 08-apis examples expose `pub fn app` and are mounted in
    /// `examples/mod.rs`, `views/example.rs` and `catalog.rs` without adding runner cases.
    #[test]
    fn ut_p4_examples_are_adapted_and_mounted() {
        let mounts = include_str!("../examples/mod.rs");
        let views = include_str!("../views/example.rs");
        let catalog = include_str!("../catalog.rs");
        let cargo = include_str!("../../Cargo.toml");
        assert!(
            cargo.contains("dioxus-html = { workspace = true }"),
            "runner Cargo.toml must depend on dioxus-html for file_upload.rs"
        );
        for (source, name, view) in P4_EXAMPLES {
            assert!(
                source.contains("pub fn app"),
                "{name} must expose pub fn app"
            );
            assert!(
                mounts.contains(&format!("08-apis/{name}.rs")),
                "examples/mod.rs must mount {name}"
            );
            assert!(
                mounts.contains(&format!("pub mod {name};")),
                "examples/mod.rs must declare pub mod {name}"
            );
            assert!(
                views.contains(&format!("\"{name}\" => rsx! {{ examples::{view} {{}} }}")),
                "views/example.rs must render {name} via {view}"
            );
            assert!(
                catalog.contains(&format!("id: \"{name}\"")),
                "catalog must list {name}"
            );
        }
        assert_eq!(
            super::all().len(),
            34,
            "p4 example mounting must not add runner cases"
        );
    }

    /// UT for p4 example platform documentation.
    /// # Brief: the ten documented examples carry `//!` docs naming OpenHarmony and the
    /// canonical OHOS compile command.
    #[test]
    fn ut_p4_examples_have_platform_docs() {
        for (name, source) in P4_DOC_FILES {
            let docs: String = source
                .lines()
                .filter(|line| line.trim_start().starts_with("//!"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                docs.contains("OpenHarmony") || docs.contains("OHOS"),
                "{name} docs must name OpenHarmony/OHOS: {docs}"
            );
            assert!(
                docs.contains("--no-default-features --features mobile"),
                "{name} docs must include the OHOS feature command: {docs}"
            );
            assert!(
                docs.contains("aarch64-unknown-linux-ohos"),
                "{name} docs must include the OHOS target triple: {docs}"
            );
        }
    }
}
