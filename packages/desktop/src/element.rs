use std::rc::Rc;

use dioxus_core::ElementId;
use dioxus_html::{
    geometry::{PixelsRect, PixelsSize, PixelsVector2D},
    MountedResult, RenderedElementBacking,
};

use crate::{desktop_context::DesktopContext, query::QueryEngine, WeakDesktopContext};

#[derive(Clone)]
/// A mounted element passed to onmounted events
pub struct DesktopElement {
    id: ElementId,
    webview: WeakDesktopContext,
    query: QueryEngine,
}

impl DesktopElement {
    pub(crate) fn new(id: ElementId, webview: DesktopContext, query: QueryEngine) -> Self {
        let webview = Rc::downgrade(&webview);
        Self { id, webview, query }
    }
}

macro_rules! scripted_getter {
    ($meth_name:ident, $script:literal, $output_type:path) => {
        fn $meth_name(
            &self,
        ) -> std::pin::Pin<
            Box<dyn futures_util::Future<Output = dioxus_html::MountedResult<$output_type>>>,
        > {
            #[cfg(not(target_env = "ohos"))]
            let webview = self
                .webview
                .upgrade()
                .expect("Webview should be alive if the element is being queried");
            #[cfg(target_env = "ohos")]
            let webview = match self.webview.upgrade() {
                Some(webview) => webview,
                None => return ready_query_error(DesktopQueryError::Closed),
            };
            let script = format!($script, id = self.id.0);
            let fut = self
                .query
                .new_query::<Option<$output_type>>(&script, webview)
                .resolve();
            Box::pin(async move {
                match fut.await {
                    Ok(Some(res)) => Ok(res),
                    Ok(None) => MountedResult::Err(dioxus_html::MountedError::OperationFailed(
                        Box::new(DesktopQueryError::FailedToQuery),
                    )),
                    Err(err) => MountedResult::Err(dioxus_html::MountedError::OperationFailed(
                        Box::new(err),
                    )),
                }
            })
        }
    };
}

impl RenderedElementBacking for DesktopElement {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    scripted_getter!(
        get_scroll_offset,
        "return [window.interpreter.getScrollLeft({id}), window.interpreter.getScrollTop({id})]",
        PixelsVector2D
    );

    scripted_getter!(
        get_scroll_size,
        "return [window.interpreter.getScrollWidth({id}), window.interpreter.getScrollHeight({id})]",
        PixelsSize
    );

    scripted_getter!(
        get_client_rect,
        "return window.interpreter.getClientRect({id});",
        PixelsRect
    );

    fn scroll_to(
        &self,
        options: dioxus_html::ScrollToOptions,
    ) -> std::pin::Pin<Box<dyn futures_util::Future<Output = dioxus_html::MountedResult<()>>>> {
        #[cfg(not(target_env = "ohos"))]
        let webview = self
            .webview
            .upgrade()
            .expect("Webview should be alive if the element is being queried");
        #[cfg(target_env = "ohos")]
        let webview = match self.webview.upgrade() {
            Some(webview) => webview,
            None => return ready_query_error(DesktopQueryError::Closed),
        };
        #[cfg(not(target_env = "ohos"))]
        let options = serde_json::to_string(&options).expect("Failed to serialize ScrollToOptions");
        #[cfg(target_env = "ohos")]
        let options = match serde_json::to_string(&options) {
            Ok(options) => options,
            Err(err) => return ready_query_error(DesktopQueryError::Serialize(err.to_string())),
        };
        let script = format!(
            "return window.interpreter.scrollTo({}, {});",
            self.id.0, options
        );
        let fut = self.query.new_query::<bool>(&script, webview).resolve();
        Box::pin(async move {
            match fut.await {
                Ok(true) => Ok(()),
                Ok(false) => MountedResult::Err(dioxus_html::MountedError::OperationFailed(
                    Box::new(DesktopQueryError::FailedToQuery),
                )),
                Err(err) => {
                    MountedResult::Err(dioxus_html::MountedError::OperationFailed(Box::new(err)))
                }
            }
        })
    }

