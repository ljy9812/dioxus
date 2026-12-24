//! The internal edit queue facilitating native <-> webview communication.
//!
//! Originally, we used long-polling on the wry custom protocol to send edits to the webview.
//! Due to bugs in wry on android, we switched to a websocket connection that the webview connects to.
//! We use the sledgehammer crate to build batches of edits and send them through the websocket to
//! the webview.
//!
//! Using a websocket lets us send binary data to the webview quite efficiently and does encounter
//! many of the issues with regular request/response protocols. Note that the websocket max frame
//! size is quite large (9.22 exabytes), so we can have very large batches without issue.
//!
//! Using websockets does mean we need to handle security and content security policies ourselves.
//! The code here generates a random key that the webview must use to connect to the websocket.
//! We use the initialization script API to setup the websocket connection without leaking the key
//! to the webview itself in case there's untrusted content in the webview.
//!
//! Some operating systems (like iOS) will kill the websocket connection when the device goes to sleep.
//! If this happens, we will automatically switch to a new port and notify the webview of the new location
//! and key. The webview will then reconnect to the new port and continue receiving edits.

use dioxus_interpreter_js::MutationState;
use futures_channel::oneshot;
use futures_util::FutureExt;
use rand::{RngCore, SeedableRng};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::future::Future;
#[cfg(any(target_env = "ohos", test))]
use std::net::SocketAddr;
use std::net::{TcpListener, TcpStream};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::AtomicU32;
use std::sync::Mutex;
use std::sync::{Arc, RwLock};
#[cfg(not(target_env = "ohos"))]
use tokio::sync::Notify;

/// Minimal multi-waiter notification primitive that does not require a tokio runtime.
#[cfg(any(target_env = "ohos", test))]
struct ServerLocationNotify {
    waiters: Mutex<Vec<oneshot::Sender<()>>>,
}

#[cfg(any(target_env = "ohos", test))]
impl ServerLocationNotify {
    fn new() -> Self {
        Self {
            waiters: Mutex::new(Vec::new()),
        }
    }

    /// Registers a waiter and returns a future that completes on the next notification.
    fn notified(&self) -> impl Future<Output = ()> {
        let (sender, receiver) = oneshot::channel();
        self.waiters
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(sender);
        async move {
            let _ = receiver.await;
        }
    }

    /// Wakes every waiter registered before this call.
    fn notify_waiters(&self) {
        let waiters = std::mem::take(&mut *self.waiters.lock().unwrap_or_else(|e| e.into_inner()));
        for waiter in waiters {
            let _ = waiter.send(());
        }
    }
}

/// This handles communication between the requests that the webview makes and the interpreter.
#[derive(Clone)]
pub(crate) struct WryQueue {
    inner: Rc<RefCell<WryQueueInner>>,
}

impl WryQueue {
    pub(crate) fn with_mutation_state_mut<O: 'static>(
        &self,
        callback: impl FnOnce(&mut MutationState) -> O,
    ) -> O {
        let mut inner = self.inner.borrow_mut();
        callback(&mut inner.mutation_state)
    }

    /// Send a list of mutations to the webview
    pub(crate) fn send_edits(&self) {
        let mut myself = self.inner.borrow_mut();
        #[cfg(target_env = "ohos")]
        {
            if !myself.websocket.is_enabled() {
                // Hot-patch edits are disabled; resolve immediately so the caller does not wait.
                let (tx, rx) = oneshot::channel();
                if tx.send(()).is_err() {
                    tracing::debug!("edits disabled; immediate flush receiver already dropped");
                }
                myself.edits_in_progress = Some(rx);
                return;
            }
        }
        let webview_id = myself.location.webview_id;
        let serialized_edits = myself.mutation_state.export_memory();
        let receiver = myself.websocket.send_edits(webview_id, serialized_edits);
        myself.edits_in_progress = Some(receiver);
    }

    /// Wait until all pending edits have been rendered in the webview
    pub(crate) fn poll_edits_flushed(
        &self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        let mut self_mut = self.inner.borrow_mut();
        if let Some(receiver) = self_mut.edits_in_progress.as_mut() {
            receiver.poll_unpin(cx).map(|_| ())
        } else {
            std::task::Poll::Ready(())
        }
    }

    /// Check if there is a new location for the websocket edits server.
    pub(crate) fn poll_new_edits_location(
        &self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        let mut self_mut = self.inner.borrow_mut();
        let poll = self_mut
            .server_location_changed_future
            .as_mut()
            .poll_unpin(cx);
        if poll.is_ready() {
            // If the future is ready, we need to reset it to wait for the next change
            #[cfg(target_env = "ohos")]
            {
                self_mut.server_location_changed_future =
                    owned_ohos_notify_future(self_mut.server_location_changed.clone());
            }
            #[cfg(not(target_env = "ohos"))]
            {
                self_mut.server_location_changed_future =
                    owned_notify_future(self_mut.server_location_changed.clone());
            }
        }
        poll
    }

    /// Get the websocket path that the webview should connect to in order to receive edits
    pub(crate) fn edits_path(&self) -> String {
        let WebviewWebsocketLocation {
            webview_id, server, ..
        } = &self.inner.borrow().location;
        #[cfg(not(target_env = "ohos"))]
        let server = server.lock().unwrap();
        #[cfg(target_env = "ohos")]
        let server = server.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(target_env = "ohos")]
        if server.port == 0 {
            return String::new();
        }
        let port = server.port;
        let key = &server.client_key;
        let key_hex = encode_key_string(key);
        format!("ws://127.0.0.1:{port}/{webview_id}/{key_hex}")
    }

    /// Get the key the client should expect from the server when connecting to the websocket.
    pub(crate) fn required_server_key(&self) -> String {
        let server = &self.inner.borrow().location.server;
        #[cfg(not(target_env = "ohos"))]
        let server = server.lock().unwrap();
        #[cfg(target_env = "ohos")]
        let server = server.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(target_env = "ohos")]
        if server.port == 0 {
            return String::new();
        }
        encode_key_string(&server.server_key)
    }

    /// Whether the edit socket is enabled for this webview.
    #[cfg(any(target_env = "ohos", test))]
    pub(crate) fn is_enabled(&self) -> bool {
        let inner = self.inner.borrow();
        let enabled = inner
            .location
            .server
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_enabled();
        enabled
    }

    /// The initialization script that connects the webview to the edit socket.
    ///
    /// Returns `None` when the edit socket is disabled so callers skip injecting
    /// `waitForRequest`.
    #[cfg(any(target_env = "ohos", test))]
    pub(crate) fn edits_script(&self) -> Option<String> {
        if !self.is_enabled() {
            return None;
        }
        let edits_path = self.edits_path();
        let required_server_key = self.required_server_key();
        Some(format!(
            "window.interpreter.waitForRequest(\"{}\", \"{}\");",
            edits_path, required_server_key
        ))
    }
}

