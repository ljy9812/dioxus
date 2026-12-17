#[cfg(all(
    any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ),
    not(target_env = "ohos")
))]
pub use global_hotkey::{
    hotkey::{Code, HotKey},
    Error as HotkeyError, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};

#[cfg(any(target_os = "ios", target_os = "android"))]
pub use crate::mobile_shortcut::*;

/// Pure OHOS shortcut model: HotKey parsing, errors and event handler dispatch.
#[cfg(any(test, target_env = "ohos"))]
// Host tests compile the OHOS model for pure-logic coverage; runtime-only
// helpers remain unused on the host target by design.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub mod ohos_model {
    use crate::accelerator::{
        Accelerator, AcceleratorError, AcceleratorKey, AcceleratorModifiers, ShortcutFailure,
    };
    use dioxus_html::input_data::keyboard_types::Modifiers;
    use std::fmt;
    use std::str::FromStr;
    use std::sync::{Arc, Mutex};

    /// OHOS `Code` alias for accelerator keys.
    pub use crate::accelerator::Code;

    /// An OHOS global hotkey chord (1-2 modifiers + key), or an invalid carrier.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HotKey {
        modifiers: AcceleratorModifiers,
        key: AcceleratorKey,
        invalid: Option<String>,
    }

    impl HotKey {
        /// Builds a hotkey from dioxus modifiers and a key.
        pub fn new(modifiers: Option<Modifiers>, key: Code) -> Self {
            let modifiers = modifiers.map(modifiers_from_dioxus).unwrap_or_default();
            Self::from_parts(modifiers, key)
        }

        /// Builds a hotkey from accelerator modifiers and a key.
        pub fn from_parts(modifiers: AcceleratorModifiers, key: AcceleratorKey) -> Self {
            Self {
                modifiers,
                key,
                invalid: None,
            }
        }

        /// Builds an invalid carrier that carries the parse error message.
        pub fn invalid(message: impl Into<String>) -> Self {
            Self {
                modifiers: AcceleratorModifiers::default(),
                key: AcceleratorKey::A,
                invalid: Some(message.into()),
            }
        }

        /// Parses a shortcut string enforcing 1-2 modifiers.
        pub fn parse(input: &str) -> Result<Self, HotkeyError> {
            match Accelerator::parse_shortcut(input) {
                Ok(accelerator) => Ok(Self::from_parts(accelerator.modifiers, accelerator.key)),
                Err(err) => Err(hotkey_parse_error(&err)),
            }
        }

        /// Returns the modifiers of this hotkey.
        pub fn modifiers(&self) -> AcceleratorModifiers {
            self.modifiers
        }

        /// Returns the non-modifier key of this hotkey.
        pub fn key(&self) -> AcceleratorKey {
            self.key
        }

        /// Validates the hotkey: rejects invalid carriers and enforces 1-2 modifiers.
        pub fn validate(&self) -> Result<(), HotkeyError> {
            if let Some(message) = &self.invalid {
                return Err(HotkeyError::HotKeyParseError(message.clone()));
            }
            match self.modifiers.count() {
                0 => Err(hotkey_parse_error(
                    &AcceleratorError::ShortcutTooFewModifiers,
                )),
                1 | 2 => Ok(()),
                _ => Err(hotkey_parse_error(
                    &AcceleratorError::ShortcutTooManyModifiers,
                )),
            }
        }

        /// Returns the stable hotkey id, or 0 for invalid carriers.
        pub fn id(&self) -> u32 {
            if self.invalid.is_some() {
                return 0;
            }
            Accelerator {
                modifiers: self.modifiers,
                key: self.key,
            }
            .hotkey_id()
        }

        /// Returns the accelerator for valid hotkeys.
        pub(crate) fn accelerator(&self) -> Option<Accelerator> {
            if self.invalid.is_some() {
                return None;
            }
            Some(Accelerator {
                modifiers: self.modifiers,
                key: self.key,
            })
        }
    }

    impl FromStr for HotKey {
        type Err = HotkeyError;

        fn from_str(input: &str) -> Result<Self, Self::Err> {
            Self::parse(input)
        }
    }

    /// Converts dioxus modifiers into accelerator modifiers.
    pub fn modifiers_from_dioxus(modifiers: Modifiers) -> AcceleratorModifiers {
        AcceleratorModifiers {
            ctrl: modifiers.contains(Modifiers::CONTROL),
            shift: modifiers.contains(Modifiers::SHIFT),
            alt: modifiers.contains(Modifiers::ALT),
            super_key: modifiers.contains(Modifiers::META),
        }
    }

    /// State of a hotkey event.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum HotKeyState {
        /// The hotkey is pressed.
        Pressed,
        /// The hotkey is released.
        Released,
    }

    /// Errors returned by OHOS global shortcut operations.
    #[derive(Debug, Clone, PartialEq, Eq)]
    #[non_exhaustive]
    pub enum HotkeyError {
        /// The shortcut string could not be parsed.
        HotKeyParseError(String),
        /// The current device does not support global shortcuts.
        Unsupported(String),
        /// The chord is occupied by the system or another app.
        Conflict(String),
        /// Arguments were rejected.
        Invalid(String),
        /// The hotkey id is already registered.
        AlreadyRegistered(u32),
        /// The hotkey id is not registered.
        NotRegistered(u32),
        /// Any other backend error.
        Backend {
            /// Raw backend error code if available.
            code: Option<u32>,
            /// Human readable message.
            message: String,
        },
    }

    impl fmt::Display for HotkeyError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::HotKeyParseError(message)
                | Self::Unsupported(message)
                | Self::Conflict(message)
                | Self::Invalid(message) => f.write_str(message),
                Self::AlreadyRegistered(id) => {
                    write!(f, "global shortcut is already registered (id {id})")
                }
                Self::NotRegistered(id) => {
                    write!(f, "global shortcut is not registered (id {id})")
                }
                Self::Backend { message, .. } => f.write_str(message),
            }
        }
    }

    impl std::error::Error for HotkeyError {}

    /// Converts a backend-agnostic failure into a [`HotkeyError`].
    pub fn hotkey_error_from_failure(failure: ShortcutFailure) -> HotkeyError {
        match failure {
            ShortcutFailure::Unsupported(message) => HotkeyError::Unsupported(message),
            ShortcutFailure::Conflict(message) => HotkeyError::Conflict(message),
            ShortcutFailure::Invalid(message) => HotkeyError::Invalid(message),
            ShortcutFailure::Backend { code, message } => HotkeyError::Backend { code, message },
        }
    }

    /// Converts an accelerator parse error message into a [`HotkeyError`].
    pub fn hotkey_parse_error(err: &AcceleratorError) -> HotkeyError {
        HotkeyError::HotKeyParseError(err.to_string())
    }

    type Handler = Arc<dyn Fn(GlobalHotKeyEvent) + Send + Sync>;

    static EVENT_HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

    /// A global hotkey event delivered to the application.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct GlobalHotKeyEvent {
        /// Hotkey id.
        pub id: u32,
        /// Hotkey state (OHOS only reports `Pressed`).
        pub state: HotKeyState,
    }

    impl GlobalHotKeyEvent {
        /// Installs or clears the process-wide hotkey event handler.
        pub fn set_event_handler(handler: Option<Box<dyn Fn(GlobalHotKeyEvent) + Send + Sync>>) {
            let handler: Option<Handler> = handler.map(Arc::from);
            let mut guard = EVENT_HANDLER.lock().unwrap_or_else(|e| e.into_inner());
            *guard = handler;
        }

        /// Dispatches an event to the installed handler, if any.
        pub fn dispatch(event: GlobalHotKeyEvent) {
            let handler = {
                let guard = EVENT_HANDLER.lock().unwrap_or_else(|e| e.into_inner());
                guard.clone()
            };
            if let Some(handler) = handler {
                handler(event);
            }
        }
    }
}

