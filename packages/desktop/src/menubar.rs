//! Menu bar types, initialization and the OHOS Route A menu bridge.
//!
//! Desktop platforms use `muda` directly. On OHOS the fork is re-exported as
//! `dioxus_desktop::muda` (see `lib.rs`) and driven through the shared
//! `plugin-menu` client installed by `muda::set_ohos_app`. Menu writes are
//! snapshot-based: `set_menubar` (and `init_menu_bar`) refresh the native
//! menubar and record the resulting items, so callers must re-apply the menu
//! with `set_menubar` after editing it; `popup_menu` and `refresh_menubar`
//! push the current menu tree without updating the recorded snapshot. The
//! legacy `crate::menu_model::Menu` API stays available as the
//! `dioxus::mobile::menubar` compatibility layer. A check item click
//! toggles the shared state and emits a `MenuEvent` like regular items,
//! delivered through `use_muda_event_handler`.

use tao::window::Window;

#[cfg(target_env = "ohos")]
pub use crate::menu_model::{
    default_menu, AboutMetadata, CheckMenuItem, Menu, MenuCommandItem, MenuEntry, MenuError,
    MenuEvent, MenuItem, MenuItemData, PredefinedMenuItem, PredefinedType, Submenu,
};
#[cfg(target_env = "ohos")]
use crate::muda;
#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_menu::{MenuPopupRequest, MenuSetMenubarRequest};

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusMenu = muda::Menu;
/// Menu type for iOS/Android where no native menu bar exists.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub type DioxusMenu = ();
/// OHOS menu type, aligned with the desktop `muda::Menu` type.
#[cfg(target_env = "ohos")]
pub type DioxusMenu = muda::Menu;

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusMenuIcon = muda::Icon;
/// Menu icon type for iOS/Android where menu icons are unsupported.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub type DioxusMenuIcon = ();
/// OHOS menu icon type, aligned with the desktop `muda::Icon` type.
#[cfg(target_env = "ohos")]
pub type DioxusMenuIcon = muda::Icon;

// Compile-time identity check between the OHOS menu aliases and `muda` types.
#[cfg(target_env = "ohos")]
const _: Option<fn(muda::Menu) -> DioxusMenu> = Some(|menu| menu);
#[cfg(target_env = "ohos")]
const _: Option<fn(muda::Icon) -> DioxusMenuIcon> = Some(|icon| icon);

/// Initializes the menu bar for the window.
#[cfg(not(target_env = "ohos"))]
pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) {
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        desktop_platforms::init_menu_bar(menu, window);
    }
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        let _ = (menu, window);
    }
}

