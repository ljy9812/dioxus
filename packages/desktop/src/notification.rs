//! System notifications on OpenHarmony.
//!
//! Built on the `ohos.notification` bridge plugin: the ArkTS counterpart
//! (`NotificationPlugin`) is registered in the generated EntryAbility and the
//! Rust `NotificationBridgePlugin` is registered by [`crate::launch`] before
//! the event loop starts. The payload rules mirror the bridge plugin's own
//! validation so bad input fails on the caller side with a clear error.
//!
//! # Authorization and responses
//!
//! * Response URIs are delivered through `onNewWant` and resolved back to the
//!   notification tag and action with `parse_response`.
//! * Auto-subscribe is not supported on OpenHarmony (p3 design D13): the ArkTS
//!   publish path requests authorization explicitly and re-checks it, and this
//!   module never auto-subscribes or silently enables notifications.
//! * Explicit authorization is exposed through [`is_enabled`] and
//!   [`request_enable`]; a `false` bridge result is mapped to an explicit
//!   authorization-not-granted error and bridge errors keep their context.
//! * `show` never calls `is_enabled` or `request_enable` implicitly: it posts
//!   through the bridge publish path, which returns an explicit error when
//!   authorization has not been granted.

/// Maximum image, avatar or icon size accepted by the notification bridge (16 MiB).
const MAX_ICON_BYTES: usize = 16 * 1024 * 1024;

/// Notification slot classification accepted by the bridge.
const SLOT_DEFAULT: &str = "default";
/// Social communication slot classification accepted by the bridge.
const SLOT_SOCIAL: &str = "social";

/// A notification action button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationAction {
    /// Stable action identifier reported back in the response URI.
    pub id: String,
    /// User-visible action label.
    pub label: String,
}

impl NotificationAction {
    /// Creates a notification action with the given id and label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// A notification request accepted by the OHOS notification bridge.
///
/// Build one with [`Notification::new`], optionally attach presentation fields
/// and actions, then [`Notification::show`] it (on OHOS; awaiting it from a
/// coroutine is the normal way to post one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    /// Stable tag identifying this notification; also used to dismiss it.
    pub tag: String,
    /// Notification title.
    pub title: String,
    /// Notification body text.
    pub body: String,
    /// Optional small icon (PNG bytes, at most 16 MiB).
    ///
    /// Legacy alias for [`Self::avatar`]; when both are set, `avatar` wins.
    pub icon: Option<Vec<u8>>,
    /// Action buttons (at most three).
    pub actions: Vec<NotificationAction>,
    /// Whether sound and vibration are disabled (API 23+).
    pub silent: Option<bool>,
    /// Notification group identifier.
    pub group: Option<String>,
    /// Sender display name.
    pub sender_name: Option<String>,
    /// Optional large image bytes (at most 16 MiB).
    pub image: Option<Vec<u8>>,
    /// Optional avatar bytes mapped to the notification small icon (at most 16 MiB).
    pub avatar: Option<Vec<u8>>,
    /// Optional slot classification (`"default"` or `"social"`).
    pub slot: Option<String>,
}

