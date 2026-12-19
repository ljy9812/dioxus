// The slot is used on OHOS production builds and host tests; other targets
// compile this module only for its structure and tests.
#![cfg_attr(not(test), allow(dead_code))]
//! Process-global refreshable slot shared by the native asset resolver tests.

use std::sync::RwLock;

/// A process-global slot that can be overwritten with a new value.
pub(crate) struct RefreshableSlot<T> {
    slot: RwLock<Option<T>>,
}

impl<T> RefreshableSlot<T> {
    /// Creates an empty slot.
    pub(crate) const fn new() -> Self {
        Self {
            slot: RwLock::new(None),
        }
    }

    /// Overwrites the slot with `value`, replacing any previous value.
    pub(crate) fn replace(&self, value: T) {
        let mut guard = self.slot.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(value);
    }

    /// Clears the slot.
    pub(crate) fn clear(&self) {
        let mut guard = self.slot.write().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }

    /// Runs `f` with a reference to the stored value, if present.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        let guard = self.slot.read().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map(f)
    }

    /// Clones the stored value, if present.
    pub(crate) fn get_cloned(&self) -> Option<T>
    where
        T: Clone,
    {
        self.with(|value| value.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// UT for refreshable slot replace/clear/get_cloned semantics.
    /// # Brief: overwrites replace the value, clear empties the slot.
    #[test]
    fn ut_refreshable_slot_replace_clear() {
        let slot: RefreshableSlot<u32> = RefreshableSlot::new();
        assert_eq!(slot.get_cloned(), None);
        slot.replace(1);
        assert_eq!(slot.get_cloned(), Some(1));
        slot.replace(2);
        assert_eq!(slot.get_cloned(), Some(2));
        slot.clear();
        assert_eq!(slot.get_cloned(), None);
        assert_eq!(slot.with(|value| *value), None);
    }

    /// UT for a non-Clone provider closure accessed through `with`.
    /// # Brief: a second provider replaces the first and `with` observes it.
    #[test]
    fn ut_refreshable_slot_non_clone_provider() {
        let calls = Arc::new(AtomicU32::new(0));
        let first_calls = calls.clone();
        let slot: RefreshableSlot<Box<dyn Fn() -> u32 + Send + Sync>> = RefreshableSlot::new();
        slot.replace(Box::new(move || {
            let call = first_calls.fetch_add(1, Ordering::SeqCst);
            call + 10
        }));
        assert_eq!(slot.with(|provider| provider()), Some(10));

        let second_calls = calls.clone();
        slot.replace(Box::new(move || {
            let call = second_calls.fetch_add(1, Ordering::SeqCst);
            call + 100
        }));
        assert_eq!(slot.with(|provider| provider()), Some(101));

        slot.clear();
        assert_eq!(slot.with(|provider| provider()), None);
    }
}
