// Host builds compile the whole runner for `cargo test`; OHOS-only entry
// points and device paths are unused there, so dead-code warnings are allowed
// only outside the OHOS target.
#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

use std::sync::OnceLock;
use std::time::Instant;

mod catalog;
mod examples;
mod harness;
mod tests;
mod views;

#[path = "main.rs"]
mod main_app;

static BOOT_INSTANT: OnceLock<Instant> = OnceLock::new();

/// Record when the OHOS ability entry starts so the first frame can report
/// the elapsed milliseconds since launch.
pub(crate) fn mark_boot() {
    let _ = BOOT_INSTANT.set(Instant::now());
}

/// Milliseconds elapsed since [`mark_boot`], or 0 if it was never called.
pub(crate) fn boot_elapsed_ms() -> u128 {
    BOOT_INSTANT
        .get()
        .map(|instant| instant.elapsed().as_millis())
        .unwrap_or(0)
}

/// Format the first-frame marker logged from the first component render.
pub(crate) fn first_frame_message(elapsed_ms: u128) -> String {
    format!("first frame {elapsed_ms}ms")
}

#[cfg(target_env = "ohos")]
use dioxus::{
    mobile::{
        tao::event_loop::EventLoopBuilder, tao::platform::ohos::EventLoopBuilderExtOpenHarmony,
        Config, UserWindowEvent,
    },
    LaunchBuilder,
};
#[cfg(target_env = "ohos")]
use openharmony_ability::OpenHarmonyApp;
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(app: OpenHarmonyApp) {
    mark_boot();

    // The harness needs the ability context (report directory, device info)
    // before the app is moved into the event loop.
    harness::init_ability_context(&app);

    let event_loop = EventLoopBuilder::<UserWindowEvent>::with_user_event()
        .with_openharmony_app(app)
        .build();

    let config = Config::new().with_event_loop(event_loop);

    LaunchBuilder::new().with_cfg(config).launch(main_app::App);
}

#[cfg(test)]
mod boot_tests {
    use super::first_frame_message;

    /// UT for the runner first-frame marker formatting.
    #[test]
    fn first_frame_message_formats_ms() {
        assert_eq!(first_frame_message(0), "first frame 0ms");
        assert_eq!(first_frame_message(123), "first frame 123ms");
    }
}
