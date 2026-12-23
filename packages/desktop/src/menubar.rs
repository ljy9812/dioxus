use tao::window::Window;

#[cfg(target_env = "ohos")]
pub use crate::menu_model::{
    default_menu, AboutMetadata, CheckMenuItem, Menu, MenuCommandItem, MenuEntry, MenuError,
    MenuEvent, MenuItem, MenuItemData, PredefinedMenuItem, PredefinedType, Submenu,
};

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusMenu = muda::Menu;
/// Menu type for iOS/Android where no native menu bar exists.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub type DioxusMenu = ();
/// OHOS menu model type.
#[cfg(target_env = "ohos")]
pub type DioxusMenu = crate::menu_model::Menu;

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusMenuIcon = muda::Icon;
/// Menu icon type for iOS/Android/OHOS where menu icons are unsupported.
///
/// Placeholder kept only for API name compatibility with desktop builds. On
/// OHOS menu icons are passed through the byte fields of `MenuItemData` via
/// `MenuItem::with_icon`/`with_native_icon`, not through muda's `Icon` type.
#[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
pub type DioxusMenuIcon = ();

/// Initializes the menu bar for the window.
///
/// Returns an error when synchronous platform menu bar initialization fails so
/// the caller can abort window creation. On OHOS the native menu is set on a
/// worker thread, so an asynchronous failure cannot be propagated and is only
/// logged as an error (see `ohos_platforms::init_menu_bar`).
pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String> {
    #[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
    {
        desktop_platforms::init_menu_bar(menu, window)
    }
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        let _ = (menu, window);
        Ok(())
    }
    #[cfg(target_env = "ohos")]
    {
        ohos_platforms::init_menu_bar(menu, window)
    }
}

