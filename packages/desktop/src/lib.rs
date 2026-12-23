#![doc = include_str!("readme.md")]
#![doc(html_logo_url = "https://avatars.githubusercontent.com/u/79236386")]
#![doc(html_favicon_url = "https://avatars.githubusercontent.com/u/79236386")]
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![allow(unexpected_cfgs)]

/// Pure accelerator parsing, OHOS keycode mapping and InputKit error classification.
#[cfg(any(target_env = "ohos", test))]
mod accelerator;
mod android_sync_lock;
mod app;
mod assets;
/// OHOS autostart settings.
#[cfg(any(target_env = "ohos", test))]
pub mod autostart;
/// System clipboard read/write, clear and graceful permission degradation.
#[cfg(any(target_env = "ohos", test))]
pub mod clipboard;
mod config;
/// OHOS deep-link URIs and startup want parameters.
#[cfg(any(target_env = "ohos", test))]
pub mod deep_link;
/// Pure OHOS deep-link model types.
#[cfg(any(target_env = "ohos", test))]
mod deep_link_model;
mod default_icon;
mod desktop_context;
mod document;
mod edits;
mod element;
mod event_handlers;
mod events;
mod ffi_ohos;
/// System file dialog options, validation and URI conversion.
pub mod file_dialog;
mod file_upload;
mod hooks;
#[cfg(any(test, all(feature = "devtools", debug_assertions)))]
mod hot_reload;
mod ipc;
/// Pure OHOS menu model, plugin wire conversion and error classification.
#[cfg(any(target_env = "ohos", test))]
mod menu_model;
/// OHOS menu runtime and menu model.
#[cfg(target_env = "ohos")]
pub mod menubar;
#[cfg(not(target_env = "ohos"))]
mod menubar;
mod mobile;
/// OHOS notification model, validation and runtime (compiled for OHOS and host tests).
#[cfg(any(target_env = "ohos", test))]
pub mod notification;
/// OHOS startup boot helpers (plugin messages, `.env` parsing, want args).
#[cfg(any(target_env = "ohos", test))]
mod ohos_boot;
/// OHOS runtime permission requests (compiled for OHOS and host tests).
#[cfg(any(target_env = "ohos", test))]
pub mod permission;
mod protocol;
mod query;
mod shortcut;
/// External URL opening and file-manager reveal.
pub mod url;
mod util;
mod waker;
mod webview;
/// OHOS window operation mapping and window state conversion (compiled for OHOS and host tests).
#[cfg(any(target_env = "ohos", test))]
pub mod window_ops;

// mobile shortcut is only supported on mobile platforms
#[cfg(any(target_os = "ios", target_os = "android"))]
mod mobile_shortcut;

/// The main entrypoint for this crate
#[cfg(not(target_env = "ohos"))]
#[path = "launch.rs"]
pub mod launch;

/// The main entrypoint for this crate on OHOS
#[cfg(target_env = "ohos")]
#[path = "launch_ohos.rs"]
pub mod launch;

// Reexport tao and wry, might want to re-export other important things
pub use tao;
pub use tao::dpi::{LogicalPosition, LogicalSize};
pub use tao::event::WindowEvent;
pub use tao::window::WindowBuilder;
pub use wry;
// Reexport muda only if we are on desktop platforms that support menus
#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub use muda;
/// OHOS re-exports the fork under the same `muda` name as desktop builds.
#[cfg(target_env = "ohos")]
pub use muda_ohos as muda;

// Tray icon
#[cfg(all(
    any(target_os = "windows", target_os = "linux", target_os = "macos"),
    not(target_env = "ohos")
))]
pub mod trayicon;
/// OHOS status bar tray icon runtime.
#[cfg(target_env = "ohos")]
pub mod trayicon;

// Public exports
pub use assets::AssetRequest;
pub use config::{Config, WindowCloseBehaviour};
pub use default_icon::{default_icon, icon_from_memory, icon_from_path};
pub use desktop_context::{
    window, DesktopContext, DesktopService, PendingDesktopContext, PendingWindowError,
    WeakDesktopContext,
};
pub use event_handlers::WryEventHandler;
pub use hooks::*;
pub use ipc::UserWindowEvent;
pub use shortcut::{HotKeyState, ShortcutHandle, ShortcutRegistryError};

/// OHOS accelerator types.
#[cfg(target_env = "ohos")]
pub use accelerator::{
    Accelerator, AcceleratorError, AcceleratorKey, AcceleratorModifiers, Code, HotkeySpecData,
    ShortcutFailure,
};
/// OHOS global shortcut types.
#[cfg(target_env = "ohos")]
pub use shortcut::{
    supports_key_release, GlobalHotKeyEvent, GlobalHotKeyManager, HotKey, HotkeyError,
};
#[cfg(any(target_env = "ohos", test))]
pub use window_ops::{
    background_color_argb, feature_support, operation_support, restore_action, state_from_flags,
    title_support, FeatureSupport, RestoreAction, WindowFeature, WindowKind, WindowOp,
    WindowOpError, WindowOpSupport, WindowState,
};
pub use wry::RequestAsyncResponder;
