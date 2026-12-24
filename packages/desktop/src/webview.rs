use crate::file_upload::{DesktopFileData, DesktopFileDragEvent};
use crate::menubar::DioxusMenu;
use crate::PendingDesktopContext;
use crate::{
    app::SharedContext, assets::AssetHandlerRegistry, edits::WryQueue,
    file_upload::NativeFileHover, ipc::UserWindowEvent, protocol, waker::tao_waker, Config,
    DesktopContext, DesktopService,
};
use crate::{document::DesktopDocument, WeakDesktopContext};
use crate::{element::DesktopElement, file_upload::DesktopFormData};
use base64::prelude::BASE64_STANDARD;
use dioxus_core::{consume_context, provide_context, Runtime, ScopeId, VirtualDom};
use dioxus_document::Document;
use dioxus_history::{History, MemoryHistory};
use dioxus_hooks::to_owned;
use dioxus_html::{FileData, FormValue, HtmlEvent, PlatformEventData, SerializedFileData};
use futures_util::{pin_mut, FutureExt};
use std::sync::{atomic::AtomicBool, Arc};
use std::{cell::OnceCell, time::Duration};
use std::{rc::Rc, task::Waker};
use wry::{DragDropEvent, RequestAsyncResponder, WebContext, WebViewBuilder, WebViewId};

#[cfg(any(target_env = "ohos", test))]
fn event_response_from(result: Result<Vec<u8>, serde_json::Error>) -> wry::http::Response<Vec<u8>> {
    match result {
        Ok(body) => wry::http::Response::new(body),
        Err(err) => {
            tracing::error!("failed to handle webview event: {err}");
            let mut response = wry::http::Response::new(Vec::new());
            *response.status_mut() = wry::http::StatusCode::INTERNAL_SERVER_ERROR;
            response
        }
    }
}

#[cfg(target_env = "ohos")]
fn resolve_webview_context(desktop_context: Option<&WeakDesktopContext>) -> Option<DesktopContext> {
    desktop_context?.upgrade()
}

/// Applies the default window icon unless the caller configured one explicitly.
///
/// Returns the loader result unchanged when no explicit icon was configured.
#[cfg(any(target_env = "ohos", test))]
fn apply_default_window_icon(
    has_explicit_icon: bool,
    load: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if has_explicit_icon {
        Ok(())
    } else {
        load()
    }
}

/// Resolves the visibility of an OHOS window after creation.
///
/// A window requested as hidden must be hidden explicitly; a failing hide call
/// is propagated instead of leaving the window visible.
#[cfg(any(target_env = "ohos", test))]
fn ohos_initial_visibility(
    desired_visible: bool,
    hide_result: Result<(), String>,
) -> Result<bool, String> {
    if desired_visible {
        return Ok(true);
    }
    hide_result
        .map(|()| false)
        .map_err(|err| format!("could not hide OHOS sub-window at creation: {err}"))
}

/// Requires an assigned OHOS window id before building the WebView.
#[cfg(any(target_env = "ohos", test))]
fn ohos_window_id(window_id: Option<i64>) -> Result<i64, String> {
    window_id.ok_or_else(|| "OHOS window has no window id assigned".to_string())
}

