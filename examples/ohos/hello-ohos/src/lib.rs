#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

#[path = "main.rs"]
mod main_app;

#[cfg(target_env = "ohos")]
use dioxus::LaunchBuilder;
#[cfg(target_env = "ohos")]
use openharmony_ability::OpenHarmonyApp;
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;

/// Default launch path: no explicit event loop or config. On OpenHarmony the
/// runtime builds the event loop from the current Ability session.
#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(_app: OpenHarmonyApp) {
    LaunchBuilder::new().launch(main_app::App);
}
