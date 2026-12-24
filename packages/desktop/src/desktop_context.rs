use crate::{
    app::SharedContext,
    assets::AssetHandlerRegistry,
    file_upload::NativeFileHover,
    ipc::UserWindowEvent,
    query::QueryEngine,
    shortcut::{HotKey, HotKeyState, ShortcutHandle, ShortcutRegistryError},
    webview::PendingWebview,
    AssetRequest, Config, WindowCloseBehaviour, WryEventHandler,
};
use dioxus_core::{Callback, VirtualDom};
use std::{
    cell::Cell,
    future::{Future, IntoFuture},
    pin::Pin,
    rc::{Rc, Weak},
    sync::Arc,
};
use tao::{
    event::Event,
    event_loop::EventLoopWindowTarget,
    window::{Fullscreen as WryFullscreen, Window, WindowId},
};
use wry::{RequestAsyncResponder, WebView};

#[cfg(target_os = "ios")]
use tao::platform::ios::WindowExtIOS;

/// Get an imperative handle to the current window without using a hook
///
/// ## Panics
///
/// This function will panic if it is called outside of the context of a Dioxus App.
pub fn window() -> DesktopContext {
    dioxus_core::consume_context()
}

/// A handle to the [`DesktopService`] that can be passed around.
pub type DesktopContext = Rc<DesktopService>;

/// A weak handle to the [`DesktopService`] to ensure safe passing.
/// The problem without this is that the tao window is never dropped and therefore cannot be closed.
/// This was due to the Rc that had still references because of multiple copies when creating a webview.
pub type WeakDesktopContext = Weak<DesktopService>;

/// An imperative interface to the current window.
///
/// To get a handle to the current window, use the [`window`] function.
///
/// # OpenHarmony
///
/// - `WebView::delete_cookie` and `WebView::focus_parent` return an explicit
///   `Err` from wry; callers that invoke them through this public field handle
///   the `Result` directly.
/// - `Window::set_always_on_top` failures for the main window are reported by
///   tao; callers should not assume the call succeeded.
/// - `set_fullscreen` falls back to borderless fullscreen on the primary
///   display when `current_monitor()` is unavailable.
/// - Closing the main window routes through app-control terminate; window
///   state persistence is disabled on OpenHarmony.
///
///
/// # Example
///
/// you can use `cx.consume_context::<DesktopContext>` to get this context
///
/// ```rust, ignore
///     let desktop = cx.consume_context::<DesktopContext>().unwrap();
/// ```
pub struct DesktopService {
    /// The wry/tao proxy to the current window.
    ///
    /// On OpenHarmony, `WebView::delete_cookie` and `WebView::focus_parent`
    /// return an explicit `Err` from wry; callers that invoke them through this
    /// public field handle the `Result` directly.
    pub webview: WebView,

    /// The tao window itself
    pub window: Arc<Window>,

    pub(crate) shared: Rc<SharedContext>,

    /// The receiver for queries about the current window
    pub(super) query: QueryEngine,
    pub(crate) asset_handlers: AssetHandlerRegistry,
    pub(crate) file_hover: NativeFileHover,
    pub(crate) close_behaviour: Rc<Cell<WindowCloseBehaviour>>,

    #[cfg(target_os = "ios")]
    pub(crate) views: Rc<std::cell::RefCell<Vec<*mut objc::runtime::Object>>>,
}

/// A smart pointer to the current window.
impl std::ops::Deref for DesktopService {
    type Target = Window;

    fn deref(&self) -> &Self::Target {
        &self.window
    }
}

impl DesktopService {
    pub(crate) fn new(
        webview: WebView,
        window: Arc<Window>,
        shared: Rc<SharedContext>,
        asset_handlers: AssetHandlerRegistry,
        file_hover: NativeFileHover,
        close_behaviour: WindowCloseBehaviour,
    ) -> Self {
        Self {
            window,
            webview,
            shared,
            asset_handlers,
            file_hover,
            close_behaviour: Rc::new(Cell::new(close_behaviour)),
            query: Default::default(),
            #[cfg(target_os = "ios")]
            views: Default::default(),
        }
    }

