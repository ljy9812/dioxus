//! OpenHarmony FFI bridge plugin and runtime invoker installation.
//!
//! The ArkTS `ohos.ffi` bridge plugin maps `plugin.method` actions to the
//! generated ArkTS provider registry. The Rust side installs a global
//! asynchronous invoker so `#[manganis::ffi]` generated methods can await
//! bridge calls without blocking the N-API main thread.

#[cfg(any(target_env = "ohos", test))]
use std::future::Future;
#[cfg(any(target_env = "ohos", test))]
use std::sync::Arc;

#[cfg(any(target_env = "ohos", test))]
use manganis::ohos::FfiInvoker;

/// Build the bridge action name for a plugin method.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn ffi_bridge_action(plugin: &str, method: &str) -> String {
    format!("{plugin}.{method}")
}

/// Build an async invoker from a testable `(action, args_json)` callback.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn build_ohos_ffi_invoker<F, Fut>(call: F) -> Arc<FfiInvoker>
where
    F: Fn(String, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    Arc::new(move |plugin: &str, method: &str, args_json: &str| {
        Box::pin(call(
            ffi_bridge_action(plugin, method),
            args_json.to_string(),
        ))
    })
}

/// Install an async invoker built from `(action, args_json)` callback.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn install_ffi_invoker_with<F, Fut>(call: F)
where
    F: Fn(String, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String, String>> + Send + 'static,
{
    manganis::ohos::set_invoker(build_ohos_ffi_invoker(call));
}

#[cfg(target_env = "ohos")]
mod imp {
    use super::install_ffi_invoker_with;
    use openharmony_ability::{
        AsyncBridge, BridgeCallOptions, BridgeContextRequirement, BridgePlugin, OpenHarmonyApp,
    };

    /// Bridge plugin id shared with the generated ArkTS `ManganisFfiPlugin`.
    pub(crate) const OHOS_FFI_BRIDGE_PLUGIN_ID: &str = "ohos.ffi";

    /// Rust registration counterpart of the ArkTS `ManganisFfiPlugin`.
    pub(crate) struct ManganisFfiBridgePlugin;

    impl BridgePlugin for ManganisFfiBridgePlugin {
        type Mode = AsyncBridge;
        const ID: &'static str = OHOS_FFI_BRIDGE_PLUGIN_ID;
        const REQUIRED_CONTEXTS: &'static [BridgeContextRequirement] =
            &[BridgeContextRequirement::Ability];
    }

    /// Install (or refresh) the global OHOS FFI invoker bound to `app`.
    pub(crate) fn install_ohos_ffi_invoker(app: OpenHarmonyApp) {
        install_ffi_invoker_with(move |action: String, args_json: String| {
            let app = app.clone();
            async move {
                let bridge = app
                    .bridge()
                    .map_err(|e| format!("ohos.ffi bridge unavailable for '{action}': {e}"))?;
                bridge
                    .call_async::<ManganisFfiBridgePlugin, String, String>(
                        action.clone(),
                        args_json,
                        BridgeCallOptions::default(),
                    )
                    .await
                    .map_err(|e| format!("ohos.ffi bridge call '{action}' failed: {e}"))
            }
        });
    }
}

#[cfg(target_env = "ohos")]
pub(crate) use imp::{install_ohos_ffi_invoker, ManganisFfiBridgePlugin};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn poll_ready<F: Future>(fut: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut fut = std::pin::pin!(fut);
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("future unexpectedly pending"),
        }
    }

    #[test]
    fn ohos_ffi_invoker_async_success_action() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let seen: Arc<Mutex<Option<(String, String)>>> = Arc::new(Mutex::new(None));
        let seen_clone = seen.clone();
        install_ffi_invoker_with(move |action: String, args_json: String| {
            *seen_clone.lock().unwrap_or_else(|err| err.into_inner()) =
                Some((action.clone(), args_json.clone()));
            async move { Ok("ok".to_string()) }
        });

        let result = poll_ready(manganis::ohos::invoke_plugin_method(
            "echo",
            "echo",
            &["hi".to_string()],
        ));
        assert_eq!(result, Ok("ok".to_string()));
        let seen = seen.lock().unwrap_or_else(|err| err.into_inner()).clone();
        assert_eq!(
            seen,
            Some(("echo.echo".to_string(), "[\"hi\"]".to_string()))
        );
        manganis::ohos::clear_invoker();
    }

    #[test]
    fn ohos_ffi_invoker_async_failure() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        install_ffi_invoker_with(move |_action: String, _args_json: String| async move {
            Err("boom".to_string())
        });

        let result = poll_ready(manganis::ohos::invoke_plugin_method(
            "echo",
            "echo",
            &["hi".to_string()],
        ));
        assert_eq!(result, Err("boom".to_string()));
        manganis::ohos::clear_invoker();
    }

    #[test]
    fn ohos_ffi_invoker_is_nonblocking() {
        let source = include_str!("ffi_ohos.rs");
        let start = source
            .find("mod imp {")
            .expect("expected OHOS invoker module");
        let end = source[start..]
            .find("#[cfg(test)]")
            .map(|offset| start + offset)
            .expect("expected test module");
        let invoker_source = &source[start..end];
        let forbidden = ["block", "_on"].concat();
        assert!(
            !invoker_source.contains(&forbidden),
            "OHOS invoker path must not synchronously wait on the main thread"
        );
    }

    #[test]
    fn ffi_bridge_action_mapping() {
        assert_eq!(ffi_bridge_action("echo", "echo"), "echo.echo");
    }

    /// Source assertion for ffi_ohos dead-code hygiene.
    /// # Brief: production has no `allow(dead_code)`, and the OHOS invoker path is built
    /// through `install_ffi_invoker_with` so the helpers are used in production.
    #[test]
    fn ut_ffi_ohos_no_dead_code_allow() {
        let production = include_str!("ffi_ohos.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(
            !production.contains("allow(dead_code)"),
            "production: {production}"
        );
        assert!(!production.contains("#[allow("), "production: {production}");
        assert!(
            production
                .contains("install_ffi_invoker_with(move |action: String, args_json: String|"),
            "OHOS invoker must use the shared helper"
        );
    }
}
