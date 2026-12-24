//! OHOS system file dialog: options, validation, URI conversion and the
//! `ohos.files` bridge.
//!
//! HTML `<input type=file>` requests flow through the shared accept mapping
//! ([`accept_to_filters`]); runtime callers build [`FileDialogOptions`]
//! directly. Options are validated on the Dioxus side before the bridge is
//! called so an invalid combination fails without opening the system picker.
//!
//! Selection results are file URIs. [`file_uri_to_path`] maps the
//! `file://docs/` and `file:///` forms to percent-decoded filesystem paths and
//! rejects media or non-file URIs.

use std::{collections::HashSet, path::PathBuf, str::FromStr};

use crate::file_upload::{mime_to_extensions, Filters};

/// Kind of file dialog to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialogType {
    /// Pick one or more existing files.
    OpenFile,
    /// Pick a save target.
    SaveFile,
    /// Pick an existing directory.
    OpenFolder,
    /// Let the user choose files or directories.
    OpenMixed,
}

impl FileDialogType {
    /// The ArkTS dialog type string.
    // Only the OHOS plugin bridge calls this; host tests exercise it as well.
    #[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
    fn as_str(self) -> &'static str {
        match self {
            FileDialogType::OpenFile => "open-file",
            FileDialogType::SaveFile => "save-file",
            FileDialogType::OpenFolder => "open-folder",
            FileDialogType::OpenMixed => "open-mixed",
        }
    }
}

/// One filter group: an optional display name plus a `;`-separated suffix
/// pattern (e.g. `png;jpg`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialogFilter {
    /// Display name shown by the picker.
    pub name: Option<String>,
    /// Suffix pattern; must not contain `|`, `,` or whitespace.
    pub pattern: String,
}

/// Options for a file dialog request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialogOptions {
    /// Which picker to open.
    pub dialog_type: FileDialogType,
    /// Allow selecting multiple entries (not valid for save dialogs).
    pub allow_many: bool,
    /// Suggested file name (save dialogs only).
    pub suggested_name: Option<String>,
    /// Initial directory.
    pub default_location: Option<String>,
    /// Suffix filters.
    pub filters: Vec<FileDialogFilter>,
    /// Owning window id passed to the OHOS picker; must not be negative.
    pub parent_window_id: i32,
}

/// Converts the owning window id into the plugin-facing `i64`.
///
/// The id maps directly (including `0`); negative ids are rejected earlier by
/// [`FileDialogOptions::validate`].
// Only the OHOS plugin bridge and host tests need the converted id.
#[cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]
pub(crate) fn plugin_parent_window_id(options: &FileDialogOptions) -> i64 {
    i64::from(options.parent_window_id)
}

/// Maps a tao window id into the plugin-facing parent window id.
///
/// `0` is the plugin's sentinel for "no parent window"; missing or
/// out-of-range ids fall back to it instead of panicking.
// Only the OHOS window bridge and host tests call this; other builds skip it.
#[cfg_attr(not(any(test, target_env = "ohos")), allow(dead_code))]
pub(crate) fn dialog_parent_window_id(window_id: Option<i64>) -> i32 {
    window_id.and_then(|id| i32::try_from(id).ok()).unwrap_or(0)
}

impl FileDialogOptions {
    /// Validates the option combination before any bridge call.
    ///
    /// The checks run in a fixed order so the first failing rule yields a
    /// deterministic message.
    ///
    /// `OpenFolder` with `allow_many` is accepted: plugin-files supports
    /// multi-folder selection on API 26+, while older API levels fall back to
    /// selecting a single folder (platform limitation, not simulated here).
    /// `SaveFile` with `allow_many` is rejected because saving multiple targets
    /// is not meaningful.
    pub fn validate(&self) -> Result<(), String> {
        if self.parent_window_id < 0 {
            return Err("parent_window_id must not be negative".into());
        }
        if self.dialog_type == FileDialogType::SaveFile && self.allow_many {
            return Err("save-file dialogs do not support allow_many".into());
        }
        if self.suggested_name.is_some() && self.dialog_type != FileDialogType::SaveFile {
            return Err("suggested_name requires a save-file dialog".into());
        }
        if self
            .suggested_name
            .as_deref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err("suggested_name must not be empty".into());
        }
        for filter in &self.filters {
            if filter.pattern.trim().is_empty() {
                return Err("file dialog filter pattern must not be empty".into());
            }
            if filter.pattern.contains(['|', ','])
                || filter.pattern.chars().any(char::is_whitespace)
            {
                return Err(
                    "file dialog filter pattern must not contain '|', ',' or whitespace".into(),
                );
            }
            if filter
                .name
                .as_deref()
                .is_some_and(|name| name.trim().is_empty())
            {
                return Err("file dialog filter name must not be empty".into());
            }
        }
        if self
            .default_location
            .as_deref()
            .is_some_and(|location| location.trim().is_empty())
        {
            return Err("default_location must not be empty".into());
        }
        Ok(())
    }
}

