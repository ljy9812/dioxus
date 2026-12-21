use std::path::PathBuf;

use crate::{assets::*, webview::WebviewEdits};
use crate::{document::NATIVE_EVAL_JS, file_upload::FileDialogRequest};
use base64::prelude::BASE64_STANDARD;
use dioxus_core::AnyhowContext;
use dioxus_html::{SerializedFileData, SerializedFormObject};
use dioxus_interpreter_js::unified_bindings::SLEDGEHAMMER_JS;
use dioxus_interpreter_js::NATIVE_JS;
use wry::{
    http::{
        header::{HeaderValue, CONTENT_TYPE},
        status::StatusCode,
        Request, Response,
    },
    RequestAsyncResponder,
};

#[cfg(target_os = "android")]
const BASE_URI: &str = "https://dioxus.index.html/";

#[cfg(target_os = "windows")]
const BASE_URI: &str = "http://dioxus.index.html/";

#[cfg(not(any(target_os = "android", target_os = "windows")))]
const BASE_URI: &str = "dioxus://index.html/";

#[cfg(debug_assertions)]
static DEFAULT_INDEX: &str = include_str!("./assets/dev.index.html");

#[cfg(not(debug_assertions))]
static DEFAULT_INDEX: &str = include_str!("./assets/prod.index.html");

#[allow(clippy::too_many_arguments)] // just for now, should fix this eventually
/// Handle a request from the webview
///
/// - Tries to stream edits if they're requested.
/// - If that doesn't match, tries a user provided asset handler
/// - If that doesn't match, tries to serve a file from the filesystem
pub(super) fn desktop_handler(
    request: Request<Vec<u8>>,
    asset_handlers: AssetHandlerRegistry,
    responder: RequestAsyncResponder,
    edit_state: &WebviewEdits,
    custom_head: Option<String>,
    custom_index: Option<String>,
    root_name: &str,
    headless: bool,
) {
    // Try to serve the index file first
    if let Some(index_bytes) = index_request(
        &request,
        custom_head,
        custom_index,
        root_name,
        headless,
        edit_state,
    ) {
        return responder.respond(index_bytes);
    }

    // If the request is asking for edits (ie binary protocol streaming), do that
    let trimmed_uri = request.uri().path().trim_matches('/');

    // If the request is asking for an event response, do that
    if trimmed_uri == "__events" {
        return edit_state.handle_event(request, responder);
    }

    // If the request is asking for a file dialog, handle that, returning the list of files selected
    if trimmed_uri == "__file_dialog" {
        if let Err(err) = file_dialog_responder_sync(request, responder) {
            tracing::error!("Failed to handle file dialog request: {err:?}");
        }

        return;
    }

    // todo: we want to move the custom assets onto a different protocol or something
    if let Some(name) = request.uri().path().split('/').nth(1) {
        if asset_handlers.has_handler(name) {
            let _name = name.to_string();
            return asset_handlers.handle_request(&_name, request, responder);
        }
    }

    match dioxus_asset_resolver::native::serve_asset(request.uri().path()) {
        Ok(res) => responder.respond(res),
        Err(_e) => responder.respond(error_response(
            500,
            String::from("Failed to serve asset").into_bytes(),
        )),
    }
}

/// Builds a response with `status`, falling back to 500 for invalid codes.
fn error_response(status: u16, body: Vec<u8>) -> Response<Vec<u8>> {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
}

/// Inserts `insertion` before the first `tag` in `index`.
///
/// Returns `false` and logs a warning when `tag` is missing.
fn inject_before_tag(index: &mut String, tag: &str, insertion: &str) -> bool {
    if let Some(pos) = index.find(tag) {
        index.insert_str(pos, insertion);
        true
    } else {
        tracing::warn!("custom index missing {tag}; skipping injection");
        false
    }
}

