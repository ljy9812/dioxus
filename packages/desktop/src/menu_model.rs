//! Pure OHOS menu model, conversion to plugin wire data, error classification
//! and menu events. Compiled for OpenHarmony and host unit tests only.

use crate::accelerator::Accelerator;
use crate::window_ops::MAIN_WINDOW_ID;
use std::collections::{HashMap, HashSet};
use std::fmt;

/// A menu consisting of top-level entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Menu {
    entries: Vec<MenuEntry>,
}

impl Menu {
    /// Creates an empty menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a single entry.
    pub fn append(&mut self, entry: impl Into<MenuEntry>) -> &mut Self {
        self.entries.push(entry.into());
        self
    }

    /// Appends several entries.
    pub fn append_items(&mut self, entries: impl IntoIterator<Item = MenuEntry>) -> &mut Self {
        self.entries.extend(entries);
        self
    }

    /// Returns the top-level entries.
    pub fn items(&self) -> &[MenuEntry] {
        &self.entries
    }

    /// Converts the menu tree into plugin wire items using preorder synthetic ids.
    pub fn to_menu_item_data(&self) -> Vec<MenuItemData> {
        let mut ordinal = 0usize;
        convert_entries(&self.entries, &mut ordinal)
    }
}

/// One entry of a menu or submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    /// A normal menu item.
    Item(MenuItem),
    /// A checkable menu item.
    Check(CheckMenuItem),
    /// A separator line.
    Separator,
    /// A nested submenu.
    Submenu(Submenu),
    /// A predefined platform action.
    Predefined(PredefinedMenuItem),
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

impl From<&MenuItem> for MenuEntry {
    fn from(item: &MenuItem) -> Self {
        Self::Item(item.clone())
    }
}

impl From<CheckMenuItem> for MenuEntry {
    fn from(item: CheckMenuItem) -> Self {
        Self::Check(item)
    }
}

impl From<&CheckMenuItem> for MenuEntry {
    fn from(item: &CheckMenuItem) -> Self {
        Self::Check(item.clone())
    }
}

impl From<Submenu> for MenuEntry {
    fn from(submenu: Submenu) -> Self {
        Self::Submenu(submenu)
    }
}

impl From<&Submenu> for MenuEntry {
    fn from(submenu: &Submenu) -> Self {
        Self::Submenu(submenu.clone())
    }
}

impl From<PredefinedMenuItem> for MenuEntry {
    fn from(item: PredefinedMenuItem) -> Self {
        Self::Predefined(item)
    }
}

impl From<&PredefinedMenuItem> for MenuEntry {
    fn from(item: &PredefinedMenuItem) -> Self {
        Self::Predefined(item.clone())
    }
}

/// A regular menu item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    /// Stable item id.
    pub id: String,
    /// Visible label.
    pub text: String,
    /// Whether the item can be activated.
    pub enabled: bool,
    /// Optional accelerator chord.
    pub accelerator: Option<Accelerator>,
    /// Whether the accelerator is display-only.
    pub accelerator_display_only: Option<bool>,
    /// Optional encoded image bytes.
    pub icon: Option<Vec<u8>>,
    /// Optional native icon identifier.
    pub native_icon: Option<String>,
}

impl MenuItem {
    /// Creates a menu item with an explicit id.
    ///
    /// Unlike muda's `MenuItem::new`, the OHOS menu model requires an explicit
    /// id through `with_id`. The model is a snapshot without a native handle,
    /// so mutations must be followed by `set_menubar` or `popup_menu` to take
    /// effect.
    pub fn with_id(
        id: impl Into<String>,
        text: impl Into<String>,
        enabled: bool,
        accelerator: Option<Accelerator>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            enabled,
            accelerator,
            accelerator_display_only: None,
            icon: None,
            native_icon: None,
        }
    }

    /// Attaches encoded icon bytes.
    pub fn with_icon(mut self, icon: Vec<u8>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Attaches a native icon identifier.
    pub fn with_native_icon(mut self, native_icon: impl Into<String>) -> Self {
        self.native_icon = Some(native_icon.into());
        self
    }

    /// Marks the accelerator as display-only.
    pub fn with_accelerator_display_only(mut self, display_only: bool) -> Self {
        self.accelerator_display_only = Some(display_only);
        self
    }

    /// Updates the visible label.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Updates whether the item can be activated.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Updates the accelerator chord.
    pub fn set_accelerator(&mut self, accelerator: Option<Accelerator>) {
        self.accelerator = accelerator;
    }

    /// Updates whether the accelerator is display-only.
    pub fn set_accelerator_display_only(&mut self, display_only: Option<bool>) {
        self.accelerator_display_only = display_only;
    }
}

/// A checkable menu item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckMenuItem {
    /// Stable item id.
    pub id: String,
    /// Visible label.
    pub text: String,
    /// Whether the item can be activated.
    pub enabled: bool,
    /// Whether the item is checked.
    pub checked: bool,
    /// Optional accelerator chord.
    pub accelerator: Option<Accelerator>,
    /// Whether the accelerator is display-only.
    pub accelerator_display_only: Option<bool>,
}

impl CheckMenuItem {
    /// Creates a checkable menu item with an explicit id.
    ///
    /// The model is a snapshot without a native handle; mutations must be
    /// followed by `set_menubar` or `popup_menu` to take effect.
    pub fn with_id(
        id: impl Into<String>,
        text: impl Into<String>,
        enabled: bool,
        checked: bool,
        accelerator: Option<Accelerator>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            enabled,
            checked,
            accelerator,
            accelerator_display_only: None,
        }
    }

    /// Marks the accelerator as display-only.
    pub fn with_accelerator_display_only(mut self, display_only: bool) -> Self {
        self.accelerator_display_only = Some(display_only);
        self
    }

    /// Updates the visible label.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Updates whether the item can be activated.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Updates the checked state.
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    /// Updates the accelerator chord.
    pub fn set_accelerator(&mut self, accelerator: Option<Accelerator>) {
        self.accelerator = accelerator;
    }

    /// Updates whether the accelerator is display-only.
    pub fn set_accelerator_display_only(&mut self, display_only: Option<bool>) {
        self.accelerator_display_only = display_only;
    }
}

/// A nested submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submenu {
    /// Visible label.
    pub text: String,
    /// Whether the submenu can be opened.
    pub enabled: bool,
    /// Child entries.
    pub entries: Vec<MenuEntry>,
}