#[cfg(target_env = "ohos")]
pub use ohos_model::*;

#[cfg(target_env = "ohos")]
mod ohos_impls {
    use super::ohos_model::{modifiers_from_dioxus, HotKey};
    use super::IntoAccelerator;
    use crate::accelerator::{AcceleratorKey, AcceleratorModifiers, Code};
    use dioxus_html::input_data::keyboard_types::Modifiers;
    use std::str::FromStr;
    use tao::keyboard::ModifiersState;

    fn modifiers_from_state(state: ModifiersState) -> AcceleratorModifiers {
        AcceleratorModifiers {
            ctrl: state.control_key(),
            shift: state.shift_key(),
            alt: state.alt_key(),
            super_key: state.super_key(),
        }
    }

    fn key_from_dioxus(key: dioxus_html::KeyCode) -> Option<AcceleratorKey> {
        use dioxus_html::KeyCode as K;
        let table: &[(K, AcceleratorKey)] = &[
            (K::A, AcceleratorKey::A),
            (K::B, AcceleratorKey::B),
            (K::C, AcceleratorKey::C),
            (K::D, AcceleratorKey::D),
            (K::E, AcceleratorKey::E),
            (K::F, AcceleratorKey::F),
            (K::G, AcceleratorKey::G),
            (K::H, AcceleratorKey::H),
            (K::I, AcceleratorKey::I),
            (K::J, AcceleratorKey::J),
            (K::K, AcceleratorKey::K),
            (K::L, AcceleratorKey::L),
            (K::M, AcceleratorKey::M),
            (K::N, AcceleratorKey::N),
            (K::O, AcceleratorKey::O),
            (K::P, AcceleratorKey::P),
            (K::Q, AcceleratorKey::Q),
            (K::R, AcceleratorKey::R),
            (K::S, AcceleratorKey::S),
            (K::T, AcceleratorKey::T),
            (K::U, AcceleratorKey::U),
            (K::V, AcceleratorKey::V),
            (K::W, AcceleratorKey::W),
            (K::X, AcceleratorKey::X),
            (K::Y, AcceleratorKey::Y),
            (K::Z, AcceleratorKey::Z),
            (K::Num0, AcceleratorKey::Digit0),
            (K::Num1, AcceleratorKey::Digit1),
            (K::Num2, AcceleratorKey::Digit2),
            (K::Num3, AcceleratorKey::Digit3),
            (K::Num4, AcceleratorKey::Digit4),
            (K::Num5, AcceleratorKey::Digit5),
            (K::Num6, AcceleratorKey::Digit6),
            (K::Num7, AcceleratorKey::Digit7),
            (K::Num8, AcceleratorKey::Digit8),
            (K::Num9, AcceleratorKey::Digit9),
            (K::F1, AcceleratorKey::F1),
            (K::F2, AcceleratorKey::F2),
            (K::F3, AcceleratorKey::F3),
            (K::F4, AcceleratorKey::F4),
            (K::F5, AcceleratorKey::F5),
            (K::F6, AcceleratorKey::F6),
            (K::F7, AcceleratorKey::F7),
            (K::F8, AcceleratorKey::F8),
            (K::F9, AcceleratorKey::F9),
            (K::F10, AcceleratorKey::F10),
            (K::F11, AcceleratorKey::F11),
            (K::F12, AcceleratorKey::F12),
            (K::LeftArrow, AcceleratorKey::Left),
            (K::RightArrow, AcceleratorKey::Right),
            (K::UpArrow, AcceleratorKey::Up),
            (K::DownArrow, AcceleratorKey::Down),
            (K::PageUp, AcceleratorKey::PageUp),
            (K::PageDown, AcceleratorKey::PageDown),
            (K::Tab, AcceleratorKey::Tab),
            (K::Escape, AcceleratorKey::Esc),
            (K::Delete, AcceleratorKey::Del),
            (K::Backspace, AcceleratorKey::Backspace),
            (K::Enter, AcceleratorKey::Enter),
            (K::Space, AcceleratorKey::Space),
            (K::Home, AcceleratorKey::Home),
            (K::End, AcceleratorKey::End),
            (K::Insert, AcceleratorKey::Insert),
            (K::Subtract, AcceleratorKey::Minus),
            (K::EqualSign, AcceleratorKey::Equal),
            (K::OpenBracket, AcceleratorKey::LeftBracket),
            (K::CloseBracket, AcceleratorKey::RightBracket),
            (K::ForwardSlash, AcceleratorKey::Slash),
            (K::BackSlash, AcceleratorKey::Backslash),
            (K::Semicolon, AcceleratorKey::Semicolon),
            (K::SingleQuote, AcceleratorKey::Apostrophe),
            (K::Comma, AcceleratorKey::Comma),
            (K::Period, AcceleratorKey::Period),
            (K::GraveAccent, AcceleratorKey::Backquote),
        ];
        table
            .iter()
            .find(|(from, _)| *from == key)
            .map(|(_, to)| *to)
    }

