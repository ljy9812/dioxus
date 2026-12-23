//! tray icon

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
use dioxus_core::{provide_context, try_consume_context, use_hook};

#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub use tray_icon::*;

/// tray icon menu type trait
#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusTrayMenu = tray_icon::menu::Menu;
/// Tray menu type for iOS/Android/OHOS where the desktop tray menu is unavailable.
///
/// Placeholder kept only for API name compatibility with desktop builds. On
/// OHOS use `TrayItem`/`TrayIconImage` with `add`/`remove`/`update_*` instead;
/// `init_tray_icon` and `default_tray_icon` compile on all targets, with the
/// desktop non-OHOS branch building the real tray and the iOS/Android/OHOS
/// branch consuming the placeholder.
#[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
pub type DioxusTrayMenu = ();

/// tray icon icon type trait
#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusTrayIcon = tray_icon::Icon;
/// Tray icon type for iOS/Android/OHOS where desktop tray icons are unavailable.
///
/// Placeholder kept only for API name compatibility with desktop builds. On
/// OHOS use `TrayIconImage`/`TrayItem` instead.
#[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
pub type DioxusTrayIcon = ();

/// tray icon type trait
#[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
pub type DioxusTray = tray_icon::TrayIcon;
/// Tray handle type for iOS/Android/OHOS where the desktop tray is unavailable.
///
/// Placeholder kept only for API name compatibility with desktop builds. On
/// OHOS the status bar item is managed through the `TrayItem` model and
/// `add`/`remove`/`update_*` functions instead.
#[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
pub type DioxusTray = ();

/// Initializes a desktop tray icon and provides it as context.
///
/// On desktop non-OHOS targets this builds the `tray-icon` handle from `menu`
/// and `icon`. On iOS/Android/OHOS there is no desktop tray API: the
/// parameters are consumed and ignored, and the placeholder `()` handle is
/// returned (the OHOS status bar tray uses the `TrayItem` model instead).
pub fn init_tray_icon(menu: DioxusTrayMenu, icon: Option<DioxusTrayIcon>) -> DioxusTray {
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    {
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
    #[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
    {
        // Desktop tray icons are unavailable on mobile/OHOS; the OHOS status
        // bar tray is managed through the `TrayItem` model instead.
        let _ = (menu, icon);
    }
}

/// Returns a default tray icon menu
pub fn default_tray_icon() -> DioxusTrayMenu {
    #[cfg(all(
        any(target_os = "windows", target_os = "linux", target_os = "macos"),
        not(target_env = "ohos")
    ))]
    {
        use tray_icon::menu::{Menu, PredefinedMenuItem};
        let tray_menu = Menu::new();
        tray_menu
            .append_items(&[&PredefinedMenuItem::quit(None)])
            .unwrap();
        tray_menu
    }
}

/// Provides a hook to the tray icon
#[cfg(all(
    any(target_os = "windows", target_os = "linux", target_os = "macos"),
    not(target_env = "ohos")
))]
pub fn use_tray_icon() -> Option<tray_icon::TrayIcon> {
    use_hook(try_consume_context)
}

/// Pure OHOS status bar tray model, validation and error classification.
/// Compiled for OpenHarmony and host unit tests.
#[cfg(any(test, target_env = "ohos"))]
mod ohos_model {
    use crate::menu_model::{AboutMetadata, PredefinedType};
    use std::fmt;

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

    /// Maps a status bar `click_type` into a [`TrayIconEvent`].
    ///
    /// Unknown click types are preserved as [`TrayIconEvent::Unknown`] so event
    /// handlers can observe them instead of losing the event.
    pub fn tray_icon_event_from_click_type(click_type: &str) -> TrayIconEvent {
        match click_type {
            "leftClick" => TrayIconEvent::LeftClick,
            "rightClick" => TrayIconEvent::RightClick,
            other => TrayIconEvent::Unknown(other.to_string()),
        }
    }

