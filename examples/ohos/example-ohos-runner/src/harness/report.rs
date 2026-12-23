//! Report files, written under `{base_path}/ohos-autotest/`.
//!
//! - `test-report.ndjson`: one line per finished test, appended incrementally so
//!   a crash or hang does not lose results already produced.
//! - `test-report.json`: summary + all results, written once at the end.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{device, hilog, DeviceInfo, TestResult, TestSummary};

const NDJSON_FILE: &str = "test-report.ndjson";
const SUMMARY_FILE: &str = "test-report.json";
#[cfg(test)]
const CLEAR_FAIL_CHILD_ENV: &str = "EXAMPLE_OHOS_RUNNER_CLEAR_FAIL_CHILD";

pub struct ReportWriter {
    dir: PathBuf,
}

impl ReportWriter {
    /// Creates the report directory and truncates the NDJSON file for this run.
    pub fn start() -> Self {
        let dir = ensure_dir();
        clear_ndjson(&dir.join(NDJSON_FILE));
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn append(&self, result: &TestResult) {
        let line = match serde_json::to_string(result) {
            Ok(line) => line,
            Err(error) => {
                log_serialize_failure(&error);
                return;
            }
        };
        let path = self.dir.join(NDJSON_FILE);
        match fs::OpenOptions::new().create(true).append(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = writeln!(file, "{line}") {
                    hilog::warn(&format!("append {} failed: {error}", path.display()));
                }
            }
            Err(error) => {
                hilog::warn(&format!("open {} failed: {error}", path.display()));
            }
        }
    }

    pub fn finish(&self, summary: &TestSummary, results: &[TestResult]) {
        let doc = ReportDoc {
            timestamp_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or_default(),
            device: device(),
            summary: *summary,
            results,
        };

        match serde_json::to_string_pretty(&doc) {
            Ok(json) => {
                let path = self.dir.join(SUMMARY_FILE);
                if let Err(error) = fs::write(&path, json) {
                    hilog::warn(&format!("write {} failed: {error}", path.display()));
                }
            }
            Err(error) => hilog::warn(&format!("serialize report failed: {error}")),
        }
    }
}

/// Reports a result serialization failure without panicking or dropping it
/// silently: hilog on OHOS, stderr on the host.
fn log_serialize_failure(error: &serde_json::Error) {
    #[cfg(target_env = "ohos")]
    hilog::warn(&format!("serialize result failed: {error}"));
    #[cfg(not(target_env = "ohos"))]
    eprintln!("[runner:warn] serialize result failed: {error}");
}

pub fn ensure_dir() -> PathBuf {
    let dir = super::report_dir();
    if let Err(error) = fs::create_dir_all(&dir) {
        hilog::warn(&format!("create {} failed: {error}", dir.display()));
    }
    dir
}

/// Truncates the NDJSON report so a new run does not mix with a previous one.
/// A failure (for example a read-only or missing directory) is logged instead
/// of being swallowed silently.
fn clear_ndjson(path: &Path) {
    if let Err(error) = fs::write(path, "") {
        hilog::warn(&format!("clear {} failed: {error}", path.display()));
    }
}

