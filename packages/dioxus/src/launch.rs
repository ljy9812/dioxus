#![allow(clippy::new_without_default)]
use dioxus_core::{Element, LaunchConfig};
use std::any::Any;

use crate::prelude::*;

/// Launch your Dioxus application with the given root component, context and config.
/// The platform will be determined from cargo features.
///
/// For a builder API, see `LaunchBuilder` defined in the `dioxus` crate.
///
/// # Feature selection
///
/// - `web`: Enables the web platform.
/// - `desktop`: Enables the desktop platform.
/// - `mobile`: Enables the mobile (ios + android webview) platform.
/// - `server`: Enables the server (axum + server-side-rendering) platform.
/// - `liveview`: Enables the liveview (websocke) platform.
/// - `native`: Enables the native (wgpu + winit renderer) platform.
///
/// Currently `native` is its own platform that is not compatible with desktop or mobile since it
/// unifies both platforms into one. If "desktop" and "native" are enabled, then the native renderer
/// will be used.
///
/// # Feature priority
///
/// If multiple renderers are enabled, the order of priority goes:
///
/// `native > desktop > mobile > web > server > liveview`
///
/// 1. `native` — selected when the `native` feature is enabled.
/// 2. `desktop` — selected when the `desktop` feature is enabled.
/// 3. `mobile` — selected when the `mobile` feature is enabled.
/// 4. `web` — selected when the `web` feature is enabled.
/// 5. `server` — selected when the `server` feature is enabled.
/// 6. `liveview` — selected when the `liveview` feature is enabled.
///
/// However, we don't recommend enabling multiple renderers at the same time due to feature conflicts
/// and bloating of the binary size.
///
/// # Return behavior
///
/// On desktop, mobile, web, server, liveview, and native platforms the selected platform
/// launcher diverges. On OpenHarmony (OHOS) `launch` returns unit after the NAPI ability
/// callback has been registered: the tao event loop is driven by the ability lifecycle
/// instead of blocking, so callers return to the NAPI ability callback rather than never
/// returning.
///
/// # Example
/// ```rust, no_run
/// use dioxus::prelude::*;
///
/// fn main() {
///     dioxus::launch(app);
/// }
///
/// fn app() -> Element {
///     rsx! {
///         div { "Hello, world!" }
///     }
/// }
/// ```
pub fn launch(app: fn() -> Element) {
    #[allow(deprecated)]
    LaunchBuilder::new().launch(app)
}

/// Formats the fullstack server URL from the CLI devserver address.
///
/// `Some(addr)` formats as `http://{addr}` (IPv6 socket addresses keep their `[..]` brackets);
/// `None` falls back to `http://127.0.0.1:8080`.
#[cfg(any(feature = "fullstack", test))]
fn server_url_from_devserver(addr: Option<std::net::SocketAddr>) -> String {
    match addr {
        Some(addr) => format!("http://{addr}"),
        None => "http://127.0.0.1:8080".to_string(),
    }
}

/// Formats the fullstack server URL from the `DIOXUS_DEVSERVER_IP`/`DIOXUS_DEVSERVER_PORT`
/// environment values when the `cli-config` feature is unavailable.
///
/// Missing values fall back to `127.0.0.1` and `8080` independently.
#[cfg(any(feature = "fullstack", test))]
fn server_url_from_env(ip: Option<&str>, port: Option<&str>) -> String {
    format!(
        "http://{}:{}",
        ip.unwrap_or("127.0.0.1"),
        port.unwrap_or("8080")
    )
}

