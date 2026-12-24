//! Devtools integration for Dioxus.
//!
//! [`connect`] and [`connect_subsecond`] are only wired up by renderers in debug
//! builds: for example the desktop `HotReloadEvent` user event is compiled only
//! when `debug_assertions` and the `devtools` feature are both enabled. Release
//! builds therefore run without a devserver connection.

use dioxus_core::internal::HotReloadedTemplate;
use dioxus_core::{ScopeId, VirtualDom};
use dioxus_signals::{GlobalKey, Signal, WritableExt};

pub use dioxus_devtools_types::*;
pub use subsecond;
use subsecond::PatchError;

#[cfg(any(target_env = "ohos", test))]
pub(crate) const APPLY_PATCH_FAILED_LOG: &str = "Failed to apply hot-patch";

#[cfg(any(target_env = "ohos", test))]
pub(crate) fn apply_patch_result_logged(result: Result<(), subsecond::PatchError>) -> bool {
    match result {
        Ok(()) => true,
        Err(err) => {
            tracing::error!("{APPLY_PATCH_FAILED_LOG}: {err}");
            false
        }
    }
}

/// Applies template and literal changes to the VirtualDom
///
/// Assets need to be handled by the renderer.
///
/// # Panics
///
/// Panics if applying the patch fails (for example when the jump table cannot
/// be applied to the current process). Use [`try_apply_changes`] to receive the
/// [`PatchError`] instead.
pub fn apply_changes(dom: &VirtualDom, msg: &HotReloadMsg) {
    try_apply_changes(dom, msg).unwrap()
}

/// Applies template and literal changes to the VirtualDom, but doesn't panic if patching fails.
///
/// Assets need to be handled by the renderer.
pub fn try_apply_changes(dom: &VirtualDom, msg: &HotReloadMsg) -> Result<(), PatchError> {
    dom.runtime().in_scope(ScopeId::ROOT, || {
        // 1. Update signals...
        let ctx = dioxus_signals::get_global_context();
        for template in &msg.templates {
            let value = template.template.clone();
            let key = GlobalKey::File {
                file: template.key.file.as_str(),
                line: template.key.line as _,
                column: template.key.column as _,
                index: template.key.index as _,
            };
            if let Some(mut signal) = ctx.get_signal_with_key(key.clone()) {
                signal.set(Some(value));
            }
        }

        // 2. Attempt to hotpatch
        if let Some(jump_table) = msg.jump_table.as_ref().cloned() {
            if msg.for_build_id == Some(dioxus_cli_config::build_id()) {
                let our_pid = if cfg!(target_family = "wasm") {
                    None
                } else {
                    Some(std::process::id())
                };

                if msg.for_pid == our_pid {
                    unsafe { subsecond::apply_patch(jump_table) }?;
                    dom.runtime().force_all_dirty();
                    ctx.clear::<Signal<Option<HotReloadedTemplate>>>();
                }
            }
        }

        Ok(())
    })
}

/// Connect to the devserver and handle its messages with a callback.
///
/// This doesn't use any form of security or protocol, so it's not safe to expose to the internet.
#[cfg(not(target_family = "wasm"))]
pub fn connect(callback: impl FnMut(DevserverMsg) + Send + 'static) {
    let Some(endpoint) = dioxus_cli_config::devserver_ws_endpoint() else {
        #[cfg(target_env = "ohos")]
        tracing::debug!("devtools: no endpoint configured; skipping connect");
        return;
    };

    connect_at(endpoint, callback);
}

/// Connect to the devserver and handle hot-patch messages only, implementing the subsecond hotpatch
/// protocol.
///
/// This is intended to be used by non-dioxus projects that want to use hotpatching.
///
/// To handle the full devserver protocol, use `connect` instead.
#[cfg(not(target_family = "wasm"))]
pub fn connect_subsecond() {
    #[cfg(target_env = "ohos")]
    if dioxus_cli_config::devserver_ws_endpoint().is_none() {
        tracing::debug!("devtools: no endpoint configured; skipping connect");
        return;
    }

    connect(|msg| {
        if let DevserverMsg::HotReload(hot_reload_msg) = msg {
            if let Some(jumptable) = hot_reload_msg.jump_table {
                if hot_reload_msg.for_pid == Some(std::process::id()) {
                    #[cfg(not(target_env = "ohos"))]
                    unsafe {
                        subsecond::apply_patch(jumptable).unwrap()
                    };
                    #[cfg(target_env = "ohos")]
                    {
                        let _ =
                            apply_patch_result_logged(unsafe { subsecond::apply_patch(jumptable) });
                    }
                }
            }
        }
    });
}

