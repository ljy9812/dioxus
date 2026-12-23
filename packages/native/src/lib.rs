#![cfg_attr(docsrs, feature(doc_cfg))]

//! A native renderer for Dioxus.
//!
//! ## Feature flags
//!  - `default`: Enables the features listed below.
//!  - `accessibility`: Enables [`accesskit`](https://docs.rs/accesskit/latest/accesskit/) accessibility support.
//!  - `hot-reload`: Enables hot-reloading of Dioxus RSX. This is not enabled on
//!    OpenHarmony (`target_env = "ohos"`) because the native renderer has no OpenHarmony backend.
//!  - `menu`: Enables the [`muda`](https://docs.rs/muda/latest/muda/) menubar.
//!  - `tracing`: Enables tracing support.

mod assets;
mod config;
mod contexts;
mod dioxus_application;
mod dioxus_renderer;
mod link_handler;

#[cfg(feature = "prelude")]
pub mod prelude;

#[doc(inline)]
pub use dioxus_native_dom::*;

pub use anyrender_vello::{CustomPaintCtx, CustomPaintSource, DeviceHandle, TextureHandle};
use assets::DioxusNativeNetProvider;
pub use dioxus_application::{DioxusNativeApplication, DioxusNativeEvent};
pub use dioxus_renderer::{DioxusNativeWindowRenderer, Features, Limits};

#[cfg(not(all(target_os = "ios", target_abi = "sim")))]
pub use dioxus_renderer::use_wgpu;

pub use config::Config;
pub use winit::dpi::{LogicalSize, PhysicalSize};
pub use winit::window::WindowAttributes;

use blitz_shell::{create_default_event_loop, BlitzShellEvent, WindowConfig};
use dioxus_core::{ComponentFunction, Element, VirtualDom};
use link_handler::DioxusNativeNavigationProvider;
use std::any::Any;
use std::sync::Arc;

/// Launch an interactive HTML/CSS renderer driven by the Dioxus virtualdom
pub fn launch(app: fn() -> Element) {
    launch_cfg(app, vec![], vec![])
}

pub fn launch_cfg(
    app: fn() -> Element,
    contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>,
    cfg: Vec<Box<dyn Any>>,
) {
    launch_cfg_with_props(app, (), contexts, cfg)
}

// todo: props shouldn't have the clone bound - should try and match dioxus-desktop behavior
pub fn launch_cfg_with_props<P: Clone + 'static, M: 'static>(
    app: impl ComponentFunction<P, M>,
    props: P,
    contexts: Vec<Box<dyn Fn() -> Box<dyn Any> + Send + Sync>>,
    configs: Vec<Box<dyn Any>>,
) {
    // Macro to attempt to downcast a type out of a Box<dyn Any>
    macro_rules! try_read_config {
        ($input:ident, $store:ident, $kind:ty) => {
            // Try to downcast the Box<dyn Any> to type $kind
            match $input.downcast::<$kind>() {
                // If the type matches then write downcast value to variable $store
                Ok(value) => {
                    $store = Some(*value);
                    continue;
                }
                // Else extract the original Box<dyn Any> value out of the error type
                // and return it so that we can try again with a different type.
                Err(cfg) => cfg,
            }
        };
    }

    // Read config values
    let mut features = None;
    let mut limits = None;
    let mut window_attributes = None;
    let mut config = None;
    for mut cfg in configs {
        cfg = try_read_config!(cfg, features, Features);
        cfg = try_read_config!(cfg, limits, Limits);
        cfg = try_read_config!(cfg, window_attributes, WindowAttributes);
        cfg = try_read_config!(cfg, config, Config);
        let _ = cfg;
    }

    let mut config = config.unwrap_or_default();
    if let Some(window_attributes) = window_attributes {
        config.window_attributes = window_attributes;
    }
    let event_loop = create_default_event_loop::<BlitzShellEvent>();

    // Turn on the runtime and enter it
    #[cfg(feature = "net")]
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    #[cfg(feature = "net")]
    let _guard = rt.enter();

    // Setup hot-reloading if enabled.
    #[cfg(all(
        feature = "hot-reload",
        debug_assertions,
        not(target_os = "android"),
        not(target_os = "ios"),
        not(target_env = "ohos")
    ))]
    {
        let proxy = event_loop.create_proxy();
        dioxus_devtools::connect(move |event| {
            let dxn_event = DioxusNativeEvent::DevserverEvent(event);
            let _ = proxy.send_event(BlitzShellEvent::embedder_event(dxn_event));
        })
    }

    // Spin up the virtualdom
    // We're going to need to hit it with a special waker
    // Note that we are delaying the initialization of window-specific contexts (net provider, document, etc)
    let mut vdom = VirtualDom::new_with_props(app, props);

    // Add contexts
    for context in contexts {
        vdom.insert_any_root_context(context());
    }

    let net_provider = Some(DioxusNativeNetProvider::shared(event_loop.create_proxy()));

    #[cfg(feature = "html")]
    let html_parser_provider = Some(Arc::new(blitz_html::HtmlProvider) as _);
    #[cfg(not(feature = "html"))]
    let html_parser_provider = None;

    let navigation_provider = Some(Arc::new(DioxusNativeNavigationProvider) as _);

    // Create document + window from the baked virtualdom
    let doc = DioxusDocument::new(
        vdom,
        DocumentConfig {
            net_provider,
            html_parser_provider,
            navigation_provider,
            ..Default::default()
        },
    );
    #[cfg(not(all(target_os = "ios", target_abi = "sim")))]
    let renderer = DioxusNativeWindowRenderer::with_features_and_limits(features, limits);
    #[cfg(all(target_os = "ios", target_abi = "sim"))]
    let renderer = DioxusNativeWindowRenderer::new();
    let config = WindowConfig::with_attributes(
        Box::new(doc) as _,
        renderer.clone(),
        config.window_attributes,
    );

    // Create application
    let mut application = DioxusNativeApplication::new(event_loop.create_proxy(), config);

    // Run event loop
    event_loop.run_app(&mut application).unwrap();
}

