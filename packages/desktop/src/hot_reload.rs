//! Pure hot-patch status and toast decisions for the desktop app.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PatchStatus {
    None,
    Succeeded,
    Failed(String),
}

pub(crate) fn patch_status(
    jump_table_present: bool,
    apply_error: Option<&str>,
) -> PatchStatus {
    match (jump_table_present, apply_error) {
        (_, Some(err)) => PatchStatus::Failed(err.to_string()),
        (true, None) => PatchStatus::Succeeded,
        (false, None) => PatchStatus::None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatchToast {
    pub title: &'static str,
    pub message: String,
    pub level: &'static str,
}

pub(crate) fn patch_toast(status: &PatchStatus, build_id_matches: bool) -> Option<PatchToast> {
    match status {
        PatchStatus::Failed(err) => Some(PatchToast {
            title: "Hot-patch failed",
            message: err.clone(),
            level: "error",
        }),
        PatchStatus::Succeeded if build_id_matches => Some(PatchToast {
            title: "Hot-patch success!",
            message: "The hot-patch was applied successfully".to_string(),
            level: "success",
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_patch_status_and_toast_matrix() {
        let none = patch_status(false, None);
        assert_eq!(none, PatchStatus::None);
        assert_eq!(patch_toast(&none, true), None);
        assert_eq!(patch_toast(&none, false), None);

        let succeeded = patch_status(true, None);
        assert_eq!(succeeded, PatchStatus::Succeeded);
        let success_toast = patch_toast(&succeeded, true).expect("success toast");
        assert_eq!(success_toast.title, "Hot-patch success!");
        assert_eq!(success_toast.level, "success");
        assert_eq!(patch_toast(&succeeded, false), None);

        for jump_table_present in [false, true] {
            let failed = patch_status(jump_table_present, Some("boom"));
            assert_eq!(failed, PatchStatus::Failed("boom".to_string()));
            for matches in [true, false] {
                let toast = patch_toast(&failed, matches).expect("failure toast");
                assert_eq!(toast.title, "Hot-patch failed");
                assert_eq!(toast.message, "boom");
                assert_eq!(toast.level, "error");
            }
        }
    }
}
