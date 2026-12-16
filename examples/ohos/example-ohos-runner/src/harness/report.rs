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

pub struct ReportWriter {
    dir: PathBuf,
}

impl ReportWriter {
    /// Creates the report directory and truncates the NDJSON file for this run.
    pub fn start() -> Self {
        let dir = ensure_dir();
        let _ = fs::write(dir.join(NDJSON_FILE), "");
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn append(&self, result: &TestResult) {
        let Ok(line) = serde_json::to_string(result) else {
            return;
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
            device: device().clone(),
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

pub fn ensure_dir() -> PathBuf {
    let dir = super::report_dir();
    if let Err(error) = fs::create_dir_all(&dir) {
        hilog::warn(&format!("create {} failed: {error}", dir.display()));
    }
    dir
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
}
