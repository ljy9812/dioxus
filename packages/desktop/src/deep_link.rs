//! OHOS deep-link URIs.
//!
//! `initial_uri` returns the cold-start `want.uri` (captured once and never
//! overwritten); `latest_uri` returns the most recent `want.uri`. A normal
//! launch without a deep link normalizes to `None`.

use openharmony_ability_plugin_deep_link::{DeepLinkClient, DeepLinkExt};

fn client() -> anyhow::Result<DeepLinkClient> {
    let app = crate::launch::ohos_app()
        .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;
    app.deep_link()
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Returns the cold-start deep-link URI, if any.
pub async fn initial_uri() -> anyhow::Result<Option<String>> {
    client()?
        .get_initial_uri()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Returns the most recent deep-link URI, if any.
pub async fn latest_uri() -> anyhow::Result<Option<String>> {
    client()?
        .get_latest_uri()
        .await
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}
