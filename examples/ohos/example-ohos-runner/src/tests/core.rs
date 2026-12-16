use std::time::Duration;

use dioxus::prelude::*;

use crate::harness::{timeout, TestFuture, TestOutcome};

/// Full round trip: Rust -> wry `evaluate_script` -> ArkWeb -> IPC return -> Rust.
pub fn eval_roundtrip() -> TestFuture {
    Box::pin(async {
        let script = r#"return {
            sum: 1 + 1,
            readyState: document.readyState,
            hasIpc: typeof window.ipc !== "undefined" && typeof window.ipc.postMessage === "function"
        };"#;

        match timeout::with_timeout(
            Duration::from_secs(10),
            document::eval(script).join::<serde_json::Value>(),
        )
        .await
        {
            Some(Ok(value)) => {
                if value["sum"] == 2 && value["hasIpc"] == true {
                    TestOutcome::Pass
                } else {
                    TestOutcome::Fail(format!("unexpected eval result: {value}"))
                }
            }
            Some(Err(error)) => TestOutcome::Fail(format!("eval error: {error}")),
            None => TestOutcome::Fail("eval did not return within 10s".to_string()),
        }
    })
}

/// Writing and reading back `document.title` proves the script channel works
/// for state, not just a constant expression.
pub fn document_title() -> TestFuture {
    Box::pin(async {
        const MARKER: &str = "example-ohos-runner-title";
        let script = format!(
            r#"document.title = "{MARKER}"; return {{
                title: document.title,
                href: location.href
            }};"#
        );

        match timeout::with_timeout(
            Duration::from_secs(10),
            document::eval(&script).join::<serde_json::Value>(),
        )
        .await
        {
            Some(Ok(value)) => {
                if value["title"].as_str() == Some(MARKER) {
                    TestOutcome::Pass
                } else {
                    TestOutcome::Fail(format!("title mismatch: {value}"))
                }
            }
            Some(Err(error)) => TestOutcome::Fail(format!("eval error: {error}")),
            None => TestOutcome::Fail("eval did not return within 10s".to_string()),
        }
    })
}