    /// Start the creation of a new window using the props and window builder
    ///
    /// Returns a future that resolves to the webview handle for the new window. You can use this
    /// to control other windows from the current window once the new window is created.
    ///
    /// Be careful to not create a cycle of windows, or you might leak memory.
    ///
    /// # OpenHarmony
    ///
    /// The first window must be a `UIAbility` window. Later windows created with
    /// `new_window` default to `SubWindow`; explicitly creating a `UIAbility`
    /// child window requires a desktop form device, a non-empty label/title and
    /// the app's `module_name`. Invalid configuration or window/webview build
    /// failure does not crash the event loop, but the pending context's sender is
    /// dropped: `PendingDesktopContext::resolve()` (and awaiting the pending
    /// context directly) panics with `"Failed to resolve pending desktop context"`.
    /// Use `PendingDesktopContext::try_resolve()` to observe `Err(Canceled)`
    /// instead. On OpenHarmony window state persistence is disabled, the main
    /// window cannot be hidden at the window level, and undecorated windows do
    /// not display a title.
    ///
    /// # Example
    ///
    /// ```rust, no_run
    /// use dioxus::prelude::*;
    /// fn popup() -> Element {
    ///     rsx! {
    ///         div { "This is a popup window!" }
    ///     }
    /// }
    ///
    /// # async fn app() {
    /// // Create a new window with a component that will be rendered in the new window.
    /// let dom = VirtualDom::new(popup);
    /// // Create and wait for the window
    /// let window = dioxus::desktop::window()
    ///     .new_window(dom, Default::default())
    ///     .await;
    /// // Fullscreen the new window
    /// window.set_fullscreen(true);
    /// # }
    /// ```
    // Note: This method is asynchronous because webview2 does not support creating a new window from
    // inside of an existing webview callback. Dioxus runs event handlers synchronously inside of a webview
    // callback. See [this page](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/threading-model#reentrancy) for more information.
    //
    // Related issues:
    // - https://github.com/tauri-apps/wry/issues/583
    // - https://github.com/DioxusLabs/dioxus/issues/3080
    pub fn new_window(&self, dom: VirtualDom, cfg: Config) -> PendingDesktopContext {
        let (window, context) = PendingWebview::new(dom, cfg);

        #[cfg(not(target_env = "ohos"))]
        {
            self.shared
                .proxy
                .send_event(UserWindowEvent::NewWindow)
                .unwrap();

            self.shared.pending_webviews.borrow_mut().push(window);
        }
        #[cfg(target_env = "ohos")]
        {
            let send_result = self
                .shared
                .proxy
                .send_event(UserWindowEvent::NewWindow)
                .map_err(|err| format!("{err:?}"));
            dispatch_new_window(send_result, window, |window| {
                self.shared.pending_webviews.borrow_mut().push(window)
            });
        }

        context
    }

    /// trigger the drag-window event
    ///
    /// Moves the window with the left mouse button until the button is released.
    ///
    /// you need use it in `onmousedown` event:
    /// ```rust, ignore
    /// onmousedown: move |_| { desktop.drag_window(); }
    /// ```
    pub fn drag(&self) {
        #[cfg(not(target_env = "ohos"))]
        {
            if self.window.fullscreen().is_none() {
                _ = self.window.drag_window();
            }
        }
        #[cfg(target_env = "ohos")]
        {
            if let Err(err) = self.try_drag() {
                tracing::warn!("{err}");
            }
        }
    }

    /// Attempts to start an interactive window drag.
    ///
    /// Returns `Ok(())` without doing anything when the window is fullscreen,
    /// and an error prefixed with `"failed to drag window: "` otherwise.
    #[cfg(target_env = "ohos")]
    pub fn try_drag(&self) -> Result<(), String> {
        drag_outcome(self.window.fullscreen().is_some(), || {
            self.window.drag_window().map_err(|e| e.to_string())
        })
    }

    /// Toggle whether the window is maximized or not
    pub fn toggle_maximized(&self) {
        self.window.set_maximized(!self.window.is_maximized())
    }

    /// Set the close behavior of this window
    ///
    /// By default, windows close when the user clicks the close button.
    /// If this is set to `WindowCloseBehaviour::WindowHides`, the window will hide instead of closing.
    pub fn set_close_behavior(&self, behaviour: WindowCloseBehaviour) {
        self.close_behaviour.set(behaviour);
    }

