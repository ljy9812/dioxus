use std::path::PathBuf;

#[cfg(target_env = "ohos")]
use crate::file_upload::{classify_file_dialog_result, FileDialogOutcome};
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
    parent_window_id: i32,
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
        if let Err(err) = file_dialog_responder_sync(request, responder, parent_window_id) {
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

    serve_asset_or_500(request.uri().path(), |response| responder.respond(response));
}

/// Serves an asset path, responding with 500 when asset resolution or reading fails.
fn serve_asset_or_500(path: &str, respond: impl FnOnce(Response<Vec<u8>>)) {
    match dioxus_asset_resolver::native::serve_asset(path) {
        Ok(res) => respond(res),
        Err(err) => {
            tracing::warn!(
                path,
                %err,
                "failed to serve asset; responding with 500"
            );
            respond(error_response(
                500,
                String::from("Failed to serve asset").into_bytes(),
            ))
        }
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
#[cfg(any(target_env = "ohos", test))]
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
    #[cfg(not(target_env = "ohos"))]
    {
        if let Some(head) = custom_head {
            index.insert_str(index.find("</head>").expect("Head element to exist"), &head);
        }

        // Inject our module loader by looking for a body tag
        // A failure mode here, obviously, is if the user provided a custom index without a body tag
        // Might want to document this
        index.insert_str(
            index.find("</body>").expect("Body element to exist"),
            &module_loader(root_name, headless, edit_state),
        );

        Response::builder()
            .header("Content-Type", "text/html")
            .header("Access-Control-Allow-Origin", "*")
            .body(index.into())
            .ok()
    }

    #[cfg(target_env = "ohos")]
    {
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
}

/// Construct the inline script that boots up the page and bridges the webview with rust code.
///
/// The arguments here:
/// - root_name: the root element (by Id) that we stream edits into
/// - headless: is this page being loaded but invisible? Important because not all windows are visible and the
///   interpreter can't connect until the window is ready.
/// - edit_state: supplies the edit websocket path/key (non-OHOS) or `edits_script` (OHOS); when
///   the OHOS edit socket is disabled the `waitForRequest` call is omitted.
fn module_loader(root_id: &str, headless: bool, edit_state: &WebviewEdits) -> String {
    #[cfg(not(target_env = "ohos"))]
    {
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
    #[cfg(target_env = "ohos")]
    {
        let edits_script = match edit_state.wry_queue.edits_script() {
            Some(script) => script,
            None => {
                tracing::debug!("edits disabled; skipping waitForRequest injection");
                String::new()
            }
        };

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
        {edits_script}
    }}
</script>
<script type="module">
    // Include the code for eval
    {NATIVE_EVAL_JS}
</script>
"#
        )
    }
}

/// Parses the base64-encoded JSON file dialog request header.
fn parse_file_dialog_request(
    request: &wry::http::Request<Vec<u8>>,
) -> dioxus_core::Result<FileDialogRequest> {
    // We can't use the body, just the headers
    let header = request
        .headers()
        .get("x-dioxus-data")
        .context("Failed to get x-dioxus-data header")?;

    let data_from_header = base64::Engine::decode(&BASE64_STANDARD, header.as_bytes())
        .context("Failed to decode x-dioxus-data header from base64")?;

    Ok(serde_json::from_slice(&data_from_header)
        .context("Failed to parse x-dioxus-data header as JSON")?)
}

