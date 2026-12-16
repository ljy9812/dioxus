use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ENV");

    if env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("ohos") {
        napi_build_ohos::setup();
    }
}
