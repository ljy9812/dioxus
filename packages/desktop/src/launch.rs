use crate::Config;
use crate::{
    app::App,
    ipc::{IpcMethod, UserWindowEvent},
};
use dioxus_core::*;
#[cfg(target_os = "windows")]
use dioxus_document::eval;
use std::any::Any;
use tao::event::{Event, StartCause, WindowEvent};

/// Launch the WebView and run the event loop, with configuration and root props.
///
/// This will block the main thread, and *must* be spawned on the main thread. This function does not assume any runtime
/// and is equivalent to calling launch_with_props with the tokio feature disabled.
pub fn launch_virtual_dom_blocking(virtual_dom: VirtualDom, mut desktop_config: Config) -> ! {
    let mut custom_event_handler = desktop_config.custom_event_handler.take();
    let (event_loop, mut app) = App::new(desktop_config, virtual_dom);

    event_loop.run(move |window_event, event_loop, control_flow| {
        // Set the control flow and check if any events need to be handled in the app itself
        app.tick(&window_event);

        if let Some(ref mut f) = custom_event_handler {
            f(&window_event, event_loop)
        }

        match window_event {
            Event::NewEvents(StartCause::Init) => app.handle_start_cause_init(),
            #[cfg(debug_assertions)]
            Event::LoopDestroyed => app.handle_loop_destroyed(),
            Event::WindowEvent {
                event, window_id, ..
            } => match event {
                WindowEvent::CloseRequested => app.handle_close_requested(window_id),
                WindowEvent::Destroyed { .. } => app.window_destroyed(window_id),
                WindowEvent::Resized(new_size) => app.resize_window(window_id, new_size),
                _ => {}
            },

            Event::UserEvent(event) => match event {
                UserWindowEvent::Poll(id) => app.poll_vdom(id),
                UserWindowEvent::NewWindow => app.handle_new_window(),
                UserWindowEvent::CloseWindow(id) => app.handle_close_requested(id),
                UserWindowEvent::Shutdown => app.control_flow = tao::event_loop::ControlFlow::Exit,

                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                UserWindowEvent::GlobalHotKeyEvent(evnt) => app.handle_global_hotkey(evnt),

                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                UserWindowEvent::MudaMenuEvent(evnt) => app.handle_menu_event(evnt),

                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                UserWindowEvent::TrayMenuEvent(evnt) => app.handle_tray_menu_event(evnt),

                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
                UserWindowEvent::TrayIconEvent(evnt) => app.handle_tray_icon_event(evnt),

                #[cfg(all(feature = "devtools", debug_assertions))]
                UserWindowEvent::HotReloadEvent(msg) => app.handle_hot_reload_msg(msg),

                // Windows-only drag-n-drop fix events. We need to call the interpreter drag-n-drop code.
                #[cfg(target_os = "windows")]
                UserWindowEvent::WindowsDragDrop(id) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            eval("window.interpreter.handleWindowsDragDrop();");
                        });
                    }
                }
                #[cfg(target_os = "windows")]
                UserWindowEvent::WindowsDragLeave(id) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            eval("window.interpreter.handleWindowsDragLeave();");
                        });
                    }
                }
                #[cfg(target_os = "windows")]
                UserWindowEvent::WindowsDragOver(id, x_pos, y_pos) => {
                    if let Some(webview) = app.webviews.get(&id) {
                        webview.dom.in_scope(ScopeId::ROOT, || {
                            let e = eval(
                                r#"
                                    const xPos = await dioxus.recv();
                                    const yPos = await dioxus.recv();
                                    window.interpreter.handleWindowsDragOver(xPos, yPos)
                                    "#,
                            );

                            _ = e.send(x_pos);
                            _ = e.send(y_pos);
                        });
                    }
                }

                UserWindowEvent::Ipc { id, msg } => match msg.method() {
                    IpcMethod::Initialize => app.handle_initialize_msg(id),
                    IpcMethod::UserEvent => {}
                    IpcMethod::Query => app.handle_query_msg(msg, id),
                    IpcMethod::BrowserOpen => app.handle_browser_open(msg),
                    IpcMethod::Other(_) => {}
                },
            },
            _ => {}
        }

        *control_flow = app.control_flow;
    })
}