/// Build the index.html file we use for bootstrapping a new app
///
/// We use wry/webview by building a special index.html that forms a bridge between the webview and your rust code
///
/// This is similar to tauri, except we give more power to your rust code and less power to your frontend code.
/// This lets us skip a build/bundle step - your code just works - but limits how your Rust code can actually
/// mess with UI elements. We make this decision since other renderers like LiveView are very separate and can
/// never properly bridge the gap. Eventually of course, the idea is to build a custom CSS/HTML renderer where you
/// *do* have native control over elements, but that still won't work with liveview.
fn index_request(
    request: &Request<Vec<u8>>,
    custom_head: Option<String>,
    custom_index: Option<String>,
    root_name: &str,
    headless: bool,
    edit_state: &WebviewEdits,
) -> Option<Response<Vec<u8>>> {
    // If the request is for the root, we'll serve the index.html file.
    if request.uri().path() != "/" {
        return None;
    }

    // Load a custom index file if provided
    let mut index = custom_index.unwrap_or_else(|| DEFAULT_INDEX.to_string());

    // Insert a custom head if provided
    // We look just for the closing head tag. If a user provided a custom index with weird syntax, this might fail
    if let Some(head) = custom_head {
        inject_before_tag(&mut index, "</head>", &head);
    }

    // Inject our module loader by looking for a body tag
    // A failure mode here, obviously, is if the user provided a custom index without a body tag
    // Might want to document this
    inject_before_tag(
        &mut index,
        "</body>",
        &module_loader(root_name, headless, edit_state),
    );

    let mut response = Response::new(index.into_bytes());
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    Some(response)
}

/// Construct the inline script that boots up the page and bridges the webview with rust code.
///
/// The arguments here:
/// - root_name: the root element (by Id) that we stream edits into
/// - headless: is this page being loaded but invisible? Important because not all windows are visible and the
///   interpreter can't connect until the window is ready.
/// - port: the port that the websocket server is listening on for edits
/// - webview_id: the id of the webview that we're loading this into. This is used to differentiate between
///   multiple webviews in the same application, so that we can send edits to the correct one.
fn module_loader(root_id: &str, headless: bool, edit_state: &WebviewEdits) -> String {
    let edits_path = edit_state.wry_queue.edits_path();
    let expected_key = edit_state.wry_queue.required_server_key();

    format!(
        r#"
<script type="module">
    // Bring the sledgehammer code
    {SLEDGEHAMMER_JS}

    // And then extend it with our native bindings
    {NATIVE_JS}

    // The native interpreter extends the sledgehammer interpreter with a few extra methods that we use for IPC
    window.interpreter = new NativeInterpreter("{BASE_URI}", {headless});

    // Wait for the page to load before sending the initialize message
    window.onload = function() {{
        let root_element = window.document.getElementById("{root_id}");
        if (root_element != null) {{
            window.interpreter.initialize(root_element);
            window.interpreter.sendIpcMessage("initialize");
        }}
        window.interpreter.waitForRequest("{edits_path}", "{expected_key}");
    }}
</script>
<script type="module">
    // Include the code for eval
    {NATIVE_EVAL_JS}
</script>
"#
    )
}

fn file_dialog_responder_sync(
    request: wry::http::Request<Vec<u8>>,
    responder: wry::RequestAsyncResponder,
) -> dioxus_core::Result<()> {
    // Handle the file dialog request
    // We can't use the body, just the headers
    let header = request
        .headers()
        .get("x-dioxus-data")
        .context("Failed to get x-dioxus-data header")?;

    let data_from_header = base64::Engine::decode(&BASE64_STANDARD, header.as_bytes())
        .context("Failed to decode x-dioxus-data header from base64")?;

    let file_dialog: FileDialogRequest = serde_json::from_slice(&data_from_header)
        .context("Failed to parse x-dioxus-data header as JSON")?;

    // OHOS has no tokio runtime on the launch path, and the system picker must
    // not block the main thread. Wait on a dedicated std thread instead.
    #[cfg(target_env = "ohos")]
    std::thread::spawn(move || {
        let file_list = futures::executor::block_on(file_dialog.get_file_event_async());
        if let Err(err) = respond_to_file_dialog(file_dialog, file_list, responder) {
            tracing::warn!("failed to respond to the OHOS file dialog request: {err:?}");
        }
    });

    #[cfg(all(not(target_env = "ohos"), feature = "tokio_runtime"))]
    tokio::spawn(async move {
        let file_list = file_dialog.get_file_event_async().await;
        _ = respond_to_file_dialog(file_dialog, file_list, responder);
    });

    #[cfg(all(not(target_env = "ohos"), not(feature = "tokio_runtime")))]
    {
        let file_list = file_dialog.get_file_event_sync();
        respond_to_file_dialog(file_dialog, file_list, responder)?;
    }

    Ok(())
}

