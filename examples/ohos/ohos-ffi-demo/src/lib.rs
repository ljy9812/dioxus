#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

#[manganis::ffi("/src/ohos")]
extern "ArkTS" {
    pub type Echo;
    pub fn echo(this: &Echo, message: &str) -> String;
}

#[cfg(target_env = "ohos")]
trait AssetRead {
    fn read(&self) -> Result<Vec<u8>, String>;
}

#[cfg(target_env = "ohos")]
impl AssetRead for manganis::Asset {
    fn read(&self) -> Result<Vec<u8>, String> {
        let path = self.resolve();
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(target_env = "ohos")]
pub async fn self_check() -> Result<String, String> {
    let echo = Echo::new()?;
    let ffi = echo.echo("ping").await?;
    let asset = manganis::asset!("/assets/hello.txt");
    let bytes = asset.read().map_err(|e| e.to_string())?;
    Ok(format!("ffi={ffi} asset_bytes={}", bytes.len()))
}

#[cfg(target_env = "ohos")]
use openharmony_ability::OpenHarmonyApp;
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(_app: OpenHarmonyApp) {
    std::thread::spawn(|| match futures::executor::block_on(self_check()) {
        Ok(result) => log::info!("DioxusFfiSelfCheck {result}"),
        Err(err) => log::error!("DioxusFfiSelfCheck ffi_err={err}"),
    });
}
