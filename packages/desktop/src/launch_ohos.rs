use crate::muda;
use crate::ohos_boot::{
    parse_env_file, parse_env_file_error, probe_failure_message, read_env_file,
    register_failure_message, runtime_init_failure_message,
};
use crate::trayicon::tray_icon;
use crate::util::{classify_plugin_probe, PluginProbe, RefreshableSlot};
use crate::Config;
use crate::{
    app::App,
    ipc::{IpcMethod, UserWindowEvent},
};
use dioxus_core::{Element, VirtualDom};
use openharmony_ability::OpenHarmonyApp;
use std::any::Any;
use std::sync::Mutex;
use tao::event::{Event, StartCause, WindowEvent};

/// Shared ability handle, refreshed by every [`setup_ohos_runtime`] call.
/// Capability modules (files, clipboard, url, deep-link, autostart, permission)
/// use it to reach the registered bridge plugins.
static OHOS_APP: RefreshableSlot<OpenHarmonyApp> = RefreshableSlot::new();

/// Command line arguments decoded from the startup `dioxus.args` want
/// parameter, captured before the root window is created.
static WANT_ARGS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Returns a copy of the command line arguments captured at startup.
pub fn want_args() -> Vec<String> {
    WANT_ARGS
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone()
}

/// Returns a clone of the current ability handle after [`setup_ohos_runtime`]
/// has run.
pub(crate) fn ohos_app() -> Option<OpenHarmonyApp> {
    OHOS_APP.get_cloned()
}

fn load_debug_env_file() {
    if !cfg!(debug_assertions) {
        return;
    }

    let Some(session_dir) = dioxus_cli_config::session_cache_dir() else {
        tracing::debug!("debug .env skipped: session cache directory is unavailable");
        return;
    };

    let env_file = session_dir.join(".env");
    let env_contents = match read_env_file(&env_file) {
        Ok(Some(contents)) => contents,
        Ok(None) => return,
        Err(err) => {
            tracing::warn!("{err}");
            return;
        }
    };

    let entries = match parse_env_file(&env_contents) {
        Ok(entries) => entries,
        Err(err) => {
            tracing::warn!("{}", parse_env_file_error(&env_file, &err));
            return;
        }
    };

    for (key, value) in entries {
        // SAFETY: startup runs on the single NAPI main thread before any app
        // threads or windows are created, so no other thread reads the
        // environment while these variables are set.
        unsafe { std::env::set_var(key, value) };
    }
}

/// Registers a bridge plugin unless the app already has it registered.
///
/// Returns `Err` with a plugin-labelled message when registration or probing
/// fails, so [`setup_ohos_runtime`] can abort startup before any window exists.
macro_rules! ensure_bridge_plugin {
    ($app:expr, $plugin_ty:ty, $factory:expr, $label:expr) => {{
        let probe = $app.registered_plugin::<$plugin_ty>();
        let probe_error = probe.as_ref().err().map(|err| err.to_string());
        match classify_plugin_probe(probe) {
            PluginProbe::Registered => Ok(()),
            PluginProbe::Unregistered => $app
                .register_plugin($factory)
                .map_err(|err| register_failure_message($label, err)),
            PluginProbe::ProbeFailed => Err(probe_failure_message(
                $label,
                &probe_error.unwrap_or_default(),
            )),
        }
    }};
}

