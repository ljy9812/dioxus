//! Tray icon support for desktop and OpenHarmony.
//!
//! Desktop builds use `tray-icon` directly. On OHOS the fork is re-exported
//! under the same `tray_icon` alias and driven through the shared status bar
//! client installed by `tray_icon::set_ohos_app`; `dioxus_desktop::trayicon`
//! exposes the same types as desktop builds (`TrayIcon`, `TrayIconBuilder`,
//! `TrayIconEvent`, `menu`, ...). Legacy status bar helpers stay available
//! through the `legacy` module and the `dioxus::mobile::trayicon` compatibility
//! layer. Tray menu clicks are delivered through `use_muda_event_handler`.

use dioxus_core::{provide_context, try_consume_context, use_hook};
pub use tray_icon::*;
#[cfg(target_env = "ohos")]
pub(crate) use tray_icon_ohos as tray_icon;

/// Tray icon menu type.
pub type DioxusTrayMenu = tray_icon::menu::Menu;
/// Tray icon type.
pub type DioxusTrayIcon = tray_icon::Icon;
/// Tray icon handle type.
pub type DioxusTray = tray_icon::TrayIcon;

/// Initializes the OHOS tray icon and provides it as context.
///
/// Builds a `tray_icon::TrayIcon` with id `"main"` from the supplied `menu`
/// and `icon` (falling back to the default icon). A build failure is logged and
/// returns `None` instead of panicking.
#[cfg(target_env = "ohos")]
pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray> {
    let icon = icon.map(Ok).unwrap_or_else(crate::default_icon);

    let builder = tray_icon::TrayIconBuilder::new()
        .with_id("main")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false);

    let builder = match icon {
        Ok(icon) => builder.with_icon(icon),
        Err(err) => {
            tracing::trace!("No tray icon: {err:?}");
            builder
        }
    };

    match builder.build() {
        Ok(tray) => {
            provide_context(tray.clone());
            Some(tray)
        }
        Err(err) => {
            tracing::error!("failed to build the OHOS tray icon: {err}");
            None
        }
    }
}

/// Initializes a desktop tray icon and provides it as context.
///
/// Builds the `tray-icon` handle from `menu` and `icon` and provides it as
/// context.
#[cfg(not(target_env = "ohos"))]
pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> DioxusTray {
    let icon = icon.map(Ok).unwrap_or_else(crate::default_icon);

    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false);

    let tray = match icon {
        Ok(icon) => tray.with_icon(icon),
        Err(err) => {
            tracing::trace!("No tray icon: {:?}", err);
            tray
        }
    };

    provide_context(tray.build().expect("tray icon builder failed"))
}

/// Returns a default OHOS tray icon menu with a Quit item.
///
/// Menu construction failures are logged and leave the partially built menu in
/// place instead of panicking.
#[cfg(target_env = "ohos")]
pub fn default_tray_icon() -> DioxusTrayMenu {
    let tray_menu = tray_icon::menu::Menu::new();
    if let Err(err) = tray_menu.append_items(&[&tray_icon::menu::PredefinedMenuItem::quit(None)]) {
        tracing::warn!("failed to build the default OHOS tray menu: {err}");
    }
    tray_menu
}

/// Returns a default tray icon menu
#[cfg(not(target_env = "ohos"))]
pub fn default_tray_icon() -> DioxusTrayMenu {
    use tray_icon::menu::{Menu, PredefinedMenuItem};
    let tray_menu = Menu::new();
    tray_menu
        .append_items(&[&PredefinedMenuItem::quit(None)])
        .unwrap();
    tray_menu
}

/// Provides a hook to the tray icon
pub fn use_tray_icon() -> Option<tray_icon::TrayIcon> {
    use_hook(try_consume_context)
}

/// Pure OHOS status bar tray model, validation and error classification.
/// Compiled for OpenHarmony and host unit tests.
#[cfg(any(test, target_env = "ohos"))]
mod ohos_model {
    use crate::menu_model::{AboutMetadata, PredefinedType};
    use std::fmt;

    #[cfg(target_env = "ohos")]
    use super::tray_icon;