pub(crate) struct WryQueueInner {
    location: WebviewWebsocketLocation,
    websocket: EditWebsocket,
    // If this webview is currently waiting for an edit to be flushed. We don't run the virtual dom while this is true to avoid running effects before the dom has been updated
    edits_in_progress: Option<oneshot::Receiver<()>>,
    // The socket may be killed by the OS while running. If it does, this channel will receive the new server location
    #[cfg(target_env = "ohos")]
    server_location_changed: Arc<ServerLocationNotify>,
    #[cfg(not(target_env = "ohos"))]
    server_location_changed: Arc<Notify>,
    server_location_changed_future: Pin<Box<dyn Future<Output = ()>>>,
    mutation_state: MutationState,
}

/// The location of a webview websocket connection. This is used to identify the webview and the port it is connected to.
#[derive(Clone)]
pub(crate) struct WebviewWebsocketLocation {
    /// The id of the webview that this websocket is connected to
    webview_id: u32,
    server: Arc<Mutex<ServerLocation>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ServerLocation {
    /// The port the websocket is on
    port: u16,
    /// A key that every websocket connection that originates from this application will use to identify itself.
    /// We use this to make sure no external applications can connect to our websocket and receive UI updates.
    client_key: [u8; KEY_SIZE],
    /// The key that the server must respond with for the client to connect to the websocket
    server_key: [u8; KEY_SIZE],
}

#[cfg(any(target_env = "ohos", test))]
impl ServerLocation {
    /// The disabled location: port 0 with zeroed keys.
    const fn disabled() -> Self {
        Self {
            port: 0,
            client_key: [0u8; KEY_SIZE],
            server_key: [0u8; KEY_SIZE],
        }
    }

    /// Whether this location points at a live edit socket.
    const fn is_enabled(&self) -> bool {
        self.port != 0
    }
}

/// Start a new server on an available port on localhost. Return the server location and the TCP listener that is bound to the port.
#[cfg(not(target_env = "ohos"))]
pub(crate) fn start_server() -> (ServerLocation, TcpListener) {
    let client_key = create_secure_key();
    let server_key = create_secure_key();
    let server = TcpListener::bind((std::net::IpAddr::from([127, 0, 0, 1]), 0))
        .expect("Failed to bind local TCP listener for edit socket");
    let port = server.local_addr().unwrap().port();
    let location = ServerLocation {
        port,
        client_key,
        server_key,
    };
    (location, server)
}

/// Start a new server on an available port on localhost. Return the server location and the TCP listener that is bound to the port.
#[cfg(target_env = "ohos")]
pub(crate) fn start_server() -> std::io::Result<(ServerLocation, TcpListener)> {
    start_server_on(SocketAddr::from(([127, 0, 0, 1], 0)))
}

/// Start a new server bound to `addr`. Return the server location and the bound TCP listener.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn start_server_on(addr: SocketAddr) -> std::io::Result<(ServerLocation, TcpListener)> {
    let client_key = create_secure_key();
    let server_key = create_secure_key();
    let server = TcpListener::bind(addr)?;
    let port = server.local_addr()?.port();
    let location = ServerLocation {
        port,
        client_key,
        server_key,
    };
    Ok((location, server))
}

