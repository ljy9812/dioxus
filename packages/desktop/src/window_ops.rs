//! OHOS window operation mapping and window state conversion.
//!
//! This module is compiled for OpenHarmony and host unit tests. The pure types
//! and conversion functions can be unit tested on the host. The runtime glue
//! (`kind_of`, `state_of`, `perform`, `set_title`) is only compiled for
//! OpenHarmony and drives the tao window API and `WindowExtOpenHarmony`.

use std::fmt;

use tao::window::WindowAttributes;

/// The tao window id of the main UIAbility window.
pub(crate) const MAIN_WINDOW_ID: i64 = 0;

/// Returns whether `window_id` identifies the main UIAbility window.
pub(crate) fn is_main_window_id(window_id: Option<i64>) -> bool {
    window_id == Some(MAIN_WINDOW_ID)
}

/// The OpenHarmony window kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// A window backed by a UIAbility container (the first window must be this kind).
    UiAbility,
    /// A sub-window created inside the existing UIAbility container.
    SubWindow,
}

impl WindowKind {
    /// Returns the stable label of this window kind (`UIAbility` or `SubWindow`).
    pub fn as_str(self) -> &'static str {
        match self {
            WindowKind::UiAbility => "UIAbility",
            WindowKind::SubWindow => "SubWindow",
        }
    }
}

/// The resolved state of an OpenHarmony window.
///
/// This state only describes minimized, maximized and fullscreen flags.
/// Window visibility is expressed separately through the `Show` and `Hide`
/// operations (`WindowOp::Show` / `WindowOp::Hide`); hiding the main
/// UIAbility window routes through app-control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    /// Neither minimized, maximized nor fullscreen.
    Normal,
    /// Minimized (and not fullscreen).
    Minimized,
    /// Maximized (and not minimized or fullscreen).
    Maximized,
    /// Fullscreen (takes priority over minimized and maximized).
    Fullscreen,
}

/// The action required to restore a window from the given state.
///
/// Restore actions only clear minimized/maximized/fullscreen flags. Visibility
/// is not part of this state; use `WindowOp::Show` / `WindowOp::Hide` instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreAction {
    /// Nothing to restore.
    None,
    /// Clear the minimized flag.
    RestoreMinimized,
    /// Clear the maximized flag.
    RestoreMaximized,
    /// Exit fullscreen.
    ExitFullscreen,
}

/// An OpenHarmony window operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOp {
    /// Minimize the window.
    Minimize,
    /// Maximize the window.
    Maximize,
    /// Restore the window from its current state.
    Restore,
    /// Show the window.
    Show,
    /// Hide the window.
    Hide,
    /// Toggle the maximized state.
    ToggleMaximized,
    /// Close the window.
    Close,
}

/// Whether a window operation is supported for a given window kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOpSupport {
    /// The operation is supported.
    Supported,
    /// The operation is not supported, with a fixed reason string.
    Unsupported(&'static str),
}

/// An error returned when a window operation cannot be performed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowOpError {
    /// The operation is not supported for the given window kind.
    Unsupported {
        /// The rejected operation.
        op: WindowOp,
        /// The window kind the operation was attempted on.
        kind: WindowKind,
        /// The fixed reason why the operation is unsupported.
        reason: &'static str,
    },
    /// The operation failed at runtime (for example app-control rejected it or
    /// the main-thread `Env` was unavailable).
    Runtime {
        /// The failed operation.
        op: WindowOp,
        /// The window kind the operation was attempted on.
        kind: WindowKind,
        /// The runtime failure reason reported by the platform layer.
        reason: String,
    },
    /// Setting the window title is not supported (for example, undecorated windows).
    UnsupportedTitle(&'static str),
}

impl fmt::Display for WindowOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WindowOpError::Unsupported { op, kind, reason } => {
                write!(
                    f,
                    "unsupported window operation {op:?} on {kind:?}: {reason}"
                )
            }
            WindowOpError::Runtime { op, kind, reason } => {
                write!(f, "window operation {op:?} on {kind:?} failed: {reason}")
            }
            WindowOpError::UnsupportedTitle(reason) => {
                write!(f, "window title operation is unsupported: {reason}")
            }
        }
    }
}

