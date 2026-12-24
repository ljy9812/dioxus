#![allow(unused_imports)]

use std::time::Duration;

use dioxus::prelude::*;

use crate::harness::{timeout, TestFuture, TestOutcome};

#[cfg(all(not(feature = "mobile"), feature = "desktop"))]
use dioxus::desktop as platform;
#[cfg(feature = "mobile")]
use dioxus::mobile as platform;

/// `tao` on OHOS has no synchronous title query: `title()` returns the last
/// `set_title` intent. This asserts the intent mirror, not the native bar text
/// (that remains a manual check).
pub fn title() -> TestFuture {
    Box::pin(async {
        #[cfg(any(feature = "mobile", feature = "desktop"))]
        {
            const MARKER: &str = "example-ohos-runner: title";
            let window = platform::window();
            let original = window.title();
            window.set_title(MARKER);
            let echoed = window.title();
            window.set_title(&original);

            if echoed != MARKER {
                return TestOutcome::Fail(format!("title read-back mismatch: {echoed:?}"));
            }

            #[cfg(target_env = "ohos")]
            {
                const P6_MARKER: &str = "runner-title-p6";
                let win: &dioxus::mobile::tao::window::Window = &window;
                match dioxus::mobile::window_ops::set_title(win, P6_MARKER) {
                    Ok(()) if window.title() == P6_MARKER => {}
                    Ok(()) => {
                        return TestOutcome::Fail(format!(
                            "window_ops set_title read-back mismatch: {:?}",
                            window.title()
                        ))
                    }
                    Err(error) => {
                        return TestOutcome::Fail(format!(
                            "window_ops set_title failed on a decorated main window: {error}"
                        ))
                    }
                }
                let _ = dioxus::mobile::window_ops::set_title(win, &original);
            }

            TestOutcome::Pass
        }
        #[cfg(not(any(feature = "mobile", feature = "desktop")))]
        {
            TestOutcome::Skip("built without mobile/desktop renderer feature".to_string())
        }
    })
}

/// The tao window's physical inner size and the webview's CSS viewport must
/// both be non-zero; a zero on either side means the window/geometry bridge is
/// broken even though the DOM rendered.
pub fn inner_size() -> TestFuture {
    Box::pin(async {
        #[cfg(any(feature = "mobile", feature = "desktop"))]
        {
            let physical = platform::window().inner_size();
            let script = r#"return {
                w: window.innerWidth,
                h: window.innerHeight,
                dpr: window.devicePixelRatio
            };"#;

            match timeout::with_timeout(
                Duration::from_secs(10),
                document::eval(script).join::<serde_json::Value>(),
            )
            .await
            {
                Some(Ok(value)) => {
                    let css_width = value["w"].as_f64().unwrap_or(0.0);
                    let css_height = value["h"].as_f64().unwrap_or(0.0);
                    if physical.width > 0
                        && physical.height > 0
                        && css_width > 0.0
                        && css_height > 0.0
                    {
                        TestOutcome::Pass
                    } else {
                        TestOutcome::Fail(format!("physical={physical:?} css={value}"))
                    }
                }
                Some(Err(error)) => TestOutcome::Fail(format!("eval error: {error}")),
                None => TestOutcome::Fail("eval did not return within 10s".to_string()),
            }
        }
        #[cfg(not(any(feature = "mobile", feature = "desktop")))]
        {
            TestOutcome::Skip("built without mobile/desktop renderer feature".to_string())
        }
    })
}

#[cfg(target_env = "ohos")]
fn popup() -> Element {
    rsx! {
        div { "runner popup" }
    }
}

pub const OPERATIONS_MANUAL_REASON: &str =
    "manual: from the Manual panel minimize/maximize/restore \
    the main window, try hiding it, close it to exit, and verify undecorated title rejection";

pub const MULTIWINDOW_MANUAL_REASON: &str = "manual: open the Multiwindow example, create two \
    sub-windows, verify independent counters and drag/resize/close";

/// Manual: window minimize/restore, maximize/restore, main window close/hide and
/// undecorated title behavior.
pub fn operations_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(OPERATIONS_MANUAL_REASON.to_string()) })
}