    /// Close this window
    ///
    /// # OpenHarmony
    ///
    /// Closing the main `UIAbility` window exits the application; closing a
    /// `SubWindow` calls the OS destroy-window path. Window state persistence
    /// is disabled on OpenHarmony.
    pub fn close(&self) {
        #[cfg(not(target_env = "ohos"))]
        {
            let _ = self
                .shared
                .proxy
                .send_event(UserWindowEvent::CloseWindow(self.id()));
        }
        #[cfg(target_env = "ohos")]
        {
            let _ = report_send_event(
                self.shared
                    .proxy
                    .send_event(UserWindowEvent::CloseWindow(self.id()))
                    .map_err(|err| format!("{err:?}")),
                "close window",
            );
        }
    }

    /// Close a particular window, given its ID
    ///
    /// # OpenHarmony
    ///
    /// Closing the main `UIAbility` window exits the application; closing a
    /// `SubWindow` destroys that window. Window state persistence is disabled
    /// on OpenHarmony.
    pub fn close_window(&self, id: WindowId) {
        #[cfg(not(target_env = "ohos"))]
        {
            let _ = self
                .shared
                .proxy
                .send_event(UserWindowEvent::CloseWindow(id));
        }
        #[cfg(target_env = "ohos")]
        {
            let _ = report_send_event(
                self.shared
                    .proxy
                    .send_event(UserWindowEvent::CloseWindow(id))
                    .map_err(|err| format!("{err:?}")),
                "close window",
            );
        }
    }

    /// change window to fullscreen
    ///
    /// # OpenHarmony
    ///
    /// When `current_monitor()` is unavailable, entering fullscreen falls back
    /// to `Borderless(None)` (the platform primary display) instead of a
    /// silent no-op.
    pub fn set_fullscreen(&self, fullscreen: bool) {
        #[cfg(not(target_env = "ohos"))]
        {
            if let Some(handle) = &self.window.current_monitor() {
                self.window.set_fullscreen(
                    fullscreen.then_some(WryFullscreen::Borderless(Some(handle.clone()))),
                );
            }
        }

        #[cfg(target_env = "ohos")]
        {
            let monitor = self.window.current_monitor();
            self.window
                .set_fullscreen(fullscreen_target(fullscreen, monitor));
        }
    }

    /// launch print modal
    pub fn print(&self) {
        #[cfg(not(target_env = "ohos"))]
        {
            if let Err(e) = self.webview.print() {
                tracing::warn!("Open print modal failed: {e}");
            }
        }
        #[cfg(target_env = "ohos")]
        {
            if let Err(err) = self.try_print() {
                tracing::warn!("{err}");
            }
        }
    }

    /// Attempts to open the print modal.
    ///
    /// Errors are formatted as `"Open print modal failed: {err}"`.
    #[cfg(target_env = "ohos")]
    pub fn try_print(&self) -> Result<(), String> {
        self.webview.print().map_err(print_error_message)
    }

    /// Set the zoom level of the webview
    pub fn set_zoom_level(&self, level: f64) {
        #[cfg(not(target_env = "ohos"))]
        {
            if let Err(e) = self.webview.zoom(level) {
                tracing::warn!("Set webview zoom failed: {e}");
            }
        }
        #[cfg(target_env = "ohos")]
        {
            if let Err(err) = self.try_set_zoom_level(level) {
                tracing::warn!("{err}");
            }
        }
    }

    /// Attempts to set the webview zoom level.
    ///
    /// Errors are formatted as `"Set webview zoom failed: {err}"`.
    #[cfg(target_env = "ohos")]
    pub fn try_set_zoom_level(&self, level: f64) -> Result<(), String> {
        self.webview.zoom(level).map_err(zoom_error_message)
    }

    /// opens DevTool window
    pub fn devtool(&self) {
        #[cfg(debug_assertions)]
        self.webview.open_devtools();

        #[cfg(not(debug_assertions))]
        tracing::warn!("Devtools are disabled in release builds");
    }

    /// Create a wry event handler that listens for wry events.
    /// This event handler is scoped to the currently active window and will only receive events that are either global or related to the current window.
    ///
    /// The id this function returns can be used to remove the event handler with [`Self::remove_wry_event_handler`]
    pub fn create_wry_event_handler(
        &self,
        handler: impl FnMut(&Event<UserWindowEvent>, &EventLoopWindowTarget<UserWindowEvent>) + 'static,
    ) -> WryEventHandler {
        self.shared.event_handlers.add(self.window.id(), handler)
    }

    /// Remove a wry event handler created with [`Self::create_wry_event_handler`]
    pub fn remove_wry_event_handler(&self, id: WryEventHandler) {
        self.shared.event_handlers.remove(id)
    }