/// Launches the WebView and runs the event loop, with configuration and root props.
pub fn launch_virtual_dom(virtual_dom: VirtualDom, desktop_config: Config) -> ! {
    #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
    {
        if let std::result::Result::Ok(handle) = tokio::runtime::Handle::try_current() {
            if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::CurrentThread {
                tracing::error!(
                    "the tokio current-thread runtime does not work with dioxus event handling; falling back to blocking desktop launch"
                );
                launch_virtual_dom_blocking(virtual_dom, desktop_config);
            } else {
                launch_virtual_dom_blocking(virtual_dom, desktop_config);
            }
        } else {
            match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                std::result::Result::Ok(rt) => {
                    rt.block_on(
                        async move { launch_virtual_dom_blocking(virtual_dom, desktop_config) },
                    )
                }
                std::result::Result::Err(err) => {
                    tracing::error!(
                        %err,
                        "failed to build tokio runtime; falling back to blocking desktop launch"
                    );
                    launch_virtual_dom_blocking(virtual_dom, desktop_config)
                }
            }
        }
    }

    #[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]
    {
        launch_virtual_dom_blocking(virtual_dom, desktop_config);
    }
}

/// Launches the WebView and runs the event loop, with configuration and root props.
pub fn launch(
    root: fn() -> Element,
    contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>,
    platform_config: Vec<Box<dyn Any>>,
) -> ! {
    let mut virtual_dom = VirtualDom::new(root);

    for context in contexts {
        virtual_dom.insert_any_root_context(context());
    }

    let platform_config = *platform_config
        .into_iter()
        .find_map(|cfg| cfg.downcast::<Config>().ok())
        .unwrap_or_default();

    launch_virtual_dom(virtual_dom, platform_config)
}

#[cfg(test)]
mod tests {
    /// Source assertion for panic-free `launch_virtual_dom` runtime selection.
    /// # Brief: the function gates the tokio branch on non-OHOS, falls back to
    /// `launch_virtual_dom_blocking` on current-thread runtimes and runtime build errors,
    /// and contains no `.unwrap()`, `unreachable!` or `assert_ne!`.
    #[test]
    fn ut_launch_virtual_dom_no_panic() {
        let source = include_str!("launch.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let start = production
            .find("pub fn launch_virtual_dom(")
            .expect("launch_virtual_dom present");
        let end = production[start..]
            .find("/// Launches the WebView and runs the event loop, with configuration and root props.\npub fn launch(")
            .map(|offset| start + offset)
            .expect("launch follows launch_virtual_dom");
        let body = &production[start..end];
        assert!(!body.contains(".unwrap()"), "body: {body}");
        assert!(!body.contains(".expect("), "body: {body}");
        assert!(!body.contains("unreachable!"), "body: {body}");
        assert!(!body.contains("assert_ne!"), "body: {body}");
        assert!(!body.contains("panic!"), "body: {body}");
        let compact: String = body
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '/')
            .collect();
        assert!(
            compact.contains("all(feature=\"tokio_runtime\",not(target_env=\"ohos\"))"),
            "body: {body}"
        );
        assert!(
            compact.contains("not(all(feature=\"tokio_runtime\",not(target_env=\"ohos\")))"),
            "body: {body}"
        );
        assert!(
            compact.contains("launch_virtual_dom_blocking"),
            "body: {body}"
        );
        assert!(
            compact.contains("RuntimeFlavor::CurrentThread"),
            "body: {body}"
        );
        assert!(compact.contains("tracing::error!("), "body: {body}");
        assert!(
            compact.contains("Builder::new_multi_thread()"),
            "body: {body}"
        );
        assert!(compact.contains("Err(err)=>"), "body: {body}");
        assert!(
            compact.contains("failedtobuildtokioruntime;fallingbacktoblockingdesktoplaunch"),
            "body: {body}"
        );
        assert!(
            compact.contains("fallingbacktoblockingdesktoplaunch"),
            "body: {body}"
        );
    }

    /// Source assertion for the Android entry trampoline in mobile.rs.
    /// # Brief: a missing `main` symbol logs and aborts instead of panicking across FFI.
    #[test]
    fn ut_mobile_start_app_no_panic_source() {
        let production = include_str!("mobile.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("panic!("), "production: {production}");
        assert!(
            production.contains("std::process::abort()"),
            "missing main symbol must abort explicitly"
        );
        assert!(
            production.contains("failed to find the `main` symbol"),
            "abort path must log a diagnostic"
        );
    }
}
