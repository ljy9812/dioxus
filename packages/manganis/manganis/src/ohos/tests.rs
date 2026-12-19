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

#[test]
fn ohos_invoker_set_replace_clear() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    clear_invoker();

    install_ffi_invoker_with(|_plugin, _method, _args| async { Ok("A".to_string()) });
    assert!(is_available());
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
    assert_eq!(ensure_available(), Err(not_available_error()));
    let err = block_on_ready(invoke_plugin_method("echo", "echo", &[])).unwrap_err();
    assert!(err.contains("not available"), "unexpected error: {err}");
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