/// Initializes the menu bar for the window on OHOS.
///
/// Returns an error when synchronous platform menu bar initialization fails so
/// the caller can abort window creation. The menu is refreshed through the
/// shared `muda` client and its snapshot is recorded before returning, so
/// refresh and snapshot failures propagate to the caller as `Err`.
#[cfg(target_env = "ohos")]
pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String> {
    ohos_platforms::init_menu_bar(menu, window)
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
        ohos_platforms::default_menu_bar()
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
mod desktop_platforms {
    use super::*;
    use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    pub fn init_menu_bar(menu: &Menu, window: &Window) {
        #[cfg(target_os = "windows")]
        unsafe {
            use tao::platform::windows::WindowExtWindows;
            let _ = menu.init_for_hwnd(window.hwnd());
        }

        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            menu.init_for_gtk_window(window.gtk_window(), window.default_vbox())
                .unwrap();
        }

        #[cfg(target_os = "macos")]
        {
            use tao::platform::macos::WindowExtMacOS;
            menu.init_for_nsapp();
        }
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
    use super::{DioxusMenu as Menu, MenuCommandItem, MenuError, MenuItemData, PredefinedType};
    use crate::ipc::UserWindowEvent;
    use crate::menu_model::{
        classify_menu_error, legacy_menu_items_from_snapshot, menu_error_from_muda,
        menu_event_from_click, menu_event_from_open, snapshot_items_from_ohos,
        validate_command_popup, validate_menubar_popup, validate_popup_position,
        MenuWindowRegistry, MudaErrorKind,
    };
    use crate::muda;
    use crate::util::RefreshableSlot;
    use openharmony_ability_plugin_menu::{
        MenuPopupCommandsRequest, MenuPopupMenubarRequest, MenuPredefinedRequest,
    };
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use tao::event_loop::EventLoopProxy;
    use tao::platform::ohos::WindowExtOpenHarmony;
    use tao::window::Window;

    static SNAPSHOT: Mutex<Option<HashMap<String, Vec<MenuItemData>>>> = Mutex::new(None);
    static WINDOW_REGISTRY: Mutex<MenuWindowRegistry> = Mutex::new(MenuWindowRegistry::new());
    static EVENT_PROXY: RefreshableSlot<EventLoopProxy<UserWindowEvent>> = RefreshableSlot::new();
    static EVENT_THREAD_STARTED: AtomicBool = AtomicBool::new(false);

    impl From<MenuCommandItem> for openharmony_ability_plugin_menu::MenuCommandItem {
        fn from(item: MenuCommandItem) -> Self {
            Self {
                id: item.id,
                text: item.text,
                enabled: item.enabled,
            }
        }
    }

    /// Maps a `muda::Error` into the legacy [`MenuError`] classification.
    pub(super) fn map_muda_error(err: muda::Error) -> MenuError {
        match err {
            muda::Error::Ohos(ohos) => {
                let kind = match &ohos {
                    muda::OhosError::NotSupported(_) => MudaErrorKind::NotSupported,
                    muda::OhosError::InvalidIcon(_) => MudaErrorKind::InvalidIcon,
                    muda::OhosError::InvalidArgument(_) => MudaErrorKind::InvalidArgument,
                    muda::OhosError::BridgeUnavailable(_) => MudaErrorKind::BridgeUnavailable,
                    muda::OhosError::BridgeCallFailed(_) => MudaErrorKind::BridgeCallFailed,
                    muda::OhosError::ChannelClosed(_) => MudaErrorKind::ChannelClosed,
                };
                menu_error_from_muda(kind, ohos.to_string())
            }
            _ => MenuError::Plugin(err.to_string()),
        }
    }

    /// Maps a plugin error message into the legacy [`MenuError`] classification.
    pub(super) fn map_plugin_error(err: impl std::fmt::Display) -> MenuError {
        classify_menu_error(&err.to_string())
    }

    fn window_key_for(window: &Window) -> Result<String, MenuError> {
        let window_id = window.window_id();
        let mut registry = WINDOW_REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
        registry.record(window_id)
    }

    /// Runs a blocking bridge operation on muda's menu worker and awaits its result.
    ///
    /// The returned future is cancelled with [`MenuError::BridgeUnavailable`]
    /// when the worker drops the result sender.
    pub(super) fn dispatch_menu_result<F>(
        f: F,
    ) -> futures::future::BoxFuture<'static, Result<(), MenuError>>
    where
        F: FnOnce() -> Result<(), MenuError> + Send + 'static,
    {
        let (tx, rx) = futures_channel::oneshot::channel();
        match muda::dispatch_menu_bridge_call(move || {
            let _ = tx.send(f());
        }) {
            Ok(()) => {
                Box::pin(async move { rx.await.unwrap_or(Err(MenuError::BridgeUnavailable)) })
            }
            Err(err) => {
                let err = map_muda_error(err);
                Box::pin(async move { Err(err) })
            }
        }
    }

    /// Creates the default OHOS menu bar backed by `muda::Menu`.
    ///
    /// Construction failures are logged and leave the partially built menu in
    /// place instead of panicking.
    pub fn default_menu_bar() -> muda::Menu {
        let menu = muda::Menu::new();

        let window_menu = muda::Submenu::new("Window", true);
        if let Err(err) = window_menu.append_items(&[
            &muda::PredefinedMenuItem::fullscreen(None),
            &muda::PredefinedMenuItem::separator(),
            &muda::PredefinedMenuItem::hide(None),
            &muda::PredefinedMenuItem::hide_others(None),
            &muda::PredefinedMenuItem::show_all(None),
            &muda::PredefinedMenuItem::maximize(None),
            &muda::PredefinedMenuItem::minimize(None),
            &muda::PredefinedMenuItem::close_window(None),
            &muda::PredefinedMenuItem::separator(),
            &muda::PredefinedMenuItem::quit(None),
        ]) {
            tracing::warn!("failed to build the default OHOS menu bar: {err}");
        }

        let edit_menu = muda::Submenu::new("Edit", true);
        if let Err(err) = edit_menu.append_items(&[
            &muda::PredefinedMenuItem::undo(None),
            &muda::PredefinedMenuItem::redo(None),
            &muda::PredefinedMenuItem::separator(),
            &muda::PredefinedMenuItem::cut(None),
            &muda::PredefinedMenuItem::copy(None),
            &muda::PredefinedMenuItem::paste(None),
            &muda::PredefinedMenuItem::separator(),
            &muda::PredefinedMenuItem::select_all(None),
        ]) {
            tracing::warn!("failed to build the default OHOS menu bar: {err}");
        }

        if let Err(err) = menu.append_items(&[&window_menu, &edit_menu]) {
            tracing::warn!("failed to build the default OHOS menu bar: {err}");
        }

        if cfg!(debug_assertions) {
            let help_menu = muda::Submenu::new("Help", true);
            if let Err(err) = help_menu.append_items(&[
                &muda::MenuItem::with_id(
                    "dioxus-toggle-dev-tools",
                    "Toggle Developer Tools",
                    true,
                    None,
                ),
                &muda::MenuItem::with_id(
                    "dioxus-float-top",
                    "Float on Top (dev mode only)",
                    true,
                    None,
                ),
            ]) {
                tracing::warn!("failed to build the default OHOS menu bar: {err}");
            }
            if let Err(err) = menu.append_items(&[&help_menu]) {
                tracing::warn!("failed to build the default OHOS menu bar: {err}");
            }
        }

        menu
    }

    /// Clears process-global menu session state, installs the open handler and
    /// starts the single menu event thread.
    ///
    /// The event thread reads the shared `muda::MenuEvent` channel and forwards
    /// clicks to the event loop recorded in `EVENT_PROXY`. Only one thread is
    /// started per process; later calls just replace the proxy.
    pub(crate) fn init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String> {
        *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        WINDOW_REGISTRY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        EVENT_PROXY.replace(proxy);

        muda::set_menu_open_handler(Some(move |event: muda::MenuOpenEvent| {
            if let Some(proxy) = EVENT_PROXY.get_cloned() {
                let menu_event = menu_event_from_open(event.window_id);
                let _ = proxy.send_event(UserWindowEvent::OhosMenuEvent(menu_event));
            }
        }));

        if EVENT_THREAD_STARTED.swap(true, Ordering::AcqRel) {
            return Ok(());
        }

        let spawn_result = std::thread::Builder::new()
            .name("dioxus-menu-events".to_string())
            .spawn(move || {
                while let Ok(event) = muda::MenuEvent::receiver().recv() {
                    let window_id = WINDOW_REGISTRY
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .resolve()
                        .ok();
                    let Some(proxy) = EVENT_PROXY.get_cloned() else {
                        continue;
                    };
                    let menu_event = menu_event_from_click(event.id.0, window_id);
                    let _ = proxy.send_event(UserWindowEvent::OhosMenuEvent(menu_event));
                }
                // The receiver is a process-global channel; if it closes it
                // cannot be reopened, so the started flag stays set.
            });

        if let Err(err) = spawn_result {
            EVENT_THREAD_STARTED.store(false, Ordering::Release);
            return Err(format!("failed to spawn the OHOS menu event thread: {err}"));
        }
        Ok(())
    }

    /// Snapshot helper shared by the Route A and legacy menu adapters.
    fn snapshot_muda_menu(menu: &muda::Menu) -> Result<Vec<MenuItemData>, MenuError> {
        let items = menu.to_ohos_items().map_err(map_muda_error)?;
        Ok(legacy_menu_items_from_snapshot(snapshot_items_from_ohos(
            items,
        )))
    }

    /// Abstraction over `muda::Menu` and the legacy `menu_model::Menu`.
    ///
    /// The returned future is `futures::future::BoxFuture`, equivalent to
    /// `Pin<Box<dyn Future<Output = Result<(), MenuError>> + Send + 'static>>`.
    pub trait MenubarMenu {
        /// Applies the menu as the window's menubar.
        fn ohos_set_menubar(
            &self,
            window_key: &str,
        ) -> futures::future::BoxFuture<'static, Result<(), MenuError>>;
        /// Pops up the menu at the given coordinates.
        fn ohos_popup(
            &self,
            window_key: &str,
            x: f64,
            y: f64,
        ) -> futures::future::BoxFuture<'static, Result<(), MenuError>>;
        /// Returns the legacy snapshot of the menu items.
        fn ohos_snapshot(&self) -> Result<Vec<MenuItemData>, MenuError>;
    }

    impl MenubarMenu for muda::Menu {
        fn ohos_set_menubar(
            &self,
            window_key: &str,
        ) -> futures::future::BoxFuture<'static, Result<(), MenuError>> {
            let result = self.refresh_menubar(window_key).map_err(map_muda_error);
            Box::pin(async move { result })
        }

        fn ohos_popup(
            &self,
            window_key: &str,
            x: f64,
            y: f64,
        ) -> futures::future::BoxFuture<'static, Result<(), MenuError>> {
            let result = self
                .popup(Some(x), Some(y), window_key)
                .map_err(map_muda_error);
            Box::pin(async move { result })
        }

        fn ohos_snapshot(&self) -> Result<Vec<MenuItemData>, MenuError> {
            snapshot_muda_menu(self)
        }
    }

    /// Sets the menu bar for a window.
    ///
    /// The menu is a snapshot: editing the menu afterwards requires calling
    /// `set_menubar` again so the native menubar and recorded snapshot match.
    pub async fn set_menubar<M: MenubarMenu + ?Sized>(
        menu: &M,
        window: &Window,
    ) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        menu.ohos_set_menubar(&key).await?;
        let items = menu.ohos_snapshot()?;
        let mut guard = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_or_insert_with(HashMap::new).insert(key, items);
        Ok(())
    }

    /// Pops up a context menu at the given coordinates.
    ///
    /// Coordinates must be finite; non-finite values are rejected before any
    /// bridge call. The menu is a snapshot and must be re-applied via
    /// `popup_menu` after edits.
    pub async fn popup_menu<M: MenubarMenu + ?Sized>(
        menu: &M,
        window: &Window,
        x: f64,
        y: f64,
    ) -> Result<(), MenuError> {
        validate_popup_position(x, y)?;
        let key = window_key_for(window)?;
        menu.ohos_popup(&key, x, y).await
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
        let request = MenuPopupCommandsRequest {
            window_id: key,
            items: items.into_iter().map(Into::into).collect(),
            x,
            y,
            restore_focus_id,
        };
        dispatch_menu_result(move || {
            let client = muda::menu_client().map_err(map_muda_error)?;
            futures::executor::block_on(client.popup_commands(request)).map_err(map_plugin_error)
        })
        .await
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
        let request = MenuPopupMenubarRequest {
            window_id: key,
            menu_name,
            x,
            y,
            restore_focus_id,
        };
        dispatch_menu_result(move || {
            let client = muda::menu_client().map_err(map_muda_error)?;
            futures::executor::block_on(client.popup_menubar(request)).map_err(map_plugin_error)
        })
        .await
    }

    /// Sets the menu bar visibility for a window.
    pub async fn set_menubar_visible(visible: bool, window: &Window) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        muda::set_menubar_visible(visible, &key).map_err(map_muda_error)
    }

    /// Returns whether the menu bar is visible for the window.
    pub fn menubar_visible(window: &Window) -> Result<bool, MenuError> {
        let key = window_key_for(window)?;
        let client = muda::menu_client().map_err(map_muda_error)?;
        Ok(client.is_menubar_visible(&key))
    }

    /// Executes a predefined menu action on the window.
    pub async fn execute_predefined(
        kind: PredefinedType,
        window: &Window,
    ) -> Result<(), MenuError> {
        let key = window_key_for(window)?;
        let request = MenuPredefinedRequest {
            action: kind.as_str().to_string(),
            window_id: Some(key),
        };
        dispatch_menu_result(move || {
            let client = muda::menu_client().map_err(map_muda_error)?;
            futures::executor::block_on(client.execute_predefined(request))
                .map_err(map_plugin_error)
        })
        .await
    }

    /// Refreshes the menu bar synchronously and records its snapshot.
    ///
    /// Window id lookup, refresh dispatch and snapshot failures are returned as
    /// `Err` so window creation can abort before showing an uninitialized menu
    /// bar. Asynchronous bridge results are observable via
    /// `muda::last_bridge_error()`.
    pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String> {
        let key = window_key_for(window).map_err(crate::ohos_boot::menu_bar_window_error)?;
        menu.refresh_menubar(&key)
            .map_err(map_muda_error)
            .map_err(crate::ohos_boot::menu_bar_window_error)?;
        let snapshot = snapshot_muda_menu(menu).map_err(crate::ohos_boot::menu_bar_window_error)?;
        let mut guard = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        guard.get_or_insert_with(HashMap::new).insert(key, snapshot);
        Ok(())
    }

    /// Injects a synthetic menu click into the event loop (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn simulate_menu_click(item_id: &str) -> Result<(), String> {
        let window_key = WINDOW_REGISTRY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .resolve()?;
        let proxy = EVENT_PROXY.get_cloned().ok_or_else(|| {
            crate::menu_model::simulate_click_error(false, false)
                .unwrap_or("menu event sender is not registered")
                .to_string()
        })?;
        let event = menu_event_from_click(item_id.to_owned(), Some(window_key));
        proxy
            .send_event(UserWindowEvent::OhosMenuEvent(event))
            .map_err(|_| {
                crate::menu_model::simulate_click_error(true, true)
                    .unwrap_or("menu event sender is disconnected")
                    .to_string()
            })
    }

    /// Returns the current main-window menu items snapshot (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn query_menu_items() -> Result<Vec<MenuItemData>, String> {
        muda::menu_client().map_err(|err| err.to_string())?;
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
    execute_predefined, menubar_visible, popup_commands, popup_menu, popup_menubar, set_menubar,
    set_menubar_visible, MenubarMenu,
};
#[cfg(all(feature = "autotest", target_env = "ohos"))]
pub use ohos_platforms::{query_menu_items, simulate_menu_click};

