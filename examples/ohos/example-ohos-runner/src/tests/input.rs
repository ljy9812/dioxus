//! Input verification cases.
//!
//! DOM clicks are verified automatically in `core::click_roundtrip`; external
//! file drops use the wry OHOS drag-drop overlay wired in dioxus-desktop and
//! stay manual because an OS drag cannot be triggered automatically. Keyboard,
//! soft keyboard and IME input have no stable automation entry point and are
//! manual as well.
//!
//! Compile-check criteria for the file-drop wiring in
//! `packages/desktop/src/webview.rs`:
//! - enabled branch (`!cfg.disable_file_drop_handler`): on OHOS the builder
//!   calls `with_drag_drop_overlay(true)` and then `with_drag_drop_handler`;
//! - disabled branch (`cfg.disable_file_drop_handler`): neither call is emitted.

use crate::harness::{TestFuture, TestOutcome};

pub const IME_MANUAL_REASON: &str = "manual: type with a physical keyboard, use a Chinese IME \
    (compose/commit/backspace/cursor), and check the soft keyboard and ime position";

pub const FILE_DROP_MANUAL_REASON: &str = "manual: drag a file from an external app into the \
    runner window on a 2in1/PC device; record unsupported form factors";

/// Manual: physical keyboard, DOM click, wheel, Chinese IME, soft keyboard and
/// IME position.
pub fn ime_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(IME_MANUAL_REASON.to_string()) })
}

/// Manual: external file dragged onto the runner window (2in1/PC form).
pub fn file_drop_manual() -> TestFuture {
    Box::pin(async { TestOutcome::Skip(FILE_DROP_MANUAL_REASON.to_string()) })
}
