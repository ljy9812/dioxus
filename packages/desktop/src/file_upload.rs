use dioxus_html::{
    geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint},
    input_data::{MouseButton, MouseButtonSet},
    point_interaction::{
        InteractionElementOffset, InteractionLocation, ModifiersInteraction, PointerInteraction,
    },
    FileData, FormValue, HasDataTransferData, HasDragData, HasFileData, HasFormData, HasMouseData,
    NativeFileData, SerializedDataTransfer, SerializedFormObject, SerializedPointInteraction,
};

use serde::{Deserialize, Serialize};
use std::{cell::RefCell, path::PathBuf, rc::Rc, str::FromStr};
use wry::DragDropEvent;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct FileDialogRequest {
    #[serde(default)]
    accept: Option<String>,
    multiple: bool,
    directory: bool,
    pub event: String,
    pub target: usize,
    pub bubbles: bool,
    pub target_name: String,
    pub values: Vec<SerializedFormObject>,
}

impl FileDialogRequest {
    #[cfg(all(
        not(target_env = "ohos"),
        not(any(
            target_os = "windows",
            target_os = "macos",
            all(target_os = "linux", not(target_env = "ohos")),
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        ))
    ))]
    pub(crate) fn get_file_event(&self) -> Vec<PathBuf> {
        vec![]
    }

    #[cfg(all(
        not(target_env = "ohos"),
        not(any(
            target_os = "windows",
            target_os = "macos",
            all(target_os = "linux", not(target_env = "ohos")),
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        ))
    ))]
    pub(crate) fn get_file_event_sync(&self) -> Vec<PathBuf> {
        vec![]
    }

    #[cfg(all(
        not(target_env = "ohos"),
        not(any(
            target_os = "windows",
            target_os = "macos",
            all(target_os = "linux", not(target_env = "ohos")),
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        ))
    ))]
    pub(crate) async fn get_file_event_async(&self) -> Vec<PathBuf> {
        vec![]
    }

    // With the tokio runtime the async dialog path is always used, so the
    // synchronous dialog helpers are dead on non-OHOS tokio builds.
    #[cfg_attr(
        all(not(target_env = "ohos"), feature = "tokio_runtime"),
        allow(dead_code)
    )]
    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        all(target_os = "linux", not(target_env = "ohos")),
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    pub(crate) fn get_file_event_sync(&self) -> Vec<PathBuf> {
        let dialog = rfd::FileDialog::new();
        if self.directory {
            self.get_file_event_for_folder(dialog)
        } else {
            self.get_file_event_for_file(dialog)
        }
    }

    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        all(target_os = "linux", not(target_env = "ohos")),
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    pub(crate) async fn get_file_event_async(&self) -> Vec<PathBuf> {
        let mut dialog = rfd::AsyncFileDialog::new();

        if self.directory {
            if self.multiple {
                dialog
                    .pick_folders()
                    .await
                    .into_iter()
                    .flatten()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            } else {
                dialog
                    .pick_folder()
                    .await
                    .into_iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            }
        } else {
            let filters: Vec<_> = self
                .accept
                .as_deref()
                .unwrap_or(".*")
                .split(',')
                .filter_map(|s| Filters::from_str(s.trim()).ok())
                .collect();

            let file_extensions: Vec<_> = filters
                .iter()
                .flat_map(|f| f.as_extensions().into_iter())
                .collect();

            let filter_name = file_extensions
                .iter()
                .map(|extension| format!("*.{extension}"))
                .collect::<Vec<_>>()
                .join(", ");

            dialog = dialog.add_filter(filter_name, file_extensions.as_slice());

            let files: Vec<_> = if self.multiple {
                dialog
                    .pick_files()
                    .await
                    .into_iter()
                    .flatten()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            } else {
                dialog
                    .pick_file()
                    .await
                    .into_iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            };

            files
        }
    }

    // Only reachable through `get_file_event_sync`, so dead on non-OHOS tokio
    // builds for the same reason.
    #[cfg_attr(
        all(not(target_env = "ohos"), feature = "tokio_runtime"),
        allow(dead_code)
    )]
    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        all(target_os = "linux", not(target_env = "ohos")),
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    fn get_file_event_for_file(&self, mut dialog: rfd::FileDialog) -> Vec<PathBuf> {
        let filters: Vec<_> = self
            .accept
            .as_deref()
            .unwrap_or(".*")
            .split(',')
            .filter_map(|s| Filters::from_str(s.trim()).ok())
            .collect();

        let file_extensions: Vec<_> = filters
            .iter()
            .flat_map(|f| f.as_extensions().into_iter())
            .collect();

        let filter_name = file_extensions
            .iter()
            .map(|extension| format!("*.{extension}"))
            .collect::<Vec<_>>()
            .join(", ");

        dialog = dialog.add_filter(filter_name, file_extensions.as_slice());

        let files: Vec<_> = if self.multiple {
            dialog.pick_files().into_iter().flatten().collect()
        } else {
            dialog.pick_file().into_iter().collect()
        };

        files
    }

    // Only reachable through `get_file_event_sync`, so dead on non-OHOS tokio
    // builds for the same reason.
    #[cfg_attr(
        all(not(target_env = "ohos"), feature = "tokio_runtime"),
        allow(dead_code)
    )]
    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        all(target_os = "linux", not(target_env = "ohos")),
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    fn get_file_event_for_folder(&self, dialog: rfd::FileDialog) -> Vec<PathBuf> {
        if self.multiple {
            dialog.pick_folders().into_iter().flatten().collect()
        } else {
            dialog.pick_folder().into_iter().collect()
        }
    }
}

