//! OHOS deep-link URIs and startup want parameters.
//!
//! `initial_uri` returns the cold-start `want.uri` (captured once and never
//! overwritten); `latest_uri` returns the most recent `want.uri`. A normal
//! launch without a deep link normalizes to `None`.
//!
//! Deep links are startup-only on OHOS: there is no runtime push subscription
//! from the `plugin-deep-link` bridge into the event loop. Runtime links must
//! be polled with `latest_uri()`.
//!
//! `take_initial_uri` and `take_want_parameters` consume the startup state
//! exactly once so the launch path can capture the startup event before the
//! root window is created.

#[cfg(any(target_env = "ohos", test))]
pub use crate::deep_link_model::{DeepLinkEvent, WantParameter};

#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_deep_link::{DeepLinkClient, DeepLinkExt};
#[cfg(target_env = "ohos")]
use std::sync::Mutex;

#[cfg(target_env = "ohos")]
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
/// OHOS has no runtime push subscription from `plugin-deep-link`; callers
/// that want runtime deep links must poll this function.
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
#[cfg(target_env = "ohos")]
pub(crate) fn take_pending_event() -> Option<DeepLinkEvent> {
    STARTUP_DEEP_LINK
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .take()
}
