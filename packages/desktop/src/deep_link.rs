//! OHOS deep-link URIs and want parameters.
//!
//! Deep links are delivered for both startup and runtime:
//! - startup: the initial want URI and parameters are captured once by
//!   `capture_startup_event` before the root window exists and delivered
//!   through `take_pending_event` during `Init`;
//! - runtime: tao delivers `Event::Opened { urls }` when the ability receives
//!   a new want; `note_runtime_opened` deduplicates it against any pending
//!   startup event and `App::tick` pushes it into the event loop.
//!
//! `initial_uri` returns the cold-start `want.uri` (captured once and never
//! overwritten); `latest_uri` returns the most recent `want.uri` and is kept
//! for compatibility with polling callers. A normal launch without a deep
//! link normalizes to `None`.
//!
//! `take_initial_uri` and `take_want_parameters` consume the startup state
//! exactly once so the launch path can capture the startup event before the
//! root window is created.

#[cfg(any(target_env = "ohos", test))]
pub use crate::deep_link_model::{DeepLinkEvent, WantParameter};

#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_deep_link::{DeepLinkClient, DeepLinkExt};
#[cfg(any(target_env = "ohos", test))]
use std::sync::Mutex;

#[cfg(any(target_env = "ohos", test))]
static STARTUP_DEEP_LINK: Mutex<Option<DeepLinkEvent>> = Mutex::new(None);

#[cfg(target_env = "ohos")]
fn client() -> anyhow::Result<DeepLinkClient> {
    let app = crate::launch::ohos_app()
        .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
    app.deep_link()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Returns the cold-start deep-link URI, if any.
#[cfg(target_env = "ohos")]
pub async fn initial_uri() -> anyhow::Result<Option<String>> {
    client()?
        .get_initial_uri()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Returns the most recent deep-link URI, if any.
///
/// Kept for compatibility with polling callers: runtime deep links are also
/// pushed through tao `Event::Opened` and `App::tick`, while this function
/// returns the latest `want.uri` recorded by the ability.
#[cfg(target_env = "ohos")]
pub async fn latest_uri() -> anyhow::Result<Option<String>> {
    client()?
        .get_latest_uri()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Takes the cold-start deep-link URI, consuming it so it is returned only once.
#[cfg(target_env = "ohos")]
pub fn take_initial_uri() -> anyhow::Result<Option<String>> {
    client()?
        .take_initial_uri()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Takes the startup want parameters, consuming them so they are returned only once.
#[cfg(target_env = "ohos")]
pub fn take_want_parameters() -> anyhow::Result<Vec<WantParameter>> {
    Ok(client()?
        .take_want_parameters()
        .map_err(|error| anyhow::anyhow!(error.to_string()))?
        .into_iter()
        .map(WantParameter::from)
        .collect())
}

/// Captures the startup deep-link URI and want parameters before the root
/// window exists.
///
/// Returns the decoded `dioxus.args` result while storing any non-argument
/// deep-link data in [`STARTUP_DEEP_LINK`] for [`take_pending_event`].
#[cfg(target_env = "ohos")]
pub(crate) fn capture_startup_event() -> Result<Option<Vec<String>>, String> {
    let uri = match take_initial_uri() {
        Ok(uri) => uri,
        Err(err) => {
            tracing::warn!("failed to read the initial OHOS deep link URI: {err}");
            None
        }
    };
    let entries = match take_want_parameters() {
        Ok(entries) => entries,
        Err(err) => {
            tracing::warn!("failed to read OHOS want parameters: {err}");
            Vec::new()
        }
    };
    let (event, args) = crate::deep_link_model::deep_link_event_from_startup(uri, entries);
    if event.uri.is_some() || !event.parameters.is_empty() {
        *STARTUP_DEEP_LINK
            .lock()
            .unwrap_or_else(|err| err.into_inner()) = Some(event);
    }
    args
}

/// Takes the pending startup deep-link event, if one was captured.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn take_pending_event() -> Option<DeepLinkEvent> {
    STARTUP_DEEP_LINK
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .take()
}

/// Records a runtime deep-link event delivered by tao `Event::Opened`.
///
/// Returns `true` when the runtime event should be dispatched. When it equals
/// the pending startup event, the pending event is cleared and `false` is
/// returned to avoid duplicate delivery.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn note_runtime_opened(event: &DeepLinkEvent) -> bool {
    let mut pending = STARTUP_DEEP_LINK
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let (next, dispatch) = crate::deep_link_model::dedupe_runtime_event(pending.take(), event);
    *pending = next;
    dispatch
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serializes tests that mutate the process-wide pending deep-link state.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn event(uri: &str, parameters: Vec<WantParameter>) -> DeepLinkEvent {
        DeepLinkEvent {
            uri: Some(uri.to_string()),
            parameters,
        }
    }

    fn set_pending(event: Option<DeepLinkEvent>) {
        *STARTUP_DEEP_LINK
            .lock()
            .unwrap_or_else(|err| err.into_inner()) = event;
    }

    fn pending_event() -> Option<DeepLinkEvent> {
        STARTUP_DEEP_LINK
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    /// UT for `take_pending_event` consuming the startup event exactly once.
    /// # Brief: the first call returns the captured event and clears it.
    #[test]
    fn take_pending_event_returns_event_once() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let startup = event("app://startup", Vec::new());
        set_pending(Some(startup.clone()));
        assert_eq!(take_pending_event(), Some(startup));
        assert_eq!(take_pending_event(), None);
    }

    /// UT for `note_runtime_opened` deduplication against the pending startup event.
    /// # Brief: an equal runtime event clears the pending startup event and returns
    /// false; a different event keeps pending and returns true; no pending returns true.
    #[test]
    fn note_runtime_opened_dedupes_against_pending_startup_event() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let startup = event("app://startup", Vec::new());
        set_pending(Some(startup.clone()));
        assert!(!note_runtime_opened(&startup));
        assert_eq!(pending_event(), None);

        let different = event("app://runtime", Vec::new());
        set_pending(Some(startup.clone()));
        assert!(note_runtime_opened(&different));
        assert_eq!(pending_event(), Some(startup));

        set_pending(None);
        assert!(note_runtime_opened(&different));
        assert_eq!(pending_event(), None);
    }

    /// Source assertion that `note_runtime_opened` uses the shared dedupe helper.
    /// # Brief: deduplication goes through `dedupe_runtime_event` under the pending lock.
    #[test]
    fn note_runtime_opened_uses_dedupe_runtime_event_source() {
        let production = include_str!("deep_link.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production.find("fn note_runtime_opened").unwrap();
        let end = production[start..].find("\n}").unwrap() + start;
        let body = &production[start..end];
        assert!(body.contains("dedupe_runtime_event"));
        assert!(body.contains("STARTUP_DEEP_LINK"));
    }

    /// Source assertion that `capture_startup_event` consumes the startup URI and
    /// want parameters exactly once.
    /// # Brief: startup capture calls `take_initial_uri` and `take_want_parameters`.
    #[test]
    fn capture_startup_event_uses_take_initial_uri_and_take_want_parameters_source() {
        let production = include_str!("deep_link.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production.find("fn capture_startup_event").unwrap();
        let end = production[start..].find("fn take_pending_event").unwrap() + start;
        let body = &production[start..end];
        assert!(body.contains("take_initial_uri()"));
        assert!(body.contains("take_want_parameters()"));
    }
}
