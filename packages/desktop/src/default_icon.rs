use anyhow::Result;
use image::load_from_memory;
use image::GenericImageView;
use image::ImageReader;
use std::path::Path;

/// Pre-decoded RGBA bytes of the bundled fallback icon.
const FALLBACK_ICON_RGBA: &[u8] = include_bytes!("./assets/default_icon.bin");
const FALLBACK_ICON_WIDTH: u32 = 460;
const FALLBACK_ICON_HEIGHT: u32 = 460;

/// Trait that creates icons for various types
pub trait DioxusIconTrait {
    fn get_icon() -> Result<Self>
    where
        Self: Sized;
    fn from_memory(value: &[u8]) -> Result<Self>
    where
        Self: Sized;
    fn path<P: AsRef<Path>>(path: P, size: Option<(u32, u32)>) -> Result<Self>
    where
        Self: Sized;
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
use crate::trayicon::DioxusTrayIcon;

fn load_image_from_memory(value: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let img = load_from_memory(value)?;
    let rgba = img.to_rgba8();
    let (width, height) = img.dimensions();
    Ok((rgba.to_vec(), width, height))
}

#[cfg(not(target_env = "ohos"))]
fn load_image_from_path<P: AsRef<Path>>(path: P) -> Result<(Vec<u8>, u32, u32)> {
    let img = ImageReader::open(path)?.decode()?;
    let rgba = img.to_rgba8();
    let (width, height) = img.dimensions();
    Ok((rgba.to_vec(), width, height))
}

#[cfg(any(target_env = "ohos", test))]
fn load_image_from_path_with_size<P: AsRef<Path>>(
    path: P,
    size: Option<(u32, u32)>,
) -> Result<(Vec<u8>, u32, u32)> {
    let img = ImageReader::open(path)?.decode()?.to_rgba8();
    resize_rgba_image(img, size)
}

#[cfg(target_env = "ohos")]
fn load_image_from_path<P: AsRef<Path>>(
    path: P,
    size: Option<(u32, u32)>,
) -> Result<(Vec<u8>, u32, u32)> {
    load_image_from_path_with_size(path, size)
}

#[cfg(any(target_env = "ohos", test))]
fn resize_rgba_image(
    image: image::RgbaImage,
    size: Option<(u32, u32)>,
) -> Result<(Vec<u8>, u32, u32)> {
    match size {
        None => {
            let (width, height) = (image.width(), image.height());
            Ok((image.into_raw(), width, height))
        }
        Some((width, height)) => {
            if width == 0 || height == 0 {
                anyhow::bail!("icon size must be non-zero");
            }
            let resized = image::imageops::resize(
                &image,
                width,
                height,
                image::imageops::FilterType::Lanczos3,
            );
            Ok((resized.into_raw(), width, height))
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
impl DioxusIconTrait for DioxusTrayIcon {
    fn get_icon() -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(target_os = "windows")]
        if let Ok(icon) = DioxusTrayIcon::from_resource(32512, None) {
            return Ok(icon);
        }
        DioxusTrayIcon::from_rgba(
            FALLBACK_ICON_RGBA.to_vec(),
            FALLBACK_ICON_WIDTH,
            FALLBACK_ICON_HEIGHT,
        )
        .map_err(Into::into)
    }

    fn from_memory(value: &[u8]) -> Result<Self>
    where
        Self: Sized,
    {
        let (icon, width, height) = load_image_from_memory(value)?;
        DioxusTrayIcon::from_rgba(icon, width, height).map_err(Into::into)
    }

    fn path<P: AsRef<Path>>(path: P, size: Option<(u32, u32)>) -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(not(target_env = "ohos"))]
        {
            let (img, width, height) = load_image_from_path(path)?;
            if let Some((width, height)) = size {
                Ok(DioxusTrayIcon::from_rgba(img, width, height)?)
            } else {
                Ok(DioxusTrayIcon::from_rgba(img, width, height)?)
            }
        }
        #[cfg(target_env = "ohos")]
        {
            let (img, width, height) = load_image_from_path(path, size)?;
            Ok(DioxusTrayIcon::from_rgba(img, width, height)?)
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use crate::menubar::DioxusMenuIcon;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl DioxusIconTrait for DioxusMenuIcon {
    fn get_icon() -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(target_os = "windows")]
        if let Ok(icon) = DioxusMenuIcon::from_resource(32512, None) {
            return Ok(icon);
        }
        DioxusMenuIcon::from_rgba(
            FALLBACK_ICON_RGBA.to_vec(),
            FALLBACK_ICON_WIDTH,
            FALLBACK_ICON_HEIGHT,
        )
        .map_err(Into::into)
    }

    fn from_memory(value: &[u8]) -> Result<Self>
    where
        Self: Sized,
    {
        let (icon, width, height) = load_image_from_memory(value)?;
        DioxusMenuIcon::from_rgba(icon, width, height).map_err(Into::into)
    }

    fn path<P: AsRef<Path>>(path: P, size: Option<(u32, u32)>) -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(not(target_env = "ohos"))]
        {
            let (img, width, height) = load_image_from_path(path)?;
            if let Some((width, height)) = size {
                Ok(DioxusMenuIcon::from_rgba(img, width, height)?)
            } else {
                Ok(DioxusMenuIcon::from_rgba(img, width, height)?)
            }
        }
        #[cfg(target_env = "ohos")]
        {
            let (img, width, height) = load_image_from_path(path, size)?;
            Ok(DioxusMenuIcon::from_rgba(img, width, height)?)
        }
    }
}

