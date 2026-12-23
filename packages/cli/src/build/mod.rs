//! The core build module for `dx`, enabling building, bundling, and runtime hot-patching of Rust
//! applications. This module defines the entire end-to-end build process, including bundling for
//! all major platforms including Mac, Windows, Linux, iOS, Android, and WebAssembly.
//!
//! The bulk of the builder code is contained within the [`request`] module which establishes the
//! arguments and flow of the build process. The [`context`] module contains the context for the build
//! including status updates and build customization. The [`patch`] module contains the logic for
//! hot-patching Rust code through binary analysis and a custom linker. The [`builder`] module contains
//! the management of the ongoing build and methods to open the build as a running app.

// Platform-specific build code
mod android;
mod apple;
mod ohos;
pub(crate) mod ohos_deploy;
pub(crate) mod ohos_ffi;
mod ohos_manifest;
mod ohos_project;
mod web;
mod windows;

mod assets;
mod builder;
mod context;
mod link;
mod patch;
mod renderer;
mod request;

pub(crate) use android::AndroidTools;
pub(crate) use assets::*;
pub(crate) use builder::*;
pub(crate) use context::*;
pub(crate) use ohos::{
    choose_ohos_triple, deveco_home, deveco_tool_in, get_ohos_tools, ohos_harness_skip_reason,
    ohos_lib_dir, OhosTools, OHOS_ABILITY_SRC_ENV,
};
pub(crate) use ohos_manifest::ohos_deep_link_skills;
pub(crate) use patch::*;
pub(crate) use request::*;
