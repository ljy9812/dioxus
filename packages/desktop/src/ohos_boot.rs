//! Pure OHOS startup boot helpers: bridge plugin error messages, debug `.env`
//! parsing and `dioxus.args` want-parameter decoding.
//!
//! Compiled for OpenHarmony and host unit tests.
#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

use crate::deep_link_model::WantParameter;
use std::fmt::Display;

/// Key of the want parameter carrying encoded command line arguments.
pub(crate) const OHOS_WANT_ARGS_KEY: &str = "dioxus.args";

/// Formats the error emitted when registering an OHOS bridge plugin fails.
pub(crate) fn register_failure_message(label: &str, err: impl Display) -> String {
    format!("failed to register the OHOS {label} bridge plugin: {err}")
}

/// Formats the error emitted when probing for an OHOS bridge plugin fails.
pub(crate) fn probe_failure_message(label: &str, detail: &str) -> String {
    format!("failed to probe the OHOS {label} bridge plugin: {detail}")
}

/// Formats the error emitted when OHOS runtime initialization fails.
pub(crate) fn runtime_init_failure_message(err: impl Display) -> String {
    format!("failed to initialize the OHOS runtime: {err}")
}

/// Formats the error emitted when creating the OHOS menu client fails.
pub(crate) fn menu_client_init_error(err: impl Display) -> String {
    format!("failed to create the OHOS menu client: {err}")
}

/// Formats the error emitted when registering the OHOS menu event sender fails.
///
/// Only exercised by unit tests after the OHOS launch path stopped calling it.
#[cfg(test)]
pub(crate) fn menu_event_sender_init_error(err: impl Display) -> String {
    format!("failed to register the OHOS menu event sender: {err}")
}

/// Formats the error emitted when creating the OHOS status bar client fails.
pub(crate) fn statusbar_client_init_error(err: impl Display) -> String {
    format!("failed to create the OHOS status bar client: {err}")
}

/// Formats the error emitted when subscribing to OHOS status bar events fails.
///
/// Only exercised by unit tests after the OHOS status bar event path moved to
/// the shared `tray_icon` receiver.
#[cfg(test)]
pub(crate) fn statusbar_subscribe_error(err: impl Display) -> String {
    format!("failed to subscribe to OHOS status bar events: {err}")
}

/// Formats the error emitted when spawning the OHOS status bar event thread fails.
pub(crate) fn statusbar_thread_spawn_error(err: impl Display) -> String {
    format!("failed to spawn the OHOS status bar event thread: {err}")
}

/// Formats the error emitted when creating the OHOS notification client fails.
pub(crate) fn notification_client_init_error(err: impl Display) -> String {
    format!("failed to create the OHOS notification client: {err}")
}

/// Formats the error emitted when creating the OHOS menu bar window fails.
pub(crate) fn menu_bar_window_error(err: impl Display) -> String {
    format!("failed to initialize the OHOS menu bar: {err}")
}

/// Formats the error emitted when spawning the OHOS menu init thread fails.
///
/// Only exercised by unit tests after the OHOS menu path stopped spawning an
/// init thread.
#[cfg(test)]
pub(crate) fn menu_bar_spawn_error(err: impl Display) -> String {
    format!("failed to spawn the OHOS menu init thread: {err}")
}

/// Reads the debug `.env` file, treating a missing file as `Ok(None)`.
pub(crate) fn read_env_file(path: &std::path::Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!(
            "failed to read the debug .env file '{}': {err}",
            path.display()
        )),
    }
}

/// Formats a debug `.env` parse error with the file path.
pub(crate) fn parse_env_file_error(path: &std::path::Path, err: impl Display) -> String {
    format!(
        "failed to parse the debug .env file '{}': {err}",
        path.display()
    )
}

/// Unescapes a `.env` value, handling `\\`, `\n` and `\r`.
fn unescape_env_value(key: &str, raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            _ => {
                return Err(format!(
                    "invalid escape sequence in .env value for key '{key}'"
                ));
            }
        }
    }
    Ok(out)
}