    /// Maps a status bar menu code into a [`TrayMenuEvent`].
    pub fn tray_menu_event_from_code(menu_code: String) -> TrayMenuEvent {
        TrayMenuEvent { menu_code }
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

        /// UT for statusbar event thread icon click mapping.
        /// # Brief: left/right click map and unknown click types are preserved.
        #[test]
        fn ut_tray_icon_event_from_click_type_known_and_unknown() {
            assert_eq!(
                tray_icon_event_from_click_type("leftClick"),
                TrayIconEvent::LeftClick
            );
            assert_eq!(
                tray_icon_event_from_click_type("rightClick"),
                TrayIconEvent::RightClick
            );
            assert_eq!(
                tray_icon_event_from_click_type("middleClick"),
                TrayIconEvent::Unknown("middleClick".to_string())
            );
            assert_eq!(
                tray_icon_event_from_click_type(""),
                TrayIconEvent::Unknown(String::new())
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

        /// UT for menu click mapping.
        /// # Brief: menu_code is preserved in the mapped TrayMenuEvent.
        #[test]
        fn ut_statusbar_event_thread_maps_menu_click() {
            assert_eq!(
                tray_menu_event_from_code("actions".to_string()),
                TrayMenuEvent {
                    menu_code: "actions".to_string()
                }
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

#[cfg(target_env = "ohos")]
pub use ohos_model::{
    builtin_tray_click_action, TrayAddPayload, TrayClickAction, TrayError, TrayIconEvent,
    TrayIconImage, TrayItem, TrayMenuAction, TrayMenuEvent, TrayMenuItem, TrayMenuItemOptions,
    TrayQuickOperation, TraySubMenuItem, TrayUpdateIconPayload,
};

#[cfg(target_env = "ohos")]
mod ohos_platforms {
    use super::ohos_model::{
        classify_statusbar_error, predefined_request_parts, tray_icon_event_from_click_type,
        tray_menu_event_from_code, validate_hover_tips, validate_menu_groups, TrayAddPayload,
        TrayError, TrayIconImage, TrayItem, TrayMenuItem,
    };
    use crate::ipc::UserWindowEvent;
    use crate::menu_model::{to_plugin_about_metadata, PredefinedType};
    use crate::util::RefreshableSlot;
    use openharmony_ability::OpenHarmonyApp;
    use openharmony_ability_plugin_statusbar::{
        StatusBarAddRequest, StatusBarClickEvent, StatusBarClient, StatusBarMenuAction,
        StatusBarMenuItem, StatusBarMenuItemOptions, StatusBarPredefinedRequest,
        StatusBarRemoveRequest, StatusBarSubMenuItem, StatusBarUpdateIconRequest,
        StatusBarUpdateMenuRequest, StatusBarUpdateTipsRequest,
    };
    use std::sync::{Arc, Mutex};
    use tao::event_loop::EventLoopProxy;

    static CLIENT: RefreshableSlot<Arc<StatusBarClient>> = RefreshableSlot::new();
    static ITEM: Mutex<Option<TrayItem>> = Mutex::new(None);
    static SHUTDOWN: Mutex<Option<crossbeam_channel::Sender<()>>> = Mutex::new(None);

    fn reset_state() {
        if let Some(stop) = SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // A send failure only means the event thread already exited (its
            // receiver was dropped), so there is nothing left to stop.
            if let Err(err) = stop.send(()) {
                tracing::debug!("OHOS status bar event thread already stopped: {err}");
            }
        }
        CLIENT.clear();
        *ITEM.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub(crate) fn init(
        app: &OpenHarmonyApp,
        proxy: EventLoopProxy<UserWindowEvent>,
    ) -> Result<(), String> {
        reset_state();
        let client =
            StatusBarClient::new(app).map_err(crate::ohos_boot::statusbar_client_init_error)?;
        let rx = client.subscribe_events().map_err(|err| {
            reset_state();
            crate::ohos_boot::statusbar_subscribe_error(err)
        })?;
        let (stop_tx, stop_rx) = crossbeam_channel::unbounded::<()>();
        let spawn_result = std::thread::Builder::new()
            .name("dioxus-statusbar-events".to_string())
            .spawn(move || loop {
                let event = crossbeam_channel::select! {
                    recv(rx) -> event => match event {
                        Ok(event) => event,
                        Err(_) => break,
                    },
                    recv(stop_rx) -> _ => break,
                };
                let user_event = match event {
                    StatusBarClickEvent::IconClick { click_type } => {
                        let icon_event = tray_icon_event_from_click_type(&click_type);
                        UserWindowEvent::OhosTrayIconEvent(icon_event)
                    }
                    StatusBarClickEvent::MenuClick { menu_code } => {
                        UserWindowEvent::OhosTrayMenuEvent(tray_menu_event_from_code(menu_code))
                    }
                };
                if proxy.send_event(user_event).is_err() {
                    break;
                }
            });
        if let Err(err) = spawn_result {
            reset_state();
            return Err(crate::ohos_boot::statusbar_thread_spawn_error(err));
        }
        *SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        CLIENT.replace(Arc::new(client));
        Ok(())
    }

    fn client() -> Result<Arc<StatusBarClient>, TrayError> {
        CLIENT.get_cloned().ok_or(TrayError::BridgeUnavailable)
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
    pub async fn add(item: TrayItem) -> Result<(), TrayError> {
        item.validate()?;
        let payload = item.to_add_payload();
        let request = build_add_request(&payload);
        client()?.add(request).await.map_err(map_plugin_error)?;
        let mut guard = ITEM.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(item.normalized());
        Ok(())
    }

    /// Removes the tray item from the OHOS status bar.
    pub async fn remove() -> Result<(), TrayError> {
        client()?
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
        client()?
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
        client()?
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
        client()?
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
        client()?
            .execute_predefined(request)
            .await
            .map_err(map_plugin_error)
    }

    /// Returns the shadow tray item snapshot (autotest only).
    #[cfg(all(feature = "autotest", target_env = "ohos"))]
    pub fn query_statusbar_items() -> Result<Vec<TrayItem>, String> {
        client().map_err(|err| err.to_string())?;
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
    /// Source assertion for placeholder type docs and OHOS tray parameter consumption.
    /// # Brief: DioxusTrayMenu/TrayIcon/Tray placeholders document API compatibility and the status bar model; DioxusMenuIcon documents MenuItemData bytes rather than muda Icon; init_tray_icon has no allow(unused) and consumes params on OHOS.
    #[test]
    fn ut_placeholder_types_documented_source() {
        let source = include_str!("trayicon.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let block_before = |needle: &str| -> String {
            let index = production
                .find(needle)
                .unwrap_or_else(|| panic!("missing: {needle}"));
            let start = production[..index]
                .rfind("\n\n")
                .map(|position| position + 2)
                .unwrap_or(0);
            production[start..index].to_string()
        };
        for (needle, model_hint) in [
            ("pub type DioxusTrayMenu = ();", "TrayItem"),
            ("pub type DioxusTrayIcon = ();", "TrayIconImage"),
            ("pub type DioxusTray = ();", "status bar item"),
        ] {
            let block = block_before(needle);
            assert!(block.contains("Placeholder"), "{needle}: {block}");
            assert!(
                block.contains("API name compatibility"),
                "{needle}: {block}"
            );
            assert!(block.contains("OHOS"), "{needle}: {block}");
            assert!(block.contains(model_hint), "{needle}: {block}");
        }

        let fn_start = production
            .find("pub fn init_tray_icon(")
            .expect("init_tray_icon present");
        let header = &production[fn_start.saturating_sub(200)..fn_start];
        assert!(
            !header.contains("allow(unused)"),
            "init_tray_icon header: {header}"
        );
        let fn_end = production
            .find("/// Returns a default tray icon menu")
            .expect("default_tray_icon doc present");
        let body = &production[fn_start..fn_end];
        assert!(
            body.contains("let _ = (menu, icon);"),
            "init_tray_icon OHOS branch: {body}"
        );
        assert!(
            body.contains(
                "#[cfg(any(target_os = \"ios\", target_os = \"android\", target_env = \"ohos\"))]"
            ),
            "init_tray_icon mobile/OHOS cfg: {body}"
        );

        let menubar = include_str!("menubar.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let icon_index = menubar
            .find("pub type DioxusMenuIcon = ();")
            .expect("DioxusMenuIcon placeholder present");
        let icon_start = menubar[..icon_index]
            .rfind("\n\n")
            .map(|position| position + 2)
            .unwrap_or(0);
        let icon_block = &menubar[icon_start..icon_index];
        assert!(icon_block.contains("Placeholder"), "{icon_block}");
        assert!(icon_block.contains("MenuItemData"), "{icon_block}");
        assert!(icon_block.contains("muda"), "{icon_block}");
        assert!(icon_block.contains("not through"), "{icon_block}");
    }
}