#[cfg(target_env = "ohos")]
pub(crate) use ohos_platforms::init;

#[cfg(target_env = "ohos")]
impl MenubarMenu for Menu {
    fn ohos_set_menubar(
        &self,
        window_key: &str,
    ) -> futures::future::BoxFuture<'static, Result<(), MenuError>> {
        let items = self.to_menu_item_data();
        let request = MenuSetMenubarRequest {
            items: items
                .iter()
                .map(crate::menu_model::to_plugin_menu_item)
                .collect(),
            window_id: window_key.to_string(),
        };
        ohos_platforms::dispatch_menu_result(move || {
            let client = crate::muda::menu_client().map_err(ohos_platforms::map_muda_error)?;
            futures::executor::block_on(client.set_menubar(request))
                .map_err(ohos_platforms::map_plugin_error)
        })
    }

    fn ohos_popup(
        &self,
        window_key: &str,
        x: f64,
        y: f64,
    ) -> futures::future::BoxFuture<'static, Result<(), MenuError>> {
        let request = MenuPopupRequest {
            items: self
                .to_menu_item_data()
                .iter()
                .map(crate::menu_model::to_plugin_menu_item)
                .collect(),
            x: Some(x),
            y: Some(y),
            window_id: window_key.to_string(),
        };
        ohos_platforms::dispatch_menu_result(move || {
            let client = crate::muda::menu_client().map_err(ohos_platforms::map_muda_error)?;
            futures::executor::block_on(client.popup(request))
                .map_err(ohos_platforms::map_plugin_error)
        })
    }

    fn ohos_snapshot(&self) -> Result<Vec<MenuItemData>, MenuError> {
        Ok(self.to_menu_item_data())
    }
}