/// Creates a standard menu bar depending on the users platform. It may be used as a starting point
/// to further customize the menu bar and pass it to a [`WindowBuilder`](tao::window::WindowBuilder).
/// > Note: The default menu bar enables macOS shortcuts like cut/copy/paste.
/// > The menu bar differs per platform because of constraints introduced
/// > by [`MenuItem`](muda::MenuItem).
pub fn default_menu_bar() -> DioxusMenu {
    #[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
    {
        desktop_platforms::default_menu_bar()
    }
    #[cfg(target_env = "ohos")]
    {
        crate::menu_model::default_menu(cfg!(debug_assertions))
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
mod desktop_platforms {
    use super::*;
    use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    /// Initializes the desktop menu bar, returning an error when the platform
    /// rejects it.
    pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        unsafe {
            // SAFETY: `window.hwnd()` is valid for the live tao window on the
            // main thread during window creation, and `init_for_hwnd` requires
            // that HWND for this window.
            use tao::platform::windows::WindowExtWindows;
            menu.init_for_hwnd(window.hwnd())
                .map_err(|err| format!("failed to initialize the Windows menu bar: {err}"))?;
        }

        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        {
            use tao::platform::unix::WindowExtUnix;
            menu.init_for_gtk_window(window.gtk_window(), window.default_vbox())
                .map_err(|err| format!("failed to initialize the GTK menu bar: {err}"))?;
        }

        #[cfg(target_os = "macos")]
        {
            use tao::platform::macos::WindowExtMacOS;
            menu.init_for_nsapp();
        }

        Ok(())
    }

    pub fn default_menu_bar() -> Menu {
        let menu = Menu::new();
        // since it is uncommon on windows to have an "application menu"
        // we add a "window" menu to be more consistent across platforms with the standard menu
        let window_menu = Submenu::new("Window", true);
        window_menu
            .append_items(&[
                &PredefinedMenuItem::fullscreen(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::maximize(None),
                &PredefinedMenuItem::minimize(None),
                &PredefinedMenuItem::close_window(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(None),
            ])
            .unwrap();

        let edit_menu = Submenu::new("Edit", true);
        edit_menu
            .append_items(&[
                &PredefinedMenuItem::undo(None),
                &PredefinedMenuItem::redo(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::cut(None),
                &PredefinedMenuItem::copy(None),
                &PredefinedMenuItem::paste(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::select_all(None),
            ])
            .unwrap();

        menu.append_items(&[&window_menu, &edit_menu]).unwrap();

        if cfg!(debug_assertions) {
            let help_menu = Submenu::new("Help", true);

            help_menu
                .append_items(&[&MenuItem::with_id(
                    "dioxus-toggle-dev-tools",
                    "Toggle Developer Tools",
                    true,
                    None,
                )])
                .unwrap();

            // By default we float the window on top in dev mode, but let the user disable it
            help_menu
                .append_items(&[&MenuItem::with_id(
                    "dioxus-float-top",
                    "Float on Top (dev mode only)",
                    true,
                    None,
                )])
                .unwrap();

            _ = menu.append_items(&[&help_menu]);

            #[cfg(target_os = "macos")]
            {
                help_menu.set_as_help_menu_for_nsapp();
            }
        }

        #[cfg(target_os = "macos")]
        {
            window_menu.set_as_windows_menu_for_nsapp();
        }

        menu
    }
}

#[cfg(target_env = "ohos")]
mod ohos_platforms {
    use super::{Menu, MenuCommandItem, MenuError, MenuEvent, MenuItemData, PredefinedType};
    use crate::ipc::UserWindowEvent;
    use crate::menu_model::{
        classify_menu_error, menu_event_from_click, menu_event_from_open, validate_command_popup,
        validate_menubar_popup, MenuWindowRegistry, MenuWriteCoordinator, MenuWriteToken,
    };
    use crate::util::RefreshableSlot;
    use openharmony_ability::OpenHarmonyApp;
    use openharmony_ability_plugin_menu::{
        MenuClickEvent, MenuClient, MenuOpenEvent, MenuPopupCommandsRequest,
        MenuPopupMenubarRequest, MenuPopupRequest, MenuPredefinedRequest, MenuSetMenubarRequest,
        MenuSetVisibleRequest,
    };
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    use tao::event_loop::EventLoopProxy;
    use tao::platform::ohos::WindowExtOpenHarmony;
    use tao::window::Window;

    static CLIENT: RefreshableSlot<Arc<MenuClient>> = RefreshableSlot::new();
    static SNAPSHOT: Mutex<Option<HashMap<String, Vec<MenuItemData>>>> = Mutex::new(None);
    static MENU_CLICK_SENDER: Mutex<Option<crossbeam_channel::Sender<MenuClickEvent>>> =
        Mutex::new(None);
    static WINDOW_REGISTRY: Mutex<MenuWindowRegistry> = Mutex::new(MenuWindowRegistry::new());
    static WRITE_COORDINATOR: OnceLock<Mutex<MenuWriteCoordinator>> = OnceLock::new();
    static MENU_WRITE_LOCK: OnceLock<futures::lock::Mutex<()>> = OnceLock::new();

    impl From<MenuCommandItem> for openharmony_ability_plugin_menu::MenuCommandItem {
        fn from(item: MenuCommandItem) -> Self {
            Self {
                id: item.id,
                text: item.text,
                enabled: item.enabled,
            }
        }
    }

    fn coordinator() -> &'static Mutex<MenuWriteCoordinator> {
        WRITE_COORDINATOR.get_or_init(|| Mutex::new(MenuWriteCoordinator::new()))
    }

    fn menu_write_lock() -> &'static futures::lock::Mutex<()> {
        MENU_WRITE_LOCK.get_or_init(|| futures::lock::Mutex::new(()))
    }

    /// Clears all process-global menu session state and disconnects the old
    /// forwarding thread.
    ///
    /// Sender teardown failures are logged because the client is being
    /// discarded anyway; the process-global channels and coordinator state are
    /// still cleared so a later session cannot observe stale tokens.
    fn reset_session() {
        if let Some(client) = CLIENT.take() {
            if let Err(err) = client.set_click_sender(None) {
                tracing::warn!("failed to clear the previous OHOS menu click sender: {err}");
            }
            if let Err(err) = client.set_open_sender(None) {
                tracing::warn!("failed to clear the previous OHOS menu open sender: {err}");
            }
        }
        *MENU_CLICK_SENDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        WINDOW_REGISTRY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        coordinator()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub(crate) fn init(
        app: &OpenHarmonyApp,
        proxy: EventLoopProxy<UserWindowEvent>,
    ) -> Result<(), String> {
        reset_session();
        let client = MenuClient::new(app)
            .map(Arc::new)
            .map_err(crate::ohos_boot::menu_client_init_error)?;
        register_menu_event_sender(&client, proxy)
            .map_err(crate::ohos_boot::menu_event_sender_init_error)?;
        CLIENT.replace(client);
        Ok(())
    }

    fn client() -> Result<Arc<MenuClient>, MenuError> {
        CLIENT.get_cloned().ok_or(MenuError::BridgeUnavailable)
    }

    fn map_plugin_error(err: impl std::fmt::Display) -> MenuError {
        classify_menu_error(&err.to_string())
    }

    fn window_key_for(window: &Window) -> Result<String, MenuError> {
        let window_id = window.window_id();
        let mut registry = WINDOW_REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
        registry.record(window_id)
    }

    /// Registers the plugin click/open senders and starts the forwarding thread.
    ///
    /// Each call creates a fresh channel pair and installs it on the client so
    /// a re-initialized session replaces the previous sender; the old thread
    /// exits when its previous channel disconnects.
    pub fn register_menu_event_sender(
        client: &MenuClient,
        proxy: EventLoopProxy<UserWindowEvent>,
    ) -> Result<(), MenuError> {
        let (click_tx, click_rx) = crossbeam_channel::unbounded::<MenuClickEvent>();
        let (open_tx, open_rx) = crossbeam_channel::unbounded::<MenuOpenEvent>();
        if let Err(err) = client.set_click_sender(Some(click_tx.clone())) {
            return Err(map_plugin_error(err));
        }
        if let Err(err) = client.set_open_sender(Some(open_tx)) {
            if let Err(reset_err) = client.set_click_sender(None) {
                tracing::warn!(
                    "failed to clear the OHOS menu click sender after open sender setup failure: {reset_err}"
                );
            }
            return Err(map_plugin_error(err));
        }

        let spawn_result = std::thread::Builder::new()
            .name("dioxus-menu-events".to_string())
            .spawn(move || loop {
                let event: MenuEvent = crossbeam_channel::select! {
                    recv(click_rx) -> event => match event {
                        Ok(click) => menu_event_from_click(click.menu_id, click.window_id),
                        Err(_) => break,
                    },
                    recv(open_rx) -> event => match event {
                        Ok(open) => menu_event_from_open(open.window_id),
                        Err(_) => break,
                    },
                };
                if proxy
                    .send_event(UserWindowEvent::OhosMenuEvent(event))
                    .is_err()
                {
                    break;
                }
            });
        if let Err(err) = spawn_result {
            if let Err(reset_err) = client.set_click_sender(None) {
                tracing::warn!(
                    "failed to clear the OHOS menu click sender after spawn failure: {reset_err}"
                );
            }
            if let Err(reset_err) = client.set_open_sender(None) {
                tracing::warn!(
                    "failed to clear the OHOS menu open sender after spawn failure: {reset_err}"
                );
            }
            tracing::error!("failed to spawn the OHOS menu event thread: {err}");
            return Err(MenuError::BridgeUnavailable);
        }
        *MENU_CLICK_SENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(click_tx);
        Ok(())
    }

    /// Sets the menu bar for a window using the tao window id.
    pub async fn set_menubar(menu: &Menu, window: &Window) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        let token = coordinator()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .schedule_user(key.clone());
        set_menubar_key(menu.clone(), key, token).await
    }

    async fn set_menubar_key(
        menu: Menu,
        key: String,
        token: MenuWriteToken,
    ) -> Result<(), MenuError> {
        let _write_guard = menu_write_lock().lock().await;
        let should_apply = coordinator()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .should_apply(&token);
        if !should_apply {
            tracing::debug!("skipping stale OHOS menu write for window {key}");
            return Ok(());
        }
        let client = client()?;
        let items = menu.to_menu_item_data();
        let request = MenuSetMenubarRequest {
            items: items
                .iter()
                .map(crate::menu_model::to_plugin_menu_item)
                .collect(),
            window_id: key.clone(),
        };
        client
            .set_menubar(request)
            .await
            .map_err(map_plugin_error)?;
        let mut guard = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_or_insert_with(HashMap::new).insert(key, items);
        Ok(())
    }

    /// Pops up a context menu at the given coordinates.
    pub async fn popup_menu(menu: &Menu, window: &Window, x: f64, y: f64) -> Result<(), MenuError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(MenuError::InvalidPosition);
        }
        let key = window_key_for(window)?;
        let client = client()?;
        let request = MenuPopupRequest {
            items: menu
                .to_menu_item_data()
                .iter()
                .map(crate::menu_model::to_plugin_menu_item)
                .collect(),
            x: Some(x),
            y: Some(y),
            window_id: key,
        };
        client.popup(request).await.map_err(map_plugin_error)
    }

    /// Pops up a command menu at the given coordinates.
    pub async fn popup_commands(
        window: &Window,
        items: Vec<MenuCommandItem>,
        x: f64,
        y: f64,
        restore_focus_id: Option<String>,
    ) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        validate_command_popup(&key, &items, x, y, restore_focus_id.as_deref())?;
        let client = client()?;
        let request = MenuPopupCommandsRequest {
            window_id: key,
            items: items.into_iter().map(Into::into).collect(),
            x,
            y,
            restore_focus_id,
        };
        client
            .popup_commands(request)
            .await
            .map_err(|e| MenuError::Plugin(e.to_string()))
    }

    /// Pops up the application menu bar (or a named submenu) at the given coordinates.
    pub async fn popup_menubar(
        window: &Window,
        menu_name: Option<String>,
        x: f64,
        y: f64,
        restore_focus_id: Option<String>,
    ) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        validate_menubar_popup(&key, x, y, restore_focus_id.as_deref())?;
        let client = client()?;
        let request = MenuPopupMenubarRequest {
            window_id: key,
            menu_name,
            x,
            y,
            restore_focus_id,
        };
        client
            .popup_menubar(request)
            .await
            .map_err(|e| MenuError::Plugin(e.to_string()))
    }

    /// Sets the menu bar visibility for a window.
    pub async fn set_menubar_visible(visible: bool, window: &Window) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        let client = client()?;
        let request = MenuSetVisibleRequest {
            visible,
            window_id: key,
        };
        client
            .set_menubar_visible(request)
            .await
            .map_err(map_plugin_error)
    }

    /// Returns whether the menu bar is visible for the window.
    pub fn menubar_visible(window: &Window) -> Result<bool, MenuError> {
        let key = window_key_for(window)?;
        let client = client()?;
        Ok(client.is_menubar_visible(&key))
    }

    /// Executes a predefined menu action on the window.
    pub async fn execute_predefined(
        kind: PredefinedType,
        window: &Window,
    ) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        let client = client()?;
        let request = MenuPredefinedRequest {
            action: kind.as_str().to_string(),
            window_id: Some(key),
        };
        client
            .execute_predefined(request)
            .await
            .map_err(map_plugin_error)
    }

    /// Initializes the menu bar from a worker thread without blocking the caller.
    ///
    /// Window id lookup and thread spawn failures are returned as `Err` so the
    /// window creation path can abort before showing an uninitialized menu bar.
    /// The asynchronous `set_menubar_key` call runs on the worker thread and its
    /// failure is only logged: non-blocking initialization cannot propagate an
    /// asynchronous failure back to the caller.
    pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String> {
        let key = window_key_for(window).map_err(crate::ohos_boot::menu_bar_window_error)?;
        let token = coordinator()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .schedule_default(key.clone());
        let menu = menu.clone();
        std::thread::Builder::new()
            .name("dioxus-menu-init".to_string())
            .spawn(move || {
                if let Err(err) = futures::executor::block_on(set_menubar_key(menu, key, token)) {
                    tracing::error!("failed to set the OHOS menu bar: {err}");
                }
            })
            .map_err(crate::ohos_boot::menu_bar_spawn_error)?;
        Ok(())
    }

    /// Injects a synthetic menu click into the registered sender (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn simulate_menu_click(item_id: &str) -> Result<(), String> {
        let window_key = WINDOW_REGISTRY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .resolve()?;
        let sender = MENU_CLICK_SENDER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| {
                crate::menu_model::simulate_click_error(false, false)
                    .unwrap_or("menu event sender is not registered")
                    .to_string()
            })?;
        let event = MenuClickEvent {
            menu_id: item_id.to_owned(),
            window_id: Some(window_key),
        };
        sender.send(event).map_err(|_| {
            crate::menu_model::simulate_click_error(true, true)
                .unwrap_or("menu event sender is disconnected")
                .to_string()
        })
    }

    /// Returns the current main-window menu items snapshot (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn query_menu_items() -> Result<Vec<MenuItemData>, String> {
        client().map_err(|err| err.to_string())?;
        let window_key = WINDOW_REGISTRY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .resolve()?;
        let guard = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard
            .as_ref()
            .and_then(|snapshot| snapshot.get(&window_key).cloned())
            .unwrap_or_default())
    }
}

