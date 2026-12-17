use crate::Config;
use crate::{
    app::App,
    ipc::{IpcMethod, UserWindowEvent},
};
use dioxus_core::*;
use dioxus_document::eval;
use openharmony_ability::OpenHarmonyApp;
use std::any::Any;
use tao::event::{Event, StartCause, WindowEvent};

/// Shared ability handle, set once by [`setup_ohos_runtime`]. Capability
/// modules (files, clipboard, url, deep-link, autostart, permission) use it to
/// reach the registered bridge plugins.
static OHOS_APP: std::sync::OnceLock<OpenHarmonyApp> = std::sync::OnceLock::new();

/// Returns the ability handle after [`setup_ohos_runtime`] has run.
pub(crate) fn ohos_app() -> Option<&'static OpenHarmonyApp> {
    OHOS_APP.get()
}

fn load_debug_env_file() {
    if !cfg!(debug_assertions) {
        return;
    }

    let Some(session_dir) = dioxus_cli_config::session_cache_dir() else {
        return;
    };

    let env_file = session_dir.join(".env");
    let env_contents = match std::fs::read_to_string(env_file) {
        std::result::Result::Ok(contents) => contents,
        Err(_) => return,
    };

    for entry in env_contents.lines() {
        if let Some((key, value)) = entry.trim().split_once('=') {
            unsafe { std::env::set_var(key, value) };
        }
    }
}

