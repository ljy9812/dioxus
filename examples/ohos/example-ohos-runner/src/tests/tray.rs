//! Status bar tray tests (`plugin-statusbar`).
//!
//! `tray.add` adds a tray item, inspects the autotest snapshot, and removes it
//! again; unsupported API levels or missing status bar support skip.

#[cfg(all(target_env = "ohos", feature = "autotest"))]
use std::time::Duration;

#[cfg(all(target_env = "ohos", feature = "autotest"))]
use crate::harness::timeout;
use crate::harness::{TestFuture, TestOutcome};

/// Reason `tray.add` is skipped, or an empty string when supported.
#[cfg_attr(all(target_env = "ohos", feature = "autotest"), allow(dead_code))]
pub(crate) fn tray_add_skip_reason(is_ohos: bool, autotest: bool) -> &'static str {
    if !is_ohos {
        "tray.add requires OHOS"
    } else if !autotest {
        "tray.add requires the autotest feature"
    } else {
        ""
    }
}

#[cfg(all(target_env = "ohos", feature = "autotest"))]
pub fn add() -> TestFuture {
    Box::pin(async {
        use dioxus::mobile::trayicon::{self, TrayError, TrayIconImage, TrayItem};

        let icon = TrayIconImage::new(2)
            .with_white(vec![0xFF; 16])
            .with_black(vec![0x00; 16]);
        // The platform StatusBarIcon requires both white and black PixelMaps
        // (a missing variant fails addToStatusBar with 401 "The icon is
        // undefined or null"). An empty ability name is the plugin's legacy
        // contract for "no QuickOperation panel; fire statusBarIconClick
        // instead"; the default now matches that contract.
        let item = TrayItem::new(icon).with_hover_tips("runner tray");

        let add_result =
            match timeout::with_timeout(Duration::from_secs(5), trayicon::add(item)).await {
                Some(result) => result,
                None => return TestOutcome::Fail("tray add did not finish within 5s".to_string()),
            };

        match add_result {
            Ok(()) => {}
            Err(error @ (TrayError::Unsupported(_) | TrayError::ApiTooLow { .. })) => {
                let _ = timeout::with_timeout(Duration::from_secs(5), trayicon::remove()).await;
                return TestOutcome::Skip(error.to_string());
            }
            Err(error) => return TestOutcome::Fail(format!("tray add failed: {error}")),
        }

        let outcome: Result<(), String> = async {
            let items = trayicon::query_statusbar_items()
                .map_err(|error| format!("query_statusbar_items failed: {error}"))?;
            if items.len() != 1 {
                return Err(format!("expected 1 status bar item, got {}", items.len()));
            }
            let item = &items[0];
            if item.icon.size != 2 {
                return Err(format!("expected icon size 2, got {}", item.icon.size));
            }
            match item.icon.white.as_ref() {
                Some(white) if white.len() == 16 => {}
                Some(white) => {
                    return Err(format!("expected 16 white RGBA bytes, got {}", white.len()))
                }
                None => return Err("status bar item missing white icon data".to_string()),
            }
            match item.icon.black.as_ref() {
                Some(black) if black.len() == 16 => {}
                Some(black) => {
                    return Err(format!("expected 16 black RGBA bytes, got {}", black.len()))
                }
                None => return Err("status bar item missing black icon data".to_string()),
            }
            if item.hover_tips.as_deref() != Some("runner tray") {
                return Err(format!("unexpected hover tips: {:?}", item.hover_tips));
            }
            if !item.quick_operation.ability_name.is_empty() {
                return Err(format!(
                    "expected default empty ability_name, got {:?}",
                    item.quick_operation.ability_name
                ));
            }

            match timeout::with_timeout(Duration::from_secs(5), trayicon::remove()).await {
                Some(Ok(())) => {}
                Some(Err(error)) => return Err(format!("tray remove failed: {error}")),
                None => return Err("tray remove did not finish within 5s".to_string()),
            }

            let remaining = trayicon::query_statusbar_items()
                .map_err(|error| format!("query_statusbar_items after remove failed: {error}"))?;
            if !remaining.is_empty() {
                return Err(format!(
                    "expected 0 status bar items after remove, got {}",
                    remaining.len()
                ));
            }

            Ok(())
        }
        .await;

        // Best-effort cleanup on failure paths.
        let _ = timeout::with_timeout(Duration::from_secs(5), trayicon::remove()).await;

        match outcome {
            Ok(()) => TestOutcome::Pass,
            Err(error) => TestOutcome::Fail(error),
        }
    })
}

#[cfg(not(all(target_env = "ohos", feature = "autotest")))]
pub fn add() -> TestFuture {
    Box::pin(async {
        TestOutcome::Skip(
            tray_add_skip_reason(cfg!(target_env = "ohos"), cfg!(feature = "autotest")).to_string(),
        )
    })
}
