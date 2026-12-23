//! Pure accelerator parsing, canonicalization, OHOS keycode mapping and InputKit
//! error classification. Compiled for OpenHarmony and host unit tests only.

use std::fmt;

/// Modifier keys of an accelerator chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct AcceleratorModifiers {
    /// Control key.
    pub ctrl: bool,
    /// Shift key.
    pub shift: bool,
    /// Alt / option key.
    pub alt: bool,
    /// Super / meta / command key.
    pub super_key: bool,
}

impl AcceleratorModifiers {
    /// Returns the number of active modifiers.
    pub fn count(&self) -> usize {
        usize::from(self.ctrl)
            + usize::from(self.shift)
            + usize::from(self.alt)
            + usize::from(self.super_key)
    }

    /// Encodes modifiers into the HotKey id bitfield (`ctrl=1, shift=2, alt=4, super=8`).
    pub fn bits(&self) -> u32 {
        (u32::from(self.ctrl))
            | (u32::from(self.shift) << 1)
            | (u32::from(self.alt) << 2)
            | (u32::from(self.super_key) << 3)
    }
}

/// A non-modifier key that can appear in an accelerator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AcceleratorKey {
    /// Letter `A`.
    A,
    /// Letter `B`.
    B,
    /// Letter `C`.
    C,
    /// Letter `D`.
    D,
    /// Letter `E`.
    E,
    /// Letter `F`.
    F,
    /// Letter `G`.
    G,
    /// Letter `H`.
    H,
    /// Letter `I`.
    I,
    /// Letter `J`.
    J,
    /// Letter `K`.
    K,
    /// Letter `L`.
    L,
    /// Letter `M`.
    M,
    /// Letter `N`.
    N,
    /// Letter `O`.
    O,
    /// Letter `P`.
    P,
    /// Letter `Q`.
    Q,
    /// Letter `R`.
    R,
    /// Letter `S`.
    S,
    /// Letter `T`.
    T,
    /// Letter `U`.
    U,
    /// Letter `V`.
    V,
    /// Letter `W`.
    W,
    /// Letter `X`.
    X,
    /// Letter `Y`.
    Y,
    /// Letter `Z`.
    Z,
    /// Digit `0`.
    Digit0,
    /// Digit `1`.
    Digit1,
    /// Digit `2`.
    Digit2,
    /// Digit `3`.
    Digit3,
    /// Digit `4`.
    Digit4,
    /// Digit `5`.
    Digit5,
    /// Digit `6`.
    Digit6,
    /// Digit `7`.
    Digit7,
    /// Digit `8`.
    Digit8,
    /// Digit `9`.
    Digit9,
    /// Numeric keypad digit `0` (`KEYCODE_NUMPAD_0` = 2103).
    Numpad0,
    /// Numeric keypad digit `1` (`KEYCODE_NUMPAD_1` = 2104).
    Numpad1,
    /// Numeric keypad digit `2` (`KEYCODE_NUMPAD_2` = 2105).
    Numpad2,
    /// Numeric keypad digit `3` (`KEYCODE_NUMPAD_3` = 2106).
    Numpad3,
    /// Numeric keypad digit `4` (`KEYCODE_NUMPAD_4` = 2107).
    Numpad4,
    /// Numeric keypad digit `5` (`KEYCODE_NUMPAD_5` = 2108).
    Numpad5,
    /// Numeric keypad digit `6` (`KEYCODE_NUMPAD_6` = 2109).
    Numpad6,
    /// Numeric keypad digit `7` (`KEYCODE_NUMPAD_7` = 2110).
    Numpad7,
    /// Numeric keypad digit `8` (`KEYCODE_NUMPAD_8` = 2111).
    Numpad8,
    /// Numeric keypad digit `9` (`KEYCODE_NUMPAD_9` = 2112).
    Numpad9,
    /// Pause key (`KEYCODE_BREAK` = 2080).
    Pause,
    /// Caps Lock key (`KEYCODE_CAPS_LOCK` = 2074).
    CapsLock,
    /// Clear key. OHOS InputKit has no dedicated Clear keycode; it is rejected
    /// at registration time instead of borrowing `KEYCODE_NUMPAD_5` (2108).
    Clear,
    /// Left/right Shift key (`KEYCODE_SHIFT_LEFT` = 2047).
    Shift,
    /// Left/right Control key (`KEYCODE_CTRL_LEFT` = 2072).
    Control,
    /// Left/right Alt key (`KEYCODE_ALT_LEFT` = 2045).
    Alt,
    /// Num Lock key (`KEYCODE_NUM_LOCK` = 2102).
    NumLock,
    /// Scroll Lock key (`KEYCODE_SCROLL_LOCK` = 2075).
    ScrollLock,
    /// Numeric keypad multiply (`KEYCODE_NUMPAD_MULTIPLY` = 2114).
    NumpadMultiply,
    /// Numeric keypad add (`KEYCODE_NUMPAD_ADD` = 2116).
    NumpadAdd,
    /// Numeric keypad decimal point (`KEYCODE_NUMPAD_DOT` = 2117).
    NumpadDecimal,
    /// Numeric keypad divide (`KEYCODE_NUMPAD_DIVIDE` = 2113).
    NumpadDivide,
    /// Numeric keypad subtract (`KEYCODE_NUMPAD_SUBTRACT` = 2115).
    NumpadSubtract,
    /// Function key `F1`.
    F1,
    /// Function key `F2`.
    F2,
    /// Function key `F3`.
    F3,
    /// Function key `F4`.
    F4,
    /// Function key `F5`.
    F5,
    /// Function key `F6`.
    F6,
    /// Function key `F7`.
    F7,
    /// Function key `F8`.
    F8,
    /// Function key `F9`.
    F9,
    /// Function key `F10`.
    F10,
    /// Function key `F11`.
    F11,
    /// Function key `F12`.
    F12,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Tab.
    Tab,
    /// Escape.
    Esc,
    /// Delete (forward delete on OHOS).
    Del,
    /// Backspace.
    Backspace,
    /// Enter / return.
    Enter,
    /// Space.
    Space,
    /// Home.
    Home,
    /// End.
    End,
    /// Insert.
    Insert,
    /// Minus `-`.
    Minus,
    /// Equal `=`.
    Equal,
    /// Left bracket `[`.
    LeftBracket,
    /// Right bracket `]`.
    RightBracket,
    /// Slash `/`.
    Slash,
    /// Backslash `\`.
    Backslash,
    /// Semicolon `;`.
    Semicolon,
    /// Apostrophe `'`.
    Apostrophe,
    /// Comma `,`.
    Comma,
    /// Period `.`.
    Period,
    /// Backquote / grave `` ` ``.
    Backquote,
}