/// Builds the drag-and-drop handler installed on the WebView.
fn build_file_drop_handler(
    file_hover: NativeFileHover,
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))] shared: &Rc<SharedContext>,
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
    window_id: tao::window::WindowId,
) -> impl Fn(DragDropEvent) -> bool {
    #[cfg(target_os = "windows")]
    let (proxy, window_id) = (shared.proxy.to_owned(), window_id);
    move |evt: DragDropEvent| {
        #[cfg(target_os = "windows")]
        {
            // Windows webview blocks HTML-native events when the drop handler is provided.
            // The problem is that the HTML-native events don't provide the file, so we need this.
            // Solution: this glue code to mimic drag drop events.
            file_hover.set(evt.clone());
            match evt {
                wry::DragDropEvent::Drop {
                    paths: _,
                    position: _,
                } => {
                    _ = proxy.send_event(UserWindowEvent::WindowsDragDrop(window_id));
                }
                wry::DragDropEvent::Over { position } => {
                    _ = proxy.send_event(UserWindowEvent::WindowsDragOver(
                        window_id, position.0, position.1,
                    ));
                }
                wry::DragDropEvent::Leave => {
                    _ = proxy.send_event(UserWindowEvent::WindowsDragLeave(window_id));
                }
                _ => {}
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            // Update the most recent file drop event - when the event comes in from the webview we can use the
            // most recent event to build a new event with the files in it.
            file_hover.set(evt);
        }

        false
    }
}

#[derive(Clone)]
pub(crate) struct WebviewEdits {
    runtime: Rc<Runtime>,
    pub wry_queue: WryQueue,
    desktop_context: Rc<OnceCell<WeakDesktopContext>>,
}

impl WebviewEdits {
    pub(crate) fn new(runtime: Rc<Runtime>, wry_queue: WryQueue) -> Self {
        Self {
            runtime,
            wry_queue,
            desktop_context: Default::default(),
        }
    }

    fn set_desktop_context(&self, context: WeakDesktopContext) {
        _ = self.desktop_context.set(context);
    }

    pub fn handle_event(
        &self,
        request: wry::http::Request<Vec<u8>>,
        responder: wry::RequestAsyncResponder,
    ) {
        #[cfg(not(target_env = "ohos"))]
        {
            let body = self
                .try_handle_event(request)
                .expect("Writing bodies to succeed");
            responder.respond(wry::http::Response::new(body));
        }
        #[cfg(target_env = "ohos")]
        {
            let response = event_response_from(self.try_handle_event(request));
            responder.respond(response);
        }
    }

    pub fn try_handle_event(
        &self,
        request: wry::http::Request<Vec<u8>>,
    ) -> Result<Vec<u8>, serde_json::Error> {
        use serde::de::Error;

        // todo(jon):
        //
        // I'm a small bit worried about the size of the header being too big on some platforms.
        // It's unlikely we'll hit the 256k limit (from 2010 browsers...) but it's important to think about
        // https://stackoverflow.com/questions/3326210/can-http-headers-be-too-big-for-browsers
        //
        // Also important to remember here that we don't pass a body from the JavaScript side of things
        let data = request
            .headers()
            .get("dioxus-data")
            .ok_or_else(|| Error::custom("dioxus-data header not set"))?;

        let as_utf = std::str::from_utf8(data.as_bytes())
            .map_err(|_| Error::custom("dioxus-data header is not a valid (utf-8) string"))?;

        let data_from_header = base64::Engine::decode(&BASE64_STANDARD, as_utf)
            .map_err(|_| Error::custom("dioxus-data header is not a base64 string"))?;

        let response = match serde_json::from_slice(&data_from_header) {
            Ok(event) => {
                // we need to wait for the mutex lock to let us munge the main thread..
                #[cfg(target_os = "android")]
                let _lock = crate::android_sync_lock::android_runtime_lock();
                self.handle_html_event(event)
            }
            Err(err) => {
                tracing::error!(
                    "Error parsing user_event: {:?}. \n Contents: {:?}, \nraw: {:#?}",
                    err,
                    String::from_utf8(request.body().to_vec()),
                    request
                );
                SynchronousEventResponse::new(false)
            }
        };

        serde_json::to_vec(&response).inspect_err(|err| {
            tracing::error!("failed to serialize SynchronousEventResponse: {err:?}");
        })
    }

    pub fn handle_html_event(&self, event: HtmlEvent) -> SynchronousEventResponse {
        let HtmlEvent {
            element,
            name,
            bubbles,
            data,
        } = event;
        #[cfg(not(target_env = "ohos"))]
        let desktop_context = {
            let Some(desktop_context) = self.desktop_context.get() else {
                tracing::error!(
                    "Tried to handle event before setting the desktop context on the event handler"
                );
                return Default::default();
            };

            desktop_context.upgrade().unwrap()
        };
        #[cfg(target_env = "ohos")]
        let desktop_context = {
            let Some(desktop_context) = resolve_webview_context(self.desktop_context.get()) else {
                tracing::warn!("webview context dropped before handling HTML event");
                return Default::default();
            };
            desktop_context
        };

        let query = desktop_context.query.clone();
        let hovered_file = desktop_context.file_hover.clone();

        // check for a mounted event placeholder and replace it with a desktop specific element
        let as_any = match data {
            dioxus_html::EventData::Mounted => {
                let element = DesktopElement::new(element, desktop_context.clone(), query.clone());
                Rc::new(PlatformEventData::new(Box::new(element)))
            }
            dioxus_html::EventData::Form(form) => {
                Rc::new(PlatformEventData::new(Box::new(DesktopFormData {
                    value: form.value,
                    valid: form.valid,
                    values: form
                        .values
                        .into_iter()
                        .map(|obj| {
                            if let Some(text) = obj.text {
                                return (obj.key, FormValue::Text(text));
                            }

                            if let Some(file_data) = obj.file {
                                if file_data.path.capacity() == 0 {
                                    return (obj.key, FormValue::File(None));
                                }

                                return (
                                    obj.key,
                                    FormValue::File(Some(FileData::new(DesktopFileData(
                                        file_data.path,
                                    )))),
                                );
                            };

                            (obj.key, FormValue::Text(String::new()))
                        })
                        .collect(),
                })))
            }
            // Which also includes drops...
            dioxus_html::EventData::Drag(ref drag) => {
                // we want to override this with a native file engine, provided by the most recent drag event
                let full_file_paths = hovered_file.current_paths();

                let xfer_data = drag.data_transfer.clone();
                let new_file_data = xfer_data
                    .files
                    .iter()
                    .map(|f| {
                        let new_path = full_file_paths
                            .iter()
                            .find(|p| p.ends_with(&f.path))
                            .unwrap_or(&f.path);
                        SerializedFileData {
                            path: new_path.clone(),
                            ..f.clone()
                        }
                    })
                    .collect::<Vec<_>>();
                let new_xfer_data = dioxus_html::SerializedDataTransfer {
                    files: new_file_data,
                    ..xfer_data
                };

                Rc::new(PlatformEventData::new(Box::new(DesktopFileDragEvent {
                    mouse: drag.mouse.clone(),
                    data_transfer: new_xfer_data,
                    files: full_file_paths,
                })))
            }
            _ => data.into_any(),
        };

        let event = dioxus_core::Event::new(as_any, bubbles);
        self.runtime.handle_event(&name, event.clone(), element);

        // Get the response from the event
        SynchronousEventResponse::new(!event.default_action_enabled())
    }
}

pub(crate) struct WebviewInstance {
    pub dom: VirtualDom,
    pub edits: WebviewEdits,
    pub desktop_context: DesktopContext,
    pub waker: Waker,

    /// Visibility to apply once the WebView reports it has initialized.
    /// Tracked per window on OHOS so a hidden SubWindow is not shown by the
    /// main window's visibility state.
    #[cfg(target_env = "ohos")]
    pub(crate) visibility_after_init: bool,

    // Wry assumes the webcontext is alive for the lifetime of the webview.
    // We need to keep the webcontext alive, otherwise the webview will crash
    _web_context: WebContext,

    // Same with the menu.
    // Currently it's a DioxusMenu because 1) we don't touch it and 2) we support a number of platforms
    // like ios where muda does not give us a menu type. It sucks but alas.
    //
    // This would be a good thing for someone looking to contribute to fix.
    _menu: Option<DioxusMenu>,
}

/// Converts the window transparency flag and RGBA background color into the RGBA
/// color passed to the OHOS window and webview.
///
/// Transparent windows always resolve to `(0, 0, 0, 0)`; opaque windows keep the
/// configured RGBA color, or `None` when no color is configured. This mirrors the
/// ARGB normalization used for OHOS child windows so root and child windows agree.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn ohos_webview_background_rgba(
    transparent: bool,
    background_color: Option<(u8, u8, u8, u8)>,
) -> Option<(u8, u8, u8, u8)> {
    crate::window_ops::background_color_argb(transparent, background_color)
        .map(crate::window_ops::argb_to_rgba)
}