/// Resolves the fullstack devserver URL, reusing `dioxus_cli_config::devserver_raw_addr()`
/// when the `cli-config` feature is enabled.
///
/// With `cli-config`, OHOS/Android always resolve to `127.0.0.1:<port|8080>` through
/// `devserver_raw_addr()`, while desktops need both `DIOXUS_DEVSERVER_IP` and
/// `DIOXUS_DEVSERVER_PORT` set (otherwise `None` falls back to `http://127.0.0.1:8080`).
/// Without `cli-config`, the environment variables are read directly with the same defaults.
#[cfg(any(feature = "fullstack", test))]
fn resolve_devserver_url() -> String {
    #[cfg(feature = "cli-config")]
    {
        server_url_from_devserver(dioxus_cli_config::devserver_raw_addr())
    }
    #[cfg(not(feature = "cli-config"))]
    {
        server_url_from_env(
            std::env::var("DIOXUS_DEVSERVER_IP").ok().as_deref(),
            std::env::var("DIOXUS_DEVSERVER_PORT").ok().as_deref(),
        )
    }
}

/// Launches the desktop/mobile webview runtime and normalizes its return type.
///
/// On desktop targets `dioxus_desktop::launch::launch` diverges, while on OHOS it returns unit
/// after registering the NAPI ability callback. Wrapping the call keeps
/// `LaunchBuilder::launch` warning-free on both targets without a file-level
/// `allow(unused)` attribute.
#[cfg(any(feature = "desktop", feature = "mobile"))]
fn launch_dioxus_desktop(
    app: fn() -> Element,
    contexts: Vec<ContextFn>,
    configs: Vec<Box<dyn Any>>,
) {
    dioxus_desktop::launch::launch(app, contexts, configs)
}

/// A builder for a fullstack app.
#[must_use]
pub struct LaunchBuilder {
    platform: KnownPlatform,
    contexts: Vec<ContextFn>,
    configs: Vec<Box<dyn Any>>,
}

pub type LaunchFn = fn(fn() -> Element, Vec<ContextFn>, Vec<Box<dyn Any>>);

/// A context function is a Send and Sync closure that returns a boxed trait object
pub type ContextFn = Box<dyn Fn() -> Box<dyn Any> + Send + Sync + 'static>;

enum KnownPlatform {
    Web,
    Desktop,
    Mobile,
    Server,
    Liveview,
    Native,
    Other(LaunchFn),
}