#[cfg(test)]
mod tests {
    fn cfg_attribute_at(source: &str, attr_start: usize) -> &str {
        let bytes = source.as_bytes();
        let mut depth = 0usize;
        for (offset, &byte) in bytes[attr_start..].iter().enumerate() {
            match byte {
                b'[' => depth += 1,
                b']' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return &source[attr_start..=attr_start + offset];
                    }
                }
                _ => {}
            }
        }
        panic!("unterminated cfg attribute at {attr_start}");
    }

    fn assert_hot_reload_cfgs_exclude_ohos(name: &str, source: &str, expected: usize) {
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        let occurrences: Vec<usize> = production
            .match_indices("feature = \"hot-reload\"")
            .map(|(index, _)| index)
            .collect();
        assert_eq!(
            occurrences.len(),
            expected,
            "{name} hot-reload cfg count mismatch"
        );
        for index in occurrences {
            let attr_start = production[..index]
                .rfind("#[cfg")
                .unwrap_or_else(|| panic!("{name} missing #[cfg before hot-reload at {index}"));
            let attr = cfg_attribute_at(production, attr_start);
            assert!(
                attr.contains("feature = \"hot-reload\""),
                "{name} cfg at {index} does not contain hot-reload: {attr}"
            );
            assert!(
                attr.contains("not(target_env = \"ohos\")"),
                "{name} cfg at {index} missing OHOS exclusion: {attr}"
            );
        }
    }

    /// UT source guard for hot-reload cfg attributes.
    /// # Brief: all four hot-reload cfgs exclude `target_env = "ohos"`.
    #[test]
    fn hot_reload_cfg_excludes_ohos_target_env() {
        assert_hot_reload_cfgs_exclude_ohos("lib.rs", include_str!("lib.rs"), 1);
        assert_hot_reload_cfgs_exclude_ohos(
            "dioxus_application.rs",
            include_str!("dioxus_application.rs"),
            3,
        );
    }

    fn hot_reload_enabled_for(
        target_os: &str,
        target_env: &str,
        debug_assertions: bool,
        feature: bool,
    ) -> bool {
        feature
            && debug_assertions
            && target_os != "android"
            && target_os != "ios"
            && target_env != "ohos"
    }

    /// UT for the hot-reload cfg predicate mirror.
    /// # Brief: OHOS, Android, iOS, release, and feature-off all disable hot-reload.
    #[test]
    fn hot_reload_enabled_predicate_matches_target_combinations() {
        let cases = [
            (("linux", "ohos", true, true), false),
            (("linux", "", true, true), true),
            (("android", "", true, true), false),
            (("ios", "", true, true), false),
            (("windows", "", true, true), true),
            (("windows", "", false, true), false),
            (("windows", "", true, false), false),
        ];
        for ((target_os, target_env, debug, feature), expected) in cases {
            assert_eq!(
                hot_reload_enabled_for(target_os, target_env, debug, feature),
                expected,
                "({target_os}, {target_env}, {debug}, {feature})"
            );
        }
    }

    /// UT source guard for the native backend documentation.
    /// # Brief: lib.rs production `//!` docs state that OpenHarmony has no native backend and name the cfg.
    #[test]
    fn docs_describe_missing_ohos_native_backend() {
        let source = include_str!("lib.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        let doc_line = production
            .lines()
            .find(|line| {
                line.trim_start().starts_with("//!") && line.contains("no OpenHarmony backend")
            })
            .expect("missing //! doc line stating no OpenHarmony backend");
        assert!(
            doc_line.contains("target_env = \"ohos\""),
            "doc line missing target_env = \"ohos\": {doc_line}"
        );
    }

    /// UT for the Cargo.toml hot-reload feature comment.
    /// # Brief: `packages/native/Cargo.toml` documents that the default `hot-reload`
    /// feature has no effect on OHOS because there is no native backend.
    #[test]
    fn ut_native_cargo_hot_reload_comment() {
        let cargo = include_str!("../Cargo.toml");
        let comments: String = cargo
            .lines()
            .filter(|line| line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(comments.contains("OHOS"), "comments:\n{comments}");
        assert!(
            comments.contains("hot-reload") || comments.contains("hot_reload"),
            "comments:\n{comments}"
        );
        assert!(
            comments.contains("no native backend") || comments.contains("native backend"),
            "comments:\n{comments}"
        );
    }
}