/// Marks the edit socket as disabled and wakes every waiter.
#[cfg(any(target_env = "ohos", test))]
fn handle_server_restart_failure(
    current_location: &Mutex<ServerLocation>,
    notify: &ServerLocationNotify,
) {
    *current_location.lock().unwrap_or_else(|e| e.into_inner()) = ServerLocation::disabled();
    notify.notify_waiters();
}

/// The websocket listener that the webview will connect to in order to receive edits and send requests. There
/// is only one websocket listener per application even if there are multiple windows so we don't use all the
/// open ports.
#[derive(Clone)]
pub(crate) struct EditWebsocket {
    current_location: Arc<Mutex<ServerLocation>>,
    max_webview_id: Arc<AtomicU32>,
    connections: Arc<RwLock<HashMap<u32, WebviewConnectionState>>>,
    #[cfg(target_env = "ohos")]
    server_location: Arc<ServerLocationNotify>,
    #[cfg(not(target_env = "ohos"))]
    server_location: Arc<Notify>,
}

impl EditWebsocket {
    #[cfg(not(target_env = "ohos"))]
    pub(crate) fn start() -> Self {
        let connections = Arc::new(RwLock::new(HashMap::new()));

        let notify = Arc::new(Notify::new());
        let (location, server) = start_server();
        let current_location = Arc::new(Mutex::new(location));

        let connections_ = connections.clone();
        let current_location_ = current_location.clone();
        let notify_ = notify.clone();
        std::thread::spawn(move || {
            Self::accept_loop(notify_, server, current_location_, connections_)
        });

        Self {
            connections,
            max_webview_id: Default::default(),
            current_location,
            server_location: notify,
        }
    }

    #[cfg(target_env = "ohos")]
    pub(crate) fn start() -> Self {
        Self::start_on(SocketAddr::from(([127, 0, 0, 1], 0)))
    }

    /// Starts the edit socket bound to `addr`.
    ///
    /// If binding fails, logs the error and returns a disabled websocket
    /// (location port 0, no accept thread) instead of panicking.
    #[cfg(target_env = "ohos")]
    pub(crate) fn start_on(addr: SocketAddr) -> Self {
        let connections = Arc::new(RwLock::new(HashMap::new()));
        let notify = Arc::new(ServerLocationNotify::new());

        match start_server_on(addr) {
            Ok((location, server)) => {
                let current_location = Arc::new(Mutex::new(location));

                let connections_ = connections.clone();
                let current_location_ = current_location.clone();
                let notify_ = notify.clone();
                std::thread::spawn(move || {
                    Self::accept_loop(notify_, server, current_location_, connections_)
                });

                Self {
                    connections,
                    max_webview_id: Default::default(),
                    current_location,
                    server_location: notify,
                }
            }
            Err(err) => {
                tracing::error!(%err, "failed to bind edit socket; hot-patch edits disabled");
                Self {
                    connections,
                    max_webview_id: Default::default(),
                    current_location: Arc::new(Mutex::new(ServerLocation::disabled())),
                    server_location: notify,
                }
            }
        }
    }

    /// Whether the edit socket has a live listener.
    #[cfg(any(target_env = "ohos", test))]
    pub(crate) fn is_enabled(&self) -> bool {
        self.current_location
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_enabled()
    }

    /// Accepts incoming websocket connections and handles them in a loop.
    ///
    /// New sockets are accepted and then put in to a new thread to handle the connection.
    /// This is implemented using traditional sync code to allow us to be independent of the async runtime.
    #[cfg(not(target_env = "ohos"))]
    fn accept_loop(
        notify: Arc<Notify>,
        mut server: TcpListener,
        current_location: Arc<Mutex<ServerLocation>>,
        connections: Arc<RwLock<HashMap<u32, WebviewConnectionState>>>,
    ) {
        loop {
            // Accept connections until we hit an error
            while let Ok((stream, _)) = server.accept() {
                Self::handle_connection(stream, current_location.clone(), connections.clone());
            }

            // Switch ports and reconnect on a different port if the server is killed by the OS. This
            // will happen if an IOS device goes to sleep
            //
            // For security, it is important that the keys are also regenerated when the server is restarted.
            // The client may try to reconnect to the old port that is now being used by an attacker who steals the client
            // key and uses it to read the edits from the new port.
            let (location, new_server) = start_server();
            notify.notify_waiters();
            *current_location.lock().unwrap() = location;
            server = new_server;
        }
    }

