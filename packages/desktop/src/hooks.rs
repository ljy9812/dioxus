use std::rc::Rc;

use crate::{
    assets::*, ipc::UserWindowEvent, shortcut::IntoAccelerator, window, DesktopContext,
    HotKeyState, ShortcutHandle, ShortcutRegistryError, WryEventHandler,
};
use dioxus_core::{consume_context, use_hook, use_hook_with_cleanup, Runtime};

use dioxus_hooks::use_callback;
use tao::{event::Event, event_loop::EventLoopWindowTarget};
use wry::RequestAsyncResponder;

#[cfg(target_env = "ohos")]
use crate::muda;
#[cfg(target_env = "ohos")]
use crate::trayicon::tray_icon;

/// Get an imperative handle to the current window
pub fn use_window() -> DesktopContext {
    use_hook(consume_context::<DesktopContext>)
}

/// Register an event handler that runs when a wry event is processed.
pub fn use_wry_event_handler(
    mut handler: impl FnMut(&Event<UserWindowEvent>, &EventLoopWindowTarget<UserWindowEvent>) + 'static,
) -> WryEventHandler {
    use dioxus_core::current_scope_id;

    // Capture the current runtime and scope ID.
    let runtime = Runtime::current();
    let scope_id = current_scope_id();

    use_hook_with_cleanup(
        move || {
            window().create_wry_event_handler(move |event, target| {
                runtime.in_scope(scope_id, || handler(event, target))
            })
        },
        move |handler| handler.remove(),
    )
}

/// Register an event handler that runs when a muda event is processed.
///
/// On OHOS menu item clicks arrive as
/// `UserWindowEvent::OhosMenuEvent(crate::menubar::MenuEvent::ItemClick { .. })`
/// and are converted into `muda::MenuEvent` values; `WillOpen` events are not
/// delivered. On desktop platforms the handler receives `MudaMenuEvent`.
#[cfg_attr(
    docsrs,
    doc(cfg(any(
        target_env = "ohos",
        all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        )
    )))
)]
#[cfg(any(
    target_env = "ohos",
    all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    )
))]
pub fn use_muda_event_handler(
    mut handler: impl FnMut(&muda::MenuEvent) + 'static,
) -> WryEventHandler {
    use_wry_event_handler(move |event, _| {
        #[cfg(target_env = "ohos")]
        if let Event::UserEvent(UserWindowEvent::OhosMenuEvent(
            crate::menubar::MenuEvent::ItemClick { menu_id, .. },
        )) = event
        {
            handler(&crate::menu_model::muda_menu_event_from_id(menu_id.clone()));
        }
        #[cfg(not(target_env = "ohos"))]
        if let Event::UserEvent(UserWindowEvent::MudaMenuEvent(event)) = event {
            handler(event);
        }
    })
}

/// Register an event handler that runs when a tray icon menu event is processed.
///
/// On OHOS tray menu clicks are delivered through `use_muda_event_handler`; this
/// hook keeps the desktop signature and maps legacy `OhosTrayMenuEvent` values
/// into `tray_icon::menu::MenuEvent`. On desktop platforms the handler receives
/// `TrayMenuEvent`.
#[cfg_attr(
    docsrs,
    doc(cfg(any(
        target_env = "ohos",
        all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        )
    )))
)]
#[cfg(any(
    target_env = "ohos",
    all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    )
))]
pub fn use_tray_menu_event_handler(
    mut handler: impl FnMut(&tray_icon::menu::MenuEvent) + 'static,
) -> WryEventHandler {
    use_wry_event_handler(move |event, _| {
        #[cfg(target_env = "ohos")]
        if let Event::UserEvent(UserWindowEvent::OhosTrayMenuEvent(
            crate::trayicon::legacy::TrayMenuEvent { menu_code },
        )) = event
        {
            handler(&crate::menu_model::muda_menu_event_from_id(
                menu_code.clone(),
            ));
        }
        #[cfg(not(target_env = "ohos"))]
        if let Event::UserEvent(UserWindowEvent::TrayMenuEvent(event)) = event {
            handler(event);
        }
    })
}