/// Manual: multi-window creation and per-window state.
pub fn multiwindow_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(MULTIWINDOW_MANUAL_REASON.to_string()) })
}

#[cfg(target_env = "ohos")]
async fn resolve_pending(
    pending: dioxus::mobile::PendingDesktopContext,
    wait: Duration,
) -> Result<dioxus::mobile::DesktopContext, String> {
    match timeout::with_timeout(wait, pending.try_resolve()).await {
        Some(Ok(context)) => Ok(context),
        Some(Err(_canceled)) => Err("new_window resolved with Err(Canceled)".to_string()),
        None => Err(format!(
            "new_window did not resolve within {}ms",
            wait.as_millis()
        )),
    }
}

/// Creates a SubWindow and drives Minimize/Restore, Maximize/Restore,
/// ToggleMaximized twice and Close through `window_ops::perform`.
#[cfg(target_env = "ohos")]
pub fn minimize_restore() -> TestFuture {
    Box::pin(async {
        use dioxus::mobile::tao::platform::ohos::WindowExtOpenHarmony as _;
        use dioxus::mobile::window_ops::{self, WindowKind, WindowOp, WindowState};
        use dioxus::mobile::Config;

        let cfg = Config::new()
            .with_ohos_window_label("runner-minimize")
            .with_ohos_window_kind(WindowKind::SubWindow);
        if cfg.ohos_window_label() != Some("runner-minimize") {
            return TestOutcome::Fail(format!(
                "ohos_window_label mismatch: {:?}",
                cfg.ohos_window_label()
            ));
        }
        if cfg.ohos_window_kind() != Some(WindowKind::SubWindow) {
            return TestOutcome::Fail(format!(
                "ohos_window_kind mismatch: {:?}",
                cfg.ohos_window_kind()
            ));
        }

        let pending = dioxus::mobile::window().new_window(VirtualDom::new(popup), cfg);
        let context = match resolve_pending(pending, Duration::from_secs(5)).await {
            Ok(context) => context,
            Err(error) => return TestOutcome::Fail(error),
        };
        let win: &dioxus::mobile::tao::window::Window = &context.window;

        let outcome: Result<(), String> = async {
            if window_ops::kind_of(win) != WindowKind::SubWindow {
                return Err(format!(
                    "expected SubWindow, got {:?}",
                    window_ops::kind_of(win)
                ));
            }
            match win.window_id() {
                Some(id) if id != 0 => {}
                other => return Err(format!("sub-window id must be non-zero, got {other:?}")),
            }

            window_ops::perform(win, WindowOp::Minimize)
                .map_err(|error| format!("Minimize failed: {error}"))?;
            if !win.is_minimized() {
                return Err("is_minimized() is false after Minimize".to_string());
            }
            if window_ops::state_of(win) != WindowState::Minimized {
                return Err(format!(
                    "state after Minimize is {:?}",
                    window_ops::state_of(win)
                ));
            }

            window_ops::perform(win, WindowOp::Restore)
                .map_err(|error| format!("Restore after Minimize failed: {error}"))?;
            if win.is_minimized() || window_ops::state_of(win) != WindowState::Normal {
                return Err(format!(
                    "after Restore: minimized={} state={:?}",
                    win.is_minimized(),
                    window_ops::state_of(win)
                ));
            }

            window_ops::perform(win, WindowOp::Maximize)
                .map_err(|error| format!("Maximize failed: {error}"))?;
            if !win.is_maximized() {
                return Err("is_maximized() is false after Maximize".to_string());
            }
            if window_ops::state_of(win) != WindowState::Maximized {
                return Err(format!(
                    "state after Maximize is {:?}",
                    window_ops::state_of(win)
                ));
            }

            window_ops::perform(win, WindowOp::Restore)
                .map_err(|error| format!("Restore after Maximize failed: {error}"))?;
            if win.is_maximized() || window_ops::state_of(win) != WindowState::Normal {
                return Err(format!(
                    "after Restore: maximized={} state={:?}",
                    win.is_maximized(),
                    window_ops::state_of(win)
                ));
            }

            window_ops::perform(win, WindowOp::ToggleMaximized)
                .map_err(|error| format!("ToggleMaximized(1) failed: {error}"))?;
            if !win.is_maximized() {
                return Err("is_maximized() is false after first ToggleMaximized".to_string());
            }
            window_ops::perform(win, WindowOp::ToggleMaximized)
                .map_err(|error| format!("ToggleMaximized(2) failed: {error}"))?;
            if win.is_maximized() {
                return Err("is_maximized() is true after second ToggleMaximized".to_string());
            }

            window_ops::perform(win, WindowOp::Close)
                .map_err(|error| format!("Close failed: {error}"))?;
            Ok(())
        }
        .await;

        if outcome.is_err() {
            let _ = window_ops::perform(win, WindowOp::Close);
        }

        match outcome {
            Ok(()) => TestOutcome::Pass,
            Err(error) => TestOutcome::Fail(error),
        }
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn minimize_restore() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}

/// Main-window constraints (kind/id, Hide unsupported, Close requires the app
/// event path), visible=false sub-window retention, blank label rejection and
/// undecorated title rejection.
#[cfg(target_env = "ohos")]
pub fn visible() -> TestFuture {
    Box::pin(async {
        use dioxus::mobile::tao::platform::ohos::WindowExtOpenHarmony as _;
        use dioxus::mobile::window_ops::{self, WindowKind, WindowOp, WindowOpError};
        use dioxus::mobile::{Config, WindowBuilder};

        let main_context = dioxus::mobile::window();
        let main: &dioxus::mobile::tao::window::Window = &main_context.window;

        if window_ops::kind_of(main) != WindowKind::UiAbility {
            return TestOutcome::Fail(format!(
                "main window kind mismatch: {:?}",
                window_ops::kind_of(main)
            ));
        }
        if main.window_id() != Some(0) {
            return TestOutcome::Fail(format!("main window id mismatch: {:?}", main.window_id()));
        }
        match window_ops::perform(main, WindowOp::Hide) {
            Err(WindowOpError::Unsupported {
                op: WindowOp::Hide,
                kind: WindowKind::UiAbility,
                reason,
            }) if reason == "the main UIAbility window has no window-level hide API" => {}
            other => {
                return TestOutcome::Fail(format!(
                    "perform(main, Hide) returned unexpected result: {other:?}"
                ))
            }
        }
        if !main.is_visible() {
            return TestOutcome::Fail(
                "main window became hidden after the unsupported Hide".to_string(),
            );
        }
        match window_ops::perform(main, WindowOp::Close) {
            Err(WindowOpError::Unsupported {
                op: WindowOp::Close,
                kind: WindowKind::UiAbility,
                reason,
            }) if reason
                == "closing the main UIAbility window must go through the app close event path" => {
            }
            other => {
                return TestOutcome::Fail(format!(
                    "perform(main, Close) returned unexpected result: {other:?}"
                ))
            }
        }
        if main.window_id() != Some(0) || !main.is_visible() {
            return TestOutcome::Fail(
                "main window was destroyed or hidden by the rejected Close".to_string(),
            );
        }

        // No explicit kind: later OHOS windows must default to a SubWindow.
        let default_cfg = Config::new().with_ohos_window_label("runner-default-kind");
        if default_cfg.ohos_window_kind().is_some() {
            return TestOutcome::Fail(format!(
                "default ohos_window_kind must be None, got {:?}",
                default_cfg.ohos_window_kind()
            ));
        }
        let pending = dioxus::mobile::window().new_window(VirtualDom::new(popup), default_cfg);
        let default_ctx = match resolve_pending(pending, Duration::from_secs(5)).await {
            Ok(context) => context,
            Err(error) => return TestOutcome::Fail(error),
        };
        let default_win: &dioxus::mobile::tao::window::Window = &default_ctx.window;
        let default_outcome: Result<(), String> = async {
            if window_ops::kind_of(default_win) != WindowKind::SubWindow {
                return Err(format!(
                    "default-kind window must be SubWindow, got {:?}",
                    window_ops::kind_of(default_win)
                ));
            }
            match default_win.window_id() {
                Some(id) if id != 0 => {}
                other => {
                    return Err(format!(
                        "default-kind sub-window id must be non-zero, got {other:?}"
                    ))
                }
            }
            window_ops::perform(default_win, WindowOp::Close)
                .map_err(|error| format!("Close default-kind window failed: {error}"))?;
            Ok(())
        }
        .await;
        if default_outcome.is_err() {
            let _ = window_ops::perform(default_win, WindowOp::Close);
        }
        if let Err(error) = default_outcome {
            return TestOutcome::Fail(error);
        }

        // visible=false SubWindow must stay hidden after WebView initialization.
        let hidden_cfg = Config::new()
            .with_ohos_window_label("runner-visible")
            .with_ohos_window_kind(WindowKind::SubWindow)
            .with_window(WindowBuilder::new().with_visible(false));
        if hidden_cfg.ohos_window_kind() != Some(WindowKind::SubWindow) {
            return TestOutcome::Fail(format!(
                "explicit ohos_window_kind mismatch: {:?}",
                hidden_cfg.ohos_window_kind()
            ));
        }
        let pending = dioxus::mobile::window().new_window(VirtualDom::new(popup), hidden_cfg);
        let hidden_ctx = match resolve_pending(pending, Duration::from_secs(5)).await {
            Ok(context) => context,
            Err(error) => return TestOutcome::Fail(error),
        };
        let hidden_win: &dioxus::mobile::tao::window::Window = &hidden_ctx.window;

        let hidden_outcome: Result<(), String> = async {
            if window_ops::kind_of(hidden_win) != WindowKind::SubWindow {
                return Err(format!(
                    "visible=false window kind mismatch: {:?}",
                    window_ops::kind_of(hidden_win)
                ));
            }
            futures_timer::Delay::new(Duration::from_millis(1000)).await;
            if hidden_win.is_visible() {
                return Err(
                    "visible=false SubWindow became visible after WebView initialization"
                        .to_string(),
                );
            }
            window_ops::perform(hidden_win, WindowOp::Show)
                .map_err(|error| format!("Show failed: {error}"))?;
            if !wait_visible(hidden_win, true, Duration::from_millis(200)).await {
                return Err("is_visible() did not become true after Show".to_string());
            }
            window_ops::perform(hidden_win, WindowOp::Hide)
                .map_err(|error| format!("Hide failed: {error}"))?;
            if !wait_visible(hidden_win, false, Duration::from_millis(200)).await {
                return Err("is_visible() did not become false after Hide".to_string());
            }
            window_ops::perform(hidden_win, WindowOp::Close)
                .map_err(|error| format!("Close failed: {error}"))?;
            Ok(())
        }
        .await;
        if hidden_outcome.is_err() {
            let _ = window_ops::perform(hidden_win, WindowOp::Close);
        }
        if let Err(error) = hidden_outcome {
            return TestOutcome::Fail(error);
        }

        // Blank label must fail with Err(Canceled) within 2s and leave the app alive.
        let blank_cfg = Config::new()
            .with_ohos_window_label("   ")
            .with_ohos_window_kind(WindowKind::SubWindow);
        let pending = dioxus::mobile::window().new_window(VirtualDom::new(popup), blank_cfg);
        match timeout::with_timeout(Duration::from_secs(2), pending.try_resolve()).await {
            Some(Err(_canceled)) => {}
            Some(Ok(_context)) => {
                return TestOutcome::Fail(
                    "blank label window unexpectedly resolved successfully".to_string(),
                )
            }
            None => {
                return TestOutcome::Fail(
                    "blank label window did not resolve to Err(Canceled) within 2s".to_string(),
                )
            }
        }
        if window_ops::kind_of(main) != WindowKind::UiAbility || !main.is_visible() {
            return TestOutcome::Fail(
                "main window changed state after a failed new_window".to_string(),
            );
        }

        // Undecorated SubWindow rejects title updates.
        let undecorated_cfg = Config::new()
            .with_ohos_window_label("runner-undecorated")
            .with_ohos_window_kind(WindowKind::SubWindow)
            .with_window(WindowBuilder::new().with_decorations(false));
        let pending = dioxus::mobile::window().new_window(VirtualDom::new(popup), undecorated_cfg);
        let undecorated_ctx = match resolve_pending(pending, Duration::from_secs(5)).await {
            Ok(context) => context,
            Err(error) => return TestOutcome::Fail(error),
        };
        let undecorated_win: &dioxus::mobile::tao::window::Window = &undecorated_ctx.window;
        let title_result = dioxus::mobile::window_ops::set_title(undecorated_win, "runner-title");
        let outcome = match title_result {
            Err(WindowOpError::UnsupportedTitle(
                "window title is not displayed when decorations are disabled",
            )) => Ok(()),
            other => Err(format!(
                "set_title on undecorated window returned {other:?}"
            )),
        };
        let _ = window_ops::perform(undecorated_win, WindowOp::Close);
        if let Err(error) = outcome {
            return TestOutcome::Fail(error);
        }

        TestOutcome::Pass
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn visible() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}

#[cfg(target_env = "ohos")]
async fn wait_visible(
    window: &dioxus::mobile::tao::window::Window,
    expected: bool,
    wait: Duration,
) -> bool {
    let mut waited = Duration::ZERO;
    loop {
        if window.is_visible() == expected {
            return true;
        }
        if waited >= wait {
            return false;
        }
        futures_timer::Delay::new(Duration::from_millis(20)).await;
        waited += Duration::from_millis(20);
    }
}

/// Host-only source/compile-check assertions that complement the device-side
/// window tests: persistence/always_on_top gating, fixed documentation
/// fragments and drag-drop overlay wiring.
#[cfg(test)]
mod source_checks {
    const APP: &str = include_str!("../../../../../packages/desktop/src/app.rs");
    const CONFIG: &str = include_str!("../../../../../packages/desktop/src/config.rs");
    const CONTEXT: &str = include_str!("../../../../../packages/desktop/src/desktop_context.rs");
    const WEBVIEW: &str = include_str!("../../../../../packages/desktop/src/webview.rs");

    fn compact(source: &str) -> String {
        source.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn persist_is_disabled_on_ohos() {
        let app = compact(APP);
        assert!(app.contains(
            "#[cfg(all(debug_assertions, not(target_env = \"ohos\")))] \
             pub(crate) fn handle_loop_destroyed"
        ));
        assert!(app.contains(
            "#[cfg(all(debug_assertions, not(target_env = \"ohos\")))] \
             fn persist_window_state"
        ));
        assert!(app.contains(
            "#[cfg(all(debug_assertions, not(target_env = \"ohos\")))] \
             self.persist_window_state();"
        ));
    }

    #[test]
    fn always_on_top_is_gated_off_ohos() {
        let config = compact(CONFIG);
        assert!(config.contains(
            "#[cfg(not(target_env = \"ohos\"))] { \
             if let Some(always_on_top) = debug_always_on_top( false, \
             dioxus_cli_config::always_on_top(), cfg!(debug_assertions), ) { \
             window = window.with_always_on_top(always_on_top); } }"
        ));
        assert!(config.contains(
            "fn debug_always_on_top(target_ohos: bool, env_value: Option<bool>, debug: bool) \
             -> Option<bool> { if target_ohos || !debug { None } else { \
             Some(env_value.unwrap_or(true)) } }"
        ));
    }

    #[test]
    fn docs_contain_fixed_fragments() {
        let config = compact(CONFIG);
        let context = compact(CONTEXT);
        for fragment in [
            "first window",
            "UIAbility",
            "SubWindow",
            "desktop form",
            "non-empty",
            "module_name",
        ] {
            assert!(
                config.contains(fragment) || context.contains(fragment),
                "missing doc fragment: {fragment}"
            );
        }
        for fragment in [
            "UIAbility",
            "SubWindow",
            "Canceled",
            "exit",
            "destroy",
            "persistence",
        ] {
            assert!(
                context.contains(fragment),
                "missing desktop_context doc fragment: {fragment}"
            );
        }
    }

    #[test]
    fn overlay_is_only_wired_in_enabled_branch() {
        let webview = compact(WEBVIEW);
        assert_eq!(webview.matches("with_drag_drop_overlay(true)").count(), 1);
        assert!(webview.contains(
            "if !cfg.disable_file_drop_handler { \
             #[cfg(target_env = \"ohos\")] { \
             use wry::WebViewBuilderExtOhos as _; \
             webview = webview.with_drag_drop_overlay(true); } \
             webview = webview.with_drag_drop_handler(file_drop_handler); }"
        ));
    }
}
