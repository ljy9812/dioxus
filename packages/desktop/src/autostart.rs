//! OHOS autostart settings.
//!
//! OHOS does not let ordinary apps toggle autostart programmatically. `enable`
//! and `disable` open the system "App Startup Management" settings page so the
//! user can make the change (they do not report that the state changed);
//! `is_enabled` reports the current state (always `false` below API 21).
//! Callers can query [`supports_programmatic_toggle`] to detect this platform
//! limitation before offering a direct toggle.

#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_autostart::{AutostartClient, AutostartExt};

#[cfg(target_env = "ohos")]
fn client() -> anyhow::Result<AutostartClient> {
    let app = crate::launch::ohos_app()
        .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
    app.autostart()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Reports whether the platform supports toggling autostart programmatically.
///
/// Always `false` on OpenHarmony: ordinary apps can only open the system
/// "App Startup Management" settings page.
pub fn supports_programmatic_toggle() -> bool {
    false
}

/// Opens the system autostart settings page to enable autostart.
///
/// Opening the page does not mean the setting was changed; the user decides in
/// the system UI.
#[cfg(target_env = "ohos")]
pub async fn enable() -> anyhow::Result<()> {
    client()?
        .enable()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Opens the system autostart settings page to disable autostart.
///
/// Opening the page does not mean the setting was changed; the user decides in
/// the system UI.
#[cfg(target_env = "ohos")]
pub async fn disable() -> anyhow::Result<()> {
    client()?
        .disable()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Reports whether autostart is currently enabled (`false` below API 21).
#[cfg(target_env = "ohos")]
pub async fn is_enabled() -> anyhow::Result<bool> {
    client()?
        .is_enabled()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for the programmatic autostart toggle capability.
    /// # Brief: OHOS cannot toggle autostart programmatically, so the query returns false.
    #[test]
    fn ut_autostart_does_not_support_programmatic_toggle() {
        assert!(!supports_programmatic_toggle());
    }
}