    /// Create a global shortcut
    ///
    /// Linux: Only works on x11. See [this issue](https://github.com/tauri-apps/tao/issues/331) for more information.
    pub fn create_shortcut(
        &self,
        hotkey: HotKey,
        callback: impl FnMut(HotKeyState) + 'static,
    ) -> Result<ShortcutHandle, ShortcutRegistryError> {
        self.shared
            .shortcut_manager
            .add_shortcut(hotkey, Box::new(callback))
    }

    /// Remove a global shortcut
    pub fn remove_shortcut(&self, id: ShortcutHandle) {
        self.shared.shortcut_manager.remove_shortcut(id)
    }

    /// Remove all global shortcuts
    pub fn remove_all_shortcuts(&self) {
        self.shared.shortcut_manager.remove_all()
    }

    /// Provide a callback to handle asset loading yourself.
    /// If the ScopeId isn't provided, defaults to a global handler.
    /// Note that the handler is namespaced by name, not ScopeId.
    ///
    /// When the component is dropped, the handler is removed.
    ///
    /// See [`crate::use_asset_handler`] for a convenient hook.
    pub fn register_asset_handler(
        &self,
        name: String,
        handler: impl Fn(AssetRequest, RequestAsyncResponder) + 'static,
    ) {
        self.asset_handlers
            .register_handler(name, Callback::new(move |(req, resp)| handler(req, resp)))
    }

    /// Removes an asset handler by its identifier.
    ///
    /// Returns `None` if the handler did not exist.
    pub fn remove_asset_handler(&self, name: &str) -> Option<()> {
        self.asset_handlers.remove_handler(name).map(|_| ())
    }

    /// Push an objc view to the window
    #[cfg(target_os = "ios")]
    pub fn push_view(&self, view: objc_id::ShareId<objc::runtime::Object>) {
        let window = &self.window;

        unsafe {
            use objc::runtime::Object;
            use objc::*;
            assert!(is_main_thread());
            let ui_view = window.ui_view() as *mut Object;
            let ui_view_frame: *mut Object = msg_send![ui_view, frame];
            let _: () = msg_send![view, setFrame: ui_view_frame];
            let _: () = msg_send![view, setAutoresizingMask: 31];

            let ui_view_controller = window.ui_view_controller() as *mut Object;
            let _: () = msg_send![ui_view_controller, setView: view];
            self.views.borrow_mut().push(ui_view);
        }
    }

    /// Pop an objc view from the window
    #[cfg(target_os = "ios")]
    pub fn pop_view(&self) {
        let window = &self.window;

        unsafe {
            use objc::runtime::Object;
            use objc::*;
            assert!(is_main_thread());
            if let Some(view) = self.views.borrow_mut().pop() {
                let ui_view_controller = window.ui_view_controller() as *mut Object;
                let _: () = msg_send![ui_view_controller, setView: view];
            }
        }
    }
}

#[cfg(target_os = "ios")]
fn is_main_thread() -> bool {
    use objc::runtime::{Class, BOOL, NO};
    use objc::*;

    let cls = Class::get("NSThread").unwrap();
    let result: BOOL = unsafe { msg_send![cls, isMainThread] };
    result != NO
}

/// A [`DesktopContext`] that is pending creation.
///
/// # Example
/// ```rust, no_run
/// # use dioxus::prelude::*;
/// # async fn app() {
/// // Create a new window with a component that will be rendered in the new window.
/// let dom = VirtualDom::new(|| rsx!{ "popup!" });
///
/// // Create a new window asynchronously
/// let pending_context = dioxus::desktop::window().new_window(dom, Default::default());
///
/// // Wait for the context to be created
/// let window = pending_context.await;
///
/// // Now control the window
/// window.set_fullscreen(true);
/// # }
/// ```
pub struct PendingDesktopContext {
    pub(crate) receiver: futures_channel::oneshot::Receiver<DesktopContext>,
}

impl PendingDesktopContext {
    /// Resolve the pending context into a [`DesktopContext`].
    ///
    /// ## Panics
    ///
    /// Panics if the pending context could not be resolved (for example, when
    /// window creation failed or was canceled). Use [`Self::try_resolve`] to
    /// handle that case without panicking.
    pub async fn resolve(self) -> DesktopContext {
        self.try_resolve()
            .await
            .expect("Failed to resolve pending desktop context")
    }