/// Parses a `.env` file content into key/value pairs.
///
/// Lines are trimmed; empty lines and `#` comments are skipped. Values support
/// `\\`, `\n` and `\r` escapes; any other escape is rejected.
pub(crate) fn parse_env_file(content: &str) -> Result<Vec<(String, String)>, String> {
    let mut entries = Vec::new();
    for (index, raw_line) in content.split('\n').enumerate() {
        let line_no = index + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line).trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            return Err(format!("invalid .env line {line_no}: missing '='"));
        };
        let key = raw_key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            || key.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        {
            return Err(format!("invalid .env key '{key}' on line {line_no}"));
        }
        let value = unescape_env_value(key, raw_value)?;
        entries.push((key.to_string(), value));
    }
    Ok(entries)
}

/// Decodes the `dioxus.args` want parameter encoding (`{len}:{hex}` segments).
pub(crate) fn decode_ohos_want_args(raw: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        let Some(colon) = rest.find(':') else {
            return Err("invalid OHOS want args encoding: missing length separator".to_string());
        };
        let len_str = &rest[..colon];
        if len_str.is_empty() || !len_str.chars().all(|ch| ch.is_ascii_digit()) {
            return Err("bad argument length".to_string());
        }
        let len = len_str
            .parse::<usize>()
            .map_err(|_| "argument length overflow".to_string())?;
        let hex_len = len
            .checked_mul(2)
            .ok_or_else(|| "argument length overflow".to_string())?;
        rest = &rest[colon + 1..];
        if rest.len() < hex_len {
            return Err("bad hex digit".to_string());
        }
        let hex = &rest.as_bytes()[..hex_len];
        if hex.iter().any(|byte| hex_digit(*byte).is_none()) {
            return Err("bad hex digit".to_string());
        }
        // The validated hex bytes are ASCII, so `hex_len` is a char boundary.
        rest = &rest[hex_len..];
        let mut decoded = Vec::with_capacity(len);
        for pair in hex.chunks_exact(2) {
            let high = hex_digit(pair[0]).ok_or_else(|| "bad hex digit".to_string())?;
            let low = hex_digit(pair[1]).ok_or_else(|| "bad hex digit".to_string())?;
            decoded.push((high << 4) | low);
        }
        let value = String::from_utf8(decoded).map_err(|_| "invalid UTF-8".to_string())?;
        args.push(value);
    }
    Ok(args)
}