/// Normalizes a non-root OHOS child window configuration before building:
/// label, kind, physical size/position, defaults and validation. Returns the
/// requested visibility so it can be enforced after tao creates the window.
#[cfg(target_env = "ohos")]
fn normalize_ohos_child_config(cfg: &mut Config, shared: &SharedContext) -> Result<bool, String> {
    use crate::window_ops::{map_child_window_config, to_ohos_window_kind};
    use tao::dpi::{PhysicalPosition, PhysicalSize};
    use tao::platform::ohos::WindowBuilderExtOpenHarmony;

    let attrs = cfg.window.window.clone();
    let scale = shared
        .target
        .primary_monitor()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let mapped = map_child_window_config(&attrs, scale, cfg.ohos_window_label.as_deref())?;

    let mut builder = cfg.window.clone();
    builder = builder
        .with_label(&mapped.name)
        .with_visible(mapped.visible)
        .with_maximized(mapped.maximized)
        .with_resizable(mapped.resizable)
        .with_decorations(mapped.decorations)
        .with_transparent(mapped.transparent);
    if let Some(rgba) = crate::window_ops::ohos_child_background_rgba(&mapped) {
        builder = builder.with_background_color(rgba);
    }
    // Unspecified size/position stay unset so the system chooses them (#164).
    if let (Some(width), Some(height)) = (mapped.width, mapped.height) {
        builder = builder.with_inner_size(PhysicalSize::new(width, height));
    }
    if let (Some(x), Some(y)) = (mapped.x, mapped.y) {
        builder = builder.with_position(PhysicalPosition::new(x, y));
    }
    if let Some(fullscreen) = attrs.fullscreen.clone() {
        builder = builder.with_fullscreen(Some(fullscreen));
    }
    if let Some(kind) = cfg.ohos_window_kind {
        builder = builder.with_window_kind(to_ohos_window_kind(kind));
    }
    cfg.window = builder;
    Ok(mapped.visible)
}

impl WebviewInstance {
    #[cfg(not(target_env = "ohos"))]
    pub(crate) fn new(cfg: Config, dom: VirtualDom, shared: Rc<SharedContext>) -> WebviewInstance {
        Self::try_new(cfg, dom, shared, true)
            // PANIC-SAFETY: the root window creation path keeps the original
            // fail-fast contract; non-root windows use `try_create_window`.
            .unwrap_or_else(|err| panic!("{err}"))
    }