    #[cfg(target_env = "ohos")]
    fn accept_loop(
        notify: Arc<ServerLocationNotify>,
        mut server: TcpListener,
        current_location: Arc<Mutex<ServerLocation>>,
        connections: Arc<RwLock<HashMap<u32, WebviewConnectionState>>>,
    ) {
        loop {
            // Accept connections until we hit an error
            while let Ok((stream, _)) = server.accept() {
                Self::handle_connection(stream, current_location.clone(), connections.clone());
            }

            // Switch ports and reconnect on a different port if the server is killed by the OS. This
            // will happen if an IOS device goes to sleep
            //
            // For security, it is important that the keys are also regenerated when the server is restarted.
            // The client may try to reconnect to the old port that is now being used by an attacker who steals the client
            // key and uses it to read the edits from the new port.
            match start_server() {
                Ok((location, new_server)) => {
                    *current_location.lock().unwrap_or_else(|e| e.into_inner()) = location;
                    notify.notify_waiters();
                    server = new_server;
                }
                Err(err) => {
                    tracing::error!(
                        %err,
                        "failed to restart edit socket; hot-patch edits disabled"
                    );
                    handle_server_restart_failure(&current_location, &notify);
                    break;
                }
            }
        }
    }

    fn handle_connection(
        stream: TcpStream,
        server_location: Arc<Mutex<ServerLocation>>,
        connections: Arc<RwLock<HashMap<u32, WebviewConnectionState>>>,
    ) {
        #[cfg(target_env = "ohos")]
        use tungstenite::handshake::server::Request;
        #[cfg(not(target_env = "ohos"))]
        use tungstenite::handshake::server::{Request, Response};
        #[cfg(target_env = "ohos")]
        use tungstenite::http::StatusCode;

        #[cfg(not(target_env = "ohos"))]
        let current_server_location = { *server_location.lock().unwrap() };
        #[cfg(target_env = "ohos")]
        let current_server_location =
            { *server_location.lock().unwrap_or_else(|e| e.into_inner()) };
        let hex_encoded_client_key = encode_key_string(&current_server_location.client_key);
        let hex_encoded_server_key = encode_key_string(&current_server_location.server_key);
        let mut location = None;

        #[cfg(target_env = "ohos")]
        let error_response = |status: StatusCode, message: &str| {
            let mut response = tungstenite::http::Response::new(Some(message.to_string()));
            *response.status_mut() = status;
            response
        };

        #[allow(clippy::result_large_err)]
        let on_request = |req: &Request, res| {
            // Try to parse the webview id and key from the path
            let path = req.uri().path();

            // The path should have two parts `/webview_id/key`
            let mut segments = path.trim_matches('/').split('/');
            let webview_id = segments
                .next()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or_else(|| {
                    #[cfg(not(target_env = "ohos"))]
                    {
                        Response::builder()
                            .status(400)
                            .body(Some("Bad Request: Invalid webview ID".to_string()))
                            .unwrap()
                    }
                    #[cfg(target_env = "ohos")]
                    {
                        error_response(StatusCode::BAD_REQUEST, "Bad Request: Invalid webview ID")
                    }
                })?;
            let key = segments.next().ok_or_else(|| {
                #[cfg(not(target_env = "ohos"))]
                {
                    Response::builder()
                        .status(400)
                        .body(Some("Bad Request: Missing key".to_string()))
                        .unwrap()
                }
                #[cfg(target_env = "ohos")]
                {
                    error_response(StatusCode::BAD_REQUEST, "Bad Request: Missing key")
                }
            })?;

            // Make sure the key matches the expected key.
            // VERY IMPORTANT: We cannot use normal string comparison here because it reveals information
            // about the key based on timing information. Instead we use a constant time comparison method.
            let key_matches: bool =
                subtle::ConstantTimeEq::ct_eq(hex_encoded_client_key.as_ref(), key.as_bytes())
                    .into();
            if !key_matches {
                #[cfg(not(target_env = "ohos"))]
                {
                    return Err(Response::builder()
                        .status(403)
                        .body(Some("Forbidden: Invalid key".to_string()))
                        .unwrap());
                }
                #[cfg(target_env = "ohos")]
                {
                    return Err(error_response(
                        StatusCode::FORBIDDEN,
                        "Forbidden: Invalid key",
                    ));
                }
            }

            location = Some(WebviewWebsocketLocation {
                webview_id,
                server: server_location,
            });

            Ok(res)
        };

        // Accept the websocket connection while reading the path and setting the location
        let mut websocket = match tungstenite::accept_hdr(stream, on_request) {
            Ok(ws) => ws,
            Err(e) => {
                tracing::error!("Error accepting websocket connection: {}", e);
                return;
            }
        };

        // Immediately send the key to authenticate the server
        #[cfg(not(target_env = "ohos"))]
        websocket
            .send(tungstenite::Message::Text(hex_encoded_server_key.into()))
            .unwrap();
        #[cfg(target_env = "ohos")]
        if let Err(err) = websocket.send(tungstenite::Message::Text(hex_encoded_server_key.into()))
        {
            tracing::warn!(%err, "failed to send server key; closing edit connection");
            return;
        }

        let location = match location {
            Some(loc) => loc,
            None => {
                tracing::error!("WebSocket connection without a valid webview ID");
                return;
            }
        };

        // Handle the websocket connection in a separate thread
        let (edits_outgoing, edits_incoming_rx) = std::sync::mpsc::channel::<MsgPair>();

        let connections_ = connections.clone();
        // Spawn a task to handle the websocket connection
        std::thread::spawn(move || {
            let mut queued_message = None;
            // Wait until there are edits ready to send
            'connection: while let Ok(msg) = edits_incoming_rx.recv() {
                let data = msg.edits.clone();
                queued_message = Some(msg);
                // Send the edits to the webview
                if let Err(e) = websocket.send(tungstenite::Message::Binary(data.into())) {
                    tracing::error!("Error sending edits to webview: {}", e);
                    break 'connection;
                }

                // Wait for the webview to apply the edits
                while let Ok(ws_msg) = websocket.read() {
                    match ws_msg {
                        // We expect the webview to send a binary message when it has applied the edits
                        // This is a signal that we can continue processing
                        tungstenite::Message::Binary(_) => break,
                        // If the websocket closes, switch back to the pending state and
                        // re-queue the edits that haven't been acknowledged yet
                        tungstenite::Message::Close(_) => {
                            break 'connection;
                        }
                        _ => {}
                    }
                }

                #[cfg(not(target_env = "ohos"))]
                let msg = queued_message.take().expect("Message should be set here");
                #[cfg(target_env = "ohos")]
                let Some(msg) = queued_message.take() else {
                    tracing::warn!(
                        "edit message missing after acknowledgement; closing edit connection"
                    );
                    break 'connection;
                };

                // Notify that the edits have been applied
                if msg.response.send(()).is_err() {
                    tracing::error!("Error sending edits applied notification");
                }
            }
            tracing::trace!("Webview {} closed the connection", location.webview_id);
            let mut connection = WebviewConnectionState::default();
            if let Some(msg) = queued_message {
                connection.add_message_pair(msg);
            }
            #[cfg(not(target_env = "ohos"))]
            connections_
                .write()
                .unwrap()
                .insert(location.webview_id, connection);
            #[cfg(target_env = "ohos")]
            connections_
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .insert(location.webview_id, connection);
        });

