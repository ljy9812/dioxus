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

/// Reads the numeric click state from the TestsPage click target.
#[cfg(target_env = "ohos")]
async fn read_click_state() -> Result<Option<u32>, String> {
    let script = r#"return document.getElementById('runner-click-state')?.textContent ?? null;"#;
    match document::eval(script).join::<serde_json::Value>().await {
        Ok(value) => Ok(value
            .as_str()
            .and_then(|text| text.trim().parse::<u32>().ok())),
        Err(error) => Err(format!("eval error reading click state: {error}")),
    }
}

/// DOM click round trip: reads `#runner-click-state`, triggers a real DOM
/// click on `#runner-click-target` through `document::eval`, then polls until
/// the state text changes (50ms × 100 = 5s inside a 10s total timeout).
#[cfg(target_env = "ohos")]
pub fn click_roundtrip() -> TestFuture {
    Box::pin(async {
        let outcome = timeout::with_timeout(Duration::from_secs(10), async {
            let initial = match read_click_state().await {
                Ok(Some(value)) => value,
                Ok(None) => return TestOutcome::Fail("click state missing/invalid".to_string()),
                Err(error) => return TestOutcome::Fail(error),
            };

            let click_script = r#"
                const target = document.getElementById('runner-click-target');
                if (!target) { return false; }
                target.click();
                return true;
            "#;
            match document::eval(click_script)
                .join::<serde_json::Value>()
                .await
            {
                Ok(value) if value.as_bool() == Some(true) => {}
                Ok(_) => return TestOutcome::Fail("click target missing".to_string()),
                Err(error) => {
                    return TestOutcome::Fail(format!("eval error clicking target: {error}"))
                }
            }

            for _ in 0..100 {
                futures_timer::Delay::new(Duration::from_millis(50)).await;
                match read_click_state().await {
                    Ok(Some(value)) if value != initial => return TestOutcome::Pass,
                    Ok(_) => {}
                    Err(error) => return TestOutcome::Fail(error),
                }
            }

            TestOutcome::Fail(format!("click state did not change from {initial}"))
        })
        .await;

        match outcome {
            Some(outcome) => outcome,
            None => TestOutcome::Fail("click roundtrip did not return within 10s".to_string()),
        }
    })
}

#[cfg(not(target_env = "ohos"))]
pub fn click_roundtrip() -> TestFuture {
    Box::pin(async { TestOutcome::Skip("ohos only".to_string()) })
}