/// Register an event handler that runs when a tray icon event is processed.
/// This is only for tray icon and not it's menus.
/// If you want to register tray icon menus handler use `use_tray_menu_event_handler` instead.
///
/// On OHOS legacy status bar clicks arrive as `OhosTrayIconEvent` and are
/// normalized into `tray_icon::TrayIconEvent::Click` events with id `"main"`,
/// position `(0.0, 0.0)`, a default rect and button state `Up`. On desktop
/// platforms the handler receives `TrayIconEvent`.
#[cfg_attr(
    docsrs,
    doc(cfg(any(
        target_env = "ohos",
        all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        )
    )))
)]
#[cfg(any(
    target_env = "ohos",
    all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    )
))]
pub fn use_tray_icon_event_handler(
    mut handler: impl FnMut(&tray_icon::TrayIconEvent) + 'static,
) -> WryEventHandler {
    use_wry_event_handler(move |event, _| {
        #[cfg(target_env = "ohos")]
        if let Event::UserEvent(UserWindowEvent::OhosTrayIconEvent(legacy)) = event {
            handler(&crate::trayicon::ohos_tray_icon_event_from_legacy(legacy));
        }
        #[cfg(not(target_env = "ohos"))]
        if let Event::UserEvent(UserWindowEvent::TrayIconEvent(event)) = event {
            handler(event);
        }
    })
}

/// Register an event handler that runs when an OHOS menu click or open event is processed.
#[cfg(target_env = "ohos")]
pub fn use_menu_event_handler(
    mut handler: impl FnMut(&crate::menubar::MenuEvent) + 'static,
) -> WryEventHandler {
    use_wry_event_handler(move |event, _| {
        if let Event::UserEvent(UserWindowEvent::OhosMenuEvent(event)) = event {
            handler(event);
        }
    })
}

/// Register an event handler that runs when an OHOS deep-link event is processed.
#[cfg(target_env = "ohos")]
pub fn use_deep_link_event_handler(
    mut handler: impl FnMut(&crate::deep_link::DeepLinkEvent) + 'static,
) -> WryEventHandler {
    use_wry_event_handler(move |event, _| {
        if let Event::UserEvent(UserWindowEvent::OhosDeepLink(event)) = event {
            handler(event);
        }
    })
}

/// Provide a callback to handle asset loading yourself.
///
/// The callback takes a path as requested by the web view, and it should return `Some(response)`
/// if you want to load the asset, and `None` if you want to fallback on the default behavior.
pub fn use_asset_handler(
    name: &str,
    mut handler: impl FnMut(AssetRequest, RequestAsyncResponder) + 'static,
) {
    // wrap the user's handler in something that keeps it up to date
    let cb = use_callback(move |(asset, responder)| handler(asset, responder));

    use_hook_with_cleanup(
        || {
            crate::window()
                .asset_handlers
                .register_handler(name.to_string(), cb);

            Rc::new(name.to_string())
        },
        move |name| {
            _ = crate::window().asset_handlers.remove_handler(name.as_ref());
        },
    );
}

/// Get a closure that executes any JavaScript in the WebView context.
pub fn use_global_shortcut(
    accelerator: impl IntoAccelerator,
    handler: impl FnMut(HotKeyState) + 'static,
) -> Result<ShortcutHandle, ShortcutRegistryError> {
    // wrap the user's handler in something that keeps it up to date
    let cb = use_callback(handler);

    use_hook_with_cleanup(
        #[allow(clippy::redundant_closure)]
        move || window().create_shortcut(accelerator.accelerator(), move |state| cb(state)),
        |handle| {
            if let Ok(handle) = handle {
                handle.remove();
            }
        },
    )
}

#[cfg(test)]
mod tests {
    fn production() -> &'static str {
        include_str!("hooks.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("hooks source has production code")
    }