#[cfg(target_env = "ohos")]
pub use ohos_platforms::{
    execute_predefined, menubar_visible, popup_commands, popup_menu, popup_menubar,
    register_menu_event_sender, set_menubar, set_menubar_visible,
};
#[cfg(all(feature = "autotest", target_env = "ohos"))]
pub use ohos_platforms::{query_menu_items, simulate_menu_click};

#[cfg(target_env = "ohos")]
pub(crate) use ohos_platforms::init;

#[cfg(test)]
mod tests {
    use crate::menu_model::{
        menu_event_from_click, menu_event_from_open, simulate_click_error, MenuEvent,
    };

    /// UT for menu sender error strings and pure click/open event conversion.
    /// # Brief: simulate click errors are exact and click/open events map to MenuEvent.
    #[test]
    fn ut_menu_sender_error_strings_and_event_conversion() {
        // Simulate click sender errors are fixed strings.
        assert_eq!(
            simulate_click_error(false, false),
            Some("menu event sender is not registered")
        );
        assert_eq!(
            simulate_click_error(true, true),
            Some("menu event sender is disconnected")
        );
        assert_eq!(simulate_click_error(true, false), None);

        // Click and open events forward to the corresponding MenuEvent variants.
        let click = menu_event_from_click("item-id".to_string(), Some("main".to_string()));
        assert_eq!(
            click,
            MenuEvent::ItemClick {
                menu_id: "item-id".to_string(),
                window_id: Some("main".to_string()),
            }
        );
        let open = menu_event_from_open("main".to_string());
        assert_eq!(
            open,
            MenuEvent::WillOpen {
                window_id: "main".to_string(),
            }
        );
    }

