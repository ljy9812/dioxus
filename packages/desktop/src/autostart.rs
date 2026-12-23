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
        .map_err(|error| anyhow::Error::new(error).context("failed to create OHOS autostart client"))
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
        .map_err(|error| {
            anyhow::Error::new(error)
                .context("failed to open OHOS autostart settings to enable autostart")
        })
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
        .map_err(|error| {
            anyhow::Error::new(error)
                .context("failed to open OHOS autostart settings to disable autostart")
        })
}

/// Reports whether autostart is currently enabled (`false` below API 21).
#[cfg(target_env = "ohos")]
pub async fn is_enabled() -> anyhow::Result<bool> {
    client()?
        .is_enabled()
        .await
        .map_err(|error| anyhow::Error::new(error).context("failed to query OHOS autostart state"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for the programmatic autostart toggle capability.
    /// # Brief: OHOS cannot toggle autostart programmatically, so the query returns false and
    /// the module documents the API 21 boundary.
    #[test]
    fn ut_autostart_does_not_support_programmatic_toggle() {
        assert!(!supports_programmatic_toggle());
        let source = include_str!("autostart.rs");
        assert!(source.contains("API 21"), "module docs must mention API 21");
        assert!(
            source.contains("supports_programmatic_toggle"),
            "module docs must point callers at the capability query"
        );
    }

    /// Source assertion for autostart error context preservation.
    /// # Brief: all four OHOS error mappings wrap the underlying error with
    /// `anyhow::Error::new(error).context(...)` instead of flattening it with `anyhow!`.
    #[test]
    fn ut_autostart_error_context_source_guard() {
        let production = include_str!("autostart.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(
            !production.contains("anyhow!(error.to_string())"),
            "error causes must not be flattened to strings"
        );
        let count = production
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .matches("anyhow::Error::new(error).context(")
            .count();
        assert!(
            count >= 4,
            "expected at least four context mappings, found {count}"
        );
        for expected in [
            "failed to create OHOS autostart client",
            "failed to open OHOS autostart settings to enable autostart",
            "failed to open OHOS autostart settings to disable autostart",
            "failed to query OHOS autostart state",
        ] {
            assert!(
                production.contains(expected),
                "missing context message: {expected}"
            );
        }
    }
}