/// Registers the bridge plugins the runtime layer owns and installs the rawfile
/// asset reader. Must run on the NAPI main thread before the event loop starts.
///
/// When the caller did not supply an event loop, one is built from the current
/// Ability session (see [`crate::util::RefreshableSlot`]) and stored back into
/// `desktop_config` so the launch path uses it. Repeated calls refresh the
/// process-global handles instead of keeping stale ones.
///
/// Any plugin registration, client initialization or event-thread failure is
/// returned as a plugin-labelled error so the launch path can stop before
/// creating a root window.
#[cfg(target_env = "ohos")]
fn setup_ohos_runtime(desktop_config: &mut Config) -> Result<(), String> {
    use openharmony_ability_plugin_resource::{ResourceBridgePlugin, ResourceExt};
    use tao::event_loop::EventLoopBuilder;
    use tao::platform::ohos::EventLoopExtOpenHarmony;

    let event_loop = match desktop_config.event_loop.take() {
        Some(event_loop) => event_loop,
        None => EventLoopBuilder::<UserWindowEvent>::with_user_event().build(),
    };
    let ohos_app = event_loop.openharmony_app().clone();

    // Capability modules (files, clipboard, url, deep-link, autostart,
    // permission) resolve the shared handle from here. Replacing the slot keeps
    // a re-created Ability session visible to every caller.
    OHOS_APP.replace(ohos_app.clone());

    // wry stores the app handle for main-thread detection and sandbox paths.
    wry::set_ohos_app(ohos_app.clone());

    // `WebviewClient::create` routes through this plugin; without it, webview
    // creation fails with "not installed for '<module>'".
    ensure_bridge_plugin!(
        ohos_app,
        wry::WebviewBridgePlugin,
        wry::WebviewBridgePlugin::new(),
        "webview"
    )?;

    // tao routes OHOS window operations through this plugin; the ArkTS
    // counterpart (`WindowPlugin`) is in the EntryAbility template.
    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_window::WindowBridgePlugin,
        openharmony_ability_plugin_window::WindowBridgePlugin,
        "window"
    )?;

    // tao's exit chain and lifecycle events route through this plugin.
    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_app_control::AppControlBridgePlugin,
        openharmony_ability_plugin_app_control::AppControlBridgePlugin::new(),
        "app-control"
    )?;

    // Serves bundled rawfile assets (`rawfile/assets/...`) at runtime.
    ensure_bridge_plugin!(
        ohos_app,
        ResourceBridgePlugin,
        ResourceBridgePlugin::new(),
        "resource"
    )?;

    // System notifications (`crate::notification`); the ArkTS counterpart
    // (`NotificationPlugin`) is in the EntryAbility template.
    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_notification::NotificationBridgePlugin,
        openharmony_ability_plugin_notification::NotificationBridgePlugin,
        "notification"
    )?;

    // P4 capability plugins. Each ArkTS factory lives in the EntryAbility
    // template; the Rust bridge must be present for the corresponding module
    // (files, clipboard, url, deep-link, autostart, permission).
    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_files::FilesBridgePlugin,
        openharmony_ability_plugin_files::FilesBridgePlugin,
        "files"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_clipboard::ClipboardBridgePlugin,
        openharmony_ability_plugin_clipboard::ClipboardBridgePlugin,
        "clipboard"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_url::UrlBridgePlugin,
        openharmony_ability_plugin_url::UrlBridgePlugin,
        "url"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_deep_link::DeepLinkBridgePlugin,
        openharmony_ability_plugin_deep_link::DeepLinkBridgePlugin,
        "deep-link"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_autostart::AutostartBridgePlugin,
        openharmony_ability_plugin_autostart::AutostartBridgePlugin,
        "autostart"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_permission::PermissionBridgePlugin,
        openharmony_ability_plugin_permission::PermissionBridgePlugin,
        "permission"
    )?;

    // P5 capability plugins. The menu bridge is registered before the status
    // bar bridge; both ArkTS factories live in the EntryAbility template.
    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_menu::MenuBridgePlugin,
        openharmony_ability_plugin_menu::MenuBridgePlugin::new(),
        "menu"
    )?;

    ensure_bridge_plugin!(
        ohos_app,
        openharmony_ability_plugin_statusbar::StatusBarBridgePlugin,
        openharmony_ability_plugin_statusbar::StatusBarBridgePlugin::new(),
        "status-bar"
    )?;

    // `#[manganis::ffi]` ArkTS plugin calls route through `ohos.ffi`.
    ensure_bridge_plugin!(
        ohos_app,
        crate::ffi_ohos::ManganisFfiBridgePlugin,
        crate::ffi_ohos::ManganisFfiBridgePlugin,
        "ffi"
    )?;

    // Refresh the global FFI invoker whenever a new Ability session runs.
    crate::ffi_ohos::install_ohos_ffi_invoker(ohos_app.clone());

    // Bind the shared ability handle to muda and tray-icon before the menu and
    // status bar runtimes start; both forks read the shared clients from these
    // slots. Failures abort startup before the root window is created.
    muda::set_ohos_app(ohos_app.clone()).map_err(crate::ohos_boot::menu_client_init_error)?;
    tray_icon::set_ohos_app(ohos_app.clone())
        .map_err(crate::ohos_boot::statusbar_client_init_error)?;

    // Menu and status bar runtimes forward native events to the event loop
    // through the shared clients installed above.
    let proxy = event_loop.create_proxy();
    crate::menubar::init(proxy.clone())?;
    crate::trayicon::init(proxy)?;

    crate::notification::init(&ohos_app)?;
    dioxus_asset_resolver::native::set_ohos_resource_manager_provider(Box::new(|| {
        crate::launch::ohos_app().and_then(|app| app.resource_manager())
    }));

    desktop_config.event_loop = Some(event_loop);
    Ok(())
}

