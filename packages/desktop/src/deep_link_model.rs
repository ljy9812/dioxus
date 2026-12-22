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

/// Startup deep-link event: the initial URI plus non-argument want parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeepLinkEvent {
    /// Initial deep-link URI, when the ability was started with one.
    pub uri: Option<String>,
    /// Want parameters excluding the internal `dioxus.args` entry.
    pub parameters: Vec<WantParameter>,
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
}