/// Result of a completed file dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialogSelection {
    /// Selected file URIs, in selection order.
    pub files: Vec<String>,
    /// Selected filter index, or `-1` when the platform does not report one.
    pub filter_index: i32,
}

/// Maps an HTML `accept` attribute to a single suffix filter group.
///
/// Suffixes come from the shared [`Filters`] table, are deduplicated in order,
/// and only produce a filter when at least one suffix remains. The fixed name
/// `Files` avoids injecting `|`/`,` (which the ArkTS grammar treats specially)
/// from user-supplied MIME text.
pub fn accept_to_filters(accept: Option<&str>) -> Vec<FileDialogFilter> {
    let Some(accept) = accept else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut extensions = Vec::new();
    for part in accept.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Ok(filter) = Filters::from_str(part) else {
            continue;
        };
        let filter_extensions: Vec<&str> = match &filter {
            Filters::Mime(mime) => {
                let mapped = mime_to_extensions(mime);
                if mapped.is_empty() {
                    tracing::warn!("unsupported MIME type '{mime}' in accept filter; omitting");
                }
                mapped.to_vec()
            }
            other => other.as_extensions(),
        };
        for extension in filter_extensions {
            if !extension.is_empty() && seen.insert(extension.to_string()) {
                extensions.push(extension.to_string());
            }
        }
    }

    if extensions.is_empty() {
        Vec::new()
    } else {
        vec![FileDialogFilter {
            name: Some("Files".to_string()),
            pattern: extensions.join(";"),
        }]
    }
}

/// Converts a selected file URI into a filesystem path.
///
/// Accepts `file:///abs/path` and `file://docs/<path>` and percent-decodes the
/// result. Media library URIs (`media://...` and `file://media/...`) are
/// rejected because OHOS media URIs cannot be represented as filesystem paths
/// (platform limitation); other schemes, empty paths, invalid UTF-8 and
/// embedded NULs are rejected as well so callers can drop the individual
/// selection.
pub fn file_uri_to_path(uri: &str) -> Result<PathBuf, String> {
    let without_fragment = uri.split(['?', '#']).next().unwrap_or(uri);
    let Some(rest) = without_fragment.strip_prefix("file://") else {
        return Err(format!("not a file URI: {without_fragment}"));
    };

    let path = if rest.starts_with('/') {
        rest.to_string()
    } else {
        let Some((authority, tail)) = rest.split_once('/') else {
            return Err("file URI has an empty path".into());
        };
        match authority {
            "docs" if !tail.is_empty() => format!("/{tail}"),
            "docs" => return Err("file URI has an empty path".into()),
            "media" => return Err("unsupported file URI authority 'media'".into()),
            other => return Err(format!("unsupported file URI authority '{other}'")),
        }
    };

    let decoded = percent_encoding::percent_decode_str(&path)
        .decode_utf8()
        .map_err(|_| "file URI path is not valid UTF-8".to_string())?;
    if decoded.contains('\0') {
        return Err("file URI path contains NUL".into());
    }
    Ok(PathBuf::from(decoded.into_owned()))
}

#[cfg(target_env = "ohos")]
pub use imp::show;

#[cfg(target_env = "ohos")]
mod imp {
    use super::{FileDialogOptions, FileDialogSelection};
    use openharmony_ability_plugin_files::{
        FileDialogFilter as PluginFilter, FileDialogOptions as PluginOptions, FilesExt,
    };

