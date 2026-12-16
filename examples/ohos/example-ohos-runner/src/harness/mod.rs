//! Minimal in-app test harness.
//!
//! Rust port of the Tauri OHOS `test-runner.ts` model: sequential execution,
//! `auto` / `side-effect` / `manual` categories, per-test timeout, incrementally
//! written results, and a summary JSON that the host pulls with `hdc file recv`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub mod hilog;
pub mod report;
pub mod timeout;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Auto,
    SideEffect,
    Manual,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Auto => "auto",
            Category::SideEffect => "side-effect",
            Category::Manual => "manual",
        }
    }
}

/// Result of a single test. Unimplemented capabilities must be `Skip`, never
/// a silent `Pass`.
#[derive(Debug)]
pub enum TestOutcome {
    Pass,
    Skip(String),
    Fail(String),
}

pub type TestFuture = Pin<Box<dyn Future<Output = TestOutcome>>>;

#[derive(Clone, Copy)]
pub struct TestCase {
    /// Stable id, e.g. `core.eval_roundtrip`.
    pub id: &'static str,
    /// Human readable name shown in the UI.
    pub name: &'static str,
    pub category: Category,
    pub timeout: Duration,
    pub run: fn() -> TestFuture,
    /// Reason recorded for `Manual` cases. Their `run` future is never polled,
    /// so the reason lives here instead of in the future.
    pub manual_reason: Option<&'static str>,
}