    /// Try to resolve the pending context into a [`DesktopContext`].
    pub async fn try_resolve(self) -> Result<DesktopContext, futures_channel::oneshot::Canceled> {
        self.receiver.await
    }
}

impl IntoFuture for PendingDesktopContext {
    type Output = DesktopContext;

    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output>>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.resolve())
    }
}

/// Formats the error for opening the print modal.
#[cfg(any(target_env = "ohos", test))]
fn print_error_message(err: impl std::fmt::Display) -> String {
    format!("Open print modal failed: {err}")
}

/// Formats the error for changing the webview zoom level.
#[cfg(any(target_env = "ohos", test))]
fn zoom_error_message(err: impl std::fmt::Display) -> String {
    format!("Set webview zoom failed: {err}")
}

/// Returns the outcome of starting an interactive window drag.
///
/// A fullscreen window cannot be dragged, so the operation succeeds without
/// invoking `result`.
#[cfg(any(target_env = "ohos", test))]
fn drag_outcome(
    fullscreen: bool,
    result: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if fullscreen {
        Ok(())
    } else {
        result().map_err(|e| format!("failed to drag window: {e}"))
    }
}

/// Computes the tao fullscreen target for `fullscreen`.
///
/// Entering fullscreen uses the given monitor, or `Borderless(None)` (the
/// platform primary display) when no monitor is available. Leaving fullscreen
/// always returns `None`.
#[cfg(any(target_env = "ohos", test))]
fn fullscreen_target(
    fullscreen: bool,
    monitor: Option<tao::monitor::MonitorHandle>,
) -> Option<WryFullscreen> {
    fullscreen.then_some(WryFullscreen::Borderless(monitor))
}

/// Reports the result of sending a window event.
///
/// Returns `true` on success and logs `action` plus the error on failure.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn report_send_event(result: Result<(), impl std::fmt::Display>, action: &str) -> bool {
    match result {
        Ok(()) => true,
        Err(err) => {
            tracing::error!("failed to {action}: {err}");
            false
        }
    }
}