use tao::window::Icon;

#[cfg(target_os = "windows")]
use tao::platform::windows::IconExtWindows;

impl DioxusIconTrait for Icon {
    fn get_icon() -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(target_os = "windows")]
        if let Ok(icon) = Icon::from_resource(32512, None) {
            return Ok(icon);
        }
        Icon::from_rgba(
            FALLBACK_ICON_RGBA.to_vec(),
            FALLBACK_ICON_WIDTH,
            FALLBACK_ICON_HEIGHT,
        )
        .map_err(Into::into)
    }

    fn from_memory(value: &[u8]) -> Result<Self>
    where
        Self: Sized,
    {
        let (icon, width, height) = load_image_from_memory(value)?;
        Icon::from_rgba(icon, width, height).map_err(Into::into)
    }

    fn path<P: AsRef<Path>>(path: P, size: Option<(u32, u32)>) -> Result<Self>
    where
        Self: Sized,
    {
        #[cfg(not(target_env = "ohos"))]
        {
            let (img, width, height) = load_image_from_path(path)?;
            if let Some((width, height)) = size {
                Ok(Icon::from_rgba(img, width, height)?)
            } else {
                Ok(Icon::from_rgba(img, width, height)?)
            }
        }
        #[cfg(target_env = "ohos")]
        {
            let (img, width, height) = load_image_from_path(path, size)?;
            Ok(Icon::from_rgba(img, width, height)?)
        }
    }
}

/// Provides the default icon of the app.
///
/// On Windows this prefers the icon embedded as resource id `IDI::APPLICATION`
/// (32512) by `dx`'s bundler, falling back to a generic Dioxus icon when the
/// resource is missing (e.g. when running with plain `cargo run`). On all
/// other platforms the bundled fallback icon is returned directly.
pub fn default_icon<T: DioxusIconTrait>() -> Result<T> {
    T::get_icon()
}

/// Helper function to load image from include_bytes!("image.png")
pub fn icon_from_memory<T: DioxusIconTrait>(value: &[u8]) -> Result<T> {
    T::from_memory(value)
}

