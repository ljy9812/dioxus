use super::*;
use manganis_core::OhosPluginMetadata;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

static TEST_LOCK: Mutex<()> = Mutex::new(());

type Call = (String, String, String);

fn build_ffi_invoker<F, Fut>(call: F) -> Arc<FfiInvoker>
where
    F: Fn(String, String, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    Arc::new(move |plugin: &str, method: &str, args_json: &str| {
        Box::pin(call(
            plugin.to_string(),
            method.to_string(),
            args_json.to_string(),
        ))
    })
}

fn install_ffi_invoker_with<F, Fut>(call: F)
where
    F: Fn(String, String, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    set_invoker(build_ffi_invoker(call));
}

fn block_on_ready<F: Future>(future: F) -> F::Output {
    let mut future = Box::pin(future);
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("expected the future to be immediately ready"),
    }
}

struct PendingThenReady {
    slot: Arc<Mutex<Option<Result<String, String>>>>,
}

impl Future for PendingThenReady {
    type Output = Result<String, String>;

    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        match self
            .slot
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
        {
            Some(value) => Poll::Ready(value),
            None => Poll::Pending,
        }
    }
}

const EXPECTED_MISSING_ERROR: &str = "manganis OHOS FFI invoker is not available; install one via `set_invoker` from the desktop runtime";

/// UT for the missing invoker error message.
/// # Brief: both entry points return the exact message pointing at the public `set_invoker`.
#[test]
fn ohos_invoker_missing_error_message_is_stable() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_invoker();

    let ensure_err = ensure_available().expect_err("invoker should be missing");
    assert_eq!(ensure_err, EXPECTED_MISSING_ERROR);
    assert!(ensure_err.contains("`set_invoker`"));
    assert!(!ensure_err.contains("install_ohos_ffi_invoker"));

    let invoke_err = block_on_ready(invoke_plugin_method("echo", "echo", &[]))
        .expect_err("invoker should be missing");
    assert_eq!(invoke_err, EXPECTED_MISSING_ERROR);
    assert!(!invoke_err.contains("install_ohos_ffi_invoker"));

    clear_invoker();
}

#[test]
fn ohos_invoker_set_replace_clear() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_invoker();

    install_ffi_invoker_with(|_plugin, _method, _args| async { Ok("A".to_string()) });
    assert!(is_available());
    assert_eq!(ensure_available(), Ok(()));
    assert_eq!(
        block_on_ready(invoke_plugin_method("echo", "echo", &[])),
        Ok("A".to_string())
    );

    install_ffi_invoker_with(|_plugin, _method, _args| async { Ok("B".to_string()) });
    assert_eq!(
        block_on_ready(invoke_plugin_method("echo", "echo", &[])),
        Ok("B".to_string())
    );

    clear_invoker();
    assert!(!is_available());
    assert_eq!(ensure_available(), Err(EXPECTED_MISSING_ERROR.to_string()));
    let err = block_on_ready(invoke_plugin_method("echo", "echo", &[])).unwrap_err();
    assert_eq!(err, EXPECTED_MISSING_ERROR);
    clear_invoker();
}

#[test]
fn ohos_invoker_passes_plugin_method_args() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_invoker();

    let recorded: Arc<Mutex<Option<Call>>> = Arc::new(Mutex::new(None));
    let recorded_clone = recorded.clone();
    install_ffi_invoker_with(move |plugin, method, args| {
        *recorded_clone.lock().unwrap_or_else(|e| e.into_inner()) = Some((plugin, method, args));
        async { Ok("done".to_string()) }
    });

    let args = vec!["hi".to_string(), "中文".to_string()];
    let result = block_on_ready(invoke_plugin_method("echo", "echo", &args));
    assert_eq!(result, Ok("done".to_string()));

    let recorded = recorded
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .expect("closure should have been invoked");
    assert_eq!(
        recorded,
        (
            "echo".to_string(),
            "echo".to_string(),
            r#"["hi","中文"]"#.to_string()
        )
    );

    clear_invoker();
}

#[test]
fn ohos_invoker_pending_does_not_block() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_invoker();

    let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
    let slot_clone = slot.clone();
    install_ffi_invoker_with(move |_plugin, _method, _args| PendingThenReady {
        slot: slot_clone.clone(),
    });

    let mut future = Box::pin(invoke_plugin_method("echo", "echo", &[]));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    assert_eq!(future.as_mut().poll(&mut cx), Poll::Pending);

    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ok("ok".to_string()));
    assert_eq!(
        future.as_mut().poll(&mut cx),
        Poll::Ready(Ok("ok".to_string()))
    );

    clear_invoker();
}

