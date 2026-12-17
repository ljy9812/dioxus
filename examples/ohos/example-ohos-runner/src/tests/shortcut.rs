//! Global shortcut tests.
//!
//! `shortcut.register` performs the real system registration (skipping when the
//! platform reports unsupported/conflict); `shortcut.manual` documents the
//! physical key-press check that cannot be automated.

use crate::harness::{TestFuture, TestOutcome};

/// Manual check reason shared with the manual test panel and notes.
pub const SHORTCUT_MANUAL_REASON: &str = "manual: press the registered system shortcut while focused and unfocused and verify the callback fires";

/// Returns the manual skip outcome carrying the expected check reason.
pub fn manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(SHORTCUT_MANUAL_REASON.to_string()) })
}

#[cfg(target_env = "ohos")]
pub fn register() -> TestFuture {
    Box::pin(async {
        use std::str::FromStr;

        use dioxus::mobile::{window, HotKey, ShortcutRegistryError};

        let hotkey = match HotKey::from_str("ctrl+shift+f12") {
            Ok(hotkey) => hotkey,
            Err(error) => return TestOutcome::Fail(format!("HotKey::from_str failed: {error}")),
        };

        match window().create_shortcut(hotkey, |_state| {}) {
            Ok(handle) => {
                handle.remove();
                TestOutcome::Pass
            }
            Err(
                error
                @ (ShortcutRegistryError::Unsupported(_) | ShortcutRegistryError::Conflict(_)),
            ) => TestOutcome::Skip(error.to_string()),
            Err(error) => TestOutcome::Fail(format!("create_shortcut failed: {error}")),
        }
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn register() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}