fn respond_to_file_dialog(
    mut file_dialog: FileDialogRequest,
    file_list: Vec<PathBuf>,
    responder: wry::RequestAsyncResponder,
) -> dioxus_core::Result<()> {
    // Get the position of the entry we're updating, so we can insert new entries in the same place
    // If we can't find it, just append to the end. This is usually due to the input not being in a form element.
    let position_of_entry = file_dialog
        .values
        .iter()
        .position(|x| x.key == file_dialog.target_name)
        .unwrap_or(file_dialog.values.len());

    // Remove any existing entries
    file_dialog
        .values
        .retain(|x| x.key != file_dialog.target_name);

    // And then insert the new ones. OHOS selections may reference URIs whose
    // metadata is not readable (`file://docs` grants URI access, not fs
    // access); each bad entry is skipped instead of discarding the form.
    #[cfg(target_env = "ohos")]
    append_ohos_file_entries(
        &mut file_dialog.values,
        &file_dialog.target_name,
        position_of_entry,
        file_list,
    );

    #[cfg(not(target_env = "ohos"))]
    for path in file_list {
        let entry = serialized_file_entry(path, &file_dialog.target_name)?;
        file_dialog.values.insert(position_of_entry, entry);
    }

    // And then respond with the updated file dialog
    let response_data = serde_json::to_vec(&file_dialog)
        .context("Failed to serialize FileDialogRequest to JSON")?;

    responder.respond(
        Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "application/json")
            .body(response_data)
            .context("Failed to build response")?,
    );

    Ok(())
}

/// Builds one serialized form entry from a selected path.
fn serialized_file_entry(path: PathBuf, key: &str) -> dioxus_core::Result<SerializedFormObject> {
    let file = std::fs::metadata(&path).context("Failed to get file metadata")?;
    let last_modified = file
        .modified()
        .context("Failed to get file modified time")?
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default();
    Ok(SerializedFormObject {
        key: key.to_string(),
        text: None,
        file: Some(SerializedFileData {
            size: file.len(),
            last_modified,
            content_type: Some(
                dioxus_asset_resolver::native::get_mime_from_ext(
                    path.extension().and_then(|s| s.to_str()),
                )
                .to_string(),
            ),
            contents: Default::default(),
            path,
        }),
    })
}

/// OHOS-only tolerant insertion: skips entries whose metadata is unreadable
/// while keeping the successful ones in selection order.
#[cfg(target_env = "ohos")]
fn append_ohos_file_entries(
    values: &mut Vec<SerializedFormObject>,
    target_name: &str,
    position_of_entry: usize,
    file_list: Vec<PathBuf>,
) {
    let mut inserted = 0usize;
    for path in file_list {
        match serialized_file_entry(path, target_name) {
            Ok(entry) => {
                values.insert(position_of_entry + inserted, entry);
                inserted += 1;
            }
            Err(err) => {
                tracing::warn!("skipping an OHOS file selection entry: {err:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 3.6: the request responder must be movable into `std::thread::spawn`
    /// (the OHOS file dialog worker). `wry` provides `unsafe impl Send`; this
    /// pins the bound so a future wry change is caught at compile time.
    #[test]
    fn request_async_responder_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<RequestAsyncResponder>();
    }

    /// UT for `inject_before_tag`.
    /// # Brief: matching tags receive the insertion while missing tags leave the input unchanged.
    #[test]
    fn ut_inject_before_tag_found_and_missing() {
        let mut index = String::from("<head></head>");
        assert!(inject_before_tag(
            &mut index,
            "</head>",
            "<script></script>"
        ));
        assert_eq!(index, "<head><script></script></head>");

        let mut index = String::from("<body></body>");
        assert!(!inject_before_tag(
            &mut index,
            "</head>",
            "<script></script>"
        ));
        assert_eq!(index, "<body></body>");
    }

    /// UT for `error_response`.
    /// # Brief: valid status codes are preserved and invalid codes fall back to 500.
    #[test]
    fn ut_error_response_sets_status() {
        let response = error_response(500, b"err".to_vec());
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(response.body().as_slice(), b"err");

        let response = error_response(99, b"x".to_vec());
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(response.body().as_slice(), b"x");
    }
}