        #[cfg(not(target_env = "ohos"))]
        let mut connections = connections.write().unwrap();
        #[cfg(target_env = "ohos")]
        let mut connections = connections.write().unwrap_or_else(|e| e.into_inner());
        match connections.remove(&location.webview_id) {
            // If there are pending edits, send them to the new connection
            Some(WebviewConnectionState::Pending { mut pending }) => {
                while let Some(pair) = pending.pop_front() {
                    _ = edits_outgoing.send(pair);
                }
            }

            // If the webview was already connected, never send edits from the old connection to
            // the new connection. This should never happen
            Some(WebviewConnectionState::Connected { .. }) => {
                tracing::error!(
                    "Webview {} was already connected. Rejecting new connection.",
                    location.webview_id
                );
                return;
            }

            None => {}
        }

        connections.insert(
            location.webview_id,
            WebviewConnectionState::Connected { edits_outgoing },
        );
    }

    pub(crate) fn create_queue(&self) -> WryQueue {
        let webview_id = self
            .max_webview_id
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let server = self.current_location.clone();
        let server_location = self.server_location.clone();
        #[cfg(target_env = "ohos")]
        let server_location_changed_future = owned_ohos_notify_future(server_location.clone());
        #[cfg(not(target_env = "ohos"))]
        let server_location_changed_future = owned_notify_future(server_location.clone());
        WryQueue {
            inner: Rc::new(RefCell::new(WryQueueInner {
                #[cfg(target_env = "ohos")]
                server_location_changed: server_location.clone(),
                #[cfg(not(target_env = "ohos"))]
                server_location_changed: server_location,
                server_location_changed_future,
                location: WebviewWebsocketLocation { webview_id, server },
                websocket: self.clone(),
                edits_in_progress: None,
                mutation_state: MutationState::default(),
            })),
        }
    }

    fn send_edits(&mut self, webview: u32, edits: Vec<u8>) -> oneshot::Receiver<()> {
        #[cfg(not(target_env = "ohos"))]
        let mut connections_mut = self.connections.write().unwrap();
        #[cfg(target_env = "ohos")]
        let mut connections_mut = self.connections.write().unwrap_or_else(|e| e.into_inner());
        let connection = connections_mut.entry(webview).or_default();
        connection.add_message(edits)
    }
}

/// The state of a webview websocket connection. This may be pending while the webview is booting.
/// If it is, we queue up edits until the webview is ready to receive them.
enum WebviewConnectionState {
    Pending {
        pending: VecDeque<MsgPair>,
    },
    Connected {
        edits_outgoing: std::sync::mpsc::Sender<MsgPair>,
    },
}

impl Default for WebviewConnectionState {
    fn default() -> Self {
        WebviewConnectionState::Pending {
            pending: VecDeque::new(),
        }
    }
}

impl WebviewConnectionState {
    /// Add a message to the active connection or queue and return a receiver that will be resolved
    /// when the webview has applied the edits.
    fn add_message(&mut self, edits: Vec<u8>) -> oneshot::Receiver<()> {
        let (response_sender, response_receiver) = oneshot::channel();
        let pair = MsgPair {
            edits,
            response: response_sender,
        };
        self.add_message_pair(pair);
        response_receiver
    }

