//! Minimal in-app test harness.
//!
//! Rust port of the Tauri OHOS `test-runner.ts` model: sequential execution,
//! `auto` / `side-effect` / `manual` categories, per-test timeout, incrementally
//! written results, and a summary JSON that the host pulls with `hdc file recv`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::RwLock;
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
    #[cfg(test)]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct DeviceInfo {
    pub hap_module: Option<String>,
    pub sdk_api_version: Option<i32>,
    pub platform: &'static str,
}

/// Latest base path and device info. Writes replace earlier values so the same
/// process can be re-initialized (for example by a refreshed ability context
/// or by tests).
static BASE_PATH: RwLock<Option<PathBuf>> = RwLock::new(None);
static DEVICE: RwLock<Option<DeviceInfo>> = RwLock::new(None);

pub fn set_base_path(path: impl Into<PathBuf>) {
    let mut guard = BASE_PATH
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(path.into());
}

/// Latest base path, or `None` when the ability context has not provided one.
pub fn base_path() -> Option<PathBuf> {
    BASE_PATH
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn default_device() -> DeviceInfo {
    DeviceInfo {
        hap_module: None,
        sdk_api_version: None,
        platform: if cfg!(target_env = "ohos") {
            "ohos"
        } else {
            "desktop"
        },
    }
}

/// Latest device info; the default is stored on first read.
pub fn device() -> DeviceInfo {
    {
        let guard = DEVICE
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(device) = guard.as_ref() {
            return device.clone();
        }
    }
    let mut guard = DEVICE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get_or_insert_with(default_device).clone()
}

#[cfg(any(target_env = "ohos", test))]
pub(crate) fn set_device(info: DeviceInfo) {
    let mut guard = DEVICE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(info);
}

/// Report directory: `{base_path}/ohos-autotest`, or a temp dir when the
/// ability context was not available (host builds).
pub fn report_dir() -> PathBuf {
    base_path()
        .unwrap_or_else(|| std::env::temp_dir().join("example-ohos-runner"))
        .join("ohos-autotest")
}

#[cfg(target_env = "ohos")]
pub fn init_ability_context(app: &openharmony_ability::OpenHarmonyApp) {
    if let Some(base) = app.base_path() {
        set_base_path(base);
    }

    set_device(DeviceInfo {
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

    /// Serializes tests that mutate the process-global base path or device.
    static GLOBAL_STATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn case(id: &'static str, category: Category, manual_reason: Option<&'static str>) -> TestCase {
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
        let case = case(
            "menu.runtime",
            Category::Manual,
            Some("open the menu by hand"),
        );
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

    #[test]
    fn category_and_status_labels() {
        assert_eq!(Category::Auto.label(), "auto");
        assert_eq!(Category::SideEffect.label(), "side-effect");
        assert_eq!(Category::Manual.label(), "manual");
        assert_eq!(Status::Pass.label(), "pass");
        assert_eq!(Status::Fail.label(), "fail");
        assert_eq!(Status::Skip.label(), "skip");
    }

    fn pending_forever() -> TestFuture {
        Box::pin(std::future::poll_fn(|_| {
            std::task::Poll::<TestOutcome>::Pending
        }))
    }

    fn case_with(
        id: &'static str,
        category: Category,
        timeout: Duration,
        run: fn() -> TestFuture,
    ) -> TestCase {
        TestCase {
            id,
            name: id,
            category,
            timeout,
            run,
            manual_reason: None,
        }
    }

    /// End-to-end: selection, timeouts, manual skips, progress callbacks and
    /// both report files, plus the writer's failure branches once the report
    /// directory disappears mid-run.
    #[test]
    fn run_executes_cases_and_writes_reports() {
        let _guard = GLOBAL_STATE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let base =
            std::env::temp_dir().join(format!("example-ohos-runner-tests-{}", std::process::id()));
        set_base_path(&base);
        let dir = base.join("ohos-autotest");
        let _ = std::fs::remove_dir_all(&base);

        let cases = [
            case_with("auto.pass", Category::Auto, Duration::from_secs(1), || {
                Box::pin(async { TestOutcome::Pass })
            }),
            case_with("auto.fail", Category::Auto, Duration::from_secs(1), || {
                Box::pin(async { TestOutcome::Fail("boom".into()) })
            }),
            case_with(
                "auto.slow",
                Category::Auto,
                Duration::from_millis(10),
                pending_forever,
            ),
            TestCase {
                manual_reason: Some("by hand"),
                ..case_with(
                    "manual.case",
                    Category::Manual,
                    Duration::from_secs(1),
                    || Box::pin(async { panic!("manual cases must not be polled") }),
                )
            },
            case_with("other.skip", Category::Auto, Duration::from_secs(1), || {
                Box::pin(async { TestOutcome::Pass })
            }),
        ];

        let mut progressed = Vec::new();
        let summary = timeout::block_on(run(&cases, None, None, |result| progressed.push(result)));

        assert_eq!(
            summary,
            TestSummary {
                total: 5,
                passed: 2,
                failed: 2,
                skipped: 1,
                duration_ms: summary.duration_ms,
            }
        );
        assert_eq!(progressed.len(), 5);
        assert_eq!(report_dir(), dir);

        // One NDJSON line per selected case; each is a standalone JSON object.
        let ndjson = std::fs::read_to_string(dir.join("test-report.ndjson")).unwrap();
        let lines: Vec<&str> = ndjson.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines
            .iter()
            .all(|line| serde_json::from_str::<serde_json::Value>(line).is_ok()));

        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("test-report.json")).unwrap())
                .unwrap();
        assert_eq!(doc["total"], 5);
        assert_eq!(doc["failed"], 2);
        assert_eq!(doc["device"]["platform"], "desktop");
        assert!(doc["timestamp_unix"].as_u64().unwrap() > 0);

        // Manual-only run: never polled, one skip with the case reason. The
        // NDJSON is truncated per run, the summary JSON overwritten.
        let mut manual = Vec::new();
        let summary = timeout::block_on(run(&cases, Some(Category::Manual), None, |result| {
            manual.push(result)
        }));
        assert_eq!(summary.total, 1);
        assert_eq!(summary.skipped, 1);
        assert_eq!(manual[0].id, "manual.case");
        assert_eq!(manual[0].error.as_deref(), Some("by hand"));

        // Timeout path.
        let mut slow = Vec::new();
        let summary = timeout::block_on(run(&cases, None, Some("auto.slow"), |result| {
            slow.push(result)
        }));
        assert_eq!(summary.failed, 1);
        assert!(slow[0]
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("timeout after")));
        let ndjson = std::fs::read_to_string(dir.join("test-report.ndjson")).unwrap();
        assert_eq!(ndjson.lines().count(), 1);

        // Failure branches: delete the directory between start() and the
        // appends; every write must warn instead of panicking.
        let writer = report::ReportWriter::start();
        std::fs::remove_dir_all(writer.dir()).unwrap();
        let result = TestResult::new(
            &case("io.fail", Category::Auto, None),
            TestOutcome::Pass,
            Duration::ZERO,
        );
        writer.append(&result);
        writer.finish(&summary, &[result]);

        let _ = std::fs::remove_dir_all(&base);
    }

    /// UT for base path and device refresh semantics.
    /// # Brief: setting the base path or device info again replaces the previous value in-process.
    #[test]
    fn ut_base_path_and_device_refresh() {
        let _guard = GLOBAL_STATE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous_device = device();
        let previous_base = base_path();

        struct GlobalStateRestore {
            base: Option<std::path::PathBuf>,
            device: DeviceInfo,
        }
        impl Drop for GlobalStateRestore {
            fn drop(&mut self) {
                set_device(self.device.clone());
                match &self.base {
                    Some(path) => set_base_path(path.clone()),
                    None => {
                        *BASE_PATH
                            .write()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                    }
                }
            }
        }
        let _restore = GlobalStateRestore {
            base: previous_base,
            device: previous_device,
        };

        let first = std::env::temp_dir().join(format!("runner-refresh-a-{}", std::process::id()));
        let second = std::env::temp_dir().join(format!("runner-refresh-b-{}", std::process::id()));
        set_base_path(&first);
        assert_eq!(base_path(), Some(first.clone()));
        assert_eq!(report_dir(), first.join("ohos-autotest"));
        set_base_path(&second);
        assert_eq!(base_path(), Some(second.clone()));
        assert_eq!(report_dir(), second.join("ohos-autotest"));

        let first_device = DeviceInfo {
            hap_module: Some("module-a".to_string()),
            sdk_api_version: Some(12),
            platform: "ohos",
        };
        let second_device = DeviceInfo {
            hap_module: Some("module-b".to_string()),
            sdk_api_version: Some(13),
            platform: "ohos",
        };
        set_device(first_device.clone());
        assert_eq!(device(), first_device);
        set_device(second_device.clone());
        assert_eq!(device(), second_device);
    }

    /// UT for runner dead-code allow cleanup.
    /// # Brief: runner allows are removed or narrowed to the exact cfg where an item is unused.
    #[test]
    fn ut_runner_allow_cleanup() {
        let harness_source = include_str!("mod.rs");
        let harness_prod = harness_source
            .split("#[cfg(test)]\nmod tests")
            .next()
            .expect("harness production segment");
        assert!(
            !harness_prod.contains("#[allow(dead_code)]"),
            "harness/mod.rs must not keep a bare dead_code allow"
        );
        assert!(
            harness_prod.contains("#[cfg(test)]\n    pub const DEFAULT_TIMEOUT"),
            "DEFAULT_TIMEOUT must be gated to test builds"
        );

        let manual_prod = include_str!("../views/manual.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("manual production segment");
        assert!(
            manual_prod.contains("not(test)"),
            "manual panel allow must exclude test builds where the function is used"
        );
        let manual_compact: String = manual_prod.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            manual_compact.contains(
                "all(target_env=\"ohos\",any(feature=\"mobile\",feature=\"desktop\"),not(test))"
            ),
            "manual panel allow must use the exact cfg"
        );

        for (name, source) in [
            ("tests/menu.rs", include_str!("../tests/menu.rs")),
            ("tests/tray.rs", include_str!("../tests/tray.rs")),
        ] {
            assert!(
                !source.contains("allow(dead_code)"),
                "{name} skip helpers are used and must not carry dead_code allows"
            );
        }

        let examples = include_str!("../examples/mod.rs");
        assert!(
            !examples.contains("#[allow(dead_code)]"),
            "examples/mod.rs must not keep a bare dead_code allow"
        );
        assert_eq!(
            examples
                .matches("#[cfg_attr(not(target_env = \"ohos\"), allow(dead_code))]")
                .count(),
            17,
            "every mounted example module must use the host-only dead_code allow"
        );
        assert!(
            examples.contains("Host builds"),
            "examples/mod.rs must document why the host-only allow exists"
        );

        let lib_source = include_str!("../lib.rs");
        assert!(
            lib_source.contains("#![cfg_attr(not(target_env = \"ohos\"), allow(dead_code))]"),
            "lib.rs must keep the host-only module-level dead_code allow"
        );
        assert!(
            lib_source.contains("Host builds"),
            "lib.rs must document why the module-level allow exists"
        );
    }
}
