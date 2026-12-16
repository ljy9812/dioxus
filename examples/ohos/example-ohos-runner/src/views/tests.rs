use dioxus::prelude::*;

use crate::harness::Category;
use crate::views::{Page, RunnerState};

#[component]
pub fn TestsPage() -> Element {
    let mut state = use_context::<RunnerState>();
    let running = (state.running)();
    let mut clicked = use_signal(|| 0u32);
    let click_count = clicked();

    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            button {
                onclick: move |_| state.page.set(Page::Home),
                "← 返回"
            }
            h1 { "Tests" }
            p { "顺序执行；Manual 项不执行，记为 skip。" }

            div { style: "display: flex; gap: 8px; align-items: center; margin: 8px 0;",
                button {
                    id: "runner-click-target",
                    onclick: move |_| clicked += 1,
                    "runner click"
                }
                span { id: "runner-click-state", "{click_count}" }
            }

            div { style: "display: flex; gap: 8px; margin: 12px 0;",
                button {
                    disabled: running,
                    onclick: move |_| state.start(None),
                    "Run All"
                }
                button {
                    disabled: running,
                    onclick: move |_| state.start(Some(Category::Auto)),
                    "Run Auto"
                }
                button {
                    disabled: running,
                    onclick: move |_| state.start(Some(Category::SideEffect)),
                    "Run Side-Effect"
                }
            }

            if running {
                p { "running…" }
            }

            if let Some(summary) = (state.summary)() {
                p {
                    style: "font-weight: bold;",
                    "total={summary.total} passed={summary.passed} failed={summary.failed} "
                    "skipped={summary.skipped} · {summary.duration_ms}ms"
                }
            }

            for result in state.results.read().iter() {
                div { key: "{result.id}", style: "margin: 6px 0;",
                    p {
                        "{result.category.label()} · {result.id} · {result.status.label()} · {result.duration_ms}ms"
                    }
                    if let Some(error) = &result.error {
                        p { style: "color: #a33;", "{error}" }
                    }
                }
            }
        }
    }
}
