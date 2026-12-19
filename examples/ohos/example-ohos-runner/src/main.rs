use std::time::Duration;

use dioxus::prelude::*;
use futures_timer::Delay;

use crate::views::example::ExamplePage;
use crate::views::home::Home;
use crate::views::manual::Manual;
use crate::views::tests::TestsPage;
use crate::views::{autostart, Page, RunnerState};

#[component]
pub fn App() -> Element {
    use_hook(|| {
        crate::harness::hilog::info(&crate::first_frame_message(crate::boot_elapsed_ms()));
    });

    // Outer None: no autostart at all. Inner: optional id-prefix filter baked
    // in by `DIOXUS_AUTOTEST_FILTER`.
    let autostart = autostart();
    let is_autostart = autostart.is_some();
    let autostart_filter = autostart.flatten();

    let page = use_signal(|| {
        if is_autostart {
            Page::Tests
        } else {
            Page::Home
        }
    });
    let running = use_signal(|| false);
    let results = use_signal(Vec::new);
    let summary = use_signal(|| None);

    let state = use_context_provider(|| RunnerState {
        page,
        running,
        results,
        summary,
    });

    // `autotest` feature + DIOXUS_AUTOTEST: give the webview a moment to load,
    // then run the suite without user interaction.
    use_future(move || {
        let filter = autostart_filter.clone();
        async move {
            if !is_autostart {
                return;
            }
            Delay::new(Duration::from_millis(1000)).await;
            state.start_filtered(None, filter);
        }
    });

    let page = (state.page)();

    rsx! {
        div {
            {match page {
                Page::Home => rsx! { Home {} },
                Page::Example(id) => rsx! { ExamplePage { id } },
                Page::Tests => rsx! { TestsPage {} },
                Page::Manual => rsx! { Manual {} },
            }}
        }
    }
}