impl Submenu {
    /// Creates an empty submenu.
    pub fn new(text: impl Into<String>, enabled: bool) -> Self {
        Self {
            text: text.into(),
            enabled,
            entries: Vec::new(),
        }
    }

    /// Updates the visible label.
    ///
    /// The model is a snapshot without a native handle; mutations must be
    /// followed by `set_menubar` or `popup_menu` to take effect.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Updates whether the submenu can be opened.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Appends a single entry.
    pub fn append(&mut self, entry: impl Into<MenuEntry>) -> &mut Self {
        self.entries.push(entry.into());
        self
    }

    /// Appends several entries.
    pub fn append_items(&mut self, entries: impl IntoIterator<Item = MenuEntry>) -> &mut Self {
        self.entries.extend(entries);
        self
    }
}

/// Predefined platform action kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredefinedType {
    /// Separator line.
    Separator,
    /// Copy.
    Copy,
    /// Cut.
    Cut,
    /// Paste.
    Paste,
    /// Select all.
    SelectAll,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Minimize window.
    Minimize,
    /// Maximize window.
    Maximize,
    /// Enter fullscreen.
    Fullscreen,
    /// Recover window.
    Recover,
    /// Restore window.
    Restore,
    /// Destroy window.
    DestroyWindow,
    /// Close window.
    Close,
    /// Quit application.
    Quit,
    /// About dialog.
    About,
    /// Hide application.
    Hide,
    /// Hide other applications.
    HideOthers,
    /// Show all applications.
    ShowAll,
    /// Services.
    Services,
    /// Bring all to front.
    BringAllToFront,
    /// No-op predefined kind.
    None,
}

impl PredefinedType {
    /// Returns the exact plugin wire string for this predefined kind.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Separator => "separator",
            Self::Copy => "copy",
            Self::Cut => "cut",
            Self::Paste => "paste",
            Self::SelectAll => "selectAll",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Fullscreen => "fullscreen",
            Self::Recover => "recover",
            Self::Restore => "restore",
            Self::DestroyWindow => "destroyWindow",
            Self::Close => "close",
            Self::Quit => "quit",
            Self::About => "about",
            Self::Hide => "hide",
            Self::HideOthers => "hideOthers",
            Self::ShowAll => "showAll",
            Self::Services => "services",
            Self::BringAllToFront => "bringAllToFront",
            Self::None => "none",
        }
    }
}

/// Metadata for the predefined `about` action.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AboutMetadata {
    /// Application name.
    pub name: Option<String>,
    /// Application version.
    pub version: Option<String>,
    /// Short version string.
    pub short_version: Option<String>,
    /// Authors.
    pub authors: Option<Vec<String>>,
    /// Comments.
    pub comments: Option<String>,
    /// Copyright line.
    pub copyright: Option<String>,
    /// License text.
    pub license: Option<String>,
    /// Website URL.
    pub website: Option<String>,
}

/// A predefined platform menu entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredefinedMenuItem {
    /// Predefined kind.
    pub kind: PredefinedType,
    /// Optional label.
    pub text: Option<String>,
    /// Optional about metadata (only used by [`PredefinedType::About`]).
    pub about: Option<AboutMetadata>,
}

impl PredefinedMenuItem {
    /// Creates a predefined item.
    pub fn new(kind: PredefinedType, text: Option<String>) -> Self {
        Self {
            kind,
            text,
            about: None,
        }
    }

    /// Creates a separator item.
    pub fn separator() -> Self {
        Self::new(PredefinedType::Separator, None)
    }

    /// Creates an undo item.
    pub fn undo() -> Self {
        Self::new(PredefinedType::Undo, None)
    }

    /// Creates a redo item.
    pub fn redo() -> Self {
        Self::new(PredefinedType::Redo, None)
    }

    /// Creates a cut item.
    pub fn cut() -> Self {
        Self::new(PredefinedType::Cut, None)
    }

    /// Creates a copy item.
    pub fn copy() -> Self {
        Self::new(PredefinedType::Copy, None)
    }

    /// Creates a paste item.
    pub fn paste() -> Self {
        Self::new(PredefinedType::Paste, None)
    }

    /// Creates a select-all item.
    pub fn select_all() -> Self {
        Self::new(PredefinedType::SelectAll, None)
    }

    /// Creates a fullscreen item.
    pub fn fullscreen() -> Self {
        Self::new(PredefinedType::Fullscreen, None)
    }

    /// Creates a hide item.
    pub fn hide() -> Self {
        Self::new(PredefinedType::Hide, None)
    }

    /// Creates a hide-others item.
    pub fn hide_others() -> Self {
        Self::new(PredefinedType::HideOthers, None)
    }

    /// Creates a show-all item.
    pub fn show_all() -> Self {
        Self::new(PredefinedType::ShowAll, None)
    }

    /// Creates a minimize item.
    pub fn minimize() -> Self {
        Self::new(PredefinedType::Minimize, None)
    }

    /// Creates a maximize item.
    pub fn maximize() -> Self {
        Self::new(PredefinedType::Maximize, None)
    }

    /// Creates a close-window item.
    pub fn close_window() -> Self {
        Self::new(PredefinedType::Close, None)
    }

    /// Creates a quit item.
    pub fn quit() -> Self {
        Self::new(PredefinedType::Quit, None)
    }

    /// Creates an about item with metadata.
    pub fn about(metadata: AboutMetadata) -> Self {
        Self {
            kind: PredefinedType::About,
            text: None,
            about: Some(metadata),
        }
    }
}

/// Wire-equivalent pure menu item data (matches `plugin-menu`'s `MenuItemData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemData {
    /// Item id.
    pub id: String,
    /// Item type (`item`, `icon`, `check`, `separator`, `submenu`, `predefined`).
    pub item_type: String,
    /// Visible text.
    pub text: Option<String>,
    /// Enabled flag.
    pub enabled: Option<bool>,
    /// Canonical accelerator string.
    pub accelerator: Option<String>,
    /// Whether the accelerator is display-only.
    pub accelerator_display_only: Option<bool>,
    /// Predefined type wire string.
    pub predefined_type: Option<String>,
    /// Checked state.
    pub checked: Option<bool>,
    /// Encoded icon bytes.
    pub icon: Option<Vec<u8>>,
    /// Native icon identifier.
    pub native_icon: Option<String>,
    /// Nested submenu items.
    pub submenu_items: Option<Vec<MenuItemData>>,
    /// About metadata.
    pub about_metadata: Option<AboutMetadata>,
}