#[derive(serde::Serialize)]
struct ReportDoc<'a> {
    timestamp_unix: u64,
    device: DeviceInfo,
    #[serde(flatten)]
    summary: TestSummary,
    results: &'a [TestResult],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Category, Status};

    #[test]
    fn result_serializes_with_stable_fields() {
        let result = TestResult {
            id: "window.title",
            name: "window title set/read",
            category: Category::SideEffect,
            status: Status::Skip,
            duration_ms: 7,
            error: Some("by hand".to_string()),
        };

        let json: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&result).unwrap()).unwrap();
        assert_eq!(json["id"], "window.title");
        assert_eq!(json["category"], "side-effect");
        assert_eq!(json["status"], "skip");
        assert_eq!(json["duration_ms"], 7);
        assert_eq!(json["error"], "by hand");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "example-ohos-runner-report-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn clear_ndjson_success_truncates() {
        let dir = temp_dir("clear-ok");
        let path = dir.join(NDJSON_FILE);
        fs::write(&path, "{\"id\":\"stale\"}\n").unwrap();

        clear_ndjson(&path);

        assert!(path.exists());
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_writer_start_uses_report_dir() {
        let exe = std::env::current_exe().unwrap();
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "harness::report::tests::report_writer_start_child",
                "--nocapture",
            ])
            .env(CLEAR_FAIL_CHILD_ENV, "start")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "child failed: {stdout}");
        assert!(stdout.contains("report_start_ok"), "stdout: {stdout}");
    }

    /// Subprocess entry point for `report_writer_start_uses_report_dir`; it
    /// sets the global base path in a fresh process so the shared `OnceLock`
    /// cannot race with the harness tests.
    #[test]
    fn report_writer_start_child() {
        if std::env::var(CLEAR_FAIL_CHILD_ENV).as_deref() != Ok("start") {
            return;
        }
        let base = temp_dir("start-base");
        crate::harness::set_base_path(&base);
        let writer = ReportWriter::start();
        assert_eq!(writer.dir(), crate::harness::report_dir().as_path());
        let ndjson = writer.dir().join(NDJSON_FILE);
        assert!(ndjson.exists());
        assert_eq!(fs::read_to_string(&ndjson).unwrap(), "");
        println!("report_start_ok");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn clear_ndjson_failure_logs_warn() {
        let exe = std::env::current_exe().unwrap();
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "harness::report::tests::clear_ndjson_failure_child",
                "--nocapture",
            ])
            .env(CLEAR_FAIL_CHILD_ENV, "fail")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "child failed: {stdout}");
        assert!(stdout.contains("clear "), "stdout: {stdout}");
        assert!(stdout.contains(" failed: "), "stdout: {stdout}");
    }

    /// Subprocess entry point for `clear_ndjson_failure_logs_warn`; the parent
    /// captures this test's stdout (libtest hides it without `--nocapture`).
    #[test]
    fn clear_ndjson_failure_child() {
        if std::env::var(CLEAR_FAIL_CHILD_ENV).as_deref() != Ok("fail") {
            return;
        }
        let dir = temp_dir("clear-fail");
        let path = dir.join(NDJSON_FILE);
        fs::create_dir_all(&path).unwrap();

        clear_ndjson(&path);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ndjson_line_is_a_single_json_object() {
        let result = TestResult {
            id: "core.eval_roundtrip",
            name: "eval",
            category: Category::Auto,
            status: Status::Pass,
            duration_ms: 1,
            error: None,
        };
        let line = serde_json::to_string(&result).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&line).unwrap()["status"],
            "pass"
        );
    }

    /// UT for report append serialization failure logging.
    /// # Brief: serialization failures are logged instead of silently returning, and a valid result still writes one NDJSON line.
    #[test]
    fn ut_report_append_no_silent_drop() {
        let source = include_str!("report.rs");
        let production = source
            .split("#[cfg(test)]\nmod tests")
            .next()
            .expect("report production segment");
        assert!(
            !production.contains("let Ok(line) = serde_json::to_string"),
            "append must not silently return on serialization failure"
        );
        assert!(
            production.contains("serialize result failed"),
            "append must log the serialization error"
        );
        assert!(
            production.contains("eprintln!"),
            "host builds must report the serialization error on stderr"
        );

        let dir = temp_dir("append-no-silent-drop");
        let writer = ReportWriter { dir: dir.clone() };
        let result = TestResult {
            id: "core.eval_roundtrip",
            name: "eval",
            category: Category::Auto,
            status: Status::Pass,
            duration_ms: 1,
            error: None,
        };
        writer.append(&result);
        let content = fs::read_to_string(dir.join(NDJSON_FILE)).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(lines[0]).unwrap()["id"],
            "core.eval_roundtrip"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