/// Backwards-compatible alias for [`AcceleratorKey`].
pub type Code = AcceleratorKey;

/// Metadata table for accelerator keys: canonical wire name and OHOS keycode.
///
/// `None` means the key has no distinct InputKit keycode on OHOS.
const ACCELERATOR_KEY_INFO: &[(AcceleratorKey, &str, Option<i32>)] = &[
    (AcceleratorKey::A, "a", Some(2017)),
    (AcceleratorKey::B, "b", Some(2018)),
    (AcceleratorKey::C, "c", Some(2019)),
    (AcceleratorKey::D, "d", Some(2020)),
    (AcceleratorKey::E, "e", Some(2021)),
    (AcceleratorKey::F, "f", Some(2022)),
    (AcceleratorKey::G, "g", Some(2023)),
    (AcceleratorKey::H, "h", Some(2024)),
    (AcceleratorKey::I, "i", Some(2025)),
    (AcceleratorKey::J, "j", Some(2026)),
    (AcceleratorKey::K, "k", Some(2027)),
    (AcceleratorKey::L, "l", Some(2028)),
    (AcceleratorKey::M, "m", Some(2029)),
    (AcceleratorKey::N, "n", Some(2030)),
    (AcceleratorKey::O, "o", Some(2031)),
    (AcceleratorKey::P, "p", Some(2032)),
    (AcceleratorKey::Q, "q", Some(2033)),
    (AcceleratorKey::R, "r", Some(2034)),
    (AcceleratorKey::S, "s", Some(2035)),
    (AcceleratorKey::T, "t", Some(2036)),
    (AcceleratorKey::U, "u", Some(2037)),
    (AcceleratorKey::V, "v", Some(2038)),
    (AcceleratorKey::W, "w", Some(2039)),
    (AcceleratorKey::X, "x", Some(2040)),
    (AcceleratorKey::Y, "y", Some(2041)),
    (AcceleratorKey::Z, "z", Some(2042)),
    (AcceleratorKey::Digit0, "0", Some(2000)),
    (AcceleratorKey::Digit1, "1", Some(2001)),
    (AcceleratorKey::Digit2, "2", Some(2002)),
    (AcceleratorKey::Digit3, "3", Some(2003)),
    (AcceleratorKey::Digit4, "4", Some(2004)),
    (AcceleratorKey::Digit5, "5", Some(2005)),
    (AcceleratorKey::Digit6, "6", Some(2006)),
    (AcceleratorKey::Digit7, "7", Some(2007)),
    (AcceleratorKey::Digit8, "8", Some(2008)),
    (AcceleratorKey::Digit9, "9", Some(2009)),
    // OHOS KeyCode constants from `@ohos.multimodalInput.keyCode.d.ts`:
    // KEYCODE_NUMPAD_0..9 = 2103..2112, KEYCODE_BREAK = 2080,
    // KEYCODE_CAPS_LOCK = 2074.
    (AcceleratorKey::Numpad0, "numpad0", Some(2103)),
    (AcceleratorKey::Numpad1, "numpad1", Some(2104)),
    (AcceleratorKey::Numpad2, "numpad2", Some(2105)),
    (AcceleratorKey::Numpad3, "numpad3", Some(2106)),
    (AcceleratorKey::Numpad4, "numpad4", Some(2107)),
    (AcceleratorKey::Numpad5, "numpad5", Some(2108)),
    (AcceleratorKey::Numpad6, "numpad6", Some(2109)),
    (AcceleratorKey::Numpad7, "numpad7", Some(2110)),
    (AcceleratorKey::Numpad8, "numpad8", Some(2111)),
    (AcceleratorKey::Numpad9, "numpad9", Some(2112)),
    (AcceleratorKey::Pause, "pause", Some(2080)),
    (AcceleratorKey::CapsLock, "capslock", Some(2074)),
    // OHOS has no dedicated Clear keycode; KEYCODE_NUMPAD_5 (2108) belongs to
    // Numpad5, so Clear has no mapping and is rejected at registration.
    (AcceleratorKey::Clear, "clear", None),
    // Modifier and numpad operator keycodes from `keycode.d.ts`.
    (AcceleratorKey::Shift, "shift", Some(2047)),
    (AcceleratorKey::Control, "ctrl", Some(2072)),
    (AcceleratorKey::Alt, "alt", Some(2045)),
    (AcceleratorKey::NumLock, "numlock", Some(2102)),
    (AcceleratorKey::ScrollLock, "scrolllock", Some(2075)),
    (AcceleratorKey::NumpadMultiply, "numpadmultiply", Some(2114)),
    (AcceleratorKey::NumpadAdd, "numpadadd", Some(2116)),
    (AcceleratorKey::NumpadDecimal, "numpaddecimal", Some(2117)),
    (AcceleratorKey::NumpadDivide, "numpaddivide", Some(2113)),
    (AcceleratorKey::NumpadSubtract, "numpadsubtract", Some(2115)),
    (AcceleratorKey::F1, "f1", Some(2090)),
    (AcceleratorKey::F2, "f2", Some(2091)),
    (AcceleratorKey::F3, "f3", Some(2092)),
    (AcceleratorKey::F4, "f4", Some(2093)),
    (AcceleratorKey::F5, "f5", Some(2094)),
    (AcceleratorKey::F6, "f6", Some(2095)),
    (AcceleratorKey::F7, "f7", Some(2096)),
    (AcceleratorKey::F8, "f8", Some(2097)),
    (AcceleratorKey::F9, "f9", Some(2098)),
    (AcceleratorKey::F10, "f10", Some(2099)),
    (AcceleratorKey::F11, "f11", Some(2100)),
    (AcceleratorKey::F12, "f12", Some(2101)),
    (AcceleratorKey::Left, "left", Some(2014)),
    (AcceleratorKey::Right, "right", Some(2015)),
    (AcceleratorKey::Up, "up", Some(2012)),
    (AcceleratorKey::Down, "down", Some(2013)),
    (AcceleratorKey::PageUp, "pageup", Some(2068)),
    (AcceleratorKey::PageDown, "pagedown", Some(2069)),
    (AcceleratorKey::Tab, "tab", Some(2049)),
    (AcceleratorKey::Esc, "esc", Some(2070)),
    (AcceleratorKey::Del, "del", Some(2071)),
    (AcceleratorKey::Backspace, "backspace", Some(2055)),
    (AcceleratorKey::Enter, "enter", Some(2054)),
    (AcceleratorKey::Space, "space", Some(2050)),
    (AcceleratorKey::Home, "home", Some(2081)),
    (AcceleratorKey::End, "end", Some(2082)),
    (AcceleratorKey::Insert, "ins", Some(2083)),
    (AcceleratorKey::Minus, "-", Some(2057)),
    (AcceleratorKey::Equal, "=", Some(2058)),
    (AcceleratorKey::LeftBracket, "[", Some(2059)),
    (AcceleratorKey::RightBracket, "]", Some(2060)),
    (AcceleratorKey::Slash, "/", Some(2064)),
    (AcceleratorKey::Backslash, "\\", Some(2061)),
    (AcceleratorKey::Semicolon, ";", Some(2062)),
    (AcceleratorKey::Apostrophe, "'", Some(2063)),
    (AcceleratorKey::Comma, ",", Some(2043)),
    (AcceleratorKey::Period, ".", Some(2044)),
    (AcceleratorKey::Backquote, "`", Some(2056)),
];

