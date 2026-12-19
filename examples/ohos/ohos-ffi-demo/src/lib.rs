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
use openharmony_ability::{
    AsyncBridge, BridgeCallOptions, BridgeContextRequirement, BridgePlugin, OpenHarmonyApp,
};
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;
#[cfg(target_env = "ohos")]
use openharmony_ability_plugin_resource::ResourceExt;

#[cfg(target_env = "ohos")]
struct DemoFfiBridgePlugin;

#[cfg(target_env = "ohos")]
impl BridgePlugin for DemoFfiBridgePlugin {
    type Mode = AsyncBridge;
    const ID: &'static str = "ohos.ffi";
    const REQUIRED_CONTEXTS: &'static [BridgeContextRequirement] =
        &[BridgeContextRequirement::Ability];
}

#[cfg(target_env = "ohos")]
fn install_demo_ffi_invoker(app: OpenHarmonyApp) {
    let invoker: std::sync::Arc<manganis::ohos::FfiInvoker> =
        std::sync::Arc::new(move |plugin: &str, method: &str, args_json: &str| {
            let action = format!("{plugin}.{method}");
            let args_json = args_json.to_string();
            let app = app.clone();
            Box::pin(async move {
                let bridge = app
                    .bridge()
                    .map_err(|e| format!("ohos.ffi bridge unavailable for '{action}': {e}"))?;
                bridge
                    .call_async::<DemoFfiBridgePlugin, String, String>(
                        action.clone(),
                        args_json,
                        BridgeCallOptions::default(),
                    )
                    .await
                    .map_err(|e| format!("ohos.ffi bridge call '{action}' failed: {e}"))
            })
                as std::pin::Pin<
                    Box<dyn std::future::Future<Output = Result<String, String>> + Send>,
                >
        });
    manganis::ohos::set_invoker(invoker);
}

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(app: OpenHarmonyApp) {
    if let Err(err) =
        app.register_plugin(openharmony_ability_plugin_resource::ResourceBridgePlugin::new())
    {
        log::error!("DioxusFfiSelfCheck resource_bridge_err={err}");
    }
    if let Err(err) = app.register_plugin(DemoFfiBridgePlugin) {
        log::error!("DioxusFfiSelfCheck ffi_bridge_err={err}");
    }
    install_demo_ffi_invoker(app.clone());
    let resource_app = app.clone();
    dioxus_asset_resolver::native::set_ohos_resource_manager_provider(Box::new(move || {
        resource_app.resource_manager()
    }));
    std::thread::spawn(|| match futures::executor::block_on(self_check()) {
        Ok(result) => log::info!("DioxusFfiSelfCheck {result}"),
        Err(err) => log::error!("DioxusFfiSelfCheck ffi_err={err}"),
    });
}
