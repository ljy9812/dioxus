//! Pages and the shared runner UI state.

pub mod example;
pub mod home;
pub mod manual;
pub mod tests;

use dioxus::prelude::*;

use crate::harness::{self, Category, TestResult, TestSummary};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Example(&'static str),
    Tests,
    Manual,
}

/// UI state shared between the root component and the pages through context.
#[derive(Clone, Copy)]
pub struct RunnerState {
    pub page: Signal<Page>,
    pub running: Signal<bool>,
    pub results: Signal<Vec<TestResult>>,
    pub summary: Signal<Option<TestSummary>>,
}

impl RunnerState {
    pub fn start(self, only: Option<Category>) {
        self.start_filtered(only, None);
    }

    pub fn start_filtered(mut self, only: Option<Category>, filter: Option<String>) {
        if *self.running.peek() {
            return;
        }
        self.running.set(true);
        self.results.set(Vec::new());
        self.summary.set(None);

        let mut running = self.running;
        let mut results = self.results;
        let mut summary = self.summary;

        spawn(async move {
            let cases = crate::tests::all();
            let outcome = harness::run(&cases, only, filter.as_deref(), |result| {
                results.write().push(result);
            })
            .await;
            summary.set(Some(outcome));
            running.set(false);
        });
    }
}

/// `autotest` feature + build-time `DIOXUS_AUTOTEST`: jump to the Tests page
/// and run everything once the webview has had time to load.
/// `DIOXUS_AUTOTEST_FILTER` (also build-time) narrows the run to test ids with
/// that prefix; empty/unset means run everything.
pub fn autostart() -> Option<Option<String>> {
    #[cfg(feature = "autotest")]
    {
        option_env!("DIOXUS_AUTOTEST").map(|_| {
            option_env!("DIOXUS_AUTOTEST_FILTER")
                .map(str::trim)
                .filter(|filter| !filter.is_empty())
                .map(str::to_string)
        })
    }
    #[cfg(not(feature = "autotest"))]
    {
        None
    }
}