fn chars(codes: &[u32]) -> String {
    codes.iter().filter_map(|c| char::from_u32(*c)).collect()
}

#[test]
fn ohos_json_string_array_escaping() {
    let second = chars(&[98, 34, 99, 92, 100, 10, 9, 1]);
    let args = vec!["a".to_string(), second];
    let expected = chars(&[
        91, 34, 97, 34, 44, 34, 98, 92, 34, 99, 92, 92, 100, 92, 110, 92, 116, 92, 117, 48, 48, 48,
        49, 34, 93,
    ]);
    assert_eq!(json_string_array(&args), expected);
    assert_eq!(json_escape("中文"), "中文");
    assert_eq!(
        json_escape(&chars(&[13, 8, 12])),
        chars(&[92, 114, 92, 98, 92, 102])
    );
    assert_eq!(
        json_escape(&chars(&[31])),
        chars(&[92, 117, 48, 48, 49, 70])
    );
    assert_eq!(json_string_array(&[]), "[]");
}

#[test]
fn ohos_json_string_array_matches_arkts_parse_contract() {
    assert_eq!(json_string_array(&["ping".to_string()]), "[\"ping\"]");
    assert_eq!(
        json_string_array(&["echo".to_string(), "中文".to_string()]),
        "[\"echo\",\"中文\"]"
    );
}

#[test]
fn ohos_plugin_metadata_buffer_matches_symbol_data() {
    const META: OhosPluginMetadata = OhosPluginMetadata::new("echo", "/src/ohos");
    const BUFFER: metadata::OhosPluginMetadataBuffer =
        metadata::serialize_ohos_plugin_metadata(&META);

    let direct =
        crate::macro_helpers::serialize_symbol_data(&manganis_core::SymbolData::OhosPlugin(META));
    assert_eq!(BUFFER.as_ref(), direct.as_ref());
    assert_eq!(BUFFER.len(), 4096);

    let runtime_meta = OhosPluginMetadata::new("echo", "/src/ohos");
    let runtime_buffer = metadata::serialize_ohos_plugin_metadata(&runtime_meta);
    assert_eq!(runtime_buffer.as_ref(), BUFFER.as_ref());
}

/// UT for scalar FFI encoding.
/// # Brief: bools, integers, floats and non-finite floats encode to their wire text.
#[test]
fn ut_ohos_ffi_encode_scalars() {
    assert_eq!(true.encode_ohos_ffi(), "true");
    assert_eq!(false.encode_ohos_ffi(), "false");
    assert_eq!((-42i32).encode_ohos_ffi(), "-42");
    assert_eq!(255u8.encode_ohos_ffi(), "255");
    assert_eq!(1.5f64.encode_ohos_ffi(), "1.5");
    assert_eq!(f64::NAN.encode_ohos_ffi(), "NaN");
    assert_eq!(f64::INFINITY.encode_ohos_ffi(), "inf");
    assert_eq!(f64::NEG_INFINITY.encode_ohos_ffi(), "-inf");
    assert_eq!(Some(1.5f64).encode_ohos_ffi(), "1.5");
    assert_eq!(Some(f64::NAN).encode_ohos_ffi(), "NaN");
    assert_eq!(Some(true).encode_ohos_ffi(), "true");
    assert_eq!("raw".encode_ohos_ffi(), "raw");
    assert_eq!("raw".to_string().encode_ohos_ffi(), "raw");
}

/// UT for scalar FFI decoding.
/// # Brief: scalar wire text decodes back to the expected values including non-finite floats.
#[test]
fn ut_ohos_ffi_decode_scalars() {
    assert_eq!(i32::decode_ohos_ffi("42"), Ok(42));
    assert_eq!(bool::decode_ohos_ffi("true"), Ok(true));
    assert_eq!(i32::decode_ohos_ffi("-42"), Ok(-42));
    assert!(f64::decode_ohos_ffi("NaN")
        .map(|value| value.is_nan())
        .unwrap_or(false));
    assert_eq!(f64::decode_ohos_ffi("inf"), Ok(f64::INFINITY));
    assert_eq!(f64::decode_ohos_ffi("-inf"), Ok(f64::NEG_INFINITY));
    assert_eq!(f64::decode_ohos_ffi("1.5"), Ok(1.5));
    assert_eq!(String::decode_ohos_ffi("raw"), Ok("raw".to_string()));
    assert_eq!(<()>::decode_ohos_ffi("ignored"), Ok(()));
    assert_eq!(Option::<f64>::decode_ohos_ffi("1.5"), Ok(Some(1.5)));
    assert!(f64::decode_ohos_ffi("abc").is_err());
}