    /// RGBA icon data for the OHOS status bar icon.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayIconImage {
        /// RGBA pixels for light backgrounds.
        pub white: Option<Vec<u8>>,
        /// RGBA pixels for dark backgrounds.
        pub black: Option<Vec<u8>>,
        /// Icon edge size in pixels (square).
        pub size: u32,
    }

    impl TrayIconImage {
        /// Creates an icon image with the given edge size.
        pub fn new(size: u32) -> Self {
            Self {
                white: None,
                black: None,
                size,
            }
        }

        /// Attaches white RGBA data.
        pub fn with_white(mut self, white: Vec<u8>) -> Self {
            self.white = Some(white);
            self
        }

        /// Attaches black RGBA data.
        pub fn with_black(mut self, black: Vec<u8>) -> Self {
            self.black = Some(black);
            self
        }

        /// Validates icon size and RGBA lengths.
        pub fn validate(&self) -> Result<(), TrayError> {
            if self.size == 0 {
                return Err(TrayError::InvalidInput(
                    "tray icon size must be positive".to_string(),
                ));
            }
            if self.white.is_none() && self.black.is_none() {
                return Err(TrayError::InvalidInput(
                    "tray icon requires white or black RGBA data".to_string(),
                ));
            }
            let expected = u64::from(self.size)
                .checked_mul(u64::from(self.size))
                .and_then(|area| area.checked_mul(4));
            let Some(expected) = expected else {
                return Err(TrayError::InvalidInput(
                    "tray icon RGBA length must equal size * size * 4".to_string(),
                ));
            };
            for data in [self.white.as_ref(), self.black.as_ref()]
                .into_iter()
                .flatten()
            {
                if data.len() as u64 != expected {
                    return Err(TrayError::InvalidInput(
                        "tray icon RGBA length must equal size * size * 4".to_string(),
                    ));
                }
            }
            Ok(())
        }

        /// Converts the icon into an update-icon payload.
        pub fn to_update_payload(&self) -> TrayUpdateIconPayload {
            TrayUpdateIconPayload {
                white_icon: self.white.clone(),
                black_icon: self.black.clone(),
                icon_size: self.size,
            }
        }
    }

    /// Quick operation behavior configured for the status bar item.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayQuickOperation {
        /// Ability name opened on click.
        pub ability_name: String,
        /// Title shown in the quick operation panel.
        pub title: String,
        /// Panel height.
        pub height: u32,
        /// Module name owning the ability.
        pub module_name: Option<String>,
        /// Optional loading state.
        pub loading_status: Option<bool>,
    }

    impl Default for TrayQuickOperation {
        fn default() -> Self {
            Self {
                // Empty is the plugin contract for "no QuickOperation panel;
                // fire statusBarIconClick instead".
                ability_name: String::new(),
                title: "App".to_string(),
                height: 200,
                module_name: Some("entry".to_string()),
                loading_status: None,
            }
        }
    }

    /// Menu action attached to a tray menu item.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct TrayMenuAction {
        /// Ability name to start.
        pub ability_name: String,
        /// Module name owning the ability.
        pub module_name: Option<String>,
        /// Menu code.
        pub menu_code: Option<String>,
        /// Whether the action only notifies.
        pub notify_only: Option<bool>,
    }

    /// Options for a tray menu item or submenu item.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct TrayMenuItemOptions {
        /// Whether the item is selected.
        pub selected: Option<bool>,
        /// Optional RGBA icon bytes.
        pub icon_rgba: Option<Vec<u8>>,
        /// Icon width (defaults to 24 when absent).
        pub icon_width: Option<u32>,
        /// Icon height (defaults to 24 when absent).
        pub icon_height: Option<u32>,
    }

    /// A submenu entry of a tray menu item.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TraySubMenuItem {
        /// Submenu item title.
        pub sub_title: String,
        /// Optional menu code.
        pub menu_code: Option<String>,
        /// Action executed on click.
        pub action: TrayMenuAction,
        /// Optional item options.
        pub options: Option<TrayMenuItemOptions>,
    }

    /// A tray menu item.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayMenuItem {
        /// Item title.
        pub title: String,
        /// Optional menu code.
        pub menu_code: Option<String>,
        /// Optional action executed on click.
        pub action: Option<TrayMenuAction>,
        /// Optional submenu entries.
        pub submenu: Option<Vec<TraySubMenuItem>>,
        /// Optional item options.
        pub options: Option<TrayMenuItemOptions>,
    }

    /// A status bar tray item (icon, quick operation, menu and tips).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayItem {
        /// Icon image data.
        pub icon: TrayIconImage,
        /// Quick operation configuration.
        pub quick_operation: TrayQuickOperation,
        /// Grouped tray menu items.
        pub menu_groups: Option<Vec<Vec<TrayMenuItem>>>,
        /// Hover tips text.
        pub hover_tips: Option<String>,
    }

    impl TrayItem {
        /// Creates a tray item with the default quick operation and no menu.
        pub fn new(icon: TrayIconImage) -> Self {
            Self {
                icon,
                quick_operation: TrayQuickOperation::default(),
                menu_groups: None,
                hover_tips: None,
            }
        }

        /// Sets the quick operation.
        pub fn with_quick_operation(mut self, quick_operation: TrayQuickOperation) -> Self {
            self.quick_operation = quick_operation;
            self
        }

        /// Sets the grouped menu.
        pub fn with_menu_groups(mut self, menu_groups: Vec<Vec<TrayMenuItem>>) -> Self {
            self.menu_groups = Some(menu_groups);
            self
        }

        /// Sets the hover tips text.
        pub fn with_hover_tips(mut self, tips: impl Into<String>) -> Self {
            self.hover_tips = Some(tips.into());
            self
        }

        /// Validates the icon, menu icon options and hover tips.
        pub fn validate(&self) -> Result<(), TrayError> {
            self.icon.validate()?;
            if let Some(tips) = &self.hover_tips {
                validate_hover_tips(tips)?;
            }
            if let Some(groups) = &self.menu_groups {
                validate_menu_groups(groups)?;
            }
            Ok(())
        }

        /// Returns a copy with an empty hover tips normalized to `None`.
        pub fn normalized(&self) -> Self {
            let mut item = self.clone();
            item.hover_tips =
                item.hover_tips
                    .and_then(|tips| if tips.is_empty() { None } else { Some(tips) });
            item
        }

        /// Converts the item into an add-request payload.
        pub fn to_add_payload(&self) -> TrayAddPayload {
            let normalized = self.normalized();
            TrayAddPayload {
                white_icon: self.icon.white.clone(),
                black_icon: self.icon.black.clone(),
                icon_size: self.icon.size,
                ability_name: self.quick_operation.ability_name.clone(),
                title: self.quick_operation.title.clone(),
                height: self.quick_operation.height,
                module_name: self.quick_operation.module_name.clone(),
                loading_status: self.quick_operation.loading_status,
                menu_groups: normalized.menu_groups,
                hover_tips: normalized.hover_tips,
            }
        }
    }

    /// Pure add-request payload matching the statusbar plugin request fields.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayAddPayload {
        /// White RGBA icon data.
        pub white_icon: Option<Vec<u8>>,
        /// Black RGBA icon data.
        pub black_icon: Option<Vec<u8>>,
        /// Icon edge size.
        pub icon_size: u32,
        /// Ability name opened on click.
        pub ability_name: String,
        /// Quick operation title.
        pub title: String,
        /// Panel height.
        pub height: u32,
        /// Module name.
        pub module_name: Option<String>,
        /// Optional loading state.
        pub loading_status: Option<bool>,
        /// Grouped menu items.
        pub menu_groups: Option<Vec<Vec<TrayMenuItem>>>,
        /// Normalized hover tips.
        pub hover_tips: Option<String>,
    }

    /// Pure update-icon payload matching the statusbar plugin request fields.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayUpdateIconPayload {
        /// White RGBA icon data.
        pub white_icon: Option<Vec<u8>>,
        /// Black RGBA icon data.
        pub black_icon: Option<Vec<u8>>,
        /// Icon edge size.
        pub icon_size: u32,
    }

    /// Validates hover tips (at most 128 UTF-16 code units; empty allowed).
    pub fn validate_hover_tips(tips: &str) -> Result<(), TrayError> {
        if tips.encode_utf16().count() > 128 {
            return Err(TrayError::InvalidInput(
                "tray hover tips must be at most 128 UTF-16 code units".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_item_options(options: &TrayMenuItemOptions) -> Result<(), TrayError> {
        let Some(rgba) = &options.icon_rgba else {
            return Ok(());
        };
        let width = options.icon_width.unwrap_or(24);
        let height = options.icon_height.unwrap_or(24);
        if width == 0 || height == 0 {
            return Err(TrayError::InvalidInput(
                "tray menu item icon RGBA length must equal width * height * 4".to_string(),
            ));
        }
        let expected = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|area| area.checked_mul(4));
        if expected != Some(rgba.len() as u64) {
            return Err(TrayError::InvalidInput(
                "tray menu item icon RGBA length must equal width * height * 4".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_menu_item(item: &TrayMenuItem) -> Result<(), TrayError> {
        if let Some(options) = &item.options {
            validate_item_options(options)?;
        }
        if let Some(submenu) = &item.submenu {
            for sub in submenu {
                if let Some(options) = &sub.options {
                    validate_item_options(options)?;
                }
            }
        }
        Ok(())
    }

    /// Validates every tray menu item and submenu item options.
    pub fn validate_menu_groups(groups: &[Vec<TrayMenuItem>]) -> Result<(), TrayError> {
        for group in groups {
            for item in group {
                validate_menu_item(item)?;
            }
        }
        Ok(())
    }

    /// Icon click event delivered by the status bar.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum TrayIconEvent {
        /// Left click on the tray icon.
        LeftClick,
        /// Right click on the tray icon.
        RightClick,
        /// An unknown click type reported by the status bar (preserved verbatim).
        Unknown(String),
    }

    /// Built-in tray click actions supplied by the runtime.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TrayClickAction {
        /// Show and focus all application windows.
        ShowAll,
    }

    /// Maps a tray icon click to the built-in action when enabled.
    ///
    /// Only left clicks with `show_on_click` enabled trigger the built-in
    /// "show all windows" action; right clicks never have a built-in action
    /// and remain available to user event handlers.
    pub fn builtin_tray_click_action(
        event: TrayIconEvent,
        show_on_click: bool,
    ) -> Option<TrayClickAction> {
        match event {
            TrayIconEvent::LeftClick if show_on_click => Some(TrayClickAction::ShowAll),
            TrayIconEvent::LeftClick | TrayIconEvent::RightClick | TrayIconEvent::Unknown(_) => {
                None
            }
        }
    }

    /// Menu click event delivered by the status bar.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrayMenuEvent {
        /// Clicked menu code.
        pub menu_code: String,
    }

    /// Errors returned by OHOS status bar operations.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum TrayError {
        /// Input validation failed.
        InvalidInput(String),
        /// The device API level is too low.
        ApiTooLow {
            /// Current API level when parsed from the plugin message.
            current: Option<u32>,
        },
        /// The capability is unsupported in the current device state.
        Unsupported(String),
        /// Another plugin instance owns the status bar registration.
        Ownership(String),
        /// The bridge session is no longer active.
        Session(String),
        /// The status bar bridge is not initialized.
        BridgeUnavailable,
        /// The plugin rejected the operation.
        Plugin(String),
    }

    impl fmt::Display for TrayError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidInput(message) => write!(f, "invalid tray item: {message}"),
                Self::ApiTooLow { current: Some(n) } => {
                    write!(f, "status bar requires API level 14+ (current: {n})")
                }
                Self::ApiTooLow { current: None } => {
                    f.write_str("status bar requires API level 14+")
                }
                Self::Unsupported(message) => write!(f, "status bar is not supported: {message}"),
                Self::Ownership(message) => write!(f, "status bar ownership error: {message}"),
                Self::Session(message) => {
                    write!(f, "status bar bridge session error: {message}")
                }
                Self::BridgeUnavailable => {
                    f.write_str("the OHOS status bar bridge is not initialized")
                }
                Self::Plugin(message) => write!(f, "status bar plugin error: {message}"),
            }
        }
    }

    impl std::error::Error for TrayError {}

    fn parse_current_api(message: &str) -> Option<u32> {
        let marker = "(current: ";
        let start = message.find(marker)? + marker.len();
        let rest = &message[start..];
        let end = rest.find(')')?;
        rest[..end].trim().parse().ok()
    }

    /// Classifies a plugin error message into a [`TrayError`].
    pub fn classify_statusbar_error(message: &str) -> TrayError {
        if message.contains("requires API level 14+") {
            return TrayError::ApiTooLow {
                current: parse_current_api(message),
            };
        }
        if message.contains("Status bar capability is not supported in the current device state") {
            return TrayError::Unsupported(message.to_string());
        }
        if message.contains("Cannot remove statusbar registration owned by another plugin instance")
            || message.contains("requires active statusbar ownership")
        {
            return TrayError::Ownership(message.to_string());
        }
        if message.contains("Statusbar bridge session")
            || message.contains("StatusBar bridge session")
            || message.contains("session has been destroyed")
            || message.contains("session generation is invalid")
        {
            return TrayError::Session(message.to_string());
        }
        TrayError::Plugin(message.to_string())
    }

    /// Error kinds reported by the OHOS tray-icon fork.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TrayErrorKind {
        /// The capability is unsupported in the current device state.
        NotSupported,
        /// The icon bytes or dimensions are invalid.
        InvalidIcon,
        /// An argument failed validation.
        InvalidArgument,
        /// The status bar bridge is not initialized.
        BridgeUnavailable,
        /// The bridge call failed.
        BridgeCallFailed,
        /// The bridge channel was closed.
        ChannelClosed,
    }

    /// Maps a tray-icon error kind and message into a [`TrayError`].
    pub fn tray_error_from_kind(kind: TrayErrorKind, message: String) -> TrayError {
        match kind {
            TrayErrorKind::NotSupported => TrayError::Unsupported(message),
            TrayErrorKind::InvalidIcon | TrayErrorKind::InvalidArgument => {
                TrayError::InvalidInput(message)
            }
            TrayErrorKind::BridgeUnavailable => TrayError::BridgeUnavailable,
            TrayErrorKind::BridgeCallFailed | TrayErrorKind::ChannelClosed => {
                TrayError::Plugin(message)
            }
        }
    }

    /// Maps a `tray-icon` event into the legacy OHOS tray icon event.
    ///
    /// Only click events are surfaced: right clicks map to [`TrayIconEvent::RightClick`],
    /// left clicks to [`TrayIconEvent::LeftClick`], middle clicks to
    /// [`TrayIconEvent::Unknown`] with `"middleClick"`, and other events return
    /// `None`.
    pub fn tray_icon_event_from_tray_event(
        event: &tray_icon::TrayIconEvent,
    ) -> Option<TrayIconEvent> {
        let tray_icon::TrayIconEvent::Click { button, .. } = event else {
            return None;
        };
        Some(match button {
            tray_icon::MouseButton::Right => TrayIconEvent::RightClick,
            tray_icon::MouseButton::Left => TrayIconEvent::LeftClick,
            tray_icon::MouseButton::Middle => TrayIconEvent::Unknown("middleClick".to_string()),
        })
    }

    /// Rebuilds a `tray-icon` event from a legacy OHOS tray icon event.
    ///
    /// Status bar clicks carry no coordinates: the click is normalized with id
    /// `"main"`, position `(0.0, 0.0)`, default rect and button state `Up`.
    pub fn ohos_tray_icon_event_from_legacy(legacy: &TrayIconEvent) -> tray_icon::TrayIconEvent {
        let button = match legacy {
            TrayIconEvent::RightClick => tray_icon::MouseButton::Right,
            TrayIconEvent::LeftClick | TrayIconEvent::Unknown(_) => tray_icon::MouseButton::Left,
        };
        tray_icon::TrayIconEvent::Click {
            id: tray_icon::TrayIconId::new("main"),
            position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0),
            rect: tray_icon::Rect::default(),
            button,
            button_state: tray_icon::MouseButtonState::Up,
        }
    }

    /// Builds the plugin predefined request action/metadata pair.
    pub fn predefined_request_parts(
        kind: PredefinedType,
        about: Option<AboutMetadata>,
    ) -> (String, Option<AboutMetadata>) {
        (kind.as_str().to_string(), about)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// UT for icon validation messages.
        /// # Brief: the three icon validation failures use exact fixed strings.
        #[test]
        fn ut_tray_icon_validation_messages_are_exact() {
            assert_eq!(
                TrayIconImage::new(0).validate(),
                Err(TrayError::InvalidInput(
                    "tray icon size must be positive".to_string()
                ))
            );
            assert_eq!(
                TrayIconImage::new(2).validate(),
                Err(TrayError::InvalidInput(
                    "tray icon requires white or black RGBA data".to_string()
                ))
            );
            assert_eq!(
                TrayIconImage::new(2).with_white(vec![0; 15]).validate(),
                Err(TrayError::InvalidInput(
                    "tray icon RGBA length must equal size * size * 4".to_string()
                ))
            );
            assert!(TrayIconImage::new(2)
                .with_white(vec![0; 16])
                .validate()
                .is_ok());
            assert!(TrayIconImage::new(1)
                .with_black(vec![0; 4])
                .validate()
                .is_ok());
            assert_eq!(
                TrayIconImage::new(1)
                    .with_white(vec![0; 4])
                    .with_black(vec![0; 3])
                    .validate(),
                Err(TrayError::InvalidInput(
                    "tray icon RGBA length must equal size * size * 4".to_string()
                ))
            );
        }

        /// UT for hover tips UTF-16 limits.
        /// # Brief: 128 UTF-16 units pass, 129 fail; empty normalizes to None.
        #[test]
        fn ut_tray_hover_tips_limits_utf16_units() {
            let ok = "a".repeat(128);
            assert!(validate_hover_tips(&ok).is_ok());
            let too_long = "a".repeat(129);
            assert_eq!(
                validate_hover_tips(&too_long),
                Err(TrayError::InvalidInput(
                    "tray hover tips must be at most 128 UTF-16 code units".to_string()
                ))
            );
            assert!(validate_hover_tips("").is_ok());

            let emoji_ok = "\u{1F600}".repeat(64);
            assert_eq!(emoji_ok.encode_utf16().count(), 128);
            assert!(validate_hover_tips(&emoji_ok).is_ok());
            let emoji_too_long = "\u{1F600}".repeat(65);
            assert_eq!(emoji_too_long.encode_utf16().count(), 130);
            assert!(validate_hover_tips(&emoji_too_long).is_err());

            let empty_payload = TrayItem::new(TrayIconImage::new(2).with_white(vec![0; 16]))
                .with_hover_tips("")
                .to_add_payload();
            assert_eq!(empty_payload.hover_tips, None);
            let item =
                TrayItem::new(TrayIconImage::new(2).with_white(vec![0; 16])).with_hover_tips("hi");
            assert_eq!(item.to_add_payload().hover_tips.as_deref(), Some("hi"));
            assert!(item.validate().is_ok());
        }

        /// UT for add payload defaults and normalization.
        /// # Brief: default quick operation fields map exactly and empty tips normalize.
        #[test]
        fn ut_tray_add_payload_maps_defaults_and_tips() {
            let item = TrayItem::new(TrayIconImage::new(2).with_white(vec![0; 16]));
            let payload = item.to_add_payload();
            assert_eq!(payload.white_icon, Some(vec![0; 16]));
            assert_eq!(payload.black_icon, None);
            assert_eq!(payload.icon_size, 2);
            assert_eq!(payload.ability_name, "");
            assert_eq!(payload.title, "App");
            assert_eq!(payload.height, 200);
            assert_eq!(payload.module_name.as_deref(), Some("entry"));
            assert_eq!(payload.loading_status, None);
            assert_eq!(payload.menu_groups, None);
            assert_eq!(payload.hover_tips, None);

            let quick = TrayQuickOperation {
                ability_name: "Main".to_string(),
                title: "T".to_string(),
                height: 10,
                module_name: None,
                loading_status: Some(true),
            };
            let menu_groups = vec![vec![TrayMenuItem {
                title: "Open".to_string(),
                menu_code: Some("open".to_string()),
                action: None,
                submenu: None,
                options: None,
            }]];
            let payload = item
                .with_quick_operation(quick)
                .with_hover_tips("")
                .with_menu_groups(menu_groups.clone())
                .to_add_payload();
            assert_eq!(payload.ability_name, "Main");
            assert_eq!(payload.loading_status, Some(true));
            assert_eq!(payload.menu_groups, Some(menu_groups));
            assert_eq!(payload.hover_tips, None);
        }

        /// UT for menu item options icon validation.
        /// # Brief: RGBA length must match width*height*4 with defaults of 24.
        #[test]
        fn ut_tray_menu_options_icon_validation() {
            let ok_options = TrayMenuItemOptions {
                selected: Some(true),
                icon_rgba: Some(vec![0; 24 * 24 * 4]),
                icon_width: None,
                icon_height: None,
            };
            assert!(validate_item_options(&ok_options).is_ok());

            let bad_len = TrayMenuItemOptions {
                icon_rgba: Some(vec![0; 10]),
                ..Default::default()
            };
            assert_eq!(
                validate_item_options(&bad_len),
                Err(TrayError::InvalidInput(
                    "tray menu item icon RGBA length must equal width * height * 4".to_string()
                ))
            );

            let zero_width = TrayMenuItemOptions {
                icon_rgba: Some(vec![0; 10]),
                icon_width: Some(0),
                ..Default::default()
            };
            assert_eq!(
                validate_item_options(&zero_width),
                Err(TrayError::InvalidInput(
                    "tray menu item icon RGBA length must equal width * height * 4".to_string()
                ))
            );

            let item = TrayMenuItem {
                title: "Item".to_string(),
                menu_code: Some("c".to_string()),
                action: Some(TrayMenuAction {
                    ability_name: "EntryAbility".to_string(),
                    module_name: Some("entry".to_string()),
                    menu_code: Some("c".to_string()),
                    notify_only: Some(true),
                }),
                submenu: Some(vec![TraySubMenuItem {
                    sub_title: "Sub".to_string(),
                    menu_code: Some("s".to_string()),
                    action: TrayMenuAction::default(),
                    options: Some(TrayMenuItemOptions {
                        selected: Some(false),
                        icon_rgba: Some(vec![1; 4]),
                        icon_width: Some(1),
                        icon_height: Some(1),
                    }),
                }]),
                options: Some(TrayMenuItemOptions {
                    selected: Some(true),
                    ..Default::default()
                }),
            };
            assert!(validate_menu_groups(&[vec![item]]).is_ok());
        }

        /// UT for update payload field mapping.
        /// # Brief: icon/menu/tips/predefined payload fields map exactly.
        #[test]
        fn ut_tray_update_payloads_map_fields() {
            let icon = TrayIconImage::new(1).with_white(vec![255; 4]);
            let payload = icon.to_update_payload();
            assert_eq!(payload.icon_size, 1);
            assert_eq!(payload.white_icon, Some(vec![255; 4]));
            assert_eq!(payload.black_icon, None);

            let item = TrayMenuItem {
                title: "Main".to_string(),
                menu_code: Some("m".to_string()),
                action: Some(TrayMenuAction {
                    ability_name: "A".to_string(),
                    module_name: Some("entry".to_string()),
                    menu_code: Some("m".to_string()),
                    notify_only: Some(true),
                }),
                submenu: Some(vec![TraySubMenuItem {
                    sub_title: "Sub".to_string(),
                    menu_code: Some("s".to_string()),
                    action: TrayMenuAction::default(),
                    options: Some(TrayMenuItemOptions {
                        selected: Some(true),
                        icon_rgba: Some(vec![1, 2, 3, 4]),
                        icon_width: Some(1),
                        icon_height: Some(1),
                    }),
                }]),
                options: Some(TrayMenuItemOptions {
                    selected: Some(false),
                    ..Default::default()
                }),
            };
            assert_eq!(item.menu_code.as_deref(), Some("m"));
            let action = item.action.as_ref().unwrap();
            assert_eq!(action.ability_name, "A");
            assert_eq!(action.notify_only, Some(true));
            let sub = &item.submenu.as_ref().unwrap()[0];
            assert_eq!(sub.sub_title, "Sub");
            assert_eq!(sub.options.as_ref().unwrap().selected, Some(true));
            assert_eq!(item.options.as_ref().unwrap().selected, Some(false));

            let mut norm = TrayItem::new(icon).with_hover_tips("x");
            norm.hover_tips = Some(String::new());
            assert_eq!(norm.normalized().hover_tips, None);

            let (action, about) = predefined_request_parts(PredefinedType::Close, None);
            assert_eq!(action, "close");
            assert!(about.is_none());
        }

        /// UT for statusbar error classification precedence and API level parsing.
        /// # Brief: plugin messages classify to the exact TrayError variants.
        #[test]
        fn ut_statusbar_error_classification_is_exact() {
            assert_eq!(
                classify_statusbar_error(
                    "add-items requires API level 14+ on OpenHarmony (current: 12)"
                ),
                TrayError::ApiTooLow { current: Some(12) }
            );
            assert_eq!(
                classify_statusbar_error("add-items requires API level 14+ on OpenHarmony"),
                TrayError::ApiTooLow { current: None }
            );
            assert!(matches!(
                classify_statusbar_error(
                    "Status bar capability is not supported in the current device state"
                ),
                TrayError::Unsupported(_)
            ));
            assert!(matches!(
                classify_statusbar_error(
                    "Cannot remove statusbar registration owned by another plugin instance"
                ),
                TrayError::Ownership(_)
            ));
            assert!(matches!(
                classify_statusbar_error("add-items requires active statusbar ownership"),
                TrayError::Ownership(_)
            ));
            assert!(matches!(
                classify_statusbar_error("Statusbar bridge session ended during call"),
                TrayError::Session(_)
            ));
            assert!(matches!(
                classify_statusbar_error("StatusBar bridge session is no longer active"),
                TrayError::Session(_)
            ));
            assert!(matches!(
                classify_statusbar_error("StatusBar session has been destroyed"),
                TrayError::Session(_)
            ));
            assert!(matches!(
                classify_statusbar_error("StatusBar bridge session generation is invalid"),
                TrayError::Session(_)
            ));
            assert!(matches!(
                classify_statusbar_error("StatusBar plugin rejected the requested operation"),
                TrayError::Plugin(_)
            ));
        }

        /// UT for TrayError Display strings.
        /// # Brief: all 8 variants render their fixed templates.
        #[test]
        fn ut_tray_error_display_is_stable() {
            assert_eq!(
                TrayError::InvalidInput("x".to_string()).to_string(),
                "invalid tray item: x"
            );
            assert_eq!(
                TrayError::ApiTooLow { current: Some(12) }.to_string(),
                "status bar requires API level 14+ (current: 12)"
            );
            assert_eq!(
                TrayError::ApiTooLow { current: None }.to_string(),
                "status bar requires API level 14+"
            );
            assert_eq!(
                TrayError::Unsupported("u".to_string()).to_string(),
                "status bar is not supported: u"
            );
            assert_eq!(
                TrayError::Ownership("o".to_string()).to_string(),
                "status bar ownership error: o"
            );
            assert_eq!(
                TrayError::Session("s".to_string()).to_string(),
                "status bar bridge session error: s"
            );
            assert_eq!(
                TrayError::BridgeUnavailable.to_string(),
                "the OHOS status bar bridge is not initialized"
            );
            assert_eq!(
                TrayError::Plugin("p".to_string()).to_string(),
                "status bar plugin error: p"
            );
        }

        /// UT for built-in tray click action mapping.
        /// # Brief: left click with show_on_click shows all; disabled left and right clicks have no built-in action.
        #[test]
        fn ut_builtin_tray_click_action_matrix() {
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::LeftClick, true),
                Some(TrayClickAction::ShowAll)
            );
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::LeftClick, false),
                None
            );
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::RightClick, true),
                None
            );
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::RightClick, false),
                None
            );
        }

        /// UT for mapping tray-icon events to the legacy tray icon event.
        /// # Brief: right/left/middle clicks map to RightClick/LeftClick/Unknown("middleClick"); non-click events are ignored.
        #[test]
        fn ut_tray_icon_event_from_tray_event_maps_buttons() {
            let click = |button| tray_icon::TrayIconEvent::Click {
                id: tray_icon::TrayIconId::new("main"),
                position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0),
                rect: tray_icon::Rect::default(),
                button,
                button_state: tray_icon::MouseButtonState::Up,
            };
            assert_eq!(
                tray_icon_event_from_tray_event(&click(tray_icon::MouseButton::Right)),
                Some(TrayIconEvent::RightClick)
            );
            assert_eq!(
                tray_icon_event_from_tray_event(&click(tray_icon::MouseButton::Left)),
                Some(TrayIconEvent::LeftClick)
            );
            assert_eq!(
                tray_icon_event_from_tray_event(&click(tray_icon::MouseButton::Middle)),
                Some(TrayIconEvent::Unknown("middleClick".to_string()))
            );
            let enter = tray_icon::TrayIconEvent::Enter {
                id: tray_icon::TrayIconId::new("main"),
                position: tray_icon::dpi::PhysicalPosition::new(0.0, 0.0),
                rect: tray_icon::Rect::default(),
            };
            assert_eq!(tray_icon_event_from_tray_event(&enter), None);
        }

        /// UT for rebuilding tray-icon click events from legacy events.
        /// # Brief: RightClick maps to Right; LeftClick and Unknown map to Left; fields are normalized to id "main", (0.0, 0.0), default rect, state Up.
        #[test]
        fn ut_ohos_tray_icon_event_from_legacy_click_fields() {
            let assert_click = |event: tray_icon::TrayIconEvent, button| match event {
                tray_icon::TrayIconEvent::Click {
                    id,
                    position,
                    rect,
                    button: actual,
                    button_state,
                } => {
                    assert_eq!(id, tray_icon::TrayIconId::new("main"));
                    assert_eq!(position, tray_icon::dpi::PhysicalPosition::new(0.0, 0.0));
                    assert_eq!(rect, tray_icon::Rect::default());
                    assert_eq!(actual, button);
                    assert_eq!(button_state, tray_icon::MouseButtonState::Up);
                }
                other => panic!("expected click event, got {other:?}"),
            };
            assert_click(
                ohos_tray_icon_event_from_legacy(&TrayIconEvent::RightClick),
                tray_icon::MouseButton::Right,
            );
            assert_click(
                ohos_tray_icon_event_from_legacy(&TrayIconEvent::LeftClick),
                tray_icon::MouseButton::Left,
            );
            assert_click(
                ohos_tray_icon_event_from_legacy(&TrayIconEvent::Unknown("other".to_string())),
                tray_icon::MouseButton::Left,
            );
        }

        /// UT for mapping tray-icon error kinds into TrayError.
        /// # Brief: all six kinds map per design D9.
        #[test]
        fn ut_tray_error_from_kind_maps_variants() {
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::NotSupported, "x".to_string()),
                TrayError::Unsupported("x".to_string())
            );
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::InvalidIcon, "x".to_string()),
                TrayError::InvalidInput("x".to_string())
            );
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::InvalidArgument, "x".to_string()),
                TrayError::InvalidInput("x".to_string())
            );
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::BridgeUnavailable, "x".to_string()),
                TrayError::BridgeUnavailable
            );
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::BridgeCallFailed, "x".to_string()),
                TrayError::Plugin("x".to_string())
            );
            assert_eq!(
                tray_error_from_kind(TrayErrorKind::ChannelClosed, "x".to_string()),
                TrayError::Plugin("x".to_string())
            );
        }

        /// UT for built-in tray click action ignoring unknown click types.
        /// # Brief: Unknown click types never trigger a built-in action.
        #[test]
        fn ut_builtin_tray_click_action_ignores_unknown() {
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::Unknown("middleClick".to_string()), true),
                None
            );
            assert_eq!(
                builtin_tray_click_action(TrayIconEvent::Unknown(String::new()), false),
                None
            );
        }

        /// UT for field types matching the plugin.
        /// # Brief: Option-typed fields and event trait bounds match the design contract.
        #[test]
        fn ut_tray_struct_field_types_match_plugin() {
            let _: Option<bool> = TrayQuickOperation::default().loading_status;
            let _: Option<bool> = TrayMenuItemOptions::default().selected;
            let menu = TrayMenuItem {
                title: "T".to_string(),
                menu_code: None,
                action: None,
                submenu: None,
                options: None,
            };
            let _: Option<String> = menu.menu_code.clone();
            let _: Option<TrayMenuAction> = menu.action.clone();
            let sub = TraySubMenuItem {
                sub_title: "Sub".to_string(),
                menu_code: None,
                action: TrayMenuAction::default(),
                options: None,
            };
            assert_eq!(sub.sub_title, "Sub");

            let icon = TrayIconEvent::LeftClick;
            assert_eq!(icon.clone(), icon);
            let menu_event = TrayMenuEvent {
                menu_code: "m".to_string(),
            };
            assert_eq!(menu_event.clone(), menu_event);
            let _: Result<(), TrayError> = Ok(());
        }
    }
}

