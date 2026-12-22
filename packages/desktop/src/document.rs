use crate::{query::Query, DesktopContext, WeakDesktopContext};
use dioxus_core::queue_effect;
use dioxus_document::{
    create_element_in_head, Document, Eval, EvalError, Evaluator, LinkProps, MetaProps,
    ScriptProps, StyleProps,
};
use std::cell::RefCell;
use std::rc::Rc;

use generational_box::{AnyStorage, GenerationalBox, Owner, UnsyncStorage};

/// Code for the Dioxus channel used to communicate between the dioxus and javascript code
pub const NATIVE_EVAL_JS: &str = include_str!("./js/native_eval.js");

/// Represents the desktop-target's provider of evaluators.
#[derive(Clone)]
pub struct DesktopDocument {
    pub(crate) desktop_ctx: WeakDesktopContext,
    failed_evaluators: Rc<RefCell<Vec<Owner>>>,
}

impl DesktopDocument {
    pub fn new(desktop_ctx: DesktopContext) -> Self {
        let desktop_ctx = std::rc::Rc::downgrade(&desktop_ctx);
        Self {
            desktop_ctx,
            failed_evaluators: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

impl Document for DesktopDocument {
    fn eval(&self, js: String) -> Eval {
        let Some(desktop_context) = self.desktop_ctx.upgrade() else {
            tracing::warn!("document context dropped before eval");
            let (evaluator, owner) = DesktopEvaluator::failed_boxed("window closed");
            self.failed_evaluators.borrow_mut().push(owner);
            return Eval::new(evaluator);
        };
        Eval::new(DesktopEvaluator::create(desktop_context, js))
    }

    /// Sets the window title, logging a warning when the platform rejects it.
    ///
    /// On OHOS the title update goes through `window_ops::set_title`, which
    /// rejects undecorated windows; the rejection is logged as a warning
    /// instead of being silently ignored.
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
    pub fn failed(reason: impl Into<String>) -> Self {
        Self {
            state: EvaluatorState::Failed(reason.into()),
        }
    }

    /// Creates an owned boxed evaluator that always reports a communication failure.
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
            EvaluatorState::Failed(reason) => {
                std::task::Poll::Ready(Err(EvalError::Communication(reason.clone())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