/// Classified result of an OHOS file dialog request.
#[cfg(any(target_env = "ohos", test))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FileDialogOutcome {
    /// The user selected at least one file.
    Selected(Vec<PathBuf>),
    /// The user dismissed the picker without selecting anything.
    Canceled,
    /// The dialog failed before or during the picker call.
    Failed(String),
}

/// Maps OHOS picker URIs to filesystem paths, preserving selection order.
///
/// An empty selection means the user canceled. URIs that cannot be mapped to a
/// path are dropped with a warning; if the picker returned at least one URI
/// but none could be mapped, the dialog is treated as failed rather than
/// canceled.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn map_ohos_file_selection(uris: &[String]) -> Result<Vec<PathBuf>, String> {
    use crate::file_dialog::file_uri_to_path;

    if uris.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<PathBuf> = uris
        .iter()
        .filter_map(|uri| match file_uri_to_path(uri) {
            Ok(path) => Some(path),
            Err(error) => {
                tracing::warn!("dropping OHOS file selection '{uri}': {error}");
                None
            }
        })
        .collect();
    if paths.is_empty() {
        return Err(
            "OHOS file dialog failed: no selected file URI could be mapped to a path".to_string(),
        );
    }
    Ok(paths)
}

/// Classifies a raw file dialog result into selected, canceled or failed.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn classify_file_dialog_result(
    result: Result<Vec<PathBuf>, String>,
) -> FileDialogOutcome {
    match result {
        Ok(paths) if paths.is_empty() => FileDialogOutcome::Canceled,
        Ok(paths) => FileDialogOutcome::Selected(paths),
        Err(message) => FileDialogOutcome::Failed(message),
    }
}

#[cfg(target_env = "ohos")]
impl FileDialogRequest {
    /// Runs the OHOS system picker and returns the selected filesystem paths.
    ///
    /// Option validation failures and picker failures are returned as errors
    /// prefixed with `"invalid OHOS file dialog options: "` and
    /// `"OHOS file dialog failed: "` respectively. An empty selection maps to
    /// an empty path list (user cancel); URIs that cannot map to a path are
    /// dropped with a warning, and a non-empty selection with no mappable URI
    /// is an error.
    pub(crate) async fn try_get_file_event_async(
        &self,
        parent_window_id: i32,
    ) -> Result<Vec<PathBuf>, String> {
        use crate::file_dialog::{accept_to_filters, show, FileDialogOptions, FileDialogType};

        let dialog_type = if self.directory {
            FileDialogType::OpenFolder
        } else {
            FileDialogType::OpenFile
        };
        let options = FileDialogOptions {
            dialog_type,
            allow_many: self.multiple,
            suggested_name: None,
            default_location: None,
            filters: accept_to_filters(self.accept.as_deref()),
            parent_window_id,
        };
        options
            .validate()
            .map_err(|error| format!("invalid OHOS file dialog options: {error}"))?;

        match show(options).await {
            Ok(selection) => map_ohos_file_selection(&selection.files),
            Err(error) => Err(format!("OHOS file dialog failed: {error}")),
        }
    }
}

