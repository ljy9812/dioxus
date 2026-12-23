// The slot/helpers are used by OHOS production modules and host tests; on
// other targets only the helper structure and tests compile.
#![cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]
//! Process-global runtime helpers shared by the OHOS bootstrap and capability
//! modules: a refreshable slot for session handles and bridge plugin probing.

use std::sync::RwLock;

/// A process-global slot that can be overwritten with a new session value.
///
/// Unlike `OnceLock`, repeated runtime setup replaces the stored handle so
/// capability modules always observe the latest Ability session. Reads clone
/// cheap handles (or use [`RefreshableSlot::with`] for non-`Clone` values).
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

    /// Takes the stored value out of the slot, leaving it empty.
    pub(crate) fn take(&self) -> Option<T> {
        let mut guard = self.slot.write().unwrap_or_else(|e| e.into_inner());
        guard.take()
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

/// Result of probing whether a bridge plugin is registered on the Ability app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PluginProbe {
    /// The plugin is already registered and must be skipped.
    Registered,
    /// The plugin is not registered yet and should be registered.
    Unregistered,
    /// Probing failed; the error was logged and registration must be skipped.
    ProbeFailed,
}

/// Stores the result of initializing a process-global session handle.
///
/// A successful initialization replaces the slot value; a failed
/// initialization clears the slot so stale handles are never retained.
pub(crate) fn init_into_slot<T, E>(
    slot: &RefreshableSlot<T>,
    result: Result<T, E>,
) -> Result<(), E> {
    match result {
        Ok(value) => {
            slot.replace(value);
            Ok(())
        }
        Err(err) => {
            slot.clear();
            Err(err)
        }
    }
}

/// Classifies the result of a bridge plugin registration probe.
pub(crate) fn classify_plugin_probe<T, E>(result: Result<Option<T>, E>) -> PluginProbe
where
    E: std::fmt::Display,
{
    match result {
        Ok(Some(_)) => PluginProbe::Registered,
        Ok(None) => PluginProbe::Unregistered,
        Err(_) => PluginProbe::ProbeFailed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// UT for the refreshable slot replace/clear/with/get_cloned behavior.
    /// # Brief: replace overwrites, clear empties, with reads, get_cloned clones.
    #[test]
    fn ut_refreshable_slot_replace_clear_and_read() {
        let slot: RefreshableSlot<String> = RefreshableSlot::new();
        assert_eq!(slot.with(|value| value.len()), None);
        assert_eq!(slot.get_cloned(), None);

        slot.replace("first".to_string());
        assert_eq!(slot.get_cloned().as_deref(), Some("first"));

        slot.replace("second".to_string());
        assert_eq!(
            slot.with(|value| value.as_str().to_owned()),
            Some("second".to_string())
        );

        slot.clear();
        assert_eq!(slot.get_cloned(), None);
    }

    /// UT for a non-Clone value accessed through `with`.
    /// # Brief: overwriting a boxed closure works and `with` observes the latest.
    #[test]
    fn ut_refreshable_slot_non_clone_value() {
        let slot: RefreshableSlot<Box<dyn Fn() -> i32 + Send + Sync>> = RefreshableSlot::new();
        slot.replace(Box::new(|| 1));
        assert_eq!(slot.with(|provider| provider()), Some(1));

        slot.replace(Box::new(|| 2));
        assert_eq!(slot.with(|provider| provider()), Some(2));
    }

    /// UT for init state transitions on a refreshable slot.
    /// # Brief: success replaces the handle, failure clears it, and reads after clear are None.
    #[test]
    fn ut_init_into_slot_replaces_on_success_and_clears_on_failure() {
        let slot: RefreshableSlot<Arc<str>> = RefreshableSlot::new();
        assert_eq!(slot.get_cloned(), None);

        let first: Result<Arc<str>, &str> = Ok(Arc::from("first"));
        assert_eq!(init_into_slot(&slot, first), Ok(()));
        assert_eq!(slot.get_cloned().as_deref(), Some("first"));

        let second: Result<Arc<str>, &str> = Ok(Arc::from("second"));
        assert_eq!(init_into_slot(&slot, second), Ok(()));
        assert_eq!(slot.get_cloned().as_deref(), Some("second"));

        let failed: Result<Arc<str>, &str> = Err("init failed");
        assert_eq!(init_into_slot(&slot, failed), Err("init failed"));
        assert_eq!(slot.get_cloned(), None);
        assert_eq!(slot.with(|value| value.len()), None);

        slot.replace(Arc::from("taken"));
        assert_eq!(slot.take().as_deref(), Some("taken"));
        assert_eq!(slot.take(), None);
    }

    /// UT for plugin probe classification.
    /// # Brief: Ok(Some) is Registered, Ok(None) is Unregistered, Err is ProbeFailed.
    #[test]
    fn ut_classify_plugin_probe_all_cases() {
        let registered: Result<Option<u32>, &str> = Ok(Some(7));
        let unregistered: Result<Option<u32>, &str> = Ok(None);
        let failed: Result<Option<u32>, &str> = Err("boom");
        assert_eq!(classify_plugin_probe(registered), PluginProbe::Registered);
        assert_eq!(
            classify_plugin_probe(unregistered),
            PluginProbe::Unregistered
        );
        assert_eq!(classify_plugin_probe(failed), PluginProbe::ProbeFailed);
    }

    /// Source assertion for the util.rs module-level allow and OHOS rationale comment.
    /// # Brief: the cfg_attr is scoped to non-test non-OHOS targets and the comment explains
    /// that the helpers are used by OHOS production modules and host tests.
    #[test]
    fn ut_util_ohos_allow_doc_source() {
        let production = include_str!("util.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(
            production
                .contains("#![cfg_attr(not(any(test, target_env = \"ohos\")), allow(dead_code))]"),
            "util.rs must keep the scoped module-level cfg_attr allow"
        );
        assert!(production.contains("OHOS"), "rationale must mention OHOS");
        assert!(
            production.contains("host tests"),
            "rationale must mention host tests"
        );
        assert!(!production.contains("#![allow(unused)]"));
        assert!(!production.contains("#[allow(dead_code)]"));
    }
}
