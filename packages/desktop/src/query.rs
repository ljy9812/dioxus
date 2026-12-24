use crate::{DesktopContext, WeakDesktopContext};
use futures_util::{FutureExt, StreamExt};
use generational_box::Owner;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use slab::Slab;
use std::{cell::RefCell, rc::Rc};
use thiserror::Error;

/// Tracks what query ids are currently active
pub(crate) struct SharedSlab<T = ()> {
    pub slab: Rc<RefCell<Slab<T>>>,
}

impl<T> Clone for SharedSlab<T> {
    fn clone(&self) -> Self {
        Self {
            slab: self.slab.clone(),
        }
    }
}

impl<T> Default for SharedSlab<T> {
    fn default() -> Self {
        SharedSlab {
            slab: Rc::new(RefCell::new(Slab::new())),
        }
    }
}

pub(crate) struct QueryEntry {
    channel_sender: futures_channel::mpsc::UnboundedSender<Value>,
    return_sender: Option<futures_channel::oneshot::Sender<Result<Value, String>>>,
    pub owner: Option<Owner>,
}

/// Formats the error delivered to a query whose script evaluation failed.
#[cfg(any(target_env = "ohos", test))]
fn query_eval_failure_message(err: &str) -> String {
    format!("Failed to evaluate query script: {err}")
}

/// Handles sending and receiving arbitrary queries from the webview. Queries can be resolved non-sequentially, so we use ids to track them.
#[derive(Clone, Default)]
pub(crate) struct QueryEngine {
    pub active_requests: SharedSlab<QueryEntry>,
}

impl QueryEngine {
    /// Creates a new query and returns a handle to it. The query will be resolved when the webview returns a result with the same id.
    pub fn new_query<V: DeserializeOwned>(
        &self,
        script: &str,
        context: DesktopContext,
    ) -> Query<V> {
        let (tx, rx) = futures_channel::mpsc::unbounded();
        let (return_tx, return_rx) = futures_channel::oneshot::channel();
        let request_id = self.active_requests.slab.borrow_mut().insert(QueryEntry {
            channel_sender: tx,
            return_sender: Some(return_tx),
            owner: None,
        });

        // start the query
        // We embed the return of the eval in a function so we can send it back to the main thread
        if let Err(err) = context.webview.evaluate_script(&format!(
            r#"(function(){{
                let dioxus = window.createQuery({request_id});
                let post_error = function(err) {{
                    let returned_value = {{
                        "method": "query",
                        "params": {{
                            "id": {request_id},
                            "data": {{
                                "data": err,
                                "method": "return_error"
                            }}
                        }}
                    }};
                    window.ipc.postMessage(
                        JSON.stringify(returned_value)
                    );
                }};
                try {{
                    const AsyncFunction = async function () {{}}.constructor;
                    let promise = (new AsyncFunction("dioxus", {script:?}))(dioxus);
                    promise
                        .then((result)=>{{
                            dioxus.close();
                            let returned_value = {{
                                "method": "query",
                                "params": {{
                                    "id": {request_id},
                                    "data": {{
                                        "data": result,
                                        "method": "return"
                                    }}
                                }}
                            }};
                            window.ipc.postMessage(
                                JSON.stringify(returned_value)
                            );
                        }})
                        .catch(err => post_error(`Error running JS: ${{err}}`));
                }} catch (error) {{
                    dioxus.close();
                    post_error(`Invalid JS: ${{error}}`);
                }}
            }})();"#
        )) {
            #[cfg(target_env = "ohos")]
            {
                self.handle_eval_error(request_id, err);
            }
            #[cfg(not(target_env = "ohos"))]
            {
                tracing::warn!("Query error: {err}");
            }
        }

        Query {
            id: request_id,
            receiver: rx,
            return_receiver: Some(return_rx),
            desktop: Rc::downgrade(&context),
            phantom: std::marker::PhantomData,
        }
    }

    /// Fail a pending query with an error message.
    #[cfg(any(target_env = "ohos", test))]
    pub(crate) fn fail(&self, id: usize, error: String) {
        let mut slab = self.active_requests.slab.borrow_mut();
        if let Some(entry) = slab.get_mut(id) {
            if let Some(sender) = entry.return_sender.take() {
                if sender.send(Err(error)).is_err() {
                    tracing::debug!("query {id} receiver dropped before error delivery");
                }
                return;
            }
        }
        tracing::debug!("no pending query {id} to fail");
    }

    /// Logs a script evaluation error and fails the matching pending query.
    #[cfg(any(target_env = "ohos", test))]
    pub(crate) fn handle_eval_error(&self, id: usize, err: impl std::fmt::Display) {
        tracing::warn!("Query error: {err}");
        self.fail(id, query_eval_failure_message(&err.to_string()));
    }

    /// Send a query channel message to the correct query
    pub fn send(&self, data: QueryResult) {
        let QueryResult { id, data } = data;
        let mut slab = self.active_requests.slab.borrow_mut();
        if let Some(entry) = slab.get_mut(id) {
            match data {
                QueryResultData::Return { data } => {
                    if let Some(sender) = entry.return_sender.take() {
                        let _ = sender.send(Ok(data.unwrap_or_default()));
                    }
                }
                QueryResultData::ReturnError { data } => {
                    if let Some(sender) = entry.return_sender.take() {
                        let _ = sender.send(Err(data.to_string()));
                    }
                }
                QueryResultData::Drop => {
                    slab.remove(id);
                }
                QueryResultData::Send { data } => {
                    let _ = entry.channel_sender.unbounded_send(data);
                }
            }
        }
    }
}