/// Maps a MIME type to its file extensions.
///
/// Surrounding whitespace, casing and `;`-separated parameters are ignored
/// before the lookup. Unknown MIME types yield an empty slice.
pub(crate) fn mime_to_extensions(mime: &str) -> &'static [&'static str] {
    let mime = mime.trim();
    let mime = mime
        .split(';')
        .next()
        .unwrap_or(mime)
        .trim()
        .to_ascii_lowercase();
    match mime.as_str() {
        "text/plain" => &["txt"],
        "text/html" => &["html", "htm"],
        "text/css" => &["css"],
        "text/csv" => &["csv"],
        "text/xml" => &["xml"],
        "application/xml" => &["xml"],
        "application/json" => &["json"],
        "application/pdf" => &["pdf"],
        "application/zip" => &["zip"],
        "application/gzip" => &["gz"],
        "application/rtf" => &["rtf"],
        "image/png" => &["png"],
        "image/jpeg" => &["jpg", "jpeg"],
        "image/gif" => &["gif"],
        "image/webp" => &["webp"],
        "image/svg+xml" => &["svg"],
        "image/bmp" => &["bmp"],
        "image/x-icon" => &["ico"],
        "audio/mpeg" => &["mp3"],
        "audio/wav" => &["wav"],
        "audio/x-wav" => &["wav"],
        "audio/ogg" => &["ogg"],
        "audio/aac" => &["aac"],
        "audio/flac" => &["flac"],
        "audio/mp4" => &["m4a"],
        "video/mp4" => &["mp4"],
        "video/webm" => &["webm"],
        "video/quicktime" => &["mov"],
        "video/x-msvideo" => &["avi"],
        "video/mpeg" => &["mpeg", "mpg"],
        "image/avif" => &["avif"],
        "image/tiff" => &["tif", "tiff"],
        "application/x-tar" => &["tar"],
        "application/x-7z-compressed" => &["7z"],
        "application/vnd.rar" => &["rar"],
        "text/markdown" => &["md"],
        "application/wasm" => &["wasm"],
        _ => &[],
    }
}

pub(crate) enum Filters {
    Extension(String),
    Mime(String),
    Audio,
    Video,
    Image,
}

impl Filters {
    pub(crate) fn as_extensions(&self) -> Vec<&str> {
        match self {
            Filters::Extension(extension) => vec![extension.as_str()],
            Filters::Mime(_) => vec![],
            Filters::Audio => vec!["mp3", "wav", "ogg"],
            Filters::Video => vec!["mp4", "webm"],
            Filters::Image => vec!["png", "jpg", "jpeg", "gif", "webp"],
        }
    }
}

impl FromStr for Filters {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(extension) = s.strip_prefix('.') {
            Ok(Filters::Extension(extension.to_string()))
        } else {
            match s {
                "audio/*" => Ok(Filters::Audio),
                "video/*" => Ok(Filters::Video),
                "image/*" => Ok(Filters::Image),
                _ => Ok(Filters::Mime(s.to_string())),
            }
        }
    }
}

#[derive(Clone)]
pub(crate) struct DesktopFormData {
    pub value: String,
    pub valid: bool,
    pub values: Vec<(String, FormValue)>,
}

impl DesktopFormData {
    #[cfg(any(target_env = "ohos", test))]
    pub fn new(values: Vec<(String, FormValue)>) -> Self {
        Self {
            value: String::new(),
            valid: true,
            values,
        }
    }
}

impl HasFileData for DesktopFormData {
    fn files(&self) -> Vec<FileData> {
        self.values
            .iter()
            .filter_map(|(_, v)| {
                if let FormValue::File(Some(f)) = v {
                    Some(f.clone())
                } else {
                    None
                }
            })
            .collect()
    }
}

impl HasFormData for DesktopFormData {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn value(&self) -> String {
        self.value.clone()
    }

    fn valid(&self) -> bool {
        self.valid
    }

    fn values(&self) -> Vec<(String, FormValue)> {
        self.values.clone()
    }
}

#[derive(Default, Clone)]
pub struct NativeFileHover {
    event: Rc<RefCell<Option<DragDropEvent>>>,
    paths: Rc<RefCell<Vec<PathBuf>>>,
}
impl NativeFileHover {
    pub fn set(&self, event: DragDropEvent) {
        match &event {
            DragDropEvent::Enter { paths, .. } => self.paths.borrow_mut().clone_from(paths),
            DragDropEvent::Drop { paths, .. } => self.paths.borrow_mut().clone_from(paths),
            _ => {}
        }
        self.event.borrow_mut().replace(event);
    }

    /// Returns the most recent native drag/drop event recorded for upstream API parity.
    #[expect(dead_code)]
    pub fn current(&self) -> Option<DragDropEvent> {
        self.event.borrow_mut().clone()
    }

    pub fn current_paths(&self) -> Vec<PathBuf> {
        self.paths.borrow_mut().clone()
    }
}

#[derive(Clone)]
pub(crate) struct DesktopFileDragEvent {
    pub mouse: SerializedPointInteraction,
    pub data_transfer: SerializedDataTransfer,
    pub files: Vec<PathBuf>,
}