/// Registers the bridge plugins the runtime layer owns and installs the rawfile
/// asset reader. Must run on the NAPI main thread before the event loop starts.
#[cfg(target_env = "ohos")]
fn setup_ohos_runtime(desktop_config: &Config) {
    use openharmony_ability_plugin_resource::{ResourceBridgePlugin, ResourceExt};
    use tao::platform::ohos::EventLoopExtOpenHarmony;

    let Some(event_loop) = desktop_config.event_loop.as_ref() else {
        return;
    };
    let ohos_app = event_loop.openharmony_app().clone();

    // Capability modules (files, clipboard, url, deep-link, autostart,
    // permission) resolve the shared handle from here.
    let _ = OHOS_APP.set(ohos_app.clone());

    // wry stores the app handle for main-thread detection and sandbox paths.
    wry::set_ohos_app(ohos_app.clone());

    // `WebviewClient::create` routes through this plugin; without it, webview
    // creation fails with "not installed for '<module>'".
    if matches!(
        ohos_app.registered_plugin::<wry::WebviewBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app.register_plugin(wry::WebviewBridgePlugin::new()) {
            tracing::error!("failed to register the OHOS webview bridge plugin: {err}");
        }
    }

    // tao routes OHOS window operations through this plugin; the ArkTS
    // counterpart (`WindowPlugin`) is in the EntryAbility template.
    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_window::WindowBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_window::WindowBridgePlugin)
        {
            tracing::error!("failed to register the OHOS window bridge plugin: {err}");
        }
    }

    // tao's exit chain and lifecycle events route through this plugin.
    if matches!(
        ohos_app
            .registered_plugin::<openharmony_ability_plugin_app_control::AppControlBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app
            .register_plugin(openharmony_ability_plugin_app_control::AppControlBridgePlugin::new())
        {
            tracing::error!("failed to register the OHOS app-control bridge plugin: {err}");
        }
    }

    // Serves bundled rawfile assets (`rawfile/assets/...`) at runtime.
    if matches!(
        ohos_app.registered_plugin::<ResourceBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app.register_plugin(ResourceBridgePlugin::new()) {
            tracing::error!("failed to register the OHOS resource bridge plugin: {err}");
        }
    }

    // System notifications (`crate::notification`); the ArkTS counterpart
    // (`NotificationPlugin`) is in the EntryAbility template.
    if matches!(
        ohos_app
            .registered_plugin::<openharmony_ability_plugin_notification::NotificationBridgePlugin>(
            ),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app
            .register_plugin(openharmony_ability_plugin_notification::NotificationBridgePlugin)
        {
            tracing::error!("failed to register the OHOS notification bridge plugin: {err}");
        }
    }

    // P4 capability plugins. Each ArkTS factory lives in the EntryAbility
    // template; the Rust bridge must be present for the corresponding module
    // (files, clipboard, url, deep-link, autostart, permission).
    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_files::FilesBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_files::FilesBridgePlugin)
        {
            tracing::error!("failed to register the OHOS files bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_clipboard::ClipboardBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_clipboard::ClipboardBridgePlugin)
        {
            tracing::error!("failed to register the OHOS clipboard bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_url::UrlBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app.register_plugin(openharmony_ability_plugin_url::UrlBridgePlugin)
        {
            tracing::error!("failed to register the OHOS url bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_deep_link::DeepLinkBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_deep_link::DeepLinkBridgePlugin)
        {
            tracing::error!("failed to register the OHOS deep-link bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_autostart::AutostartBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_autostart::AutostartBridgePlugin)
        {
            tracing::error!("failed to register the OHOS autostart bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app
            .registered_plugin::<openharmony_ability_plugin_permission::PermissionBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_permission::PermissionBridgePlugin)
        {
            tracing::error!("failed to register the OHOS permission bridge plugin: {err}");
        }
    }

    // P5 capability plugins. The menu bridge is registered before the status
    // bar bridge; both ArkTS factories live in the EntryAbility template.
    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_menu::MenuBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) =
            ohos_app.register_plugin(openharmony_ability_plugin_menu::MenuBridgePlugin::new())
        {
            tracing::error!("failed to register the OHOS menu bridge plugin: {err}");
        }
    }

    if matches!(
        ohos_app.registered_plugin::<openharmony_ability_plugin_statusbar::StatusBarBridgePlugin>(),
        std::result::Result::Ok(None)
    ) {
        if let Err(err) = ohos_app
            .register_plugin(openharmony_ability_plugin_statusbar::StatusBarBridgePlugin::new())
        {
            tracing::error!("failed to register the OHOS status bar bridge plugin: {err}");
        }
    }

    // Menu and status bar clients resolve the shared bridge plugins above and
    // forward native events to the event loop. Failures are logged so the app
    // still starts.
    let proxy = event_loop.create_proxy();
    crate::menubar::init(&ohos_app, proxy.clone());
    crate::trayicon::init(&ohos_app, proxy);

    #[cfg(target_env = "ohos")]
    crate::notification::init(&ohos_app);
    dioxus_asset_resolver::native::set_ohos_resource_manager_provider(Box::new(move || {
        ohos_app.resource_manager()
    }));
}

/// Launch the WebView and run the event loop, with configuration and root props.
///
/// This will block the main thread, and *must* be spawned on the main thread. This function does not assume any runtime
/// and is equivalent to calling launch_with_props with the tokio feature disabled.
pub fn launch_virtual_dom_blocking(virtual_dom: VirtualDom, mut desktop_config: Config) -> () {
    load_debug_env_file();

    #[cfg(target_env = "ohos")]
    setup_ohos_runtime(&desktop_config);

    let mut custom_event_handler = desktop_config.custom_event_handler.take();
    let (event_loop, app) = App::new(desktop_config, virtual_dom);
    let app = Box::leak(Box::new(app));

    event_loop.run(move |window_event, event_loop, control_flow| {
        // Set the control flow and check if any events need to be handled in the app itself
        app.tick(&window_event);

        if let Some(ref mut f) = custom_event_handler {
            f(&window_event, event_loop)
        }

        match window_event {
            Event::NewEvents(StartCause::Init) => app.handle_start_cause_init(),
            Event::WindowEvent {
                event, window_id, ..
            } => match event {
                WindowEvent::CloseRequested => app.handle_close_requested(window_id),
                WindowEvent::Destroyed { .. } => app.window_destroyed(window_id),
                WindowEvent::Resized(new_size) => app.resize_window(window_id, new_size),
                _ => {}
            },

            Event::UserEvent(event) => match event {
                UserWindowEvent::Poll(id) => app.poll_vdom(id),
                UserWindowEvent::NewWindow => app.handle_new_window(),
                UserWindowEvent::CloseWindow(id) => app.handle_close_requested(id),
                UserWindowEvent::Shutdown => app.control_flow = tao::event_loop::ControlFlow::Exit,

                #[cfg(all(
                    any(target_os = "windows", target_os = "linux", target_os = "macos"),
                    not(target_env = "ohos")
                ))]
                UserWindowEvent::GlobalHotKeyEvent(evnt) => app.handle_global_hotkey(evnt),

                #[cfg(all(
                    any(target_os = "windows", target_os = "linux", target_os = "macos"),
                    not(target_env = "ohos")
                ))]
                UserWindowEvent::MudaMenuEvent(evnt) => app.handle_menu_event(evnt),

                #[cfg(all(
                    any(target_os = "windows", target_os = "linux", target_os = "macos"),
                    not(target_env = "ohos")
                ))]
                UserWindowEvent::TrayMenuEvent(evnt) => app.handle_tray_menu_event(evnt),

                #[cfg(all(
                    any(target_os = "windows", target_os = "linux", target_os = "macos"),
                    not(target_env = "ohos")
                ))]
                UserWindowEvent::TrayIconEvent(evnt) => app.handle_tray_icon_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosMenuEvent(evnt) => app.handle_ohos_menu_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosTrayIconEvent(evnt) => app.handle_ohos_tray_icon_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosTrayMenuEvent(evnt) => app.handle_ohos_tray_menu_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosHotKey(evnt) => app.handle_ohos_hotkey(evnt),

                #[cfg(all(feature = "devtools", debug_assertions))]
                UserWindowEvent::HotReloadEvent(msg) => app.handle_hot_reload_msg(msg),

                // Windows-only drag-n-drop fix events. We need to call the interpreter drag-n-drop code.
                UserWindowEvent::WindowsDragDrop(id) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            eval("window.interpreter.handleWindowsDragDrop();");
                        });
                    }
                }
                UserWindowEvent::WindowsDragLeave(id) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            eval("window.interpreter.handleWindowsDragLeave();");
                        });
                    }
                }
                UserWindowEvent::WindowsDragOver(id, x_pos, y_pos) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            let e = eval(
                                r#"
                                    const xPos = await dioxus.recv();
                                    const yPos = await dioxus.recv();
                                    window.interpreter.handleWindowsDragOver(xPos, yPos)
                                    "#,
                            );

                            _ = e.send(x_pos);
                            _ = e.send(y_pos);
                        });
                    }
                }

                UserWindowEvent::Ipc { id, msg } => match msg.method() {
                    IpcMethod::Initialize => app.handle_initialize_msg(id),
                    IpcMethod::UserEvent => {}
                    IpcMethod::Query => app.handle_query_msg(msg, id),
                    IpcMethod::BrowserOpen => app.handle_browser_open(msg),
                    IpcMethod::Other(_) => {}
                },
            },
            _ => {}
        }

        *control_flow = app.control_flow;
    })
}

/// Launches the WebView and runs the event loop, with configuration and root props.
pub fn launch_virtual_dom(virtual_dom: VirtualDom, desktop_config: Config) -> () {
    {
        launch_virtual_dom_blocking(virtual_dom, desktop_config);
    }
}

/// Launches the WebView and runs the event loop, with configuration and root props.
pub fn launch(
    root: fn() -> Element,
    contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>,
    platform_config: Vec<Box<dyn Any>>,
) -> () {
    let mut virtual_dom = VirtualDom::new(root);

    for context in contexts {
        virtual_dom.insert_any_root_context(context());
    }

    let platform_config = *platform_config
        .into_iter()
        .find_map(|cfg| cfg.downcast::<Config>().ok())
        .unwrap_or_default();

    launch_virtual_dom(virtual_dom, platform_config)
}