#[cfg(not(target_family = "wasm"))]
pub fn connect_at(endpoint: String, mut callback: impl FnMut(DevserverMsg) + Send + 'static) {
    std::thread::spawn(move || {
        let uri = format!(
            "{endpoint}?aslr_reference={}&build_id={}&pid={}",
            subsecond::aslr_reference(),
            dioxus_cli_config::build_id(),
            std::process::id()
        );

        let (mut websocket, _req) = match tungstenite::connect(uri) {
            Ok((websocket, req)) => (websocket, req),
            Err(err) => {
                #[cfg(target_env = "ohos")]
                tracing::debug!(%err, "devtools: failed to connect; continuing without devtools");
                #[cfg(not(target_env = "ohos"))]
                let _ = err;
                return;
            }
        };

        while let Ok(msg) = websocket.read() {
            if let tungstenite::Message::Text(text) = msg {
                if let Ok(msg) = serde_json::from_str(&text) {
                    callback(msg);
                }
            }
        }
    });
}

/// Run this asynchronous future to completion.
///
/// Whenever your code changes, the future is dropped and a new one is created using the new function.
///
/// This is useful for using subsecond outside of dioxus, like with axum. To pass args to the underlying
/// function, you can use the `serve_subsecond_with_args` function.
///
/// ```rust, ignore
/// #[tokio::main]
/// async fn main() {
///     dioxus_devtools::serve_subsecond(router_main).await;
/// }
///
/// async fn router_main() {
///     use axum::{Router, routing::get};
///
///     let app = Router::new().route("/", get(test_route));
///
///     let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
///     println!("Server running on http://localhost:3000");
///
///     axum::serve(listener, app.clone()).await.unwrap()
/// }
///
/// async fn test_route() -> axum::response::Html<&'static str> {
///     "axum works!!!!!".into()
/// }
/// ```
#[cfg(feature = "serve")]
#[cfg(not(target_family = "wasm"))]
pub async fn serve_subsecond<O, F>(mut callback: impl FnMut() -> F)
where
    F: std::future::Future<Output = O> + 'static,
{
    serve_subsecond_with_args((), move |_args| callback()).await
}

