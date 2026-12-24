use serde::{Deserialize, Serialize};
use tao::window::WindowId;

/// Events delivered to the desktop application event loop.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum UserWindowEvent {
    /// A global hotkey event
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    GlobalHotKeyEvent(global_hotkey::GlobalHotKeyEvent),

    /// A menu bar event from `muda`.
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    MudaMenuEvent(muda::MenuEvent),

    /// A tray icon event.
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    TrayIconEvent(tray_icon::TrayIconEvent),

    /// A tray icon menu event.
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    TrayMenuEvent(tray_icon::menu::MenuEvent),

    /// An OHOS menu click or open event.
    #[cfg(target_env = "ohos")]
    OhosMenuEvent(crate::menubar::MenuEvent),

    /// An OHOS status bar icon click event.
    #[cfg(target_env = "ohos")]
    OhosTrayIconEvent(crate::trayicon::legacy::TrayIconEvent),

    /// An OHOS status bar menu click event.
    #[cfg(target_env = "ohos")]
    OhosTrayMenuEvent(crate::trayicon::legacy::TrayMenuEvent),

    /// An OHOS global hotkey event.
    #[cfg(target_env = "ohos")]
    OhosHotKey(crate::shortcut::GlobalHotKeyEvent),

    /// An OHOS deep-link event delivered for startup and runtime links.
    ///
    /// Startup links come from the initial want via `deep_link::take_pending_event`
    /// during `Init`. Runtime links arrive as tao `Event::Opened { urls }`,
    /// are deduplicated by `deep_link::note_runtime_opened`, and are pushed
    /// from `App::tick`. `deep_link::latest_uri()` polling remains available
    /// for compatibility.
    #[cfg(target_env = "ohos")]
    OhosDeepLink(crate::deep_link::DeepLinkEvent),

    /// Poll the virtualdom
    Poll(WindowId),

    /// Handle an ipc message eminating from the window.postMessage of a given webview
    Ipc {
        /// The window that sent the IPC message.
        id: WindowId,
        /// The decoded IPC message.
        msg: IpcMessage,
    },

    /// Handle a hotreload event, basically telling us to update our templates
    #[cfg(all(feature = "devtools", debug_assertions))]
    HotReloadEvent(dioxus_devtools::DevserverMsg),

    // Windows-only drag-n-drop fix events.
    /// A Windows drag-and-drop completion event.
    #[cfg(target_os = "windows")]
    WindowsDragDrop(WindowId),
    /// A Windows drag-and-drop hover event with cursor position.
    #[cfg(target_os = "windows")]
    WindowsDragOver(WindowId, i32, i32),
    /// A Windows drag-and-drop leave event.
    #[cfg(target_os = "windows")]
    WindowsDragLeave(WindowId),

    /// Create a new window
    NewWindow,

    /// Close a given window (could be any window!)
    CloseWindow(WindowId),

    /// Gracefully shutdown the entire app.
    ///
    /// Only available on non-OHOS targets: OpenHarmony exits through the
    /// Ability lifecycle rather than a `Shutdown` user event, so the variant
    /// and its match arms are not compiled there.
    #[cfg(not(target_env = "ohos"))]
    Shutdown,
}

/// A message struct that manages the communication between the webview and the eventloop code
///
/// This needs to be serializable across the JS boundary, so the method names and structs are sensitive.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct IpcMessage {
    method: String,
    params: serde_json::Value,
}

/// A set of known messages that we need to respond to
#[derive(Deserialize, Serialize, Debug, Clone)]
pub enum IpcMethod<'a> {
    UserEvent,
    Query,
    BrowserOpen,
    Initialize,
    Other(&'a str),
}

impl IpcMessage {
    pub(crate) fn method(&self) -> IpcMethod<'_> {
        match self.method.as_str() {
            "user_event" => IpcMethod::UserEvent,
            "query" => IpcMethod::Query,
            "browser_open" => IpcMethod::BrowserOpen,
            "initialize" => IpcMethod::Initialize,
            _ => IpcMethod::Other(&self.method),
        }
    }

    pub(crate) fn params(self) -> serde_json::Value {
        self.params
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for `UserWindowEvent::Shutdown` on non-OHOS targets.
    /// # Brief: the Shutdown variant exists and can be matched outside OHOS.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    fn ut_shutdown_variant_exists() {
        let event = UserWindowEvent::Shutdown;
        assert!(matches!(event, UserWindowEvent::Shutdown));
    }

    /// Source assertion that `Shutdown` is non-OHOS only and OHOS has no match arm.
    /// # Brief: the variant is gated with `#[cfg(not(target_env = "ohos"))]` and
    /// `launch_ohos.rs` does not reference it.
    #[test]
    fn ut_shutdown_variant_is_non_ohos_only_source() {
        let production = include_str!("ipc.rs").split("#[cfg(test)]").next().unwrap();
        let idx = production.find("    Shutdown,").unwrap();
        let before = production[..idx].trim_end();
        assert!(
            before.ends_with("#[cfg(not(target_env = \"ohos\"))]"),
            "Shutdown must be gated to non-OHOS targets: {before}"
        );
        let launch = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!launch.contains("UserWindowEvent::Shutdown"));
    }

    /// Source assertion for deep-link docs covering startup and runtime delivery.
    /// # Brief: docs describe startup and runtime (tao `Event::Opened`) delivery,
    /// `deep_link.rs` documents `latest_uri` compatibility, and the OHOS event loop
    /// arm documents who delivers the event.
    #[test]
    fn ut_deep_link_startup_only_docs_source() {
        let ipc = include_str!("ipc.rs").split("#[cfg(test)]").next().unwrap();
        let doc_start = ipc.find("/// An OHOS deep-link").unwrap();
        let doc_end = ipc[doc_start..].find("OhosDeepLink(").unwrap() + doc_start;
        let doc = &ipc[doc_start..doc_end];
        assert!(doc.contains("startup"), "doc: {doc}");
        assert!(doc.contains("runtime"), "doc: {doc}");
        assert!(doc.contains("Opened"), "doc: {doc}");
        assert!(doc.contains("latest_uri"), "doc: {doc}");

        let deep_link = include_str!("deep_link.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(deep_link.contains("latest_uri"));
        assert!(deep_link.contains("compatibility"));
        assert!(deep_link.contains("startup"));
        assert!(deep_link.contains("runtime"));
        assert!(deep_link.contains("Event::Opened"));
        assert!(!deep_link.contains("send_event(UserWindowEvent::OhosDeepLink"));

        let launch = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let arm_start = launch
            .find("UserWindowEvent::OhosDeepLink(_) => {}")
            .unwrap();
        let comment_start = launch[..arm_start].rfind("// Delivered").unwrap();
        let comment = &launch[comment_start..arm_start];
        assert!(comment.contains("app.tick"), "comment: {comment}");
        assert!(comment.contains("apply_event"), "comment: {comment}");
    }
}