    pub(crate) fn try_new(
        mut cfg: Config,
        mut dom: VirtualDom,
        shared: Rc<SharedContext>,
        // `is_root` is only read on OHOS; other targets keep the cfg_attr allow.
        #[cfg_attr(not(target_env = "ohos"), allow(unused_variables))] is_root: bool,
    ) -> Result<WebviewInstance, String> {
        // On OHOS non-root windows normalize the child window configuration
        // before building; the root window keeps tao's UIAbility defaults and
        // its creation-time visibility.
        #[cfg(target_env = "ohos")]
        let mut visibility_after_init = if is_root {
            cfg.window.window.visible
        } else {
            normalize_ohos_child_config(&mut cfg, &shared)?
        };

        let mut window = cfg.window.clone();

        // On OHOS, normalize the root window background with the same ARGB->RGBA
        // conversion used for child windows so both paths agree.
        #[cfg(target_env = "ohos")]
        if is_root {
            if let Some(rgba) =
                ohos_webview_background_rgba(cfg.window.window.transparent, cfg.background_color)
            {
                window = window.with_background_color(rgba);
            }
        }

        // tao makes small windows for some reason, make them bigger on desktop
        //
        // on mobile, we want them to be `None` so tao makes them the size of the screen. Otherwise we
        // get a window that is not the size of the screen and weird black bars.
        #[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
        {
            if cfg.window.window.inner_size.is_none() {
                window = window.with_inner_size(tao::dpi::LogicalSize::new(800.0, 600.0));
            }
        }

        // We assume that if the icon is None in cfg, then the user just didnt set it
        #[cfg(not(target_env = "ohos"))]
        if cfg.window.window.window_icon.is_none() {
            window = window.with_window_icon(crate::default_icon().ok());
        }
        #[cfg(target_env = "ohos")]
        {
            let window_slot = &mut window;
            if let Err(err) =
                apply_default_window_icon(cfg.window.window.window_icon.is_none(), || {
                    crate::default_icon()
                        .map(|icon| {
                            *window_slot = (*window_slot).clone().with_window_icon(Some(icon));
                        })
                        .map_err(|e| e.to_string())
                })
            {
                tracing::warn!("failed to load the default window icon: {err}");
            }
        }

        #[cfg(not(target_env = "ohos"))]
        let window = Arc::new(window.build(&shared.target).unwrap());
        #[cfg(target_env = "ohos")]
        let window = Arc::new(
            window
                .build(&shared.target)
                .map_err(|err| format!("failed to build window: {err:?}"))?,
        );

        // tao ignores the creation-time `visible` attribute on OHOS. A
        // non-root sub-window requested as hidden must be explicitly hidden
        // right after build so WebView initialization cannot reveal it. A
        // failing hide call fails the whole creation instead of silently
        // leaving the window visible.
        #[cfg(target_env = "ohos")]
        if !is_root {
            let hide_result = if visibility_after_init {
                Ok(())
            } else {
                crate::window_ops::perform(&window, crate::window_ops::WindowOp::Hide)
                    .map_err(|error| error.to_string())
            };
            visibility_after_init = ohos_initial_visibility(visibility_after_init, hide_result)?;
        }

        if let Some(on_build) = cfg.on_window.as_mut() {
            on_build(window.clone(), &mut dom);
        }

        // https://developer.apple.com/documentation/appkit/nswindowcollectionbehavior/nswindowcollectionbehaviormanaged
        #[cfg(target_os = "macos")]
        #[allow(deprecated)]
        {
            use cocoa::appkit::NSWindowCollectionBehavior;
            use cocoa::base::id;
            use objc::{msg_send, sel, sel_impl};
            use tao::platform::macos::WindowExtMacOS;

            unsafe {
                let window: id = window.ns_window() as id;
                let _: () = msg_send![window, setCollectionBehavior: NSWindowCollectionBehavior::NSWindowCollectionBehaviorManaged];
            }
        }

        let mut web_context = WebContext::new(cfg.data_dir.clone().or_else(|| {
            // On Windows, WebView2 defaults to storing its data next to the executable.
            // This fails on certain drives (e.g. ReFS dev drives, Program Files) where the
            // directory may not be writable. Fall back to %LOCALAPPDATA%/<exe_name> automatically.
            if cfg!(windows) {
                let exe = std::env::current_exe().ok()?;
                let name = exe.file_stem()?.to_str()?;
                let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
                Some(std::path::PathBuf::from(local_app_data).join(name))
            } else {
                None
            }
        }));
        let edit_queue = shared.websocket.create_queue();
        let asset_handlers = AssetHandlerRegistry::new();
        let edits = WebviewEdits::new(dom.runtime(), edit_queue.clone());
        let file_hover = NativeFileHover::default();
        let headless = !cfg.window.window.visible;
        #[cfg(target_env = "ohos")]
        let dialog_parent_window_id = {
            use tao::platform::ohos::WindowExtOpenHarmony as _;
            crate::file_dialog::dialog_parent_window_id(window.window_id())
        };
        #[cfg(not(target_env = "ohos"))]
        let dialog_parent_window_id = 0i32;

        let request_handler = {
            to_owned![
                cfg.custom_head,
                cfg.custom_index,
                cfg.root_name,
                asset_handlers,
                edits
            ];

            #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
            let tokio_rt = tokio::runtime::Handle::current();

            move |_id: WebViewId, request, responder: RequestAsyncResponder| {
                #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
                let _guard = tokio_rt.enter();

                protocol::desktop_handler(
                    request,
                    asset_handlers.clone(),
                    responder,
                    &edits,
                    custom_head.clone(),
                    custom_index.clone(),
                    &root_name,
                    headless,
                    dialog_parent_window_id,
                )
            }
        };

        let ipc_handler = {
            let window_id = window.id();
            to_owned![shared.proxy];
            move |payload: wry::http::Request<String>| {
                // defer the event to the main thread
                let body = payload.into_body();
                if let Ok(msg) = serde_json::from_str(&body) {
                    _ = proxy.send_event(UserWindowEvent::Ipc { id: window_id, msg });
                }
            }
        };

        let file_drop_handler = build_file_drop_handler(file_hover.clone(), &shared, window.id());

        let navigation_handler = cfg.navigation_handler.take();
        let page_loaded = AtomicBool::new(false);

        let mut webview = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_bounds(wry::Rect {
                position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
                size: wry::dpi::Size::Physical(wry::dpi::PhysicalSize::new(
                    window.inner_size().width,
                    window.inner_size().height,
                )),
            })
            .with_transparent(cfg.window.window.transparent)
            .with_url("dioxus://index.html/")
            .with_ipc_handler(ipc_handler)
            .with_navigation_handler(move |var| {
                // Serve the index and assets.
                if var.starts_with("dioxus://")
                    || var.starts_with("http://dioxus.")
                    || var.starts_with("https://dioxus.")
                {
                    // After the page has loaded once, don't allow any more navigation
                    let page_loaded = page_loaded.swap(true, std::sync::atomic::Ordering::SeqCst);
                    return !page_loaded;
                }

                // External links always open somewhere else. Prevents the webview from navigating
                if var.starts_with("http://")
                    || var.starts_with("https://")
                    || var.starts_with("mailto:")
                {
                    #[cfg(not(target_env = "ohos"))]
                    {
                        _ = webbrowser::open(&var);
                    }
                    #[cfg(target_env = "ohos")]
                    {
                        if let Err(err) = crate::url::open_url_detached(&var) {
                            tracing::error!("failed to open external URL {var}: {err}");
                        }
                    }
                    return false;
                }

                // By default, external links are allowed. This keeps things like iframes working.
                // However, users can customize this to allow/disallow domains/routes/patterns.
                navigation_handler.as_ref().map(|f| f(&var)).unwrap_or(true)
            })
            .with_asynchronous_custom_protocol(String::from("dioxus"), request_handler);

        // Enable https scheme on android, needed for secure context API, like the geolocation API
        #[cfg(target_os = "android")]
        {
            use wry::WebViewBuilderExtAndroid as _;

            webview = webview.with_https_scheme(true);
        };

        // On OHOS the webview is created through the ability bridge; the builder
        // requires the target window id and the event loop's bridge runtime.
        #[cfg(target_env = "ohos")]
        {
            use tao::platform::ohos::WindowExtOpenHarmony as _;
            use wry::WebViewBuilderExtOhos as _;

            let window_id = ohos_window_id(window.window_id())?;
            let runtime = window
                .try_bridge_runtime()
                .map_err(|err| format!("failed to acquire OHOS bridge runtime: {err}"))?;
            webview = webview
                .with_window_id(window_id)
                .with_bridge_runtime(runtime);
        }

        // Disable the webview default shortcuts to disable the reload shortcut
        #[cfg(target_os = "windows")]
        {
            use wry::WebViewBuilderExtWindows;
            webview = webview.with_browser_accelerator_keys(false);
        }

        if !cfg.disable_file_drop_handler {
            #[cfg(target_env = "ohos")]
            {
                use wry::WebViewBuilderExtOhos as _;
                webview = webview.with_drag_drop_overlay(true);
            }
            webview = webview.with_drag_drop_handler(file_drop_handler);
        }

        #[cfg(target_env = "ohos")]
        let wry_bg =
            ohos_webview_background_rgba(cfg.window.window.transparent, cfg.background_color);
        #[cfg(not(target_env = "ohos"))]
        let wry_bg = cfg.background_color;
        if let Some(color) = wry_bg {
            webview = webview.with_background_color(color);
        }

        // On OHOS `tokio_runtime` is disabled on the launch path, so handlers registered
        // through `with_custom_protocol` run on the non-tokio path.
        for (name, handler) in cfg.protocols.drain(..) {
            #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
            let tokio_rt = tokio::runtime::Handle::current();

            webview = webview.with_custom_protocol(name, move |a, b| {
                #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
                let _guard = tokio_rt.enter();
                handler(a, b)
            });
        }

        for (name, handler) in cfg.asynchronous_protocols.drain(..) {
            #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
            let tokio_rt = tokio::runtime::Handle::current();

            webview = webview.with_asynchronous_custom_protocol(name, move |a, b, c| {
                #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
                let _guard = tokio_rt.enter();
                handler(a, b, c)
            });
        }

        const INITIALIZATION_SCRIPT: &str = r#"
        if (document.addEventListener) {
            document.addEventListener('contextmenu', function(e) {
                e.preventDefault();
            }, false);
        } else {
            document.attachEvent('oncontextmenu', function() {
                window.event.returnValue = false;
            });
        }
        "#;

        if cfg.disable_context_menu {
            // in release mode, we don't want to show the dev tool or reload menus
            webview = webview.with_initialization_script(INITIALIZATION_SCRIPT)
        } else {
            // in debug, we are okay with the reload menu showing and dev tool
            // On OHOS devtools remote debugging is available without a UI panel
            // (platform limitation: there is no separate devtools window).
            webview = webview.with_devtools(true);
        }

        let menu = if cfg!(not(any(target_os = "android", target_os = "ios"))) {
            let menu_option = cfg.menu.into();
            if let Some(menu) = &menu_option {
                #[cfg(target_env = "ohos")]
                {
                    // Menu bar init errors abort this window's creation and are
                    // returned from `try_new`: on OHOS the root window path records
                    // `root_window_failed` and exits the event loop, while a child
                    // window surfaces the error to `try_create_window`'s caller.
                    crate::menubar::init_menu_bar(menu, &window)
                        .map_err(|err| format!("failed to initialize the menu bar: {err}"))?;
                }
                #[cfg(not(target_env = "ohos"))]
                {
                    crate::menubar::init_menu_bar(menu, &window);
                }
            }
            menu_option
        } else {
            None
        };

        #[cfg(target_os = "windows")]
        {
            use wry::WebViewBuilderExtWindows;
            if let Some(additional_windows_args) = &cfg.additional_windows_args {
                webview = webview.with_additional_browser_args(additional_windows_args);
            }
        }

        #[cfg(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "ios",
            target_os = "android",
            target_env = "ohos"
        ))]
        let webview = if cfg.as_child_window {
            webview.build_as_child(&window)
        } else {
            webview.build(&window)
        };

        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "ios",
            target_os = "android",
            target_env = "ohos"
        )))]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            let vbox = window.default_vbox().unwrap();
            webview.build_gtk(vbox)
        };
        #[cfg(not(target_env = "ohos"))]
        let webview = webview.unwrap();
        #[cfg(target_env = "ohos")]
        let webview = webview.map_err(|err| format!("failed to build webview: {err:?}"))?;

        let desktop_context = Rc::from(DesktopService::new(
            webview,
            window,
            shared.clone(),
            asset_handlers,
            file_hover,
            cfg.window_close_behavior,
        ));

        // Provide the desktop context to the virtual dom and edit handler
        edits.set_desktop_context(Rc::downgrade(&desktop_context));
        let provider: Rc<dyn Document> = Rc::new(DesktopDocument::new(desktop_context.clone()));
        let history_provider: Rc<dyn History> = Rc::new(MemoryHistory::default());
        dom.in_scope(ScopeId::ROOT, || {
            provide_context(desktop_context.clone());
            provide_context(provider);
            provide_context(history_provider);
        });

        // Request an initial redraw
        desktop_context.window.request_redraw();

        Ok(WebviewInstance {
            dom,
            edits,
            waker: tao_waker(shared.proxy.clone(), desktop_context.window.id()),
            desktop_context,
            #[cfg(target_env = "ohos")]
            visibility_after_init,
            _menu: menu,
            _web_context: web_context,
        })
    }

    pub fn poll_vdom(&mut self) {
        let mut cx = std::task::Context::from_waker(&self.waker);

        // Continuously poll the virtualdom until it's pending
        // Wait for work will return Ready when it has edits to be sent to the webview
        // It will return Pending when it needs to be polled again - nothing is ready
        loop {
            // Check if there is a new edit channel we need to send. On IOS,
            // the websocket will be killed when the device is put into sleep. If we
            // find the socket has been closed, we create a new socket and send it to
            // the webview to continue on
            // https://github.com/DioxusLabs/dioxus/issues/4374
            if self
                .edits
                .wry_queue
                .poll_new_edits_location(&mut cx)
                .is_ready()
            {
                #[cfg(not(target_env = "ohos"))]
                {
                    _ = self.desktop_context.webview.evaluate_script(&format!(
                        "window.interpreter.waitForRequest(\"{edits_path}\", \"{expected_key}\");",
                        edits_path = self.edits.wry_queue.edits_path(),
                        expected_key = self.edits.wry_queue.required_server_key()
                    ));
                }
                #[cfg(target_env = "ohos")]
                match self.edits.wry_queue.edits_script() {
                    Some(script) => {
                        _ = self.desktop_context.webview.evaluate_script(&script);
                    }
                    None => {
                        tracing::debug!("edits disabled; skipping waitForRequest re-injection");
                    }
                }
            }

            // If we're waiting for a render, wait for it to finish before we continue
            let edits_flushed_poll = self.edits.wry_queue.poll_edits_flushed(&mut cx);
            if edits_flushed_poll.is_pending() {
                return;
            }

            {
                // lock the hack-ed in lock sync wry has some thread-safety issues with event handlers and async tasks
                #[cfg(target_os = "android")]
                let _lock = crate::android_sync_lock::android_runtime_lock();
                let fut = self.dom.wait_for_work();
                pin_mut!(fut);

                match fut.poll_unpin(&mut cx) {
                    std::task::Poll::Ready(_) => {}
                    std::task::Poll::Pending => return,
                }
            }

            // lock the hack-ed in lock sync wry has some thread-safety issues with event handlers
            #[cfg(target_os = "android")]
            let _lock = crate::android_sync_lock::android_runtime_lock();

            self.edits
                .wry_queue
                .with_mutation_state_mut(|f| self.dom.render_immediate(f));
            self.edits.wry_queue.send_edits();
        }
    }

    #[cfg(all(feature = "devtools", debug_assertions))]
    pub fn kick_stylsheets(&self) {
        // run eval in the webview to kick the stylesheets by appending a query string
        // we should do something less clunky than this
        _ = self
            .desktop_context
            .webview
            .evaluate_script("window.interpreter.kickAllStylesheetsOnPage()");
    }

    /// Displays a toast to the developer.
    pub(crate) fn show_toast(
        &self,
        header_text: &str,
        message: &str,
        level: &str,
        duration: Duration,
        after_reload: bool,
    ) {
        let as_ms = duration.as_millis();

        let js_fn_name = match after_reload {
            true => "scheduleDXToast",
            false => "showDXToast",
        };

        _ = self.desktop_context.webview.evaluate_script(&format!(
            r#"
                if (typeof {js_fn_name} !== "undefined") {{
                    window.{js_fn_name}("{header_text}", "{message}", "{level}", {as_ms});
                }}
                "#,
        ));
    }
}