#[allow(clippy::redundant_closure)] // clippy doesn't understand our coercion to fn
impl LaunchBuilder {
    /// Create a new builder for your application. This will create a launch configuration for the current platform based on the features enabled on the `dioxus` crate.
    // If you aren't using a third party renderer and this is not a docs.rs build, generate a warning about no renderer being enabled
    #[cfg_attr(
        all(not(any(
            docsrs,
            feature = "third-party-renderer",
            feature = "liveview",
            feature = "desktop",
            feature = "mobile",
            feature = "web",
            feature = "fullstack",
        ))),
        deprecated(
            note = "No renderer is enabled. You must enable a renderer feature on the dioxus crate before calling the launch function.\nAdd `web`, `desktop`, `mobile`, or `fullstack` to the `features` of dioxus field in your Cargo.toml.\n# Example\n```toml\n# ...\n[dependencies]\ndioxus = { version = \"0.5.0\", features = [\"web\"] }\n# ...\n```"
        )
    )]
    pub fn new() -> LaunchBuilder {
        let platform = if cfg!(feature = "native") {
            KnownPlatform::Native
        } else if cfg!(feature = "desktop") {
            KnownPlatform::Desktop
        } else if cfg!(feature = "mobile") {
            KnownPlatform::Mobile
        } else if cfg!(feature = "web") {
            KnownPlatform::Web
        } else if cfg!(feature = "server") {
            KnownPlatform::Server
        } else if cfg!(feature = "liveview") {
            KnownPlatform::Liveview
        } else {
            panic!("No platform feature enabled. Please enable one of the following features: liveview, desktop, mobile, web, tui, fullstack to use the launch API.")
        };

        LaunchBuilder {
            platform,
            contexts: Vec::new(),
            configs: Vec::new(),
        }
    }

    /// Launch your web application.
    #[cfg(feature = "web")]
    #[cfg_attr(docsrs, doc(cfg(feature = "web")))]
    pub fn web() -> LaunchBuilder {
        LaunchBuilder {
            platform: KnownPlatform::Web,
            contexts: Vec::new(),
            configs: Vec::new(),
        }
    }

    /// Launch your desktop application.
    #[cfg(feature = "desktop")]
    #[cfg_attr(docsrs, doc(cfg(feature = "desktop")))]
    pub fn desktop() -> LaunchBuilder {
        LaunchBuilder {
            platform: KnownPlatform::Desktop,
            contexts: Vec::new(),
            configs: Vec::new(),
        }
    }

    /// Launch your fullstack axum server.
    #[cfg(all(feature = "fullstack", feature = "server"))]
    #[cfg_attr(docsrs, doc(cfg(all(feature = "fullstack", feature = "server"))))]
    pub fn server() -> LaunchBuilder {
        LaunchBuilder {
            platform: KnownPlatform::Server,
            contexts: Vec::new(),
            configs: Vec::new(),
        }
    }

    /// Launch your fullstack application.
    #[cfg(feature = "mobile")]
    #[cfg_attr(docsrs, doc(cfg(feature = "mobile")))]
    pub fn mobile() -> LaunchBuilder {
        LaunchBuilder {
            platform: KnownPlatform::Mobile,
            contexts: Vec::new(),
            configs: Vec::new(),
        }
    }

    /// Provide a custom launch function for your application.
    ///
    /// Useful for third party renderers to tap into the launch builder API without having to reimplement it.
    ///
    /// # Example
    /// ```rust, no_run
    /// use dioxus::prelude::*;
    /// use std::any::Any;
    ///
    /// #[derive(Default)]
    /// struct Config;
    ///
    /// fn my_custom_launcher(root: fn() -> Element, contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>, cfg: Vec<Box<dyn Any>>) {
    ///     println!("launching with root: {:?}", root());
    ///     loop {
    ///         println!("running...");
    ///     }
    /// }
    ///
    /// fn app() -> Element {
    ///     rsx! {
    ///         div { "Hello, world!" }
    ///     }
    /// }
    ///
    /// dioxus::LaunchBuilder::custom(my_custom_launcher).launch(app);
    /// ```
    pub fn custom(launch_fn: LaunchFn) -> LaunchBuilder {
        LaunchBuilder {
            platform: KnownPlatform::Other(launch_fn),
            contexts: vec![],
            configs: Vec::new(),
        }
    }

    /// Inject state into the root component's context that is created on the thread that the app is launched on.
    ///
    /// # Example
    /// ```rust, no_run
    /// use dioxus::prelude::*;
    /// use std::any::Any;
    ///
    /// #[derive(Default)]
    /// struct MyState {
    ///     value: i32,
    /// }
    ///
    /// fn app() -> Element {
    ///     rsx! {
    ///         div { "Hello, world!" }
    ///     }
    /// }
    ///
    /// dioxus::LaunchBuilder::new()
    ///     .with_context_provider(|| Box::new(MyState { value: 42 }))
    ///     .launch(app);
    /// ```
    pub fn with_context_provider(
        mut self,
        state: impl Fn() -> Box<dyn Any> + Send + Sync + 'static,
    ) -> Self {
        self.contexts.push(Box::new(state));
        self
    }

    /// Inject state into the root component's context.
    ///
    /// # Example
    /// ```rust, no_run
    /// use dioxus::prelude::*;
    /// use std::any::Any;
    ///
    /// #[derive(Clone)]
    /// struct MyState {
    ///     value: i32,
    /// }
    ///
    /// fn app() -> Element {
    ///     rsx! {
    ///         div { "Hello, world!" }
    ///     }
    /// }
    ///
    /// dioxus::LaunchBuilder::new()
    ///     .with_context(MyState { value: 42 })
    ///     .launch(app);
    /// ```
    pub fn with_context(mut self, state: impl Any + Clone + Send + Sync + 'static) -> Self {
        self.contexts
            .push(Box::new(move || Box::new(state.clone())));
        self
    }

    /// Provide a platform-specific config to the builder.
    ///
    /// # Example
    /// ```rust, no_run
    /// use dioxus::prelude::*;
    /// use dioxus_desktop::{Config, WindowBuilder};
    ///
    /// fn app() -> Element {
    ///     rsx! {
    ///         div { "Hello, world!" }
    ///     }
    /// }
    ///
    /// dioxus::LaunchBuilder::new()
    ///    .with_cfg(desktop! {
    ///        Config::new().with_window(
    ///            WindowBuilder::new()
    ///                .with_title("My App")
    ///        )
    ///     })
    ///     .launch(app);
    /// ```
    pub fn with_cfg(mut self, config: impl LaunchConfig) -> Self {
        self.configs.push(Box::new(config));
        self
    }

    /// Launch your application.
    ///
    /// On OpenHarmony (OHOS) this returns unit after registering the NAPI ability callback
    /// through the mobile launch path; on other platforms the platform launcher diverges.
    /// See [`launch`] for details.
    #[allow(clippy::diverging_sub_expression)]
    pub fn launch(self, app: fn() -> Element) {
        let Self {
            platform,
            contexts,
            configs,
        } = self;

        // Make sure to turn on the logger if the user specified the logger feaature
        #[cfg(feature = "logger")]
        dioxus_logger::initialize_default();

        // Set any flags if we're running under fullstack
        #[cfg(feature = "fullstack")]
        {
            use dioxus_fullstack::{get_server_url, set_server_url};

            // Make sure to set the server_fn endpoint if the user specified the fullstack feature
            // We only set this on native targets. The URL reuses
            // `dioxus_cli_config::devserver_raw_addr()` when `cli-config` is enabled and falls back
            // to `http://127.0.0.1:8080` when no devserver address is available.
            #[cfg(any(feature = "desktop", feature = "mobile", feature = "native"))]
            if get_server_url().is_empty() {
                set_server_url(resolve_devserver_url().leak());
            }

            // If there is a base path set, call server functions from that base path
            #[cfg(feature = "web")]
            if let Some(base_path) = dioxus_cli_config::base_path() {
                let base_path = base_path.trim_matches('/');
                set_server_url(format!("{}/{}", get_server_url(), base_path).leak());
            }
        }

        // If native is specified, we override the webview launcher
        #[cfg(feature = "native")]
        if matches!(platform, KnownPlatform::Native) {
            return dioxus_native::launch_cfg(app, contexts, configs);
        }

        #[cfg(feature = "mobile")]
        if matches!(platform, KnownPlatform::Mobile) {
            return launch_dioxus_desktop(app, contexts, configs);
        }

        #[cfg(feature = "desktop")]
        if matches!(platform, KnownPlatform::Desktop) {
            return launch_dioxus_desktop(app, contexts, configs);
        }

        #[cfg(feature = "server")]
        if matches!(platform, KnownPlatform::Server) {
            return dioxus_server::launch_cfg(app, contexts, configs);
        }

        #[cfg(feature = "web")]
        if matches!(platform, KnownPlatform::Web) {
            return dioxus_web::launch::launch(app, contexts, configs);
        }

        #[cfg(feature = "liveview")]
        if matches!(platform, KnownPlatform::Liveview) {
            return dioxus_liveview::launch::launch(app, contexts, configs);
        }

        // If the platform is not one of the above, then we assume it's a custom platform
        if let KnownPlatform::Other(launch_fn) = platform {
            return launch_fn(app, contexts, configs);
        }

        // If we're here, then we have no platform feature enabled and third-party-renderer is enabled
        if cfg!(feature = "third-party-renderer") {
            panic!("No first party renderer feature enabled. It looks like you are trying to use a third party renderer. You will need to use the launch function from the third party renderer crate.");
        }

        panic!("No platform feature enabled. Please enable one of the following features: liveview, desktop, mobile, web, tui, fullstack to use the launch API.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use std::sync::Mutex;

    /// Serializes tests that read or mutate the `DIOXUS_DEVSERVER_*` environment variables.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn parse_addr(addr: &str) -> Option<SocketAddr> {
        Some(addr.parse().expect("test socket address should parse"))
    }

    /// UT for `server_url_from_devserver`.
    /// # Brief: IPv4, IPv6 and default fallback URLs are formatted from optional socket addresses.
    #[test]
    fn ut_server_url_from_devserver_matrix() {
        assert_eq!(
            server_url_from_devserver(parse_addr("192.168.1.5:9123")),
            "http://192.168.1.5:9123"
        );
        assert_eq!(
            server_url_from_devserver(parse_addr("[::1]:8080")),
            "http://[::1]:8080"
        );
        assert_eq!(
            server_url_from_devserver(parse_addr("127.0.0.1:8080")),
            "http://127.0.0.1:8080"
        );
        assert_eq!(server_url_from_devserver(None), "http://127.0.0.1:8080");
    }

    /// UT for `server_url_from_env`.
    /// # Brief: all IP/port presence combinations use defaults independently.
    #[test]
    fn ut_server_url_from_env_matrix() {
        assert_eq!(
            server_url_from_env(Some("10.0.0.2"), Some("9000")),
            "http://10.0.0.2:9000"
        );
        assert_eq!(
            server_url_from_env(Some("10.0.0.2"), None),
            "http://10.0.0.2:8080"
        );
        assert_eq!(
            server_url_from_env(None, Some("9000")),
            "http://127.0.0.1:9000"
        );
        assert_eq!(server_url_from_env(None, None), "http://127.0.0.1:8080");
    }

    /// Captures and restores the devserver environment variables so a failing test cannot leak
    /// state to the rest of the test binary.
    struct DevserverEnvGuard {
        ip: Option<std::ffi::OsString>,
        port: Option<std::ffi::OsString>,
    }

    impl DevserverEnvGuard {
        fn capture() -> Self {
            Self {
                ip: std::env::var_os("DIOXUS_DEVSERVER_IP"),
                port: std::env::var_os("DIOXUS_DEVSERVER_PORT"),
            }
        }

        /// Centralizes env mutation; callers must hold `ENV_LOCK` for the whole mutation window.
        fn set(&self, ip: Option<&str>, port: Option<&str>) {
            match ip {
                Some(value) => std::env::set_var("DIOXUS_DEVSERVER_IP", value),
                None => std::env::remove_var("DIOXUS_DEVSERVER_IP"),
            }
            match port {
                Some(value) => std::env::set_var("DIOXUS_DEVSERVER_PORT", value),
                None => std::env::remove_var("DIOXUS_DEVSERVER_PORT"),
            }
        }
    }

    impl Drop for DevserverEnvGuard {
        fn drop(&mut self) {
            match &self.ip {
                Some(value) => std::env::set_var("DIOXUS_DEVSERVER_IP", value),
                None => std::env::remove_var("DIOXUS_DEVSERVER_IP"),
            }
            match &self.port {
                Some(value) => std::env::set_var("DIOXUS_DEVSERVER_PORT", value),
                None => std::env::remove_var("DIOXUS_DEVSERVER_PORT"),
            }
        }
    }

    /// UT for `resolve_devserver_url`.
    /// # Brief: env combinations are serialized and restored, with cli-config fallback behavior.
    #[test]
    fn ut_resolve_devserver_url_env_combinations() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let env = DevserverEnvGuard::capture();

        env.set(Some("0.0.0.0"), Some("9123"));
        assert_eq!(resolve_devserver_url(), "http://0.0.0.0:9123");

        env.set(Some("0.0.0.0"), None);
        #[cfg(feature = "cli-config")]
        assert_eq!(resolve_devserver_url(), "http://127.0.0.1:8080");
        #[cfg(not(feature = "cli-config"))]
        assert_eq!(resolve_devserver_url(), "http://0.0.0.0:8080");

        env.set(None, Some("9123"));
        #[cfg(feature = "cli-config")]
        assert_eq!(resolve_devserver_url(), "http://127.0.0.1:8080");
        #[cfg(not(feature = "cli-config"))]
        assert_eq!(resolve_devserver_url(), "http://127.0.0.1:9123");

        env.set(None, None);
        assert_eq!(resolve_devserver_url(), "http://127.0.0.1:8080");

        // Invalid addresses must fall back instead of panicking.
        env.set(Some("not-an-ip"), Some("9123"));
        #[cfg(feature = "cli-config")]
        assert_eq!(resolve_devserver_url(), "http://127.0.0.1:8080");
        #[cfg(not(feature = "cli-config"))]
        assert_eq!(resolve_devserver_url(), "http://not-an-ip:9123");
    }

    /// UT for `packages/dioxus/Cargo.toml` feature and target dependency comments.
    /// # Brief: comments cover non-OHOS/no cfg guard/mobile/default/--no-default-features/tokio_runtime; OHOS omits `tokio_runtime` while non-OHOS keeps upstream desktop default features.
    #[test]
    fn ut_dioxus_cargo_desktop_feature_comment_source() {
        let cargo = include_str!("../Cargo.toml");
        let comments: String = cargo
            .lines()
            .filter(|line| line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "non-OHOS",
            "no cfg guard",
            "mobile",
            "default",
            "--no-default-features",
            "tokio_runtime",
        ] {
            assert!(
                comments.contains(needle),
                "Cargo.toml comments missing `{needle}`:\n{comments}"
            );
        }

        assert!(
            cargo.contains("desktop = [\"dep:dioxus-desktop\", \"dioxus-config-macro/desktop\"]")
        );
        assert!(cargo.contains("mobile = [\"dep:dioxus-desktop\", \"dioxus-config-macro/mobile\"]"));

        let ohos_target = "[target.'cfg(target_env = \"ohos\")'.dependencies]";
        let ohos_start = cargo.find(ohos_target).expect("ohos target deps");
        let ohos_end = cargo[ohos_start..]
            .find("\n[")
            .map(|offset| offset + ohos_start)
            .unwrap_or(cargo.len());
        let ohos_section = &cargo[ohos_start..ohos_end];
        assert!(ohos_section.contains(
            "dioxus-desktop = { workspace = true, default-features = false, optional = true }"
        ));
        assert!(!ohos_section.contains("tokio_runtime"));

        let non_ohos_target = "[target.'cfg(not(target_env = \"ohos\"))'.dependencies]";
        let non_ohos_start = cargo.find(non_ohos_target).expect("non-OHOS target deps");
        let non_ohos_end = cargo[non_ohos_start..]
            .find("\n[")
            .map(|offset| offset + non_ohos_start)
            .unwrap_or(cargo.len());
        let non_ohos_section = &cargo[non_ohos_start..non_ohos_end];
        assert!(non_ohos_section.contains(
            "dioxus-desktop = { workspace = true, default-features = false, features = [\"tokio_runtime\", \"transparent\", \"devtools\"], optional = true }"
        ));
    }

    /// UT for fullstack server URL wiring and launch docs.
    /// # Brief: production uses devserver_raw_addr via resolve_devserver_url, documents the OHOS NAPI unit return, and has no file-level allow(unused).
    #[test]
    fn ut_launch_fullstack_url_and_docs_source() {
        let production = include_str!("launch.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production section");
        assert!(production.contains("dioxus_cli_config::devserver_raw_addr()"));
        assert!(production.contains("set_server_url(resolve_devserver_url().leak())"));
        assert!(production.contains("OpenHarmony (OHOS)"));
        assert!(production.contains("returns unit"));
        assert!(production.contains("NAPI ability callback"));
        assert!(
            !production.contains("#![allow(unused)]"),
            "file-level #![allow(unused)] must be removed or narrowed with a documented reason"
        );
    }

    /// UT for the feature priority documentation on `launch`.
    /// # Brief: production docs list `native > desktop > mobile > web > server > liveview`
    /// and no longer contain the stale `liveview > server > native` order.
    #[test]
    fn ut_launch_priority_doc_matches_code() {
        let production = include_str!("launch.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production section");
        assert!(
            production.contains("native > desktop > mobile > web > server > liveview"),
            "launch docs must state the priority order"
        );
        assert!(
            !production.contains("liveview > server > native"),
            "stale priority order still present"
        );
    }
}