/// Launch the WebView and run the event loop, with configuration and root props.
///
/// This will block the main thread, and *must* be spawned on the main thread. This function does not assume any runtime
/// and is equivalent to calling launch_with_props with the tokio feature disabled.
///
/// # OpenHarmony
///
/// OHOS's tao `EventLoop::run` registers a platform callback and returns
/// immediately, so this entry point returns unit instead of `!`. The NAPI
/// `#[ability]` init callback calls this function synchronously and installs
/// the lifecycle handle via `create_lifecycle_handle`; the Ability lifecycle
/// drives the app through that callback channel after this function has
/// returned.
pub fn launch_virtual_dom_blocking(virtual_dom: VirtualDom, mut desktop_config: Config) {
    load_debug_env_file();

    #[cfg(target_env = "ohos")]
    if let Err(err) = setup_ohos_runtime(&mut desktop_config) {
        tracing::error!("{}", runtime_init_failure_message(&err));
        return;
    }

    #[cfg(target_env = "ohos")]
    match crate::deep_link::capture_startup_event() {
        Ok(Some(args)) => {
            *WANT_ARGS.lock().unwrap_or_else(|err| err.into_inner()) = args;
        }
        Ok(None) => {}
        Err(err) => tracing::warn!("ignoring invalid dioxus.args want parameter: {err}"),
    }

    let mut custom_event_handler = desktop_config.custom_event_handler.take();
    let (event_loop, mut app) = App::new(desktop_config, virtual_dom);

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

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosMenuEvent(evnt) => app.handle_ohos_menu_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosTrayIconEvent(evnt) => app.handle_ohos_tray_icon_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosTrayMenuEvent(evnt) => app.handle_ohos_tray_menu_event(evnt),

                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosHotKey(evnt) => app.handle_ohos_hotkey(evnt),

                // Delivered to `use_deep_link_event_handler` by `app.tick`'s
                // `apply_event`; this arm only keeps the match exhaustive.
                #[cfg(target_env = "ohos")]
                UserWindowEvent::OhosDeepLink(_) => {}

                #[cfg(all(feature = "devtools", debug_assertions))]
                UserWindowEvent::HotReloadEvent(msg) => app.handle_hot_reload_msg(msg),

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
///
/// OHOS's `EventLoop::run` registers a platform callback and returns
/// immediately, so this entry point returns unit. The NAPI `#[ability]` init
/// callback calls this function synchronously and installs the lifecycle handle
/// via `create_lifecycle_handle`.
pub fn launch_virtual_dom(virtual_dom: VirtualDom, desktop_config: Config) {
    {
        launch_virtual_dom_blocking(virtual_dom, desktop_config);
    }
}

/// Launches the WebView and runs the event loop, with configuration and root props.
///
/// OHOS's `EventLoop::run` registers a platform callback and returns
/// immediately, so this entry point returns unit. The NAPI `#[ability]` init
/// callback calls this function synchronously and installs the lifecycle handle
/// via `create_lifecycle_handle`.
pub fn launch(
    root: fn() -> Element,
    contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>,
    platform_config: Vec<Box<dyn Any>>,
) {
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