    fn compact(source: &str) -> String {
        source
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( ", "(")
            .replace(" )", ")")
            .replace(",)", ")")
    }

    fn function_block<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("missing function: {signature}"));
        let rest = &source[start..];
        let end = rest[1..]
            .find("pub fn ")
            .map(|position| position + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// Source assertion for unified OHOS/desktop menu and tray hooks.
    /// # Brief: D11 exposes one desktop-named hook per event; OHOS branches route OhosMenuEvent/OhosTrayMenuEvent/OhosTrayIconEvent through the shared adapters, while desktop branches keep MudaMenuEvent/TrayMenuEvent/TrayIconEvent.
    #[test]
    fn ut_ohos_hooks_signatures_source() {
        let source = compact(production());

        let muda_sig = "pub fn use_muda_event_handler(mut handler: impl FnMut(&muda::MenuEvent) + 'static) -> WryEventHandler";
        let muda_start = source
            .find(muda_sig)
            .expect("missing use_muda_event_handler signature");
        let header = &source[muda_start.saturating_sub(400)..muda_start];
        assert!(
            header.contains("#[cfg(any(target_env = \"ohos\""),
            "use_muda_event_handler cfg: {header}"
        );
        let muda_block = function_block(&source, muda_sig);
        assert!(
            muda_block.contains("OhosMenuEvent(crate::menubar::MenuEvent::ItemClick"),
            "OHOS muda branch: {muda_block}"
        );
        assert!(
            muda_block.contains("crate::menu_model::muda_menu_event_from_id(menu_id.clone())"),
            "OHOS muda event conversion: {muda_block}"
        );
        assert!(
            muda_block.contains("MudaMenuEvent"),
            "desktop muda branch: {muda_block}"
        );

        let tray_menu_sig = "pub fn use_tray_menu_event_handler(mut handler: impl FnMut(&tray_icon::menu::MenuEvent) + 'static) -> WryEventHandler";
        assert_eq!(
            source
                .matches("pub fn use_tray_menu_event_handler(")
                .count(),
            1,
            "use_tray_menu_event_handler must be defined once"
        );
        let tray_menu_block = function_block(&source, tray_menu_sig);
        assert!(
            tray_menu_block.contains("OhosTrayMenuEvent"),
            "OHOS tray menu branch: {tray_menu_block}"
        );
        assert!(
            tray_menu_block.contains("crate::trayicon::legacy::TrayMenuEvent { menu_code }"),
            "OHOS tray menu event destructuring: {tray_menu_block}"
        );
        assert!(
            tray_menu_block
                .contains("crate::menu_model::muda_menu_event_from_id(menu_code.clone())"),
            "OHOS tray menu event conversion: {tray_menu_block}"
        );
        assert!(
            tray_menu_block.contains("TrayMenuEvent(event)"),
            "desktop tray menu branch: {tray_menu_block}"
        );

        let tray_icon_sig = "pub fn use_tray_icon_event_handler(mut handler: impl FnMut(&tray_icon::TrayIconEvent) + 'static) -> WryEventHandler";
        assert_eq!(
            source
                .matches("pub fn use_tray_icon_event_handler(")
                .count(),
            1,
            "use_tray_icon_event_handler must be defined once"
        );
        let tray_icon_block = function_block(&source, tray_icon_sig);
        assert!(
            tray_icon_block.contains("OhosTrayIconEvent"),
            "OHOS tray icon branch: {tray_icon_block}"
        );
        assert!(
            tray_icon_block.contains("crate::trayicon::ohos_tray_icon_event_from_legacy"),
            "OHOS tray icon conversion: {tray_icon_block}"
        );
        assert!(
            tray_icon_block.contains("TrayIconEvent(event)"),
            "desktop tray icon branch: {tray_icon_block}"
        );

        let trayicon = compact(
            include_str!("trayicon.rs")
                .split("\n#[cfg(test)]\nmod tests {")
                .next()
                .expect("trayicon source has a top-level test module"),
        );
        assert!(
            trayicon.contains(
                "#[cfg(target_env = \"ohos\")] pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;"
            ),
            "trayicon must re-export ohos_tray_icon_event_from_legacy"
        );
        assert!(
            source.contains("pub fn use_menu_event_handler("),
            "missing use_menu_event_handler"
        );
        assert!(
            source.contains("pub fn use_deep_link_event_handler("),
            "missing use_deep_link_event_handler"
        );
    }
}
