use crate::{
    config::{Config, WindowCloseBehaviour},
    edits::EditWebsocket,
    event_handlers::WindowEventHandlers,
    ipc::{IpcMessage, UserWindowEvent},
    shortcut::ShortcutRegistry,
    webview::{PendingWebview, WebviewInstance},
};
use dioxus_core::VirtualDom;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use tao::{
    dpi::PhysicalSize,
    event::Event,
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    window::WindowId,
};

/// The single top-level object that manages all the running windows, assets, shortcuts, etc
pub(crate) struct App {
    // move the props into a cell so we can pop it out later to create the first window
    // iOS panics if we create a window before the event loop is started, so we toss them into a cell
    pub(crate) unmounted_dom: Cell<Option<VirtualDom>>,
    pub(crate) cfg: Cell<Option<Config>>,

    // Stuff we need mutable access to
    pub(crate) control_flow: ControlFlow,
    /// Set when OHOS root window creation failed so later `Init` events exit.
    #[cfg(target_env = "ohos")]
    pub(crate) root_window_failed: bool,
    pub(crate) is_visible_before_start: bool,
    pub(crate) exit_on_last_window_close: bool,
    // Only Linux non-OHOS Wayland enables the DMA-BUF workaround.
    #[cfg_attr(
        not(all(target_os = "linux", not(target_env = "ohos"))),
        allow(dead_code)
    )]
    pub(crate) disable_dma_buf_on_wayland: bool,
    pub(crate) webviews: HashMap<WindowId, WebviewInstance>,
    pub(crate) float_all: bool,
    pub(crate) show_devtools: bool,
    pub(crate) tray_icon_show_window_on_click: bool,

    /// This single blob of state is shared between all the windows so they have access to the runtime state
    ///
    /// This includes stuff like the event handlers, shortcuts, etc as well as ways to modify *other* windows
    pub(crate) shared: Rc<SharedContext>,
}

/// A bundle of state shared between all the windows, providing a way for us to communicate with running webview.
pub(crate) struct SharedContext {
    pub(crate) event_handlers: WindowEventHandlers,
    pub(crate) pending_webviews: RefCell<Vec<PendingWebview>>,
    pub(crate) shortcut_manager: ShortcutRegistry,
    pub(crate) proxy: EventLoopProxy<UserWindowEvent>,
    pub(crate) target: EventLoopWindowTarget<UserWindowEvent>,
    pub(crate) websocket: EditWebsocket,
}

impl App {
    pub fn new(mut cfg: Config, virtual_dom: VirtualDom) -> (EventLoop<UserWindowEvent>, Self) {
        let event_loop = cfg
            .event_loop
            .take()
            .unwrap_or_else(|| EventLoopBuilder::<UserWindowEvent>::with_user_event().build());

        let tray_icon_show_window_on_click = cfg.tray_icon_show_window_on_click;

        let app = Self {
            exit_on_last_window_close: cfg.exit_on_last_window_close,
            disable_dma_buf_on_wayland: cfg.disable_dma_buf_on_wayland,
            is_visible_before_start: true,
            webviews: HashMap::new(),
            control_flow: ControlFlow::Wait,
            #[cfg(target_env = "ohos")]
            root_window_failed: false,
            unmounted_dom: Cell::new(Some(virtual_dom)),
            float_all: false,
            show_devtools: false,
            tray_icon_show_window_on_click,
            cfg: Cell::new(Some(cfg)),
            shared: Rc::new(SharedContext {
                event_handlers: WindowEventHandlers::default(),
                pending_webviews: Default::default(),
                shortcut_manager: ShortcutRegistry::new(),
                proxy: event_loop.create_proxy(),
                target: event_loop.clone(),
                websocket: EditWebsocket::start(),
            }),
        };

        // Set the event converter
        dioxus_html::set_event_converter(Box::new(crate::events::SerializedHtmlEventConverter));

        // Wire up the global hotkey handler
        #[cfg(all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        ))]
        app.set_global_hotkey_handler();

        // Wire up the OHOS global hotkey handler
        #[cfg(target_env = "ohos")]
        app.set_ohos_global_hotkey_handler(app.shared.proxy.clone());

        // Wire up the menubar receiver - this way any component can key into the menubar actions
        #[cfg(all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        ))]
        app.set_menubar_receiver();

        // Wire up the tray icon receiver - this way any component can key into the menubar actions
        #[cfg(all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        ))]
        app.set_tray_icon_receiver();

        // Allow hotreloading to work - but only in debug mode
        #[cfg(all(feature = "devtools", debug_assertions))]
        app.connect_hotreload();

        #[cfg(debug_assertions)]
        #[cfg(all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        ))]
        app.connect_preserve_window_state_handler();

        // Make sure to disable DMA buffer rendering on Linux Wayland sessions
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        app.disable_dma_buf();

        (event_loop, app)
    }