    /// Source assertion for `init_menu_bar` Result signatures and error propagation.
    /// # Brief: the dispatcher and OHOS implementation return `Result<(), String>`,
    /// OHOS maps window id and spawn failures to errors, and async failures stay logged.
    #[test]
    fn ut_init_menu_bar_result_and_propagation_source() {
        let production = include_str!("menubar.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(production.contains(
            "pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>"
        ));

        let ohos_start = production
            .find("/// Initializes the menu bar from a worker thread")
            .unwrap();
        let ohos_end = production[ohos_start..]
            .find("/// Injects a synthetic menu click")
            .unwrap()
            + ohos_start;
        let ohos = &production[ohos_start..ohos_end];
        assert!(
            ohos.contains(
                "pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String>"
            ),
            "OHOS init_menu_bar must return Result: {ohos}"
        );
        assert!(ohos.contains("menu_bar_window_error"), "ohos: {ohos}");
        assert!(ohos.contains("menu_bar_spawn_error"), "ohos: {ohos}");
        assert!(
            ohos.contains("tracing::error!(\"failed to set the OHOS menu bar: {err}\")"),
            "ohos: {ohos}"
        );
        let doc_end = ohos.find("pub fn init_menu_bar").unwrap();
        let doc = &ohos[..doc_end];
        assert!(doc.contains("non-blocking"), "doc: {doc}");
        assert!(doc.contains("cannot propagate"), "doc: {doc}");
    }

    /// Source assertion for desktop menu bar error mapping.
    /// # Brief: Windows and Linux map native menu init errors to `Err` instead of panicking.
    #[test]
    fn ut_init_menu_bar_desktop_error_mapping_source() {
        let production = include_str!("menubar.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let desktop_start = production.find("mod desktop_platforms {").unwrap();
        let fn_start = production[desktop_start..]
            .find("pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String>")
            .unwrap()
            + desktop_start;
        let fn_end = production[fn_start..]
            .find("pub fn default_menu_bar()")
            .unwrap()
            + fn_start;
        let body = &production[fn_start..fn_end];
        assert!(body.contains("init_for_gtk_window"), "body: {body}");
        assert!(
            body.contains("failed to initialize the GTK menu bar: {err}"),
            "body: {body}"
        );
        assert!(body.contains("map_err"), "body: {body}");
        assert!(body.contains("init_for_hwnd"), "body: {body}");
        assert!(
            body.contains("failed to initialize the Windows menu bar: {err}"),
            "body: {body}"
        );
        assert!(body.contains("init_for_nsapp"), "body: {body}");
        assert!(!body.contains(".unwrap()"), "body: {body}");
    }
}