/// Accepted non-canonical token aliases for [`AcceleratorKey::parse_token`].
const ACCELERATOR_KEY_ALIASES: &[(&str, AcceleratorKey)] = &[
    ("pgup", AcceleratorKey::PageUp),
    ("pgdn", AcceleratorKey::PageDown),
    ("escape", AcceleratorKey::Esc),
    ("delete", AcceleratorKey::Del),
    ("return", AcceleratorKey::Enter),
    ("insert", AcceleratorKey::Insert),
];

/// Looks up the wire name for an accelerator key.
fn accelerator_key_wire_name(key: AcceleratorKey) -> &'static str {
    ACCELERATOR_KEY_INFO
        .iter()
        .find(|(candidate, _, _)| *candidate == key)
        .map(|(_, wire, _)| *wire)
        .unwrap_or("")
}

impl AcceleratorKey {
    /// Returns the canonical wire key string accepted by `plugin-menu`.
    pub fn wire_name(&self) -> &'static str {
        accelerator_key_wire_name(*self)
    }

    /// Parses a single key token (case-insensitive). Returns `None` for unknown keys.
    pub fn parse_token(token: &str) -> Option<Self> {
        let lower = token.trim().to_ascii_lowercase();
        let canonical = ACCELERATOR_KEY_INFO
            .iter()
            .find(|(_, wire, _)| *wire == lower.as_str())
            .map(|(key, _, _)| *key);
        canonical.or_else(|| {
            ACCELERATOR_KEY_ALIASES
                .iter()
                .find(|(alias, _)| *alias == lower.as_str())
                .map(|(_, key)| *key)
        })
    }
}

/// A parsed accelerator chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Accelerator {
    /// Modifier keys.
    pub modifiers: AcceleratorModifiers,
    /// Non-modifier key.
    pub key: AcceleratorKey,
}

/// Sentinel hotkey id for chords without a valid OHOS keycode (for example `Clear`).
///
/// `0` is never produced by [`Accelerator::try_hotkey_id`]: every mapped OHOS
/// keycode is positive and modifier bits live above the keycode.
pub const INVALID_HOTKEY_ID: u32 = 0;

/// Accelerator parsing errors with stable messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceleratorError {
    /// The input string was empty.
    Empty,
    /// A key token was missing.
    MissingKey,
    /// A modifier segment between `+` separators was empty.
    EmptyModifierSegment,
    /// The same modifier appeared twice.
    DuplicateModifier(String),
    /// An unknown modifier token.
    UnsupportedToken(String),
    /// An unknown key token.
    UnsupportedKey(String),
    /// A global shortcut needs at least one modifier.
    ShortcutTooFewModifiers,
    /// A global shortcut supports at most two modifiers.
    ShortcutTooManyModifiers,
}

impl fmt::Display for AcceleratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty accelerator"),
            Self::MissingKey => f.write_str("missing key"),
            Self::EmptyModifierSegment => f.write_str("empty modifier segment"),
            Self::DuplicateModifier(token) => write!(f, "duplicate modifier '{token}'"),
            Self::UnsupportedToken(token) => write!(f, "unsupported token '{token}'"),
            Self::UnsupportedKey(token) => write!(f, "unsupported key '{token}'"),
            Self::ShortcutTooFewModifiers => f.write_str("shortcut requires at least 1 modifier"),
            Self::ShortcutTooManyModifiers => f.write_str("shortcut supports at most 2 modifiers"),
        }
    }
}

impl std::error::Error for AcceleratorError {}

