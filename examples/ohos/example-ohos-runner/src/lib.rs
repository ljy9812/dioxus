#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

mod catalog;
mod examples;
mod harness;
mod tests;
mod views;

#[path = "main.rs"]
mod main_app;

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
    // The harness needs the ability context (report directory, device info)
    // before the app is moved into the event loop.
    harness::init_ability_context(&app);

    let event_loop = EventLoopBuilder::<UserWindowEvent>::with_user_event()
        .with_openharmony_app(app)
        .build();

    let config = Config::new().with_event_loop(event_loop);

    LaunchBuilder::new().with_cfg(config).launch(main_app::App);
}