/// Queues a newly created window when its creation event was sent successfully.
///
/// A failed send drops `window` so the matching pending context resolves to a
/// cancellation error.
#[cfg(any(target_env = "ohos", test))]
fn dispatch_new_window<W>(
    send_result: Result<(), impl std::fmt::Display>,
    window: W,
    push: impl FnOnce(W),
) -> bool {
    let sent = report_send_event(send_result, "create window");
    if sent {
        push(window);
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::{Context, Poll};

    fn poll_once<F: Future>(future: F) -> Poll<F::Output> {
        let waker = futures_util::task::noop_waker_ref();
        let mut context = Context::from_waker(waker);
        let mut future = Box::pin(future);
        future.as_mut().poll(&mut context)
    }

    /// UT for `PendingDesktopContext::try_resolve` and `IntoFuture` on a dropped sender.
    /// # Brief: canceled window creation resolves to `Err(Canceled)` via `try_resolve`
    /// and panics through `IntoFuture`.
    #[test]
    fn ut_pending_desktop_context_try_resolve_returns_err_when_canceled() {
        let (sender, receiver) = futures_channel::oneshot::channel::<DesktopContext>();
        drop(sender);
        let pending = PendingDesktopContext { receiver };
        assert!(matches!(
            poll_once(pending.try_resolve()),
            Poll::Ready(Err(_canceled))
        ));

        let (sender, receiver) = futures_channel::oneshot::channel::<DesktopContext>();
        drop(sender);
        let pending = PendingDesktopContext { receiver };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            poll_once(pending.into_future())
        }));
        assert!(
            outcome.is_err(),
            "awaiting a canceled pending context must panic"
        );
    }

    /// UT for `PendingDesktopContext::resolve` panic and pending states.
    /// # Brief: `resolve` panics when creation was canceled, and a live sender
    /// leaves `try_resolve` pending.
    #[test]
    fn ut_pending_desktop_context_resolve_panics_when_canceled() {
        let (sender, receiver) = futures_channel::oneshot::channel::<DesktopContext>();
        drop(sender);
        let pending = PendingDesktopContext { receiver };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            poll_once(pending.resolve())
        }));
        assert!(
            outcome.is_err(),
            "resolve on a canceled pending context must panic"
        );

        let (sender, receiver) = futures_channel::oneshot::channel::<DesktopContext>();
        let pending = PendingDesktopContext { receiver };
        assert!(matches!(poll_once(pending.try_resolve()), Poll::Pending));
        drop(sender);
    }

    /// UT for `drag_outcome` on a fullscreen window.
    /// # Brief: a fullscreen window succeeds without invoking the drag closure.
    #[test]
    fn ut_drag_outcome_fullscreen_is_noop() {
        let mut called = false;
        let result = drag_outcome(true, || {
            called = true;
            Err("should not run".to_string())
        });
        assert_eq!(result, Ok(()));
        assert!(!called);
    }

    /// UT for `drag_outcome` error propagation.
    /// # Brief: drag errors are prefixed and success passes through.
    #[test]
    fn ut_drag_outcome_propagates_error_with_prefix() {
        assert_eq!(
            drag_outcome(false, || Err("denied".to_string())),
            Err("failed to drag window: denied".to_string())
        );
        assert_eq!(drag_outcome(false, || Ok(())), Ok(()));
    }

    /// UT for the print error message helper.
    /// # Brief: the print modal error is prefixed exactly once.
    #[test]
    fn ut_try_print_error_message() {
        assert_eq!(print_error_message("x"), "Open print modal failed: x");
        assert_eq!(zoom_error_message("y"), "Set webview zoom failed: y");
    }

    /// UT for `report_send_event`.
    /// # Brief: successful sends return true and failed sends return false.
    #[test]
    fn ut_report_send_event_ok_and_err() {
        assert!(report_send_event(Ok::<(), &str>(()), "test action"));
        assert!(!report_send_event(Err::<(), &str>("boom"), "test action"));
    }

    /// UT for `dispatch_new_window`.
    /// # Brief: windows are queued only when the creation event was sent successfully.
    #[test]
    fn ut_dispatch_new_window_success_and_failure() {
        let mut pushed = Vec::new();
        assert!(dispatch_new_window(Ok::<(), &str>(()), 1u32, |window| {
            pushed.push(window)
        }));
        assert_eq!(pushed, vec![1]);

        let mut pushed = Vec::new();
        assert!(!dispatch_new_window(
            Err::<(), &str>("boom"),
            2u32,
            |window| pushed.push(window)
        ));
        assert!(pushed.is_empty());
    }

    /// UT for the pending window cancellation path.
    /// # Brief: dropping a pending window after a failed send resolves `try_resolve` to `Err(Canceled)`.
    #[test]
    fn ut_new_window_send_failure_cancels_pending() {
        let (window, pending) = PendingWebview::new(
            VirtualDom::new(|| Ok(dioxus_core::VNode::placeholder())),
            Config::default(),
        );
        let mut pushed = Vec::new();
        let sent = dispatch_new_window(Err::<(), &str>("closed"), window, |window| {
            pushed.push(window)
        });
        assert!(!sent);
        assert!(pushed.is_empty());
        assert!(matches!(
            poll_once(pending.try_resolve()),
            Poll::Ready(Err(_canceled))
        ));
    }

    /// UT for `fullscreen_target` without a monitor.
    /// # Brief: entering fullscreen falls back to borderless on the primary
    /// display; leaving fullscreen always returns `None`.
    #[test]
    fn ut_fullscreen_target_without_monitor_falls_back_to_borderless_none() {
        assert_eq!(
            fullscreen_target(true, None),
            Some(WryFullscreen::Borderless(None))
        );
        assert_eq!(fullscreen_target(false, None), None);
    }

    /// UT for `fullscreen_target` with a real monitor handle when available.
    #[test]
    fn ut_fullscreen_target_with_monitor_uses_monitor() {
        #[cfg(target_os = "windows")]
        let event_loop = {
            use tao::platform::windows::EventLoopBuilderExtWindows;
            tao::event_loop::EventLoopBuilder::<()>::new()
                .with_any_thread(true)
                .build()
        };
        #[cfg(not(target_os = "windows"))]
        let event_loop = tao::event_loop::EventLoop::<()>::new();
        let Some(monitor) = event_loop.primary_monitor() else {
            return;
        };
        assert_eq!(
            fullscreen_target(true, Some(monitor.clone())),
            Some(WryFullscreen::Borderless(Some(monitor.clone())))
        );
        assert_eq!(fullscreen_target(false, Some(monitor)), None);
    }
}