    impl IntoAccelerator for (Code, AcceleratorModifiers) {
        fn accelerator(&self) -> HotKey {
            HotKey::from_parts(self.1, self.0)
        }
    }

    impl IntoAccelerator for (Code, ModifiersState) {
        fn accelerator(&self) -> HotKey {
            HotKey::from_parts(modifiers_from_state(self.1), self.0)
        }
    }

    impl IntoAccelerator for (Code, Modifiers) {
        fn accelerator(&self) -> HotKey {
            HotKey::from_parts(modifiers_from_dioxus(self.1), self.0)
        }
    }

    impl IntoAccelerator for dioxus_html::KeyCode {
        fn accelerator(&self) -> HotKey {
            match key_from_dioxus(*self) {
                Some(key) => HotKey::from_parts(AcceleratorModifiers::default(), key),
                None => HotKey::invalid(format!("unsupported key code: {self:?}")),
            }
        }
    }

    impl IntoAccelerator for (dioxus_html::KeyCode, ModifiersState) {
        fn accelerator(&self) -> HotKey {
            match key_from_dioxus(self.0) {
                Some(key) => HotKey::from_parts(modifiers_from_state(self.1), key),
                None => HotKey::invalid(format!("unsupported key code: {:?}", self.0)),
            }
        }
    }