/// Legacy OHOS status bar tray compatibility types and helpers.
///
/// The desktop-compatible `dioxus_desktop::trayicon` API is the primary Route A
/// entry; this module keeps the status bar item model (`TrayItem`,
/// `TrayIconImage`, `TrayMenuItem`, ...) and the legacy `TrayIconEvent`
/// available to the mobile compatibility layer (`dioxus::mobile::trayicon`).
#[cfg(any(test, target_env = "ohos"))]
pub mod legacy {
    pub use super::ohos_model::{
        builtin_tray_click_action, TrayAddPayload, TrayClickAction, TrayError, TrayIconEvent,
        TrayIconImage, TrayItem, TrayMenuAction, TrayMenuEvent, TrayMenuItem, TrayMenuItemOptions,
        TrayQuickOperation, TraySubMenuItem, TrayUpdateIconPayload,
    };
}

/// Legacy OHOS status bar tray compatibility re-exports.
///
/// `TrayIconEvent` is intentionally omitted: the top-level `TrayIconEvent` is
/// `tray_icon::TrayIconEvent`, matching desktop builds.
#[cfg(target_env = "ohos")]
pub use ohos_model::{
    builtin_tray_click_action, TrayAddPayload, TrayClickAction, TrayError, TrayIconImage, TrayItem,
    TrayMenuAction, TrayMenuEvent, TrayMenuItem, TrayMenuItemOptions, TrayQuickOperation,
    TraySubMenuItem, TrayUpdateIconPayload,
};