fn convert_entries(entries: &[MenuEntry], ordinal: &mut usize) -> Vec<MenuItemData> {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        out.push(convert_entry(entry, ordinal));
    }
    out
}

fn convert_entry(entry: &MenuEntry, ordinal: &mut usize) -> MenuItemData {
    let current = *ordinal;
    *ordinal = ordinal.saturating_add(1);
    match entry {
        MenuEntry::Item(item) => {
            let has_icon = item.icon.is_some() || item.native_icon.is_some();
            MenuItemData {
                id: item.id.clone(),
                item_type: if has_icon { "icon" } else { "item" }.to_string(),
                text: Some(item.text.clone()),
                enabled: Some(item.enabled),
                accelerator: item.accelerator.as_ref().map(Accelerator::canonical),
                accelerator_display_only: item.accelerator_display_only,
                predefined_type: None,
                checked: None,
                icon: item.icon.clone(),
                native_icon: item.native_icon.clone(),
                submenu_items: None,
                about_metadata: None,
            }
        }
        MenuEntry::Check(item) => MenuItemData {
            id: item.id.clone(),
            item_type: "check".to_string(),
            text: Some(item.text.clone()),
            enabled: Some(item.enabled),
            accelerator: item.accelerator.as_ref().map(Accelerator::canonical),
            accelerator_display_only: item.accelerator_display_only,
            predefined_type: None,
            checked: Some(item.checked),
            icon: None,
            native_icon: None,
            submenu_items: None,
            about_metadata: None,
        },
        MenuEntry::Separator => separator_data(current),
        MenuEntry::Submenu(submenu) => {
            let children = convert_entries(&submenu.entries, ordinal);
            MenuItemData {
                id: format!("__dioxus_submenu_{current}"),
                item_type: "submenu".to_string(),
                text: Some(submenu.text.clone()),
                enabled: Some(submenu.enabled),
                accelerator: None,
                accelerator_display_only: None,
                predefined_type: None,
                checked: None,
                icon: None,
                native_icon: None,
                submenu_items: Some(children),
                about_metadata: None,
            }
        }
        MenuEntry::Predefined(item) => match item.kind {
            PredefinedType::Separator => separator_data(current),
            kind => MenuItemData {
                id: format!("__dioxus_predefined_{current}"),
                item_type: "predefined".to_string(),
                text: item.text.clone(),
                enabled: Some(true),
                accelerator: None,
                accelerator_display_only: None,
                predefined_type: Some(kind.as_str().to_string()),
                checked: None,
                icon: None,
                native_icon: None,
                submenu_items: None,
                about_metadata: if kind == PredefinedType::About {
                    item.about.clone()
                } else {
                    None
                },
            },
        },
    }
}

fn separator_data(ordinal: usize) -> MenuItemData {
    MenuItemData {
        id: format!("__dioxus_separator_{ordinal}"),
        item_type: "separator".to_string(),
        text: None,
        enabled: None,
        accelerator: None,
        accelerator_display_only: None,
        predefined_type: None,
        checked: None,
        icon: None,
        native_icon: None,
        submenu_items: None,
        about_metadata: None,
    }
}

/// Returns the standard Window/Edit (plus debug Help) menu structure.
pub fn default_menu(debug: bool) -> Menu {
    let mut menu = Menu::new();

    let mut window_menu = Submenu::new("Window", true);
    window_menu.append_items([
        PredefinedMenuItem::fullscreen().into(),
        PredefinedMenuItem::separator().into(),
        PredefinedMenuItem::hide().into(),
        PredefinedMenuItem::hide_others().into(),
        PredefinedMenuItem::show_all().into(),
        PredefinedMenuItem::maximize().into(),
        PredefinedMenuItem::minimize().into(),
        PredefinedMenuItem::close_window().into(),
        PredefinedMenuItem::separator().into(),
        PredefinedMenuItem::quit().into(),
    ]);

    let mut edit_menu = Submenu::new("Edit", true);
    edit_menu.append_items([
        PredefinedMenuItem::undo().into(),
        PredefinedMenuItem::redo().into(),
        PredefinedMenuItem::separator().into(),
        PredefinedMenuItem::cut().into(),
        PredefinedMenuItem::copy().into(),
        PredefinedMenuItem::paste().into(),
        PredefinedMenuItem::separator().into(),
        PredefinedMenuItem::select_all().into(),
    ]);

    menu.append(window_menu);
    menu.append(edit_menu);

    if debug {
        let mut help_menu = Submenu::new("Help", true);
        help_menu.append(MenuItem::with_id(
            "dioxus-toggle-dev-tools",
            "Toggle Developer Tools",
            true,
            None,
        ));
        help_menu.append(MenuItem::with_id(
            "dioxus-float-top",
            "Float on Top (dev mode only)",
            true,
            None,
        ));
        menu.append(help_menu);
    }

    menu
}

/// A command item displayed in a native OHOS command popup menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuCommandItem {
    /// Stable item id.
    pub id: String,
    /// Visible label.
    pub text: String,
    /// Whether the item can be activated.
    pub enabled: bool,
}

/// Validates a command popup request using the same single message as plugin-menu.
pub(crate) fn validate_command_popup(
    window_id: &str,
    items: &[MenuCommandItem],
    x: f64,
    y: f64,
    restore_focus_id: Option<&str>,
) -> Result<(), MenuError> {
    let mut identifiers = HashSet::new();
    if window_id.is_empty()
        || !x.is_finite()
        || !y.is_finite()
        || x < 0.0
        || y < 0.0
        || restore_focus_id.is_some_and(|identifier| identifier.trim().is_empty())
        || items.is_empty()
        || items.len() > 128
        || items.iter().any(|item| {
            item.id.trim().is_empty()
                || item.text.trim().is_empty()
                || !identifiers.insert(item.id.as_str())
        })
    {
        return Err(MenuError::Plugin(
            "Invalid command menu window, items or position".to_string(),
        ));
    }
    Ok(())
}

/// Validates an application menubar popup request using the plugin-menu message.
pub(crate) fn validate_menubar_popup(
    window_id: &str,
    x: f64,
    y: f64,
    restore_focus_id: Option<&str>,
) -> Result<(), MenuError> {
    if window_id.is_empty()
        || !x.is_finite()
        || !y.is_finite()
        || restore_focus_id.is_some_and(|identifier| identifier.trim().is_empty())
    {
        return Err(MenuError::Plugin(
            "Invalid application menu window, position or focus target".to_string(),
        ));
    }
    Ok(())
}