    /// Add a message pair to the connection state. The receiver in the message pair will be resolved
    /// when the webview has applied the edits.
    fn add_message_pair(&mut self, pair: MsgPair) {
        match self {
            WebviewConnectionState::Pending { pending: queue } => {
                queue.push_back(pair);
            }
            WebviewConnectionState::Connected { edits_outgoing } => {
                _ = edits_outgoing.send(pair);
            }
        }
    }
}

struct MsgPair {
    edits: Vec<u8>,
    response: oneshot::Sender<()>,
}

const KEY_SIZE: usize = 256;
type EncodedKey = [u8; KEY_SIZE];

/// Base64 encode the key to a string to be used in the websocket URL.
fn encode_key_string(key: &EncodedKey) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE, key)
}

/// Create a secure key for the websocket connection.
/// Returns the key as a byte array and a hex-encoded string representation of the key.
fn create_secure_key() -> EncodedKey {
    // Helper function to assert that the RNG is a CryptoRng - make sure we use a secure RNG
    fn assert_crypto_random<R: rand::CryptoRng>(val: R) -> R {
        val
    }

    let mut secure_rng = assert_crypto_random(rand::rngs::StdRng::from_os_rng());
    let mut expected_key: EncodedKey = [0u8; KEY_SIZE];
    secure_rng.fill_bytes(&mut expected_key);
    expected_key
}

#[test]
fn test_key_encoding_length() {
    let mut rand = rand::rngs::StdRng::from_os_rng();
    for _ in 0..100 {
        let mut key: EncodedKey = [0u8; KEY_SIZE];
        rand.fill_bytes(&mut key);
        let encoded = encode_key_string(&key);
        // The encoded key length should be the same regardless of the value of the key
        assert_eq!(encoded.len(), 344);
    }
}

// Take an Arc<Notify> and create a future that waits for the notify to be triggered.
#[cfg(not(target_env = "ohos"))]
fn owned_notify_future(notify: Arc<Notify>) -> Pin<Box<dyn Future<Output = ()>>> {
    let mut notify_owned = Box::pin(async move {
        let notified = notify.notified();

        // The future should be after this statement once it is polled bellow
        tokio::task::yield_now().await;
        notified.await;
    });

    // Start tracking notify before the output future is polled
    _ = (&mut notify_owned).now_or_never();
    notify_owned
}

