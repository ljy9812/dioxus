#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

#[manganis::ffi("/src/ohos")]
extern "ArkTS" {
    pub type Echo;
    pub fn echo(this: &Echo, message: &str) -> String;
}

#[cfg(target_env = "ohos")]
pub async fn self_check() -> Result<String, String> {
    let echo = Echo::new()?;
    let ffi = echo.echo("ping").await?;
    let asset = manganis::asset!("/assets/hello.txt");
    let bytes = dioxus_asset_resolver::read_asset_bytes(&asset)
        .await
        .map_err(|e| e.to_string())?;
    Ok(format!("ffi={ffi} asset_bytes={}", bytes.len()))
}

#[cfg(target_env = "ohos")]
use openharmony_ability::OpenHarmonyApp;
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;
#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_resource::ResourceExt;

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(app: OpenHarmonyApp) {
    if let Err(err) =
        app.register_plugin(openharmony_ability_plugin_resource::ResourceBridgePlugin::new())
    {
        log::error!("DioxusFfiSelfCheck resource_bridge_err={err}");
    }
    let resource_app = app.clone();
    dioxus_asset_resolver::native::set_ohos_resource_manager_provider(Box::new(move || {
        resource_app.resource_manager()
    }));
    std::thread::spawn(|| match futures::executor::block_on(self_check()) {
        Ok(result) => log::info!("DioxusFfiSelfCheck {result}"),
        Err(err) => log::error!("DioxusFfiSelfCheck ffi_err={err}"),
    });
}