/// Errors returned by OHOS menu operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuError {
    /// The target window is unavailable.
    WindowUnavailable,
    /// Popup coordinates were not finite.
    InvalidPosition,
    /// The menu bridge is not initialized.
    BridgeUnavailable,
    /// The menu is not ready yet.
    NotReady(String),
    /// The plugin rejected the operation.
    Plugin(String),
}

impl fmt::Display for MenuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowUnavailable => {
                f.write_str("the target window is unavailable for menu operations")
            }
            Self::InvalidPosition => f.write_str("menu coordinates must be finite"),
            Self::BridgeUnavailable => f.write_str("the OHOS menu bridge is not initialized"),
            Self::NotReady(message) => write!(f, "the OHOS menu is not ready: {message}"),
            Self::Plugin(message) => write!(f, "menu plugin error: {message}"),
        }
    }
}

impl std::error::Error for MenuError {}

/// Maps a tao window id into the plugin's window key.
pub(crate) fn window_key(window_id: Option<i64>) -> Result<String, MenuError> {
    match window_id {
        Some(MAIN_WINDOW_ID) => Ok("main".to_string()),
        Some(id) if id > 0 => Ok(id.to_string()),
        _ => Err(MenuError::WindowUnavailable),
    }
}

/// Exact error message returned when the menu window key was never recorded.
// Used by OHOS autotest hooks and host unit tests.
#[cfg_attr(not(any(test, feature = "autotest")), allow(dead_code))]
pub(crate) const MENU_WINDOW_NOT_INITIALIZED: &str = "menu window is not initialized";

/// Tracks the menu window key derived from the actual runtime window id.
///
/// The autotest hooks and event forwarding must use the key recorded from the
/// real window rather than a hard-coded `"main"`.
#[derive(Debug, Clone, Default)]
pub(crate) struct MenuWindowRegistry {
    key: Option<String>,
}

impl MenuWindowRegistry {
    /// Creates an empty registry with no recorded window key.
    pub(crate) const fn new() -> Self {
        Self { key: None }
    }

    /// Records and returns the plugin key for the given tao window id.
    ///
    /// On mapping failure the previously recorded key is left unchanged.
    pub(crate) fn record(&mut self, window_id: Option<i64>) -> Result<String, MenuError> {
        let key = window_key(window_id)?;
        self.key = Some(key.clone());
        Ok(key)
    }

    /// Returns the recorded window key, or the exact uninitialized error message.
    // Used by OHOS autotest hooks and host unit tests.
    #[cfg_attr(not(any(test, feature = "autotest")), allow(dead_code))]
    pub(crate) fn resolve(&self) -> Result<String, String> {
        self.key
            .clone()
            .ok_or_else(|| MENU_WINDOW_NOT_INITIALIZED.to_string())
    }

    /// Clears the recorded key.
    pub(crate) fn clear(&mut self) {
        self.key = None;
    }
}

/// Token identifying one scheduled menu write for a window key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuWriteToken {
    key: String,
    seq: u64,
    user: bool,
    session_epoch: u64,
}

// Token accessors are used by host unit tests only; production scheduling
// reads the token fields directly.
#[cfg_attr(not(test), allow(dead_code))]
impl MenuWriteToken {
    /// Returns the window key this write targets.
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// Returns the monotonically increasing sequence assigned when scheduled.
    pub(crate) fn seq(&self) -> u64 {
        self.seq
    }

    /// Returns whether this token represents a user-initiated write.
    pub(crate) fn is_user(&self) -> bool {
        self.user
    }
}

/// Per-window-key write ordering coordinator for menu updates.
///
/// Default initialization writes are skipped when a user write was scheduled
/// after them, while user writes always apply.
#[derive(Debug)]
pub(crate) struct MenuWriteCoordinator {
    next_seq: u64,
    last_user_seq: HashMap<String, u64>,
    session_epoch: u64,
}

impl Default for MenuWriteCoordinator {
    fn default() -> Self {
        Self {
            next_seq: 0,
            last_user_seq: HashMap::new(),
            session_epoch: 1,
        }
    }
}

impl MenuWriteCoordinator {
    /// Creates a coordinator with no scheduled writes.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Schedules a default initialization write for `key`.
    pub(crate) fn schedule_default(&mut self, key: impl Into<String>) -> MenuWriteToken {
        self.schedule(key.into(), false)
    }

    /// Schedules a user-initiated write for `key`.
    pub(crate) fn schedule_user(&mut self, key: impl Into<String>) -> MenuWriteToken {
        self.schedule(key.into(), true)
    }

    fn schedule(&mut self, key: String, user: bool) -> MenuWriteToken {
        self.next_seq += 1;
        let seq = self.next_seq;
        if user {
            self.last_user_seq.insert(key.clone(), seq);
        }
        MenuWriteToken {
            key,
            seq,
            user,
            session_epoch: self.session_epoch,
        }
    }

    /// Returns whether `token` should still be applied.
    ///
    /// Tokens from a cleared session never apply. User writes always apply.
    /// Default writes apply only when their sequence is greater than the last
    /// scheduled user write for the same window key.
    pub(crate) fn should_apply(&self, token: &MenuWriteToken) -> bool {
        if token.session_epoch != self.session_epoch {
            return false;
        }
        if token.user {
            return true;
        }
        let last_user = self.last_user_seq.get(&token.key).copied().unwrap_or(0);
        token.seq > last_user
    }

    /// Resets all scheduling state and invalidates outstanding tokens.
    pub(crate) fn clear(&mut self) {
        self.next_seq = 0;
        self.last_user_seq.clear();
        self.session_epoch = self.session_epoch.wrapping_add(1).max(1);
    }
}

/// Classifies an error message returned by the menu bridge into [`MenuError`].
pub(crate) fn classify_menu_error(message: &str) -> MenuError {
    if message.contains("MenuBridgePlugin is not registered")
        || message.contains("Menu bridge session has been closed")
        || message.contains("Menu bridge session is no longer active")
        || message.contains("Menu session has been destroyed")
    {
        return MenuError::BridgeUnavailable;
    }
    if message.contains("No menu window '") {
        return MenuError::WindowUnavailable;
    }
    if message.contains("Menu attachment was cancelled")
        || message.contains("Menu ownership changed before attachment")
    {
        return MenuError::NotReady(message.to_string());
    }
    MenuError::Plugin(message.to_string())
}