#[cfg(target_env = "ohos")]
pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;

#[cfg(target_env = "ohos")]
mod ohos_platforms {
    use super::ohos_model::{
        classify_statusbar_error, predefined_request_parts, tray_error_from_kind,
        tray_icon_event_from_tray_event, validate_hover_tips, validate_menu_groups, TrayAddPayload,
        TrayError, TrayErrorKind, TrayIconImage, TrayItem, TrayMenuItem,
    };
    use super::tray_icon;
    use crate::ipc::UserWindowEvent;
    use crate::menu_model::{to_plugin_about_metadata, PredefinedType};
    use crate::util::RefreshableSlot;
    use openharmony_ability_plugin_statusbar::{
        StatusBarAddRequest, StatusBarMenuAction, StatusBarMenuItem, StatusBarMenuItemOptions,
        StatusBarPredefinedRequest, StatusBarRemoveRequest, StatusBarSubMenuItem,
        StatusBarUpdateIconRequest, StatusBarUpdateMenuRequest, StatusBarUpdateTipsRequest,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use tao::event_loop::EventLoopProxy;
    use tray_icon::{StatusBarClient, TrayOhosError};

    static ITEM: Mutex<Option<TrayItem>> = Mutex::new(None);
    static EVENT_PROXY: RefreshableSlot<EventLoopProxy<UserWindowEvent>> = RefreshableSlot::new();
    static EVENT_THREAD_STARTED: AtomicBool = AtomicBool::new(false);

    /// Initializes the OHOS tray event thread and installs the event loop proxy.
    ///
    /// Tray icon events come from the shared `tray_icon::TrayIconEvent` receiver
    /// and are normalized into legacy [`super::legacy::TrayIconEvent`] values
    /// before being forwarded to the event loop.
    pub(crate) fn init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String> {
        *ITEM.lock().unwrap_or_else(|e| e.into_inner()) = None;
        EVENT_PROXY.replace(proxy);
        if EVENT_THREAD_STARTED.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        let spawn_result = std::thread::Builder::new()
            .name("dioxus-tray-events".to_string())
            .spawn(move || {
                while let Ok(event) = tray_icon::TrayIconEvent::receiver().recv() {
                    let Some(legacy) = tray_icon_event_from_tray_event(&event) else {
                        continue;
                    };
                    let Some(proxy) = EVENT_PROXY.get_cloned() else {
                        continue;
                    };
                    let _ = proxy.send_event(UserWindowEvent::OhosTrayIconEvent(legacy));
                }
                // The receiver is a process-global channel; if it closes it
                // cannot be reopened, so the started flag stays set.
            });
        if let Err(err) = spawn_result {
            EVENT_THREAD_STARTED.store(false, Ordering::Release);
            return Err(crate::ohos_boot::statusbar_thread_spawn_error(err));
        }
        Ok(())
    }

    fn map_tray_error(err: tray_icon::Error) -> TrayError {
        match err {
            tray_icon::Error::Ohos(ohos) => {
                let message = ohos.to_string();
                let kind = match ohos {
                    TrayOhosError::NotSupported(_) => TrayErrorKind::NotSupported,
                    TrayOhosError::InvalidIcon(_) => TrayErrorKind::InvalidIcon,
                    TrayOhosError::InvalidArgument(_) => TrayErrorKind::InvalidArgument,
                    TrayOhosError::BridgeUnavailable(_) => TrayErrorKind::BridgeUnavailable,
                    TrayOhosError::BridgeCallFailed(_) => TrayErrorKind::BridgeCallFailed,
                    TrayOhosError::ChannelClosed(_) => TrayErrorKind::ChannelClosed,
                };
                tray_error_from_kind(kind, message)
            }
            _ => TrayError::Plugin(err.to_string()),
        }
    }

    fn map_plugin_error(err: impl std::fmt::Display) -> TrayError {
        classify_statusbar_error(&err.to_string())
    }

    fn convert_options(
        options: &super::ohos_model::TrayMenuItemOptions,
    ) -> StatusBarMenuItemOptions {
        StatusBarMenuItemOptions {
            selected: options.selected,
            icon_rgba: options.icon_rgba.clone(),
            icon_width: options.icon_width,
            icon_height: options.icon_height,
        }
    }

    fn convert_action(action: &super::ohos_model::TrayMenuAction) -> StatusBarMenuAction {
        StatusBarMenuAction {
            ability_name: action.ability_name.clone(),
            module_name: action.module_name.clone(),
            menu_code: action.menu_code.clone(),
            notify_only: action.notify_only,
        }
    }

    fn convert_sub_item(sub: &super::ohos_model::TraySubMenuItem) -> StatusBarSubMenuItem {
        StatusBarSubMenuItem {
            sub_title: sub.sub_title.clone(),
            menu_code: sub.menu_code.clone(),
            menu_action: convert_action(&sub.action),
            options: sub.options.as_ref().map(convert_options),
        }
    }

    fn convert_item(item: &TrayMenuItem) -> StatusBarMenuItem {
        StatusBarMenuItem {
            title: item.title.clone(),
            menu_code: item.menu_code.clone(),
            sub_menu: item
                .submenu
                .as_ref()
                .map(|subs| subs.iter().map(convert_sub_item).collect()),
            menu_action: item.action.as_ref().map(convert_action),
            options: item.options.as_ref().map(convert_options),
        }
    }

    fn convert_menu_groups(groups: &[Vec<TrayMenuItem>]) -> Vec<Vec<StatusBarMenuItem>> {
        groups
            .iter()
            .map(|group| group.iter().map(convert_item).collect())
            .collect()
    }

    fn build_add_request(payload: &TrayAddPayload) -> StatusBarAddRequest {
        StatusBarAddRequest {
            white_icon: payload.white_icon.clone(),
            black_icon: payload.black_icon.clone(),
            icon_size: payload.icon_size,
            ability_name: payload.ability_name.clone(),
            title: payload.title.clone(),
            height: payload.height,
            module_name: payload.module_name.clone(),
            loading_status: payload.loading_status,
            menu_groups: payload
                .menu_groups
                .as_ref()
                .map(|groups| convert_menu_groups(groups)),
            hover_tips: payload.hover_tips.clone(),
        }
    }

    /// Adds the tray item to the OHOS status bar.
    ///
    /// Uses the shared `tray_icon::statusbar_client()` installed by
    /// `tray_icon::set_ohos_app`, so legacy status bar calls and Route A
    /// `TrayIcon` operations share the same client.
    pub async fn add(item: TrayItem) -> Result<(), TrayError> {
        item.validate()?;
        let payload = item.to_add_payload();
        let request = build_add_request(&payload);
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client.add(request).await.map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(item.normalized());
        Ok(())
    }

    /// Removes the tray item from the OHOS status bar.
    pub async fn remove() -> Result<(), TrayError> {
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client
            .remove(StatusBarRemoveRequest {})
            .await
            .map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        Ok(())
    }

    /// Updates the status bar icon.
    pub async fn update_icon(icon: TrayIconImage) -> Result<(), TrayError> {
        icon.validate()?;
        let payload = icon.to_update_payload();
        let request = StatusBarUpdateIconRequest {
            white_icon: payload.white_icon,
            black_icon: payload.black_icon,
            icon_size: payload.icon_size,
        };
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client
            .update_icon(request)
            .await
            .map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = guard.as_mut() {
            item.icon = icon;
        }
        Ok(())
    }

    /// Updates the status bar menu groups.
    pub async fn update_menu(menu_groups: Vec<Vec<TrayMenuItem>>) -> Result<(), TrayError> {
        validate_menu_groups(&menu_groups)?;
        let request = StatusBarUpdateMenuRequest {
            menu_groups: convert_menu_groups(&menu_groups),
        };
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client
            .update_menu(request)
            .await
            .map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = guard.as_mut() {
            item.menu_groups = Some(menu_groups);
        }
        Ok(())
    }

    /// Updates the hover tips text (empty clears the tips).
    pub async fn update_tips(tips: impl Into<String>) -> Result<(), TrayError> {
        let tips = tips.into();
        validate_hover_tips(&tips)?;
        let request = StatusBarUpdateTipsRequest { tips: tips.clone() };
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client
            .update_tips(request)
            .await
            .map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = guard.as_mut() {
            item.hover_tips = if tips.is_empty() { None } else { Some(tips) };
        }
        Ok(())
    }

    /// Executes a predefined status bar action.
    pub async fn execute_predefined(
        kind: PredefinedType,
        about: Option<crate::menu_model::AboutMetadata>,
    ) -> Result<(), TrayError> {
        let (action, about) = predefined_request_parts(kind, about);
        let request = StatusBarPredefinedRequest {
            action,
            about_metadata: about.as_ref().map(to_plugin_about_metadata),
        };
        let client: StatusBarClient = tray_icon::statusbar_client().map_err(map_tray_error)?;
        client
            .execute_predefined(request)
            .await
            .map_err(map_plugin_error)
    }

    /// Returns the shadow tray item snapshot (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn query_statusbar_items() -> Result<Vec<TrayItem>, String> {
        let _client: StatusBarClient =
            tray_icon::statusbar_client().map_err(|err| err.to_string())?;
        let guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard
            .as_ref()
            .map(|item| vec![item.clone()])
            .unwrap_or_default())
    }
}