impl Notification {
    /// Creates a notification with the required text fields.
    pub fn new(tag: impl Into<String>, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            title: title.into(),
            body: body.into(),
            icon: None,
            actions: Vec::new(),
            silent: None,
            group: None,
            sender_name: None,
            image: None,
            avatar: None,
            slot: None,
        }
    }

    /// Attaches a small icon (PNG bytes). Rejected by [`Self::validate`] over
    /// 16 MiB.
    pub fn with_icon(mut self, icon: impl Into<Vec<u8>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Attaches action buttons (at most three).
    pub fn with_actions(mut self, actions: Vec<NotificationAction>) -> Self {
        self.actions = actions;
        self
    }

    /// Sets whether the notification is silent.
    pub fn with_silent(mut self, silent: bool) -> Self {
        self.silent = Some(silent);
        self
    }

    /// Sets the notification group identifier.
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Sets the sender display name.
    pub fn with_sender_name(mut self, sender_name: impl Into<String>) -> Self {
        self.sender_name = Some(sender_name.into());
        self
    }

    /// Attaches a large image (at most 16 MiB).
    pub fn with_image(mut self, image: Vec<u8>) -> Self {
        self.image = Some(image);
        self
    }

    /// Attaches an avatar mapped to the notification small icon (at most 16 MiB).
    pub fn with_avatar(mut self, avatar: Vec<u8>) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// Sets the notification slot (`"default"` or `"social"`).
    pub fn with_slot(mut self, slot: impl Into<String>) -> Self {
        self.slot = Some(slot.into());
        self
    }

    /// Selects the social or default notification slot.
    pub fn with_social(mut self, social: bool) -> Self {
        self.slot = Some(if social { SLOT_SOCIAL } else { SLOT_DEFAULT }.to_string());
        self
    }

    /// Checks the fields against the notification bridge's contract.
    ///
    /// Returns a human readable reason when the payload would be rejected. The
    /// validation order and messages match the bridge plugin.
    pub fn validate(&self) -> Result<(), String> {
        if self.actions.len() > 3 {
            return Err("Notification supports at most 3 actions".into());
        }
        if self.tag.trim().is_empty()
            || self.title.trim().is_empty()
            || self.body.trim().is_empty()
            || self
                .actions
                .iter()
                .any(|action| action.id.trim().is_empty() || action.label.trim().is_empty())
        {
            return Err("Invalid notification tag, title, body or action".into());
        }
        if [
            self.image.as_ref(),
            self.avatar.as_ref(),
            self.icon.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|bytes| bytes.len() > MAX_ICON_BYTES)
        {
            return Err("Notification image exceeds 16 MiB".into());
        }
        if let Some(slot) = self.slot.as_deref() {
            if slot != SLOT_DEFAULT && slot != SLOT_SOCIAL {
                return Err(format!("Unsupported notification slot '{slot}'"));
            }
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
    use openharmony_ability_plugin_notification::{
        NotificationAction as PluginNotificationAction, NotificationClient, ShowNotificationRequest,
    };
    use std::sync::Arc;

    static CLIENT: RefreshableSlot<Arc<NotificationClient>> = RefreshableSlot::new();

    /// Installs the notification bridge client. Called during OHOS launch
    /// setup, after the ability app exists and the plugin is registered.
    ///
    /// Repeated calls replace the previous client; a failed initialization
    /// leaves the slot empty and returns a prefixed error so startup can abort.
    pub(crate) fn init(app: &OpenHarmonyApp) -> Result<(), String> {
        init_into_slot(&CLIENT, NotificationClient::new(app).map(Arc::new))
            .map_err(crate::ohos_boot::notification_client_init_error)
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
        ///
        /// Does not auto-subscribe or request authorization silently (p3 design
        /// D13): callers request authorization explicitly with
        /// [`request_enable`] and query status with [`is_enabled`]; posting
        /// without authorization returns an explicit error.
        pub async fn show(&self) -> anyhow::Result<bool> {
            self.validate().map_err(anyhow::Error::msg)?;
            let mut request = ShowNotificationRequest::new(&self.tag, &self.title, &self.body);
            if !self.actions.is_empty() {
                request = request.actions(
                    self.actions
                        .iter()
                        .map(|action| PluginNotificationAction {
                            id: action.id.clone(),
                            label: action.label.clone(),
                        })
                        .collect(),
                );
            }
            if let Some(silent) = self.silent {
                request = request.silent(silent);
            }
            if let Some(group) = &self.group {
                request = request.group(group.clone());
            }
            if let Some(sender_name) = &self.sender_name {
                request = request.sender_name(sender_name.clone());
            }
            if let Some(image) = &self.image {
                debug_assert!(image.len() <= MAX_ICON_BYTES);
                request = request.image(image.clone());
            }
            if let Some(avatar) = self.avatar.as_ref().or(self.icon.as_ref()) {
                debug_assert!(avatar.len() <= MAX_ICON_BYTES);
                request = request.avatar(avatar.clone());
            }
            if let Some(slot) = self.slot.as_deref() {
                match slot {
                    super::SLOT_SOCIAL => request = request.social(true),
                    super::SLOT_DEFAULT => request = request.social(false),
                    other => {
                        return Err(anyhow::anyhow!("Unsupported notification slot '{other}'"));
                    }
                }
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

    /// Queries whether notification authorization is currently granted.
    ///
    /// Returns `Ok(true)` when enabled. A `false` result from the bridge is
    /// mapped to an explicit authorization-not-granted error so callers do not
    /// silently continue; bridge errors keep their context.
    pub async fn is_enabled() -> anyhow::Result<bool> {
        let enabled = client()
            .map_err(anyhow::Error::msg)?
            .is_enabled()
            .await
            .map_err(|error| {
                anyhow::Error::new(error).context("failed to query OHOS notification authorization")
            })?;
        if enabled {
            Ok(true)
        } else {
            Err(anyhow::anyhow!(
                "notification authorization has not been granted"
            ))
        }
    }

    /// Explicitly requests notification authorization from the user.
    ///
    /// Returns `Ok(true)` when authorization is granted. A `false` result
    /// (for example when the user denies the prompt) is mapped to an explicit
    /// authorization-not-granted error. Never called implicitly by
    /// [`Notification::show`].
    pub async fn request_enable() -> anyhow::Result<bool> {
        let enabled = client()
            .map_err(anyhow::Error::msg)?
            .request_enable()
            .await
            .map_err(|error| {
                anyhow::Error::new(error)
                    .context("failed to request OHOS notification authorization")
            })?;
        if enabled {
            Ok(true)
        } else {
            Err(anyhow::anyhow!(
                "notification authorization was not granted"
            ))
        }
    }

    /// Resolves a response URI (delivered through `onNewWant`) back to the
    /// notification tag and action that produced it.
    ///
    /// Auto-subscribe is not supported on OpenHarmony (p3 design D13);
    /// authorization is queried with [`is_enabled`] and requested explicitly
    /// with [`request_enable`].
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
    use super::*;

    /// UT for a fully populated notification payload.
    /// # Brief: every field within limits passes validation.
    #[test]
    fn ut_notification_valid_full_payload_passes() {
        let notification = Notification::new("tag", "Title", "Body")
            .with_icon(vec![1, 2, 3])
            .with_actions(vec![
                NotificationAction::new("a", "Open"),
                NotificationAction::new("b", "Dismiss"),
                NotificationAction::new("c", "Later"),
            ])
            .with_silent(true)
            .with_group("group")
            .with_sender_name("Sender")
            .with_image(vec![4, 5])
            .with_avatar(vec![6, 7])
            .with_slot("default");
        assert_eq!(notification.validate(), Ok(()));
    }

    /// UT for the default slot value.
    /// # Brief: slot = "default" is accepted.
    #[test]
    fn ut_notification_default_slot_passes() {
        let notification = Notification::new("tag", "Title", "Body").with_slot("default");
        assert_eq!(notification.slot.as_deref(), Some("default"));
        assert_eq!(notification.validate(), Ok(()));
    }

    /// UT for the action count limit.
    /// # Brief: four actions are rejected with the plugin message.
    #[test]
    fn ut_notification_rejects_more_than_three_actions() {
        let actions = (0..4)
            .map(|i| NotificationAction::new(format!("a{i}"), "Label"))
            .collect();
        let notification = Notification::new("tag", "Title", "Body").with_actions(actions);
        assert_eq!(
            notification.validate(),
            Err("Notification supports at most 3 actions".to_string())
        );
    }

    /// UT for empty required fields.
    /// # Brief: empty text fields or action fields share the plugin message.
    #[test]
    fn ut_notification_rejects_empty_action() {
        for (tag, title, body) in [
            ("", "Title", "Body"),
            ("tag", "  ", "Body"),
            ("tag", "Title", ""),
        ] {
            let notification = Notification::new(tag, title, body);
            assert_eq!(
                notification.validate(),
                Err("Invalid notification tag, title, body or action".to_string()),
                "{notification:?}"
            );
        }
        let empty_id = Notification::new("tag", "Title", "Body")
            .with_actions(vec![NotificationAction::new(" ", "Label")]);
        assert_eq!(
            empty_id.validate(),
            Err("Invalid notification tag, title, body or action".to_string())
        );
        let empty_label = Notification::new("tag", "Title", "Body")
            .with_actions(vec![NotificationAction::new("id", "")]);
        assert_eq!(
            empty_label.validate(),
            Err("Invalid notification tag, title, body or action".to_string())
        );
    }

    /// UT for oversized image and avatar payloads.
    /// # Brief: image, avatar and legacy icon over 16 MiB are rejected.
    #[test]
    fn ut_notification_rejects_oversized_image_and_avatar() {
        let oversized = vec![0u8; MAX_ICON_BYTES + 1];
        let notification = Notification::new("tag", "Title", "Body").with_image(oversized.clone());
        assert_eq!(
            notification.validate(),
            Err("Notification image exceeds 16 MiB".to_string())
        );
        let notification = Notification::new("tag", "Title", "Body").with_avatar(oversized.clone());
        assert_eq!(
            notification.validate(),
            Err("Notification image exceeds 16 MiB".to_string())
        );
        let notification = Notification::new("tag", "Title", "Body").with_icon(oversized);
        assert_eq!(
            notification.validate(),
            Err("Notification image exceeds 16 MiB".to_string())
        );
    }

    /// UT for slot validation.
    /// # Brief: only "default" and "social" slots are accepted.
    #[test]
    fn ut_notification_rejects_unknown_slot() {
        let notification = Notification::new("tag", "Title", "Body").with_slot("urgent");
        assert_eq!(
            notification.validate(),
            Err("Unsupported notification slot 'urgent'".to_string())
        );
    }

    /// UT for the social slot builder.
    /// # Brief: with_social toggles between social and default slots.
    #[test]
    fn ut_notification_social_sets_slot() {
        let social = Notification::new("tag", "Title", "Body").with_social(true);
        assert_eq!(social.slot.as_deref(), Some("social"));
        assert_eq!(social.validate(), Ok(()));

        let default = Notification::new("tag", "Title", "Body").with_social(false);
        assert_eq!(default.slot.as_deref(), Some("default"));
        assert_eq!(default.validate(), Ok(()));
    }

    /// Source assertion for notification authorization documentation and no auto-subscribe.
    /// # Brief: production exposes explicit authorization wrappers, never references
    /// auto-subscription, and `show` never implicitly queries or requests authorization.
    #[test]
    fn ut_notification_no_auto_subscribe_doc() {
        let production = include_str!("notification.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("requestEnableNotification"));
        assert!(!production.contains("isNotificationEnabled"));
        assert!(!production.contains("auto_subscribe"));
        assert!(
            production.contains("pub async fn is_enabled() -> anyhow::Result<bool>"),
            "explicit authorization status query must be exposed"
        );
        assert!(
            production.contains("pub async fn request_enable() -> anyhow::Result<bool>"),
            "explicit authorization request must be exposed"
        );
        assert!(
            production.contains("notification authorization has not been granted")
                && production.contains("notification authorization was not granted"),
            "false bridge results must map to explicit authorization-not-granted errors"
        );
        assert!(
            production.contains("failed to query OHOS notification authorization")
                && production.contains("failed to request OHOS notification authorization"),
            "bridge errors must keep context"
        );
        let show_start = production
            .find("pub async fn show(&self)")
            .expect("show implementation present");
        let show_end = production[show_start..]
            .find("/// Dismisses the notification")
            .expect("dismiss boundary present")
            + show_start;
        let show_code: String = production[show_start..show_end]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        assert!(
            !show_code.contains("request_enable") && !show_code.contains("is_enabled"),
            "show must not query or request authorization automatically"
        );
        let compact: String = production.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(compact.contains("onNewWant"), "docs must mention onNewWant");
        assert!(compact.contains("p3designD13"), "docs must cite p3 D13");
        assert!(
            compact.contains("Auto-subscribeisnotsupportedonOpenHarmony"),
            "docs must state auto-subscribe is unsupported"
        );
        assert!(
            compact.contains("Explicitauthorizationisexposedthrough[`is_enabled`]")
                && compact.contains("[`request_enable`]"),
            "docs must describe explicit authorization wrappers"
        );
        assert!(
            compact.contains("debug_assert!(image.len()<=MAX_ICON_BYTES)"),
            "image debug_assert must stay"
        );
        assert!(
            compact.contains("debug_assert!(avatar.len()<=MAX_ICON_BYTES)"),
            "avatar debug_assert must stay"
        );
    }
}