    /// Applies an event to the shared handlers and resets the control flow to
    /// `ControlFlow::Wait`.
    ///
    /// The reset is intentional: on OHOS a failed root window creation sets
    /// `ControlFlow::Exit` during the `Init` start cause via
    /// `apply_root_window_failure`, and the OHOS event loop callback copies
    /// `app.control_flow` back to tao after every callback. Even though `tick`
    /// resets the flow to `Wait` for later events, `root_window_failed` makes
    /// any repeated `Init` call `next_root_window_init_action` and re-enter
    /// `Exit` without touching the consumed config.
    pub fn tick(&mut self, window_event: &Event<'_, UserWindowEvent>) {
        self.control_flow = ControlFlow::Wait;
        #[cfg(target_env = "ohos")]
        if let Event::Opened { urls } = window_event {
            if !urls.is_empty() {
                let parameters = crate::deep_link::take_want_parameters().unwrap_or_default();
                if let Some(event) =
                    crate::deep_link::DeepLinkEvent::from_runtime_urls(urls, parameters)
                {
                    if crate::deep_link::note_runtime_opened(&event) {
                        self.handle_ohos_deep_link(event);
                    }
                }
            }
        }
        self.shared
            .event_handlers
            .apply_event(window_event, &self.shared.target);
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    pub fn handle_global_hotkey(&self, event: global_hotkey::GlobalHotKeyEvent) {
        self.shared.shortcut_manager.call_handlers(event);
    }

    #[cfg(target_env = "ohos")]
    pub fn handle_ohos_hotkey(&self, event: crate::shortcut::GlobalHotKeyEvent) {
        self.shared.shortcut_manager.call_handlers(event);
    }

    #[cfg(target_env = "ohos")]
    pub fn handle_ohos_menu_event(&mut self, event: crate::menubar::MenuEvent) {
        match event {
            crate::menubar::MenuEvent::ItemClick { menu_id, .. } => match menu_id.as_str() {
                "dioxus-float-top" => {
                    for webview in self.webviews.values() {
                        webview
                            .desktop_context
                            .window
                            .set_always_on_top(self.float_all);
                    }
                    self.float_all = !self.float_all;
                }
                "dioxus-toggle-dev-tools" => {
                    self.show_devtools = !self.show_devtools;
                    for webview in self.webviews.values() {
                        let wv = &webview.desktop_context.webview;
                        if self.show_devtools {
                            wv.open_devtools();
                        } else {
                            wv.close_devtools();
                        }
                    }
                }
                _ => (),
            },
            crate::menubar::MenuEvent::WillOpen { window_id } => {
                tracing::debug!("OHOS menu will open for window {window_id}");
            }
        }
    }

    #[cfg(target_env = "ohos")]
    pub fn handle_ohos_tray_icon_event(&mut self, event: crate::trayicon::legacy::TrayIconEvent) {
        use crate::trayicon::legacy::{builtin_tray_click_action, TrayClickAction, TrayIconEvent};
        if let TrayIconEvent::Unknown(click_type) = &event {
            tracing::debug!("ignoring unknown OHOS status bar click type: {click_type}");
        }
        if let Some(TrayClickAction::ShowAll) =
            builtin_tray_click_action(event, self.tray_icon_show_window_on_click)
        {
            for webview in self.webviews.values() {
                if let Err(error) = webview.desktop_context.window.set_visible_checked(true) {
                    tracing::warn!("failed to show OHOS window from tray: {error}");
                }
                webview.desktop_context.window.set_focus();
            }
        }
    }

    #[cfg(target_env = "ohos")]
    pub fn handle_ohos_tray_menu_event(&mut self, event: crate::trayicon::legacy::TrayMenuEvent) {
        let _ = event;
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    pub fn handle_menu_event(&mut self, event: muda::MenuEvent) {
        match event.id().0.as_str() {
            "dioxus-float-top" => {
                for webview in self.webviews.values() {
                    webview
                        .desktop_context
                        .window
                        .set_always_on_top(self.float_all);
                }
                self.float_all = !self.float_all;
            }
            "dioxus-toggle-dev-tools" => {
                self.show_devtools = !self.show_devtools;
                for webview in self.webviews.values() {
                    let wv = &webview.desktop_context.webview;
                    if self.show_devtools {
                        wv.open_devtools();
                    } else {
                        wv.close_devtools();
                    }
                }
            }
            _ => (),
        }
    }
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    pub fn handle_tray_menu_event(&mut self, event: tray_icon::menu::MenuEvent) {
        _ = event;
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    pub fn handle_tray_icon_event(&mut self, event: tray_icon::TrayIconEvent) {
        if let tray_icon::TrayIconEvent::Click {
            id: _,
            position: _,
            rect: _,
            button,
            button_state: _,
        } = event
        {
            if button == tray_icon::MouseButton::Left && self.tray_icon_show_window_on_click {
                for webview in self.webviews.values() {
                    webview.desktop_context.window.set_visible(true);
                    webview.desktop_context.window.set_focus();
                }
            }
        }
    }

    #[cfg(all(feature = "devtools", debug_assertions))]
    pub fn connect_hotreload(&self) {
        let proxy = self.shared.proxy.clone();
        dioxus_devtools::connect(move |msg| {
            _ = proxy.send_event(UserWindowEvent::HotReloadEvent(msg));
        })
    }

    pub fn handle_new_window(&mut self) {
        for pending_webview in self.shared.pending_webviews.borrow_mut().drain(..) {
            #[cfg(not(target_env = "ohos"))]
            let window = pending_webview.create_window(&self.shared);

            #[cfg(target_env = "ohos")]
            let window = match pending_webview.try_create_window(&self.shared) {
                Ok(window) => window,
                Err(err) => {
                    tracing::error!("failed to create new window: {err}");
                    continue;
                }
            };

            let id = window.desktop_context.window.id();
            self.webviews.insert(id, window);
            _ = self.shared.proxy.send_event(UserWindowEvent::Poll(id));
        }
    }

    pub fn handle_close_requested(&mut self, id: WindowId) {
        let Some(window) = self.webviews.get(&id) else {
            // If the window is not found, we can just return
            return;
        };

        match window.desktop_context.close_behaviour.get() {
            // If the window is just set to hide when closed, we can just hide it
            WindowCloseBehaviour::WindowHides => {
                #[cfg(not(target_env = "ohos"))]
                window.desktop_context.window.set_visible(false);

                #[cfg(target_env = "ohos")]
                {
                    use crate::window_ops::{perform, WindowOp};

                    let tao_window = &window.desktop_context.window;
                    if let Err(error) = perform(tao_window, WindowOp::Hide) {
                        tracing::error!("failed to hide OHOS window on close request: {error}");
                    }
                }
            }

            // If the window is set to close, we can remove it from the list of webviews
            // If the app is set to exit when the last window closes, we should also exit the app
            WindowCloseBehaviour::WindowCloses => {
                #[cfg(all(debug_assertions, not(target_env = "ohos")))]
                self.persist_window_state();

                #[cfg(not(target_env = "ohos"))]
                {
                    self.webviews.remove(&id);

                    if self.exit_on_last_window_close && self.webviews.is_empty() {
                        self.control_flow = ControlFlow::Exit
                    }
                }

                #[cfg(target_env = "ohos")]
                {
                    use tao::platform::ohos::WindowExtOpenHarmony as _;

                    let is_main = crate::window_ops::is_main_window_id(
                        window.desktop_context.window.window_id(),
                    );
                    if !is_main {
                        window.desktop_context.window.close();
                    }
                    self.webviews.remove(&id);

                    if is_main {
                        self.control_flow = ControlFlow::ExitWithCode(0);
                    } else if self.exit_on_last_window_close && self.webviews.is_empty() {
                        self.control_flow = ControlFlow::ExitWithCode(0)
                    }
                }
            }
        };
    }

    pub fn window_destroyed(&mut self, id: WindowId) {
        self.webviews.remove(&id);

        if self.exit_on_last_window_close && self.webviews.is_empty() {
            #[cfg(target_env = "ohos")]
            {
                self.control_flow = ControlFlow::ExitWithCode(0);
            }
            #[cfg(not(target_env = "ohos"))]
            {
                self.control_flow = ControlFlow::Exit;
            }
        }
    }

    pub fn resize_window(&self, id: WindowId, size: PhysicalSize<u32>) {
        // TODO: the app layer should avoid directly manipulating the webview webview instance internals.
        // Window creation and modification is the responsibility of the webview instance so it makes sense to
        // encapsulate that there.
        if let Some(webview) = self.webviews.get(&id) {
            use wry::Rect;

            #[cfg(not(target_env = "ohos"))]
            {
                _ = webview.desktop_context.webview.set_bounds(Rect {
                    position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                    size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                        size.width,
                        size.height,
                    )),
                });
            }
            #[cfg(target_env = "ohos")]
            {
                if let Err(error) = webview.desktop_context.webview.set_bounds(Rect {
                    position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                    size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                        size.width,
                        size.height,
                    )),
                }) {
                    tracing::warn!("failed to resize window {id:?}: {error}");
                }
            }
        }
    }

    /// Handles the event loop's `Init` start cause by creating the root window.
    ///
    /// On OpenHarmony the root window creation is fallible. The
    /// `next_root_window_init_action` decision is taken before any `cfg` field
    /// is read: `Ignore` and `Exit` return without touching `cfg`, and `Create`
    /// reads the `cfg.window` fields only after the
    /// `let (Some(virtual_dom), Some(mut cfg))` binding. A `try_new` failure
    /// records `root_window_failed`, forces `ControlFlow::Exit` via
    /// `apply_root_window_failure`, logs the message and returns without
    /// inserting into `webviews`.
    ///
    /// Non-OHOS targets keep the fail-fast `WebviewInstance::new` path.
    pub fn handle_start_cause_init(&mut self) {
        let virtual_dom = self.unmounted_dom.take();
        let cfg = self.cfg.take();

        #[cfg(target_env = "ohos")]
        {
            match next_root_window_init_action(
                virtual_dom.is_some(),
                cfg.is_some(),
                self.root_window_failed,
            ) {
                RootWindowInitAction::Ignore => return,
                RootWindowInitAction::Exit => {
                    self.control_flow = ControlFlow::Exit;
                    return;
                }
                RootWindowInitAction::Create => {}
            }

            // Only after the `Create` decision are the `cfg.window` fields read.
            let (Some(virtual_dom), Some(mut cfg)) = (virtual_dom, cfg) else {
                return;
            };

            self.is_visible_before_start = cfg.window.window.visible;
            cfg.window = cfg.window.with_visible(false);
            let explicit_window_size = cfg.window.window.inner_size;
            let explicit_window_position = cfg.window.window.position;

            let mut webview =
                match WebviewInstance::try_new(cfg, virtual_dom, self.shared.clone(), true) {
                    Ok(webview) => webview,
                    Err(err) => {
                        self.root_window_failed = true;
                        let message = apply_root_window_failure(&mut self.control_flow, &err);
                        tracing::error!("{message}");
                        return;
                    }
                };

            // The root window is created hidden and made visible once the WebView
            // reports initialization, matching `is_visible_before_start`.
            webview.visibility_after_init = self.is_visible_before_start;

            // And then attempt to resume from state
            self.resume_from_state(&webview, explicit_window_size, explicit_window_position);

            let id = webview.desktop_context.window.id();
            self.webviews.insert(id, webview);

            // Deliver a startup deep-link event through the event loop so window
            // event handlers registered during the first render can observe it.
            if let Some(event) = crate::deep_link::take_pending_event() {
                self.handle_ohos_deep_link(event);
            }
        }

        #[cfg(not(target_env = "ohos"))]
        {
            // PANIC-SAFETY: the non-OHOS `Init` handler runs after `App::new`
            // has stored the VirtualDom and Config; missing inputs are a
            // fail-fast contract inherited from the previous implementation.
            let virtual_dom = virtual_dom.expect("Virtualdom should be set before initialization");
            #[allow(unused_mut)]
            let mut cfg = cfg.expect("Config should be set before initialization");

            self.is_visible_before_start = cfg.window.window.visible;
            #[cfg(not(target_os = "linux"))]
            {
                cfg.window = cfg.window.with_visible(false);
            }
            let explicit_window_size = cfg.window.window.inner_size;
            let explicit_window_position = cfg.window.window.position;

            let webview = WebviewInstance::new(cfg, virtual_dom, self.shared.clone());

            // And then attempt to resume from state
            self.resume_from_state(&webview, explicit_window_size, explicit_window_position);

            let id = webview.desktop_context.window.id();
            self.webviews.insert(id, webview);
        }
    }

    /// Forwards an OHOS deep-link event to the event loop for delivery to
    /// window event handlers.
    #[cfg(target_env = "ohos")]
    pub fn handle_ohos_deep_link(&mut self, event: crate::deep_link::DeepLinkEvent) {
        if self
            .shared
            .proxy
            .send_event(UserWindowEvent::OhosDeepLink(event))
            .is_err()
        {
            tracing::warn!("failed to deliver OHOS deep link event");
        }
    }

    pub fn handle_browser_open(&mut self, msg: IpcMessage) {
        if let Some(temp) = msg.params().as_object() {
            if temp.contains_key("href") {
                if let Some(href) = temp.get("href").and_then(|v| v.as_str()) {
                    #[cfg(not(target_env = "ohos"))]
                    {
                        if let Err(err) = webbrowser::open(href) {
                            tracing::error!("Failed to open URL: {}", err);
                        }
                    }
                    #[cfg(target_env = "ohos")]
                    {
                        if let Err(err) = crate::url::open_url_detached(href) {
                            tracing::error!("Failed to open URL: {}", err);
                        }
                    }
                }
            }
        }
    }

    /// The webview is finally loaded
    ///
    /// Let's rebuild it and then start polling it
    pub fn handle_initialize_msg(&mut self, id: WindowId) {
        #[cfg(not(target_env = "ohos"))]
        let view = self.webviews.get_mut(&id).unwrap();
        // On OHOS a SubWindow can be closed before its WebView reports
        // initialization; ignore the stale IPC instead of panicking.
        #[cfg(target_env = "ohos")]
        let Some(view) = self.webviews.get_mut(&id) else {
            tracing::debug!("ignoring initialize for closed OHOS window {id:?}");
            return;
        };

        view.edits
            .wry_queue
            .with_mutation_state_mut(|f| view.dom.rebuild(f));

        view.edits.wry_queue.send_edits();

        #[cfg(not(target_os = "linux"))]
        {
            view.desktop_context
                .window
                .set_visible(self.is_visible_before_start);
        }

        // On OHOS each window tracks its own initial visibility: the root
        // window follows `is_visible_before_start`, while a SubWindow created
        // with `visible = false` stays hidden.
        #[cfg(target_env = "ohos")]
        {
            view.desktop_context
                .window
                .set_visible(view.visibility_after_init);
        }

        _ = self.shared.proxy.send_event(UserWindowEvent::Poll(id));
    }

    pub fn handle_query_msg(&mut self, msg: IpcMessage, id: WindowId) {
        #[cfg(not(target_env = "ohos"))]
        {
            let Ok(result) = serde_json::from_value::<crate::query::QueryResult>(msg.params())
            else {
                return;
            };

            let Some(view) = self.webviews.get(&id) else {
                return;
            };

            view.desktop_context.query.send(result);
        }
        #[cfg(target_env = "ohos")]
        {
            let Some(view) = self.webviews.get(&id) else {
                return;
            };

            crate::query::handle_query_result(&view.desktop_context.query, msg.params());
        }
    }

    #[cfg(all(feature = "devtools", debug_assertions))]
    pub fn handle_hot_reload_msg(&mut self, msg: dioxus_devtools::DevserverMsg) {
        use std::time::Duration;

        use dioxus_devtools::DevserverMsg;

        // Amount of time that toats should be displayed.
        const TOAST_TIMEOUT: Duration = Duration::from_secs(2);
        const TOAST_TIMEOUT_LONG: Duration = Duration::from_secs(3600); // Duration::MAX is too long for JS.

        match msg {
            DevserverMsg::HotReload(hr_msg) => {
                #[cfg(not(target_env = "ohos"))]
                {
                    for webview in self.webviews.values_mut() {
                        {
                            // This is a place where wry says it's threadsafe but it's actually not.
                            // If we're patching the app, we want to make sure it's not going to progress in the interim.
                            #[cfg(target_os = "android")]
                            let _lock = crate::android_sync_lock::android_runtime_lock();
                            dioxus_devtools::apply_changes(&webview.dom, &hr_msg);
                        }

                        webview.poll_vdom();
                    }

                    if !hr_msg.assets.is_empty() {
                        for webview in self.webviews.values_mut() {
                            webview.kick_stylsheets();
                        }
                    }

                    if hr_msg.jump_table.is_some()
                        && hr_msg.for_build_id == Some(dioxus_cli_config::build_id())
                    {
                        self.send_toast_to_all(
                            "Hot-patch success!",
                            &format!("App successfully patched in {} ms", hr_msg.ms_elapsed),
                            "success",
                            TOAST_TIMEOUT,
                            false,
                        );
                    }
                }
                #[cfg(target_env = "ohos")]
                {
                    let has_jump_table = hr_msg.jump_table.is_some();
                    let mut apply_error: Option<String> = None;
                    for webview in self.webviews.values_mut() {
                        if let Err(err) = dioxus_devtools::try_apply_changes(&webview.dom, &hr_msg)
                        {
                            tracing::error!("Failed to apply hot-patch: {err}");
                            if apply_error.is_none() {
                                apply_error = Some(err.to_string());
                            }
                        }

                        webview.poll_vdom();
                    }

                    if !hr_msg.assets.is_empty() {
                        for webview in self.webviews.values_mut() {
                            webview.kick_stylsheets();
                        }
                    }

                    let build_id_matches =
                        hr_msg.for_build_id == Some(dioxus_cli_config::build_id());
                    let status =
                        crate::hot_reload::patch_status(has_jump_table, apply_error.as_deref());
                    if let Some(toast) = crate::hot_reload::patch_toast(&status, build_id_matches) {
                        let timeout = if matches!(status, crate::hot_reload::PatchStatus::Failed(_))
                        {
                            TOAST_TIMEOUT_LONG
                        } else {
                            TOAST_TIMEOUT
                        };
                        self.send_toast_to_all(
                            toast.title,
                            &toast.message,
                            toast.level,
                            timeout,
                            false,
                        );
                    }
                }
            }
            DevserverMsg::FullReloadCommand => {
                self.send_toast_to_all(
                    "Successfully rebuilt.",
                    "Your app was rebuilt successfully and without error.",
                    "success",
                    TOAST_TIMEOUT,
                    true,
                );
            }
            DevserverMsg::FullReloadStart => self.send_toast_to_all(
                "Your app is being rebuilt.",
                "A non-hot-reloadable change occurred and we must rebuild.",
                "info",
                TOAST_TIMEOUT_LONG,
                false,
            ),
            DevserverMsg::FullReloadFailed => self.send_toast_to_all(
                "Oops! The build failed.",
                "We tried to rebuild your app, but something went wrong.",
                "error",
                TOAST_TIMEOUT_LONG,
                false,
            ),
            DevserverMsg::HotPatchStart => self.send_toast_to_all(
                "Hot-patching app...",
                "Hot-patching modified Rust code.",
                "info",
                TOAST_TIMEOUT_LONG,
                false,
            ),
            DevserverMsg::Shutdown => {
                self.control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    }

    #[cfg(all(feature = "devtools", debug_assertions))]
    fn send_toast_to_all(
        &self,
        header_text: &str,
        message: &str,
        level: &str,
        duration: std::time::Duration,
        after_reload: bool,
    ) {
        for webview in self.webviews.values() {
            webview.show_toast(header_text, message, level, duration, after_reload);
        }
    }

    /// Poll the virtualdom until it's pending
    ///
    /// The waker we give it is connected to the event loop, so it will wake up the event loop when it's ready to be polled again
    ///
    /// All IO is done on the tokio runtime we started earlier
    pub fn poll_vdom(&mut self, id: WindowId) {
        let Some(view) = self.webviews.get_mut(&id) else {
            return;
        };

        view.poll_vdom();
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    fn set_global_hotkey_handler(&self) {
        let receiver = self.shared.proxy.clone();

        // The event loop becomes the hotkey receiver
        // This means we don't need to poll the receiver on every tick - we just get the events as they come in
        // This is a bit more efficient than the previous implementation, but if someone else sets a handler, the
        // receiver will become inert.
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(move |t| {
            // todo: should we unset the event handler when the app shuts down?
            _ = receiver.send_event(UserWindowEvent::GlobalHotKeyEvent(t));
        }));
    }

    #[cfg(target_env = "ohos")]
    fn set_ohos_global_hotkey_handler(&self, receiver: EventLoopProxy<UserWindowEvent>) {
        crate::shortcut::GlobalHotKeyEvent::set_event_handler(Some(Box::new(move |event| {
            if let Err(error) = receiver.send_event(UserWindowEvent::OhosHotKey(event)) {
                tracing::warn!("failed to deliver OHOS global hotkey event: {error}");
            }
        })));
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    fn set_menubar_receiver(&self) {
        let receiver = self.shared.proxy.clone();

        // The event loop becomes the menu receiver
        // This means we don't need to poll the receiver on every tick - we just get the events as they come in
        // This is a bit more efficient than the previous implementation, but if someone else sets a handler, the
        // receiver will become inert.
        muda::MenuEvent::set_event_handler(Some(move |t| {
            // todo: should we unset the event handler when the app shuts down?
            _ = receiver.send_event(UserWindowEvent::MudaMenuEvent(t));
        }));
    }

    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    fn set_tray_icon_receiver(&self) {
        let receiver = self.shared.proxy.clone();

        // The event loop becomes the menu receiver
        // This means we don't need to poll the receiver on every tick - we just get the events as they come in
        // This is a bit more efficient than the previous implementation, but if someone else sets a handler, the
        // receiver will become inert.
        tray_icon::TrayIconEvent::set_event_handler(Some(move |t| {
            // todo: should we unset the event handler when the app shuts down?
            _ = receiver.send_event(UserWindowEvent::TrayIconEvent(t));
        }));

        // for whatever reason they had to make it separate
        let receiver = self.shared.proxy.clone();
        tray_icon::menu::MenuEvent::set_event_handler(Some(move |t| {
            // todo: should we unset the event handler when the app shuts down?
            _ = receiver.send_event(UserWindowEvent::TrayMenuEvent(t));
        }));
    }

    /// Do our best to preserve state about the window when the event loop is destroyed
    ///
    /// This will attempt to save the window position, size, and monitor into the environment before
    /// closing. This way, when the app is restarted, it can attempt to restore the window to the same
    /// position and size it was in before, making a better DX.
    ///
    /// Disabled on OpenHarmony: window state persistence is not supported there,
    /// so this handler and `persist_window_state` are not compiled on that target.
    #[cfg(not(target_env = "ohos"))]
    pub(crate) fn handle_loop_destroyed(&self) {
        #[cfg(debug_assertions)]
        self.persist_window_state();
    }

    /// Saves window position/size/monitor for the next debug run.
    ///
    /// Disabled on OpenHarmony: `feature_support(StatePersistence)` reports
    /// `window state persistence is disabled on OHOS` because the platform
    /// window manager owns window geometry and restoration.
    #[cfg(all(debug_assertions, not(target_env = "ohos")))]
    fn persist_window_state(&self) {
        if let Some(webview) = self.webviews.values().next() {
            let window = &webview.desktop_context.window;

            let Some(monitor) = window.current_monitor() else {
                return;
            };

            let Ok(position) = window.outer_position() else {
                return;
            };
            let (x, y) = if cfg!(target_os = "macos") {
                let position = position.to_logical::<i32>(window.scale_factor());
                (position.x, position.y)
            } else {
                (position.x, position.y)
            };

            let (width, height) = if cfg!(target_os = "macos") {
                let size = window.outer_size();
                let size = size.to_logical::<u32>(window.scale_factor());
                // This is to work around a bug in how tao handles inner_size on macOS
                // We *want* to use inner_size, but that's currently broken, so we use outer_size instead and then an adjustment
                //
                // https://github.com/tauri-apps/tao/issues/889
                let adjustment = if window.is_decorated() { 28 } else { 0 };
                (size.width, size.height.saturating_sub(adjustment))
            } else {
                let size = window.inner_size();
                (size.width, size.height)
            };

            let Some(monitor_name) = monitor.name() else {
                return;
            };

            let state = PreservedWindowState {
                x,
                y,
                width: width.max(200),
                height: height.max(200),
                monitor: monitor_name.to_string(),
            };

            // Yes... I know... we're loading a file that might not be ours... but it's a debug feature
            if let Ok(state) = serde_json::to_string(&state) {
                _ = std::fs::write(restore_file(), state);
            }
        }
    }

    /// Restores a saved debug window state from disk when available.
    ///
    /// Disabled on OpenHarmony: window state persistence is disabled on OHOS
    /// (the system window manager owns geometry), so this returns early on
    /// that target.
    // Write this to the target dir so we can pick back up
    fn resume_from_state(
        &mut self,
        webview: &WebviewInstance,
        explicit_inner_size: Option<tao::dpi::Size>,
        explicit_window_position: Option<tao::dpi::Position>,
    ) {
        // We only want to do this on desktop
        if cfg!(target_os = "android") || cfg!(target_os = "ios") || cfg!(target_env = "ohos") {
            return;
        }

        // We only want to do this in debug mode
        if !cfg!(debug_assertions) {
            return;
        }

        if let Ok(state) = std::fs::read_to_string(restore_file()) {
            if let Ok(state) = serde_json::from_str::<PreservedWindowState>(&state) {
                let window = &webview.desktop_context.window;
                let position = (state.x, state.y);
                let size = (state.width, state.height);

                // Only set the outer position if it wasn't explicitly set
                if explicit_window_position.is_none() {
                    if cfg!(target_os = "macos") {
                        window.set_outer_position(tao::dpi::LogicalPosition::new(
                            position.0, position.1,
                        ));
                    } else {
                        window.set_outer_position(tao::dpi::PhysicalPosition::new(
                            position.0, position.1,
                        ));
                    }
                }

                // Only set the inner size if it wasn't explicitly set
                if explicit_inner_size.is_none() {
                    if cfg!(target_os = "macos") {
                        window.set_inner_size(tao::dpi::LogicalSize::new(size.0, size.1));
                    } else {
                        window.set_inner_size(tao::dpi::PhysicalSize::new(size.0, size.1));
                    }
                }
            }
        }
    }

    /// Wire up a receiver to sigkill that lets us preserve the window state
    /// Whenever sigkill is sent, we shut down the app and save the window state
    /// OHOS launch has no signal-hook dependency, so the desktop preserve-state
    /// trap is skipped on that target.
    #[cfg(all(
        debug_assertions,
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    fn connect_preserve_window_state_handler(&self) {
        // TODO: make this work on windows
        #[cfg(unix)]
        {
            // Wire up the trap
            let target = self.shared.proxy.clone();
            std::thread::spawn(move || {
                use signal_hook::consts::{SIGINT, SIGTERM};
                let sigkill = signal_hook::iterator::Signals::new([SIGTERM, SIGINT]);
                if let Ok(mut sigkill) = sigkill {
                    for _ in sigkill.forever() {
                        if target.send_event(UserWindowEvent::Shutdown).is_err() {
                            std::process::exit(0);
                        }

                        // give it a moment for the event to be processed
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            });
        }
    }

    /// Disable DMA buffer rendering on Linux Wayland sessions to avoid bugs with WebKitGTK
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    fn disable_dma_buf(&self) {
        if self.disable_dma_buf_on_wayland {
            static INIT: std::sync::Once = std::sync::Once::new();
            INIT.call_once(|| {
                if std::path::Path::new("/dev/dri").exists()
                    && std::env::var("XDG_SESSION_TYPE").unwrap_or_default() == "wayland"
                {
                    // Gnome Webkit is currently buggy under Wayland and KDE, so we will run it with XWayland mode.
                    // See: https://github.com/DioxusLabs/dioxus/issues/3667
                    unsafe {
                        // Disable explicit sync for NVIDIA drivers on Linux when using Way
                        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
                    }
                }
                unsafe {
                    std::env::set_var("GDK_BACKEND", "x11");
                }
            });
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PreservedWindowState {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    monitor: String,
}

/// Formats the error logged when the OHOS root window cannot be created.
#[cfg(any(target_env = "ohos", test))]
fn root_window_error_message(err: &str) -> String {
    format!("failed to create the root window: {err}")
}

/// The decision for handling an `Init` start cause when creating the root window.
#[cfg(any(target_env = "ohos", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RootWindowInitAction {
    /// Both the virtual DOM and config are present; create the root window.
    Create,
    /// Inputs are missing and no failure was recorded; ignore the `Init`.
    Ignore,
    /// A previous root window creation failed; keep the event loop exiting.
    Exit,
}

/// Decides how an `Init` start cause should handle the root window.
///
/// A recorded failure always wins, so a repeated `Init` after a failed
/// creation exits again without touching the already-consumed `cfg`.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn next_root_window_init_action(
    has_dom: bool,
    has_cfg: bool,
    root_window_failed: bool,
) -> RootWindowInitAction {
    if root_window_failed {
        RootWindowInitAction::Exit
    } else if has_dom && has_cfg {
        RootWindowInitAction::Create
    } else {
        RootWindowInitAction::Ignore
    }
}

/// Forces the event loop to exit and formats the root window failure message.
///
/// Idempotent: when the control flow is already `Exit` it stays `Exit` and the
/// same message is returned.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn apply_root_window_failure(control_flow: &mut ControlFlow, err: &str) -> String {
    *control_flow = ControlFlow::Exit;
    root_window_error_message(err)
}

/// Return the location of a tempfile with our window state in it such that we can restore it later
fn restore_file() -> std::path::PathBuf {
    let dir = dioxus_cli_config::session_cache_dir().unwrap_or_else(std::env::temp_dir);
    dir.join("window-state.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for `root_window_error_message`.
    /// # Brief: the root window failure message prefixes the underlying error and
    /// the OHOS-only `WebviewInstance::new` fallback stays gated to non-OHOS targets.
    #[test]
    fn ut_root_window_error_message() {
        assert_eq!(
            root_window_error_message("boom"),
            "failed to create the root window: boom"
        );
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let new_idx = production
            .find("let webview = WebviewInstance::new(")
            .unwrap();
        let gate_idx = production[..new_idx]
            .rfind("#[cfg(not(target_env = \"ohos\"))]")
            .unwrap();
        let between = &production[gate_idx..new_idx];
        assert!(
            !between.contains("#[cfg(target_env = \"ohos\")]"),
            "WebviewInstance::new must stay inside the non-OHOS branch: {between}"
        );
    }

    /// UT for `next_root_window_init_action` full truth table.
    /// # Brief: failure wins over everything, Create only when both inputs exist, else Ignore.
    #[test]
    fn ut_next_root_window_init_action_matrix() {
        let cases = [
            ((false, false, false), RootWindowInitAction::Ignore),
            ((false, true, false), RootWindowInitAction::Ignore),
            ((true, false, false), RootWindowInitAction::Ignore),
            ((true, true, false), RootWindowInitAction::Create),
            ((false, false, true), RootWindowInitAction::Exit),
            ((false, true, true), RootWindowInitAction::Exit),
            ((true, false, true), RootWindowInitAction::Exit),
            ((true, true, true), RootWindowInitAction::Exit),
        ];
        for ((has_dom, has_cfg, failed), expected) in cases {
            assert_eq!(
                next_root_window_init_action(has_dom, has_cfg, failed),
                expected,
                "has_dom={has_dom} has_cfg={has_cfg} failed={failed}"
            );
        }
    }

    /// UT for `apply_root_window_failure`.
    /// # Brief: failure forces `ControlFlow::Exit` and formats the error, idempotently.
    #[test]
    fn ut_apply_root_window_failure_sets_exit_and_message() {
        let mut flow = ControlFlow::Wait;
        assert_eq!(
            apply_root_window_failure(&mut flow, "boom"),
            "failed to create the root window: boom"
        );
        assert!(matches!(flow, ControlFlow::Exit));

        assert_eq!(
            apply_root_window_failure(&mut flow, "boom"),
            "failed to create the root window: boom"
        );
        assert!(matches!(flow, ControlFlow::Exit));
    }

    /// Source assertion for the root window failure wiring and cfg read ordering.
    /// # Brief: decision happens before any cfg read, cfg fields are read only after the
    /// `Create` binding, the failure branch exits without inserting a webview, and the
    /// OHOS event loop propagates `app.control_flow`.
    #[test]
    fn ut_root_window_failure_path_source() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let start = production.find("pub fn handle_start_cause_init").unwrap();
        let end = production[start..]
            .find("pub fn handle_ohos_deep_link")
            .unwrap()
            + start;
        let body = &production[start..end];

        let decision = body.find("next_root_window_init_action(").unwrap();
        let binding = body.find("let (Some(virtual_dom), Some(mut cfg))").unwrap();
        let visible = body.find("self.is_visible_before_start =").unwrap();
        let with_visible = body.find("with_visible(false)").unwrap();
        let explicit_size = body.find("explicit_window_size =").unwrap();
        let explicit_position = body.find("explicit_window_position =").unwrap();
        assert!(
            decision < binding
                && binding < visible
                && visible < with_visible
                && with_visible < explicit_size
                && explicit_size < explicit_position,
            "decision={decision} binding={binding} visible={visible} with_visible={with_visible} size={explicit_size} position={explicit_position}"
        );

        let error_start = body.find("Err(err) =>").unwrap();
        let error_end = body[error_start..].find("return;").unwrap() + error_start;
        let error_branch = &body[error_start..error_end];
        assert!(error_branch.contains("root_window_failed = true"));
        assert!(error_branch.contains("apply_root_window_failure"));
        assert!(error_branch.contains("tracing::error!"));
        assert!(!error_branch.contains("webviews.insert"));

        assert!(body.contains("self.webviews.insert(id, webview)"));
        assert!(body.contains("WebviewInstance::new"));
        let launch = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(launch.contains("*control_flow = app.control_flow"));
    }

    /// Source assertion for the removed persistence helper.
    /// # Brief: `persist_window_state_enabled` is gone and `handle_loop_destroyed`
    /// calls `persist_window_state` directly behind the debug/non-OHOS cfg.
    #[test]
    fn ut_persist_window_state_helper_removed_source() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("persist_window_state_enabled"));
        let start = production
            .find("pub(crate) fn handle_loop_destroyed")
            .unwrap();
        let end = production[start..].find("fn persist_window_state").unwrap() + start;
        let body = &production[start..end];
        assert!(body.contains("self.persist_window_state()"));
        assert!(!body.contains("persist_window_state_enabled"));
        assert!(production.contains("#[cfg(all(debug_assertions, not(target_env = \"ohos\")))]"));
    }

    /// Source assertion for OHOS main-window `WindowHides` routing.
    /// # Brief: both UIAbility and SubWindow hide requests call
    /// `perform(tao_window, WindowOp::Hide)` and log errors at error level.
    #[test]
    fn app_main_window_hides_uses_perform() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let start = production.find("pub fn handle_close_requested").unwrap();
        let end = production.find("pub fn window_destroyed").unwrap() + start;
        let body = &production[start..end];
        assert!(body.contains("perform(tao_window, WindowOp::Hide)"));
        assert!(body.contains("tracing::error!"));
        assert!(!body.contains("WindowHides is not supported for the main UIAbility window"));
    }

    /// Source assertion for OHOS main-window `WindowCloses` routing.
    /// # Brief: the main window never calls `window.close()`; it sets
    /// `ControlFlow::ExitWithCode(0)`. Sub-windows keep `window.close()`.
    #[test]
    fn app_main_window_closes_sets_exit_with_code() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let start = production.find("pub fn handle_close_requested").unwrap();
        let end = production.find("pub fn window_destroyed").unwrap() + start;
        let body = &production[start..end];
        assert!(body.contains("ControlFlow::ExitWithCode(0)"));
        let guard = body.find("if !is_main {").unwrap();
        let close_call = body[guard..]
            .find("window.desktop_context.window.close();")
            .unwrap()
            + guard;
        assert!(close_call > guard);
        let window_destroyed_start = production.find("pub fn window_destroyed").unwrap();
        let window_destroyed_end = production[window_destroyed_start..]
            .find("pub fn resize_window")
            .unwrap()
            + window_destroyed_start;
        let destroyed = &production[window_destroyed_start..window_destroyed_end];
        assert!(destroyed.contains("ControlFlow::ExitWithCode(0)"));
    }

    /// Source assertion that OHOS window errors are logged instead of dropped.
    #[test]
    fn app_errors_not_swallowed_source() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        assert!(production.contains("_ = webview.desktop_context.webview.set_bounds("));
        assert!(production.contains("tracing::warn!(\"failed to resize window {id:?}: {error}\")"));
        assert!(!production.contains("_ = receiver.send_event(UserWindowEvent::OhosHotKey(event))"));
        let resize_start = production.find("pub fn resize_window").unwrap();
        let resize_end = production[resize_start..]
            .find("pub fn handle_start_cause_init")
            .unwrap()
            + resize_start;
        assert!(production[resize_start..resize_end].contains("tracing::warn!"));
        let hotkey_start = production
            .find("fn set_ohos_global_hotkey_handler")
            .unwrap();
        let hotkey_end = production[hotkey_start..]
            .find("fn set_menubar_receiver")
            .unwrap()
            + hotkey_start;
        assert!(production[hotkey_start..hotkey_end].contains("tracing::warn!"));
        let tray_start = production
            .find("pub fn handle_ohos_tray_icon_event")
            .unwrap();
        let tray_end = production[tray_start..]
            .find("pub fn handle_ohos_tray_menu_event")
            .unwrap()
            + tray_start;
        let tray = &production[tray_start..tray_end];
        assert!(tray.contains("set_visible_checked(true)"));
        assert!(tray.contains("tracing::warn!"));
    }

    /// Source assertion for OHOS state persistence documentation and cfg isolation.
    #[test]
    fn app_state_persistence_ohos_documented_source() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let persist_start = production.find("fn persist_window_state").unwrap();
        let before = &production[persist_start.saturating_sub(160)..persist_start];
        assert!(before.contains("not(target_env = \"ohos\")"));
        let persist_end = production[persist_start..]
            .find("fn resume_from_state")
            .unwrap()
            + persist_start;
        let persist = &production[persist_start..persist_end];
        assert!(persist.contains("OHOS"));
        assert!(persist.contains("disabled"));
        let resume_start = production
            .find("/// Restores a saved debug window state")
            .unwrap();
        let resume_end = production[resume_start..]
            .find("fn set_sigkill_handler")
            .map(|offset| resume_start + offset)
            .unwrap_or(production.len());
        let resume = &production[resume_start..resume_end];
        assert!(resume.contains("OHOS"));
        assert!(resume.contains("disabled"));
    }

    /// Source assertion for OHOS runtime deep-link handling in `App::tick`.
    /// # Brief: `tick` matches tao `Event::Opened { urls }`, ignores empty URLs,
    /// builds a `DeepLinkEvent` from runtime URLs and want parameters, dedupes via
    /// `note_runtime_opened`, and forwards to `handle_ohos_deep_link` (warn on failure).
    #[test]
    fn app_tick_handles_opened_source() {
        let production = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        let start = production.find("pub fn tick").unwrap();
        let end = production[start..]
            .find("pub fn handle_global_hotkey")
            .unwrap()
            + start;
        let body = &production[start..end];
        assert!(body.contains("Event::Opened { urls }"), "body: {body}");
        assert!(body.contains("!urls.is_empty()"));
        assert!(body.contains("take_want_parameters()"));
        assert!(body.contains("unwrap_or_default()"));
        assert!(body.contains("DeepLinkEvent::from_runtime_urls"));
        assert!(body.contains("note_runtime_opened"));
        assert!(body.contains("handle_ohos_deep_link"));

        let handler_start = production.find("pub fn handle_ohos_deep_link").unwrap();
        let handler_end = production[handler_start..]
            .find("pub fn handle_browser_open")
            .unwrap()
            + handler_start;
        let handler = &production[handler_start..handler_end];
        assert!(handler.contains("send_event(UserWindowEvent::OhosDeepLink(event))"));
        assert!(handler.contains("tracing::warn!"));
    }
}