/// A synchronous response to a browser event which may prevent the default browser's action
#[derive(serde::Serialize, Default)]
pub struct SynchronousEventResponse {
    #[serde(rename = "preventDefault")]
    prevent_default: bool,
}

impl SynchronousEventResponse {
    /// Create a new SynchronousEventResponse
    pub fn new(prevent_default: bool) -> Self {
        Self { prevent_default }
    }
}

/// A webview that is queued to be created. We can't spawn webviews outside of the main event loop because it may
/// block on windows so we queue them into the shared context and then create them when the main event loop is ready.
pub(crate) struct PendingWebview {
    dom: VirtualDom,
    cfg: Config,
    sender: futures_channel::oneshot::Sender<DesktopContext>,
}

impl PendingWebview {
    pub(crate) fn new(dom: VirtualDom, cfg: Config) -> (Self, PendingDesktopContext) {
        let (sender, receiver) = futures_channel::oneshot::channel();
        let webview = Self { dom, cfg, sender };
        let pending = PendingDesktopContext { receiver };
        (webview, pending)
    }

    #[cfg(not(target_env = "ohos"))]
    pub(crate) fn create_window(self, shared: &Rc<SharedContext>) -> WebviewInstance {
        let window = WebviewInstance::new(self.cfg, self.dom, shared.clone());

        let cx = window
            .dom
            .in_scope(ScopeId::ROOT, consume_context::<Rc<DesktopService>>);
        _ = self.sender.send(cx);

        window
    }