#[cfg(test)]
mod tests {
    use crate::menu_model::{
        menu_event_from_click, menu_event_from_open, simulate_click_error, MenuEvent,
    };

    fn production() -> &'static str {
        include_str!("menubar.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap()
    }

    fn block_after<'a>(source: &'a str, marker: &str) -> &'a str {
        let start = source
            .find(marker)
            .unwrap_or_else(|| panic!("missing marker: {marker}"));
        let mut depth = 0usize;
        let mut started = false;
        for (idx, byte) in source.as_bytes()[start..].iter().enumerate() {
            match byte {
                b'{' => {
                    depth += 1;
                    started = true;
                }
                b'}' if started => {
                    depth -= 1;
                    if depth == 0 {
                        return &source[start..start + idx + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unbalanced block for marker: {marker}");
    }

    fn doc_and_block<'a>(source: &'a str, marker: &str) -> &'a str {
        let marker_pos = source
            .find(marker)
            .unwrap_or_else(|| panic!("missing marker: {marker}"));
        let doc_start = source[..marker_pos]
            .rfind("\n\n")
            .map(|idx| idx + 2)
            .unwrap_or(0);
        let block = block_after(source, marker);
        let block_end = block.as_ptr() as usize - source.as_ptr() as usize + block.len();
        &source[doc_start..block_end]
    }

    fn compact(source: &str) -> String {
        source
            .split_whitespace()
            .collect::<String>()
            .replace(",)", ")")
    }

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

    /// Source assertion for OHOS menu type alignment with desktop.
    /// # Brief: lib.rs re-exports muda (aliased on OHOS), menu_model stays private, and menubar types equal muda types.
    #[test]
    fn ut_ohos_menu_types_align_source() {
        let lib = include_str!("lib.rs");
        assert!(lib.contains(
            "#[cfg(not(any(target_os = \"ios\", target_os = \"android\", target_env = \"ohos\")))]\npub use muda;"
        ));
        assert!(lib.contains("#[cfg(target_env = \"ohos\")]\npub use muda_ohos as muda;"));
        assert!(lib.contains("mod menu_model;"));
        assert!(!lib.contains("pub mod menu_model;"));

        let production = production();
        assert!(production.contains("pub type DioxusMenu = muda::Menu;"));
        assert!(production.contains("pub type DioxusMenuIcon = muda::Icon;"));
        assert!(production.contains("const _: Option<fn(muda::Menu) -> DioxusMenu>"));
        assert!(production.contains("const _: Option<fn(muda::Icon) -> DioxusMenuIcon>"));
    }

    /// Source assertion for the OHOS default menu bar.
    /// # Brief: default_menu_bar builds a muda menu with Window/Edit and debug Help entries and warns instead of panicking.
    #[test]
    fn ut_ohos_default_menu_bar_source() {
        let production = production();
        let ohos = &production[production.find("mod ohos_platforms {").unwrap()..];
        let body = block_after(ohos, "fn default_menu_bar() -> muda::Menu");
        assert!(body.contains("muda::Menu::new()"), "body: {body}");
        assert!(body.contains("\"Window\""), "body: {body}");
        assert!(body.contains("\"Edit\""), "body: {body}");
        assert!(
            body.contains("PredefinedMenuItem::fullscreen"),
            "body: {body}"
        );
        assert!(body.contains("PredefinedMenuItem::quit"), "body: {body}");
        assert!(body.contains("dioxus-toggle-dev-tools"), "body: {body}");
        assert!(body.contains("dioxus-float-top"), "body: {body}");
        assert!(body.contains("tracing::warn!"), "body: {body}");
        assert!(!body.contains(".unwrap()"), "body: {body}");
        assert!(
            !ohos.contains("crate::menu_model::default_menu"),
            "ohos: {ohos}"
        );
    }

    /// Source assertion for `init_menu_bar` signatures and synchronous error propagation.
    /// # Brief: non-OHOS keeps the upstream infallible signature; OHOS returns `Result` and
    /// resolves the window key, refreshes the menubar, writes the snapshot without spawning a thread.
    #[test]
    fn ut_init_menu_bar_result_and_propagation_source() {
        let production = production();
        assert!(
            production.contains(
                "#[cfg(not(target_env = \"ohos\"))]\npub fn init_menu_bar(menu: &DioxusMenu, window: &Window) {"
            ),
            "non-OHOS init_menu_bar must keep the upstream infallible signature"
        );
        assert!(
            production.contains(
                "pub fn init_menu_bar(menu: &DioxusMenu, window: &Window) -> Result<(), String>"
            ),
            "OHOS init_menu_bar must return Result"
        );

        let ohos = &production[production.find("mod ohos_platforms {").unwrap()..];
        let region = doc_and_block(
            ohos,
            "pub fn init_menu_bar(menu: &Menu, window: &Window) -> Result<(), String>",
        );
        assert!(region.contains("window_key_for"), "region: {region}");
        assert!(region.contains("refresh_menubar"), "region: {region}");
        assert!(region.contains("map_err"), "region: {region}");
        assert!(region.contains("menu_bar_window_error"), "region: {region}");
        assert!(region.contains("SNAPSHOT"), "region: {region}");
        assert!(!region.contains("spawn"), "region: {region}");
        assert!(!region.contains("dioxus-menu-init"), "region: {region}");
        assert!(!region.contains("menu_bar_spawn_error"), "region: {region}");
        assert!(!region.contains("non-blocking"), "region: {region}");
        assert!(!region.contains("cannot propagate"), "region: {region}");
    }

    /// Source assertion for the OHOS MenubarMenu trait and generic entry points.
    /// # Brief: muda::Menu uses refresh_menubar/popup, legacy Menu uses dispatch_menu_result, and popup coordinates are validated.
    #[test]
    fn ut_ohos_menubar_menu_trait_source() {
        let production = production();
        let ohos = &production[production.find("mod ohos_platforms {").unwrap()..];
        let flat = compact(ohos);
        assert!(flat.contains("pubtraitMenubarMenu"), "ohos: {ohos}");
        assert!(
            flat.contains(
                "fnohos_set_menubar(&self,window_key:&str)->futures::future::BoxFuture<'static,Result<(),MenuError>>"
            ),
            "ohos: {ohos}"
        );
        assert!(
            flat.contains(
                "fnohos_popup(&self,window_key:&str,x:f64,y:f64)->futures::future::BoxFuture<'static,Result<(),MenuError>>"
            ),
            "ohos: {ohos}"
        );
        assert!(
            flat.contains("fnohos_snapshot(&self)->Result<Vec<MenuItemData>,MenuError>"),
            "ohos: {ohos}"
        );

        let muda_impl = block_after(ohos, "impl MenubarMenu for muda::Menu");
        assert!(
            muda_impl.contains("refresh_menubar(window_key)"),
            "impl: {muda_impl}"
        );
        assert!(
            muda_impl.contains("popup(Some(x), Some(y), window_key)"),
            "impl: {muda_impl}"
        );
        assert!(
            muda_impl.contains("snapshot_muda_menu"),
            "impl: {muda_impl}"
        );

        let legacy_impl = block_after(ohos, "impl MenubarMenu for Menu");
        assert!(
            legacy_impl.contains("to_plugin_menu_item"),
            "impl: {legacy_impl}"
        );
        assert!(
            legacy_impl.contains("MenuSetMenubarRequest"),
            "impl: {legacy_impl}"
        );
        assert!(
            legacy_impl.contains("MenuPopupRequest"),
            "impl: {legacy_impl}"
        );
        assert!(
            legacy_impl.contains("dispatch_menu_result"),
            "impl: {legacy_impl}"
        );

        let set_menubar = doc_and_block(ohos, "pub async fn set_menubar<M: MenubarMenu + ?Sized>");
        assert!(
            compact(set_menubar).contains(
                "pubasyncfnset_menubar<M:MenubarMenu+?Sized>(menu:&M,window:&Window)->Result<(),MenuError>"
            ),
            "set_menubar: {set_menubar}"
        );
        assert!(
            set_menubar.contains("menu.ohos_set_menubar(&key)"),
            "set_menubar: {set_menubar}"
        );
        assert!(
            set_menubar.contains("ohos_snapshot"),
            "set_menubar: {set_menubar}"
        );
        assert!(
            set_menubar.contains("SNAPSHOT"),
            "set_menubar: {set_menubar}"
        );

        let popup_menu = doc_and_block(ohos, "pub async fn popup_menu<M: MenubarMenu + ?Sized>");
        assert!(
            popup_menu.contains("validate_popup_position(x, y)?"),
            "popup_menu: {popup_menu}"
        );

        let popup_commands = doc_and_block(ohos, "pub async fn popup_commands(");
        assert!(
            popup_commands.contains("validate_command_popup"),
            "popup_commands: {popup_commands}"
        );
        assert!(
            popup_commands.contains("dispatch_menu_result"),
            "popup_commands: {popup_commands}"
        );
        assert!(
            popup_commands.contains("popup_commands(request)"),
            "popup_commands: {popup_commands}"
        );

        let popup_menubar = doc_and_block(ohos, "pub async fn popup_menubar(");
        assert!(
            popup_menubar.contains("validate_menubar_popup"),
            "popup_menubar: {popup_menubar}"
        );
        assert!(
            popup_menubar.contains("dispatch_menu_result"),
            "popup_menubar: {popup_menubar}"
        );
        assert!(
            popup_menubar.contains("popup_menubar(request)"),
            "popup_menubar: {popup_menubar}"
        );
    }

    /// Source assertion for OHOS menu event routing.
    /// # Brief: init records the proxy, installs the open handler and reads muda::MenuEvent::receiver on a single thread.
    #[test]
    fn ut_ohos_menu_event_routing_source() {
        let production = production();
        let ohos = &production[production.find("mod ohos_platforms {").unwrap()..];
        assert!(
            ohos.contains("fn init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>")
        );
        assert!(ohos.contains("EVENT_PROXY.replace(proxy)"));
        assert!(ohos.contains("\"dioxus-menu-events\""));
        assert!(ohos.contains("muda::MenuEvent::receiver()"));
        assert!(ohos.contains("muda::set_menu_open_handler(Some("));
        assert!(ohos.contains("menu_event_from_open(event.window_id)"));
        assert!(ohos.contains("menu_event_from_click"));
        assert!(ohos.contains("EVENT_THREAD_STARTED"));
        assert!(ohos.contains("failed to spawn the OHOS menu event thread: {err}"));
        assert!(!production.contains("MenuEvent::set_event_handler"));
    }

    /// Source assertion for OHOS menu snapshot documentation.
    /// # Brief: docs describe Route A entries, the legacy mobile path and the snapshot re-apply semantics.
    #[test]
    fn ut_ohos_menu_snapshot_docs_source() {
        let production = production();
        let docs = &production[..production.find("\nuse ").expect("missing module use")];
        assert!(production.contains("snapshot"));
        assert!(production.contains("set_menubar"));
        assert!(production.contains("re-apply"));
        assert!(production.contains("dioxus_desktop::muda"));
        assert!(production.contains("dioxus::mobile::menubar"));
        assert!(docs.contains("check item click"), "docs: {docs}");
        assert!(docs.contains("toggles the shared state"), "docs: {docs}");
        assert!(docs.contains("MenuEvent"), "docs: {docs}");
    }

    /// Source assertion for single-client access in the OHOS menubar.
    /// # Brief: all menu operations go through muda's shared client and the legacy coordinator state is gone.
    #[test]
    fn ut_ohos_single_client_source() {
        let production = production();
        for needle in [
            "muda::menu_client()",
            "muda::set_menubar_visible(visible, &key)",
            "is_menubar_visible",
            "execute_predefined",
            "dispatch_menu_result",
            "dispatch_menu_bridge_call",
            "futures_channel::oneshot",
        ] {
            assert!(production.contains(needle), "missing: {needle}");
        }
        for forbidden in [
            "MenuClient::new",
            "MENU_CLICK_SENDER",
            "MenuWriteCoordinator",
            "register_menu_event_sender",
            "reset_session",
        ] {
            assert!(!production.contains(forbidden), "forbidden: {forbidden}");
        }
    }

    /// Source assertion for OHOS autotest menu hooks.
    /// # Brief: hooks are autotest-gated, dispatch through EVENT_PROXY, and query the snapshot via the shared client.
    #[test]
    fn ut_autotest_menu_hooks_gated_source() {
        let production = production();
        assert!(production.contains(
            "#[cfg(all(feature = \"autotest\", target_env = \"ohos\"))]\n    pub fn simulate_menu_click(item_id: &str) -> Result<(), String>"
        ));
        assert!(production.contains(
            "#[cfg(all(feature = \"autotest\", target_env = \"ohos\"))]\n    pub fn query_menu_items() -> Result<Vec<MenuItemData>, String>"
        ));

        let simulate = block_after(
            production,
            "pub fn simulate_menu_click(item_id: &str) -> Result<(), String>",
        );
        assert!(
            simulate.contains("simulate_click_error(false, false)"),
            "simulate: {simulate}"
        );
        assert!(
            simulate.contains("simulate_click_error(true, true)"),
            "simulate: {simulate}"
        );
        assert!(
            simulate.contains("EVENT_PROXY.get_cloned()"),
            "simulate: {simulate}"
        );
        assert!(
            simulate.contains("menu_event_from_click(item_id.to_owned(), Some(window_key))"),
            "simulate: {simulate}"
        );

        let query = block_after(
            production,
            "pub fn query_menu_items() -> Result<Vec<MenuItemData>, String>",
        );
        assert!(query.contains("muda::menu_client()"), "query: {query}");
        assert!(query.contains("WINDOW_REGISTRY"), "query: {query}");
        assert!(query.contains("SNAPSHOT"), "query: {query}");

        assert_eq!(production.matches("simulate_click_error").count(), 2);
        assert!(!production.contains("DIOXUS_AUTOTEST"));
    }

    /// Source assertion for the OHOS launch Route A initialization order.
    /// # Brief: the shared app is bound to muda and tray-icon before menu/tray init, with no second client.
    #[test]
    fn ut_ohos_launch_route_a_init_order_source() {
        let production = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let order = [
            "install_ohos_ffi_invoker(ohos_app.clone())",
            "muda::set_ohos_app(ohos_app.clone())",
            "tray_icon::set_ohos_app(ohos_app.clone())",
            "crate::menubar::init(proxy.clone())?",
            "crate::trayicon::init(proxy)?",
            "crate::notification::init(&ohos_app)?",
        ];
        let mut last = 0usize;
        for needle in order {
            let pos = production
                .find(needle)
                .unwrap_or_else(|| panic!("missing init order marker: {needle}"));
            assert!(pos >= last, "init order violated at: {needle}");
            last = pos;
        }
        assert!(production.contains("menu_client_init_error"));
        assert!(production.contains("statusbar_client_init_error"));
        assert!(production.contains("AppControlBridgePlugin"));
        assert!(production.contains("pub(crate) fn ohos_app()"));
        for forbidden in [
            "MenuClient::new",
            "StatusBarClient::new",
            "crate::menubar::init(&ohos_app",
            "crate::trayicon::init(&ohos_app",
        ] {
            assert!(!production.contains(forbidden), "forbidden: {forbidden}");
        }
    }

    /// Source assertion for the Cargo manifest dependency shape.
    /// # Brief: OHOS uses renamed path dependencies, desktop keeps workspace deps, and the root manifest has no patch.
    #[test]
    fn ut_cargo_manifest_shape_source() {
        let manifest = include_str!("../Cargo.toml");
        let root = include_str!("../../../Cargo.toml");
        let ohos_start = manifest
            .find("[target.'cfg(target_env = \"ohos\")'.dependencies]")
            .unwrap();
        let ohos_rest = &manifest[ohos_start..];
        let ohos_end = ohos_rest
            .find("\n[target.")
            .map(|idx| ohos_start + idx)
            .unwrap_or(manifest.len());
        let ohos = &manifest[ohos_start..ohos_end];
        assert!(
            ohos.contains(
                "muda_ohos = { package = \"muda\", path = \"../../../deps-tauri3/muda\", default-features = false }"
            ),
            "ohos: {ohos}"
        );
        assert!(
            ohos.contains(
                "tray_icon_ohos = { package = \"tray-icon\", path = \"../../../deps-tauri3/tray-icon\", default-features = false }"
            ),
            "ohos: {ohos}"
        );
        assert!(!ohos.contains("muda = { workspace = true }"));
        assert!(manifest.contains("muda = { workspace = true }"));
        assert!(manifest.contains("tray-icon = { workspace = true }"));
        assert!(!root.contains("[patch.crates-io]"));
        assert!(root.contains("muda = \"0.17.0\""));
        assert!(root.contains("tray-icon = \"0.21.0\""));
    }

    /// Source assertion for desktop menu bar initialization behavior.
    /// # Brief: non-OHOS restores upstream behavior: Windows ignores `init_for_hwnd`, Linux
    /// unwraps `init_for_gtk_window`, and macOS calls `init_for_nsapp`.
    #[test]
    fn ut_init_menu_bar_desktop_error_mapping_source() {
        let production = include_str!("menubar.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let desktop_start = production.find("mod desktop_platforms {").unwrap();
        let fn_start = production[desktop_start..]
            .find("pub fn init_menu_bar(menu: &Menu, window: &Window) {")
            .unwrap()
            + desktop_start;
        let fn_end = production[fn_start..]
            .find("pub fn default_menu_bar()")
            .unwrap()
            + fn_start;
        let body = &production[fn_start..fn_end];
        assert!(body.contains("init_for_gtk_window"), "body: {body}");
        assert!(body.contains(".unwrap()"), "body: {body}");
        assert!(body.contains("init_for_hwnd"), "body: {body}");
        assert!(
            body.contains("let _ = menu.init_for_hwnd"),
            "Windows init_for_hwnd result must be ignored: {body}"
        );
        assert!(body.contains("init_for_nsapp"), "body: {body}");
        assert!(
            !body.contains("failed to initialize the"),
            "desktop init must not map errors: {body}"
        );
        assert!(!body.contains("map_err"), "body: {body}");
    }

    /// Source assertion for the OHOS-compatible 08-apis examples.
    /// # Brief: D14 uses a `platform` alias so both examples call the desktop-named menu/tray API on OHOS and desktop, without legacy mobile tray/menubar branches.
    #[test]
    fn ut_examples_use_desktop_api_source() {
        let custom_menu = include_str!("../../../examples/08-apis/custom_menu.rs");
        for token in [
            "use dioxus::mobile as platform;",
            "use dioxus::desktop as platform;",
            "platform::muda::*",
            "platform::use_muda_event_handler",
            "platform::Config::new().with_menu(menu)",
            "dioxus::LaunchBuilder::mobile().with_cfg(config)",
        ] {
            assert!(custom_menu.contains(token), "custom_menu missing {token}");
        }
        assert!(
            !custom_menu.contains("dioxus::mobile::menubar"),
            "custom_menu must not use the legacy OHOS menubar module"
        );

        let multiwindow = include_str!("../../../examples/08-apis/multiwindow_with_tray_icon.rs");
        for token in [
            "platform::trayicon::{default_tray_icon, init_tray_icon}",
            "platform::use_tray_icon_event_handler",
            "platform::trayicon::TrayIconEvent::Click",
            "init_tray_icon(default_tray_icon(), None)",
            "platform::window()",
            "with_ohos_window_label",
            "dioxus::LaunchBuilder::mobile()",
        ] {
            assert!(
                multiwindow.contains(token),
                "multiwindow_with_tray_icon missing {token}"
            );
        }
        for forbidden in [
            "TrayItem",
            "TrayIconImage",
            "TrayQuickOperation",
            "trayicon::add(",
        ] {
            assert!(
                !multiwindow.contains(forbidden),
                "multiwindow_with_tray_icon must not use {forbidden}"
            );
        }
    }

    /// Source assertion for CI companion repository missing checks.
    /// # Brief: D15 requires ohos-host.yml to check muda/Cargo.toml and tray-icon/Cargo.toml once each and ohos-release.yml to check both in bash and pwsh.
    #[test]
    fn ut_ci_companion_missing_checks_source() {
        let host = include_str!("../../../.github/workflows/ohos-host.yml");
        assert_eq!(
            host.matches("muda/Cargo.toml").count(),
            1,
            "ohos-host muda check"
        );
        assert_eq!(
            host.matches("tray-icon/Cargo.toml").count(),
            1,
            "ohos-host tray-icon check"
        );
        for token in ["OHOS_DEPS_REPO", "OHOS_DEPS_REF", "OHOS_DEPS_ARCHIVE_URL"] {
            assert!(host.contains(token), "ohos-host missing {token}");
        }

        let release = include_str!("../../../.github/workflows/ohos-release.yml");
        assert_eq!(
            release.matches("muda/Cargo.toml").count(),
            2,
            "ohos-release muda checks (bash + pwsh)"
        );
        assert_eq!(
            release.matches("tray-icon/Cargo.toml").count(),
            2,
            "ohos-release tray-icon checks (bash + pwsh)"
        );
    }
}