impl Accelerator {
    /// Parses an accelerator string (case-insensitive, canonical modifier order).
    pub fn parse(input: &str) -> Result<Self, AcceleratorError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AcceleratorError::Empty);
        }
        if !trimmed.contains('+') {
            return Err(AcceleratorError::MissingKey);
        }
        Self::parse_inner(trimmed)
    }

    fn parse_inner(trimmed: &str) -> Result<Self, AcceleratorError> {
        let segments: Vec<&str> = trimmed.split('+').collect();
        let Some((last, modifier_segments)) = segments.split_last() else {
            return Err(AcceleratorError::Empty);
        };
        if modifier_segments
            .iter()
            .any(|segment| segment.trim().is_empty())
        {
            return Err(AcceleratorError::EmptyModifierSegment);
        }
        let key_token = last.trim();
        if key_token.is_empty() {
            return Err(AcceleratorError::MissingKey);
        }

        let mut modifiers = AcceleratorModifiers::default();
        for segment in modifier_segments {
            apply_modifier(&mut modifiers, segment.trim())?;
        }

        if key_token.eq_ignore_ascii_case("ctrl")
            || key_token.eq_ignore_ascii_case("control")
            || key_token.eq_ignore_ascii_case("shift")
            || key_token.eq_ignore_ascii_case("alt")
            || key_token.eq_ignore_ascii_case("option")
            || key_token.eq_ignore_ascii_case("super")
            || key_token.eq_ignore_ascii_case("meta")
            || key_token.eq_ignore_ascii_case("cmd")
            || key_token.eq_ignore_ascii_case("command")
        {
            return Err(AcceleratorError::MissingKey);
        }

        let Some(key) = AcceleratorKey::parse_token(key_token) else {
            return Err(AcceleratorError::UnsupportedKey(key_token.to_string()));
        };

        Ok(Self { modifiers, key })
    }

    /// Parses a global shortcut string, enforcing the 1-2 modifier limit.
    pub fn parse_shortcut(input: &str) -> Result<Self, AcceleratorError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AcceleratorError::Empty);
        }
        let accelerator = Self::parse_inner(trimmed)?;
        match accelerator.modifiers.count() {
            0 => Err(AcceleratorError::ShortcutTooFewModifiers),
            1 | 2 => Ok(accelerator),
            _ => Err(AcceleratorError::ShortcutTooManyModifiers),
        }
    }

    /// Returns the canonical wire string (`ctrl+shift+alt+super+key`).
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        if self.modifiers.ctrl {
            out.push_str("ctrl+");
        }
        if self.modifiers.shift {
            out.push_str("shift+");
        }
        if self.modifiers.alt {
            out.push_str("alt+");
        }
        if self.modifiers.super_key {
            out.push_str("super+");
        }
        out.push_str(self.key.wire_name());
        out
    }

    /// Returns the stable HotKey id for this chord, or [`INVALID_HOTKEY_ID`]
    /// (`0`) when the key has no OHOS keycode (for example `Clear`).
    pub fn hotkey_id(&self) -> u32 {
        self.try_hotkey_id().unwrap_or(INVALID_HOTKEY_ID)
    }

    /// Returns the stable HotKey id, or `None` when the key has no OHOS keycode.
    pub fn try_hotkey_id(&self) -> Option<u32> {
        let final_key = ohos_keycode(self.key)?;
        let bits = u32::try_from(final_key).ok()?;
        Some(bits | (self.modifiers.bits() << 16))
    }
}

impl fmt::Display for Accelerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical())
    }
}

fn apply_modifier(
    modifiers: &mut AcceleratorModifiers,
    token: &str,
) -> Result<(), AcceleratorError> {
    let lower = token.to_ascii_lowercase();
    let (slot, name) = match lower.as_str() {
        "ctrl" | "control" => (&mut modifiers.ctrl, "ctrl"),
        "shift" => (&mut modifiers.shift, "shift"),
        "alt" | "option" => (&mut modifiers.alt, "alt"),
        "super" | "meta" | "cmd" | "command" => (&mut modifiers.super_key, "super"),
        _ => return Err(AcceleratorError::UnsupportedToken(token.to_string())),
    };
    if *slot {
        return Err(AcceleratorError::DuplicateModifier(name.to_string()));
    }
    *slot = true;
    Ok(())
}

/// Maps an [`AcceleratorKey`] to its OpenHarmony InputKit keycode.
///
/// Returns `None` when OHOS has no distinct keycode for the key (`Clear`).
pub(crate) fn ohos_keycode(key: AcceleratorKey) -> Option<i32> {
    ACCELERATOR_KEY_INFO
        .iter()
        .find(|(candidate, _, _)| *candidate == key)
        .and_then(|(_, _, keycode)| *keycode)
}

/// Converts modifiers into the ordered InputKit pre-keys list.
pub fn modifiers_to_pre_keys(modifiers: AcceleratorModifiers) -> Vec<i32> {
    let mut keys = Vec::new();
    if modifiers.ctrl {
        keys.push(2072);
    }
    if modifiers.shift {
        keys.push(2047);
    }
    if modifiers.alt {
        keys.push(2045);
    }
    if modifiers.super_key {
        keys.push(2076);
    }
    keys
}

/// Pure data equivalent of an InputKit `HotkeySpec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeySpecData {
    /// Ordered modifier keycodes.
    pub pre_keys: Vec<i32>,
    /// Final keycode.
    pub final_key: i32,
    /// Whether repeated presses are delivered.
    pub repeat: bool,
}

impl HotkeySpecData {
    /// Builds the spec data from a parsed accelerator with repeat disabled.
    ///
    /// Returns `None` when the accelerator key has no OHOS keycode.
    pub fn from_accelerator(accelerator: &Accelerator) -> Option<Self> {
        Self::from_accelerator_with_repeat(accelerator, false)
    }

    /// Builds the spec data from a parsed accelerator and repeat setting.
    ///
    /// Returns `None` when the accelerator key has no OHOS keycode.
    pub fn from_accelerator_with_repeat(accelerator: &Accelerator, repeat: bool) -> Option<Self> {
        let final_key = ohos_keycode(accelerator.key)?;
        Some(Self {
            pre_keys: modifiers_to_pre_keys(accelerator.modifiers),
            final_key,
            repeat,
        })
    }
}