    impl IntoAccelerator for (ModifiersState, dioxus_html::KeyCode) {
        fn accelerator(&self) -> HotKey {
            match key_from_dioxus(self.1) {
                Some(key) => HotKey::from_parts(modifiers_from_state(self.0), key),
                None => HotKey::invalid(format!("unsupported key code: {:?}", self.1)),
            }
        }
    }

    impl IntoAccelerator for &str {
        fn accelerator(&self) -> HotKey {
            HotKey::from_str(self).unwrap_or_else(|_| HotKey::invalid(*self))
        }
    }
}

#[cfg(target_env = "ohos")]
mod ohos_runtime {
    use super::ohos_model::{
        hotkey_error_from_failure, GlobalHotKeyEvent, HotKey, HotKeyState, HotkeyError,
    };
    use crate::accelerator::{failure_from_input_error, HotkeySpecData};
    use ohos_multi_modal_input_binding::{HotkeyMonitor, HotkeySpec};
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Manages OHOS global hotkeys backed by InputKit monitors.
    pub struct GlobalHotKeyManager {
        monitors: Mutex<HashMap<u32, HotkeyMonitor>>,
    }

    impl GlobalHotKeyManager {
        /// Creates an empty manager.
        pub fn new() -> Result<Self, HotkeyError> {
            Ok(Self {
                monitors: Mutex::new(HashMap::new()),
            })
        }

        /// Registers a global hotkey and emits `Pressed` events for its id.
        pub fn register(&self, hotkey: HotKey) -> Result<(), HotkeyError> {
            hotkey.validate()?;
            let id = hotkey.id();
            {
                let monitors = self.monitors.lock().unwrap_or_else(|e| e.into_inner());
                if monitors.contains_key(&id) {
                    return Err(HotkeyError::AlreadyRegistered(id));
                }
            }
            let accelerator = hotkey
                .accelerator()
                .ok_or_else(|| HotkeyError::Invalid("invalid shortcut".to_string()))?;
            let data = HotkeySpecData::from_accelerator(&accelerator);
            let spec = HotkeySpec::new(data.pre_keys, data.final_key).with_repeat(data.repeat);
            let monitor = HotkeyMonitor::register(&spec, move |_spec| {
                GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
                    id,
                    state: HotKeyState::Pressed,
                });
            })
            .map_err(|err| hotkey_error_from_failure(failure_from_input_error(err)))?;
            let mut monitors = self.monitors.lock().unwrap_or_else(|e| e.into_inner());
            monitors.insert(id, monitor);
            Ok(())
        }

        /// Unregisters a global hotkey.
        pub fn unregister(&self, hotkey: HotKey) -> Result<(), HotkeyError> {
            let id = hotkey.id();
            let monitor = {
                let mut monitors = self.monitors.lock().unwrap_or_else(|e| e.into_inner());
                monitors.remove(&id)
            };
            let Some(monitor) = monitor else {
                return Err(HotkeyError::NotRegistered(id));
            };
            monitor
                .unregister()
                .map_err(|err| hotkey_error_from_failure(failure_from_input_error(err)))
        }

        /// Unregisters all given hotkeys, returning the first error.
        pub fn unregister_all(&self, hotkeys: &[HotKey]) -> Result<(), HotkeyError> {
            for hotkey in hotkeys {
                self.unregister(hotkey.clone())?;
            }
            Ok(())
        }
    }
}

#[cfg(target_env = "ohos")]
pub use ohos_runtime::GlobalHotKeyManager;

use crate::window;
#[cfg(not(target_env = "ohos"))]
use dioxus_html::input_data::keyboard_types::Modifiers;
use slab::Slab;
#[cfg(not(target_env = "ohos"))]
use std::str::FromStr;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
#[cfg(not(target_env = "ohos"))]
use tao::keyboard::ModifiersState;

/// An global id for a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutHandle {
    id: u32,
    number: usize,
}