/// Menu events delivered to the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEvent {
    /// A menu item was clicked.
    ItemClick {
        /// Clicked item id.
        menu_id: String,
        /// Window the menu belonged to.
        window_id: Option<String>,
    },
    /// A menu is about to open.
    WillOpen {
        /// Window the menu belongs to.
        window_id: String,
    },
}

/// Converts a menu click into a [`MenuEvent`].
pub(crate) fn menu_event_from_click(menu_id: String, window_id: Option<String>) -> MenuEvent {
    MenuEvent::ItemClick { menu_id, window_id }
}

/// Converts a menu open notification into a [`MenuEvent`].
pub(crate) fn menu_event_from_open(window_id: String) -> MenuEvent {
    MenuEvent::WillOpen { window_id }
}

/// Returns the stable error message for a synthetic menu click send attempt.
#[cfg(any(all(feature = "autotest", target_env = "ohos"), test))]
pub(crate) fn simulate_click_error(registered: bool, disconnected: bool) -> Option<&'static str> {
    if !registered {
        Some("menu event sender is not registered")
    } else if disconnected {
        Some("menu event sender is disconnected")
    } else {
        None
    }
}

/// Converts pure menu data into the plugin's `MenuItemData` (OpenHarmony only).
#[cfg(target_env = "ohos")]
pub(crate) fn to_plugin_menu_item(
    item: &MenuItemData,
) -> openharmony_ability_plugin_menu::MenuItemData {
    openharmony_ability_plugin_menu::MenuItemData {
        id: item.id.clone(),
        item_type: item.item_type.clone(),
        text: item.text.clone(),
        enabled: item.enabled,
        accelerator: item.accelerator.clone(),
        accelerator_display_only: item.accelerator_display_only,
        predefined_type: item.predefined_type.clone(),
        checked: item.checked,
        icon: item.icon.clone(),
        native_icon: item.native_icon.clone(),
        submenu_items: item
            .submenu_items
            .as_ref()
            .map(|children| children.iter().map(to_plugin_menu_item).collect()),
        about_metadata: item.about_metadata.as_ref().map(to_plugin_about_metadata),
    }
}