/// Stable shortcut failure classification independent of platform backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutFailure {
    /// The current device does not support global shortcuts.
    Unsupported(String),
    /// The chord is occupied by the system or another application.
    Conflict(String),
    /// Arguments were rejected.
    Invalid(String),
    /// Any other backend error.
    Backend {
        /// Raw backend error code when available.
        code: Option<u32>,
        /// Human readable message.
        message: String,
    },
}

impl fmt::Display for ShortcutFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message) | Self::Conflict(message) | Self::Invalid(message) => {
                f.write_str(message)
            }
            Self::Backend { message, .. } => f.write_str(message),
        }
    }
}

/// Classifies an InputKit numeric error code into a [`ShortcutFailure`].
pub fn classify_input_error_code(code: u32) -> ShortcutFailure {
    match code {
        801 => ShortcutFailure::Unsupported(
            "global shortcut is not supported by the current keyboard device (error 801)"
                .to_string(),
        ),
        4200002 => ShortcutFailure::Conflict(
            "global shortcut is occupied by the system (error 4200002)".to_string(),
        ),
        4200003 => ShortcutFailure::Conflict(
            "global shortcut is occupied by another application (error 4200003)".to_string(),
        ),
        401 => ShortcutFailure::Invalid(
            "global shortcut arguments were rejected (error 401)".to_string(),
        ),
        other => ShortcutFailure::Backend {
            code: Some(other),
            message: format!("InputKit API failed with error code {other}"),
        },
    }
}

/// Classifies a raw InputKit `CommonError` message (without any prefix).
pub fn classify_common_input_error(message: &str) -> ShortcutFailure {
    ShortcutFailure::Backend {
        code: None,
        message: format!("Common error: {message}"),
    }
}