impl std::error::Error for WindowOpError {}

/// An OpenHarmony window feature that is explicitly unsupported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFeature {
    /// Keeping the window always on bottom.
    AlwaysOnBottom,
    /// Setting the cursor position.
    SetCursorPosition,
    /// Persisting and restoring window state across runs.
    StatePersistence,
}

/// The support status of a window feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureSupport {
    /// The feature is not supported, with a fixed reason string.
    Unsupported(&'static str),
}

/// Resolves the window state from the minimized, maximized and fullscreen flags.
///
/// Priority: `Fullscreen > Minimized > Maximized > Normal`.
pub fn state_from_flags(minimized: bool, maximized: bool, fullscreen: bool) -> WindowState {
    if fullscreen {
        WindowState::Fullscreen
    } else if minimized {
        WindowState::Minimized
    } else if maximized {
        WindowState::Maximized
    } else {
        WindowState::Normal
    }
}

/// Returns the restore action for the given window state.
pub fn restore_action(state: WindowState) -> RestoreAction {
    match state {
        WindowState::Normal => RestoreAction::None,
        WindowState::Minimized => RestoreAction::RestoreMinimized,
        WindowState::Maximized => RestoreAction::RestoreMaximized,
        WindowState::Fullscreen => RestoreAction::ExitFullscreen,
    }
}

/// Returns whether `op` is supported for a window of the given `kind`.
///
/// Every `(WindowKind, WindowOp)` combination is reported as `Supported`.
/// Main-window `Show`/`Hide`/`Close` are routed by [`perform`] through
/// app-control (and `Close` sets `ExitWithCode` in the app layer). The
/// [`WindowOpSupport`] enum is retained for future restrictions.
pub fn operation_support(kind: WindowKind, op: WindowOp) -> WindowOpSupport {
    let _ = (kind, op);
    WindowOpSupport::Supported
}

/// Returns whether setting the window title is supported.
pub fn title_support(decorated: bool) -> WindowOpSupport {
    if decorated {
        WindowOpSupport::Supported
    } else {
        WindowOpSupport::Unsupported("window title is not displayed when decorations are disabled")
    }
}

/// Returns whether the given window feature is supported on OHOS.
pub fn feature_support(feature: WindowFeature) -> FeatureSupport {
    match feature {
        WindowFeature::AlwaysOnBottom => {
            FeatureSupport::Unsupported("always_on_bottom is a no-op on OHOS")
        }
        WindowFeature::SetCursorPosition => {
            FeatureSupport::Unsupported("set_cursor_position is not supported on OHOS")
        }
        WindowFeature::StatePersistence => {
            FeatureSupport::Unsupported("window state persistence is disabled on OHOS")
        }
    }
}

/// Maps a transparent flag and optional RGBA color to the OHOS ARGB color.
///
/// Transparent windows always map to `Some(0x00000000)`; otherwise the color is
/// packed as `0xAARRGGBB`. Mirrors tao's `rgba_to_ohos_color` rule.
pub fn background_color_argb(transparent: bool, bg: Option<(u8, u8, u8, u8)>) -> Option<u32> {
    if transparent {
        Some(0x0000_0000)
    } else {
        bg.map(|(r, g, b, a)| {
            ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
        })
    }
}

/// Converts an OHOS ARGB color into RGBA components.
pub(crate) fn argb_to_rgba(argb: u32) -> (u8, u8, u8, u8) {
    let a = (argb >> 24) as u8;
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    (r, g, b, a)
}

/// Returns the RGBA background color of an OHOS child window, if one is set.
pub(crate) fn ohos_child_background_rgba(cfg: &SubWindowConfig) -> Option<(u8, u8, u8, u8)> {
    cfg.background_color.map(argb_to_rgba)
}