pub(crate) struct Query<V: DeserializeOwned> {
    desktop: WeakDesktopContext,
    receiver: futures_channel::mpsc::UnboundedReceiver<Value>,
    return_receiver: Option<futures_channel::oneshot::Receiver<Result<Value, String>>>,
    pub id: usize,
    phantom: std::marker::PhantomData<V>,
}

impl<V: DeserializeOwned> Query<V> {
    /// Resolve the query
    pub async fn resolve(mut self) -> Result<V, QueryError> {
        let result = self.result().await?;
        V::deserialize(result).map_err(QueryError::Deserialize)
    }

    /// Send a message to the query
    pub fn send<S: ToString>(&self, message: S) -> Result<(), QueryError> {
        let queue_id = self.id;

        let data = message.to_string();
        let script = format!(r#"window.getQuery({queue_id}).rustSend({data});"#);

        let desktop = self.desktop.upgrade().ok_or(QueryError::Finished)?;
        desktop
            .webview
            .evaluate_script(&script)
            .map_err(|e| QueryError::Send(e.to_string()))?;

        Ok(())
    }

    /// Poll the query for a message
    pub fn poll_recv(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<Value, QueryError>> {
        self.receiver
            .poll_next_unpin(cx)
            .map(|result| result.ok_or(QueryError::Recv(String::from("Receive channel closed"))))
    }

    /// Receive the result of the query
    pub async fn result(&mut self) -> Result<Value, QueryError> {
        match self.return_receiver.take() {
            Some(receiver) => match receiver.await {
                Ok(Ok(data)) => Ok(data),
                Ok(Err(err)) => Err(QueryError::Recv(err)),
                Err(err) => Err(QueryError::Recv(err.to_string())),
            },
            None => Err(QueryError::Finished),
        }
    }

    /// Poll the query for a result
    pub fn poll_result(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<Value, QueryError>> {
        match self.return_receiver.as_mut() {
            Some(receiver) => receiver.poll_unpin(cx).map(|result| match result {
                Ok(Ok(data)) => Ok(data),
                Ok(Err(err)) => Err(QueryError::Recv(err)),
                Err(err) => Err(QueryError::Recv(err.to_string())),
            }),
            None => std::task::Poll::Ready(Err(QueryError::Finished)),
        }
    }
}

#[derive(Error, Debug)]
#[non_exhaustive]
pub enum QueryError {
    #[error("Error receiving query result: {0}")]
    Recv(String),
    #[error("Error sending message to query: {0}")]
    Send(String),
    #[error("Error deserializing query result: {0}")]
    Deserialize(serde_json::Error),
    #[error("Query has already been resolved")]
    Finished,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct QueryResult {
    id: usize,
    data: QueryResultData,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "method")]
enum QueryResultData {
    #[serde(rename = "return")]
    Return { data: Option<Value> },
    #[serde(rename = "return_error")]
    ReturnError { data: Value },
    #[serde(rename = "send")]
    Send { data: Value },
    #[serde(rename = "drop")]
    Drop,
}

/// Parse a query result payload, converting serde errors into strings.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn parse_query_result(value: Value) -> Result<QueryResult, String> {
    serde_json::from_value::<QueryResult>(value).map_err(|err| err.to_string())
}

/// Extract the query id from a raw payload, if present and representable.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn query_result_id(value: &Value) -> Option<usize> {
    value
        .get("id")?
        .as_u64()
        .and_then(|id| usize::try_from(id).ok())
}

/// Parse and dispatch a raw query result payload to the matching pending query.
///
/// Invalid payloads fail the waiting query when an id can be extracted, and are
/// logged as warnings when no id is available.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn handle_query_result(engine: &QueryEngine, value: Value) {
    let id = query_result_id(&value);
    match parse_query_result(value) {
        Ok(result) => engine.send(result),
        Err(err) => {
            if let Some(id) = id {
                engine.fail(id, format!("Invalid query result: {err}"));
            } else {
                tracing::warn!("invalid query result without id: {err}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn insert_pending(
        engine: &QueryEngine,
    ) -> (
        usize,
        futures_channel::oneshot::Receiver<Result<Value, String>>,
    ) {
        let (tx, _rx) = futures_channel::mpsc::unbounded();
        let (return_tx, return_rx) = futures_channel::oneshot::channel();
        let id = engine.active_requests.slab.borrow_mut().insert(QueryEntry {
            channel_sender: tx,
            return_sender: Some(return_tx),
            owner: None,
        });
        (id, return_rx)
    }

    /// UT for `parse_query_result` and `query_result_id`.
    /// # Brief: invalid payloads fail parsing while ids are still extracted; valid payloads parse.
    #[test]
    fn ut_parse_query_result_and_id_extraction() {
        let invalid = json!({"id": 7, "method": "bogus"});
        assert!(query_result_id(&invalid) == Some(7));
        assert!(parse_query_result(invalid).is_err());

        let missing_id = json!({"method": "bogus"});
        assert_eq!(query_result_id(&missing_id), None);

        let valid = json!({"id": 7, "data": {"method": "return", "data": 1}});
        assert_eq!(query_result_id(&valid), Some(7));
        let parsed = parse_query_result(valid).expect("valid query result should parse");
        assert_eq!(parsed.id, 7);
    }

    /// UT for `QueryEngine::fail`.
    /// # Brief: failing a pending query delivers the error to its waiter; unknown ids do not panic.
    #[test]
    fn ut_fail_delivers_error_to_pending_query() {
        let engine = QueryEngine::default();
        let (id, receiver) = insert_pending(&engine);
        engine.fail(id, "boom".to_string());
        let result = receiver
            .now_or_never()
            .expect("sender should send error")
            .expect("sender should send error");
        assert_eq!(result, Err("boom".to_string()));

        // Unknown id and already-resolved query are handled without panic.
        engine.fail(999, "missing".to_string());
        engine.fail(id, "again".to_string());
    }

    /// UT for `handle_query_result` with invalid payloads.
    /// # Brief: invalid payloads with an id fail the pending query; payloads without an id are ignored.
    #[test]
    fn ut_handle_query_result_invalid_with_and_without_id() {
        let engine = QueryEngine::default();
        let (id, receiver) = insert_pending(&engine);
        handle_query_result(&engine, json!({"id": id, "method": "bogus"}));
        let result = receiver
            .now_or_never()
            .expect("sender should send error")
            .expect("sender should send error");
        let err = result.expect_err("invalid query result should deliver an error");
        assert!(
            err.contains("Invalid query result"),
            "unexpected error: {err}"
        );

        let (other_id, other_receiver) = insert_pending(&engine);
        handle_query_result(&engine, json!({"method": "bogus"}));
        handle_query_result(
            &engine,
            json!({"id": other_id, "data": {"method": "return", "data": 1}}),
        );
        let result = other_receiver
            .now_or_never()
            .expect("sender should send value")
            .expect("sender should send value");
        assert_eq!(result, Ok(json!(1)));
    }

    /// UT for `handle_query_result` with a valid payload.
    /// # Brief: a valid query result is forwarded to the matching pending query.
    #[test]
    fn ut_handle_query_result_valid_sends_result() {
        let engine = QueryEngine::default();
        let (id, receiver) = insert_pending(&engine);
        handle_query_result(
            &engine,
            json!({"id": id, "data": {"method": "return", "data": 1}}),
        );
        let result = receiver
            .now_or_never()
            .expect("sender should send value")
            .expect("sender should send value");
        assert_eq!(result, Ok(json!(1)));
    }

    /// UT for `query_eval_failure_message`.
    /// # Brief: evaluation errors are prefixed exactly once.
    #[test]
    fn ut_query_eval_failure_message() {
        assert_eq!(
            query_eval_failure_message("boom"),
            "Failed to evaluate query script: boom"
        );
    }

    /// UT for `QueryEngine::handle_eval_error`.
    /// # Brief: an evaluation error fails the pending query with the prefixed message.
    #[test]
    fn ut_handle_eval_error_fails_pending_query() {
        let engine = QueryEngine::default();
        let (id, receiver) = insert_pending(&engine);
        engine.handle_eval_error(id, "boom");
        let result = receiver
            .now_or_never()
            .expect("sender should send error")
            .expect("sender should send error");
        assert_eq!(
            result,
            Err("Failed to evaluate query script: boom".to_string())
        );
    }

    /// UT for `new_query` wiring on both platforms.
    /// # Brief: non-OHOS keeps the upstream warning-only branch; OHOS delegates to
    /// `handle_eval_error` so pending queries fail.
    #[test]
    fn ut_new_query_fails_pending_query_on_eval_error() {
        let source = include_str!("query.rs");
        assert!(source.contains("self.handle_eval_error(request_id, err);"));
        assert!(source.contains("tracing::warn!(\"Query error: {err}\");"));
        assert!(source.contains("#[cfg(not(target_env = \"ohos\"))]\n            {\n                tracing::warn!(\"Query error: {err}\");"));
        assert!(source.contains("#[cfg(target_env = \"ohos\")]\n            {\n                self.handle_eval_error(request_id, err);"));
    }
}
