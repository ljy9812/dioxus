use std::time::Duration;

use crate::harness::{manual_skip_outcome, Category, TestCase, TestFuture, TestOutcome};

/// The manual skip contract: a `Manual` case is never executed and is reported
/// as `Skip` carrying the case's own reason, so the report says what a human
/// must verify. An executed category must never take the skip path.
pub fn manual_reason() -> TestFuture {
    Box::pin(async {
        const REASON: &str = "custom manual reason: check the menu by hand";

        let manual = TestCase {
            id: "harness.__probe_manual",
            name: "manual skip probe",
            category: Category::Manual,
            timeout: Duration::from_secs(1),
            run: || {
                Box::pin(async {
                    TestOutcome::Fail("manual case must not be executed".to_string())
                })
            },
            manual_reason: Some(REASON),
        };
        let auto = TestCase {
            id: "harness.__probe_auto",
            name: "auto probe",
            category: Category::Auto,
            timeout: Duration::from_secs(1),
            run: || Box::pin(async { TestOutcome::Pass }),
            manual_reason: None,
        };

        match (manual_skip_outcome(&manual), manual_skip_outcome(&auto)) {
            (Some(TestOutcome::Skip(reason)), None) if reason == REASON => TestOutcome::Pass,
            (Some(TestOutcome::Skip(reason)), None) => {
                TestOutcome::Fail(format!("manual reason mismatch: {reason:?}"))
            }
            _ => TestOutcome::Fail("manual skip contract violated".to_string()),
        }
    })
}
