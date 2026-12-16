//! File dialog tests (`dioxus_desktop::file_dialog`).
//!
//! The system picker requires a human, so the automatic case only proves
//! invalid option combinations are rejected before the picker opens. Opening,
//! multi-select, folder and save flows are covered by `files.dialog_manual`.

use crate::harness::{TestFuture, TestOutcome};

#[cfg(target_env = "ohos")]
use std::time::Duration;

#[cfg(target_env = "ohos")]
use crate::harness::timeout;

#[cfg(all(not(feature = "mobile"), feature = "desktop"))]
#[allow(unused_imports)]
use dioxus::desktop as platform;
#[cfg(feature = "mobile")]
#[allow(unused_imports)]
use dioxus::mobile as platform;

/// `OpenFolder + allow_many` and an empty filter pattern must both fail on the
/// device without opening the system picker.
pub fn options_validation() -> TestFuture {
    Box::pin(async {
        #[cfg(target_env = "ohos")]
        {
            let result = timeout::with_timeout(Duration::from_secs(10), async {
                use platform::file_dialog::{
                    show, FileDialogFilter, FileDialogOptions, FileDialogType,
                };

                let folder = FileDialogOptions {
                    dialog_type: FileDialogType::OpenFolder,
                    allow_many: true,
                    suggested_name: None,
                    default_location: None,
                    filters: Vec::new(),
                    parent_window_id: 0,
                };
                let folder_error = show(folder).await.err().map(|error| error.to_string());

                let empty_filter = FileDialogOptions {
                    dialog_type: FileDialogType::OpenFile,
                    allow_many: false,
                    suggested_name: None,
                    default_location: None,
                    filters: vec![FileDialogFilter {
                        name: None,
                        pattern: String::new(),
                    }],
                    parent_window_id: 0,
                };
                let filter_error = show(empty_filter)
                    .await
                    .err()
                    .map(|error| error.to_string());

                (folder_error, filter_error)
            })
            .await;

            match result {
                Some((Some(folder_error), Some(filter_error))) => {
                    if !folder_error.contains("allow_many") {
                        return TestOutcome::Fail(format!(
                            "unexpected folder error: {folder_error}"
                        ));
                    }
                    if !filter_error.contains("must not be empty") {
                        return TestOutcome::Fail(format!(
                            "unexpected filter error: {filter_error}"
                        ));
                    }
                    TestOutcome::Pass
                }
                Some((folder_error, filter_error)) => TestOutcome::Fail(format!(
                    "invalid options were accepted (folder={folder_error:?}, filter={filter_error:?})"
                )),
                None => TestOutcome::Fail("validation did not return within 10s".to_string()),
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            TestOutcome::Skip("the file dialog bridge is OHOS-only".to_string())
        }
    })
}