impl ShortcutHandle {
    /// Remove the shortcut.
    pub fn remove(&self) {
        window().remove_shortcut(*self);
    }
}

/// An error that can occur when registering a shortcut.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum ShortcutRegistryError {
    /// The shortcut is invalid.
    InvalidShortcut(String),
    /// The platform does not support this shortcut.
    Unsupported(String),
    /// The shortcut conflicts with the system or another application.
    Conflict(String),
    /// An unknown error occurred.
    Other(Rc<dyn std::error::Error>),
}

impl std::fmt::Display for ShortcutRegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidShortcut(message) => write!(f, "invalid shortcut: {message}"),
            Self::Unsupported(message) => write!(f, "global shortcut unsupported: {message}"),
            Self::Conflict(message) => write!(f, "global shortcut conflict: {message}"),
            Self::Other(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ShortcutRegistryError {}

pub(crate) struct ShortcutRegistry {
    manager: GlobalHotKeyManager,
    shortcuts: RefCell<HashMap<u32, ShortcutInner>>,
}

struct ShortcutInner {
    #[allow(unused)]
    shortcut: HotKey,
    callbacks: Slab<Box<dyn FnMut(HotKeyState)>>,
}

impl ShortcutRegistry {
    pub fn new() -> Self {
        Self {
            manager: GlobalHotKeyManager::new().unwrap(),
            shortcuts: RefCell::new(HashMap::new()),
        }
    }

    #[cfg(any(
        target_env = "ohos",
        all(
            any(target_os = "windows", target_os = "linux", target_os = "macos"),
            not(target_env = "ohos")
        )
    ))]
    pub(crate) fn call_handlers(&self, id: GlobalHotKeyEvent) {
        if let Some(ShortcutInner { callbacks, .. }) = self.shortcuts.borrow_mut().get_mut(&id.id) {
            for (_, callback) in callbacks.iter_mut() {
                (callback)(id.state);
            }
        }
    }

    pub(crate) fn add_shortcut(
        &self,
        hotkey: HotKey,
        callback: Box<dyn FnMut(HotKeyState)>,
    ) -> Result<ShortcutHandle, ShortcutRegistryError> {
        let accelerator_id = hotkey.id();

        let mut shortcuts = self.shortcuts.borrow_mut();

        if let Some(callbacks) = shortcuts.get_mut(&accelerator_id) {
            return Ok(ShortcutHandle {
                id: accelerator_id,
                number: callbacks.callbacks.insert(callback),
            });
        };

        #[cfg(target_env = "ohos")]
        hotkey
            .validate()
            .map_err(|e| ShortcutRegistryError::InvalidShortcut(e.to_string()))?;

        #[cfg(target_env = "ohos")]
        let register_hotkey = hotkey.clone();
        #[cfg(not(target_env = "ohos"))]
        let register_hotkey = hotkey;

        self.manager
            .register(register_hotkey)
            .map_err(|e| match e {
                #[cfg(not(target_env = "ohos"))]
                HotkeyError::HotKeyParseError(shortcut) => {
                    ShortcutRegistryError::InvalidShortcut(shortcut)
                }
                #[cfg(target_env = "ohos")]
                HotkeyError::HotKeyParseError(shortcut) => {
                    ShortcutRegistryError::InvalidShortcut(shortcut)
                }
                #[cfg(target_env = "ohos")]
                HotkeyError::Unsupported(message) => ShortcutRegistryError::Unsupported(message),
                #[cfg(target_env = "ohos")]
                HotkeyError::Conflict(message) => ShortcutRegistryError::Conflict(message),
                #[cfg(target_env = "ohos")]
                HotkeyError::Invalid(message) => ShortcutRegistryError::InvalidShortcut(message),
                err => ShortcutRegistryError::Other(Rc::new(err)),
            })?;

        let mut shortcut = ShortcutInner {
            shortcut: hotkey,
            callbacks: Slab::new(),
        };

        let id = shortcut.callbacks.insert(callback);

        shortcuts.insert(accelerator_id, shortcut);

        Ok(ShortcutHandle {
            id: accelerator_id,
            number: id,
        })
    }

    pub(crate) fn remove_shortcut(&self, id: ShortcutHandle) {
        let mut shortcuts = self.shortcuts.borrow_mut();
        if let Some(callbacks) = shortcuts.get_mut(&id.id) {
            let _ = callbacks.callbacks.remove(id.number);
            if callbacks.callbacks.is_empty() {
                if let Some(_shortcut) = shortcuts.remove(&id.id) {
                    let _ = self.manager.unregister(_shortcut.shortcut);
                }
            }
        }
    }

    pub(crate) fn remove_all(&self) {
        let mut shortcuts = self.shortcuts.borrow_mut();
        let hotkeys: Vec<_> = shortcuts.drain().map(|(_, v)| v.shortcut).collect();
        let _ = self.manager.unregister_all(&hotkeys);
    }
}

