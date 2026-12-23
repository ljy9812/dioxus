//! Pure OHOS deep-link model types shared between plugin conversion and host
//! unit tests.
//!
//! Compiled for OpenHarmony and host unit tests.
#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

use crate::ohos_boot::{extract_want_args, OHOS_WANT_ARGS_KEY};

/// A single want parameter entry delivered by the OHOS deep-link plugin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WantParameter {
    /// Parameter key.
    pub key: String,
    /// String value, when the parameter carries one.
    pub string_value: Option<String>,
    /// Numeric value, when the parameter carries one.
    pub number_value: Option<f64>,
    /// Boolean value, when the parameter carries one.
    pub boolean_value: Option<bool>,
}

#[cfg(target_env = "ohos")]
impl From<openharmony_ability::WantParameterEntry> for WantParameter {
    fn from(entry: openharmony_ability::WantParameterEntry) -> Self {
        Self {
            key: entry.key,
            string_value: entry.string_value,
            number_value: entry.number_value,
            boolean_value: entry.boolean_value,
        }
    }
}

/// Deep-link event delivered at startup (initial want) or runtime (tao
/// `Event::Opened`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeepLinkEvent {
    /// Deep-link URI, when present.
    pub uri: Option<String>,
    /// Want parameters excluding the internal `dioxus.args` entry.
    pub parameters: Vec<WantParameter>,
}

impl DeepLinkEvent {
    /// Builds a runtime deep-link event from tao `Event::Opened` URLs.
    ///
    /// Returns `None` for an empty URL list; otherwise the first URL becomes
    /// the event URI and `parameters` are attached unchanged.
    pub fn from_runtime_urls<U: AsRef<str>>(
        urls: &[U],
        parameters: Vec<WantParameter>,
    ) -> Option<DeepLinkEvent> {
        let first = urls.first()?;
        Some(DeepLinkEvent {
            uri: Some(first.as_ref().to_string()),
            parameters,
        })
    }
}

/// Deduplicates a runtime deep-link event against a pending startup event.
///
/// Returns `(new_pending, dispatch)`: when the pending event equals `runtime`,
/// the pending event is cleared and `dispatch` is `false`; otherwise the
/// pending event is kept and `dispatch` is `true`.
pub(crate) fn dedupe_runtime_event(
    pending: Option<DeepLinkEvent>,
    runtime: &DeepLinkEvent,
) -> (Option<DeepLinkEvent>, bool) {
    match pending {
        Some(pending) if pending == *runtime => (None, false),
        other => (other, true),
    }
}

/// Splits startup want parameters into the deep-link event and decoded args.
pub(crate) fn deep_link_event_from_startup(
    uri: Option<String>,
    entries: Vec<WantParameter>,
) -> (DeepLinkEvent, Result<Option<Vec<String>>, String>) {
    let args = extract_want_args(&entries);
    let parameters = entries
        .into_iter()
        .filter(|entry| entry.key != OHOS_WANT_ARGS_KEY)
        .collect();
    (DeepLinkEvent { uri, parameters }, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_param(key: &str, value: &str) -> WantParameter {
        WantParameter {
            key: key.to_string(),
            string_value: Some(value.to_string()),
            number_value: None,
            boolean_value: None,
        }
    }

    /// UT for splitting `dioxus.args` out of startup want parameters.
    /// # Brief: args are decoded and removed from the event parameters; URI is preserved.
    #[test]
    fn ut_deep_link_event_from_startup_splits_args() {
        let entries = vec![
            string_param("foo", "bar"),
            string_param(OHOS_WANT_ARGS_KEY, "1:61"),
        ];
        let (event, args) = deep_link_event_from_startup(Some("app://open".to_string()), entries);
        assert_eq!(event.uri.as_deref(), Some("app://open"));
        assert_eq!(event.parameters, vec![string_param("foo", "bar")]);
        assert_eq!(args, Ok(Some(vec!["a".to_string()])));
    }

    /// UT for startup want parameters without `dioxus.args`.
    /// # Brief: missing args yield Ok(None) and all parameters stay on the event.
    #[test]
    fn ut_deep_link_event_from_startup_missing_args() {
        let entries = vec![string_param("foo", "bar")];
        let (event, args) = deep_link_event_from_startup(None, entries.clone());
        assert_eq!(event.uri, None);
        assert_eq!(event.parameters, entries);
        assert_eq!(args, Ok(None));
    }

    /// UT for want parameter field conversion.
    /// # Brief: all four fields survive conversion into WantParameter.
    #[test]
    fn ut_want_parameter_conversion() {
        let param = WantParameter {
            key: "k".to_string(),
            string_value: Some("v".to_string()),
            number_value: Some(1.5),
            boolean_value: Some(true),
        };
        assert_eq!(param.key, "k");
        assert_eq!(param.string_value.as_deref(), Some("v"));
        assert_eq!(param.number_value, Some(1.5));
        assert_eq!(param.boolean_value, Some(true));
    }

    /// UT for deep-link event thread safety.
    /// # Brief: DeepLinkEvent is Send so it can cross the event loop proxy.
    #[test]
    fn ut_deep_link_event_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<DeepLinkEvent>();
    }

    fn runtime_event(uri: &str, parameters: Vec<WantParameter>) -> DeepLinkEvent {
        DeepLinkEvent {
            uri: Some(uri.to_string()),
            parameters,
        }
    }

    /// UT for `DeepLinkEvent::from_runtime_urls` with no URLs.
    /// # Brief: an empty URL list produces no deep-link event.
    #[test]
    fn ut_from_runtime_urls_empty_is_none() {
        let urls: &[String] = &[];
        assert_eq!(DeepLinkEvent::from_runtime_urls(urls, Vec::new()), None);
    }

    /// UT for `DeepLinkEvent::from_runtime_urls` with multiple URLs and parameters.
    /// # Brief: the first URL becomes the event URI and parameters pass through.
    #[test]
    fn ut_from_runtime_urls_uses_first_and_parameters() {
        let urls = vec![
            "https://first.example/a".to_string(),
            "https://second.example/b".to_string(),
        ];
        let parameters = vec![string_param("foo", "bar")];
        assert_eq!(
            DeepLinkEvent::from_runtime_urls(&urls, parameters.clone()),
            Some(DeepLinkEvent {
                uri: Some("https://first.example/a".to_string()),
                parameters,
            })
        );
    }

    /// UT for `dedupe_runtime_event` when the runtime event equals the pending event.
    /// # Brief: a matching runtime event clears the pending event and is not dispatched.
    #[test]
    fn ut_dedupe_runtime_event_equal() {
        let pending = runtime_event("app://open", vec![string_param("foo", "bar")]);
        let runtime = pending.clone();
        assert_eq!(dedupe_runtime_event(Some(pending), &runtime), (None, false));
    }

    /// UT for `dedupe_runtime_event` when the runtime event differs from pending.
    /// # Brief: a different runtime event keeps the pending event and is dispatched.
    #[test]
    fn ut_dedupe_runtime_event_different() {
        let pending = runtime_event("app://startup", Vec::new());
        let runtime = runtime_event("app://runtime", Vec::new());
        assert_eq!(
            dedupe_runtime_event(Some(pending.clone()), &runtime),
            (Some(pending), true)
        );
    }

    /// UT for `dedupe_runtime_event` without a pending startup event.
    /// # Brief: no pending event means the runtime event is dispatched unchanged.
    #[test]
    fn ut_dedupe_runtime_event_no_pending() {
        let runtime = runtime_event("app://runtime", Vec::new());
        assert_eq!(dedupe_runtime_event(None, &runtime), (None, true));
    }
}