impl TestCase {
    /// Default per-test budget; large reads/writes can raise it per case.
    #[allow(dead_code)]
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    Skip,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::Skip => "skip",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct TestResult {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub status: Status,
    pub duration_ms: u64,
    pub error: Option<String>,
}

impl TestResult {
    fn new(case: &TestCase, outcome: TestOutcome, elapsed: Duration) -> Self {
        let (status, error) = match outcome {
            TestOutcome::Pass => (Status::Pass, None),
            TestOutcome::Skip(reason) => (Status::Skip, Some(reason)),
            TestOutcome::Fail(error) => (Status::Fail, Some(error)),
        };
        Self {
            id: case.id,
            name: case.name,
            category: case.category,
            status,
            duration_ms: elapsed.as_millis() as u64,
            error,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct TestSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub duration_ms: u64,
}

impl TestSummary {
    fn from_results(results: &[TestResult], elapsed: Duration) -> Self {
        let mut summary = TestSummary {
            total: results.len(),
            duration_ms: elapsed.as_millis() as u64,
            ..Default::default()
        };
        for result in results {
            match result.status {
                Status::Pass => summary.passed += 1,
                Status::Fail => summary.failed += 1,
                Status::Skip => summary.skipped += 1,
            }
        }
        summary
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct DeviceInfo {
    pub hap_module: Option<String>,
    pub sdk_api_version: Option<i32>,
    pub platform: &'static str,
}

static BASE_PATH: OnceLock<PathBuf> = OnceLock::new();
static DEVICE: OnceLock<DeviceInfo> = OnceLock::new();

pub fn set_base_path(path: impl Into<PathBuf>) {
    let _ = BASE_PATH.set(path.into());
}

pub fn device() -> &'static DeviceInfo {
    DEVICE.get_or_init(|| DeviceInfo {
        hap_module: None,
        sdk_api_version: None,
        platform: if cfg!(target_env = "ohos") {
            "ohos"
        } else {
            "desktop"
        },
    })
}

/// Report directory: `{base_path}/ohos-autotest`, or a temp dir when the
/// ability context was not available (host builds).
pub fn report_dir() -> PathBuf {
    BASE_PATH
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("example-ohos-runner"))
        .join("ohos-autotest")
}

#[cfg(target_env = "ohos")]
pub fn init_ability_context(app: &openharmony_ability::OpenHarmonyApp) {
    if let Some(base) = app.base_path() {
        set_base_path(base);
    }

    let _ = DEVICE.set(DeviceInfo {
        hap_module: app.hap_module_name(),
        sdk_api_version: Some(openharmony_ability::version::sdk_api_version()),
        platform: "ohos",
    });

    report::ensure_dir();
    hilog::info(&format!(
        "OHOS_AUTOTEST report_dir={}",
        report_dir().display()
    ));
}

/// Run the selected tests sequentially. Manual tests are not executed; they are
/// recorded as `Skip` so they stay visible in the report. `only` filters by
/// category (UI buttons); `filter` keeps only ids starting with the given
/// prefix (host `-Filter`, baked in via `DIOXUS_AUTOTEST_FILTER`).
pub async fn run(
    tests: &[TestCase],
    only: Option<Category>,
    filter: Option<&str>,
    mut on_progress: impl FnMut(TestResult),
) -> TestSummary {
    let writer = report::ReportWriter::start();
    hilog::info(&format!(
        "OHOS_AUTOTEST report_dir={}",
        writer.dir().display()
    ));

    let run_started = Instant::now();
    let mut results = Vec::new();

    for case in tests {
        if !is_selected(case, only, filter) {
            continue;
        }

        let started = Instant::now();
        let outcome = if let Some(outcome) = manual_skip_outcome(case) {
            outcome
        } else {
            match timeout::with_timeout(case.timeout, (case.run)()).await {
                Some(outcome) => outcome,
                None => TestOutcome::Fail(format!("timeout after {}ms", case.timeout.as_millis())),
            }
        };

        let result = TestResult::new(case, outcome, started.elapsed());
        log_result(&result);
        writer.append(&result);
        on_progress(result.clone());
        results.push(result);
    }

    let summary = TestSummary::from_results(&results, run_started.elapsed());
    writer.finish(&summary, &results);
    hilog::info(&format!(
        "TEST SUMMARY: total={} passed={} failed={} skipped={} duration={}ms",
        summary.total, summary.passed, summary.failed, summary.skipped, summary.duration_ms
    ));

    summary
}

/// Category/prefix selection used by `run`.
fn is_selected(case: &TestCase, only: Option<Category>, filter: Option<&str>) -> bool {
    if only.is_some_and(|category| category != case.category) {
        return false;
    }
    if filter.is_some_and(|prefix| !case.id.starts_with(prefix)) {
        return false;
    }
    true
}

/// `Manual` cases are never executed; they are reported as `Skip` with the
/// case's own reason so the report explains what a human must verify.
pub(crate) fn manual_skip_reason(case: &TestCase) -> String {
    case.manual_reason
        .unwrap_or("manual test: verify by hand")
        .to_string()
}

/// Returns the Skip outcome for manual cases, `None` for executed categories.
pub(crate) fn manual_skip_outcome(case: &TestCase) -> Option<TestOutcome> {
    (case.category == Category::Manual).then(|| TestOutcome::Skip(manual_skip_reason(case)))
}

fn log_result(result: &TestResult) {
    let status = match result.status {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::Skip => "skip",
    };
    let line = match &result.error {
        Some(error) => format!(
            "TEST {status}: {} ({}ms) {error}",
            result.id, result.duration_ms
        ),
        None => format!("TEST {status}: {} ({}ms)", result.id, result.duration_ms),
    };
    if result.status == Status::Fail {
        hilog::error(&line);
    } else {
        hilog::info(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(
        id: &'static str,
        category: Category,
        manual_reason: Option<&'static str>,
    ) -> TestCase {
        TestCase {
            id,
            name: id,
            category,
            timeout: Duration::from_secs(1),
            run: || Box::pin(async { TestOutcome::Pass }),
            manual_reason,
        }
    }

    #[test]
    fn manual_skip_uses_case_reason() {
        let case = case("menu.runtime", Category::Manual, Some("open the menu by hand"));
        assert_eq!(manual_skip_reason(&case), "open the menu by hand");
        assert!(matches!(
            manual_skip_outcome(&case),
            Some(TestOutcome::Skip(reason)) if reason == "open the menu by hand"
        ));
    }

    #[test]
    fn manual_skip_falls_back_to_default_reason() {
        let case = case("tray.statusbar", Category::Manual, None);
        assert_eq!(manual_skip_reason(&case), "manual test: verify by hand");
    }

    #[test]
    fn executed_categories_never_skip() {
        for category in [Category::Auto, Category::SideEffect] {
            assert!(manual_skip_outcome(&case("core.eval", category, None)).is_none());
        }
    }

    #[test]
    fn selection_filters_by_category_and_prefix() {
        let window = case("window.title", Category::SideEffect, None);
        let core = case("core.eval_roundtrip", Category::Auto, None);

        assert!(is_selected(&window, None, None));
        assert!(is_selected(&window, Some(Category::SideEffect), None));
        assert!(!is_selected(&window, Some(Category::Auto), None));
        assert!(is_selected(&window, None, Some("window.")));
        assert!(!is_selected(&window, None, Some("core.")));
        assert!(is_selected(&core, None, Some("core.")));
    }

    #[test]
    fn summary_counts_each_status() {
        let pass = TestResult::new(
            &case("a", Category::Auto, None),
            TestOutcome::Pass,
            Duration::from_millis(3),
        );
        let fail = TestResult::new(
            &case("b", Category::Auto, None),
            TestOutcome::Fail("boom".into()),
            Duration::from_millis(4),
        );
        let skip = TestResult::new(
            &case("c", Category::Manual, Some("by hand")),
            TestOutcome::Skip("by hand".into()),
            Duration::from_millis(5),
        );

        let summary = TestSummary::from_results(&[pass, fail, skip], Duration::from_millis(12));
        assert_eq!(
            summary,
            TestSummary {
                total: 3,
                passed: 1,
                failed: 1,
                skipped: 1,
                duration_ms: 12,
            }
        );
    }
}