impl HasFileData for DesktopFileDragEvent {
    fn files(&self) -> Vec<FileData> {
        self.files
            .iter()
            .cloned()
            .map(|f| FileData::new(DesktopFileData(f)))
            .collect()
    }
}

impl HasDataTransferData for DesktopFileDragEvent {
    fn data_transfer(&self) -> dioxus_html::DataTransfer {
        dioxus_html::DataTransfer::new(self.data_transfer.clone())
    }
}

impl HasDragData for DesktopFileDragEvent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl HasMouseData for DesktopFileDragEvent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl InteractionLocation for DesktopFileDragEvent {
    fn client_coordinates(&self) -> ClientPoint {
        self.mouse.client_coordinates()
    }

    fn page_coordinates(&self) -> PagePoint {
        self.mouse.page_coordinates()
    }

    fn screen_coordinates(&self) -> ScreenPoint {
        self.mouse.screen_coordinates()
    }
}

impl InteractionElementOffset for DesktopFileDragEvent {
    fn element_coordinates(&self) -> ElementPoint {
        self.mouse.element_coordinates()
    }

    fn coordinates(&self) -> Coordinates {
        self.mouse.coordinates()
    }
}

impl ModifiersInteraction for DesktopFileDragEvent {
    fn modifiers(&self) -> dioxus_html::Modifiers {
        self.mouse.modifiers()
    }
}

impl PointerInteraction for DesktopFileDragEvent {
    fn held_buttons(&self) -> MouseButtonSet {
        self.mouse.held_buttons()
    }

    fn trigger_button(&self) -> Option<MouseButton> {
        self.mouse.trigger_button()
    }
}

/// Reads a file's byte length, logging a warning and returning `0` when
/// metadata cannot be read.
fn file_size_or_zero(path: &std::path::Path) -> u64 {
    match std::fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(err) => {
            tracing::warn!("failed to read file metadata for {}: {err}", path.display());
            0
        }
    }
}

/// Runs blocking file I/O on a dedicated OS thread.
///
/// Returns `Err` when the thread cannot be spawned or when its result channel
/// is canceled. The work closure's own result is wrapped in `Ok`.
#[cfg(any(target_env = "ohos", test, not(feature = "tokio_runtime")))]
fn spawn_blocking_io<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    let (sender, receiver) = futures_channel::oneshot::channel();
    let spawn_result = std::thread::Builder::new()
        .name("dioxus-file-io".to_string())
        .spawn(move || {
            let _ = sender.send(work());
        });
    async move {
        match spawn_result {
            Ok(_handle) => match receiver.await {
                Ok(value) => Ok(value),
                Err(_) => Err("file IO thread was canceled".to_string()),
            },
            Err(err) => Err(format!("failed to spawn file IO thread: {err}")),
        }
    }
}

/// A desktop file handle that reads its bytes lazily.
///
/// # Metadata degradation
///
/// `NativeFileData::size` and `last_modified` are synchronous trait methods
/// that read file metadata on the caller thread (a single `stat`) and degrade
/// to `0` when the metadata cannot be read, without panicking. File contents
/// (`read_bytes`/`read_string`/`byte_stream`) stay asynchronous and never run
/// blocking reads on the caller thread: with `tokio_runtime` they use
/// `tokio::fs`, otherwise `spawn_blocking_io`.
#[derive(Clone)]
pub struct DesktopFileData(pub(crate) PathBuf);

/// Reads file bytes asynchronously using the platform-appropriate strategy.
async fn read_bytes_inner(path: PathBuf) -> Result<bytes::Bytes, dioxus_core::CapturedError> {
    #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
    {
        let bytes = tokio::fs::read(&path)
            .await
            .map_err(dioxus_core::CapturedError::from)?;
        Ok(bytes::Bytes::from(bytes))
    }
    #[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]
    {
        match spawn_blocking_io(move || std::fs::read(&path)).await {
            Ok(Ok(bytes)) => Ok(bytes::Bytes::from(bytes)),
            Ok(Err(err)) => Err(dioxus_core::CapturedError::from(err)),
            Err(message) => Err(dioxus_core::CapturedError::from(std::io::Error::other(
                message,
            ))),
        }
    }
}