/// The normalized configuration used to create an OHOS sub-window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubWindowConfig {
    pub name: String,
    /// Physical width/height, or `None` to keep system sizing (#164).
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// Physical x/y, or `None` for system placement (#164).
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub decorations: bool,
    pub transparent: bool,
    pub background_color: Option<u32>,
    pub resizable: bool,
    pub visible: bool,
    pub maximized: bool,
    pub fullscreen: bool,
}

/// Maps tao window attributes to the normalized OHOS sub-window configuration.
///
/// Only used for non-root windows. Validation order and error messages are
/// fixed: scale factor, window name, dimensions.
pub(crate) fn map_child_window_config(
    attrs: &WindowAttributes,
    scale_factor: f64,
    label: Option<&str>,
) -> Result<SubWindowConfig, String> {
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return Err("scale factor must be positive and finite".to_string());
    }

    let name = match label {
        Some(label) => {
            let trimmed = label.trim();
            if trimmed.is_empty() {
                return Err("window name must not be empty".to_string());
            }
            trimmed.to_string()
        }
        None => {
            let trimmed = attrs.title.trim();
            if trimmed.is_empty() {
                return Err("window name must not be empty".to_string());
            }
            trimmed.to_string()
        }
    };

    let (width, height) = match attrs.inner_size.as_ref() {
        Some(size) => {
            let physical = size.to_physical::<i32>(scale_factor);
            (Some(physical.width), Some(physical.height))
        }
        // Omitted size/position stay unset so the system chooses them (#164).
        None => (None, None),
    };
    if let (Some(width), Some(height)) = (width, height) {
        if width <= 0 || height <= 0 {
            return Err("window width and height must be positive".to_string());
        }
    }

    let (x, y) = match attrs.position.as_ref() {
        Some(position) => {
            let physical = position.to_physical::<i32>(scale_factor);
            (Some(physical.x), Some(physical.y))
        }
        None => (None, None),
    };

    Ok(SubWindowConfig {
        name,
        width,
        height,
        x,
        y,
        decorations: attrs.decorations,
        transparent: attrs.transparent,
        background_color: background_color_argb(attrs.transparent, attrs.background_color),
        resizable: attrs.resizable,
        visible: attrs.visible,
        maximized: attrs.maximized,
        fullscreen: attrs.fullscreen.is_some(),
    })
}

/// Returns the kind of an OpenHarmony window.
#[cfg(target_env = "ohos")]
pub fn kind_of(window: &tao::window::Window) -> WindowKind {
    use tao::platform::ohos::{OHOSWindowKind, WindowExtOpenHarmony as _};
    match window.window_kind() {
        OHOSWindowKind::UIAbility => WindowKind::UiAbility,
        OHOSWindowKind::SubWindow => WindowKind::SubWindow,
    }
}

/// Returns the resolved state of an OpenHarmony window.
#[cfg(target_env = "ohos")]
pub fn state_of(window: &tao::window::Window) -> WindowState {
    state_from_flags(
        window.is_minimized(),
        window.is_maximized(),
        window.fullscreen().is_some(),
    )
}