// Take an Arc<ServerLocationNotify> and create a future that waits for the notify to be triggered.
#[cfg(any(target_env = "ohos", test))]
fn owned_ohos_notify_future(
    notify: Arc<ServerLocationNotify>,
) -> Pin<Box<dyn Future<Output = ()>>> {
    let fut = notify.notified();
    Box::pin(async move {
        fut.await;
        drop(notify);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;
    use std::task::Poll;

    fn poll_once<F: Future + ?Sized>(future: &mut Pin<Box<F>>) -> Poll<F::Output> {
        let waker = futures_util::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        future.as_mut().poll(&mut cx)
    }

    /// UT for `ServerLocationNotify::notified`.
    /// # Brief: a notification sent before polling still completes the waiter.
    #[test]
    fn ut_server_location_notify_completes_when_notified_before_poll() {
        let notify = ServerLocationNotify::new();
        let mut fut = Box::pin(notify.notified());
        notify.notify_waiters();
        assert!(matches!(poll_once(&mut fut), Poll::Ready(())));
    }

    /// UT for `ServerLocationNotify::notify_waiters`.
    /// # Brief: a single notification wakes all waiters registered before it.
    #[test]
    fn ut_server_location_notify_wakes_multiple_waiters() {
        let notify = ServerLocationNotify::new();
        let mut first = Box::pin(notify.notified());
        let mut second = Box::pin(notify.notified());
        assert!(matches!(poll_once(&mut first), Poll::Pending));
        assert!(matches!(poll_once(&mut second), Poll::Pending));
        notify.notify_waiters();
        assert!(matches!(poll_once(&mut first), Poll::Ready(())));
        assert!(matches!(poll_once(&mut second), Poll::Ready(())));
    }

    /// UT for `owned_notify_future`.
    /// # Brief: the owned future stays pending until notified, then completes.
    #[test]
    fn ut_owned_notify_future_completes_after_notify() {
        let notify = Arc::new(ServerLocationNotify::new());
        let mut fut = owned_ohos_notify_future(notify.clone());
        assert!(matches!(poll_once(&mut fut), Poll::Pending));
        notify.notify_waiters();
        assert!(matches!(poll_once(&mut fut), Poll::Ready(())));
    }

    fn occupied_addr() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind((IpAddr::from([127, 0, 0, 1]), 0)).expect("bind holder");
        let addr = listener.local_addr().expect("holder addr");
        (listener, addr)
    }

    /// UT for binding an edit socket on an already-occupied port.
    /// # Brief: `EditWebsocket::start_on` degrades to the disabled state instead of panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_start_on_bind_failure_disables() {
        let (occupied, addr) = occupied_addr();
        let websocket = EditWebsocket::start_on(addr);
        assert!(!websocket.is_enabled());
        let queue = websocket.create_queue();
        assert!(!queue.is_enabled());
        assert_eq!(queue.edits_path(), "");
        assert_eq!(queue.required_server_key(), "");
        drop(occupied);
    }

    /// UT for sending edits while the edit socket is disabled.
    /// # Brief: `send_edits` resolves the pending oneshot immediately so `poll_edits_flushed` is ready.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_send_edits_disabled_resolves_immediately() {
        let (occupied, addr) = occupied_addr();
        let websocket = EditWebsocket::start_on(addr);
        let queue = websocket.create_queue();
        queue.send_edits();
        let waker = futures_util::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        loop {
            if matches!(queue.poll_edits_flushed(&mut cx), Poll::Ready(())) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "poll_edits_flushed must resolve within 1s when edits are disabled"
            );
            std::thread::yield_now();
        }
        drop(occupied);
    }

    /// UT for binding an edit socket on an ephemeral localhost port.
    /// # Brief: `EditWebsocket::start_on` enables the queue with a non-empty websocket path and key.
    #[test]
    fn ut_start_on_success_enables() {
        let websocket = EditWebsocket::start();
        assert!(websocket.is_enabled());
        let queue = websocket.create_queue();
        assert!(queue.is_enabled());
        let path = queue.edits_path();
        let rest = path
            .strip_prefix("ws://127.0.0.1:")
            .unwrap_or_else(|| panic!("unexpected edits path: {path}"));
        let port: u16 = rest
            .split('/')
            .next()
            .and_then(|value| value.parse().ok())
            .unwrap_or_else(|| panic!("missing port in edits path: {path}"));
        assert!(port > 0, "port must be non-zero: {path}");
        assert!(!queue.required_server_key().is_empty());
    }

    /// UT for the edit socket restart failure path.
    /// # Brief: an occupied port makes `start_server_on` fail and the degradation helper disables
    /// the location while waking waiters.
    #[test]
    fn ut_accept_restart_failure_disables() {
        let (occupied, addr) = occupied_addr();
        assert!(start_server_on(addr).is_err());

        let location = Mutex::new(ServerLocation {
            port: 4242,
            client_key: [7u8; KEY_SIZE],
            server_key: [9u8; KEY_SIZE],
        });
        let notify = ServerLocationNotify::new();
        let mut waiter = Box::pin(notify.notified());
        assert!(matches!(poll_once(&mut waiter), Poll::Pending));

        handle_server_restart_failure(&location, &notify);

        let degraded = *location.lock().expect("location lock");
        assert_eq!(degraded.port, 0);
        assert!(!degraded.is_enabled());
        assert_eq!(degraded.client_key, [0u8; KEY_SIZE]);
        assert_eq!(degraded.server_key, [0u8; KEY_SIZE]);
        assert!(matches!(poll_once(&mut waiter), Poll::Ready(())));
        drop(occupied);
    }

    /// UT source guard for upstream non-OHOS behavior and OHOS gating in `edits.rs`.
    /// # Brief: non-OHOS keeps the upstream panic-on-bind/message expects, while OHOS keeps the
    /// disabled/degraded edit-socket path.
    #[test]
    fn ut_edits_source_restores_upstream_and_gates_ohos() {
        let production = include_str!("edits.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("production segment")
            .replace("\r\n", "\n");
        assert!(
            production.contains(".expect(\"Failed to bind local TCP listener for edit socket\")"),
            "non-OHOS must restore upstream bind panic"
        );
        assert!(
            production.contains(".expect(\"Message should be set here\")"),
            "non-OHOS must restore upstream queued message expect"
        );
        assert!(
            production.contains("#[cfg(not(target_env = \"ohos\"))]\n    fn accept_loop("),
            "non-OHOS accept_loop must keep the upstream Notify signature"
        );
        assert!(production.contains("notify: Arc<Notify>,"));
        assert!(
            production.contains("#[cfg(target_env = \"ohos\")]\n    fn accept_loop("),
            "OHOS accept_loop must stay gated"
        );
        assert!(
            production.contains("hot-patch edits disabled"),
            "OHOS must keep the degraded edit-socket path"
        );
    }

    /// UT for `start_server`.
    /// # Brief: binds an ephemeral localhost port and reports the bound port in the location.
    #[test]
    fn ut_start_server_binds_ephemeral_port() {
        #[cfg(not(target_env = "ohos"))]
        {
            let (location, server) = start_server();
            assert_ne!(location.port, 0);
            assert_eq!(
                server.local_addr().expect("local addr").port(),
                location.port
            );
        }
        #[cfg(target_env = "ohos")]
        {
            let (location, server) = start_server().expect("start_server should bind");
            assert!(location.is_enabled());
            assert_ne!(location.port, 0);
            assert_eq!(
                server.local_addr().expect("local addr").port(),
                location.port
            );
        }
    }

    /// UT for `accept_loop` restarting the server after an accept error.
    /// # Brief: a nonblocking listener yields `WouldBlock`, then `start_server` succeeds and the
    /// location is replaced and waiters are notified.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_accept_loop_restarts_after_accept_error() {
        let listener = TcpListener::bind((IpAddr::from([127, 0, 0, 1]), 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let current_location = Arc::new(Mutex::new(ServerLocation::disabled()));
        let notify = Arc::new(ServerLocationNotify::new());
        let connections = Arc::new(RwLock::new(HashMap::new()));
        let mut waiter = Box::pin(notify.notified());
        assert!(matches!(poll_once(&mut waiter), Poll::Pending));

        let notify_thread = notify.clone();
        let location_thread = current_location.clone();
        std::thread::spawn(move || {
            EditWebsocket::accept_loop(notify_thread, listener, location_thread, connections);
        });

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let port = loop {
            let port = current_location.lock().expect("location lock").port;
            if port != 0 {
                break port;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "accept_loop must restart the edit server within 2s"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_ne!(port, 0);
        loop {
            if matches!(poll_once(&mut waiter), Poll::Ready(())) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "accept_loop must notify location waiters after restarting within 2s"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn ws_addr_and_path(path: &str) -> (SocketAddr, String) {
        let rest = path.strip_prefix("ws://").expect("ws:// prefix");
        let (addr, path) = rest.split_once('/').expect("path separator");
        (addr.parse().expect("socket addr"), format!("/{path}"))
    }

    fn connect_with_timeout(
        addr: SocketAddr,
        path: &str,
    ) -> Result<tungstenite::WebSocket<TcpStream>, String> {
        let stream = TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2))
            .map_err(|error| error.to_string())?;
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .map_err(|error| error.to_string())?;
        stream
            .set_write_timeout(Some(std::time::Duration::from_secs(2)))
            .map_err(|error| error.to_string())?;
        let url = format!("ws://{addr}{path}");
        tungstenite::client::client(url, stream)
            .map(|(websocket, _)| websocket)
            .map_err(|error| error.to_string())
    }

    /// UT for `handle_connection` rejecting invalid websocket paths and keys.
    /// # Brief: malformed webview IDs, missing keys and wrong keys are rejected by the handshake
    /// callback instead of registering a connection.
    #[test]
    fn ut_handle_connection_rejects_invalid_requests() {
        let websocket = EditWebsocket::start();
        let queue = websocket.create_queue();
        let (addr, path) = ws_addr_and_path(&queue.edits_path());
        let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        assert_eq!(segments.len(), 2, "edits path must be /<id>/<key>: {path}");
        let id = segments[0];
        let key = segments[1];
        let invalid_paths = [
            (format!("/not-a-number/{key}"), "400 Bad Request"),
            (format!("/{id}"), "400 Bad Request"),
            (format!("/{id}/wrong-key"), "403 Forbidden"),
        ];
        for (invalid, expected_status) in invalid_paths {
            let error = connect_with_timeout(addr, &invalid)
                .err()
                .unwrap_or_else(|| panic!("handshake must reject {invalid}"));
            assert!(
                error.contains(expected_status),
                "expected {expected_status} for {invalid}, got: {error}"
            );
        }
    }

    /// UT for the enabled edit websocket roundtrip.
    /// # Brief: the server sends its key, accepts edits, waits for a binary acknowledgement and
    /// resolves `poll_edits_flushed` once the acknowledgement arrives.
    #[test]
    fn ut_enabled_queue_send_edits_roundtrip() {
        let websocket = EditWebsocket::start();
        let queue = websocket.create_queue();
        let (addr, path) = ws_addr_and_path(&queue.edits_path());
        let mut client = connect_with_timeout(addr, &path).expect("client handshake");

        let key_message = client.read().expect("server key message");
        assert_eq!(
            key_message,
            tungstenite::Message::Text(queue.required_server_key().into())
        );

        queue.send_edits();
        let edits_message = client.read().expect("edits message");
        assert!(
            matches!(edits_message, tungstenite::Message::Binary(_)),
            "expected binary edits message, got {edits_message:?}"
        );
        client
            .send(tungstenite::Message::Binary(Vec::<u8>::new().into()))
            .expect("send acknowledgement");

        let waker = futures_util::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if matches!(queue.poll_edits_flushed(&mut cx), Poll::Ready(())) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "poll_edits_flushed must resolve after the client acknowledgement"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = client.close(None);
    }

    /// UT for `WryQueue::edits_script`.
    /// # Brief: disabled queues return `None`; enabled queues return the waitForRequest script
    /// containing the websocket path and server key.
    #[test]
    fn ut_edits_script_disabled_returns_none() {
        #[cfg(target_env = "ohos")]
        {
            let (occupied, addr) = occupied_addr();
            let disabled = EditWebsocket::start_on(addr).create_queue();
            assert_eq!(disabled.edits_script(), None);
            drop(occupied);
        }

        let enabled = EditWebsocket::start().create_queue();
        let script = enabled.edits_script().expect("enabled script");
        assert!(script.contains("waitForRequest"), "script: {script}");
        assert!(script.contains(&enabled.edits_path()), "script: {script}");
        assert!(
            script.contains(&enabled.required_server_key()),
            "script: {script}"
        );
    }
}