/// Helper function to load image from path
pub fn icon_from_path<T: DioxusIconTrait, P: AsRef<Path>>(
    path: P,
    size: Option<(u32, u32)>,
) -> Result<T> {
    T::path(path, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn red_image(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([255, 0, 0, 255]))
    }

    /// UT for `resize_rgba_image` with a requested size.
    /// # Brief: a 4x4 solid red image resized to 2x2 yields 8 red RGBA bytes and 2x2 dimensions.
    #[test]
    fn ut_resize_rgba_image_scales_to_requested_size() {
        let (bytes, width, height) =
            resize_rgba_image(red_image(4, 4), Some((2, 2))).expect("resize should succeed");
        assert_eq!((width, height), (2, 2));
        assert_eq!(bytes, [255, 0, 0, 255].repeat(4));
    }

    /// UT for `resize_rgba_image` without a requested size.
    /// # Brief: `None` preserves the original pixels and dimensions.
    #[test]
    fn ut_resize_rgba_image_preserves_size_when_none() {
        let (bytes, width, height) =
            resize_rgba_image(red_image(4, 4), None).expect("identity should succeed");
        assert_eq!((width, height), (4, 4));
        assert_eq!(bytes, [255, 0, 0, 255].repeat(16));
    }

    /// UT for `resize_rgba_image` with a zero dimension.
    /// # Brief: zero width or height is rejected with a descriptive error.
    #[test]
    fn ut_resize_rgba_image_rejects_zero_dimension() {
        let err = resize_rgba_image(red_image(4, 4), Some((0, 2)))
            .expect_err("zero width should be rejected");
        assert!(
            err.to_string().contains("icon size must be non-zero"),
            "unexpected error: {err}"
        );
        let err = resize_rgba_image(red_image(4, 4), Some((2, 0)))
            .expect_err("zero height should be rejected");
        assert!(
            err.to_string().contains("icon size must be non-zero"),
            "unexpected error: {err}"
        );
    }

    /// UT for `load_image_from_path` scaling a PNG file.
    /// # Brief: non-OHOS restores upstream behavior (ignores the requested size and keeps the
    /// original dimensions); the OHOS resize helper scales to 2x2; the temp file is cleaned up.
    #[test]
    fn ut_load_image_from_path_scales_png() {
        let path = std::env::temp_dir().join(format!(
            "dioxus-default-icon-test-{}.png",
            std::process::id()
        ));
        red_image(4, 4).save(&path).expect("temp PNG should save");
        let result = load_image_from_path_with_size(&path, Some((2, 2)));
        let upstream_result = {
            #[cfg(not(target_env = "ohos"))]
            {
                Some(load_image_from_path(&path))
            }
            #[cfg(target_env = "ohos")]
            {
                None
            }
        };
        let _ = std::fs::remove_file(&path);
        let (bytes, width, height) = result.expect("PNG should load and scale");
        assert_eq!((width, height), (2, 2));
        assert_eq!(bytes, [255, 0, 0, 255].repeat(4));

        if let Some(upstream_result) = upstream_result {
            let (_, width, height) = upstream_result.expect("PNG should load");
            assert_eq!(
                (width, height),
                (4, 4),
                "non-OHOS icon path must ignore the requested size like upstream"
            );
        }

        // Cleanup must happen even if the file was already removed by another test run.
        let missing = std::env::temp_dir().join("dioxus-default-icon-missing-file.png");
        #[cfg(not(target_env = "ohos"))]
        assert!(load_image_from_path(&missing).is_err());
        #[cfg(target_env = "ohos")]
        assert!(load_image_from_path(&missing, None).is_err());
    }

    /// Source assertion for OHOS tray and menu icon trait impls.
    /// # Brief: D12 keeps DioxusTrayIcon behind the linux/macos/windows cfg (OHOS reports target_os = "linux") and DioxusMenuIcon behind not(ios, android); OHOS-gated resizing is explicit and from_resource stays windows-only.
    #[test]
    fn ut_ohos_icon_impls_source() {
        let production = include_str!("default_icon.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("default_icon source has production code");
        assert!(
            production.contains(
                "#[cfg(any(target_os = \"linux\", target_os = \"macos\", target_os = \"windows\"))]\nimpl DioxusIconTrait for DioxusTrayIcon {"
            ),
            "DioxusTrayIcon impl cfg must cover OHOS via target_os = \"linux\""
        );
        assert!(
            production.contains(
                "#[cfg(not(any(target_os = \"ios\", target_os = \"android\")))]\nimpl DioxusIconTrait for DioxusMenuIcon {"
            ),
            "DioxusMenuIcon impl cfg must cover OHOS"
        );
        assert!(
            production.contains("#[cfg(not(target_env = \"ohos\"))]\nfn load_image_from_path"),
            "non-OHOS path loading must keep the upstream signature"
        );
        assert!(
            production.contains("#[cfg(target_env = \"ohos\")]\nfn load_image_from_path"),
            "OHOS path loading must be gated to OHOS"
        );
        let mut remaining = production;
        let mut from_resource = 0;
        while let Some(index) = remaining.find("from_resource(") {
            from_resource += 1;
            let start = index.saturating_sub(160);
            let context = &remaining[start..index];
            assert!(
                context.contains("#[cfg(target_os = \"windows\")]"),
                "from_resource must stay windows-only: {context}"
            );
            remaining = &remaining[index + "from_resource(".len()..];
        }
        assert_eq!(
            from_resource, 3,
            "expected three windows from_resource calls"
        );
        assert!(
            production.contains("const FALLBACK_ICON_WIDTH: u32 = 460;")
                && production.contains("const FALLBACK_ICON_HEIGHT: u32 = 460;"),
            "fallback icon dimensions must stay 460x460"
        );
        assert!(
            production.contains("#[cfg(any(target_env = \"ohos\", test))]\nfn resize_rgba_image("),
            "resize_rgba_image must be gated to OHOS/tests"
        );
    }
}
