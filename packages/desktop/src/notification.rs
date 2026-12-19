//! System notifications on OpenHarmony.
//!
//! Built on the `ohos.notification` bridge plugin: the ArkTS counterpart
//! (`NotificationPlugin`) is registered in the generated EntryAbility and the
//! Rust `NotificationBridgePlugin` is registered by [`crate::launch`] before
//! the event loop starts. The payload rules mirror the bridge plugin's own
//! validation so bad input fails on the caller side with a clear error.

/// Maximum icon size accepted by the notification bridge (16 MiB).
const MAX_ICON_BYTES: usize = 16 * 1024 * 1024;

/// A notification request accepted by the OHOS notification bridge.
///
/// Build one with [`Notification::new`], optionally attach an icon, then
/// [`Notification::show`] it (on OHOS; awaiting it from a coroutine is the
/// normal way to post one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    /// Stable tag identifying this notification; also used to dismiss it.
    pub tag: String,
    /// Notification title.
    pub title: String,
    /// Notification body text.
    pub body: String,
    /// Optional small icon (PNG bytes, at most 16 MiB).
    pub icon: Option<Vec<u8>>,
}

impl Notification {
    /// Creates a notification with the required text fields.
    pub fn new(tag: impl Into<String>, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            title: title.into(),
            body: body.into(),
            icon: None,
        }
    }

    /// Attaches a small icon (PNG bytes). Rejected by [`Self::validate`] over
    /// 16 MiB.
    pub fn with_icon(mut self, icon: impl Into<Vec<u8>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Checks the fields against the notification bridge's contract.
    ///
    /// Returns a human readable reason when the payload would be rejected.
    pub fn validate(&self) -> Result<(), String> {
        if self.tag.trim().is_empty() || self.title.trim().is_empty() || self.body.trim().is_empty()
        {
            return Err("notification tag, title and body must not be empty".into());
        }
        if self
            .icon
            .as_ref()
            .is_some_and(|icon| icon.len() > MAX_ICON_BYTES)
        {
            return Err("notification icon exceeds 16 MiB".into());
        }
        Ok(())
    }
}

#[cfg(target_env = "ohos")]
pub use imp::*;

#[cfg(target_env = "ohos")]
mod imp {
    use super::{Notification, MAX_ICON_BYTES};
    use crate::util::{init_into_slot, RefreshableSlot};
    use openharmony_ability::OpenHarmonyApp;
    use openharmony_ability_plugin_notification::{NotificationClient, ShowNotificationRequest};
    use std::sync::Arc;

    static CLIENT: RefreshableSlot<Arc<NotificationClient>> = RefreshableSlot::new();

    /// Installs the notification bridge client. Called during OHOS launch
    /// setup, after the ability app exists and the plugin is registered.
    ///
    /// Repeated calls replace the previous client; a failed initialization
    /// leaves the slot empty.
    pub(crate) fn init(app: &OpenHarmonyApp) {
        if let Err(err) = init_into_slot(&CLIENT, NotificationClient::new(app).map(Arc::new)) {
            tracing::error!("failed to create the OHOS notification client: {err}");
        }
    }

    fn client() -> Result<Arc<NotificationClient>, String> {
        CLIENT
            .get_cloned()
            .ok_or_else(|| "the OHOS notification bridge is not initialized".to_string())
    }

    /// Describes a response URI produced by tapping a notification action.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct NotificationResponse {
        /// Whether the URI matched a notification published by this app.
        pub matched: bool,
        /// Tag of the notification that produced the URI.
        pub tag: String,
        /// Action id, empty for a plain notification tap.
        pub action: String,
    }

    impl Notification {
        /// Posts the notification and waits for the system acknowledgement.
        pub async fn show(&self) -> anyhow::Result<bool> {
            self.validate().map_err(anyhow::Error::msg)?;
            let mut request = ShowNotificationRequest::new(&self.tag, &self.title, &self.body);
            if let Some(icon) = &self.icon {
                debug_assert!(icon.len() <= MAX_ICON_BYTES);
                request = request.avatar(icon.clone());
            }
            Ok(client().map_err(anyhow::Error::msg)?.show(request).await?)
        }
    }

    /// Dismisses the notification with the given tag.
    pub async fn dismiss(tag: impl Into<String>) -> anyhow::Result<bool> {
        Ok(client()
            .map_err(anyhow::Error::msg)?
            .dismiss(tag.into())
            .await?)
    }

    /// Dismisses every notification posted by this app.
    pub async fn dismiss_all() -> anyhow::Result<bool> {
        Ok(client().map_err(anyhow::Error::msg)?.dismiss_all().await?)
    }

    /// Updates the app badge number.
    pub async fn set_badge(count: u32) -> anyhow::Result<bool> {
        Ok(client()
            .map_err(anyhow::Error::msg)?
            .set_badge(count)
            .await?)
    }

    /// Resolves a response URI (delivered through `onNewWant`) back to the
    /// notification tag and action that produced it.
    pub async fn parse_response(uri: impl Into<String>) -> anyhow::Result<NotificationResponse> {
        let response = client()
            .map_err(anyhow::Error::msg)?
            .parse_response(uri.into())
            .await?;
        Ok(NotificationResponse {
            matched: response.matched,
            tag: response.tag,
            action: response.action,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Notification;

    #[test]
    fn valid_payload_passes() {
        let notification = Notification::new("tag", "Title", "Body");
        assert_eq!(notification.validate(), Ok(()));
        assert_eq!(
            Notification::new("tag", "Title", "Body")
                .with_icon(vec![1, 2, 3])
                .validate(),
            Ok(())
        );
    }

    #[test]
    fn empty_text_fields_are_rejected() {
        for (tag, title, body) in [
            ("", "Title", "Body"),
            ("tag", "  ", "Body"),
            ("tag", "Title", ""),
        ] {
            let notification = Notification::new(tag, title, body);
            assert!(notification.validate().is_err(), "{notification:?}");
        }
    }

    #[test]
    fn oversized_icon_is_rejected() {
        let icon = vec![0u8; 16 * 1024 * 1024 + 1];
        let notification = Notification::new("tag", "Title", "Body").with_icon(icon);
        assert_eq!(
            notification.validate(),
            Err("notification icon exceeds 16 MiB".to_string())
        );
    }
}