/// Performs a window operation on an OpenHarmony window.
///
/// Support is checked with [`operation_support`] first (all combinations are
/// currently supported). `Show`/`Hide` call `set_visible_checked`, which routes
/// the main UIAbility window through app-control and returns an explicit
/// runtime error when the platform refuses. `Close` calls `request_close` for
/// the main UIAbility window (terminate) and `window.close()` for sub-windows
/// and spawned UIAbility windows.
#[cfg(target_env = "ohos")]
pub fn perform(window: &tao::window::Window, op: WindowOp) -> Result<(), WindowOpError> {
    use tao::platform::ohos::WindowExtOpenHarmony as _;

    let kind = kind_of(window);
    if let WindowOpSupport::Unsupported(reason) = operation_support(kind, op) {
        return Err(WindowOpError::Unsupported { op, kind, reason });
    }

    match op {
        WindowOp::Minimize => window.set_minimized(true),
        WindowOp::Maximize => window.set_maximized(true),
        WindowOp::Restore => match restore_action(state_of(window)) {
            RestoreAction::RestoreMinimized => window.set_minimized(false),
            RestoreAction::RestoreMaximized => window.set_maximized(false),
            RestoreAction::ExitFullscreen => window.set_fullscreen(None),
            RestoreAction::None => {}
        },
        WindowOp::Show => window
            .set_visible_checked(true)
            .map_err(|reason| WindowOpError::Runtime { op, kind, reason })?,
        WindowOp::Hide => window
            .set_visible_checked(false)
            .map_err(|reason| WindowOpError::Runtime { op, kind, reason })?,
        WindowOp::ToggleMaximized => window.set_maximized(!window.is_maximized()),
        WindowOp::Close => {
            let is_main = kind == WindowKind::UiAbility && is_main_window_id(window.window_id());
            if is_main {
                window
                    .request_close()
                    .map_err(|reason| WindowOpError::Runtime { op, kind, reason })?;
            } else {
                window.close();
            }
        }
    }
    Ok(())
}

/// Sets the title of an OpenHarmony window, rejecting undecorated windows.
#[cfg(target_env = "ohos")]
pub fn set_title(window: &tao::window::Window, title: &str) -> Result<(), WindowOpError> {
    match title_support(window.is_decorated()) {
        WindowOpSupport::Supported => {
            window.set_title(title);
            Ok(())
        }
        WindowOpSupport::Unsupported(reason) => Err(WindowOpError::UnsupportedTitle(reason)),
    }
}

