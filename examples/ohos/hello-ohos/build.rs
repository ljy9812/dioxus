use std::env;
use std::fs;
use std::path::PathBuf;

/// Size of the synthetic asset used by the resource-pipeline self-check.
///
/// The file is generated here instead of being checked in so the repository
/// stays small; `asset!` reads it during compilation (after build scripts run),
/// the CLI hashes it and copies it to `rawfile/assets/` for OHOS.
const LARGE_ASSET_SIZE: usize = 8 * 1024 * 1024;

fn generate_large_asset() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let asset_dir = manifest_dir.join("assets");
    let asset_path = asset_dir.join("large-8mb.bin");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/large-8mb.bin");

    if fs::metadata(&asset_path)
        .map(|meta| meta.len() as usize == LARGE_ASSET_SIZE)
        .unwrap_or(false)
    {
        return;
    }

    fs::create_dir_all(&asset_dir).expect("create example assets dir");

    let mut bytes = Vec::with_capacity(LARGE_ASSET_SIZE);
    // Deterministic xorshift stream: not compressible enough for the HAP
    // packager to shrink the asset to nothing, so the transfer is meaningful.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..LARGE_ASSET_SIZE {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.push(state as u8);
    }

    // Magic markers let the JS check prove the body arrived intact at both
    // ends, not just that the response had the right length.
    bytes[..8].copy_from_slice(b"DXOHOS01");
    bytes[LARGE_ASSET_SIZE - 8..].copy_from_slice(b"ENDOHOS1");

    fs::write(&asset_path, bytes).expect("write generated large asset");
}

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ENV");

    generate_large_asset();

    if env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("ohos") {
        napi_build_ohos::setup();
    }
}
