use crate::{query::Query, DesktopContext, WeakDesktopContext};
use dioxus_core::queue_effect;
use dioxus_document::{
    create_element_in_head, Document, Eval, EvalError, Evaluator, LinkProps, MetaProps,
    ScriptProps, StyleProps,
};
#[cfg(any(target_env = "ohos", test))]
use std::cell::RefCell;
#[cfg(any(target_env = "ohos", test))]
use std::rc::Rc;

#[cfg(any(target_env = "ohos", test))]
use generational_box::Owner;
use generational_box::{AnyStorage, GenerationalBox, UnsyncStorage};

/// Code for the Dioxus channel used to communicate between the dioxus and javascript code
pub const NATIVE_EVAL_JS: &str = include_str!("./js/native_eval.js");

/// Represents the desktop-target's provider of evaluators.
#[derive(Clone)]
pub struct DesktopDocument {
    pub(crate) desktop_ctx: WeakDesktopContext,
    #[cfg(any(target_env = "ohos", test))]
    failed_evaluators: Rc<RefCell<Vec<Owner>>>,
}

impl DesktopDocument {
    pub fn new(desktop_ctx: DesktopContext) -> Self {
        let desktop_ctx = std::rc::Rc::downgrade(&desktop_ctx);
        Self {
            desktop_ctx,
            #[cfg(any(target_env = "ohos", test))]
            failed_evaluators: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

impl Document for DesktopDocument {
    fn eval(&self, js: String) -> Eval {
        #[cfg(not(target_env = "ohos"))]
        {
            Eval::new(DesktopEvaluator::create(
                self.desktop_ctx
                    .upgrade()
                    .expect("Window to exist when document is alive"),
                js,
            ))
        }
        #[cfg(target_env = "ohos")]
        {
            let Some(desktop_context) = self.desktop_ctx.upgrade() else {
                tracing::warn!("document context dropped before eval");
                let (evaluator, owner) = DesktopEvaluator::failed_boxed("window closed");
                self.failed_evaluators.borrow_mut().push(owner);
                return Eval::new(evaluator);
            };
            Eval::new(DesktopEvaluator::create(desktop_context, js))
        }
    }

    /// Sets the window title, logging a warning when the platform rejects it.
    ///
    /// On OHOS the title update goes through `window_ops::set_title`, which
    /// checks `title_support` and rejects undecorated windows; the rejection is
    /// logged as a warning (`"failed to set window title: {error}"`) instead of
    /// panicking or being silently ignored. Undecorated windows have no title
    /// bar to display, which is a platform limitation rather than an error the
    /// caller can handle.
    fn set_title(&self, title: String) {
        if let Some(ctx) = self.desktop_ctx.upgrade() {
            #[cfg(target_env = "ohos")]
            {
                if let Err(error) = crate::window_ops::set_title(&ctx.window, &title) {
                    tracing::warn!("failed to set window title: {error}");
                }
            }
            #[cfg(not(target_env = "ohos"))]
            {
                ctx.set_title(&title);
            }
        }
    }

    /// Create a new meta tag in the head
    fn create_meta(&self, props: MetaProps) {
        let myself = self.clone();
        queue_effect(move || {
            myself.eval(create_element_in_head("meta", &props.attributes(), None));
        });
    }

    /// Create a new script tag in the head
    fn create_script(&self, props: ScriptProps) {
        let myself = self.clone();
        queue_effect(move || {
            myself.eval(create_element_in_head(
                "script",
                &props.attributes(),
                props.script_contents().ok(),
            ));
        });
    }

    /// Create a new style tag in the head
    fn create_style(&self, props: StyleProps) {
        let myself = self.clone();
        queue_effect(move || {
            myself.eval(create_element_in_head(
                "style",
                &props.attributes(),
                props.style_contents().ok(),
            ));
        });
    }

    /// Create a new link tag in the head
    fn create_link(&self, props: LinkProps) {
        let myself = self.clone();
        queue_effect(move || {
            myself.eval(create_element_in_head("link", &props.attributes(), None));
        });
    }
}

/// Represents a desktop-target's JavaScript evaluator.
pub(crate) struct DesktopEvaluator {
    state: EvaluatorState,
}

enum EvaluatorState {
    Live(Query<serde_json::Value>),
    #[cfg(any(target_env = "ohos", test))]
    Failed(String),
}

impl DesktopEvaluator {
    /// Creates a new evaluator for desktop-based targets.
    pub fn create(desktop_ctx: DesktopContext, js: String) -> GenerationalBox<Box<dyn Evaluator>> {
        let query = desktop_ctx.query.new_query(&js, desktop_ctx.clone());

        // We create a generational box that is owned by the query slot so that when we drop the query slot, the generational box is also dropped.
        let owner = UnsyncStorage::owner();
        let query_id = query.id;
        let query = owner.insert(Box::new(DesktopEvaluator {
            state: EvaluatorState::Live(query),
        }) as Box<dyn Evaluator>);
        desktop_ctx.query.active_requests.slab.borrow_mut()[query_id].owner = Some(owner);

        query
    }

    /// Creates an evaluator that always reports a communication failure.
    #[cfg(any(target_env = "ohos", test))]
    pub fn failed(reason: impl Into<String>) -> Self {
        Self {
            state: EvaluatorState::Failed(reason.into()),
        }
    }

    /// Creates an owned boxed evaluator that always reports a communication failure.
    #[cfg(target_env = "ohos")]
    pub fn failed_boxed(reason: impl Into<String>) -> (GenerationalBox<Box<dyn Evaluator>>, Owner) {
        let owner = UnsyncStorage::owner();
        let boxed = owner.insert(Box::new(Self::failed(reason)) as Box<dyn Evaluator>);
        (boxed, owner)
    }
}

impl Evaluator for DesktopEvaluator {
    fn poll_join(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<serde_json::Value, EvalError>> {
        match &mut self.state {
            EvaluatorState::Live(query) => query
                .poll_result(cx)
                .map_err(|e| EvalError::Communication(e.to_string())),
            #[cfg(any(target_env = "ohos", test))]
            EvaluatorState::Failed(reason) => {
                std::task::Poll::Ready(Err(EvalError::Communication(reason.clone())))
            }
        }
    }

    /// Sends a message to the evaluated JavaScript.
    fn send(&self, data: serde_json::Value) -> Result<(), EvalError> {
        match &self.state {
            EvaluatorState::Live(query) => {
                if let Err(e) = query.send(data) {
                    return Err(EvalError::Communication(e.to_string()));
                }
                Ok(())
            }
            #[cfg(any(target_env = "ohos", test))]
            EvaluatorState::Failed(reason) => Err(EvalError::Communication(reason.clone())),
        }
    }

    /// Gets an UnboundedReceiver to receive messages from the evaluated JavaScript.
    fn poll_recv(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<serde_json::Value, EvalError>> {
        match &mut self.state {
            EvaluatorState::Live(query) => query
                .poll_recv(cx)
                .map_err(|e| EvalError::Communication(e.to_string())),
            #[cfg(any(target_env = "ohos", test))]
            EvaluatorState::Failed(reason) => {
                std::task::Poll::Ready(Err(EvalError::Communication(reason.clone())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_env = "ohos")]
    use futures_util::FutureExt;

    /// UT for the failed evaluator state and dropped document context.
    /// # Brief: failed evaluators report communication errors and eval without a context returns a failed evaluator.
    #[test]
    fn ut_eval_failed_evaluator_returns_err() {
        let mut evaluator = DesktopEvaluator::failed("window closed");
        let waker = futures_util::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);

        match evaluator.poll_join(&mut cx) {
            std::task::Poll::Ready(Err(EvalError::Communication(reason))) => {
                assert!(
                    reason.contains("window closed"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected communication error, got {other:?}"),
        }
        match evaluator.poll_recv(&mut cx) {
            std::task::Poll::Ready(Err(EvalError::Communication(reason))) => {
                assert!(
                    reason.contains("window closed"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected communication error, got {other:?}"),
        }
        match evaluator.send(serde_json::json!(1)) {
            Err(EvalError::Communication(reason)) => {
                assert!(
                    reason.contains("window closed"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected communication error, got {other:?}"),
        }

        let document = DesktopDocument {
            desktop_ctx: std::rc::Weak::new(),
            failed_evaluators: Default::default(),
        };
        #[cfg(target_env = "ohos")]
        {
            let result = document
                .eval("1".into())
                .join::<serde_json::Value>()
                .now_or_never()
                .expect("failed eval should resolve immediately");
            match result {
                Err(EvalError::Communication(reason)) => {
                    assert!(
                        reason.contains("window closed"),
                        "unexpected reason: {reason}"
                    );
                }
                other => panic!("expected communication error, got {other:?}"),
            }
        }
        #[cfg(not(target_env = "ohos"))]
        {
            let _ = document;
            assert!(document.failed_evaluators.borrow().is_empty());
        }
    }

    /// UT for upstream `eval` panic behavior on non-OHOS when the context is dropped.
    #[cfg(not(target_env = "ohos"))]
    #[test]
    #[should_panic(expected = "Window to exist when document is alive")]
    fn ut_dropped_document_eval_panics_like_upstream() {
        let document = DesktopDocument {
            desktop_ctx: std::rc::Weak::new(),
            failed_evaluators: Default::default(),
        };
        let _ = document.eval("1".into());
    }

    /// Source assertion for `set_title` warn behavior and documentation.
    /// # Brief: OHOS uses `window_ops::set_title`, logs a warning on rejection, and
    /// the docs describe the undecorated `title_support` platform limit.
    #[test]
    fn ut_document_set_title_warn_doc_matches_impl() {
        let production = include_str!("document.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(production.contains("crate::window_ops::set_title"));
        assert!(production.contains("tracing::warn!(\"failed to set window title: {error}\")"));

        let start = production
            .find("fn set_title(&self, title: String)")
            .unwrap();
        let doc_start = production.find("/// Sets the window title").unwrap();
        let doc = &production[doc_start..start];
        assert!(doc.contains("title_support"), "doc: {doc}");
        assert!(doc.contains("undecorated"), "doc: {doc}");

        let end = production[start..].find("fn create_meta").unwrap() + start;
        let body = &production[start..end];
        assert!(!body.contains("panic!"));
        assert!(!body.contains(".unwrap()"));
    }
}