/// Converts a [`WindowKind`] into the tao OpenHarmony window kind.
#[cfg(target_env = "ohos")]
pub(crate) fn to_ohos_window_kind(kind: WindowKind) -> tao::platform::ohos::OHOSWindowKind {
    match kind {
        WindowKind::UiAbility => tao::platform::ohos::OHOSWindowKind::UIAbility,
        WindowKind::SubWindow => tao::platform::ohos::OHOSWindowKind::SubWindow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tao::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
    use tao::window::{Fullscreen, WindowBuilder};

    fn attrs() -> tao::window::WindowAttributes {
        WindowBuilder::new()
            .with_title("t")
            .with_inner_size(LogicalSize::new(100.0, 100.0))
            .with_position(LogicalPosition::new(10.0, 20.0))
            .window
    }

    #[test]
    fn window_kind_labels_are_stable() {
        assert_eq!(WindowKind::UiAbility.as_str(), "UIAbility");
        assert_eq!(WindowKind::SubWindow.as_str(), "SubWindow");
    }

    /// UT for `WindowOpError` display messages.
    /// # Brief: unsupported operations, unsupported titles and main-window close format stable messages.
    #[test]
    fn ut_window_op_error_display() {
        let unsupported = WindowOpError::Unsupported {
            op: WindowOp::Hide,
            kind: WindowKind::UiAbility,
            reason: "the main UIAbility window has no window-level hide API",
        };
        assert_eq!(
            unsupported.to_string(),
            "unsupported window operation Hide on UiAbility: the main UIAbility window has no \
             window-level hide API"
        );

        let title = WindowOpError::UnsupportedTitle(
            "window title is not displayed when decorations are disabled",
        );
        assert_eq!(
            title.to_string(),
            "window title operation is unsupported: window title is not displayed when \
             decorations are disabled"
        );

        let close = WindowOpError::Unsupported {
            op: WindowOp::Close,
            kind: WindowKind::UiAbility,
            reason: "closing the main UIAbility window must go through the app close event path",
        };
        assert_eq!(
            close.to_string(),
            "unsupported window operation Close on UiAbility: closing the main UIAbility window \
             must go through the app close event path"
        );

        let as_error: &dyn std::error::Error = &close;
        assert_eq!(as_error.to_string(), close.to_string());
    }

    #[test]
    fn state_from_flags_covers_all_combinations() {
        let cases = [
            ((false, false, false), WindowState::Normal),
            ((false, true, false), WindowState::Maximized),
            ((true, false, false), WindowState::Minimized),
            ((true, true, false), WindowState::Minimized),
            ((false, false, true), WindowState::Fullscreen),
            ((false, true, true), WindowState::Fullscreen),
            ((true, false, true), WindowState::Fullscreen),
            ((true, true, true), WindowState::Fullscreen),
        ];
        for ((minimized, maximized, fullscreen), expected) in cases {
            assert_eq!(
                state_from_flags(minimized, maximized, fullscreen),
                expected,
                "flags=({minimized},{maximized},{fullscreen})"
            );
        }
    }

    #[test]
    fn restore_action_maps_every_state() {
        assert_eq!(restore_action(WindowState::Normal), RestoreAction::None);
        assert_eq!(
            restore_action(WindowState::Minimized),
            RestoreAction::RestoreMinimized
        );
        assert_eq!(
            restore_action(WindowState::Maximized),
            RestoreAction::RestoreMaximized
        );
        assert_eq!(
            restore_action(WindowState::Fullscreen),
            RestoreAction::ExitFullscreen
        );
    }

    /// UT for `operation_support` full 2x7 matrix.
    /// # Brief: every `(WindowKind, WindowOp)` combination is supported; main
    /// window Hide/Show/Close are routed by `perform` to app-control.
    #[test]
    fn ut_operation_support_matrix() {
        let ops = [
            WindowOp::Minimize,
            WindowOp::Maximize,
            WindowOp::Restore,
            WindowOp::Show,
            WindowOp::Hide,
            WindowOp::ToggleMaximized,
            WindowOp::Close,
        ];
        for op in ops {
            assert_eq!(
                operation_support(WindowKind::SubWindow, op),
                WindowOpSupport::Supported,
                "SubWindow op={op:?}"
            );
            assert_eq!(
                operation_support(WindowKind::UiAbility, op),
                WindowOpSupport::Supported,
                "UiAbility op={op:?}"
            );
        }
    }

    #[test]
    fn ut_window_op_error_runtime_display() {
        let runtime = WindowOpError::Runtime {
            op: WindowOp::Hide,
            kind: WindowKind::UiAbility,
            reason: "main-thread Env unavailable".to_string(),
        };
        let rendered = runtime.to_string();
        assert_eq!(
            rendered,
            "window operation Hide on UiAbility failed: main-thread Env unavailable"
        );
        assert!(rendered.contains("Hide"));
        assert!(rendered.contains("UiAbility"));
        assert!(rendered.contains("main-thread Env unavailable"));
        let cloned = runtime.clone();
        assert_eq!(cloned, runtime);
        let as_error: &dyn std::error::Error = &runtime;
        assert_eq!(as_error.to_string(), rendered);
    }

    /// UT for `is_main_window_id` boundaries and the `MAIN_WINDOW_ID` constant.
    /// # Brief: only `Some(0)` is the main window; extremes and `None` are not.
    #[test]
    fn ut_is_main_window_id_matrix() {
        assert_eq!(MAIN_WINDOW_ID, 0);
        assert!(is_main_window_id(Some(MAIN_WINDOW_ID)));
        assert!(is_main_window_id(Some(0)));
        assert!(!is_main_window_id(Some(1)));
        assert!(!is_main_window_id(Some(-1)));
        assert!(!is_main_window_id(Some(i64::MAX)));
        assert!(!is_main_window_id(Some(i64::MIN)));
        assert!(!is_main_window_id(None));
    }

    /// Source assertion that the main window id is centralized.
    /// # Brief: app.rs uses `is_main_window_id` and neither app.rs nor menu_model.rs
    /// hardcodes `Some(0)` for the main window id.
    #[test]
    fn ut_main_window_id_references_centralized_source() {
        let app = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        assert!(app.contains("is_main_window_id("));
        assert!(!app.contains("window_id() == Some(0)"));
        let menu = include_str!("menu_model.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(menu.contains("Some(MAIN_WINDOW_ID)"));
        assert!(!menu.contains("Some(0)"));
    }

    /// Source assertion for `perform`/`operation_support` routing consistency.
    /// # Brief: `perform` checks `operation_support` before matching; Show/Hide
    /// call `set_visible_checked`, main-window Close calls `request_close`, and
    /// sub-window Close calls `window.close()`. The removed
    /// `MainWindowCloseRequiresAppEvent` variant has no leftover references.
    #[test]
    fn ut_window_ops_close_support_consistency_source() {
        let production = include_str!("window_ops.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("MainWindowCloseRequiresAppEvent"));
        assert!(!production.contains("main window close must be routed"));

        let start = production.find("pub fn perform(").unwrap();
        let end = production.find("pub fn set_title(").unwrap();
        let body = &production[start..end];
        let support_check = body.find("operation_support(kind, op)").unwrap();
        let match_op = body.find("match op {").unwrap();
        assert!(support_check < match_op);

        assert!(body.contains("set_visible_checked(true)"));
        assert!(body.contains("set_visible_checked(false)"));
        assert!(body.contains("request_close()"));
        assert!(body.contains("window.close()"));
        assert!(body.contains("is_main_window_id("));
        assert!(body.contains("WindowOpError::Runtime"));
        assert!(body.contains(".map_err("));
    }

    #[test]
    fn ut_window_state_visibility_semantics_source() {
        let production = include_str!("window_ops.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production
            .find("/// The resolved state of an OpenHarmony window.")
            .unwrap();
        let end = production.find("pub enum WindowOp").unwrap();
        let docs = &production[start..end];
        assert!(docs.contains("visibility"));
        assert!(docs.contains("`Show`"));
        assert!(docs.contains("`Hide`"));
    }

    /// UT for `title_support` and title error display.
    /// # Brief: decorated windows support titles while undecorated windows return the fixed unsupported message.
    #[test]
    fn ut_title_support_and_error_display() {
        assert_eq!(title_support(true), WindowOpSupport::Supported);
        let expected = "window title is not displayed when decorations are disabled";
        assert_eq!(title_support(false), WindowOpSupport::Unsupported(expected));
        assert_eq!(
            WindowOpError::UnsupportedTitle(expected).to_string(),
            format!("window title operation is unsupported: {expected}")
        );
    }

    /// UT for `feature_support`.
    /// # Brief: each unsupported OHOS window feature reports its fixed message.
    #[test]
    fn ut_feature_support_messages() {
        assert_eq!(
            feature_support(WindowFeature::AlwaysOnBottom),
            FeatureSupport::Unsupported("always_on_bottom is a no-op on OHOS")
        );
        assert_eq!(
            feature_support(WindowFeature::SetCursorPosition),
            FeatureSupport::Unsupported("set_cursor_position is not supported on OHOS")
        );
        assert_eq!(
            feature_support(WindowFeature::StatePersistence),
            FeatureSupport::Unsupported("window state persistence is disabled on OHOS")
        );
    }

    /// UT for `map_child_window_config` validation ordering and messages.
    /// # Brief: scale factor is checked first, then window name, then dimensions, each with its exact message.
    #[test]
    fn ut_map_child_window_config_validation_order_and_messages() {
        let attrs = WindowBuilder::new()
            .with_title("   ")
            .with_inner_size(LogicalSize::new(0.0, 0.0))
            .window;
        assert_eq!(
            map_child_window_config(&attrs, 0.0, Some("   ")).unwrap_err(),
            "scale factor must be positive and finite"
        );
        assert_eq!(
            map_child_window_config(&attrs, 1.0, Some("   ")).unwrap_err(),
            "window name must not be empty"
        );

        let attrs = WindowBuilder::new()
            .with_title("ok")
            .with_inner_size(LogicalSize::new(0.0, 10.0))
            .window;
        assert_eq!(
            map_child_window_config(&attrs, 1.0, Some("ok")).unwrap_err(),
            "window width and height must be positive"
        );
    }

    #[test]
    fn child_window_config_maps_logical_size_at_scale() {
        let attrs = WindowBuilder::new()
            .with_title("logical")
            .with_inner_size(LogicalSize::new(320.0, 240.0))
            .with_position(LogicalPosition::new(10.0, 20.0))
            .window;
        let mapped = map_child_window_config(&attrs, 2.0, Some("logical")).unwrap();
        assert_eq!((mapped.width, mapped.height), (Some(640), Some(480)));
        assert_eq!((mapped.x, mapped.y), (Some(20), Some(40)));

        let attrs = WindowBuilder::new()
            .with_title("logical")
            .with_inner_size(LogicalSize::new(200.0, 100.0))
            .with_position(LogicalPosition::new(10.0, 20.0))
            .window;
        let mapped = map_child_window_config(&attrs, 1.5, Some("logical")).unwrap();
        assert_eq!((mapped.width, mapped.height), (Some(300), Some(150)));
    }

    #[test]
    fn child_window_config_keeps_physical_size() {
        let attrs = WindowBuilder::new()
            .with_title("physical")
            .with_inner_size(PhysicalSize::new(1280u32, 720u32))
            .with_position(PhysicalPosition::new(30i32, 40i32))
            .window;
        let mapped = map_child_window_config(&attrs, 2.0, Some("physical")).unwrap();
        assert_eq!((mapped.width, mapped.height), (Some(1280), Some(720)));
        assert_eq!((mapped.x, mapped.y), (Some(30), Some(40)));
    }

    #[test]
    fn child_window_config_leaves_unset_bounds_to_the_system() {
        let attrs = WindowBuilder::new().with_title("defaults").window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("defaults")).unwrap();
        // Unspecified axes stay `None` so the OS picks size/placement (#164).
        assert_eq!((mapped.width, mapped.height), (None, None));
        assert_eq!((mapped.x, mapped.y), (None, None));
        assert!(!mapped.fullscreen);
    }

    #[test]
    fn child_window_config_uses_label_then_title() {
        let attrs = WindowBuilder::new().with_title("T").window;
        let mapped = map_child_window_config(&attrs, 1.0, Some(" popup ")).unwrap();
        assert_eq!(mapped.name, "popup");

        let attrs = WindowBuilder::new().with_title(" My Window ").window;
        let mapped = map_child_window_config(&attrs, 1.0, None).unwrap();
        assert_eq!(mapped.name, "My Window");
    }

    #[test]
    fn child_window_config_rejects_empty_name() {
        let attrs = WindowBuilder::new().with_title("T").window;
        assert_eq!(
            map_child_window_config(&attrs, 1.0, Some("   ")).unwrap_err(),
            "window name must not be empty"
        );

        let attrs = WindowBuilder::new().with_title("   ").window;
        assert_eq!(
            map_child_window_config(&attrs, 1.0, None).unwrap_err(),
            "window name must not be empty"
        );
    }

    #[test]
    fn child_window_config_rejects_non_positive_dimensions() {
        for size in [
            LogicalSize::new(0.0, 100.0),
            LogicalSize::new(100.0, 0.0),
            LogicalSize::new(-10.0, 100.0),
            LogicalSize::new(100.0, -1.0),
        ] {
            let attrs = WindowBuilder::new()
                .with_title("bad-size")
                .with_inner_size(size)
                .window;
            assert_eq!(
                map_child_window_config(&attrs, 1.0, Some("bad-size")).unwrap_err(),
                "window width and height must be positive",
                "size={size:?}"
            );
        }
    }

    #[test]
    fn child_window_config_rejects_invalid_scale() {
        let attrs = attrs();
        for scale in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
            assert_eq!(
                map_child_window_config(&attrs, scale, Some("scale")).unwrap_err(),
                "scale factor must be positive and finite",
                "scale={scale}"
            );
        }
    }

    #[test]
    fn child_window_config_maps_background_color_and_transparency() {
        assert_eq!(
            background_color_argb(true, Some((255, 128, 0, 200))),
            Some(0x00000000)
        );
        assert_eq!(background_color_argb(true, None), Some(0x00000000));
        assert_eq!(
            background_color_argb(false, Some((255, 128, 0, 200))),
            Some(0xC8FF8000)
        );
        assert_eq!(background_color_argb(false, None), None);

        let attrs = WindowBuilder::new()
            .with_title("transparent")
            .with_transparent(true)
            .with_background_color((255, 128, 0, 200))
            .window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("transparent")).unwrap();
        assert!(mapped.transparent);
        assert_eq!(mapped.background_color, Some(0x00000000));

        let attrs = WindowBuilder::new()
            .with_title("opaque")
            .with_transparent(false)
            .with_background_color((255, 128, 0, 200))
            .window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("opaque")).unwrap();
        assert!(!mapped.transparent);
        assert_eq!(mapped.background_color, Some(0xC8FF8000));

        let attrs = WindowBuilder::new().with_title("none").window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("none")).unwrap();
        assert!(!mapped.transparent);
        assert_eq!(mapped.background_color, None);
    }

    #[test]
    fn child_window_config_preserves_flags() {
        let attrs = WindowBuilder::new()
            .with_title("flags")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_visible(false)
            .with_maximized(true)
            .with_fullscreen(Some(Fullscreen::Borderless(None)))
            .window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("flags")).unwrap();
        assert!(!mapped.decorations);
        assert!(mapped.transparent);
        assert!(!mapped.resizable);
        assert!(!mapped.visible);
        assert!(mapped.maximized);
        assert!(mapped.fullscreen);

        let attrs = WindowBuilder::new()
            .with_title("flags-default")
            .with_decorations(true)
            .with_transparent(false)
            .with_resizable(true)
            .with_visible(true)
            .with_maximized(false)
            .window;
        let mapped = map_child_window_config(&attrs, 1.0, Some("flags-default")).unwrap();
        assert!(mapped.decorations);
        assert!(!mapped.transparent);
        assert!(mapped.resizable);
        assert!(mapped.visible);
        assert!(!mapped.maximized);
        assert!(!mapped.fullscreen);
    }

    /// UT for `argb_to_rgba`.
    /// # Brief: packed ARGB values split into red, green, blue and alpha components.
    #[test]
    fn ut_argb_to_rgba_components() {
        assert_eq!(argb_to_rgba(0xC8FF8000), (0xFF, 0x80, 0x00, 0xC8));
        assert_eq!(argb_to_rgba(0x00000000), (0, 0, 0, 0));
        assert_eq!(argb_to_rgba(0x11223344), (0x22, 0x33, 0x44, 0x11));
    }

    /// UT for `ohos_child_background_rgba`.
    /// # Brief: absent colors map to None and present ARGB colors map to RGBA components.
    #[test]
    fn ut_ohos_child_background_rgba_variants() {
        let base = SubWindowConfig {
            name: "popup".into(),
            width: None,
            height: None,
            x: None,
            y: None,
            decorations: true,
            transparent: false,
            background_color: None,
            resizable: true,
            visible: true,
            maximized: false,
            fullscreen: false,
        };
        assert_eq!(ohos_child_background_rgba(&base), None);

        let colored = SubWindowConfig {
            background_color: Some(0xC8FF8000),
            ..base
        };
        assert_eq!(
            ohos_child_background_rgba(&colored),
            Some((0xFF, 0x80, 0x00, 0xC8))
        );
    }

    /// Source assertion for allow hygiene in window_ops.rs.
    /// # Brief: the module is compiled only for OHOS or tests, so no allow(dead_code)/allow(unused) attributes remain.
    #[test]
    fn ut_no_unjustified_allow_in_p2_scope_source() {
        let production = include_str!("window_ops.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(
            !production.contains("allow(dead_code)"),
            "window_ops.rs still has allow(dead_code)"
        );
        assert!(
            !production.contains("allow(unused)"),
            "window_ops.rs still has allow(unused)"
        );
    }
}