    /// Shows the system file dialog and returns the selection.
    ///
    /// Options are validated first; an invalid combination returns an error
    /// without opening the picker.
    pub async fn show(options: FileDialogOptions) -> anyhow::Result<FileDialogSelection> {
        options.validate().map_err(anyhow::Error::msg)?;
        let parent_window_id = super::plugin_parent_window_id(&options);

        let app = crate::launch::ohos_app()
            .ok_or_else(|| anyhow::anyhow!("OHOS ability runtime is not initialized"))?;

        let filters = options
            .filters
            .iter()
            .map(|filter| {
                let mut plugin_filter = PluginFilter::new();
                if let Some(name) = &filter.name {
                    plugin_filter = plugin_filter.name(name.clone());
                }
                plugin_filter.pattern(filter.pattern.clone())
            })
            .collect();

        let mut request = PluginOptions::new(options.dialog_type.as_str()).filters(filters);
        request = request.allow_many(options.allow_many);
        if let Some(suggested_name) = options.suggested_name {
            request = request.suggested_name(suggested_name);
        }
        if let Some(default_location) = options.default_location {
            request = request.default_location(default_location);
        }
        request = request.parent_window_id(parent_window_id);

        let response = app
            .show_file_dialog(request)
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))?;

        Ok(FileDialogSelection {
            files: response.files,
            filter_index: response.filter,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(dialog_type: FileDialogType) -> FileDialogOptions {
        FileDialogOptions {
            dialog_type,
            allow_many: false,
            suggested_name: None,
            default_location: None,
            filters: Vec::new(),
            parent_window_id: 0,
        }
    }

    /// UT for `FileDialogOptions::validate` with an open-folder multi-select request.
    /// # Brief: open-folder dialogs accept allow_many while save-file dialogs reject it.
    #[test]
    fn ut_open_folder_with_allow_many_validates() {
        let mut opts = options(FileDialogType::OpenFolder);
        opts.allow_many = true;
        assert_eq!(opts.validate(), Ok(()));

        let mut opts = options(FileDialogType::SaveFile);
        opts.allow_many = true;
        assert_eq!(
            opts.validate(),
            Err("save-file dialogs do not support allow_many".to_string())
        );
    }

    #[test]
    fn save_with_allow_many_is_rejected() {
        let mut opts = options(FileDialogType::SaveFile);
        opts.allow_many = true;
        assert_eq!(
            opts.validate(),
            Err("save-file dialogs do not support allow_many".to_string())
        );
    }

    #[test]
    fn empty_filter_pattern_is_rejected() {
        for pattern in ["", "   "] {
            let mut opts = options(FileDialogType::OpenFile);
            opts.filters = vec![FileDialogFilter {
                name: None,
                pattern: pattern.to_string(),
            }];
            assert_eq!(
                opts.validate(),
                Err("file dialog filter pattern must not be empty".to_string())
            );
        }
    }

    #[test]
    fn blank_suggested_name_is_rejected() {
        let mut opts = options(FileDialogType::SaveFile);
        opts.suggested_name = Some("  ".to_string());
        assert_eq!(
            opts.validate(),
            Err("suggested_name must not be empty".to_string())
        );
    }

    #[test]
    fn filter_pattern_with_separators_is_rejected() {
        for pattern in ["a|b", "a,b", "a b"] {
            let mut opts = options(FileDialogType::OpenFile);
            opts.filters = vec![FileDialogFilter {
                name: None,
                pattern: pattern.to_string(),
            }];
            assert_eq!(
                opts.validate(),
                Err(
                    "file dialog filter pattern must not contain '|', ',' or whitespace"
                        .to_string()
                )
            );
        }
    }

    #[test]
    fn blank_filter_name_is_rejected() {
        let mut opts = options(FileDialogType::OpenFile);
        opts.filters = vec![FileDialogFilter {
            name: Some(" ".to_string()),
            pattern: "txt".to_string(),
        }];
        assert_eq!(
            opts.validate(),
            Err("file dialog filter name must not be empty".to_string())
        );
    }

    #[test]
    fn blank_default_location_is_rejected() {
        let mut opts = options(FileDialogType::OpenFile);
        opts.default_location = Some(" ".to_string());
        assert_eq!(
            opts.validate(),
            Err("default_location must not be empty".to_string())
        );
    }

    #[test]
    fn suggested_name_outside_save_is_rejected() {
        let mut opts = options(FileDialogType::OpenFile);
        opts.suggested_name = Some("a.txt".to_string());
        assert_eq!(
            opts.validate(),
            Err("suggested_name requires a save-file dialog".to_string())
        );
    }

    #[test]
    fn negative_parent_window_is_rejected() {
        let mut opts = options(FileDialogType::OpenFile);
        opts.parent_window_id = -1;
        assert_eq!(
            opts.validate(),
            Err("parent_window_id must not be negative".to_string())
        );
        opts.parent_window_id = 0;
        assert_eq!(opts.validate(), Ok(()));
    }

    /// UT for `plugin_parent_window_id`.
    /// # Brief: ids map directly to i64, including zero and negative values.
    #[test]
    fn ut_plugin_parent_window_id_maps_ids() {
        let mut opts = options(FileDialogType::OpenFile);
        assert_eq!(plugin_parent_window_id(&opts), 0);
        opts.parent_window_id = 42;
        assert_eq!(plugin_parent_window_id(&opts), 42);
        opts.parent_window_id = -1;
        assert_eq!(plugin_parent_window_id(&opts), -1);
    }

    /// UT for `dialog_parent_window_id`.
    /// # Brief: valid ids map directly while missing or out-of-range ids use the 0 sentinel.
    #[test]
    fn ut_dialog_parent_window_id_maps_valid_and_invalid() {
        assert_eq!(dialog_parent_window_id(Some(7)), 7);
        assert_eq!(dialog_parent_window_id(Some(0)), 0);
        assert_eq!(dialog_parent_window_id(None), 0);
        assert_eq!(dialog_parent_window_id(Some(i64::MAX)), 0);
    }

    #[test]
    fn valid_save_options_pass_validation() {
        let mut opts = options(FileDialogType::SaveFile);
        opts.suggested_name = Some("report.txt".to_string());
        opts.filters = vec![FileDialogFilter {
            name: Some("Text".to_string()),
            pattern: "txt".to_string(),
        }];
        assert_eq!(opts.validate(), Ok(()));
    }

    #[test]
    fn accept_maps_to_suffix_filter() {
        assert_eq!(
            accept_to_filters(Some(".png,image/*")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "png;jpg;jpeg;gif;webp".to_string(),
            }]
        );
        assert_eq!(
            accept_to_filters(Some(".txt,text/plain")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "txt".to_string(),
            }]
        );
    }

    /// UT for `accept_to_filters` with MIME-only accept values.
    /// # Brief: known MIME types map to suffix patterns and empty input yields no filter.
    #[test]
    fn mime_only_accept_maps_to_extensions() {
        assert_eq!(
            accept_to_filters(Some("image/png,text/plain")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "png;txt".to_string(),
            }]
        );
        assert!(accept_to_filters(None).is_empty());
        assert!(accept_to_filters(Some("")).is_empty());
    }

    /// UT for `accept_to_filters` with the full MIME-only table.
    /// # Brief: every supported MIME maps to its exact suffix pattern with the fixed
    /// `Files` name; unknown MIME yields no filter and the omission warning stays in place.
    #[test]
    fn ut_accept_to_filters_maps_mime_and_skips_unknown() {
        let table: &[(&str, &str)] = &[
            ("image/png", "png"),
            ("image/jpeg", "jpg;jpeg"),
            ("image/gif", "gif"),
            ("image/webp", "webp"),
            ("image/bmp", "bmp"),
            ("image/avif", "avif"),
            ("image/tiff", "tif;tiff"),
            ("audio/mpeg", "mp3"),
            ("audio/wav", "wav"),
            ("audio/x-wav", "wav"),
            ("audio/ogg", "ogg"),
            ("audio/aac", "aac"),
            ("audio/flac", "flac"),
            ("audio/mp4", "m4a"),
            ("video/mp4", "mp4"),
            ("video/webm", "webm"),
            ("video/quicktime", "mov"),
            ("video/x-msvideo", "avi"),
            ("video/mpeg", "mpeg;mpg"),
            ("text/plain", "txt"),
            ("text/html", "html;htm"),
            ("text/css", "css"),
            ("text/csv", "csv"),
            ("text/xml", "xml"),
            ("application/xml", "xml"),
            ("text/markdown", "md"),
            ("application/json", "json"),
            ("application/pdf", "pdf"),
            ("application/rtf", "rtf"),
            ("application/zip", "zip"),
            ("application/gzip", "gz"),
            ("application/x-tar", "tar"),
            ("application/x-7z-compressed", "7z"),
            ("application/vnd.rar", "rar"),
            ("application/wasm", "wasm"),
        ];
        for (mime, expected) in table {
            assert_eq!(
                accept_to_filters(Some(mime)),
                vec![FileDialogFilter {
                    name: Some("Files".to_string()),
                    pattern: (*expected).to_string(),
                }],
                "mime: {mime}"
            );
        }

        assert_eq!(
            accept_to_filters(Some("image/png, image/jpeg")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "png;jpg;jpeg".to_string(),
            }]
        );
        assert_eq!(
            accept_to_filters(Some("IMAGE/PNG; charset=utf-8")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "png".to_string(),
            }]
        );
        assert_eq!(
            accept_to_filters(Some(".txt,application/x-unknown")),
            vec![FileDialogFilter {
                name: Some("Files".to_string()),
                pattern: "txt".to_string(),
            }]
        );
        assert!(accept_to_filters(Some("application/x-unknown")).is_empty());

        let production = include_str!("file_dialog.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment");
        assert!(
            production.contains(
                "tracing::warn!(\"unsupported MIME type '{mime}' in accept filter; omitting\");"
            ),
            "unknown MIME warning must stay in accept_to_filters"
        );
    }

    /// UT for `FileDialogType::as_str`.
    /// # Brief: each dialog type maps to its ArkTS wire string.
    #[test]
    fn ut_file_dialog_type_as_str() {
        assert_eq!(FileDialogType::OpenFile.as_str(), "open-file");
        assert_eq!(FileDialogType::SaveFile.as_str(), "save-file");
        assert_eq!(FileDialogType::OpenFolder.as_str(), "open-folder");
        assert_eq!(FileDialogType::OpenMixed.as_str(), "open-mixed");
    }

    /// UT source guard for dead-code allowances in `file_dialog.rs`.
    /// # Brief: only the three documented, precisely gated host/OHOS allows remain and
    /// each carries an OHOS/test rationale comment.
    #[test]
    fn ut_no_unjustified_dead_code_allow() {
        let production = include_str!("file_dialog.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment")
            .replace("\r\n", "\n");
        assert!(!production.contains("#[allow(dead_code)]"));
        assert!(!production.contains("#[allow(unused)]"));
        let occurrences: Vec<usize> = production
            .match_indices("allow(dead_code)")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(occurrences.len(), 3, "unexpected allow(dead_code) count");
        for index in occurrences {
            let header = &production[index.saturating_sub(400)..index];
            assert!(
                header.contains("#[cfg_attr(not(target_env = \"ohos\"), ")
                    || header.contains("#[cfg_attr(not(any(test, target_env = \"ohos\")), "),
                "allow(dead_code) must be precisely gated: {header}"
            );
            assert!(
                header.contains("OHOS"),
                "allow(dead_code) needs an OHOS rationale comment: {header}"
            );
            assert!(
                header.contains("host test"),
                "allow(dead_code) needs a host test rationale comment: {header}"
            );
        }
    }

    #[test]
    fn docs_file_uri_converts_to_decoded_path() {
        assert_eq!(
            file_uri_to_path("file://docs/storage/Users/currentUser/Documents/My%20File.txt"),
            Ok(PathBuf::from(
                "/storage/Users/currentUser/Documents/My File.txt"
            ))
        );
        assert_eq!(
            file_uri_to_path("file:///abs/path/a.txt?x=1#frag"),
            Ok(PathBuf::from("/abs/path/a.txt"))
        );
    }

    #[test]
    fn media_and_non_file_uris_are_dropped() {
        assert!(file_uri_to_path("file://media/Photo/1.jpg").is_err());
        assert!(file_uri_to_path("media://authority/1").is_err());
        assert!(file_uri_to_path("http://example.com/a").is_err());
        assert_eq!(
            file_uri_to_path("file://docs/a.txt"),
            Ok(PathBuf::from("/a.txt"))
        );
        assert_eq!(
            file_uri_to_path("file:///data/a.txt"),
            Ok(PathBuf::from("/data/a.txt"))
        );
    }

    #[test]
    fn empty_file_uri_is_dropped() {
        assert_eq!(file_uri_to_path(""), Err("not a file URI: ".to_string()));
        assert!(file_uri_to_path("file://docs/").is_err());
        assert!(file_uri_to_path("file://").is_err());
    }
}
