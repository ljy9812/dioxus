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
        INVALID_HOTKEY_ID,
    };
    use dioxus_html::input_data::keyboard_types::Modifiers;
    use std::collections::HashMap;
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
        repeat: bool,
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
                repeat: false,
            }
        }

        /// Builds an invalid carrier that carries the parse error message.
        pub fn invalid(message: impl Into<String>) -> Self {
            Self {
                modifiers: AcceleratorModifiers::default(),
                key: AcceleratorKey::A,
                invalid: Some(message.into()),
                repeat: false,
            }
        }

        /// Enables or disables repeated press delivery while the key is held.
        pub fn with_repeat(mut self, repeat: bool) -> Self {
            self.repeat = repeat;
            self
        }

        /// Returns whether repeated presses are delivered.
        pub fn repeat(&self) -> bool {
            self.repeat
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

        /// Validates the hotkey: rejects invalid carriers, enforces 1-2 modifiers
        /// and rejects keys without an OHOS keycode (such as `Clear`).
        pub fn validate(&self) -> Result<(), HotkeyError> {
            if let Some(message) = &self.invalid {
                return Err(HotkeyError::HotKeyParseError(message.clone()));
            }
            match self.modifiers.count() {
                0 => {
                    return Err(hotkey_parse_error(
                        &AcceleratorError::ShortcutTooFewModifiers,
                    ))
                }
                1 | 2 => {}
                _ => {
                    return Err(hotkey_parse_error(
                        &AcceleratorError::ShortcutTooManyModifiers,
                    ))
                }
            }
            if self
                .accelerator()
                .and_then(|accelerator| accelerator.try_hotkey_id())
                .is_none()
            {
                return Err(HotkeyError::Unsupported(
                    "the Clear key is not supported on OpenHarmony: no distinct keycode is available (Numpad5 is 2108)"
                        .to_string(),
                ));
            }
            Ok(())
        }

        /// Validates the hotkey and returns its stable id.
        ///
        /// Returns `None` for invalid carriers, chords outside the 1-2
        /// modifier limit and keys without an OHOS keycode (such as `Clear`).
        pub fn try_id(&self) -> Option<u32> {
            self.validate().ok()?;
            self.accelerator()
                .and_then(|accelerator| accelerator.try_hotkey_id())
        }

        /// Returns the stable hotkey id, or [`INVALID_HOTKEY_ID`] (`0`) for
        /// invalid carriers, out-of-range modifier counts and unmappable keys
        /// such as `Clear`.
        pub fn id(&self) -> u32 {
            self.try_id().unwrap_or(INVALID_HOTKEY_ID)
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

    /// Parses a shortcut string into a lazily validated hotkey carrier.
    ///
    /// Parse failures are kept as invalid carriers that retain the parse error
    /// message; calling `validate()` on the result returns `HotKeyParseError`
    /// with that message. Validation is deferred so callers can convert the
    /// carrier into a backend error later.
    pub(crate) fn parse_or_invalid(input: &str) -> HotKey {
        match input.parse::<HotKey>() {
            Ok(hotkey) => hotkey,
            Err(err) => HotKey::invalid(err.to_string()),
        }
    }

    /// Validates `hotkey` and returns its stable OHOS hotkey id.
    ///
    /// Validation errors are returned unchanged (for example `Unsupported`
    /// for `Clear` or `HotKeyParseError` for invalid carriers); `Invalid` is
    /// returned if validation passed but no id could be derived.
    pub(crate) fn validated_shortcut_id(hotkey: &HotKey) -> Result<u32, HotkeyError> {
        hotkey.validate()?;
        hotkey
            .try_id()
            .ok_or_else(|| HotkeyError::Invalid("hotkey has no valid OHOS id".to_string()))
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
    ///
    /// On OpenHarmony the InputKit plugin only provides trigger callbacks, so
    /// the runtime backend emits [`HotKeyState::Pressed`] only and never
    /// synthesizes [`HotKeyState::Released`]. Manually constructed `Released`
    /// values are preserved unchanged by [`GlobalHotKeyEvent::dispatch`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum HotKeyState {
        /// The hotkey is pressed.
        Pressed,
        /// The hotkey is released (never emitted by the OHOS backend).
        Released,
    }

    /// Returns whether the OHOS backend can report hotkey release events.
    ///
    /// InputKit only delivers trigger callbacks, so this is always `false`;
    /// [`HotKeyState::Released`] is never synthesized.
    pub fn supports_key_release() -> bool {
        false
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

    /// Maps a `dioxus_html` key code to an [`AcceleratorKey`].
    ///
    /// This pure helper only depends on `dioxus_html` and the accelerator key
    /// table, so it can be unit tested on the host without OHOS/tao types.
    pub fn key_from_dioxus(key: dioxus_html::KeyCode) -> Option<AcceleratorKey> {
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
            (K::Numpad0, AcceleratorKey::Numpad0),
            (K::Numpad1, AcceleratorKey::Numpad1),
            (K::Numpad2, AcceleratorKey::Numpad2),
            (K::Numpad3, AcceleratorKey::Numpad3),
            (K::Numpad4, AcceleratorKey::Numpad4),
            (K::Numpad5, AcceleratorKey::Numpad5),
            (K::Numpad6, AcceleratorKey::Numpad6),
            (K::Numpad7, AcceleratorKey::Numpad7),
            (K::Numpad8, AcceleratorKey::Numpad8),
            (K::Numpad9, AcceleratorKey::Numpad9),
            (K::Pause, AcceleratorKey::Pause),
            (K::CapsLock, AcceleratorKey::CapsLock),
            (K::Clear, AcceleratorKey::Clear),
            (K::Shift, AcceleratorKey::Shift),
            (K::Ctrl, AcceleratorKey::Control),
            (K::Alt, AcceleratorKey::Alt),
            (K::NumLock, AcceleratorKey::NumLock),
            (K::ScrollLock, AcceleratorKey::ScrollLock),
            (K::Multiply, AcceleratorKey::NumpadMultiply),
            (K::Add, AcceleratorKey::NumpadAdd),
            (K::DecimalPoint, AcceleratorKey::NumpadDecimal),
            (K::Divide, AcceleratorKey::NumpadDivide),
            (K::Subtract, AcceleratorKey::NumpadSubtract),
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

    /// Platform backend used by [`HotkeyTable`] to register and release hotkeys.
    pub trait HotkeyBackend {
        /// Registers hotkey `id` on the backend.
        fn register(&mut self, id: u32, hotkey: &HotKey) -> Result<(), HotkeyError>;
        /// Releases hotkey `id` on the backend.
        fn release(&mut self, id: u32) -> Result<(), HotkeyError>;
    }

    /// Pure active-hotkey table kept consistent with a [`HotkeyBackend`].
    ///
    /// Entries are inserted only after a successful backend registration and
    /// removed only after a successful backend release, so a failed backend
    /// operation never leaves the table out of sync with the monitor.
    pub struct HotkeyTable<B> {
        active: HashMap<u32, HotKey>,
        backend: B,
    }

    impl<B: HotkeyBackend> HotkeyTable<B> {
        /// Creates an empty table backed by `backend`.
        pub fn new(backend: B) -> Self {
            Self {
                active: HashMap::new(),
                backend,
            }
        }

        /// Validates and registers `hotkey`, inserting it only after the backend succeeds.
        pub fn register(&mut self, hotkey: HotKey) -> Result<(), HotkeyError> {
            let id = validated_shortcut_id(&hotkey)?;
            if self.active.contains_key(&id) {
                return Err(HotkeyError::AlreadyRegistered(id));
            }
            self.backend.register(id, &hotkey)?;
            self.active.insert(id, hotkey);
            Ok(())
        }

        /// Unregisters the hotkey with `id`, keeping it on backend failure.
        pub fn unregister(&mut self, id: u32) -> Result<(), HotkeyError> {
            if !self.active.contains_key(&id) {
                return Err(HotkeyError::NotRegistered(id));
            }
            self.backend.release(id)?;
            self.active.remove(&id);
            Ok(())
        }

        /// Unregisters the hotkey identified by `hotkey`.
        ///
        /// The hotkey is validated before its id is used, so invalid hotkeys
        /// return their validation error instead of `NotRegistered(0)`.
        pub fn unregister_hotkey(&mut self, hotkey: &HotKey) -> Result<(), HotkeyError> {
            let id = validated_shortcut_id(hotkey)?;
            self.unregister(id)
        }

        /// Unregisters every id in `ids` without stopping at the first error.
        ///
        /// Successful entries are removed; failed or missing entries stay and
        /// the first error is returned.
        ///
        /// Only host tests call this directly; on OHOS the production
        /// `GlobalHotKeyManager::unregister_all` validates hotkeys first through
        /// `unregister_all_hotkeys`.
        #[cfg(any(test, not(target_env = "ohos")))]
        pub fn unregister_all(&mut self, ids: &[u32]) -> Result<(), HotkeyError> {
            let mut first_error = None;
            for &id in ids {
                if let Err(err) = self.unregister(id) {
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
            }
            match first_error {
                Some(err) => Err(err),
                None => Ok(()),
            }
        }

        /// Returns whether `id` is currently active in the table.
        pub fn contains(&self, id: u32) -> bool {
            self.active.contains_key(&id)
        }
    }

    /// Unregisters every hotkey in `hotkeys`, continuing past failures and
    /// returning the first error in input order.
    ///
    /// Each hotkey is validated before its id is used, so invalid hotkeys are
    /// reported as validation errors instead of `NotRegistered(0)`.
    pub(crate) fn unregister_all_hotkeys<B: HotkeyBackend>(
        table: &mut HotkeyTable<B>,
        hotkeys: &[HotKey],
    ) -> Result<(), HotkeyError> {
        let mut first_error = None;
        for hotkey in hotkeys {
            let result = validated_shortcut_id(hotkey).and_then(|id| table.unregister(id));
            if let Err(err) = result {
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
        match first_error {
            Some(err) => Err(err),
            None => Ok(()),
        }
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

    /// One pending monitor entry: the live monitor (if any) plus the spec used
    /// to restore it when native unregistration fails.
    pub(crate) struct PendingMonitor<M, S> {
        pub monitor: Option<M>,
        pub spec: S,
    }

    /// Release a monitor entry, restoring the monitor on failure so the map
    /// stays consistent with the native backend.
    ///
    /// A `None` monitor marks a previous rollback failure; it is restored from
    /// its spec before unregistering is attempted again.
    pub(crate) fn release_entry_with_rollback<M, S, E, RE, F, G, H>(
        entries: &mut HashMap<u32, PendingMonitor<M, S>>,
        id: u32,
        unregister: F,
        mut restore: G,
        map_error: H,
    ) -> Result<(), HotkeyError>
    where
        F: FnOnce(M) -> Result<(), E>,
        G: FnMut(u32, &S) -> Result<M, RE>,
        H: FnOnce(E) -> HotkeyError,
        RE: fmt::Display,
    {
        let Some(entry) = entries.remove(&id) else {
            return Err(HotkeyError::NotRegistered(id));
        };
        let PendingMonitor { monitor, spec } = entry;
        let monitor = match monitor {
            Some(monitor) => monitor,
            None => match restore(id, &spec) {
                Ok(monitor) => monitor,
                Err(err) => {
                    entries.insert(
                        id,
                        PendingMonitor {
                            monitor: None,
                            spec,
                        },
                    );
                    return Err(HotkeyError::Backend {
                        code: None,
                        message: format!("failed to restore OHOS hotkey monitor {id}: {err}"),
                    });
                }
            },
        };
        match unregister(monitor) {
            Ok(()) => Ok(()),
            Err(err) => {
                let mapped = map_error(err);
                match restore(id, &spec) {
                    Ok(monitor) => {
                        entries.insert(
                            id,
                            PendingMonitor {
                                monitor: Some(monitor),
                                spec,
                            },
                        );
                    }
                    Err(restore_err) => {
                        tracing::error!(
                            "failed to restore OHOS hotkey monitor {id} after release failure: {restore_err}"
                        );
                        entries.insert(
                            id,
                            PendingMonitor {
                                monitor: None,
                                spec,
                            },
                        );
                    }
                }
                Err(mapped)
            }
        }
    }
}

#[cfg(target_env = "ohos")]
pub use ohos_model::*;

#[cfg(target_env = "ohos")]
mod ohos_impls {
    use super::ohos_model::{key_from_dioxus, modifiers_from_dioxus, HotKey};
    use super::IntoAccelerator;
    use crate::accelerator::{AcceleratorModifiers, Code};
    use dioxus_html::input_data::keyboard_types::Modifiers;
    use tao::keyboard::ModifiersState;

    fn modifiers_from_state(state: ModifiersState) -> AcceleratorModifiers {
        AcceleratorModifiers {
            ctrl: state.control_key(),
            shift: state.shift_key(),
            alt: state.alt_key(),
            super_key: state.super_key(),
        }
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
            super::ohos_model::parse_or_invalid(self)
        }
    }
}

#[cfg(target_env = "ohos")]
mod ohos_runtime {
    use super::ohos_model::{
        hotkey_error_from_failure, release_entry_with_rollback, unregister_all_hotkeys,
        GlobalHotKeyEvent, HotKey, HotKeyState, HotkeyBackend, HotkeyError, HotkeyTable,
        PendingMonitor,
    };
    use crate::accelerator::{failure_from_input_error, HotkeySpecData};
    use ohos_multi_modal_input_binding::{HotkeyMonitor, HotkeySpec};
    use std::collections::HashMap;
    use std::sync::Mutex;

    fn register_monitor(id: u32, spec: &HotkeySpec) -> Result<HotkeyMonitor, HotkeyError> {
        let spec = spec.clone();
        HotkeyMonitor::register(&spec, move |_spec| {
            GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
                id,
                state: HotKeyState::Pressed,
            });
        })
        .map_err(|err| hotkey_error_from_failure(failure_from_input_error(err)))
    }

    /// InputKit-backed hotkey backend owning one monitor per active id.
    struct MonitorBackend {
        monitors: HashMap<u32, PendingMonitor<HotkeyMonitor, HotkeySpec>>,
    }

    impl HotkeyBackend for MonitorBackend {
        fn register(&mut self, id: u32, hotkey: &HotKey) -> Result<(), HotkeyError> {
            let accelerator = hotkey
                .accelerator()
                .ok_or_else(|| HotkeyError::Invalid("invalid shortcut".to_string()))?;
            let data = HotkeySpecData::from_accelerator_with_repeat(&accelerator, hotkey.repeat())
                .ok_or_else(|| {
                    HotkeyError::Unsupported("the shortcut key has no OHOS keycode".to_string())
                })?;
            let spec = HotkeySpec::new(data.pre_keys, data.final_key).with_repeat(data.repeat);
            let monitor = register_monitor(id, &spec)?;
            self.monitors.insert(
                id,
                PendingMonitor {
                    monitor: Some(monitor),
                    spec,
                },
            );
            Ok(())
        }

        fn release(&mut self, id: u32) -> Result<(), HotkeyError> {
            release_entry_with_rollback(
                &mut self.monitors,
                id,
                HotkeyMonitor::unregister,
                register_monitor,
                |err| hotkey_error_from_failure(failure_from_input_error(err)),
            )
        }
    }

    /// Manages OHOS global hotkeys backed by InputKit monitors.
    pub struct GlobalHotKeyManager {
        table: Mutex<HotkeyTable<MonitorBackend>>,
    }

    impl GlobalHotKeyManager {
        /// Creates an empty manager.
        pub fn new() -> Self {
            Self {
                table: Mutex::new(HotkeyTable::new(MonitorBackend {
                    monitors: HashMap::new(),
                })),
            }
        }

        /// Registers a global hotkey and emits `Pressed` events for its id.
        pub fn register(&self, hotkey: HotKey) -> Result<(), HotkeyError> {
            hotkey.validate()?;
            let mut table = self.table.lock().unwrap_or_else(|e| e.into_inner());
            table.register(hotkey)
        }

        /// Unregisters a global hotkey.
        pub fn unregister(&self, hotkey: HotKey) -> Result<(), HotkeyError> {
            let mut table = self.table.lock().unwrap_or_else(|e| e.into_inner());
            table.unregister_hotkey(&hotkey)
        }

        /// Unregisters all given hotkeys, continuing past failures and returning
        /// the first error.
        pub fn unregister_all(&self, hotkeys: &[HotKey]) -> Result<(), HotkeyError> {
            let mut table = self.table.lock().unwrap_or_else(|e| e.into_inner());
            unregister_all_hotkeys(&mut table, hotkeys)
        }

        /// Returns whether the given hotkey id is still registered.
        pub(crate) fn contains(&self, id: u32) -> bool {
            let table = self.table.lock().unwrap_or_else(|e| e.into_inner());
            table.contains(id)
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
    shortcut: HotKey,
    callbacks: Slab<Box<dyn FnMut(HotKeyState)>>,
}

/// Returns a detached hotkey value for backend unregistration.
///
/// On desktop targets `HotKey` is `Copy`; on OHOS it carries an optional
/// validation message and must be cloned.
#[cfg(not(target_env = "ohos"))]
fn hotkey_for_unregister(hotkey: &HotKey) -> HotKey {
    *hotkey
}

#[cfg(target_env = "ohos")]
fn hotkey_for_unregister(hotkey: &HotKey) -> HotKey {
    hotkey.clone()
}

/// Removes one shortcut callback and unregisters the chord only after its last
/// callback is removed and the backend unregistration succeeds.
///
/// If unregistration fails the entry is kept (with its callbacks already
/// updated) so the backend and registry stay in sync.
fn remove_shortcut_entry<T, E: std::fmt::Display>(
    shortcuts: &mut HashMap<u32, T>,
    id: u32,
    remove_callback: impl FnOnce(&mut T),
    has_callbacks: impl Fn(&T) -> bool,
    unregister: impl FnOnce(&T) -> Result<(), E>,
) {
    let Some(entry) = shortcuts.get_mut(&id) else {
        return;
    };
    remove_callback(entry);
    if has_callbacks(entry) {
        return;
    }
    match unregister(entry) {
        Ok(()) => {
            shortcuts.remove(&id);
        }
        Err(err) => {
            tracing::error!("failed to unregister global shortcut {id}: {err}");
        }
    }
}

/// Removes all shortcut entries, retaining entries that the backend still
/// reports as registered and clearing their callbacks so they can no longer
/// fire.
#[cfg(any(test, target_env = "ohos"))]
fn remove_all_shortcut_entries<T, E: std::fmt::Display>(
    shortcuts: &mut HashMap<u32, T>,
    unregister_all: impl FnOnce(&HashMap<u32, T>) -> Result<(), E>,
    is_registered: impl Fn(u32) -> bool,
    clear_callbacks: impl Fn(&mut T),
) {
    if shortcuts.is_empty() {
        return;
    }
    if let Err(err) = unregister_all(shortcuts) {
        tracing::error!("failed to unregister all global shortcuts: {err}");
    }
    shortcuts.retain(|id, entry| {
        if is_registered(*id) {
            clear_callbacks(entry);
            tracing::error!(
                "global shortcut {id} remains registered after unregister_all; keeping entry"
            );
            true
        } else {
            false
        }
    });
}

impl ShortcutRegistry {
    pub fn new() -> Self {
        Self {
            #[cfg(target_env = "ohos")]
            manager: GlobalHotKeyManager::new(),
            #[cfg(not(target_env = "ohos"))]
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
        #[cfg(target_env = "ohos")]
        let accelerator_id = ohos_model::validated_shortcut_id(&hotkey)
            .map_err(|e| ShortcutRegistryError::InvalidShortcut(e.to_string()))?;
        #[cfg(not(target_env = "ohos"))]
        let accelerator_id = hotkey.id();

        let mut shortcuts = self.shortcuts.borrow_mut();

        if let Some(callbacks) = shortcuts.get_mut(&accelerator_id) {
            return Ok(ShortcutHandle {
                id: accelerator_id,
                number: callbacks.callbacks.insert(callback),
            });
        };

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
        let manager = &self.manager;
        remove_shortcut_entry(
            &mut shortcuts,
            id.id,
            |entry| {
                let _ = entry.callbacks.remove(id.number);
            },
            |entry| !entry.callbacks.is_empty(),
            |entry| manager.unregister(hotkey_for_unregister(&entry.shortcut)),
        );
    }

    pub(crate) fn remove_all(&self) {
        let mut shortcuts = self.shortcuts.borrow_mut();
        #[cfg(target_env = "ohos")]
        {
            let manager = &self.manager;
            remove_all_shortcut_entries(
                &mut shortcuts,
                |entries| {
                    let hotkeys: Vec<_> = entries
                        .values()
                        .map(|entry| entry.shortcut.clone())
                        .collect();
                    manager.unregister_all(&hotkeys)
                },
                |id| manager.contains(id),
                |entry| {
                    entry.callbacks.clear();
                },
            );
        }
        #[cfg(not(target_env = "ohos"))]
        {
            let hotkeys: Vec<_> = shortcuts.drain().map(|(_, v)| v.shortcut).collect();
            if let Err(err) = self.manager.unregister_all(&hotkeys) {
                tracing::error!("failed to unregister all global shortcuts: {err}");
            }
        }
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
        match HotKey::from_str(self) {
            Ok(hotkey) => hotkey,
            Err(err) => {
                // Invalid shortcut strings degrade to an `Unidentified` sentinel
                // instead of panicking; the warning keeps the parse error visible.
                tracing::warn!(
                    hotkey = %self,
                    error = ?err,
                    "invalid hotkey string; using Unidentified sentinel"
                );
                HotKey::new(None, Code::Unidentified)
            }
        }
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
#[path = "shortcut_tests.rs"]
mod tests;