    fn scroll(
        &self,
        coordinates: PixelsVector2D,
        behavior: dioxus_html::ScrollBehavior,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = MountedResult<()>>>> {
        #[cfg(not(target_env = "ohos"))]
        let webview = self
            .webview
            .upgrade()
            .expect("Webview should be alive if the element is being queried");
        #[cfg(target_env = "ohos")]
        let webview = match self.webview.upgrade() {
            Some(webview) => webview,
            None => return ready_query_error(DesktopQueryError::Closed),
        };
        #[cfg(not(target_env = "ohos"))]
        let behavior =
            serde_json::to_string(&behavior).expect("Failed to serialize ScrollBehavior");
        #[cfg(target_env = "ohos")]
        let behavior = match serde_json::to_string(&behavior) {
            Ok(behavior) => behavior,
            Err(err) => return ready_query_error(DesktopQueryError::Serialize(err.to_string())),
        };
        let script = format!(
            "return window.interpreter.scroll({}, {}, {}, {});",
            self.id.0, coordinates.x, coordinates.y, behavior
        );
        let fut = self.query.new_query::<bool>(&script, webview).resolve();
        Box::pin(async move {
            match fut.await {
                Ok(true) => Ok(()),
                Ok(false) => MountedResult::Err(dioxus_html::MountedError::OperationFailed(
                    Box::new(DesktopQueryError::FailedToQuery),
                )),
                Err(err) => {
                    MountedResult::Err(dioxus_html::MountedError::OperationFailed(Box::new(err)))
                }
            }
        })
    }

    fn set_focus(
        &self,
        focus: bool,
    ) -> std::pin::Pin<Box<dyn futures_util::Future<Output = dioxus_html::MountedResult<()>>>> {
        #[cfg(not(target_env = "ohos"))]
        let webview = self
            .webview
            .upgrade()
            .expect("Webview should be alive if the element is being queried");
        #[cfg(target_env = "ohos")]
        let webview = match self.webview.upgrade() {
            Some(webview) => webview,
            None => return ready_query_error(DesktopQueryError::Closed),
        };
        let script = format!(
            "return window.interpreter.setFocus({}, {});",
            self.id.0, focus
        );
        let fut = self.query.new_query::<bool>(&script, webview).resolve();

        Box::pin(async move {
            match fut.await {
                Ok(true) => Ok(()),
                Ok(false) => MountedResult::Err(dioxus_html::MountedError::OperationFailed(
                    Box::new(DesktopQueryError::FailedToQuery),
                )),
                Err(err) => {
                    MountedResult::Err(dioxus_html::MountedError::OperationFailed(Box::new(err)))
                }
            }
        })
    }
}

/// Builds an immediately resolved query future carrying `err`.
#[cfg(target_env = "ohos")]
fn ready_query_error<T: 'static>(
    err: DesktopQueryError,
) -> std::pin::Pin<Box<dyn futures_util::Future<Output = MountedResult<T>>>> {
    Box::pin(std::future::ready(Err(
        dioxus_html::MountedError::OperationFailed(Box::new(err)),
    )))
}

#[derive(Debug)]
enum DesktopQueryError {
    #[cfg(target_env = "ohos")]
    Closed,
    #[cfg(any(target_env = "ohos", test))]
    Serialize(String),
    FailedToQuery,
}

impl std::fmt::Display for DesktopQueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(target_env = "ohos")]
            DesktopQueryError::Closed => write!(f, "Window is no longer available"),
            #[cfg(any(target_env = "ohos", test))]
            DesktopQueryError::Serialize(reason) => {
                write!(f, "Failed to serialize query result: {reason}")
            }
            DesktopQueryError::FailedToQuery => write!(f, "Failed to query the element"),
        }
    }
}

impl std::error::Error for DesktopQueryError {}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_env = "ohos")]
    use futures_util::FutureExt;

    #[cfg(target_env = "ohos")]
    fn assert_closed<T>(result: Option<MountedResult<T>>) {
        match result.expect("closed context query should resolve immediately") {
            Err(dioxus_html::MountedError::OperationFailed(inner)) => {
                assert!(
                    inner.to_string().contains("no longer available"),
                    "unexpected error: {inner}"
                );
            }
            Err(other) => panic!("unexpected mounted error: {other:?}"),
            Ok(_) => panic!("closed context query should fail"),
        }
    }

    /// UT for `DesktopElement` queries with a dropped webview context.
    /// # Brief: every query method resolves to an operation failure instead of panicking.
    #[cfg(target_env = "ohos")]
    #[test]
    fn ut_closed_context_queries_return_err() {
        let element = DesktopElement {
            id: ElementId(0),
            webview: std::rc::Weak::new(),
            query: QueryEngine::default(),
        };

        assert_closed(element.get_scroll_offset().now_or_never());
        assert_closed(element.get_scroll_size().now_or_never());
        assert_closed(element.get_client_rect().now_or_never());
        assert_closed(
            element
                .scroll_to(dioxus_html::ScrollToOptions::default())
                .now_or_never(),
        );
        assert_closed(
            element
                .scroll(
                    PixelsVector2D::new(0.0, 0.0),
                    dioxus_html::ScrollBehavior::Smooth,
                )
                .now_or_never(),
        );
        assert_closed(element.set_focus(true).now_or_never());
    }

    /// UT for upstream panic behavior on non-OHOS with a dropped webview context.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    #[should_panic(expected = "Webview should be alive if the element is being queried")]
    fn ut_closed_context_query_panics_like_upstream() {
        let element = DesktopElement {
            id: ElementId(0),
            webview: std::rc::Weak::new(),
            query: QueryEngine::default(),
        };
        drop(element.get_scroll_offset());
    }

    /// UT for the serialization error variant of `DesktopQueryError`.
    /// # Brief: serialization failures render a descriptive message.
    #[test]
    fn ut_serialize_error_maps_to_operation_failed() {
        let message = DesktopQueryError::Serialize("x".into()).to_string();
        assert!(
            message.contains("Failed to serialize"),
            "unexpected message: {message}"
        );
    }
}