#[cfg(target_env = "ohos")]
pub(crate) use ohos_platforms::init;
#[cfg(all(feature = "autotest", target_env = "ohos"))]
pub use ohos_platforms::query_statusbar_items;
#[cfg(target_env = "ohos")]
pub use ohos_platforms::{add, execute_predefined, remove, update_icon, update_menu, update_tips};

#[cfg(test)]
mod tests {
    fn production() -> &'static str {
        include_str!("trayicon.rs")
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("trayicon source has a top-level test module")
    }

    fn compact(source: &str) -> String {
        source
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( ", "(")
            .replace(" )", ")")
            .replace(",)", ")")
    }

    /// Source assertion for OHOS tray type alignment.
    /// # Brief: D7 aliases the renamed tray_icon_ohos dependency as tray_icon, re-exports tray_icon::* unconditionally and maps DioxusTrayMenu/DioxusTrayIcon/DioxusTray to tray-icon types with no placeholder unit types.
    #[test]
    fn ut_ohos_tray_types_align_source() {
        let production = production();
        let alias = "#[cfg(target_env = \"ohos\")]\npub(crate) use tray_icon_ohos as tray_icon;";
        assert!(production.contains(alias), "missing alias: {alias}");
        assert!(
            production
                .contains("use dioxus_core::{provide_context, try_consume_context, use_hook};"),
            "missing unconditional dioxus_core import"
        );
        let lines: Vec<&str> = production.lines().collect();
        let reexport_line = lines
            .iter()
            .position(|line| line.trim() == "pub use tray_icon::*;")
            .expect("missing unconditional pub use tray_icon::*;");
        if reexport_line > 0 {
            assert!(
                !lines[reexport_line - 1].trim_start().starts_with("#[cfg"),
                "pub use tray_icon::*; must be unconditional: {}",
                lines[reexport_line - 1]
            );
        }
        for alias in [
            "pub type DioxusTrayMenu = tray_icon::menu::Menu;",
            "pub type DioxusTrayIcon = tray_icon::Icon;",
            "pub type DioxusTray = tray_icon::TrayIcon;",
        ] {
            assert!(production.contains(alias), "missing type alias: {alias}");
        }
        assert!(
            !production.contains("= ();"),
            "placeholder unit types must be removed"
        );
    }

    /// Source assertion for OHOS tray legacy and compatibility exports.
    /// # Brief: D7 keeps legacy TrayIconEvent only in trayicon::legacy; the top-level OHOS re-export lists the other 13 legacy names; ohos_tray_icon_event_from_legacy is pub(crate).
    #[test]
    fn ut_ohos_tray_exports_source() {
        let production = compact(production());
        let legacy_marker = "pub mod legacy { pub use super::ohos_model::{";
        let start = production
            .find(legacy_marker)
            .expect("missing trayicon::legacy re-export");
        let rest = &production[start + legacy_marker.len()..];
        let end = rest.find("};").expect("legacy re-export terminator");
        let legacy_list = &rest[..end];
        for name in [
            "builtin_tray_click_action",
            "TrayAddPayload",
            "TrayClickAction",
            "TrayError",
            "TrayIconEvent",
            "TrayIconImage",
            "TrayItem",
            "TrayMenuAction",
            "TrayMenuEvent",
            "TrayMenuItem",
            "TrayMenuItemOptions",
            "TrayQuickOperation",
            "TraySubMenuItem",
            "TrayUpdateIconPayload",
        ] {
            assert!(
                legacy_list.contains(name),
                "legacy missing {name}: {legacy_list}"
            );
        }

        let top_marker = "#[cfg(target_env = \"ohos\")] pub use ohos_model::{";
        let start = production
            .find(top_marker)
            .expect("missing top-level OHOS legacy re-export");
        let rest = &production[start + top_marker.len()..];
        let end = rest.find("};").expect("top-level re-export terminator");
        let top_list = &rest[..end];
        assert!(
            !top_list.contains("TrayIconEvent"),
            "top-level re-export must not shadow tray_icon::TrayIconEvent: {top_list}"
        );
        for name in [
            "builtin_tray_click_action",
            "TrayAddPayload",
            "TrayClickAction",
            "TrayError",
            "TrayIconImage",
            "TrayItem",
            "TrayMenuAction",
            "TrayMenuEvent",
            "TrayMenuItem",
            "TrayMenuItemOptions",
            "TrayQuickOperation",
            "TraySubMenuItem",
            "TrayUpdateIconPayload",
        ] {
            assert!(
                top_list.contains(name),
                "top-level re-export missing {name}: {top_list}"
            );
        }
        assert!(
            production.contains(
                "#[cfg(target_env = \"ohos\")] pub(crate) use ohos_model::ohos_tray_icon_event_from_legacy;"
            ),
            "missing pub(crate) ohos_tray_icon_event_from_legacy re-export"
        );
    }

    /// Source assertion for the OHOS init_tray_icon implementation.
    /// # Brief: D8 builds the tray with id "main", supplied menu and icon (default fallback), logs build failures and returns None without expect.
    #[test]
    fn ut_ohos_init_tray_icon_uses_params_source() {
        let production = compact(production());
        let signature = "#[cfg(target_env = \"ohos\")] pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> Option<DioxusTray> {";
        let start = production
            .find(signature)
            .expect("missing OHOS init_tray_icon signature");
        let rest = &production[start + signature.len()..];
        let end = rest
            .find("#[cfg(not(target_env = \"ohos\"))] pub fn init_tray_icon")
            .expect("missing desktop init_tray_icon");
        let body = &rest[..end];
        for token in [
            "TrayIconBuilder::new()",
            ".with_id(\"main\")",
            ".with_menu(Box::new(menu))",
            ".with_menu_on_left_click(false)",
            ".with_icon(icon)",
            "icon.map(Ok).unwrap_or_else(crate::default_icon)",
            "provide_context(tray.clone())",
            "match builder.build()",
            "tracing::error!(\"failed to build the OHOS tray icon: {err}\")",
            "None",
        ] {
            assert!(
                body.contains(token),
                "OHOS init_tray_icon missing {token}: {body}"
            );
        }
        assert!(
            !body.contains("let _ = (menu, icon);"),
            "OHOS init_tray_icon must use its parameters: {body}"
        );
        assert!(
            !body.contains("expect("),
            "OHOS init_tray_icon must not expect: {body}"
        );
    }

    /// Source assertion for the OHOS default_tray_icon and use_tray_icon implementations.
    /// # Brief: D8 builds a Quit menu with tracing::warn on failure (no unwrap) and use_tray_icon reads the context unconditionally.
    #[test]
    fn ut_ohos_default_and_use_tray_icon_source() {
        let production = compact(production());
        let start_marker =
            "#[cfg(target_env = \"ohos\")] pub fn default_tray_icon() -> DioxusTrayMenu {";
        let start = production
            .find(start_marker)
            .expect("missing OHOS default_tray_icon");
        let rest = &production[start + start_marker.len()..];
        let end = rest
            .find("#[cfg(not(target_env = \"ohos\"))] pub fn default_tray_icon")
            .expect("missing desktop default_tray_icon");
        let body = &rest[..end];
        for token in [
            "tray_icon::menu::Menu::new()",
            "tray_icon::menu::PredefinedMenuItem::quit(None)",
            "tracing::warn!",
        ] {
            assert!(
                body.contains(token),
                "OHOS default_tray_icon missing {token}: {body}"
            );
        }
        assert!(
            !body.contains(".unwrap()"),
            "OHOS default_tray_icon must not unwrap: {body}"
        );

        let use_marker = "pub fn use_tray_icon() -> Option<tray_icon::TrayIcon> {";
        let index = production.find(use_marker).expect("missing use_tray_icon");
        let header_start = production[..index]
            .rfind('}')
            .map(|position| position + 1)
            .unwrap_or(0);
        let header = &production[header_start..index];
        assert!(
            !header.contains("#[cfg"),
            "use_tray_icon must be unconditional: {header}"
        );
        let rest = &production[index + use_marker.len()..];
        let end = rest.find('}').expect("use_tray_icon terminator");
        assert!(
            rest[..end].contains("use_hook(try_consume_context)"),
            "use_tray_icon must read context: {}",
            &rest[..end]
        );
    }

    /// Source assertion for OHOS tray event routing.
    /// # Brief: D9 installs one "dioxus-tray-events" thread reading tray_icon::TrayIconEvent::receiver and forwarding normalized events through EVENT_PROXY; the legacy client cache and subscription are gone.
    #[test]
    fn ut_ohos_tray_event_routing_source() {
        let production = compact(production());
        let start = production
            .find("mod ohos_platforms {")
            .expect("missing ohos_platforms module");
        let rest = &production[start..];
        let end = rest
            .find("#[cfg(target_env = \"ohos\")] pub(crate) use ohos_platforms::init;")
            .expect("missing ohos_platforms exports");
        let module = &rest[..end];
        for token in [
            "init(proxy: EventLoopProxy<UserWindowEvent>) -> Result<(), String>",
            "EVENT_PROXY.replace(proxy)",
            "\"dioxus-tray-events\"",
            "tray_icon::TrayIconEvent::receiver()",
            "tray_icon_event_from_tray_event",
            "UserWindowEvent::OhosTrayIconEvent",
            "EVENT_THREAD_STARTED",
            "statusbar_thread_spawn_error",
        ] {
            assert!(module.contains(token), "ohos_platforms missing {token}");
        }
        for forbidden in [
            "StatusBarClient::new",
            "subscribe_events",
            "reset_state",
            "SHUTDOWN",
            "dioxus-statusbar-events",
        ] {
            assert!(
                !module.contains(forbidden),
                "ohos_platforms must not contain {forbidden}"
            );
        }
    }

    /// Source assertion for legacy tray operations reusing the shared statusbar client.
    /// # Brief: D9 routes add/remove/update_icon/update_menu/update_tips/execute_predefined through tray_icon::statusbar_client() + map_tray_error and removes the cached CLIENT slot.
    #[test]
    fn ut_ohos_tray_legacy_client_source() {
        let production = compact(production());
        let module_start = production
            .find("mod ohos_platforms {")
            .expect("missing ohos_platforms module");
        let module = &production[module_start..];
        let module_end = module
            .find("#[cfg(target_env = \"ohos\")] pub(crate) use ohos_platforms::init;")
            .expect("missing ohos_platforms exports");
        let module = &module[..module_end];
        for name in [
            "add",
            "remove",
            "update_icon",
            "update_menu",
            "update_tips",
            "execute_predefined",
        ] {
            let marker = format!("pub async fn {name}(");
            let start = module
                .find(&marker)
                .unwrap_or_else(|| panic!("missing legacy op {name}"));
            let rest = &module[start + marker.len()..];
            let end = rest.find("pub ").unwrap_or(rest.len());
            let body = &rest[..end];
            assert!(
                body.contains("tray_icon::statusbar_client()"),
                "{name} must use tray_icon::statusbar_client(): {body}"
            );
            assert!(
                body.contains("map_tray_error"),
                "{name} must map_tray_error: {body}"
            );
        }
        assert!(
            module.contains("fn map_tray_error(err: tray_icon::Error) -> TrayError"),
            "missing map_tray_error"
        );
        assert!(
            !module.contains("static CLIENT: RefreshableSlot<Arc<StatusBarClient>>"),
            "legacy CLIENT cache must be removed"
        );
    }

    /// Source assertion for the autotest-gated tray hook.
    /// # Brief: D9 keeps query_statusbar_items behind the autotest + OHOS cfg, reads tray_icon::statusbar_client() and ITEM, and keeps autotest identifiers out of production code.
    #[test]
    fn ut_autotest_tray_hooks_gated_source() {
        let production = production();
        let index = production
            .find("pub fn query_statusbar_items(")
            .expect("missing query_statusbar_items");
        let before = production[..index].trim_end();
        assert!(
            before.ends_with("#[cfg(all(feature = \"autotest\", target_env = \"ohos\"))]"),
            "query_statusbar_items cfg: {}",
            &before[before.len().saturating_sub(120)..]
        );
        let rest = &production[index..];
        let end = rest
            .find("\n    }\n")
            .map(|position| position + 6)
            .unwrap_or(rest.len());
        let body = &rest[..end];
        assert!(
            body.contains("tray_icon::statusbar_client()"),
            "query_statusbar_items client: {body}"
        );
        assert!(body.contains("ITEM"), "query_statusbar_items ITEM: {body}");
        assert!(
            !production.contains("DIOXUS_AUTOTEST"),
            "production must not mention DIOXUS_AUTOTEST"
        );
        assert!(
            !production.contains("simulate_click_error"),
            "production must not mention simulate_click_error"
        );
    }

    /// Source assertion for OHOS menu/tray semantics documented in readme.md.
    /// # Brief: D16 documents Route A entry points, snapshot semantics, icon mapping, scaling, API 14+/PC/2in1 bounds and legacy compatibility; the OpenHarmony section has no rust code block while the desktop example stays.
    #[test]
    fn ut_readme_documents_ohos_semantics_source() {
        let readme = include_str!("readme.md");
        for token in [
            "dioxus_desktop::muda",
            "dioxus_desktop::trayicon",
            "snapshot",
            "white",
            "black",
            "256",
            "API 14",
            "PC/2in1",
            "dioxus::mobile::menubar",
            "dioxus::mobile::trayicon",
        ] {
            assert!(readme.contains(token), "readme missing {token}");
        }
        let ohos_start = readme
            .find("## OpenHarmony")
            .expect("readme missing OpenHarmony section");
        let ohos = &readme[ohos_start..];
        let ohos = match ohos[1..].find("\n## ") {
            Some(position) => &ohos[..position + 1],
            None => ohos,
        };
        assert!(
            !ohos.contains("```rust\n"),
            "OpenHarmony section must not contain rust code blocks: {ohos}"
        );
        assert!(
            readme.contains("```rust, ignore"),
            "desktop rust, ignore block must be preserved"
        );
    }

    /// Source assertion for Cargo manifest dependency hygiene.
    /// # Brief: libc stays android-only, webbrowser stays excluded on OHOS, and the OHOS target section no longer depends on crossbeam-channel.
    #[test]
    fn ut_cargo_manifest_hygiene_source() {
        let manifest = include_str!("../Cargo.toml");
        let mut sections: Vec<(String, String)> = Vec::new();
        let mut current_header = String::new();
        let mut current_body = String::new();
        for line in manifest.lines() {
            if line.starts_with('[') && line.ends_with(']') {
                if !current_header.is_empty() {
                    sections.push((current_header.clone(), current_body.clone()));
                }
                current_header = line.to_string();
                current_body.clear();
            } else {
                current_body.push_str(line);
                current_body.push('\n');
            }
        }
        if !current_header.is_empty() {
            sections.push((current_header, current_body));
        }
        let sections_with = |needle: &str| -> Vec<String> {
            sections
                .iter()
                .filter(|(_, body)| body.contains(needle))
                .map(|(header, _)| header.clone())
                .collect()
        };
        let libc_sections = sections_with("libc = \"0.2.174\"");
        assert_eq!(libc_sections.len(), 1, "libc sections: {libc_sections:?}");
        assert!(
            libc_sections[0].contains("target_os = \"android\""),
            "libc must live in the android target section: {:?}",
            libc_sections[0]
        );
        let webbrowser_sections = sections_with("webbrowser = { workspace = true }");
        assert_eq!(
            webbrowser_sections.len(),
            1,
            "webbrowser sections: {webbrowser_sections:?}"
        );
        assert!(
            webbrowser_sections[0].contains("not(target_env = \"ohos\")"),
            "webbrowser must be excluded on OHOS: {:?}",
            webbrowser_sections[0]
        );
        let ohos_section = sections
            .iter()
            .find(|(header, _)| header == "[target.'cfg(target_env = \"ohos\")'.dependencies]")
            .expect("missing OHOS target dependencies section");
        assert!(
            !ohos_section.1.contains("crossbeam-channel"),
            "OHOS target must not depend on crossbeam-channel"
        );
        assert!(
            ohos_section.1.contains("futures = { workspace = true }"),
            "OHOS target must keep the futures dependency"
        );
        let generic_section = sections
            .iter()
            .find(|(header, _)| header == "[dependencies]")
            .expect("missing generic dependencies section");
        assert!(
            generic_section
                .1
                .contains("futures-channel = { workspace = true }"),
            "generic dependencies must keep futures-channel"
        );
    }
}