pub trait IntoAccelerator {
    fn accelerator(&self) -> HotKey;
}

#[cfg(not(target_env = "ohos"))]
impl IntoAccelerator for (dioxus_html::KeyCode, ModifiersState) {
    fn accelerator(&self) -> HotKey {
        HotKey::new(Some(self.1.into_modifiers_state()), self.0.into_key_code())
    }
}

#[cfg(not(target_env = "ohos"))]
impl IntoAccelerator for (ModifiersState, dioxus_html::KeyCode) {
    fn accelerator(&self) -> HotKey {
        HotKey::new(Some(self.0.into_modifiers_state()), self.1.into_key_code())
    }
}

#[cfg(not(target_env = "ohos"))]
impl IntoAccelerator for dioxus_html::KeyCode {
    fn accelerator(&self) -> HotKey {
        HotKey::new(None, self.into_key_code())
    }
}

#[cfg(not(target_env = "ohos"))]
impl IntoAccelerator for &str {
    fn accelerator(&self) -> HotKey {
        HotKey::from_str(self).unwrap()
    }
}

#[cfg(not(target_env = "ohos"))]
pub trait IntoModifiersState {
    fn into_modifiers_state(self) -> Modifiers;
}

#[cfg(not(target_env = "ohos"))]
impl IntoModifiersState for ModifiersState {
    fn into_modifiers_state(self) -> Modifiers {
        let mut modifiers = Modifiers::default();
        if self.shift_key() {
            modifiers |= Modifiers::SHIFT;
        }
        if self.control_key() {
            modifiers |= Modifiers::CONTROL;
        }
        if self.alt_key() {
            modifiers |= Modifiers::ALT;
        }
        if self.super_key() {
            modifiers |= Modifiers::META;
        }

        modifiers
    }
}

#[cfg(not(target_env = "ohos"))]
impl IntoModifiersState for Modifiers {
    fn into_modifiers_state(self) -> Modifiers {
        self
    }
}

#[cfg(not(target_env = "ohos"))]
pub trait IntoKeyCode {
    fn into_key_code(self) -> Code;
}

#[cfg(not(target_env = "ohos"))]
impl IntoKeyCode for Code {
    fn into_key_code(self) -> Code {
        self
    }
}

