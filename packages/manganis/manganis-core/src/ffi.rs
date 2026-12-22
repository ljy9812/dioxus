use crate::BundledAsset;
use const_serialize::{ConstStr, SerializeConst};
use const_serialize_08 as const_serialize;
use serde::{Deserialize, Serialize};
use std::hash::Hash;

/// Unified symbol data that can represent both assets and permissions
///
/// This enum is used to serialize different types of metadata into the binary
/// using the same `__ASSETS__` symbol prefix. The CBOR format allows for
/// self-describing data, making it easy to add new variants in the future.
///
/// Variant order does NOT matter for CBOR enum serialization - variants are
/// matched by name (string), not by position or tag value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, SerializeConst)]
#[repr(C, u8)]
#[allow(clippy::large_enum_variant)]
#[non_exhaustive]
pub enum SymbolData {
    /// An asset that should be bundled with the application
    Asset(BundledAsset),

    /// Android plugin metadata (prebuilt artifacts + Gradle deps)
    AndroidArtifact(AndroidArtifactMetadata),

    /// Swift package metadata (SPM location + product)
    SwiftPackage(SwiftPackageMetadata),

    /// OpenHarmony ArkTS FFI plugin metadata
    OhosPlugin(OhosPluginMetadata),
}

/// Platform categories for permission mapping
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SerializeConst)]
pub enum Platform {
    Android,
    Ios,
    Macos,
}

/// Bit flags for supported platforms
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SerializeConst)]
pub struct PlatformFlags(u8);

impl PlatformFlags {
    pub const fn new() -> Self {
        Self(0)
    }
}

impl Default for PlatformFlags {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformFlags {
    pub const fn with_platform(mut self, platform: Platform) -> Self {
        self.0 |= 1 << platform as u8;
        self
    }

    pub const fn supports(&self, platform: Platform) -> bool {
        (self.0 & (1 << platform as u8)) != 0
    }

    pub const fn all() -> Self {
        Self(0b000111) // Android + iOS + macOS
    }

    pub const fn mobile() -> Self {
        Self(0b000011) // Android + iOS
    }
}

/// Platform-specific permission identifiers
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatformIdentifiers {
    pub android: Option<ConstStr>,
    pub ios: Option<ConstStr>,
    pub macos: Option<ConstStr>,
}

/// Metadata describing an Android plugin artifact (.aar) that must be copied into the host Gradle project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, SerializeConst, Serialize, Deserialize)]
pub struct AndroidArtifactMetadata {
    pub plugin_name: ConstStr,
    pub artifact_path: ConstStr,
    pub gradle_dependencies: ConstStr,
}

impl AndroidArtifactMetadata {
    pub const fn new(
        plugin_name: &'static str,
        artifact_path: &'static str,
        gradle_dependencies: &'static str,
    ) -> Self {
        Self {
            plugin_name: ConstStr::new(plugin_name),
            artifact_path: ConstStr::new(artifact_path),
            gradle_dependencies: ConstStr::new(gradle_dependencies),
        }
    }
}

/// Metadata for a Swift package that needs to be linked into the app (iOS/macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, SerializeConst, Serialize, Deserialize)]
pub struct SwiftPackageMetadata {
    pub plugin_name: ConstStr,
    pub package_path: ConstStr,
    pub product: ConstStr,
}

impl SwiftPackageMetadata {
    pub const fn new(
        plugin_name: &'static str,
        package_path: &'static str,
        product: &'static str,
    ) -> Self {
        Self {
            plugin_name: ConstStr::new(plugin_name),
            package_path: ConstStr::new(package_path),
            product: ConstStr::new(product),
        }
    }
}

/// Metadata for an OpenHarmony ArkTS FFI plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, SerializeConst, Serialize, Deserialize)]
pub struct OhosPluginMetadata {
    pub plugin_name: ConstStr,
    pub source_path: ConstStr,
}

impl OhosPluginMetadata {
    pub const fn new(plugin_name: &'static str, source_path: &'static str) -> Self {
        Self {
            plugin_name: ConstStr::new(plugin_name),
            source_path: ConstStr::new(source_path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_flags_masks_match_platform_variants() {
        assert_eq!(PlatformFlags::all().0, 0b000111);
        assert_eq!(PlatformFlags::mobile().0, 0b000011);
        assert!(PlatformFlags::all().supports(Platform::Android));
        assert!(PlatformFlags::all().supports(Platform::Ios));
        assert!(PlatformFlags::all().supports(Platform::Macos));
        assert!(PlatformFlags::mobile().supports(Platform::Android));
        assert!(PlatformFlags::mobile().supports(Platform::Ios));
        assert!(!PlatformFlags::mobile().supports(Platform::Macos));
        let flags = PlatformFlags::new()
            .with_platform(Platform::Macos)
            .with_platform(Platform::Android);
        assert!(flags.supports(Platform::Macos));
        assert!(flags.supports(Platform::Android));
        assert!(!flags.supports(Platform::Ios));
    }

    #[test]
    fn ohos_plugin_metadata_const_new_fields() {
        const META: OhosPluginMetadata = OhosPluginMetadata::new("echo", "/src/ohos");
        assert_eq!(META.plugin_name.as_str(), "echo");
        assert_eq!(META.source_path.as_str(), "/src/ohos");
        let runtime = OhosPluginMetadata::new("ping", "/src/ohos-runtime");
        assert_eq!(runtime.plugin_name.as_str(), "ping");
        assert_eq!(runtime.source_path.as_str(), "/src/ohos-runtime");
        let data = SymbolData::OhosPlugin(META);
        match data {
            SymbolData::OhosPlugin(meta) => {
                assert_eq!(meta.plugin_name.as_str(), "echo");
                assert_eq!(meta.source_path.as_str(), "/src/ohos");
            }
            _ => panic!("expected OhosPlugin variant"),
        }
    }
}
