//! Menu runtime tests (`plugin-menu`).
//!
//! `menu.simulate_click` injects a synthetic click through the test hook and
//! checks the event reaches the app handler; `menu.visible` drives the menu
//! bar visibility and popup position validation.

#[cfg(target_env = "ohos")]
use std::time::Duration;

#[cfg(target_env = "ohos")]
use crate::harness::timeout;
use crate::harness::{TestFuture, TestOutcome};

/// Reason `menu.simulate_click` is skipped, or an empty string when supported.
#[cfg_attr(all(target_env = "ohos", feature = "autotest"), allow(dead_code))]
pub(crate) fn menu_simulate_click_skip_reason(is_ohos: bool, autotest: bool) -> &'static str {
    if !is_ohos {
        "menu.simulate_click requires OHOS"
    } else if !autotest {
        "menu.simulate_click requires the autotest feature"
    } else {
        ""
    }
}

/// Reason `menu.visible` is skipped, or an empty string when supported.
#[cfg_attr(target_env = "ohos", allow(dead_code))]
pub(crate) fn menu_visible_skip_reason(is_ohos: bool) -> &'static str {
    if !is_ohos {
        "menu.visible requires OHOS"
    } else {
        ""
    }
}

#[cfg(all(target_env = "ohos", feature = "autotest"))]
pub fn simulate_click() -> TestFuture {
    Box::pin(async {
        use std::sync::{Arc, Mutex};

        use dioxus::mobile::menubar::{self, Menu, MenuEvent, MenuItem};
        use dioxus::mobile::tao::event::Event;
        use dioxus::mobile::{window, UserWindowEvent};

        let window_context = window();
        let mut menu = Menu::new();
        menu.append(MenuItem::with_id(
            "runner-menu-click",
            "Runner Menu",
            true,
            None,
        ));

        let outcome: Result<(), String> = async {
            match timeout::with_timeout(
                Duration::from_secs(5),
                menubar::set_menubar(&menu, &window_context),
            )
            .await
            {
                Some(Ok(())) => {}
                Some(Err(error)) => return Err(format!("set_menubar failed: {error}")),
                None => return Err("set_menubar did not finish within 5s".to_string()),
            }

            let items = menubar::query_menu_items()
                .map_err(|error| format!("query_menu_items failed: {error}"))?;
            if !items.iter().any(|item| item.id == "runner-menu-click") {
                return Err(format!(
                    "menu snapshot missing runner-menu-click: {:?}",
                    items.iter().map(|item| item.id.clone()).collect::<Vec<_>>()
                ));
            }

            let captured = Arc::new(Mutex::new(None::<(String, Option<String>)>));
            let captured_for_handler = Arc::clone(&captured);
            let handler = window_context.create_wry_event_handler(move |event, _| {
                if let Event::UserEvent(UserWindowEvent::OhosMenuEvent(MenuEvent::ItemClick {
                    menu_id,
                    window_id,
                })) = event
                {
                    if let Ok(mut slot) = captured_for_handler.lock() {
                        *slot = Some((menu_id.clone(), window_id.clone()));
                    }
                }
            });

            let poll_result: Result<(), String> = async {
                menubar::simulate_menu_click("runner-menu-click")
                    .map_err(|error| format!("simulate_menu_click failed: {error}"))?;

                for _ in 0..40 {
                    {
                        let guard = captured
                            .lock()
                            .map_err(|_| "captured menu click lock poisoned".to_string())?;
                        if let Some((menu_id, window_id)) = guard.as_ref() {
                            if menu_id != "runner-menu-click" {
                                return Err(format!("captured unexpected menu id: {menu_id}"));
                            }
                            if window_id.as_deref().map(str::is_empty).unwrap_or(true) {
                                return Err(format!(
                                    "captured menu click missing recorded window key: {window_id:?}"
                                ));
                            }
                            return Ok(());
                        }
                    }
                    futures_timer::Delay::new(Duration::from_millis(50)).await;
                }
                Err("menu click event was not captured within 2s".to_string())
            }
            .await;

            handler.remove();
            poll_result
        }
        .await;

        // Best-effort restore of the default menu; never masks the outcome.
        let _ = timeout::with_timeout(
            Duration::from_secs(5),
            menubar::set_menubar(&menubar::default_menu_bar(), &window_context),
        )
        .await;

        match outcome {
            Ok(()) => TestOutcome::Pass,
            Err(error) => TestOutcome::Fail(error),
        }
    })
}