/// Builds a 500 JSON error response for a failed file dialog request.
///
/// The body keeps the success-response field layout (`event`, `target`,
/// `bubbles`, `target_name`, `values`) plus an `error` message so the frontend
/// can read `resp.values` without a `TypeError`. Serialization failure falls
/// back to a fixed JSON payload instead of panicking.
fn file_dialog_error_response(message: &str) -> Response<Vec<u8>> {
    let body = serde_json::to_vec(&serde_json::json!({
        "event": "",
        "target": 0,
        "bubbles": false,
        "target_name": "",
        "values": [],
        "error": message,
    }))
    .unwrap_or_else(|_| {
        br#"{"event":"","target":0,"bubbles":false,"target_name":"","values":[],"error":"file dialog request failed"}"#
            .to_vec()
    });
    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

fn file_dialog_responder_sync(
    request: wry::http::Request<Vec<u8>>,
    responder: wry::RequestAsyncResponder,
    #[cfg_attr(not(target_env = "ohos"), allow(unused_variables))] parent_window_id: i32,
) -> dioxus_core::Result<()> {
    let file_dialog = match parse_file_dialog_request(&request) {
        Ok(file_dialog) => file_dialog,
        Err(err) => {
            let message = format!("failed to parse the file dialog request: {err:?}");
            tracing::error!("{message}");
            responder.respond(file_dialog_error_response(&message));
            return Err(err);
        }
    };

    // OHOS has no tokio runtime on the launch path, and the system picker must
    // not block the main thread. Wait on a dedicated std thread instead.
    #[cfg(target_env = "ohos")]
    {
        let responder = std::sync::Arc::new(std::sync::Mutex::new(Some(responder)));
        let thread_responder = responder.clone();
        let spawn_result = std::thread::Builder::new()
            .name("dioxus-file-dialog".to_string())
            .spawn(move || {
                let Some(responder) = thread_responder
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .take()
                else {
                    return;
                };
                let outcome = classify_file_dialog_result(futures::executor::block_on(
                    file_dialog.try_get_file_event_async(parent_window_id),
                ));
                let result = match outcome {
                    FileDialogOutcome::Selected(paths) => {
                        respond_to_file_dialog(file_dialog, paths, responder)
                    }
                    FileDialogOutcome::Canceled => {
                        tracing::debug!("OHOS file dialog canceled");
                        respond_to_file_dialog(file_dialog, Vec::new(), responder)
                    }
                    FileDialogOutcome::Failed(err) => {
                        tracing::error!("{err}");
                        responder.respond(file_dialog_error_response(&err));
                        Ok(())
                    }
                };
                if let Err(err) = result {
                    tracing::warn!("failed to respond to the OHOS file dialog request: {err:?}");
                }
            });
        if let Err(err) = spawn_result {
            tracing::error!("failed to spawn the OHOS file dialog thread: {err}");
            if let Some(responder) = responder
                .lock()
                .unwrap_or_else(|err| err.into_inner())
                .take()
            {
                responder.respond(file_dialog_error_response(&format!(
                    "failed to spawn the OHOS file dialog thread: {err}"
                )));
            }
        }
    }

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
    if let Err(err) = append_ohos_file_entries(
        &mut file_dialog.values,
        &file_dialog.target_name,
        position_of_entry,
        file_list,
    ) {
        responder.respond(file_dialog_error_response(&err));
        return Err(dioxus_core::CapturedError::msg(err));
    }

    #[cfg(not(target_env = "ohos"))]
    for path in file_list {
        let entry = match serialized_file_entry(path, &file_dialog.target_name) {
            Ok(entry) => entry,
            Err(err) => {
                let message = format!("failed to read the selected file metadata: {err:?}");
                tracing::error!("{message}");
                responder.respond(file_dialog_error_response(&message));
                return Err(err);
            }
        };
        file_dialog.values.insert(position_of_entry, entry);
    }

    // And then respond with the updated file dialog
    let response_data = match serde_json::to_vec(&file_dialog) {
        Ok(data) => data,
        Err(err) => {
            let message = format!("failed to serialize the file dialog response: {err}");
            tracing::error!("{message}");
            responder.respond(file_dialog_error_response(&message));
            return Err(dioxus_core::CapturedError::msg(message));
        }
    };

    match Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .body(response_data)
    {
        Ok(response) => responder.respond(response),
        Err(err) => {
            let message = format!("failed to build the file dialog response: {err}");
            tracing::error!("{message}");
            responder.respond(file_dialog_error_response(&message));
            return Err(dioxus_core::CapturedError::msg(message));
        }
    }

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
    let content_type = match path.extension().and_then(|s| s.to_str()) {
        Some(ext) => dioxus_asset_resolver::native::get_mime_from_ext(Some(ext)),
        None => {
            tracing::warn!(
                path = %path.display(),
                "unable to infer MIME type from file extension; using default content type"
            );
            dioxus_asset_resolver::native::get_mime_from_ext(None)
        }
    };
    Ok(SerializedFormObject {
        key: key.to_string(),
        text: None,
        file: Some(SerializedFileData {
            size: file.len(),
            last_modified,
            content_type: Some(content_type.to_string()),
            contents: Default::default(),
            path,
        }),
    })
}

/// Inserts `entries` into `values` starting at `position`, preserving order.
///
/// A position past the end of `values` is clamped to the end.
#[cfg(any(target_env = "ohos", test))]
fn insert_entries_at(
    values: &mut Vec<SerializedFormObject>,
    position: usize,
    entries: Vec<SerializedFormObject>,
) {
    let position = position.min(values.len());
    for (offset, entry) in entries.into_iter().enumerate() {
        values.insert(position + offset, entry);
    }
}

/// OHOS-only tolerant insertion: skips entries whose metadata is unreadable
/// while keeping the successful ones in selection order.
///
/// A `file://docs` URI grant does not imply filesystem read access, so a
/// selection may contain unreadable entries. Unreadable entries are skipped
/// with a warning; if the selection is non-empty and every entry is
/// unreadable, the whole request fails with an error (distinct from a user
/// cancel, which arrives as an empty selection and returns `Ok(())`).
#[cfg(any(target_env = "ohos", test))]
fn append_ohos_file_entries(
    values: &mut Vec<SerializedFormObject>,
    target_name: &str,
    position_of_entry: usize,
    file_list: Vec<PathBuf>,
) -> Result<(), String> {
    if file_list.is_empty() {
        return Ok(());
    }
    let mut entries = Vec::new();
    let mut first_error: Option<String> = None;
    for path in file_list {
        match serialized_file_entry(path, target_name) {
            Ok(entry) => entries.push(entry),
            Err(err) => {
                tracing::warn!("skipping an OHOS file selection entry: {err:?}");
                if first_error.is_none() {
                    first_error = Some(format!("{err:?}"));
                }
            }
        }
    }
    if entries.is_empty() {
        let first_error = first_error.unwrap_or_else(|| "unknown error".to_string());
        return Err(format!(
            "failed to read any OHOS file selection entry: {first_error}"
        ));
    }
    insert_entries_at(values, position_of_entry, entries);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::EditWebsocket;
    #[cfg(target_env = "ohos")]
    use std::net::{SocketAddr, TcpListener};

    fn test_edits(websocket: &EditWebsocket) -> WebviewEdits {
        let dom = dioxus_core::VirtualDom::new(|| Ok(dioxus_core::VNode::placeholder()));
        WebviewEdits::new(dom.runtime(), websocket.create_queue())
    }

    /// UT for `module_loader` edit socket script injection.
    /// # Brief: disabled edits omit the injected `window.interpreter.waitForRequest(` call
    /// (the bundled interpreter still defines the method); enabled edits inject it.
    #[test]
    fn ut_module_loader_skips_wait_for_request_when_disabled() {
        #[cfg(target_env = "ohos")]
        {
            let occupied =
                TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("bind holder");
            let addr = occupied.local_addr().expect("holder addr");
            let disabled = test_edits(&EditWebsocket::start_on(addr));
            let html = module_loader("main", false, &disabled);
            assert!(
                !html.contains("window.interpreter.waitForRequest("),
                "disabled edits must skip the waitForRequest injection"
            );
            drop(occupied);
        }

        let enabled = test_edits(&EditWebsocket::start());
        let html = module_loader("main", false, &enabled);
        assert!(
            html.contains("window.interpreter.waitForRequest("),
            "enabled edits must inject waitForRequest"
        );
        assert!(html.contains(&enabled.wry_queue.edits_path()));
        assert!(html.contains(&enabled.wry_queue.required_server_key()));
    }

    /// UT source guard for stale unused-variable allows in `protocol.rs`.
    /// # Brief: production code has no bare `#[allow(unused_variables)]`; `parent_window_id` uses a
    /// precise non-OHOS cfg_attr.
    #[test]
    fn ut_protocol_no_stale_unused_allow() {
        let production = include_str!("protocol.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment")
            .replace("\r\n", "\n");
        assert!(
            !production.contains("#[allow(unused_variables)]"),
            "protocol.rs production still has a bare #[allow(unused_variables)]"
        );
        assert!(
            production.contains(
                "#[cfg_attr(not(target_env = \"ohos\"), allow(unused_variables))] parent_window_id: i32,"
            ),
            "parent_window_id allow must stay precisely gated to non-OHOS"
        );
    }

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

    /// UT for `serve_asset_or_500`.
    /// # Brief: missing assets produce a 404 response, while an unreadable directory path
    /// exercises the 500 fallback response body.
    #[test]
    fn ut_serve_asset_or_500_handles_missing_and_error_paths() {
        let mut captured = None;
        serve_asset_or_500("/__dioxus_missing_asset_for_test__", |response| {
            captured = Some(response);
        });
        let response = captured.expect("responder should be called");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        let directory = std::env::temp_dir();
        let directory_path = directory.to_str().expect("temp dir should be UTF-8");
        let mut captured = None;
        serve_asset_or_500(directory_path, |response| captured = Some(response));
        let response = captured.expect("responder should be called");
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(response.body().as_slice(), b"Failed to serve asset");
    }

    /// UT for `parse_file_dialog_request` error contexts.
    /// # Brief: a missing header and invalid JSON both fail with the documented context.
    #[test]
    fn ut_parse_file_dialog_request_missing_header_and_bad_json() {
        let request = Request::builder()
            .body(Vec::new())
            .expect("request should build");
        let err = parse_file_dialog_request(&request).expect_err("missing header should fail");
        assert!(
            format!("{err:?}").contains("Failed to get x-dioxus-data header"),
            "{err:?}"
        );

        let encoded = base64::Engine::encode(&BASE64_STANDARD, b"not json");
        let request = Request::builder()
            .header("x-dioxus-data", encoded)
            .body(Vec::new())
            .expect("request should build");
        let err = parse_file_dialog_request(&request).expect_err("bad json should fail");
        assert!(
            format!("{err:?}").contains("Failed to parse x-dioxus-data header as JSON"),
            "{err:?}"
        );
    }

    /// Builds an empty 200 file dialog response pinning the empty-payload contract.
    ///
    /// Parse failures now respond with [`file_dialog_error_response`]; this
    /// helper remains for tests that assert the 200/empty-JSON payload shape.
    fn empty_file_dialog_response() -> Response<Vec<u8>> {
        let body = br#"{"event":"","target":0,"bubbles":false,"target_name":"","values":[]}"#;
        let mut response = Response::new(body.to_vec());
        *response.status_mut() = StatusCode::OK;
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        response
    }

    /// UT for `empty_file_dialog_response`.
    /// # Brief: the fallback response is 200 JSON with an empty values list.
    #[test]
    fn ut_empty_file_dialog_response_is_ok_json() {
        let response = empty_file_dialog_response();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/json")
        );
        let value: serde_json::Value =
            serde_json::from_slice(response.body()).expect("body should be valid JSON");
        assert_eq!(
            value,
            serde_json::json!({
                "event": "",
                "target": 0,
                "bubbles": false,
                "target_name": "",
                "values": []
            })
        );
    }

    /// UT for the parse failure branch of the file dialog handler.
    /// # Brief: parse failures return Err, log a cross-platform message and respond
    /// with a 500 error response while consuming the responder.
    #[test]
    fn ut_file_dialog_parse_failure_consumes_responder() {
        // `wry::RequestAsyncResponder` has no public constructor, so the
        // failure branch is covered through its observable pieces: the parse
        // error, the error response and the source of the failure branch.
        let request = Request::builder()
            .body(Vec::new())
            .expect("request should build");
        assert!(parse_file_dialog_request(&request).is_err());
        assert_eq!(
            file_dialog_error_response("x").status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );

        let production = include_str!("protocol.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production
            .find("let file_dialog = match parse_file_dialog_request(&request)")
            .unwrap();
        let end = production[start..]
            .find("// OHOS has no tokio runtime")
            .unwrap()
            + start;
        let branch = &production[start..end];
        assert!(
            branch.contains("failed to parse the file dialog request"),
            "branch: {branch}"
        );
        assert!(
            branch.contains("responder.respond(file_dialog_error_response"),
            "branch: {branch}"
        );
        assert!(branch.contains("return Err(err)"), "branch: {branch}");
        assert!(!production.contains("failed to parse the OHOS file dialog request"));
    }

    /// UT for `file_dialog_error_response`.
    /// # Brief: errors return 500 JSON with empty values and the message preserved
    /// (including quotes, backslashes and Unicode).
    #[test]
    fn ut_file_dialog_error_response_is_500_json() {
        let response = file_dialog_error_response("OHOS file dialog failed: boom");
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/json")
        );
        let value: serde_json::Value =
            serde_json::from_slice(response.body()).expect("body should be valid JSON");
        assert_eq!(value["event"], "");
        assert_eq!(value["target"], 0);
        assert_eq!(value["bubbles"], false);
        assert_eq!(value["target_name"], "");
        assert_eq!(value["values"], serde_json::json!([]));
        assert_eq!(value["error"], "OHOS file dialog failed: boom");

        let tricky = "quote \" and backslash \\ and unicode 你好";
        let response = file_dialog_error_response(tricky);
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let value: serde_json::Value =
            serde_json::from_slice(response.body()).expect("escaped body should parse");
        assert_eq!(value["error"], tricky);
        assert_eq!(value["values"], serde_json::json!([]));
    }

    fn form_entry(key: &str, path: &str) -> SerializedFormObject {
        SerializedFormObject {
            key: key.to_string(),
            text: None,
            file: Some(SerializedFileData {
                size: 0,
                last_modified: 0,
                content_type: None,
                contents: Default::default(),
                path: PathBuf::from(path),
            }),
        }
    }

    /// UT for `insert_entries_at`.
    /// # Brief: entries are inserted at empty, middle and end positions in order.
    #[test]
    fn ut_insert_entries_preserves_position_and_order() {
        let mut values = Vec::new();
        insert_entries_at(
            &mut values,
            0,
            vec![form_entry("a", "/a"), form_entry("b", "/b")],
        );
        assert_eq!(
            values.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );

        let mut values = vec![form_entry("x", "/x"), form_entry("y", "/y")];
        insert_entries_at(&mut values, 1, vec![form_entry("m", "/m")]);
        assert_eq!(
            values.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
            vec!["x", "m", "y"]
        );

        let mut values = vec![form_entry("x", "/x")];
        insert_entries_at(&mut values, 99, vec![form_entry("z", "/z")]);
        assert_eq!(
            values.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
            vec!["x", "z"]
        );
    }

    /// UT for `serialized_file_entry` with and without a file extension.
    /// # Brief: an extension-less path warns and falls back to the default MIME type,
    /// while a known extension uses its table MIME type.
    #[test]
    fn ut_serialized_file_entry_extensionless_falls_back_to_default_mime() {
        let stem = format!("dioxus-ohos-no-ext-{}", std::process::id());
        let extensionless = std::env::temp_dir().join(&stem);
        let with_ext = std::env::temp_dir().join(format!("{stem}.txt"));
        std::fs::write(&extensionless, b"plain").expect("extensionless temp file should write");
        std::fs::write(&with_ext, b"text").expect("extension temp file should write");

        let entry = serialized_file_entry(extensionless.clone(), "upload")
            .expect("extensionless file should serialize");
        assert_eq!(entry.key, "upload");
        assert!(entry.text.is_none());
        let file = entry.file.expect("serialized file payload");
        assert_eq!(file.path, extensionless);
        assert_eq!(file.size, 5);
        assert_eq!(
            file.content_type.as_deref(),
            Some(dioxus_asset_resolver::native::get_mime_from_ext(None))
        );

        let entry = serialized_file_entry(with_ext.clone(), "upload")
            .expect("known extension file should serialize");
        let file = entry.file.expect("serialized file payload");
        assert_eq!(file.path, with_ext);
        assert_eq!(file.size, 4);
        assert_eq!(
            file.content_type.as_deref(),
            Some(dioxus_asset_resolver::native::get_mime_from_ext(Some(
                "txt"
            )))
        );

        let _ = std::fs::remove_file(&extensionless);
        let _ = std::fs::remove_file(&with_ext);
    }

    /// UT for `append_ohos_file_entries` tolerant insertion.
    /// # Brief: unreadable paths are skipped while readable ones are kept in order.
    #[test]
    fn ut_append_ohos_file_entries_skips_unreadable_without_dropping_others() {
        let temp = std::env::temp_dir().join(format!(
            "dioxus-ohos-protocol-entry-{}.txt",
            std::process::id()
        ));
        std::fs::write(&temp, b"data").expect("temp file should be writable");
        let missing_a =
            std::env::temp_dir().join(format!("dioxus-ohos-missing-a-{}.txt", std::process::id()));
        let missing_b =
            std::env::temp_dir().join(format!("dioxus-ohos-missing-b-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&missing_a);
        let _ = std::fs::remove_file(&missing_b);

        let mut values = vec![form_entry("keep", "/keep")];
        assert_eq!(
            append_ohos_file_entries(
                &mut values,
                "upload",
                0,
                vec![missing_a, temp.clone(), missing_b],
            ),
            Ok(())
        );
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].key, "upload");
        assert_eq!(
            values[0].file.as_ref().map(|file| file.path.clone()),
            Some(temp.clone())
        );
        assert_eq!(values[1].key, "keep");
        let _ = std::fs::remove_file(&temp);
    }

    /// UT for `append_ohos_file_entries` with an empty selection.
    /// # Brief: an empty selection is a cancel and leaves values untouched.
    #[test]
    fn ut_append_ohos_file_entries_empty_is_ok() {
        let mut values = vec![form_entry("keep", "/keep")];
        assert_eq!(
            append_ohos_file_entries(&mut values, "upload", 0, vec![]),
            Ok(())
        );
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].key, "keep");
    }

    /// UT for `append_ohos_file_entries` when every entry is unreadable.
    /// # Brief: all-unreadable selections return an error and leave values untouched;
    /// `respond_to_file_dialog` responds with an error response before returning Err.
    #[test]
    fn ut_append_ohos_file_entries_all_unreadable_errors() {
        let missing_a =
            std::env::temp_dir().join(format!("dioxus-ohos-missing-c-{}.txt", std::process::id()));
        let missing_b =
            std::env::temp_dir().join(format!("dioxus-ohos-missing-d-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&missing_a);
        let _ = std::fs::remove_file(&missing_b);

        let mut values = vec![form_entry("keep", "/keep")];
        let err = append_ohos_file_entries(&mut values, "upload", 0, vec![missing_a, missing_b])
            .expect_err("all unreadable entries should fail");
        assert!(
            err.starts_with("failed to read any OHOS file selection entry: "),
            "err: {err}"
        );
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].key, "keep");

        let production = include_str!("protocol.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let start = production.find("fn respond_to_file_dialog(").unwrap();
        let end = production[start..]
            .find("fn serialized_file_entry(")
            .unwrap()
            + start;
        let body = &production[start..end];
        assert!(
            body.contains("responder.respond(file_dialog_error_response(&err))"),
            "body: {body}"
        );
        assert!(body.contains("return Err"), "body: {body}");
    }

    /// Source assertion for the OHOS file dialog worker and error fallbacks.
    /// # Brief: the worker branches on `FileDialogOutcome`, spawn failure responds with
    /// a 500 error response, and `respond_to_file_dialog` responds with an error
    /// response on append, serialization or response-build failure.
    #[test]
    fn ut_file_dialog_protocol_branching_source() {
        let production = include_str!("protocol.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let ohos_start = production.find("// OHOS has no tokio runtime").unwrap();
        let ohos_end = production[ohos_start..]
            .find("#[cfg(all(not(target_env = \"ohos\"), feature = \"tokio_runtime\"))]")
            .unwrap()
            + ohos_start;
        let ohos = &production[ohos_start..ohos_end];
        assert!(ohos.contains("classify_file_dialog_result"), "ohos: {ohos}");
        assert!(
            ohos.contains("respond_to_file_dialog(file_dialog, paths, responder)"),
            "ohos: {ohos}"
        );
        assert!(
            ohos.contains("tracing::debug!(\"OHOS file dialog canceled\")"),
            "ohos: {ohos}"
        );
        assert!(
            ohos.contains("respond_to_file_dialog(file_dialog, Vec::new(), responder)"),
            "ohos: {ohos}"
        );
        assert!(ohos.contains("tracing::error!(\"{err}\")"), "ohos: {ohos}");
        assert!(
            ohos.contains("responder.respond(file_dialog_error_response(&err))"),
            "ohos: {ohos}"
        );
        assert!(
            ohos.contains(
                "tracing::error!(\"failed to spawn the OHOS file dialog thread: {err}\")"
            ),
            "ohos: {ohos}"
        );
        assert!(
            ohos.contains("responder.respond(file_dialog_error_response("),
            "ohos: {ohos}"
        );
        assert!(!ohos.contains("empty_file_dialog_response"), "ohos: {ohos}");

        let respond_start = production.find("fn respond_to_file_dialog(").unwrap();
        let respond_end = production[respond_start..]
            .find("fn serialized_file_entry(")
            .unwrap()
            + respond_start;
        let respond = &production[respond_start..respond_end];
        assert!(
            respond.contains("responder.respond(file_dialog_error_response(&message))"),
            "respond: {respond}"
        );
        assert!(
            respond.contains("failed to serialize the file dialog response"),
            "respond: {respond}"
        );
        assert!(
            respond.contains("failed to build the file dialog response"),
            "respond: {respond}"
        );
        assert!(
            respond.contains("failed to read the selected file metadata"),
            "respond: {respond}"
        );
        let non_ohos_start = respond.find("#[cfg(not(target_env = \"ohos\"))]").unwrap();
        let non_ohos = &respond[non_ohos_start..];
        let metadata_pos = non_ohos
            .find("failed to read the selected file metadata")
            .unwrap();
        let respond_pos = non_ohos
            .find("responder.respond(file_dialog_error_response(&message))")
            .unwrap();
        let return_pos = non_ohos.find("return Err(err);").unwrap();
        assert!(
            metadata_pos < respond_pos && respond_pos < return_pos,
            "metadata_pos={metadata_pos}, respond_pos={respond_pos}, return_pos={return_pos}"
        );
    }
}
