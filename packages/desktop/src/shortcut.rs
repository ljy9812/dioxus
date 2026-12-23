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
mod tests {
    use super::ohos_model::{
        hotkey_error_from_failure, hotkey_parse_error, key_from_dioxus, parse_or_invalid,
        release_entry_with_rollback, unregister_all_hotkeys, validated_shortcut_id,
        GlobalHotKeyEvent, HotKey, HotKeyState, HotkeyBackend, HotkeyError, HotkeyTable,
        PendingMonitor,
    };
    use super::{remove_all_shortcut_entries, remove_shortcut_entry, ShortcutRegistryError};
    use crate::accelerator::{
        classify_common_input_error, classify_input_error_code, ohos_keycode, Accelerator,
        AcceleratorKey, AcceleratorModifiers, INVALID_HOTKEY_ID,
    };
    use std::collections::HashMap;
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
    /// # Brief: Pressed events are dispatched; manually constructed Released events pass unchanged; handler removal stops delivery.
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
        GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Released,
        });
        let captured = states.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            captured.as_slice(),
            &[(7, HotKeyState::Pressed), (7, HotKeyState::Released)]
        );
        drop(captured);
        GlobalHotKeyEvent::set_event_handler(None);
        GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Pressed,
        });
        assert_eq!(
            states.lock().unwrap_or_else(|e| e.into_inner()).as_slice(),
            &[(7, HotKeyState::Pressed), (7, HotKeyState::Released)]
        );
    }

    #[derive(Default)]
    struct MockBackendState {
        fail_register: bool,
        fail_release: Vec<u32>,
        registered: Vec<u32>,
        released: Vec<u32>,
        active: Vec<u32>,
    }

    struct MockBackend {
        state: Arc<Mutex<MockBackendState>>,
    }

    impl MockBackend {
        fn new() -> (Self, Arc<Mutex<MockBackendState>>) {
            let state = Arc::new(Mutex::new(MockBackendState::default()));
            (
                Self {
                    state: Arc::clone(&state),
                },
                state,
            )
        }
    }

    impl HotkeyBackend for MockBackend {
        fn register(&mut self, id: u32, _hotkey: &HotKey) -> Result<(), HotkeyError> {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.fail_register {
                return Err(HotkeyError::Backend {
                    code: Some(1),
                    message: "register failed".to_string(),
                });
            }
            state.registered.push(id);
            state.active.push(id);
            Ok(())
        }

        fn release(&mut self, id: u32) -> Result<(), HotkeyError> {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.fail_release.contains(&id) {
                return Err(HotkeyError::Backend {
                    code: Some(2),
                    message: "release failed".to_string(),
                });
            }
            state.active.retain(|active| *active != id);
            state.released.push(id);
            Ok(())
        }
    }

    /// UT for HotkeyTable registration failure and duplicate handling.
    /// # Brief: a failed backend register is not inserted; duplicate register is rejected without backend calls.
    #[test]
    fn ut_hotkey_table_register_failure_does_not_insert() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let hotkey = HotKey::from_str("ctrl+a").unwrap();
        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fail_register = true;
        assert!(matches!(
            table.register(hotkey.clone()),
            Err(HotkeyError::Backend { .. })
        ));
        assert!(!table.contains(hotkey.id()));

        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fail_register = false;
        assert!(table.register(hotkey.clone()).is_ok());
        assert!(table.contains(hotkey.id()));
        assert!(matches!(
            table.register(hotkey.clone()),
            Err(HotkeyError::AlreadyRegistered(_))
        ));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(state.registered, vec![hotkey.id()]);
    }

    /// UT for HotkeyTable release failure retention.
    /// # Brief: a failed backend release keeps the active entry.
    #[test]
    fn ut_hotkey_table_unregister_failure_keeps_entry() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let hotkey = HotKey::from_str("ctrl+a").unwrap();
        assert!(table.register(hotkey.clone()).is_ok());
        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fail_release
            .push(hotkey.id());
        assert!(matches!(
            table.unregister(hotkey.id()),
            Err(HotkeyError::Backend { .. })
        ));
        assert!(table.contains(hotkey.id()));
        {
            let state = state.lock().unwrap_or_else(|e| e.into_inner());
            assert_eq!(state.active, vec![hotkey.id()]);
            assert_eq!(state.released, Vec::<u32>::new());
        }
        assert!(matches!(
            table.unregister(999),
            Err(HotkeyError::NotRegistered(999))
        ));

        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fail_release
            .clear();
        assert!(table.unregister(hotkey.id()).is_ok());
        assert!(!table.contains(hotkey.id()));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(state.active.is_empty());
        assert_eq!(state.released, vec![hotkey.id()]);
    }

    /// UT for HotkeyTable bulk unregistration.
    /// # Brief: unregister_all continues past the first error, removes successful entries and retains failed ones.
    #[test]
    fn ut_hotkey_table_unregister_all_continues_after_failure() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let first = HotKey::from_str("ctrl+a").unwrap();
        let second = HotKey::from_str("ctrl+b").unwrap();
        let third = HotKey::from_str("ctrl+c").unwrap();
        assert!(table.register(first.clone()).is_ok());
        assert!(table.register(second.clone()).is_ok());
        assert!(table.register(third.clone()).is_ok());
        state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fail_release
            .push(second.id());
        let ids = [first.id(), second.id(), third.id()];
        assert!(matches!(
            table.unregister_all(&ids),
            Err(HotkeyError::Backend { .. })
        ));
        assert!(!table.contains(first.id()));
        assert!(table.contains(second.id()));
        assert!(!table.contains(third.id()));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(state.released, vec![first.id(), third.id()]);
    }

    /// UT for the registry single-entry removal helper.
    /// # Brief: callbacks remaining keep the entry; a failed unregister retains it with updated callbacks; success removes it.
    #[test]
    fn ut_remove_shortcut_entry_handles_partial_callbacks_and_failures() {
        let mut entries: HashMap<u32, Vec<u32>> = HashMap::from([(1, vec![10, 11])]);
        let mut unregister_calls = 0;
        remove_shortcut_entry(
            &mut entries,
            1,
            |entry| entry.retain(|callback| *callback != 10),
            |entry| !entry.is_empty(),
            |_| {
                unregister_calls += 1;
                Ok::<(), &'static str>(())
            },
        );
        assert_eq!(entries.get(&1), Some(&vec![11]));
        assert_eq!(unregister_calls, 0);

        remove_shortcut_entry(
            &mut entries,
            1,
            |entry| entry.retain(|callback| *callback != 11),
            |entry| !entry.is_empty(),
            |_| {
                unregister_calls += 1;
                Err::<(), &'static str>("boom")
            },
        );
        assert_eq!(entries.get(&1), Some(&Vec::new()));
        assert_eq!(unregister_calls, 1);

        remove_shortcut_entry(
            &mut entries,
            1,
            |entry| entry.retain(|callback| *callback != 11),
            |entry| !entry.is_empty(),
            |_| {
                unregister_calls += 1;
                Ok::<(), &'static str>(())
            },
        );
        assert!(!entries.contains_key(&1));
        assert_eq!(unregister_calls, 2);
    }

    /// UT for the registry bulk removal helper.
    /// # Brief: entries still registered after unregister_all are retained with cleared callbacks.
    #[test]
    fn ut_remove_all_shortcut_entries_retains_failed_entries_without_callbacks() {
        let mut entries: HashMap<u32, bool> = HashMap::from([(1, true), (2, true)]);
        remove_all_shortcut_entries(
            &mut entries,
            |_| Err::<(), &'static str>("boom"),
            |id| id == 2,
            |has_callbacks| *has_callbacks = false,
        );
        assert!(!entries.contains_key(&1));
        assert_eq!(entries.get(&2), Some(&false));

        let mut empty: HashMap<u32, bool> = HashMap::new();
        remove_all_shortcut_entries(
            &mut empty,
            |_| Ok::<(), &'static str>(()),
            |_| false,
            |has_callbacks| *has_callbacks = false,
        );
        assert!(empty.is_empty());
    }

    /// UT for dioxus KeyCode to AcceleratorKey mapping.
    /// # Brief: numpad, pause, caps lock and clear map to their expected keys and OHOS keycodes.
    #[test]
    fn ut_key_from_dioxus_maps_numpad_and_named_keys() {
        use dioxus_html::KeyCode as K;
        let pairs: [(K, AcceleratorKey, Option<i32>); 13] = [
            (K::Numpad0, AcceleratorKey::Numpad0, Some(2103)),
            (K::Numpad1, AcceleratorKey::Numpad1, Some(2104)),
            (K::Numpad2, AcceleratorKey::Numpad2, Some(2105)),
            (K::Numpad3, AcceleratorKey::Numpad3, Some(2106)),
            (K::Numpad4, AcceleratorKey::Numpad4, Some(2107)),
            (K::Numpad5, AcceleratorKey::Numpad5, Some(2108)),
            (K::Numpad6, AcceleratorKey::Numpad6, Some(2109)),
            (K::Numpad7, AcceleratorKey::Numpad7, Some(2110)),
            (K::Numpad8, AcceleratorKey::Numpad8, Some(2111)),
            (K::Numpad9, AcceleratorKey::Numpad9, Some(2112)),
            (K::Pause, AcceleratorKey::Pause, Some(2080)),
            (K::CapsLock, AcceleratorKey::CapsLock, Some(2074)),
            (K::Clear, AcceleratorKey::Clear, None),
        ];
        for (code, expected, keycode) in pairs {
            let mapped = key_from_dioxus(code);
            assert_eq!(mapped, Some(expected));
            assert_eq!(mapped.and_then(ohos_keycode), keycode);
        }
        assert_eq!(key_from_dioxus(K::Num0), Some(AcceleratorKey::Digit0));
        assert_eq!(key_from_dioxus(K::A), Some(AcceleratorKey::A));
    }

    /// UT for numpad operator and modifier key mappings.
    /// # Brief: Shift/Control/Alt/NumLock/ScrollLock and numpad operators map to their OHOS keycodes.
    #[test]
    fn ut_key_from_dioxus_covers_numpad_and_modifier_keys() {
        use dioxus_html::KeyCode as K;
        let pairs: [(K, AcceleratorKey, i32); 10] = [
            (K::Shift, AcceleratorKey::Shift, 2047),
            (K::Ctrl, AcceleratorKey::Control, 2072),
            (K::Alt, AcceleratorKey::Alt, 2045),
            (K::NumLock, AcceleratorKey::NumLock, 2102),
            (K::ScrollLock, AcceleratorKey::ScrollLock, 2075),
            (K::Multiply, AcceleratorKey::NumpadMultiply, 2114),
            (K::Add, AcceleratorKey::NumpadAdd, 2116),
            (K::DecimalPoint, AcceleratorKey::NumpadDecimal, 2117),
            (K::Divide, AcceleratorKey::NumpadDivide, 2113),
            (K::Subtract, AcceleratorKey::NumpadSubtract, 2115),
        ];
        for (code, expected, keycode) in pairs {
            let mapped = key_from_dioxus(code);
            assert_eq!(mapped, Some(expected), "{code:?}");
            assert_eq!(mapped.and_then(ohos_keycode), Some(keycode), "{code:?}");
        }
    }

    /// UT for the numpad subtract mapping.
    /// # Brief: Subtract maps to NumpadSubtract (2115), never to Minus (2057).
    #[test]
    fn ut_subtract_is_not_minus() {
        let mapped = key_from_dioxus(dioxus_html::KeyCode::Subtract);
        assert_eq!(mapped, Some(AcceleratorKey::NumpadSubtract));
        assert_ne!(mapped, Some(AcceleratorKey::Minus));
        assert_eq!(mapped.and_then(ohos_keycode), Some(2115));
        assert_eq!(ohos_keycode(AcceleratorKey::Minus), Some(2057));
    }

    /// UT for rejecting empty shortcut segments such as `ctrl++`.
    /// # Brief: HotKey parsing returns the accelerator error instead of accepting a doubled plus.
    #[test]
    fn ut_hotkey_rejects_empty_segment_ctrl_plus_plus() {
        assert_eq!(
            HotKey::from_str("ctrl++").unwrap_err().to_string(),
            "empty modifier segment"
        );
    }

    /// UT for `release_entry_with_rollback` success path.
    /// # Brief: a successful unregister removes the entry and does not restore.
    #[test]
    fn ut_release_entry_with_rollback_success() {
        let mut entries = HashMap::from([(
            1u32,
            PendingMonitor {
                monitor: Some(10u32),
                spec: "spec",
            },
        )]);
        let mut restored = 0;
        let result = release_entry_with_rollback(
            &mut entries,
            1,
            |monitor| {
                assert_eq!(monitor, 10);
                Ok::<(), &'static str>(())
            },
            |_, _| {
                restored += 1;
                Ok::<u32, &'static str>(99)
            },
            |err| HotkeyError::Backend {
                code: None,
                message: err.to_string(),
            },
        );
        assert_eq!(result, Ok(()));
        assert!(entries.is_empty());
        assert_eq!(restored, 0);
    }

    /// UT for `release_entry_with_rollback` when unregister fails and restore succeeds.
    /// # Brief: the entry is restored with the fresh monitor and the mapped error is returned.
    #[test]
    fn ut_release_entry_rollback_restores_monitor() {
        let mut entries = HashMap::from([(
            1u32,
            PendingMonitor {
                monitor: Some(10u32),
                spec: "spec",
            },
        )]);
        let result = release_entry_with_rollback(
            &mut entries,
            1,
            |_| Err::<(), &'static str>("unregister failed"),
            |id, spec| {
                assert_eq!(id, 1);
                assert_eq!(*spec, "spec");
                Ok::<u32, &'static str>(20)
            },
            |err| HotkeyError::Backend {
                code: Some(7),
                message: err.to_string(),
            },
        );
        assert_eq!(
            result,
            Err(HotkeyError::Backend {
                code: Some(7),
                message: "unregister failed".to_string(),
            })
        );
        let entry = entries.get(&1).expect("entry should be restored");
        assert_eq!(entry.monitor, Some(20));
        assert_eq!(entry.spec, "spec");
    }

    /// UT for `release_entry_with_rollback` when both unregister and restore fail.
    /// # Brief: a retryable `None` entry with the original spec is kept and the mapped error returned.
    #[test]
    fn ut_release_entry_rollback_failure_keeps_retryable_none() {
        let mut entries = HashMap::from([(
            1u32,
            PendingMonitor {
                monitor: Some(10u32),
                spec: "spec",
            },
        )]);
        let result = release_entry_with_rollback(
            &mut entries,
            1,
            |_| Err::<(), &'static str>("unregister failed"),
            |_, _| Err::<u32, &'static str>("restore failed"),
            |err| HotkeyError::Backend {
                code: None,
                message: err.to_string(),
            },
        );
        assert_eq!(
            result,
            Err(HotkeyError::Backend {
                code: None,
                message: "unregister failed".to_string(),
            })
        );
        let entry = entries.get(&1).expect("entry should be kept");
        assert_eq!(entry.monitor, None);
        assert_eq!(entry.spec, "spec");
    }

    /// UT for `release_entry_with_rollback` with a retryable `None` entry.
    /// # Brief: a `None` monitor is restored first, then unregistered successfully.
    #[test]
    fn ut_release_entry_none_monitor_restores_and_releases() {
        let mut entries = HashMap::from([(
            1u32,
            PendingMonitor {
                monitor: None::<u32>,
                spec: "spec",
            },
        )]);
        let mut unregistered = None;
        let result = release_entry_with_rollback(
            &mut entries,
            1,
            |monitor| {
                unregistered = Some(monitor);
                Ok::<(), &'static str>(())
            },
            |id, spec| {
                assert_eq!(id, 1);
                assert_eq!(*spec, "spec");
                Ok::<u32, &'static str>(30)
            },
            |err| HotkeyError::Backend {
                code: None,
                message: err.to_string(),
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(unregistered, Some(30));
        assert!(entries.is_empty());
    }

    /// UT for `release_entry_with_rollback` when restoring a `None` entry fails.
    /// # Brief: restore failure returns a Backend error and keeps the `None` entry and spec.
    #[test]
    fn ut_release_entry_none_monitor_restore_failure() {
        let mut entries = HashMap::from([(
            1u32,
            PendingMonitor {
                monitor: None::<u32>,
                spec: "spec",
            },
        )]);
        let mut unregister_called = false;
        let result = release_entry_with_rollback(
            &mut entries,
            1,
            |_| {
                unregister_called = true;
                Ok::<(), &'static str>(())
            },
            |_, _| Err::<u32, &'static str>("restore failed"),
            |err| HotkeyError::Backend {
                code: None,
                message: err.to_string(),
            },
        );
        let err = result.expect_err("restore failure should return an error");
        let message = err.to_string();
        assert!(
            message.contains("failed to restore"),
            "unexpected: {message}"
        );
        assert!(message.contains("restore failed"), "unexpected: {message}");
        assert!(!unregister_called);
        let entry = entries.get(&1).expect("entry should be kept");
        assert_eq!(entry.monitor, None);
        assert_eq!(entry.spec, "spec");
    }

    /// UT for `release_entry_with_rollback` with an unknown id.
    /// # Brief: an unknown id returns `NotRegistered` without calling restore or unregister.
    #[test]
    fn ut_release_entry_unknown_id_not_registered() {
        let mut entries: HashMap<u32, PendingMonitor<u32, &str>> = HashMap::new();
        let result = release_entry_with_rollback(
            &mut entries,
            9,
            |_monitor: u32| -> Result<(), &'static str> {
                panic!("unregister must not be called for unknown ids");
            },
            |_id, _spec| -> Result<u32, &'static str> {
                panic!("restore must not be called for unknown ids");
            },
            |err: &'static str| HotkeyError::Backend {
                code: None,
                message: err.to_string(),
            },
        );
        assert_eq!(result, Err(HotkeyError::NotRegistered(9)));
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

    /// UT for the non-OHOS `IntoAccelerator for &str` invalid string behaviour.
    /// # Brief: an invalid hotkey string degrades to the `Unidentified` sentinel without panicking,
    /// while a valid chord parses to its key and modifiers.
    #[cfg(all(
        not(target_env = "ohos"),
        any(
            target_os = "windows",
            target_os = "macos",
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )
    ))]
    #[test]
    fn ut_invalid_hotkey_string_uses_unidentified() {
        use super::IntoAccelerator;
        use super::{Code, HotKey};
        use global_hotkey::hotkey::Modifiers;

        let invalid = "NotAKey".accelerator();
        assert_eq!(invalid.key, Code::Unidentified);
        assert_eq!(invalid, HotKey::new(None, Code::Unidentified));

        let empty = "".accelerator();
        assert_eq!(empty, HotKey::new(None, Code::Unidentified));

        let valid = "Ctrl+Shift+A".accelerator();
        assert_eq!(valid.key, Code::KeyA);
        assert!(valid.mods.contains(Modifiers::CONTROL));
        assert!(valid.mods.contains(Modifiers::SHIFT));
        assert!(!valid.mods.contains(Modifiers::ALT));
    }

    /// Source assertion for the non-OHOS `IntoAccelerator for &str` implementation.
    /// # Brief: the non-OHOS impl matches `HotKey::from_str` with a tracing warning and
    /// `Unidentified` fallback, and never calls `.unwrap()`.
    #[test]
    fn ut_non_ohos_into_accelerator_no_unwrap() {
        let production = include_str!("shortcut.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production
            .find("#[cfg(not(target_env = \"ohos\"))]\nimpl IntoAccelerator for &str {")
            .expect("non-OHOS IntoAccelerator for &str present");
        let end = production[start..]
            .find("pub trait IntoModifiersState")
            .map(|offset| start + offset)
            .expect("IntoModifiersState follows the impl");
        let body = &production[start..end];
        assert!(body.contains("HotKey::from_str(self)"), "body: {body}");
        assert!(body.contains("tracing::warn!"), "body: {body}");
        assert!(
            body.contains("HotKey::new(None, Code::Unidentified)"),
            "body: {body}"
        );
        assert!(!body.contains(".unwrap()"), "body: {body}");
        assert!(!body.contains(".expect("), "body: {body}");
    }

    /// Source assertion for the OHOS shortcut model's pressed-only semantics.
    /// # Brief: production keeps `supports_key_release` returning false and documents that the
    /// runtime backend emits `Pressed` only and never synthesizes `Released`.
    #[test]
    fn ut_ohos_shortcut_pressed_only_source_guard() {
        let production = include_str!("shortcut.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let compact: String = production
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '/')
            .collect();
        assert!(
            compact.contains("pubfnsupports_key_release()->bool{false}"),
            "supports_key_release must return false"
        );
        let state_start = production
            .find("/// State of a hotkey event.")
            .expect("HotKeyState docs present");
        let state_end = production[state_start..]
            .find("pub enum HotKeyState")
            .map(|offset| state_start + offset)
            .expect("HotKeyState enum follows docs");
        let state_docs: String = production[state_start..state_end]
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '/')
            .collect();
        assert!(
            state_docs.contains("emits[`HotKeyState::Pressed`]onlyandneversynthesizes[`HotKeyState::Released`]"),
            "HotKeyState docs: {state_docs}"
        );
    }

    /// Source assertion for mobile_shortcut allow hygiene.
    /// # Brief: mobile_shortcut.rs replaces module-level `allow(unused)` with a cfg_attr scoped
    /// to non-mobile targets and documents that the stubs are mobile-only.
    #[test]
    fn ut_mobile_shortcut_allow_cfg_source() {
        let production = include_str!("mobile_shortcut.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("#![allow(unused)]"));
        assert!(!production.contains("#[allow(unused)]"));
        assert!(
            production.contains(
                "#![cfg_attr(not(any(target_os = \"ios\", target_os = \"android\")), allow(dead_code))]"
            ),
            "mobile_shortcut allow must be the scoped cfg_attr"
        );
        assert!(
            production.contains("Mobile-only") && production.contains("iOS or Android"),
            "mobile_shortcut must document that it is mobile-only"
        );
    }

    /// UT for the OHOS HotKey repeat flag.
    /// # Brief: repeat defaults to false and `with_repeat` round-trips both values.
    #[test]
    fn ut_hotkey_repeat_defaults_false_and_roundtrips() {
        let parsed = HotKey::from_str("ctrl+a").unwrap();
        assert!(!parsed.repeat());
        let built = HotKey::new(None, AcceleratorKey::A);
        assert!(!built.repeat());
        let invalid = HotKey::invalid("bad");
        assert!(!invalid.repeat());
        let repeated = parsed.with_repeat(true);
        assert!(repeated.repeat());
        assert!(repeated.validate().is_ok());
        assert!(!repeated.with_repeat(false).repeat());
    }

    /// UT for HotkeySpec repeat passthrough.
    /// # Brief: HotkeySpecData carries the HotKey repeat flag into the InputKit spec data.
    #[test]
    fn ut_hotkey_spec_repeat_passthrough() {
        use crate::accelerator::HotkeySpecData;
        let hotkey = HotKey::from_str("ctrl+shift+s").unwrap().with_repeat(true);
        let accelerator = hotkey.accelerator().expect("valid accelerator");
        let data = HotkeySpecData::from_accelerator_with_repeat(&accelerator, hotkey.repeat())
            .expect("mapped key");
        assert!(data.repeat);
        assert_eq!(data.repeat, hotkey.repeat());
        assert_eq!(data.final_key, 2035);
        let default = HotKey::from_str("ctrl+shift+s").unwrap();
        let accelerator = default.accelerator().expect("valid accelerator");
        let data = HotkeySpecData::from_accelerator_with_repeat(&accelerator, default.repeat())
            .expect("mapped key");
        assert!(!data.repeat);
    }

    /// UT for dispatching a manually constructed Released event.
    /// # Brief: the installed handler receives the Released state with the dispatched id.
    #[test]
    fn ut_released_event_dispatch_reaches_handler() {
        let received: Arc<Mutex<Vec<(u32, HotKeyState)>>> = Arc::new(Mutex::new(Vec::new()));
        let captured = received.clone();
        GlobalHotKeyEvent::set_event_handler(Some(Box::new(move |event| {
            captured
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((event.id, event.state));
        })));
        GlobalHotKeyEvent::dispatch(GlobalHotKeyEvent {
            id: 42,
            state: HotKeyState::Released,
        });
        GlobalHotKeyEvent::set_event_handler(None);
        let received = received.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(received.as_slice(), &[(42, HotKeyState::Released)]);
    }

    /// UT for the key release capability query.
    /// # Brief: OHOS InputKit only reports presses, so `supports_key_release` is false.
    #[test]
    fn ut_supports_key_release_is_false() {
        assert!(!super::ohos_model::supports_key_release());
    }

    /// UT for preserving parse errors in invalid HotKey carriers.
    /// # Brief: invalid shortcut strings keep the accelerator parse message and report id 0.
    #[test]
    fn ut_from_str_invalid_carrier_keeps_parse_error() {
        let bad_key = super::ohos_model::parse_or_invalid("ctrl+notakey");
        assert_eq!(bad_key.id(), 0);
        assert_eq!(
            bad_key.validate(),
            Err(HotkeyError::HotKeyParseError(
                "unsupported key 'notakey'".to_string()
            ))
        );
        assert_eq!(
            bad_key.validate().unwrap_err().to_string(),
            "unsupported key 'notakey'"
        );

        let too_many = super::ohos_model::parse_or_invalid("ctrl+shift+alt+a");
        assert_eq!(too_many.id(), 0);
        assert_eq!(
            too_many.validate(),
            Err(HotkeyError::HotKeyParseError(
                "shortcut supports at most 2 modifiers".to_string()
            ))
        );
        assert_eq!(
            too_many.validate().unwrap_err().to_string(),
            "shortcut supports at most 2 modifiers"
        );

        let valid = super::ohos_model::parse_or_invalid("ctrl+a");
        assert_ne!(valid.id(), 0);
        assert!(valid.validate().is_ok());
    }

    /// UT for the OHOS global hotkey manager constructor.
    /// # Brief: constructing the OHOS manager is infallible and requires no error handling.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_global_hotkey_manager_new_is_infallible() {
        let manager = super::GlobalHotKeyManager::new();
        assert!(!manager.contains(0));
    }

    /// UT for `HotKey::try_id` and the 0 sentinel.
    /// # Brief: valid hotkeys expose a non-zero id; Clear, invalid carriers, zero modifiers and three modifiers return None/0.
    #[test]
    fn ut_hotkey_try_id_and_sentinel() {
        assert_eq!(INVALID_HOTKEY_ID, 0);
        let valid = HotKey::from_str("ctrl+a").unwrap();
        let valid_id = valid.try_id().expect("valid hotkey has an id");
        assert_ne!(valid_id, INVALID_HOTKEY_ID);
        assert_eq!(valid.id(), valid_id);

        let clear = HotKey::from_str("ctrl+clear").unwrap();
        assert_eq!(clear.try_id(), None);
        assert_eq!(clear.id(), INVALID_HOTKEY_ID);

        let invalid = parse_or_invalid("ctrl+notakey");
        assert_eq!(invalid.try_id(), None);
        assert_eq!(invalid.id(), INVALID_HOTKEY_ID);
        assert_eq!(
            invalid.validate(),
            Err(HotkeyError::HotKeyParseError(
                "unsupported key 'notakey'".to_string()
            ))
        );

        let no_modifiers = HotKey::new(None, AcceleratorKey::A);
        assert_eq!(no_modifiers.try_id(), None);
        assert_eq!(no_modifiers.id(), INVALID_HOTKEY_ID);
        let no_modifiers_error = no_modifiers.validate().unwrap_err().to_string();
        assert!(
            no_modifiers_error.contains("shortcut requires at least 1 modifier"),
            "unexpected: {no_modifiers_error}"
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
        assert_eq!(three_modifiers.try_id(), None);
        assert_eq!(three_modifiers.id(), INVALID_HOTKEY_ID);
        let three_modifiers_error = three_modifiers.validate().unwrap_err().to_string();
        assert!(
            three_modifiers_error.contains("shortcut supports at most 2 modifiers"),
            "unexpected: {three_modifiers_error}"
        );
    }

    /// UT for `validated_shortcut_id`.
    /// # Brief: valid chords return their id; Clear returns Unsupported mentioning Clear/2108; invalid carriers keep HotKeyParseError.
    #[test]
    fn ut_validated_shortcut_id_rejects_invalid() {
        let valid = HotKey::from_str("ctrl+shift+a").unwrap();
        let id = validated_shortcut_id(&valid).expect("valid shortcut id");
        assert_ne!(id, INVALID_HOTKEY_ID);
        assert_eq!(id, valid.id());

        let clear = HotKey::from_str("ctrl+clear").unwrap();
        match validated_shortcut_id(&clear) {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
                assert!(message.contains("2108"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }

        let invalid = parse_or_invalid("ctrl+notakey");
        match validated_shortcut_id(&invalid) {
            Err(HotkeyError::HotKeyParseError(message)) => {
                assert!(
                    message.contains("unsupported key 'notakey'"),
                    "unexpected: {message}"
                );
            }
            other => panic!("expected HotKeyParseError, got {other:?}"),
        }
    }

    /// UT for rejecting invalid hotkeys before backend registration.
    /// # Brief: Clear is rejected with Unsupported and never reaches the backend or table.
    #[test]
    fn ut_hotkey_table_register_rejects_invalid_without_backend_call() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let clear = HotKey::from_str("ctrl+clear").unwrap();
        match table.register(clear) {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
        assert!(!table.contains(INVALID_HOTKEY_ID));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(state.registered.is_empty());
    }

    /// UT for rejecting invalid hotkeys in `unregister_hotkey`.
    /// # Brief: Clear returns Unsupported without a release call and keeps valid entries active.
    #[test]
    fn ut_hotkey_table_unregister_hotkey_rejects_invalid() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let valid = HotKey::from_str("ctrl+a").unwrap();
        assert!(table.register(valid.clone()).is_ok());
        let clear = HotKey::from_str("ctrl+clear").unwrap();
        match table.unregister_hotkey(&clear) {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
        assert!(table.contains(valid.id()));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(state.released.is_empty());
    }

    /// UT for `unregister_all_hotkeys` continuing past an invalid hotkey.
    /// # Brief: Clear returns Unsupported while valid hotkeys before and after it are released and removed.
    #[test]
    fn ut_unregister_all_hotkeys_continues_past_invalid() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let first = HotKey::from_str("ctrl+a").unwrap();
        let second = HotKey::from_str("ctrl+b").unwrap();
        assert!(table.register(first.clone()).is_ok());
        assert!(table.register(second.clone()).is_ok());
        let clear = HotKey::from_str("ctrl+clear").unwrap();
        let result = unregister_all_hotkeys(&mut table, &[first.clone(), clear, second.clone()]);
        match result {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
        assert!(!table.contains(first.id()));
        assert!(!table.contains(second.id()));
        assert!(!table.contains(INVALID_HOTKEY_ID));
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(state.released.len(), 2);
        assert!(state.released.contains(&first.id()));
        assert!(state.released.contains(&second.id()));
    }

    /// UT for `unregister_all_hotkeys` first-error ordering.
    /// # Brief: the first error in input order is returned even when later entries also fail.
    #[test]
    fn ut_unregister_all_hotkeys_returns_first_error_in_input_order() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let unregistered = HotKey::from_str("ctrl+a").unwrap();
        let clear = HotKey::from_str("ctrl+clear").unwrap();
        let result = unregister_all_hotkeys(&mut table, &[unregistered.clone(), clear.clone()]);
        assert_eq!(result, Err(HotkeyError::NotRegistered(unregistered.id())));

        let invalid = parse_or_invalid("ctrl+notakey");
        let result = unregister_all_hotkeys(&mut table, &[clear, invalid]);
        match result {
            Err(HotkeyError::Unsupported(message)) => {
                assert!(message.contains("Clear"), "unexpected: {message}");
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(state.released.is_empty());
    }

    /// UT for successful `unregister_hotkey` and `unregister_all_hotkeys` paths.
    /// # Brief: valid registered hotkeys are released and removed; an all-valid list returns Ok.
    #[test]
    fn ut_hotkey_table_unregister_hotkey_and_all_success() {
        let (backend, state) = MockBackend::new();
        let mut table = HotkeyTable::new(backend);
        let first = HotKey::from_str("ctrl+a").unwrap();
        let second = HotKey::from_str("ctrl+b").unwrap();
        assert!(table.register(first.clone()).is_ok());
        assert!(table.register(second.clone()).is_ok());

        assert!(table.unregister_hotkey(&first).is_ok());
        assert!(!table.contains(first.id()));
        assert!(table.contains(second.id()));

        assert_eq!(
            unregister_all_hotkeys(&mut table, std::slice::from_ref(&second)),
            Ok(())
        );
        assert!(!table.contains(second.id()));
        assert_eq!(unregister_all_hotkeys(&mut table, &[]), Ok(()));

        let state = state.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(state.released, vec![first.id(), second.id()]);
        assert!(state.active.is_empty());
    }

    /// UT for ShortcutRegistry validation order and manager unregister_all wiring.
    /// # Brief: OHOS add_shortcut validates before the shortcuts lookup and removes the later validate call; manager unregister_all delegates to unregister_all_hotkeys without mapping ids.
    #[test]
    fn ut_shortcut_registry_validates_before_id_lookup_source() {
        let source = include_str!("shortcut.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("production slice");
        let add_start = production
            .find("pub(crate) fn add_shortcut(")
            .expect("add_shortcut present");
        let add_end = production
            .find("pub(crate) fn remove_shortcut(")
            .expect("remove_shortcut present");
        let add = &production[add_start..add_end];
        let validate_pos = add
            .find("validated_shortcut_id(&hotkey)")
            .expect("add_shortcut validates via validated_shortcut_id");
        let lookup_pos = add
            .find("shortcuts.get_mut(&accelerator_id)")
            .expect("add_shortcut looks up shortcuts");
        assert!(
            validate_pos < lookup_pos,
            "validated_shortcut_id must run before the shortcuts lookup"
        );
        assert!(
            !add.contains(".validate()"),
            "add_shortcut should validate only via validated_shortcut_id"
        );
        assert!(
            add.contains("#[cfg(target_env = \"ohos\")]"),
            "OHOS branch guard missing"
        );

        let unregister_start = production
            .find("pub fn unregister_all(&self, hotkeys: &[HotKey])")
            .expect("manager unregister_all present");
        let unregister_end = production
            .find("pub(crate) fn contains(&self, id: u32)")
            .expect("manager contains present");
        let unregister_all = &production[unregister_start..unregister_end];
        assert!(
            unregister_all.contains("unregister_all_hotkeys(&mut table, hotkeys)"),
            "manager unregister_all must delegate to unregister_all_hotkeys"
        );
        assert!(
            !unregister_all.contains("map(HotKey::id)"),
            "manager unregister_all must not map ids before validation"
        );
    }

    /// UT for `parse_or_invalid` deferred validation.
    /// # Brief: parse failures stay as invalid carriers that validate with the parse error; valid strings validate cleanly; helper is crate-private with documented deferred validation.
    #[test]
    fn ut_parse_or_invalid_defers_validation() {
        let bad = parse_or_invalid("ctrl+notakey");
        let message = bad.validate().unwrap_err().to_string();
        assert!(message.contains("unsupported key"), "unexpected: {message}");
        assert_eq!(bad.try_id(), None);
        assert_eq!(bad.id(), 0);

        let good = parse_or_invalid("ctrl+a");
        assert_eq!(good.validate(), Ok(()));

        let source = include_str!("shortcut.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("production slice");
        let fn_start = production
            .find("pub(crate) fn parse_or_invalid(input: &str) -> HotKey")
            .expect("crate-private parse_or_invalid present");
        assert!(!production.contains("pub fn parse_or_invalid("));
        let lines: Vec<&str> = production[..fn_start].trim_end().lines().collect();
        let mut doc_start = lines.len();
        while doc_start > 0 && lines[doc_start - 1].trim_start().starts_with("///") {
            doc_start -= 1;
        }
        let doc = lines[doc_start..].join("\n");
        assert!(doc.contains("validate()"), "doc: {doc}");
        assert!(doc.contains("HotKeyParseError"), "doc: {doc}");
    }

    /// Source assertion for allow hygiene in shortcut.rs.
    /// # Brief: only the documented ohos_model host-test cfg_attr allow(dead_code) remains; ShortcutInner has no allow.
    #[test]
    fn ut_no_unjustified_allow_in_p2_scope_source() {
        let production = include_str!("shortcut.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("#[allow(unused)]"));
        let mut allowed = 0;
        for (index, _) in production.match_indices("allow(dead_code)") {
            let header = &production[index.saturating_sub(260)..index];
            assert!(
                header.contains("#[cfg_attr(not(target_env = \"ohos\"), "),
                "unexpected allow(dead_code): {header}"
            );
            assert!(
                header.contains("runtime-only"),
                "ohos_model allow must stay documented: {header}"
            );
            allowed += 1;
        }
        assert_eq!(
            allowed, 1,
            "only the documented ohos_model allow should remain"
        );
        let inner_start = production.find("struct ShortcutInner").unwrap();
        let inner_header = &production[inner_start.saturating_sub(120)..inner_start];
        assert!(
            !inner_header.contains("allow("),
            "ShortcutInner: {inner_header}"
        );
    }
}