/// Converts pure about metadata into the plugin's `AboutMetadataData` (OHOS only).
#[cfg(target_env = "ohos")]
pub(crate) fn to_plugin_about_metadata(
    metadata: &AboutMetadata,
) -> openharmony_ability_plugin_menu::AboutMetadataData {
    openharmony_ability_plugin_menu::AboutMetadataData {
        name: metadata.name.clone(),
        version: metadata.version.clone(),
        short_version: metadata.short_version.clone(),
        authors: metadata.authors.clone(),
        comments: metadata.comments.clone(),
        copyright: metadata.copyright.clone(),
        license: metadata.license.clone(),
        website: metadata.website.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accelerator(input: &str) -> Accelerator {
        Accelerator::parse(input).unwrap()
    }

    /// UT for nested submenu conversion and synthetic ids.
    /// # Brief: submenus become submenu items with preorder synthetic ids.
    #[test]
    fn ut_menu_item_data_maps_nested_submenu() {
        let mut file = Submenu::new("File", true);
        file.append(MenuItem::with_id("open", "Open", true, None));
        file.append(MenuItem::with_id("close", "Close", true, None));

        let mut menu = Menu::new();
        menu.append(file);

        let data = menu.to_menu_item_data();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0].item_type, "submenu");
        assert_eq!(data[0].id, "__dioxus_submenu_0");
        assert_eq!(data[0].text.as_deref(), Some("File"));
        assert_eq!(data[0].enabled, Some(true));
        let children = data[0].submenu_items.as_ref().unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].id, "open");
        assert_eq!(children[1].id, "close");
    }

    /// UT for check/icon/accelerator conversion.
    /// # Brief: check, icon and normalized accelerator fields map exactly.
    #[test]
    fn ut_menu_item_data_maps_check_and_accelerator() {
        let mut menu = Menu::new();
        menu.append(CheckMenuItem::with_id(
            "check-me",
            "Check",
            true,
            true,
            Some(accelerator("shift+ctrl+s")),
        ));
        menu.append(MenuItem::with_id("plain", "Plain", false, None));
        menu.append(MenuItem::with_id("icon", "Icon", true, None).with_icon(vec![1, 2, 3]));
        menu.append(MenuItem::with_id("native", "Native", true, None).with_native_icon("folder"));
        menu.append(
            MenuItem::with_id("accel-item", "Accel", true, Some(accelerator("ctrl+a")))
                .with_accelerator_display_only(true),
        );
        menu.append(
            CheckMenuItem::with_id(
                "check-display",
                "Check Display",
                true,
                false,
                Some(accelerator("ctrl+b")),
            )
            .with_accelerator_display_only(false),
        );

        let data = menu.to_menu_item_data();
        assert_eq!(data[0].item_type, "check");
        assert_eq!(data[0].checked, Some(true));
        assert_eq!(data[0].accelerator.as_deref(), Some("ctrl+shift+s"));
        assert_eq!(data[0].accelerator_display_only, None);
        assert_eq!(data[1].item_type, "item");
        assert_eq!(data[1].enabled, Some(false));
        assert_eq!(data[2].item_type, "icon");
        assert_eq!(data[2].icon, Some(vec![1, 2, 3]));
        assert_eq!(data[3].item_type, "icon");
        assert_eq!(data[3].native_icon.as_deref(), Some("folder"));
        assert_eq!(data[4].accelerator.as_deref(), Some("ctrl+a"));
        assert_eq!(data[4].accelerator_display_only, Some(true));
        assert_eq!(data[5].accelerator.as_deref(), Some("ctrl+b"));
        assert_eq!(data[5].accelerator_display_only, Some(false));
    }

    /// UT for predefined type strings and conversion.
    /// # Brief: all 22 predefined types have exact strings; about metadata attaches only to About.
    #[test]
    fn ut_menu_item_data_maps_predefined_types() {
        let expected = [
            (PredefinedType::Separator, "separator"),
            (PredefinedType::Copy, "copy"),
            (PredefinedType::Cut, "cut"),
            (PredefinedType::Paste, "paste"),
            (PredefinedType::SelectAll, "selectAll"),
            (PredefinedType::Undo, "undo"),
            (PredefinedType::Redo, "redo"),
            (PredefinedType::Minimize, "minimize"),
            (PredefinedType::Maximize, "maximize"),
            (PredefinedType::Fullscreen, "fullscreen"),
            (PredefinedType::Recover, "recover"),
            (PredefinedType::Restore, "restore"),
            (PredefinedType::DestroyWindow, "destroyWindow"),
            (PredefinedType::Close, "close"),
            (PredefinedType::Quit, "quit"),
            (PredefinedType::About, "about"),
            (PredefinedType::Hide, "hide"),
            (PredefinedType::HideOthers, "hideOthers"),
            (PredefinedType::ShowAll, "showAll"),
            (PredefinedType::Services, "services"),
            (PredefinedType::BringAllToFront, "bringAllToFront"),
            (PredefinedType::None, "none"),
        ];
        assert_eq!(expected.len(), 22);
        let mut menu = Menu::new();
        for (kind, name) in expected {
            assert_eq!(kind.as_str(), name);
            menu.append(PredefinedMenuItem::new(kind, None));
        }
        let data = menu.to_menu_item_data();
        assert_eq!(data.len(), 22);

        let separator = &data[0];
        assert_eq!(separator.item_type, "separator");
        assert_eq!(separator.text, None);
        assert_eq!(separator.id, "__dioxus_separator_0");

        let copy = &data[1];
        assert_eq!(copy.item_type, "predefined");
        assert_eq!(copy.predefined_type.as_deref(), Some("copy"));
        assert_eq!(copy.enabled, Some(true));

        let mut about_menu = Menu::new();
        let metadata = AboutMetadata {
            name: Some("Runner".to_string()),
            ..AboutMetadata::default()
        };
        about_menu.append(PredefinedMenuItem::about(metadata.clone()));
        about_menu.append(PredefinedMenuItem {
            kind: PredefinedType::Copy,
            text: Some("Copy".to_string()),
            about: Some(metadata.clone()),
        });
        let data = about_menu.to_menu_item_data();
        assert_eq!(data[0].about_metadata, Some(metadata));
        assert_eq!(data[1].about_metadata, None);
        assert_eq!(data[1].text.as_deref(), Some("Copy"));
    }

    /// UT for preorder ordinal synthetic ids.
    /// # Brief: every node consumes an ordinal in preorder, including explicit-id items.
    #[test]
    fn ut_synthetic_ids_use_preorder_ordinal() {
        let mut submenu = Submenu::new("Sub", true);
        submenu.append(MenuEntry::Separator);
        submenu.append(MenuItem::with_id("child", "Child", true, None));

        let mut menu = Menu::new();
        menu.append(MenuEntry::Item(MenuItem::with_id(
            "first", "First", true, None,
        )));
        menu.append_items([MenuEntry::Submenu(submenu)]);
        menu.append_items([MenuEntry::Separator, PredefinedMenuItem::copy().into()]);
        menu.append(PredefinedMenuItem::separator());

        let data = menu.to_menu_item_data();
        assert_eq!(data[0].id, "first");
        assert_eq!(data[1].id, "__dioxus_submenu_1");
        let children = data[1].submenu_items.as_ref().unwrap();
        assert_eq!(children[0].id, "__dioxus_separator_2");
        assert_eq!(children[1].id, "child");
        assert_eq!(data[2].id, "__dioxus_separator_4");
        assert_eq!(data[3].id, "__dioxus_predefined_5");
        assert_eq!(data[4].id, "__dioxus_separator_6");
    }

    /// UT for the default menu structure.
    /// # Brief: Window/Edit contain the expected predefined entries and debug Help contains builtin ids.
    #[test]
    fn ut_default_menu_matches_desktop_structure() {
        let menu = default_menu(false);
        assert_eq!(menu.items().len(), 2);
        let data = menu.to_menu_item_data();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].text.as_deref(), Some("Window"));
        let window_children = data[0].submenu_items.as_ref().unwrap();
        let window_texts: Vec<_> = window_children
            .iter()
            .map(|item| item.predefined_type.as_deref().unwrap_or("separator"))
            .collect();
        assert_eq!(
            window_texts,
            vec![
                "fullscreen",
                "separator",
                "hide",
                "hideOthers",
                "showAll",
                "maximize",
                "minimize",
                "close",
                "separator",
                "quit",
            ]
        );

        assert_eq!(data[1].text.as_deref(), Some("Edit"));
        let edit_children = data[1].submenu_items.as_ref().unwrap();
        let edit_texts: Vec<_> = edit_children
            .iter()
            .map(|item| item.predefined_type.as_deref().unwrap_or("separator"))
            .collect();
        assert_eq!(
            edit_texts,
            vec![
                "undo",
                "redo",
                "separator",
                "cut",
                "copy",
                "paste",
                "separator",
                "selectAll",
            ]
        );

        let debug_menu = default_menu(true);
        let data = debug_menu.to_menu_item_data();
        assert_eq!(data.len(), 3);
        let help = &data[2];
        assert_eq!(help.text.as_deref(), Some("Help"));
        let children = help.submenu_items.as_ref().unwrap();
        assert_eq!(children[0].id, "dioxus-toggle-dev-tools");
        assert_eq!(children[0].text.as_deref(), Some("Toggle Developer Tools"));
        assert_eq!(children[1].id, "dioxus-float-top");
        assert_eq!(
            children[1].text.as_deref(),
            Some("Float on Top (dev mode only)")
        );
    }

    /// UT for window key mapping.
    /// # Brief: 0 maps to main, positive ids to decimal strings, others error.
    #[test]
    fn ut_window_key_mapping_is_exact() {
        assert_eq!(window_key(Some(0)).unwrap(), "main");
        assert_eq!(window_key(Some(1)).unwrap(), "1");
        assert_eq!(window_key(Some(5)).unwrap(), "5");
        assert_eq!(window_key(Some(i64::MAX)).unwrap(), i64::MAX.to_string());
        assert_eq!(window_key(None), Err(MenuError::WindowUnavailable));
        assert_eq!(window_key(Some(-1)), Err(MenuError::WindowUnavailable));
    }

    /// UT for the menu window registry record/resolve behavior.
    /// # Brief: 0 records "main", positive ids record decimal keys, unrecorded resolves to the exact error.
    #[test]
    fn ut_menu_window_registry_record_and_resolve() {
        let mut registry = MenuWindowRegistry::new();
        assert_eq!(
            registry.resolve(),
            Err("menu window is not initialized".to_string())
        );
        assert_eq!(registry.record(Some(0)), Ok("main".to_string()));
        assert_eq!(registry.resolve(), Ok("main".to_string()));
        assert_eq!(registry.record(Some(7)), Ok("7".to_string()));
        assert_eq!(registry.resolve(), Ok("7".to_string()));
        assert_eq!(registry.record(None), Err(MenuError::WindowUnavailable));
        assert_eq!(registry.resolve(), Ok("7".to_string()));
        registry.clear();
        assert_eq!(
            registry.resolve(),
            Err("menu window is not initialized".to_string())
        );
    }

    /// UT for menu write coordinator ordering.
    /// # Brief: default writes skip after a later user schedule; user tokens always apply; keys are independent.
    #[test]
    fn ut_menu_write_coordinator_ordering() {
        let mut coordinator = MenuWriteCoordinator::new();
        let default_token = coordinator.schedule_default("main");
        let user_token = coordinator.schedule_user("main");
        assert_eq!(default_token.key(), "main");
        assert_eq!(user_token.key(), "main");
        assert!(user_token.seq() > default_token.seq());
        assert!(!default_token.is_user());
        assert!(user_token.is_user());
        assert!(!coordinator.should_apply(&default_token));
        assert!(coordinator.should_apply(&user_token));

        // User failure does not roll back the user sequence, so an earlier
        // default write is still skipped.
        let later_default = coordinator.schedule_default("main");
        assert!(coordinator.should_apply(&later_default));
        let other_key_default = coordinator.schedule_default("7");
        let other_key_user = coordinator.schedule_user("7");
        assert!(!coordinator.should_apply(&other_key_default));
        assert!(coordinator.should_apply(&other_key_user));

        let second_default_main = coordinator.schedule_default("main");
        assert!(coordinator.should_apply(&second_default_main));

        coordinator.clear();
        assert!(!coordinator.should_apply(&second_default_main));
        assert!(!coordinator.should_apply(&user_token));
        let fresh_default = coordinator.schedule_default("main");
        assert!(coordinator.should_apply(&fresh_default));
    }

    /// UT for session epoch invalidation on coordinator clear.
    /// # Brief: a stale token from a previous session never applies even when key and sequence collide with a fresh token.
    #[test]
    fn ut_menu_write_coordinator_clear_invalidates_old_session_tokens() {
        let mut coordinator = MenuWriteCoordinator::new();
        let old_default = coordinator.schedule_default("main");
        coordinator.clear();
        let new_default = coordinator.schedule_default("main");
        assert_eq!(old_default.seq(), new_default.seq());
        assert!(!coordinator.should_apply(&old_default));
        assert!(coordinator.should_apply(&new_default));

        let old_user = coordinator.schedule_user("main");
        coordinator.clear();
        assert!(!coordinator.should_apply(&old_user));
        let new_user = coordinator.schedule_user("main");
        assert!(coordinator.should_apply(&new_user));
    }

    /// UT for menu error Display strings.
    /// # Brief: each error variant has its exact stable message.
    #[test]
    fn ut_menu_error_display_is_stable() {
        assert_eq!(
            MenuError::WindowUnavailable.to_string(),
            "the target window is unavailable for menu operations"
        );
        assert_eq!(
            MenuError::InvalidPosition.to_string(),
            "menu coordinates must be finite"
        );
        assert_eq!(
            MenuError::BridgeUnavailable.to_string(),
            "the OHOS menu bridge is not initialized"
        );
        assert_eq!(
            MenuError::NotReady("wait".to_string()).to_string(),
            "the OHOS menu is not ready: wait"
        );
        assert_eq!(
            MenuError::Plugin("bad".to_string()).to_string(),
            "menu plugin error: bad"
        );
    }

    /// UT for menu error classification precedence.
    /// # Brief: message substrings classify to the exact MenuError variants.
    #[test]
    fn ut_menu_error_classification_is_exact() {
        assert_eq!(
            classify_menu_error("MenuBridgePlugin is not registered on this app"),
            MenuError::BridgeUnavailable
        );
        assert_eq!(
            classify_menu_error("Menu bridge session has been closed"),
            MenuError::BridgeUnavailable
        );
        assert_eq!(
            classify_menu_error("Menu session has been destroyed"),
            MenuError::BridgeUnavailable
        );
        assert_eq!(
            classify_menu_error("No menu window 'main' exists"),
            MenuError::WindowUnavailable
        );
        assert_eq!(
            classify_menu_error("Menu attachment was cancelled"),
            MenuError::NotReady("Menu attachment was cancelled".to_string())
        );
        assert_eq!(
            classify_menu_error("Menu ownership changed before attachment"),
            MenuError::NotReady("Menu ownership changed before attachment".to_string())
        );
        assert_eq!(
            classify_menu_error("Menu plugin rejected the requested operation"),
            MenuError::Plugin("Menu plugin rejected the requested operation".to_string())
        );
    }

    /// UT for synthetic menu click error selection.
    /// # Brief: unregistered and disconnected states produce the exact hook error strings.
    #[test]
    fn ut_simulate_click_without_registration_errors() {
        assert_eq!(
            simulate_click_error(false, false),
            Some("menu event sender is not registered")
        );
        assert_eq!(
            simulate_click_error(false, true),
            Some("menu event sender is not registered")
        );
        assert_eq!(
            simulate_click_error(true, true),
            Some("menu event sender is disconnected")
        );
        assert_eq!(simulate_click_error(true, false), None);
    }

    /// UT for command popup validation.
    /// # Brief: valid command popups pass while every invalid edge maps to the single plugin message.
    #[test]
    fn ut_validate_command_popup_accepts_valid_and_rejects_edges() {
        let items = vec![
            MenuCommandItem {
                id: "copy".into(),
                text: "Copy".into(),
                enabled: true,
            },
            MenuCommandItem {
                id: "paste".into(),
                text: "Paste".into(),
                enabled: false,
            },
        ];
        assert_eq!(
            validate_command_popup("main", &items, 0.0, 0.0, None),
            Ok(())
        );
        assert_eq!(
            validate_command_popup("7", &items, 1.5, 2.5, Some("focus-1")),
            Ok(())
        );

        let many: Vec<_> = (0..128)
            .map(|i| MenuCommandItem {
                id: format!("item-{i}"),
                text: format!("Item {i}"),
                enabled: true,
            })
            .collect();
        assert_eq!(
            validate_command_popup("main", &many, 0.0, 0.0, None),
            Ok(())
        );
        let too_many: Vec<_> = (0..129)
            .map(|i| MenuCommandItem {
                id: format!("item-{i}"),
                text: format!("Item {i}"),
                enabled: true,
            })
            .collect();

        let expected = MenuError::Plugin("Invalid command menu window, items or position".into());
        let reject = |window_id: &str, items: &[MenuCommandItem], x: f64, y: f64, restore| {
            assert_eq!(
                validate_command_popup(window_id, items, x, y, restore),
                Err(expected.clone())
            );
        };
        reject("", &items, 0.0, 0.0, None);
        reject("main", &[], 0.0, 0.0, None);
        reject("main", &too_many, 0.0, 0.0, None);
        reject("main", &items, f64::NAN, 0.0, None);
        reject("main", &items, 0.0, f64::INFINITY, None);
        reject("main", &items, -1.0, 0.0, None);
        reject("main", &items, 0.0, -1.0, None);
        reject("main", &items, 0.0, 0.0, Some("   "));
        let duplicate = vec![
            MenuCommandItem {
                id: "dup".into(),
                text: "A".into(),
                enabled: true,
            },
            MenuCommandItem {
                id: "dup".into(),
                text: "B".into(),
                enabled: true,
            },
        ];
        reject("main", &duplicate, 0.0, 0.0, None);
        let empty_id = vec![MenuCommandItem {
            id: "  ".into(),
            text: "A".into(),
            enabled: true,
        }];
        reject("main", &empty_id, 0.0, 0.0, None);
        let empty_text = vec![MenuCommandItem {
            id: "a".into(),
            text: "  ".into(),
            enabled: true,
        }];
        reject("main", &empty_text, 0.0, 0.0, None);
    }

    /// UT for menubar popup validation.
    /// # Brief: valid menubar popups pass while invalid window, position or focus target map to the plugin message.
    #[test]
    fn ut_validate_menubar_popup_accepts_and_rejects() {
        assert_eq!(validate_menubar_popup("main", 0.0, 0.0, None), Ok(()));
        assert_eq!(
            validate_menubar_popup("7", 10.0, 20.0, Some("focus")),
            Ok(())
        );

        let expected =
            MenuError::Plugin("Invalid application menu window, position or focus target".into());
        for (window_id, x, y, restore) in [
            ("", 0.0, 0.0, None),
            ("main", f64::NAN, 0.0, None),
            ("main", 0.0, f64::INFINITY, None),
            ("main", 0.0, 0.0, Some("  ")),
        ] {
            assert_eq!(
                validate_menubar_popup(window_id, x, y, restore),
                Err(expected.clone())
            );
        }
    }

    /// UT for accelerator_display_only defaults and propagation.
    /// # Brief: item/check default to None, builders roundtrip Some values and submenu/predefined stay None.
    #[test]
    fn ut_accelerator_display_only_defaults_none_and_roundtrips() {
        let item = MenuItem::with_id("item", "Item", true, Some(accelerator("ctrl+a")));
        assert_eq!(item.accelerator_display_only, None);
        let item_true = item.clone().with_accelerator_display_only(true);
        assert_eq!(item_true.accelerator_display_only, Some(true));
        let item_false = item_true.with_accelerator_display_only(false);
        assert_eq!(item_false.accelerator_display_only, Some(false));

        let check = CheckMenuItem::with_id("check", "Check", true, true, None);
        assert_eq!(check.accelerator_display_only, None);
        assert_eq!(
            check
                .clone()
                .with_accelerator_display_only(true)
                .accelerator_display_only,
            Some(true)
        );

        let mut menu = Menu::new();
        menu.append(Submenu::new("Sub", true));
        menu.append(PredefinedMenuItem::copy());
        let data = menu.to_menu_item_data();
        assert_eq!(data[0].accelerator_display_only, None);
        assert_eq!(data[1].accelerator_display_only, None);
    }

    /// UT for MenuItem setters.
    /// # Brief: each setter updates the corresponding field.
    #[test]
    fn ut_menu_item_setters_update_fields() {
        let mut item = MenuItem::with_id("id", "Old", true, None);
        item.set_text("New");
        item.set_enabled(false);
        item.set_accelerator(Some(accelerator("ctrl+s")));
        item.set_accelerator_display_only(Some(true));
        assert_eq!(item.text, "New");
        assert!(!item.enabled);
        assert_eq!(item.accelerator, Some(accelerator("ctrl+s")));
        assert_eq!(item.accelerator_display_only, Some(true));
        item.set_accelerator(None);
        item.set_accelerator_display_only(None);
        assert_eq!(item.accelerator, None);
        assert_eq!(item.accelerator_display_only, None);
    }

    /// UT for CheckMenuItem setters.
    /// # Brief: each setter updates the corresponding field.
    #[test]
    fn ut_check_item_setters_update_fields() {
        let mut item = CheckMenuItem::with_id("id", "Old", true, false, None);
        item.set_text("New");
        item.set_enabled(false);
        item.set_checked(true);
        item.set_accelerator(Some(accelerator("ctrl+c")));
        item.set_accelerator_display_only(Some(false));
        assert_eq!(item.text, "New");
        assert!(!item.enabled);
        assert!(item.checked);
        assert_eq!(item.accelerator, Some(accelerator("ctrl+c")));
        assert_eq!(item.accelerator_display_only, Some(false));
        item.set_accelerator(None);
        item.set_accelerator_display_only(None);
        assert_eq!(item.accelerator, None);
        assert_eq!(item.accelerator_display_only, None);
    }

    /// UT for Submenu setters.
    /// # Brief: each setter updates the corresponding field.
    #[test]
    fn ut_submenu_setters_update_fields() {
        let mut submenu = Submenu::new("Old", true);
        submenu.set_text("New");
        submenu.set_enabled(false);
        assert_eq!(submenu.text, "New");
        assert!(!submenu.enabled);
    }

    /// UT for menu event trait bounds and open/click conversions.
    /// # Brief: events are Clone/Eq and conversion helpers preserve fields.
    #[test]
    fn ut_menu_event_variants_clone_eq() {
        let click = MenuEvent::ItemClick {
            menu_id: "a".to_string(),
            window_id: Some("main".to_string()),
        };
        assert_eq!(click.clone(), click);
        assert_eq!(
            menu_event_from_click("a".to_string(), Some("main".to_string())),
            click
        );
        let open = MenuEvent::WillOpen {
            window_id: "main".to_string(),
        };
        assert_eq!(open.clone(), open);
        assert_eq!(menu_event_from_open("main".to_string()), open);
    }
}