/// Converts an InputKit `InputError` into a [`ShortcutFailure`] without
/// double-prefixing the message.
#[cfg(target_env = "ohos")]
pub fn failure_from_input_error(
    err: ohos_multi_modal_input_binding::InputError,
) -> ShortcutFailure {
    use ohos_multi_modal_input_binding::InputError;
    match err {
        InputError::InternalError(code) => classify_input_error_code(code),
        InputError::CommonError(message) => classify_common_input_error(&message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for `Accelerator::parse` canonical order and modifier/key aliases.
    /// # Brief: mixed-case aliases normalize to the fixed ctrl/shift/alt/super order.
    #[test]
    fn ut_accelerator_parses_canonical_order_and_aliases() {
        assert_eq!(
            Accelerator::parse("shift+ctrl+pgdn").unwrap().canonical(),
            "ctrl+shift+pagedown"
        );
        assert_eq!(
            Accelerator::parse("control+option+escape")
                .unwrap()
                .canonical(),
            "ctrl+alt+esc"
        );
        assert_eq!(
            Accelerator::parse("cmd+return").unwrap().canonical(),
            "super+enter"
        );
        assert_eq!(
            Accelerator::parse("meta+f12").unwrap().canonical(),
            "super+f12"
        );
        assert_eq!(
            Accelerator::parse("CTRL+SHIFT+S").unwrap().canonical(),
            "ctrl+shift+s"
        );
        let parsed = Accelerator::parse("ctrl+shift+alt+super+del").unwrap();
        assert_eq!(parsed.key, AcceleratorKey::Del);
        assert_eq!(parsed.canonical(), "ctrl+shift+alt+super+del");
    }

    /// UT for `Accelerator::parse` invalid token error messages.
    /// # Brief: each malformed input yields its exact stable message.
    #[test]
    fn ut_accelerator_rejects_invalid_tokens() {
        assert_eq!(
            Accelerator::parse("").unwrap_err().to_string(),
            "empty accelerator"
        );
        assert_eq!(
            Accelerator::parse("ctrl+").unwrap_err().to_string(),
            "missing key"
        );
        assert_eq!(
            Accelerator::parse("ctrl+shift").unwrap_err().to_string(),
            "missing key"
        );
        assert_eq!(
            Accelerator::parse("ctrl+ctrl+a").unwrap_err().to_string(),
            "duplicate modifier 'ctrl'"
        );
        assert_eq!(
            Accelerator::parse("ctrl+bogus").unwrap_err().to_string(),
            "unsupported key 'bogus'"
        );
        assert_eq!(
            Accelerator::parse("ctrl++a").unwrap_err().to_string(),
            "empty modifier segment"
        );
        assert_eq!(
            Accelerator::parse("foo+a").unwrap_err().to_string(),
            "unsupported token 'foo'"
        );
        assert_eq!(
            Accelerator::parse("ctrl++").unwrap_err().to_string(),
            "empty modifier segment"
        );
    }

    /// UT for the accelerator alias table covering all menu key inputs.
    /// # Brief: aliases resolve to their expected keys and standalone `+` is rejected.
    #[test]
    fn ut_accelerator_key_alias_table_covers_menu_inputs() {
        let table = [
            ("esc", AcceleratorKey::Esc),
            ("escape", AcceleratorKey::Esc),
            ("del", AcceleratorKey::Del),
            ("delete", AcceleratorKey::Del),
            ("ins", AcceleratorKey::Insert),
            ("insert", AcceleratorKey::Insert),
            ("enter", AcceleratorKey::Enter),
            ("return", AcceleratorKey::Enter),
            ("pgup", AcceleratorKey::PageUp),
            ("pageup", AcceleratorKey::PageUp),
            ("pgdn", AcceleratorKey::PageDown),
            ("pagedown", AcceleratorKey::PageDown),
            ("space", AcceleratorKey::Space),
            ("tab", AcceleratorKey::Tab),
            ("backspace", AcceleratorKey::Backspace),
            ("home", AcceleratorKey::Home),
            ("end", AcceleratorKey::End),
            ("left", AcceleratorKey::Left),
            ("right", AcceleratorKey::Right),
            ("up", AcceleratorKey::Up),
            ("down", AcceleratorKey::Down),
            ("f1", AcceleratorKey::F1),
            ("f12", AcceleratorKey::F12),
            ("z", AcceleratorKey::Z),
            ("0", AcceleratorKey::Digit0),
            ("9", AcceleratorKey::Digit9),
            ("-", AcceleratorKey::Minus),
            ("=", AcceleratorKey::Equal),
            ("[", AcceleratorKey::LeftBracket),
            ("]", AcceleratorKey::RightBracket),
            ("/", AcceleratorKey::Slash),
            ("\\", AcceleratorKey::Backslash),
            (";", AcceleratorKey::Semicolon),
            ("'", AcceleratorKey::Apostrophe),
            (",", AcceleratorKey::Comma),
            (".", AcceleratorKey::Period),
            ("`", AcceleratorKey::Backquote),
        ];
        for (token, expected) in table {
            assert_eq!(
                AcceleratorKey::parse_token(token),
                Some(expected),
                "{token}"
            );
        }
        assert_eq!(AcceleratorKey::parse_token("+"), None);
        assert!(Accelerator::parse("ctrl++").is_err());
    }

    /// UT for `Accelerator::Display` round-trip stability.
    /// # Brief: parse -> display -> parse yields the same accelerator and string.
    #[test]
    fn ut_accelerator_display_is_stable() {
        for input in [
            "ctrl+shift+s",
            "super+a",
            "alt+f4",
            "ctrl+del",
            "shift+backspace",
        ] {
            let parsed = Accelerator::parse(input).unwrap();
            let displayed = parsed.to_string();
            assert_eq!(input, displayed);
            assert_eq!(Accelerator::parse(&displayed).unwrap(), parsed);
        }
    }

    /// UT for the OHOS keycode table and InputKit pre-key ordering.
    /// # Brief: keycodes match InputKit constants and Del/Backspace are distinct.
    #[test]
    fn ut_ohos_keycodes_match_inputkit() {
        assert_eq!(ohos_keycode(AcceleratorKey::A), Some(2017));
        assert_eq!(ohos_keycode(AcceleratorKey::Z), Some(2042));
        assert_eq!(ohos_keycode(AcceleratorKey::Digit0), Some(2000));
        assert_eq!(ohos_keycode(AcceleratorKey::Digit9), Some(2009));
        assert_eq!(ohos_keycode(AcceleratorKey::F12), Some(2101));
        assert_eq!(ohos_keycode(AcceleratorKey::Esc), Some(2070));
        assert_eq!(ohos_keycode(AcceleratorKey::PageUp), Some(2068));
        assert_eq!(ohos_keycode(AcceleratorKey::Backspace), Some(2055));
        assert_eq!(ohos_keycode(AcceleratorKey::Del), Some(2071));
        assert_eq!(ohos_keycode(AcceleratorKey::Left), Some(2014));
        assert_eq!(ohos_keycode(AcceleratorKey::Backquote), Some(2056));
        assert_eq!(ohos_keycode(AcceleratorKey::Comma), Some(2043));
        assert_eq!(ohos_keycode(AcceleratorKey::Slash), Some(2064));
        assert_eq!(ohos_keycode(AcceleratorKey::Insert), Some(2083));
        assert_eq!(ohos_keycode(AcceleratorKey::F1), Some(2090));

        let chord = Accelerator::parse("ctrl+shift+f12").unwrap();
        let spec = HotkeySpecData::from_accelerator(&chord).expect("mapped chord");
        assert_eq!(spec.pre_keys, vec![2072, 2047]);
        assert_eq!(spec.final_key, 2101);
        assert!(!spec.repeat);

        let super_a = Accelerator::parse("super+a").unwrap();
        let spec = HotkeySpecData::from_accelerator(&super_a).expect("mapped chord");
        assert_eq!(spec.pre_keys, vec![2076]);
        assert_eq!(spec.final_key, 2017);

        let all = AcceleratorModifiers {
            ctrl: true,
            shift: true,
            alt: true,
            super_key: true,
        };
        assert_eq!(modifiers_to_pre_keys(all), vec![2072, 2047, 2045, 2076]);
    }

    /// UT for HotKey id formula uniqueness and stability.
    /// # Brief: same chord has the same id; modifier or key changes alter the id.
    #[test]
    fn ut_hotkey_id_is_stable_and_unique() {
        let a = Accelerator::parse("ctrl+shift+a").unwrap();
        let b = Accelerator::parse("ctrl+shift+a").unwrap();
        let c = Accelerator::parse("ctrl+shift+b").unwrap();
        let d = Accelerator::parse("ctrl+alt+a").unwrap();
        assert_eq!(a.hotkey_id(), b.hotkey_id());
        assert_ne!(a.hotkey_id(), c.hotkey_id());
        assert_ne!(a.hotkey_id(), d.hotkey_id());

        let del = Accelerator::parse("ctrl+del").unwrap();
        let backspace = Accelerator::parse("ctrl+backspace").unwrap();
        assert_ne!(del.hotkey_id(), backspace.hotkey_id());
        assert_eq!(del.hotkey_id(), 2071 | (1u32 << 16));
        // keycodes stay below 65536 so they cannot collide with modifier bits.
        for key in [AcceleratorKey::A, AcceleratorKey::F12, AcceleratorKey::Del] {
            assert!(ohos_keycode(key).is_some_and(|code| code < 65536));
        }
    }

    /// UT for shortcut modifier count validation.
    /// # Brief: at least one and at most two modifiers are accepted.
    #[test]
    fn ut_hotkey_spec_requires_one_or_two_modifiers() {
        assert_eq!(
            Accelerator::parse_shortcut("a").unwrap_err().to_string(),
            "shortcut requires at least 1 modifier"
        );
        assert_eq!(
            Accelerator::parse_shortcut("ctrl+shift+alt+a")
                .unwrap_err()
                .to_string(),
            "shortcut supports at most 2 modifiers"
        );
        assert!(Accelerator::parse_shortcut("ctrl+a").is_ok());
        assert!(Accelerator::parse_shortcut("ctrl+shift+a").is_ok());
    }

    /// UT for InputKit error code classification.
    /// # Brief: 801/4200002/4200003/401 map to fixed failures; others are Backend.
    #[test]
    fn ut_shortcut_error_classification_maps_inputkit_codes() {
        assert_eq!(
            classify_input_error_code(801),
            ShortcutFailure::Unsupported(
                "global shortcut is not supported by the current keyboard device (error 801)"
                    .to_string()
            )
        );
        assert_eq!(
            classify_input_error_code(4200002),
            ShortcutFailure::Conflict(
                "global shortcut is occupied by the system (error 4200002)".to_string()
            )
        );
        assert_eq!(
            classify_input_error_code(4200003),
            ShortcutFailure::Conflict(
                "global shortcut is occupied by another application (error 4200003)".to_string()
            )
        );
        assert_eq!(
            classify_input_error_code(401),
            ShortcutFailure::Invalid(
                "global shortcut arguments were rejected (error 401)".to_string()
            )
        );
        assert_eq!(
            classify_input_error_code(999),
            ShortcutFailure::Backend {
                code: Some(999),
                message: "InputKit API failed with error code 999".to_string(),
            }
        );
        assert_eq!(
            classify_common_input_error("bad"),
            ShortcutFailure::Backend {
                code: None,
                message: "Common error: bad".to_string(),
            }
        );
    }

    /// UT for the accelerator key metadata table completeness.
    /// # Brief: every key has a unique round-trippable wire name; mapped keycodes are unique and positive; `Clear` has no keycode.
    #[test]
    fn ut_accelerator_key_info_covers_every_key() {
        use AcceleratorKey::*;
        let all = [
            A,
            B,
            C,
            D,
            E,
            F,
            G,
            H,
            I,
            J,
            K,
            L,
            M,
            N,
            O,
            P,
            Q,
            R,
            S,
            T,
            U,
            V,
            W,
            X,
            Y,
            Z,
            Digit0,
            Digit1,
            Digit2,
            Digit3,
            Digit4,
            Digit5,
            Digit6,
            Digit7,
            Digit8,
            Digit9,
            Numpad0,
            Numpad1,
            Numpad2,
            Numpad3,
            Numpad4,
            Numpad5,
            Numpad6,
            Numpad7,
            Numpad8,
            Numpad9,
            Pause,
            CapsLock,
            Clear,
            Shift,
            Control,
            Alt,
            NumLock,
            ScrollLock,
            NumpadMultiply,
            NumpadAdd,
            NumpadDecimal,
            NumpadDivide,
            NumpadSubtract,
            F1,
            F2,
            F3,
            F4,
            F5,
            F6,
            F7,
            F8,
            F9,
            F10,
            F11,
            F12,
            Left,
            Right,
            Up,
            Down,
            PageUp,
            PageDown,
            Tab,
            Esc,
            Del,
            Backspace,
            Enter,
            Space,
            Home,
            End,
            Insert,
            Minus,
            Equal,
            LeftBracket,
            RightBracket,
            Slash,
            Backslash,
            Semicolon,
            Apostrophe,
            Comma,
            Period,
            Backquote,
        ];
        assert_eq!(all.len(), ACCELERATOR_KEY_INFO.len());
        let mut wire_names: Vec<&str> = all.iter().map(|key| key.wire_name()).collect();
        wire_names.sort_unstable();
        wire_names.dedup();
        assert_eq!(wire_names.len(), all.len());
        let mut keycodes: Vec<i32> = all.iter().filter_map(|key| ohos_keycode(*key)).collect();
        assert_eq!(keycodes.len(), all.len() - 1);
        keycodes.sort_unstable();
        let unique_keycodes = keycodes
            .windows(2)
            .filter(|pair| pair[0] == pair[1])
            .count();
        assert_eq!(unique_keycodes, 0);
        assert_eq!(ohos_keycode(Clear), None);
        assert_eq!(ohos_keycode(Numpad5), Some(2108));
        for key in all {
            assert_eq!(AcceleratorKey::parse_token(key.wire_name()), Some(key));
            if let Some(code) = ohos_keycode(key) {
                assert!(code > 0);
                assert!(code < 65536);
            }
        }
    }

    /// UT for the newly added accelerator keys and their exact OHOS keycodes.
    /// # Brief: numpad, modifier, pause, capslock and clear map to the documented constants or `None`.
    #[test]
    fn ut_new_accelerator_keys_match_ohos_constants() {
        let expected: &[(AcceleratorKey, &str, Option<i32>)] = &[
            (AcceleratorKey::Numpad0, "numpad0", Some(2103)),
            (AcceleratorKey::Numpad1, "numpad1", Some(2104)),
            (AcceleratorKey::Numpad2, "numpad2", Some(2105)),
            (AcceleratorKey::Numpad3, "numpad3", Some(2106)),
            (AcceleratorKey::Numpad4, "numpad4", Some(2107)),
            (AcceleratorKey::Numpad5, "numpad5", Some(2108)),
            (AcceleratorKey::Numpad6, "numpad6", Some(2109)),
            (AcceleratorKey::Numpad7, "numpad7", Some(2110)),
            (AcceleratorKey::Numpad8, "numpad8", Some(2111)),
            (AcceleratorKey::Numpad9, "numpad9", Some(2112)),
            (AcceleratorKey::Pause, "pause", Some(2080)),
            (AcceleratorKey::CapsLock, "capslock", Some(2074)),
            (AcceleratorKey::Clear, "clear", None),
            (AcceleratorKey::Shift, "shift", Some(2047)),
            (AcceleratorKey::Control, "ctrl", Some(2072)),
            (AcceleratorKey::Alt, "alt", Some(2045)),
            (AcceleratorKey::NumLock, "numlock", Some(2102)),
            (AcceleratorKey::ScrollLock, "scrolllock", Some(2075)),
            (AcceleratorKey::NumpadMultiply, "numpadmultiply", Some(2114)),
            (AcceleratorKey::NumpadAdd, "numpadadd", Some(2116)),
            (AcceleratorKey::NumpadDecimal, "numpaddecimal", Some(2117)),
            (AcceleratorKey::NumpadDivide, "numpaddivide", Some(2113)),
            (AcceleratorKey::NumpadSubtract, "numpadsubtract", Some(2115)),
        ];
        for (key, wire, code) in expected {
            assert_eq!(key.wire_name(), *wire);
            assert_eq!(AcceleratorKey::parse_token(wire), Some(*key));
            assert_eq!(ohos_keycode(*key), *code);
        }
    }

    /// UT for rejecting the Clear key on OHOS.
    /// # Brief: Clear parses, but validation returns Unsupported mentioning Clear and 2108; its id is 0.
    #[test]
    fn ut_clear_key_is_rejected_on_ohos() {
        use crate::shortcut::ohos_model::{HotKey, HotkeyError};
        use std::str::FromStr;
        assert_eq!(
            Accelerator::parse("ctrl+clear").map(|accelerator| accelerator.key),
            Ok(AcceleratorKey::Clear)
        );
        let hotkey = HotKey::from_str("ctrl+clear").expect("clear parses");
        assert_eq!(hotkey.key(), AcceleratorKey::Clear);
        assert_eq!(hotkey.id(), 0);
        match hotkey.validate() {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
                assert!(message.contains("2108"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }

    /// UT for Clear and Numpad5 hotkey id separation.
    /// # Brief: Numpad5 maps to 2108 while Clear has no id; the two never share a hotkey id.
    #[test]
    fn ut_clear_and_numpad5_do_not_share_hotkey_id() {
        let numpad5 = Accelerator::parse("ctrl+numpad5").unwrap();
        let clear = Accelerator::parse("ctrl+clear").unwrap();
        assert_eq!(numpad5.try_hotkey_id(), Some(2108 | (1u32 << 16)));
        assert_eq!(numpad5.hotkey_id(), 2108 | (1u32 << 16));
        assert_eq!(clear.try_hotkey_id(), None);
        assert_eq!(clear.hotkey_id(), 0);
        assert_ne!(numpad5.hotkey_id(), clear.hotkey_id());
        assert_eq!(ohos_keycode(AcceleratorKey::Clear), None);
        assert_eq!(ohos_keycode(AcceleratorKey::Numpad5), Some(2108));
    }

    /// UT for `HotkeySpecData` construction with an unmapped key.
    /// # Brief: Clear yields None; Numpad5 yields Some with final_key 2108 and carries repeat.
    #[test]
    fn ut_hotkey_spec_data_rejects_unmapped_key() {
        let clear = Accelerator::parse("ctrl+clear").unwrap();
        assert_eq!(HotkeySpecData::from_accelerator(&clear), None);
        assert_eq!(
            HotkeySpecData::from_accelerator_with_repeat(&clear, true),
            None
        );
        let numpad5 = Accelerator::parse("ctrl+numpad5").unwrap();
        let spec = HotkeySpecData::from_accelerator(&numpad5).expect("mapped");
        assert_eq!(spec.final_key, 2108);
        assert!(!spec.repeat);
        let repeated =
            HotkeySpecData::from_accelerator_with_repeat(&numpad5, true).expect("mapped");
        assert_eq!(repeated.final_key, 2108);
        assert!(repeated.repeat);
    }

    /// UT for the invalid hotkey id sentinel.
    /// # Brief: `INVALID_HOTKEY_ID` is 0; Clear maps to the sentinel; a zero-modifier Numpad5 yields 2108 and ctrl+numpad5 yields 2108 with ctrl bit.
    #[test]
    fn ut_accelerator_hotkey_id_sentinel() {
        assert_eq!(INVALID_HOTKEY_ID, 0);
        let clear = Accelerator::parse("ctrl+clear").unwrap();
        assert_eq!(clear.try_hotkey_id(), None);
        assert_eq!(clear.hotkey_id(), INVALID_HOTKEY_ID);

        let zero_modifiers = Accelerator {
            modifiers: AcceleratorModifiers::default(),
            key: AcceleratorKey::Numpad5,
        };
        assert_eq!(zero_modifiers.try_hotkey_id(), Some(2108));
        assert_eq!(zero_modifiers.hotkey_id(), 2108);

        let ctrl_numpad5 = Accelerator::parse("ctrl+numpad5").unwrap();
        assert_eq!(ctrl_numpad5.try_hotkey_id(), Some(2108 | (1u32 << 16)));
        assert_eq!(ctrl_numpad5.hotkey_id(), 2108 | (1u32 << 16));
    }

    /// Source assertion for Clear key documentation.
    /// # Brief: production docs explain that OHOS has no dedicated Clear keycode and that
    /// Clear is rejected at registration time, and the mapping table keeps `None`.
    #[test]
    fn ut_clear_doc_source_guard() {
        let source = include_str!("accelerator.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let compact: String = production
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '/')
            .collect();
        assert!(
            compact.contains(
                "Clearkey.OHOSInputKithasnodedicatedClearkeycode;itisrejectedatregistrationtime"
            ),
            "Clear docs must explain the missing keycode and rejection"
        );
        assert!(
            compact.contains("(AcceleratorKey::Clear,\"clear\",None)"),
            "Clear must stay unmapped"
        );
        assert!(
            compact.contains("Returns`None`whenOHOShasnodistinctkeycodeforthekey(`Clear`)"),
            "ohos_keycode docs must mention Clear"
        );
        assert!(
            source.contains("fn ut_clear_key_is_rejected_on_ohos"),
            "Clear rejection test must be present"
        );
    }
}