    #[cfg(target_env = "ohos")]
    pub(crate) fn try_create_window(
        self,
        shared: &Rc<SharedContext>,
    ) -> Result<WebviewInstance, String> {
        let Self { dom, cfg, sender } = self;
        let window = match WebviewInstance::try_new(cfg, dom, shared.clone(), false) {
            Ok(window) => window,
            Err(error) => {
                // Dropping the sender cancels the pending context so callers
                // using `try_resolve` observe `Err(Canceled)`.
                tracing::warn!("failed to create OHOS window: {error}");
                drop(sender);
                return Err(error);
            }
        };

        let cx = window
            .dom
            .in_scope(ScopeId::ROOT, consume_context::<Rc<DesktopService>>);
        _ = sender.send(cx);

        Ok(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::EditWebsocket;
    use dioxus_core::ElementId;
    use dioxus_html::EventData;

    /// UT for `event_response_from`.
    /// # Brief: successful bodies produce 200 responses and serialization errors produce 500 empty responses.
    #[test]
    fn ut_event_response_from_ok_and_err() {
        let ok = event_response_from(Ok(b"ok".to_vec()));
        assert_eq!(ok.status(), wry::http::StatusCode::OK);
        assert_eq!(ok.body().as_slice(), b"ok");

        let err = event_response_from(Err(
            serde_json::from_str::<i32>("x").expect_err("invalid json should fail")
        ));
        assert_eq!(err.status(), wry::http::StatusCode::INTERNAL_SERVER_ERROR);
        assert!(err.body().is_empty());
    }

    /// UT for `ohos_initial_visibility` hiding error propagation.
    /// # Brief: a hidden window whose hide call fails surfaces the prefixed error.
    #[test]
    fn ut_ohos_initial_visibility_propagates_hide_error() {
        assert_eq!(
            ohos_initial_visibility(false, Err("denied".to_string())),
            Err("could not hide OHOS sub-window at creation: denied".to_string())
        );
        assert_eq!(ohos_initial_visibility(false, Ok(())), Ok(false));
    }

    /// UT for `ohos_initial_visibility` on visible windows.
    /// # Brief: windows requested as visible stay visible even if hide fails.
    #[test]
    fn ut_ohos_initial_visibility_keeps_visible_windows() {
        assert_eq!(
            ohos_initial_visibility(true, Err("ignored".to_string())),
            Ok(true)
        );
        assert_eq!(ohos_initial_visibility(true, Ok(())), Ok(true));
    }

    /// UT for `apply_default_window_icon` with an explicit icon.
    /// # Brief: an explicit icon skips loading the default icon entirely.
    #[test]
    fn ut_apply_default_window_icon_skips_explicit_icon() {
        let mut called = false;
        let result = apply_default_window_icon(true, || {
            called = true;
            Err("should not run".to_string())
        });
        assert_eq!(result, Ok(()));
        assert!(!called);
    }

    /// UT for `apply_default_window_icon` error propagation.
    /// # Brief: loader errors are returned unchanged and success is passed through.
    #[test]
    fn ut_apply_default_window_icon_propagates_error() {
        assert_eq!(
            apply_default_window_icon(false, || Err("x".to_string())),
            Err("x".to_string())
        );
        assert_eq!(apply_default_window_icon(false, || Ok(())), Ok(()));
    }

    /// UT for `ohos_window_id`.
    /// # Brief: an assigned id is returned and a missing id yields the exact error.
    #[test]
    fn ut_ohos_window_id_requires_assigned_id() {
        assert_eq!(ohos_window_id(Some(3)), Ok(3));
        assert_eq!(
            ohos_window_id(None),
            Err("OHOS window has no window id assigned".to_string())
        );
    }

    /// UT for `handle_html_event` with a dropped desktop context.
    /// # Brief: a dropped weak context returns the default response instead of panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_handle_html_event_dropped_context_returns_default() {
        let dom = VirtualDom::new(|| Ok(dioxus_core::VNode::placeholder()));
        let websocket = EditWebsocket::start();
        let edits = WebviewEdits::new(dom.runtime(), websocket.create_queue());
        edits.set_desktop_context(std::rc::Weak::<crate::DesktopService>::new());

        let response = edits.handle_html_event(HtmlEvent {
            element: ElementId(0),
            name: "click".into(),
            bubbles: false,
            data: EventData::Mounted,
        });
        let value = serde_json::to_value(response).expect("response should serialize");
        assert_eq!(value["preventDefault"], serde_json::json!(false));
    }

    /// UT for `handle_html_event` with a dropped desktop context on non-OHOS.
    /// # Brief: non-OHOS keeps the upstream `upgrade().unwrap()` panic.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    #[should_panic]
    fn ut_handle_html_event_dropped_context_panics_like_upstream() {
        let dom = VirtualDom::new(|| Ok(dioxus_core::VNode::placeholder()));
        let websocket = EditWebsocket::start();
        let edits = WebviewEdits::new(dom.runtime(), websocket.create_queue());
        edits.set_desktop_context(std::rc::Weak::<crate::DesktopService>::new());

        let _ = edits.handle_html_event(HtmlEvent {
            element: ElementId(0),
            name: "click".into(),
            bubbles: false,
            data: EventData::Mounted,
        });
    }

    /// Source assertion for menu bar initialization in `try_new`.
    /// # Brief: non-OHOS keeps the upstream bare `init_menu_bar` call; OHOS propagates
    /// errors with a prefixed message and aborts window creation.
    #[test]
    fn ut_init_menu_bar_result_and_propagation_source() {
        let production = include_str!("webview.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap()
            .replace("\r\n", "\n");
        assert!(
            production.contains("crate::menubar::init_menu_bar(menu, &window);"),
            "non-OHOS must keep the upstream bare init_menu_bar call"
        );
        let ohos_idx = production
            .find("#[cfg(target_env = \"ohos\")]\n                {")
            .expect("OHOS menu init branch should exist");
        let ohos = &production[ohos_idx..];
        let idx = ohos
            .find("crate::menubar::init_menu_bar(menu, &window)")
            .unwrap();
        let end = ohos[idx..].find("menu_option").unwrap() + idx;
        let snippet = &ohos[idx..end];
        assert!(
            snippet.contains("failed to initialize the menu bar: {err}"),
            "snippet: {snippet}"
        );
        assert!(snippet.contains("map_err"), "snippet: {snippet}");
        assert!(snippet.contains('?'), "snippet: {snippet}");
    }

    /// UT for `ohos_webview_background_rgba`.
    /// # Brief: transparent windows force `(0, 0, 0, 0)`; opaque colors pass through as RGBA;
    /// no color on an opaque window yields `None`.
    #[test]
    fn ut_ohos_webview_background_rgba_matrix() {
        assert_eq!(ohos_webview_background_rgba(true, None), Some((0, 0, 0, 0)));
        assert_eq!(
            ohos_webview_background_rgba(true, Some((1, 2, 3, 4))),
            Some((0, 0, 0, 0))
        );
        assert_eq!(
            ohos_webview_background_rgba(false, Some((10, 20, 30, 40))),
            Some((10, 20, 30, 40))
        );
        assert_eq!(ohos_webview_background_rgba(false, None), None);
    }

    /// UT source guard for shared OHOS background color handling.
    /// # Brief: root tao/wry and child windows share the ARGB->RGBA helper under
    /// `#[cfg(target_env = "ohos")]`, while non-OHOS wry keeps `cfg.background_color`.
    #[test]
    fn ut_root_and_child_background_use_same_helper() {
        let production = include_str!("webview.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment")
            .replace("\r\n", "\n");
        let compact: String = production.chars().filter(|c| !c.is_whitespace()).collect();
        let root_start = production
            .find("let mut window = cfg.window.clone();")
            .expect("root window builder present");
        let root_end = production[root_start..]
            .find("let window = Arc::new(")
            .expect("root window build present")
            + root_start;
        let root_compact: String = production[root_start..root_end]
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            root_compact.contains("#[cfg(target_env=\"ohos\")]"),
            "root background must be OHOS-only: {root_compact}"
        );
        let call_prefix =
            "ohos_webview_background_rgba(cfg.window.window.transparent,cfg.background_color";
        assert!(
            root_compact.contains(call_prefix),
            "root tao must use the shared helper: {root_compact}"
        );
        assert_eq!(
            compact.matches(call_prefix).count(),
            2,
            "root tao and wry background must both call the shared helper"
        );
        assert!(
            compact.contains("#[cfg(not(target_env=\"ohos\"))]letwry_bg=cfg.background_color;"),
            "non-OHOS wry background must stay cfg.background_color"
        );
        assert!(
            production.contains("crate::window_ops::ohos_child_background_rgba(&mapped)"),
            "child windows must keep using ohos_child_background_rgba"
        );
    }

    /// UT source guard for stale allows in `webview.rs`.
    /// # Brief: production code carries no blanket `#[allow(unused)]`.
    #[test]
    fn ut_no_stale_unused_allow() {
        let production = include_str!("webview.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        assert!(
            !production.contains("#[allow(unused)]"),
            "webview.rs production must not contain #[allow(unused)]"
        );
    }

    /// UT source guard for devtools and custom protocol docs.
    /// # Brief: devtools documents the OHOS no-UI remote debugging limitation and custom
    /// protocols document the non-tokio path on OHOS.
    #[test]
    fn ut_devtools_and_protocol_docs() {
        let production = include_str!("webview.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment")
            .replace("\r\n", "\n");
        let devtools = production
            .find("webview = webview.with_devtools(true);")
            .expect("devtools call present");
        let devtools_doc = &production[devtools.saturating_sub(500)..devtools];
        assert!(devtools_doc.contains("OHOS"), "doc: {devtools_doc}");
        assert!(devtools_doc.contains("UI"), "doc: {devtools_doc}");
        assert!(
            devtools_doc.contains("remote debugging"),
            "doc: {devtools_doc}"
        );

        let protocols = production
            .find("for (name, handler) in cfg.protocols.drain(..)")
            .expect("custom protocol loop present");
        let protocol_doc = &production[protocols.saturating_sub(600)..protocols];
        assert!(protocol_doc.contains("OHOS"), "doc: {protocol_doc}");
        assert!(
            protocol_doc.contains("tokio_runtime"),
            "doc: {protocol_doc}"
        );
        assert!(
            protocol_doc.contains("with_custom_protocol"),
            "doc: {protocol_doc}"
        );
    }

    /// Source guard for fallible OHOS bridge runtime acquisition.
    /// # Brief: production uses `try_bridge_runtime` with an explicit error mapping and
    /// never calls the panicking legacy `bridge_runtime`.
    #[test]
    fn ut_bridge_runtime_uses_fallible_accessor() {
        let production = include_str!("webview.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        assert!(
            !production.contains(".bridge_runtime()"),
            "production must not call the panicking bridge_runtime accessor"
        );
        let idx = production
            .find(".try_bridge_runtime()")
            .expect("fallible bridge runtime accessor present");
        let end = production[idx..]
            .find(".with_bridge_runtime(")
            .expect("with_bridge_runtime call present")
            + idx;
        let snippet = &production[idx..end];
        assert!(
            snippet.contains("map_err") && snippet.contains('?'),
            "bridge runtime errors must map to the caller's Err: {snippet}"
        );
    }
}