/// Implements `NativeFileData`; `size`/`last_modified` are synchronous metadata
/// reads on the caller thread that degrade to `0`, while content reads are
/// asynchronous (see [`DesktopFileData`]).
impl NativeFileData for DesktopFileData {
    fn name(&self) -> String {
        self.0
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.0.to_string_lossy().into_owned())
    }

    fn size(&self) -> u64 {
        file_size_or_zero(&self.0)
    }

    /// Returns the file modification time in seconds since the Unix epoch.
    ///
    /// # Metadata degradation
    ///
    /// missing or unreadable metadata, or a modification time before the Unix
    /// epoch, degrades to `0` instead of panicking.
    fn last_modified(&self) -> u64 {
        std::fs::metadata(&self.0)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0)
    }

    fn read_bytes(
        &self,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<bytes::Bytes, dioxus_core::CapturedError>>
                + 'static,
        >,
    > {
        Box::pin(read_bytes_inner(self.0.clone()))
    }

    #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
    fn read_string(
        &self,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<String, dioxus_core::CapturedError>> + 'static>,
    > {
        let path = self.0.clone();
        Box::pin(async move {
            tokio::fs::read_to_string(&path)
                .await
                .map_err(dioxus_core::CapturedError::from)
        })
    }

    #[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]
    fn read_string(
        &self,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<String, dioxus_core::CapturedError>> + 'static>,
    > {
        let path = self.0.clone();
        Box::pin(async move {
            match spawn_blocking_io(move || std::fs::read_to_string(&path)).await {
                Ok(Ok(text)) => Ok(text),
                Ok(Err(err)) => Err(dioxus_core::CapturedError::from(err)),
                Err(message) => Err(dioxus_core::CapturedError::from(std::io::Error::other(
                    message,
                ))),
            }
        })
    }

    fn inner(&self) -> &dyn std::any::Any {
        &self.0
    }

    fn path(&self) -> PathBuf {
        self.0.clone()
    }

    fn byte_stream(
        &self,
    ) -> std::pin::Pin<
        Box<
            dyn futures_util::Stream<Item = Result<bytes::Bytes, dioxus_core::CapturedError>>
                + 'static
                + Send,
        >,
    > {
        Box::pin(futures_util::stream::once(read_bytes_inner(self.0.clone())))
    }

    fn content_type(&self) -> Option<String> {
        Some(
            dioxus_asset_resolver::native::get_mime_from_ext(
                self.0.extension().and_then(|ext| ext.to_str()),
            )
            .to_string(),
        )
    }
}

/// Marker type kept for upstream API parity; the private module does not re-export it.
#[expect(dead_code)]
pub struct DesktopDataTransfer {}

#[cfg(test)]
mod tests {
    use super::*;

    /// UT for `DesktopFileData::name` on normal and root paths.
    /// # Brief: normal paths return the file name; root paths fall back to the full path without panicking.
    #[test]
    fn ut_desktop_file_data_name_handles_root_path() {
        let file = DesktopFileData(PathBuf::from("/tmp/example.txt"));
        assert_eq!(file.name(), "example.txt");

        let root = DesktopFileData(PathBuf::from("/"));
        assert_eq!(root.name(), "/");
    }

    /// UT for `mime_to_extensions` table entries.
    /// # Brief: every documented MIME type maps to its extension list and an unknown type maps to an empty slice.
    #[test]
    fn ut_mime_to_extensions_table() {
        let table: &[(&str, &[&str])] = &[
            ("text/plain", &["txt"]),
            ("text/html", &["html", "htm"]),
            ("text/css", &["css"]),
            ("text/csv", &["csv"]),
            ("text/xml", &["xml"]),
            ("application/xml", &["xml"]),
            ("application/json", &["json"]),
            ("application/pdf", &["pdf"]),
            ("application/zip", &["zip"]),
            ("application/gzip", &["gz"]),
            ("application/rtf", &["rtf"]),
            ("image/png", &["png"]),
            ("image/jpeg", &["jpg", "jpeg"]),
            ("image/gif", &["gif"]),
            ("image/webp", &["webp"]),
            ("image/svg+xml", &["svg"]),
            ("image/bmp", &["bmp"]),
            ("image/x-icon", &["ico"]),
            ("image/avif", &["avif"]),
            ("image/tiff", &["tif", "tiff"]),
            ("audio/mpeg", &["mp3"]),
            ("audio/wav", &["wav"]),
            ("audio/x-wav", &["wav"]),
            ("audio/ogg", &["ogg"]),
            ("audio/aac", &["aac"]),
            ("audio/flac", &["flac"]),
            ("audio/mp4", &["m4a"]),
            ("video/mp4", &["mp4"]),
            ("video/webm", &["webm"]),
            ("video/quicktime", &["mov"]),
            ("video/x-msvideo", &["avi"]),
            ("video/mpeg", &["mpeg", "mpg"]),
            ("application/x-tar", &["tar"]),
            ("application/x-7z-compressed", &["7z"]),
            ("application/vnd.rar", &["rar"]),
            ("text/markdown", &["md"]),
            ("application/wasm", &["wasm"]),
        ];
        assert_eq!(table.len(), 37);
        let mut seen = std::collections::BTreeSet::new();
        for (mime, expected) in table {
            assert!(seen.insert(*mime), "duplicate mime in table: {mime}");
            assert!(!expected.is_empty(), "empty extension list for {mime}");
            assert_eq!(mime_to_extensions(mime), *expected, "mime: {mime}");
        }
        assert!(mime_to_extensions("application/x-unknown").is_empty());
        assert!(mime_to_extensions("application/x-unknown; charset=utf-8").is_empty());
    }

    /// UT for `mime_to_extensions` input normalization.
    /// # Brief: surrounding whitespace, casing and parameters are ignored before the table lookup.
    #[test]
    fn ut_mime_to_extensions_normalizes_case_and_parameters() {
        assert_eq!(mime_to_extensions("Image/PNG; charset=utf-8"), &["png"]);
        assert_eq!(
            mime_to_extensions("  TEXT/PLAIN ; charset=utf-8 "),
            &["txt"]
        );
    }

    /// UT for `mime_to_extensions` with unknown MIME types.
    /// # Brief: unknown MIME types yield an empty extension slice.
    #[test]
    fn ut_mime_to_extensions_unknown_is_empty() {
        assert_eq!(mime_to_extensions("application/x-unknown"), &[] as &[&str]);
        assert_eq!(mime_to_extensions(""), &[] as &[&str]);
    }

    #[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]
    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        use std::task::{Context, Poll, Wake, Waker};
        struct NoopWaker;
        impl Wake for NoopWaker {
            fn wake(self: std::sync::Arc<Self>) {}
        }
        let waker = Waker::from(std::sync::Arc::new(NoopWaker));
        let mut context = Context::from_waker(&waker);
        let mut future = Box::pin(future);
        loop {
            match future.as_mut().poll(&mut context) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    fn run_io_future<F: std::future::Future>(future: F) -> F::Output {
        #[cfg(all(feature = "tokio_runtime", not(target_env = "ohos")))]
        {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("test runtime should build")
                .block_on(future)
        }
        #[cfg(not(all(feature = "tokio_runtime", not(target_env = "ohos"))))]
        {
            block_on(future)
        }
    }

    fn unique_temp_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dioxus-ohos-upload-{label}-{}.txt",
            std::process::id()
        ))
    }

    /// UT for `classify_file_dialog_result`.
    /// # Brief: empty selections are canceled, non-empty are selected and errors are failed.
    #[test]
    fn ut_classify_file_dialog_result() {
        assert_eq!(
            classify_file_dialog_result(Ok(vec![])),
            FileDialogOutcome::Canceled
        );
        assert_eq!(
            classify_file_dialog_result(Ok(vec![PathBuf::from("/a")])),
            FileDialogOutcome::Selected(vec![PathBuf::from("/a")])
        );
        assert_eq!(
            classify_file_dialog_result(Err("boom".to_string())),
            FileDialogOutcome::Failed("boom".to_string())
        );
    }

    /// UT for `file_size_or_zero` on a missing file.
    /// # Brief: missing metadata yields zero instead of panicking.
    #[test]
    fn ut_file_size_or_zero_missing_file_returns_zero() {
        let missing = unique_temp_path("missing-size");
        let _ = std::fs::remove_file(&missing);
        assert_eq!(file_size_or_zero(&missing), 0);
    }

    /// UT for `DesktopFileData` async reads on an existing file.
    /// # Brief: read_bytes and read_string return the file contents off the main thread.
    #[test]
    fn ut_desktop_file_data_reads_existing_file_async() {
        let path = unique_temp_path("existing");
        std::fs::write(&path, b"hello").expect("temp file should be writable");
        let data = DesktopFileData(path.clone());
        assert_eq!(data.size(), 5);
        let bytes = run_io_future(data.read_bytes()).expect("read_bytes should succeed");
        assert_eq!(bytes.as_ref(), b"hello");
        let text = run_io_future(data.read_string()).expect("read_string should succeed");
        assert_eq!(text, "hello");
        let _ = std::fs::remove_file(&path);
    }

    /// UT for `DesktopFileData::size` on a missing file.
    /// # Brief: missing metadata yields zero.
    #[test]
    fn ut_desktop_file_data_size_missing_returns_zero() {
        let missing = unique_temp_path("missing-data");
        let _ = std::fs::remove_file(&missing);
        assert_eq!(DesktopFileData(missing).size(), 0);
    }

    /// UT for `DesktopFileData::last_modified` on missing and unreadable paths.
    /// # Brief: missing files and paths that cannot be stat'ed yield `0u64` without panicking.
    #[test]
    fn ut_desktop_file_data_last_modified_missing_returns_zero() {
        let missing = unique_temp_path("missing-mtime");
        let _ = std::fs::remove_file(&missing);
        let missing_mtime: u64 = DesktopFileData(missing.clone()).last_modified();
        assert_eq!(missing_mtime, 0u64);

        // A path nested under a regular file can never be stat'ed.
        let parent_file = unique_temp_path("not-a-dir");
        std::fs::write(&parent_file, b"x").expect("temp file should be writable");
        let nested = parent_file.join("child");
        assert_eq!(DesktopFileData(nested).last_modified(), 0u64);
        let _ = std::fs::remove_file(&parent_file);

        // An empty path is unreadable metadata as well.
        assert_eq!(DesktopFileData(PathBuf::new()).last_modified(), 0u64);
    }

    /// UT for `DesktopFileData::read_bytes` on a missing file.
    /// # Brief: reading a missing file returns an error.
    #[test]
    fn ut_desktop_file_data_read_bytes_missing_returns_err() {
        let missing = unique_temp_path("missing-read");
        let _ = std::fs::remove_file(&missing);
        let data = DesktopFileData(missing);
        assert!(run_io_future(data.read_bytes()).is_err());
    }

    /// UT for `spawn_blocking_io` success path.
    /// # Brief: work runs on a worker thread and its value is returned.
    #[test]
    fn ut_spawn_blocking_io_returns_work_result() {
        assert_eq!(run_io_future(spawn_blocking_io(|| 42)), Ok(42));
    }

    /// UT for `spawn_blocking_io` preserving a work error value.
    /// # Brief: a work result of Err is wrapped in Ok without being flattened.
    #[test]
    fn ut_spawn_blocking_io_preserves_error_value() {
        assert_eq!(
            run_io_future(spawn_blocking_io(|| Err::<(), String>("x".to_string()))),
            Ok(Err("x".to_string()))
        );
    }

    /// UT for `map_ohos_file_selection` empty, partial-bad and all-bad URIs.
    /// # Brief: empty is cancel, bad URIs are skipped keeping order, and all-bad is an error.
    #[test]
    fn ut_map_ohos_file_selection_matrix() {
        assert_eq!(map_ohos_file_selection(&[]), Ok(vec![]));

        let mixed = vec![
            "file://docs/a/b.txt".to_string(),
            "file://media/x".to_string(),
            "file://docs/c d.txt".to_string(),
        ];
        assert_eq!(
            map_ohos_file_selection(&mixed),
            Ok(vec![PathBuf::from("/a/b.txt"), PathBuf::from("/c d.txt"),])
        );

        let all_bad = vec!["file://media/x".to_string(), "http://x".to_string()];
        assert_eq!(
            map_ohos_file_selection(&all_bad),
            Err(
                "OHOS file dialog failed: no selected file URI could be mapped to a path"
                    .to_string()
            )
        );
    }

    /// UT for `DesktopFileData` metadata on an existing file.
    /// # Brief: size matches content length and last_modified matches the filesystem timestamp.
    #[test]
    fn ut_desktop_file_data_metadata_matches_existing_file() {
        let path = unique_temp_path("metadata");
        std::fs::write(&path, b"hello").expect("temp file should be writable");
        let data = DesktopFileData(path.clone());
        assert_eq!(data.size(), 5);
        let expected = std::fs::metadata(&path)
            .expect("metadata should exist")
            .modified()
            .expect("modified time should exist")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("mtime should be after the epoch")
            .as_secs();
        assert_eq!(data.last_modified(), expected);
        let _ = std::fs::remove_file(&path);
    }

    /// Source assertion for metadata degradation documentation.
    /// # Brief: docs state synchronous caller-thread metadata reads that degrade to 0
    /// and asynchronous content reads via spawn_blocking_io; `last_modified` documents
    /// missing/unreadable metadata degrading to 0.
    #[test]
    fn ut_desktop_file_data_metadata_degradation_documented_source() {
        let production = include_str!("file_upload.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production.find("/// A desktop file handle").unwrap();
        let end = production[start..].find("fn name(&self)").unwrap() + start;
        let docs = &production[start..end];
        assert!(docs.contains("synchronous"), "docs: {docs}");
        assert!(docs.contains("caller thread"), "docs: {docs}");
        assert!(docs.contains("`0`"), "docs: {docs}");
        assert!(docs.contains("spawn_blocking_io"), "docs: {docs}");

        let mtime_start = production
            .find("    fn last_modified(&self) -> u64 {")
            .unwrap();
        let mtime_header = &production[..mtime_start];
        let doc_lines: Vec<&str> = mtime_header
            .trim_end()
            .lines()
            .rev()
            .take_while(|line| line.trim_start().starts_with("///"))
            .collect();
        let mtime_docs = doc_lines.join("\n");
        assert!(
            mtime_docs.contains("missing") && mtime_docs.contains("unreadable"),
            "last_modified docs: {mtime_docs}"
        );
        assert!(
            mtime_docs.contains("`0`"),
            "last_modified docs: {mtime_docs}"
        );
    }

    /// Source assertion for file upload module hygiene.
    /// # Brief: no module-level allow(unused), no unused tokio imports, cfg replaces
    /// the spawn_blocking_io allow, and impl FileDialogRequest has no allow(unused).
    #[test]
    fn ut_file_upload_module_hygiene_source() {
        let production = include_str!("file_upload.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("#![allow(unused)]"));
        assert!(!production.contains("tokio::{fs::File, io::AsyncReadExt}"));
        assert!(production.contains(
            "#[cfg(any(target_env = \"ohos\", test, not(feature = \"tokio_runtime\")))]\nfn spawn_blocking_io"
        ));
        let spawn_idx = production.find("fn spawn_blocking_io").unwrap();
        let spawn_header = &production[spawn_idx.saturating_sub(200)..spawn_idx];
        assert!(
            !spawn_header.contains("allow(dead_code)"),
            "header: {spawn_header}"
        );
        assert!(!production.contains("#[allow(unused)]\nimpl FileDialogRequest"));
    }

    /// Source assertion for removed dead wrapper and helper.
    /// # Brief: the OHOS-only get_file_event_async(parent_window_id) wrapper and persist_window_state_enabled are gone; map_ohos_file_selection is present.
    #[test]
    fn ut_dead_wrapper_and_helper_removed_source() {
        let production = include_str!("file_upload.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("fn get_file_event_async(&self, parent_window_id: i32)"));
        assert!(production.contains("map_ohos_file_selection"));
        let app = include_str!("app.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!app.contains("fn persist_window_state_enabled"));
    }

    /// Source assertion for allow hygiene in file_upload.rs.
    /// # Brief: remaining allow(dead_code) attributes are exactly the scoped
    /// `cfg_attr(all(not(target_env = "ohos"), feature = "tokio_runtime"), allow(dead_code))`
    /// attribute on the synchronous dialog helpers, with no bare allows anywhere.
    #[test]
    fn ut_no_unjustified_allow_in_p2_scope_source() {
        let production = include_str!("file_upload.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(!production.contains("#[allow(unused)]"));
        assert!(!production.contains("#![allow("));
        assert!(!production.contains("#[allow(dead_code)]"));
        assert!(!production.contains("#[allow("));
        let expected_attr =
            "#[cfg_attr(all(not(target_env=\"ohos\"),feature=\"tokio_runtime\"),allow(dead_code))]";
        let mut count = 0;
        for (index, _) in production.match_indices("allow(dead_code)") {
            count += 1;
            let header = &production[..index];
            let attr_start = header.rfind("#[cfg_attr(").unwrap_or_else(|| {
                panic!(
                    "unscoped allow(dead_code): {}",
                    &header[header.len().saturating_sub(200)..]
                )
            });
            let attr_end = production[attr_start..]
                .find(")]")
                .map(|offset| attr_start + offset + 2)
                .unwrap_or(production.len());
            let compact: String = production[attr_start..attr_end]
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            assert_eq!(
                compact, expected_attr,
                "allow(dead_code) attribute must be exactly the scoped cfg_attr"
            );
            let after_attr = production[attr_end..].trim_start();
            assert!(
                after_attr.starts_with("#[cfg("),
                "scoped allow(dead_code) must precede a cfg attribute: {}",
                &after_attr[..after_attr.len().min(120)]
            );
        }
        assert_eq!(
            count, 3,
            "expected exactly three scoped allow(dead_code) attrs"
        );
    }

    /// Source assertion for `try_get_file_event_async` error prefixes and URI mapping.
    /// # Brief: option and picker failures use distinct prefixes and the selection is
    /// mapped through `map_ohos_file_selection` without inline filter_map.
    #[test]
    fn ut_try_get_file_event_error_prefixes_source() {
        let production = include_str!("file_upload.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production
            .find("pub(crate) async fn try_get_file_event_async(")
            .unwrap();
        let end = production[start..].find("/// Maps a MIME type").unwrap() + start;
        let body = &production[start..end];
        assert!(
            body.contains("invalid OHOS file dialog options: {error}"),
            "body: {body}"
        );
        assert!(
            body.contains("OHOS file dialog failed: {error}"),
            "body: {body}"
        );
        assert!(
            body.contains("map_ohos_file_selection(&selection.files)"),
            "body: {body}"
        );
        assert!(!body.contains("filter_map"), "body: {body}");
    }
}
