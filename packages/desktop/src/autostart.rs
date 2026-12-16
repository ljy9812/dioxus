//! OHOS autostart settings.
//!
//! OHOS does not let ordinary apps toggle autostart programmatically. `enable`
//! and `disable` open the system "App Startup Management" settings page so the
//! user can make the change; `is_enabled` reports the current state (always
//! `false` below API 21).

use openharmony_ability_plugin_autostart::{AutostartClient, AutostartExt};

fn client() -> anyhow::Result<AutostartClient> {
    let app = crate::launch::ohos_app()
        .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
    app.autostart()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Opens the system autostart settings page to enable autostart.
pub async fn enable() -> anyhow::Result<()> {
    client()?
        .enable()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Opens the system autostart settings page to disable autostart.
pub async fn disable() -> anyhow::Result<()> {
    client()?
        .disable()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Reports whether autostart is currently enabled (`false` below API 21).
pub async fn is_enabled() -> anyhow::Result<bool> {
    client()?
        .is_enabled()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}