#[cfg(not(target_env = "ohos"))]
impl IntoKeyCode for dioxus_html::KeyCode {
    fn into_key_code(self) -> Code {
        use dioxus_html::KeyCode as K;
        let table: &[(K, Code)] = &[
            (K::Backspace, Code::Backspace),
            (K::Tab, Code::Tab),
            (K::Clear, Code::NumpadClear),
            (K::Enter, Code::Enter),
            (K::Shift, Code::ShiftLeft),
            (K::Ctrl, Code::ControlLeft),
            (K::Alt, Code::AltLeft),
            (K::Pause, Code::Pause),
            (K::CapsLock, Code::CapsLock),
            (K::Escape, Code::Escape),
            (K::Space, Code::Space),
            (K::PageUp, Code::PageUp),
            (K::PageDown, Code::PageDown),
            (K::End, Code::End),
            (K::Home, Code::Home),
            (K::LeftArrow, Code::ArrowLeft),
            (K::UpArrow, Code::ArrowUp),
            (K::RightArrow, Code::ArrowRight),
            (K::DownArrow, Code::ArrowDown),
            (K::Insert, Code::Insert),
            (K::Delete, Code::Delete),
            (K::Num0, Code::Numpad0),
            (K::Num1, Code::Numpad1),
            (K::Num2, Code::Numpad2),
            (K::Num3, Code::Numpad3),
            (K::Num4, Code::Numpad4),
            (K::Num5, Code::Numpad5),
            (K::Num6, Code::Numpad6),
            (K::Num7, Code::Numpad7),
            (K::Num8, Code::Numpad8),
            (K::Num9, Code::Numpad9),
            (K::A, Code::KeyA),
            (K::B, Code::KeyB),
            (K::C, Code::KeyC),
            (K::D, Code::KeyD),
            (K::E, Code::KeyE),
            (K::F, Code::KeyF),
            (K::G, Code::KeyG),
            (K::H, Code::KeyH),
            (K::I, Code::KeyI),
            (K::J, Code::KeyJ),
            (K::K, Code::KeyK),
            (K::L, Code::KeyL),
            (K::M, Code::KeyM),
            (K::N, Code::KeyN),
            (K::O, Code::KeyO),
            (K::P, Code::KeyP),
            (K::Q, Code::KeyQ),
            (K::R, Code::KeyR),
            (K::S, Code::KeyS),
            (K::T, Code::KeyT),
            (K::U, Code::KeyU),
            (K::V, Code::KeyV),
            (K::W, Code::KeyW),
            (K::X, Code::KeyX),
            (K::Y, Code::KeyY),
            (K::Z, Code::KeyZ),
            (K::Numpad0, Code::Numpad0),
            (K::Numpad1, Code::Numpad1),
            (K::Numpad2, Code::Numpad2),
            (K::Numpad3, Code::Numpad3),
            (K::Numpad4, Code::Numpad4),
            (K::Numpad5, Code::Numpad5),
            (K::Numpad6, Code::Numpad6),
            (K::Numpad7, Code::Numpad7),
            (K::Numpad8, Code::Numpad8),
            (K::Numpad9, Code::Numpad9),
            (K::Multiply, Code::NumpadMultiply),
            (K::Add, Code::NumpadAdd),
            (K::Subtract, Code::NumpadSubtract),
            (K::DecimalPoint, Code::NumpadDecimal),
            (K::Divide, Code::NumpadDivide),
            (K::F1, Code::F1),
            (K::F2, Code::F2),
            (K::F3, Code::F3),
            (K::F4, Code::F4),
            (K::F5, Code::F5),
            (K::F6, Code::F6),
            (K::F7, Code::F7),
            (K::F8, Code::F8),
            (K::F9, Code::F9),
            (K::F10, Code::F10),
            (K::F11, Code::F11),
            (K::F12, Code::F12),
            (K::NumLock, Code::NumLock),
            (K::ScrollLock, Code::ScrollLock),
            (K::Semicolon, Code::Semicolon),
            (K::EqualSign, Code::Equal),
            (K::Comma, Code::Comma),
            (K::Period, Code::Period),
            (K::ForwardSlash, Code::Slash),
            (K::GraveAccent, Code::Backquote),
            (K::OpenBracket, Code::BracketLeft),
            (K::BackSlash, Code::Backslash),
            (K::CloseBracket, Code::BracketRight),
            (K::SingleQuote, Code::Quote),
        ];
        table.iter().find(|(from, _)| *from == self).map(|(_, to)| *to).unwrap_or_else(|| {
            panic!("Failed to convert {self:?} to tao::keyboard::KeyCode, try using tao::keyboard::KeyCode directly")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ohos_model::{
        hotkey_error_from_failure, hotkey_parse_error, GlobalHotKeyEvent, HotKey, HotKeyState,
        HotkeyError,
    };
    use super::ShortcutRegistryError;
    use crate::accelerator::{
        classify_common_input_error, classify_input_error_code, Accelerator, AcceleratorKey,
        AcceleratorModifiers,
    };
    use std::str::FromStr;
    use std::sync::{Arc, Mutex};

    /// UT for ShortcutRegistryError Display strings.
    /// # Brief: all variants render the exact stable templates.
    #[test]
    fn ut_shortcut_registry_error_display_is_stable() {
        let other = ShortcutRegistryError::Other(std::rc::Rc::new(std::io::Error::other("boom")));
        assert_eq!(
            ShortcutRegistryError::InvalidShortcut("x".to_string()).to_string(),
            "invalid shortcut: x"
        );
        assert_eq!(
            ShortcutRegistryError::Unsupported("y".to_string()).to_string(),
            "global shortcut unsupported: y"
        );
        assert_eq!(
            ShortcutRegistryError::Conflict("z".to_string()).to_string(),
            "global shortcut conflict: z"
        );
        assert_eq!(other.to_string(), "boom");
    }

    /// UT for OHOS HotKey modifier count and invalid carrier behaviour.
    /// # Brief: 1-2 modifiers accepted; bare keys rejected; invalid carriers never panic.
    #[test]
    fn ut_hotkey_modifier_count_and_invalid_string_returns_error() {
        assert_eq!(
            HotKey::from_str("a").unwrap_err().to_string(),
            "shortcut requires at least 1 modifier"
        );
        assert_eq!(
            HotKey::from_str("ctrl+shift+alt+a")
                .unwrap_err()
                .to_string(),
            "shortcut supports at most 2 modifiers"
        );
        assert_eq!(
            HotKey::from_str("not a shortcut").unwrap_err().to_string(),
            "unsupported key 'not a shortcut'"
        );
        assert!(HotKey::from_str("ctrl+a").is_ok());
        assert!(HotKey::from_str("ctrl+shift+a").is_ok());

        let invalid = HotKey::invalid("not a shortcut");
        assert_eq!(invalid.id(), 0);
        assert!(invalid.validate().is_err());
        assert!(invalid.accelerator().is_none());

        let parsed = HotKey::from_str("ctrl+shift+s").unwrap();
        assert!(parsed.modifiers().ctrl);
        assert!(parsed.modifiers().shift);
        assert!(!parsed.modifiers().alt);
        assert!(parsed.validate().is_ok());
        assert!(parsed.accelerator().is_some());

        let no_modifiers = HotKey::from_parts(AcceleratorModifiers::default(), AcceleratorKey::A);
        assert_eq!(
            no_modifiers.validate().unwrap_err().to_string(),
            "shortcut requires at least 1 modifier"
        );
        let three_modifiers = HotKey::from_parts(
            AcceleratorModifiers {
                ctrl: true,
                shift: true,
                alt: true,
                super_key: false,
            },
            AcceleratorKey::A,
        );
        assert_eq!(
            three_modifiers.validate().unwrap_err().to_string(),
            "shortcut supports at most 2 modifiers"
        );
        let four_modifiers = HotKey::from_parts(
            AcceleratorModifiers {
                ctrl: true,
                shift: true,
                alt: true,
                super_key: true,
            },
            AcceleratorKey::A,
        );
        assert_eq!(
            four_modifiers.validate().unwrap_err().to_string(),
            "shortcut supports at most 2 modifiers"
        );
    }

    /// UT for duplicate/unregistered error Display and HotkeyError mapping.
    /// # Brief: exact Display templates and InputKit failure mapping with single prefix.
    #[test]
    fn ut_hotkey_duplicate_and_not_registered_errors_display() {
        assert_eq!(
            HotkeyError::AlreadyRegistered(42).to_string(),
            "global shortcut is already registered (id 42)"
        );
        assert_eq!(
            HotkeyError::NotRegistered(42).to_string(),
            "global shortcut is not registered (id 42)"
        );
        assert_eq!(
            HotkeyError::HotKeyParseError("bad".to_string()).to_string(),
            "bad"
        );
        assert_eq!(HotkeyError::Invalid("inv".to_string()).to_string(), "inv");
        assert_eq!(
            hotkey_error_from_failure(classify_input_error_code(401)),
            HotkeyError::Invalid("global shortcut arguments were rejected (error 401)".to_string())
        );
        assert_eq!(
            hotkey_error_from_failure(classify_common_input_error("bad")),
            HotkeyError::Backend {
                code: None,
                message: "Common error: bad".to_string(),
            }
        );
        assert_eq!(
            hotkey_parse_error(&Accelerator::parse_shortcut("a").unwrap_err()),
            HotkeyError::HotKeyParseError("shortcut requires at least 1 modifier".to_string())
        );
    }

    /// UT for hotkey event handler dispatch.
    /// # Brief: only Pressed events are dispatched and handler sees each dispatch once.
    #[test]
    fn ut_hotkey_callback_emits_pressed_only() {
        let states: Arc<Mutex<Vec<(u32, HotKeyState)>>> = Arc::new(Mutex::new(Vec::new()));
        let captured = states.clone();
        GlobalHotKeyEvent::set_event_handler(Some(Box::new(move |event| {
            captured
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((event.id, event.state));
        })));
        GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Pressed,
        });
        let captured = states.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(captured.as_slice(), &[(7, HotKeyState::Pressed)]);
        drop(captured);
        GlobalHotKeyEvent::set_event_handler(None);
        GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Pressed,
        });
        assert_eq!(
            states.lock().unwrap_or_else(|e| e.into_inner()).as_slice(),
            &[(7, HotKeyState::Pressed)]
        );
    }

    /// UT for OHOS `IntoAccelerator` invalid string behaviour when compiled for OHOS.
    /// # Brief: invalid string produces invalid HotKey; valid string produces parsed HotKey.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_into_accelerator_invalid_string_does_not_panic() {
        use super::IntoAccelerator;
        let invalid = "not a shortcut".accelerator();
        assert_eq!(invalid.id(), 0);
        let valid = "ctrl+s".accelerator();
        assert!(valid.validate().is_ok());
    }
}