/// Converts a single ASCII hex digit into its nibble value.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Extracts and decodes the `dioxus.args` want parameter, if present.
pub(crate) fn extract_want_args(entries: &[WantParameter]) -> Result<Option<Vec<String>>, String> {
    let Some(entry) = entries.iter().find(|entry| entry.key == OHOS_WANT_ARGS_KEY) else {
        return Ok(None);
    };
    match &entry.string_value {
        Some(raw) => decode_ohos_want_args(raw).map(Some),
        None => Err("dioxus.args want parameter must be a string".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for bridge plugin registration failure message formatting.
    /// # Brief: the plugin label and error detail both appear in the message.
    #[test]
    fn ut_register_failure_message_includes_plugin_label() {
        assert_eq!(
            register_failure_message("menu", "boom"),
            "failed to register the OHOS menu bridge plugin: boom"
        );
    }

    /// UT for bridge plugin probe failure message formatting.
    /// # Brief: the plugin label and probe detail both appear in the message.
    #[test]
    fn ut_probe_failure_message_includes_plugin_label() {
        assert_eq!(
            probe_failure_message("ffi", "detail"),
            "failed to probe the OHOS ffi bridge plugin: detail"
        );
    }

    /// UT for OHOS runtime initialization failure message formatting.
    /// # Brief: runtime init errors are prefixed with the fixed prefix.
    #[test]
    fn ut_runtime_init_failure_message() {
        assert_eq!(
            runtime_init_failure_message("boom"),
            "failed to initialize the OHOS runtime: boom"
        );
    }

    /// UT for client initialization failure messages.
    /// # Brief: menu, status bar and notification init errors keep their prefixes.
    #[test]
    fn ut_init_failure_messages_are_prefixed() {
        assert_eq!(
            menu_client_init_error("boom"),
            "failed to create the OHOS menu client: boom"
        );
        assert_eq!(
            menu_event_sender_init_error("boom"),
            "failed to register the OHOS menu event sender: boom"
        );
        assert_eq!(
            statusbar_client_init_error("boom"),
            "failed to create the OHOS status bar client: boom"
        );
        assert_eq!(
            statusbar_subscribe_error("boom"),
            "failed to subscribe to OHOS status bar events: boom"
        );
        assert_eq!(
            statusbar_thread_spawn_error("boom"),
            "failed to spawn the OHOS status bar event thread: boom"
        );
        assert_eq!(
            notification_client_init_error("boom"),
            "failed to create the OHOS notification client: boom"
        );
    }

    /// UT for `.env` value unescaping.
    /// # Brief: backslash, newline and carriage-return escapes are decoded.
    #[test]
    fn ut_parse_env_file_unescapes_values() {
        let content = "# c\nA=a\\\\b\\nc\\rd\n\nB=2";
        assert_eq!(
            parse_env_file(content),
            Ok(vec![
                ("A".to_string(), "a\\b\nc\rd".to_string()),
                ("B".to_string(), "2".to_string()),
            ])
        );
    }

    /// UT for `.env` comment and blank line skipping.
    /// # Brief: comments, blank lines and CRLF endings are tolerated.
    #[test]
    fn ut_parse_env_file_skips_comments_and_empty() {
        let content = "\n  # comment\r\n  \r\nKEY=value\r\n";
        assert_eq!(
            parse_env_file(content),
            Ok(vec![("KEY".to_string(), "value".to_string())])
        );
    }

    /// UT for `.env` malformed line rejection.
    /// # Brief: missing '=' and invalid keys report exact errors.
    #[test]
    fn ut_parse_env_file_rejects_missing_equals_and_bad_key() {
        let err = parse_env_file("NO_EQUALS").expect_err("missing '=' should fail");
        assert!(err.contains("missing '='"), "unexpected error: {err}");
        let err = parse_env_file("1BAD=x").expect_err("bad key should fail");
        assert!(err.contains("invalid .env key"), "unexpected error: {err}");
        let err = parse_env_file("=x").expect_err("empty key should fail");
        assert!(err.contains("invalid .env key"), "unexpected error: {err}");
    }

    /// UT for `.env` invalid escape rejection.
    /// # Brief: unknown or trailing escapes return an error naming the key.
    #[test]
    fn ut_parse_env_file_rejects_invalid_escape() {
        let err = parse_env_file("A=\\q").expect_err("invalid escape should fail");
        assert!(
            err.contains("invalid escape sequence"),
            "unexpected error: {err}"
        );
        let err = parse_env_file("A=tail\\").expect_err("trailing escape should fail");
        assert!(
            err.contains("invalid escape sequence"),
            "unexpected error: {err}"
        );
    }

    /// UT for the `dioxus.args` want parameter encoding contract.
    /// # Brief: valid encodings decode and invalid encodings are rejected.
    #[test]
    fn ut_decode_ohos_want_args_contract() {
        assert_eq!(decode_ohos_want_args(""), Ok(vec![]));
        assert_eq!(decode_ohos_want_args("0:"), Ok(vec![String::new()]));
        assert_eq!(decode_ohos_want_args("1:61"), Ok(vec!["a".to_string()]));
        assert_eq!(
            decode_ohos_want_args("6:2d2d666c616711:68656c6c6f20776f726c64"),
            Ok(vec!["--flag".to_string(), "hello world".to_string()])
        );
        assert_eq!(
            decode_ohos_want_args("3:613a62"),
            Ok(vec!["a:b".to_string()])
        );
        assert_eq!(
            decode_ohos_want_args("6:e4bda0e5a5bd"),
            Ok(vec!["你好".to_string()])
        );
        assert_eq!(decode_ohos_want_args("1:6A"), Ok(vec!["j".to_string()]));

        for invalid in ["abc", "1:", "1:6g", "2:61", "1:ff", "-1:61"] {
            assert!(
                decode_ohos_want_args(invalid).is_err(),
                "expected error for {invalid}"
            );
        }
        assert_eq!(
            decode_ohos_want_args("abc").unwrap_err(),
            "invalid OHOS want args encoding: missing length separator"
        );
        assert_eq!(decode_ohos_want_args("1:").unwrap_err(), "bad hex digit");
        assert_eq!(decode_ohos_want_args("1:6g").unwrap_err(), "bad hex digit");
        assert_eq!(decode_ohos_want_args("2:61").unwrap_err(), "bad hex digit");
        assert_eq!(decode_ohos_want_args("1:ff").unwrap_err(), "invalid UTF-8");
        assert_eq!(
            decode_ohos_want_args("-1:61").unwrap_err(),
            "bad argument length"
        );
    }

    /// UT for non-ASCII input in `decode_ohos_want_args`.
    /// # Brief: multibyte input at a hex slice boundary returns Err without panicking.
    #[test]
    fn ut_decode_ohos_want_args_rejects_non_ascii_without_panic() {
        for invalid in ["1:aé", "1:éa", "2:é", "1:é"] {
            assert_eq!(
                decode_ohos_want_args(invalid),
                Err("bad hex digit".to_string()),
                "unexpected result for {invalid}"
            );
        }
        assert_eq!(
            decode_ohos_want_args("é:61").unwrap_err(),
            "bad argument length"
        );
        assert_eq!(
            decode_ohos_want_args("1:你好").unwrap_err(),
            "bad hex digit"
        );
    }

    /// UT for extracting `dioxus.args` from want parameters.
    /// # Brief: missing key yields None, string decodes, non-string errors.
    #[test]
    fn ut_extract_want_args_missing_string_invalid() {
        let other = WantParameter {
            key: "other".to_string(),
            string_value: Some("x".to_string()),
            number_value: None,
            boolean_value: None,
        };
        assert_eq!(extract_want_args(&[]), Ok(None));
        assert_eq!(extract_want_args(std::slice::from_ref(&other)), Ok(None));

        let string_entry = WantParameter {
            key: OHOS_WANT_ARGS_KEY.to_string(),
            string_value: Some("1:61".to_string()),
            number_value: None,
            boolean_value: None,
        };
        assert_eq!(
            extract_want_args(&[other, string_entry]),
            Ok(Some(vec!["a".to_string()]))
        );

        let number_entry = WantParameter {
            key: OHOS_WANT_ARGS_KEY.to_string(),
            string_value: None,
            number_value: Some(1.0),
            boolean_value: None,
        };
        assert_eq!(
            extract_want_args(&[number_entry]),
            Err("dioxus.args want parameter must be a string".to_string())
        );
    }

    /// UT for OHOS menu bar initialization error formatting.
    /// # Brief: window lookup and thread spawn failures keep their exact prefixes.
    #[test]
    fn ut_menu_bar_error_messages() {
        assert_eq!(
            menu_bar_window_error("boom"),
            "failed to initialize the OHOS menu bar: boom"
        );
        assert_eq!(
            menu_bar_spawn_error("boom"),
            "failed to spawn the OHOS menu init thread: boom"
        );
    }

    /// Source assertion for OHOS launch signatures and the non-OHOS `-> !` contract.
    /// # Brief: OHOS launch entry points declare no explicit `-> ()` or `-> !`, while
    /// the non-OHOS entry points keep `-> !`.
    #[test]
    fn ut_launch_signatures_no_explicit_unit_and_non_ohos_bang_source() {
        let ohos = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        for name in [
            "pub fn launch_virtual_dom_blocking(",
            "pub fn launch_virtual_dom(",
            "pub fn launch(",
        ] {
            let start = ohos.find(name).unwrap();
            let brace = ohos[start..].find('{').unwrap() + start;
            let signature = &ohos[start..brace];
            assert!(!signature.contains("-> ()"), "{name}: {signature}");
            assert!(!signature.contains("-> !"), "{name}: {signature}");
        }

        let desktop = include_str!("launch.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        for name in [
            "pub fn launch_virtual_dom_blocking(",
            "pub fn launch_virtual_dom(",
            "pub fn launch(",
        ] {
            let start = desktop.find(name).unwrap();
            let brace = desktop[start..].find('{').unwrap() + start;
            let signature = &desktop[start..brace];
            assert!(signature.contains("-> !"), "{name}: {signature}");
        }
    }

    /// Source assertion for the NAPI callback return contract docs.
    /// # Brief: launch_ohos docs explain the NAPI sync init + lifecycle handle and
    /// no longer reference a missing design decision.
    #[test]
    fn ut_launch_ohos_docs_document_napi_contract_source() {
        let ohos = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!ohos.contains("design D12"));
        assert!(ohos.contains("create_lifecycle_handle"));
        assert!(ohos.contains("returns unit") || ohos.contains("return unit"));
        assert!(ohos.contains("NAPI"));
    }

    /// Source assertion for `load_debug_env_file` helper usage and log semantics.
    /// # Brief: missing files are silent, session dir absence logs debug, read/parse
    /// failures warn with path and never log `.env` values.
    #[test]
    fn ut_load_debug_env_file_uses_helpers_source() {
        let launch = include_str!("launch_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = launch.find("fn load_debug_env_file()").unwrap();
        let end = launch[start..]
            .find("/// Registers a bridge plugin")
            .unwrap()
            + start;
        let body = &launch[start..end];
        assert!(body.contains("read_env_file(&env_file)"));
        assert!(body.contains("parse_env_file_error(&env_file"));
        assert!(body.contains(
            "tracing::debug!(\"debug .env skipped: session cache directory is unavailable\")"
        ));
        assert!(body.contains("Ok(None) => return"));
        assert!(body.contains("tracing::warn!(\"{err}\")"));
        for line in body.lines().filter(|line| line.contains("tracing::")) {
            assert!(
                !line.contains("value"),
                "log line must not contain values: {line}"
            );
        }
    }

    fn temp_env_path(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "dioxus-ohos-boot-{}-{label}.env",
            std::process::id()
        ))
    }

    /// UT for `read_env_file` missing and content cases.
    /// # Brief: a missing file returns Ok(None) and an existing file returns its contents.
    #[test]
    fn ut_read_env_file_missing_and_content() {
        let missing = temp_env_path("missing");
        let _ = std::fs::remove_file(&missing);
        assert_eq!(read_env_file(&missing), Ok(None));

        let existing = temp_env_path("content");
        std::fs::write(&existing, "A=1\n").expect("write temp env");
        let result = read_env_file(&existing);
        let _ = std::fs::remove_file(&existing);
        assert_eq!(result, Ok(Some("A=1\n".to_string())));
    }

    /// UT for `read_env_file` read failures.
    /// # Brief: a non-NotFound read error includes the file path and reason.
    #[test]
    fn ut_read_env_file_error_includes_path() {
        let invalid_utf8 = temp_env_path("invalid-utf8");
        std::fs::write(&invalid_utf8, [0xff, 0xfe]).expect("write invalid utf8");
        let result = read_env_file(&invalid_utf8);
        let _ = std::fs::remove_file(&invalid_utf8);
        let message = result.expect_err("invalid UTF-8 should fail");
        let path = invalid_utf8.display().to_string();
        assert!(
            message.starts_with(&format!("failed to read the debug .env file '{path}': ")),
            "unexpected: {message}"
        );
    }

    /// UT for `parse_env_file_error`.
    /// # Brief: the formatted error includes the path and underlying parse reason.
    #[test]
    fn ut_parse_env_file_error_includes_path() {
        assert_eq!(
            parse_env_file_error(std::path::Path::new("/tmp/.env"), "bad"),
            "failed to parse the debug .env file '/tmp/.env': bad"
        );
    }
}