#[cfg(not(all(target_env = "ohos", feature = "autotest")))]
pub fn simulate_click() -> TestFuture {
    Box::pin(async {
        TestOutcome::Skip(
            menu_simulate_click_skip_reason(cfg!(target_env = "ohos"), cfg!(feature = "autotest"))
                .to_string(),
        )
    })
}

#[cfg(target_env = "ohos")]
pub fn visible() -> TestFuture {
    Box::pin(async {
        use dioxus::mobile::menubar::{self, Menu, MenuError, MenuItem};
        use dioxus::mobile::window;

        let window_context = window();
        let mut menu = Menu::new();
        menu.append(MenuItem::with_id(
            "runner-menu-visible",
            "Runner Visible",
            true,
            None,
        ));

        let outcome: Result<(), String> = async {
            match timeout::with_timeout(
                Duration::from_secs(5),
                menubar::set_menubar(&menu, &window_context),
            )
            .await
            {
                Some(Ok(())) => {}
                Some(Err(error)) => return Err(format!("set_menubar failed: {error}")),
                None => return Err("set_menubar did not finish within 5s".to_string()),
            }

            wait_visible(&window_context, true).await?;

            match timeout::with_timeout(
                Duration::from_secs(5),
                menubar::set_menubar_visible(false, &window_context),
            )
            .await
            {
                Some(Ok(())) => {}
                Some(Err(error)) => {
                    return Err(format!("set_menubar_visible(false) failed: {error}"))
                }
                None => {
                    return Err("set_menubar_visible(false) did not finish within 5s".to_string())
                }
            }
            wait_visible(&window_context, false).await?;

            match timeout::with_timeout(
                Duration::from_secs(5),
                menubar::set_menubar_visible(true, &window_context),
            )
            .await
            {
                Some(Ok(())) => {}
                Some(Err(error)) => {
                    return Err(format!("set_menubar_visible(true) failed: {error}"))
                }
                None => {
                    return Err("set_menubar_visible(true) did not finish within 5s".to_string())
                }
            }
            wait_visible(&window_context, true).await?;

            match menubar::popup_menu(&menu, &window_context, f64::NAN, 0.0).await {
                Err(MenuError::InvalidPosition) => {}
                other => {
                    return Err(format!(
                        "popup_menu with NaN coordinates returned unexpected result: {other:?}"
                    ))
                }
            }

            Ok(())
        }
        .await;

        let _ = timeout::with_timeout(
            Duration::from_secs(5),
            menubar::set_menubar(&menubar::default_menu_bar(), &window_context),
        )
        .await;

        match outcome {
            Ok(()) => TestOutcome::Pass,
            Err(error) => TestOutcome::Fail(error),
        }
    })
}

#[cfg(target_env = "ohos")]
async fn wait_visible(
    window: &dioxus::mobile::DesktopContext,
    expected: bool,
) -> Result<(), String> {
    use dioxus::mobile::menubar::menubar_visible;

    let mut last = None;
    for _ in 0..20 {
        match menubar_visible(window) {
            Ok(visible) if visible == expected => return Ok(()),
            Ok(visible) => last = Some(format!("menubar_visible={visible}")),
            Err(error) => last = Some(format!("menubar_visible error: {error}")),
        }
        futures_timer::Delay::new(Duration::from_millis(50)).await;
    }
    Err(format!(
        "menubar_visible did not become {expected} within 1s ({})",
        last.unwrap_or_else(|| "no result".to_string())
    ))
}

#[cfg(not(target_env = "ohos"))]
pub fn visible() -> TestFuture {
    Box::pin(async {
        TestOutcome::Skip(menu_visible_skip_reason(cfg!(target_env = "ohos")).to_string())
    })
}