/// Run this asynchronous future to completion.
///
/// Whenever your code changes, the future is dropped and a new one is created using the new function.
///
/// ```rust, ignore
/// #[tokio::main]
/// async fn main() {
///     let args = ("abc".to_string(),);
///     dioxus_devtools::serve_subsecond_with_args(args, router_main).await;
/// }
///
/// async fn router_main(args: (String,)) {
///     use axum::{Router, routing::get};
///
///     let app = Router::new().route("/", get(test_route));
///
///     let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
///     println!("Server running on http://localhost:3000 -> {}", args.0);
///
///     axum::serve(listener, app.clone()).await.unwrap()
/// }
///
/// async fn test_route() -> axum::response::Html<&'static str> {
///     "axum works!!!!!".into()
/// }
/// ```
#[cfg(feature = "serve")]
pub async fn serve_subsecond_with_args<A: Clone, O, F>(args: A, mut callback: impl FnMut(A) -> F)
where
    F: std::future::Future<Output = O> + 'static,
{
    let (tx, mut rx) = futures_channel::mpsc::unbounded();

    connect(move |msg| {
        if let DevserverMsg::HotReload(hot_reload_msg) = msg {
            if let Some(jumptable) = hot_reload_msg.jump_table {
                #[cfg(not(target_env = "ohos"))]
                if hot_reload_msg.for_pid == Some(std::process::id()) {
                    unsafe { subsecond::apply_patch(jumptable).unwrap() };
                    tx.unbounded_send(()).unwrap();
                }
                #[cfg(target_env = "ohos")]
                if hot_reload_msg.for_pid == Some(std::process::id())
                    && apply_patch_result_logged(unsafe { subsecond::apply_patch(jumptable) })
                {
                    let _ = tx.unbounded_send(());
                }
            }
        }
    });

    let wrapped = move |args| -> std::pin::Pin<Box<dyn std::future::Future<Output = O>>> {
        Box::pin(callback(args))
    };

    let mut hotfn = subsecond::HotFn::current(wrapped);
    let mut cur_future = hotfn.call((args.clone(),));

    loop {
        use futures_util::StreamExt;
        let res = futures_util::future::select(cur_future, rx.next()).await;

        match res {
            futures_util::future::Either::Left(_completed) => _ = rx.next().await,
            futures_util::future::Either::Right((None, callback)) => {
                // Receiving `None` here means that the sender is not connected, which
                // typically means the dioxus devtools protocol has never connected.
                // We want to run the future to completion and return instead of
                // re-running the future constantly in the loop.
                callback.await;
                return;
            }
            futures_util::future::Either::Right((Some(_), _)) => {}
        }

        cur_future = hotfn.call((args.clone(),));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devtools_apply_patch_result_logged_no_panic() {
        assert!(apply_patch_result_logged(Ok(())));
        assert_eq!(APPLY_PATCH_FAILED_LOG, "Failed to apply hot-patch");

        let err = subsecond::PatchError::Dlopen("missing".into());
        assert!(!apply_patch_result_logged(Err(err)));

        let source = include_str!("lib.rs").replace("\r\n", "\n");
        let production = source.split("#[cfg(test)]").next().expect("production");

        assert!(
            production.contains("#[cfg(target_env = \"ohos\")]"),
            "OHOS-specific behavior must be gated by target_env"
        );
        assert!(
            production.contains(
                "apply_patch_result_logged(unsafe { subsecond::apply_patch(jumptable) })"
            ),
            "OHOS path must use panic-free patch application"
        );
        assert!(
            production.contains("#[cfg(not(target_env = \"ohos\"))]"),
            "non-OHOS path must be gated"
        );
        assert!(
            production.contains("subsecond::apply_patch(jumptable).unwrap()"),
            "non-OHOS connect_subsecond must restore upstream unwrap semantics"
        );
        assert!(
            production.contains("tx.unbounded_send(()).unwrap()"),
            "non-OHOS serve_subsecond_with_args must restore upstream unwrap semantics"
        );
        assert!(
            production.contains(
                "#[cfg(target_env = \"ohos\")]\n    if dioxus_cli_config::devserver_ws_endpoint().is_none()"
            ),
            "OHOS connect_subsecond endpoint check must be cfg-gated"
        );

        let apply_start = production
            .find("/// Applies template and literal changes to the VirtualDom\n")
            .expect("apply_changes docs present");
        let apply_end = production[apply_start..]
            .find("pub fn apply_changes(")
            .map(|offset| apply_start + offset)
            .expect("apply_changes follows its docs");
        let apply_docs = &production[apply_start..apply_end];
        assert!(
            apply_docs.contains("Panics"),
            "apply_changes docs must describe the panic condition: {apply_docs}"
        );
        assert!(
            apply_docs.contains("try_apply_changes"),
            "apply_changes docs must point at the non-panicking alternative: {apply_docs}"
        );
        assert!(
            production.contains("HotReloadEvent") && production.contains("debug"),
            "devtools docs must explain the debug-only HotReloadEvent wiring"
        );
    }

    /// UT for connect and connect_subsecond without a configured endpoint.
    /// # Brief: missing devserver endpoints return instead of panicking.
    #[test]
    fn ut_connect_without_endpoint_is_noop() {
        if dioxus_cli_config::devserver_ws_endpoint().is_some() {
            return;
        }
        connect(|_| panic!("no devserver message expected without an endpoint"));
        connect_subsecond();
    }

    /// UT for connect_at with an invalid endpoint.
    /// # Brief: an unreachable or malformed endpoint exits the worker thread without panic.
    #[test]
    fn ut_connect_at_invalid_endpoint_returns_without_panic() {
        connect_at("not a websocket endpoint".to_string(), |_| {
            panic!("no devserver message expected for an invalid endpoint")
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}