/// UT for `Option<String>` FFI encoding and decoding.
/// # Brief: string options round-trip through JSON string literals and null.
#[test]
fn ut_ohos_ffi_option_string_json_roundtrip() {
    let value = "a\"b\n".to_string();
    assert_eq!(Some(value.clone()).encode_ohos_ffi(), "\"a\\\"b\\n\"");
    assert_eq!(None::<String>.encode_ohos_ffi(), "null");
    assert_eq!(
        Option::<String>::decode_ohos_ffi("\"hi\""),
        Ok(Some("hi".to_string()))
    );
    assert_eq!(Option::<String>::decode_ohos_ffi("null"), Ok(None));
    let encoded = Some(value.clone()).encode_ohos_ffi();
    assert_eq!(Option::<String>::decode_ohos_ffi(&encoded), Ok(Some(value)));
}

/// UT for scalar `Option` FFI encoding and decoding.
/// # Brief: scalar options use plain scalar text and null.
#[test]
fn ut_ohos_ffi_option_scalars() {
    assert_eq!(Some(7i32).encode_ohos_ffi(), "7");
    assert_eq!(None::<i32>.encode_ohos_ffi(), "null");
    assert_eq!(Option::<i32>::decode_ohos_ffi("7"), Ok(Some(7)));
    assert_eq!(Option::<bool>::decode_ohos_ffi("true"), Ok(Some(true)));
    assert_eq!(Option::<i32>::decode_ohos_ffi("null"), Ok(None));
    assert!(matches!(
        Option::<f64>::decode_ohos_ffi("NaN"),
        Ok(Some(v)) if v.is_nan()
    ));
}

/// UT for `json_unescape`.
/// # Brief: escape sequences, unicode escapes and surrogate pairs decode to the original text.
#[test]
fn ut_ohos_ffi_json_unescape() {
    assert_eq!(json_unescape("a\\\"b\\n"), Ok("a\"b\n".to_string()));
    assert_eq!(json_unescape("\\u4f60\\u597d"), Ok("你好".to_string()));
    assert_eq!(json_unescape("\\uD83D\\uDE00"), Ok("😀".to_string()));
    assert_eq!(
        json_unescape("\\\\\\/\\b\\f\\r\\t"),
        Ok("\\/\u{08}\u{0c}\r\t".to_string())
    );
}

/// UT for FFI decode error handling.
/// # Brief: invalid text, malformed JSON strings and bad escapes return Err without panicking.
#[test]
fn ut_ohos_ffi_decode_errors() {
    assert!(i32::decode_ohos_ffi("abc").is_err());
    assert!(bool::decode_ohos_ffi("true ").is_err());
    assert!(Option::<String>::decode_ohos_ffi("\"hi").is_err());
    assert!(Option::<String>::decode_ohos_ffi("\"\\uD800\"").is_err());
    assert!(Option::<String>::decode_ohos_ffi("\"\\x\"").is_err());
    assert!(Option::<String>::decode_ohos_ffi("\"abc\\").is_err());
    assert!(json_unescape("\\x").is_err());
    assert!(json_unescape("abc\\").is_err());
    assert!(json_unescape("a\"b").is_err());
    assert!(json_unescape("\\uD800").is_err());
    assert!(json_unescape("\\uZZZZ").is_err());
    assert!(json_unescape("\\u12").is_err());
    assert!(json_unescape("\\uD800x").is_err());
    assert!(json_unescape("\\uD800\\x").is_err());
    assert!(json_unescape("\\uD800\\u0041").is_err());
    assert!(json_unescape("\\uDC00").is_err());
}

/// UT source guard for the missing-invoker error message.
/// # Brief: `ohos.rs` production's `not_available_error` points callers at `set_invoker`.
#[test]
fn ut_not_available_error_source_guard() {
    let production = include_str!("../ohos.rs")
        .split("#[cfg(test)]")
        .next()
        .expect("production segment");
    assert!(production.contains("fn not_available_error()"));
    assert!(production.contains("set_invoker"));
    assert!(production.contains("not available"));
}
