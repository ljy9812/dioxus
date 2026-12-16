use dioxus::prelude::*;

use crate::catalog;
use crate::views::{Page, RunnerState};

#[component]
pub fn Home() -> Element {
    let mut state = use_context::<RunnerState>();

    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            h1 { "example-ohos-runner" }
            p {
                "OHOS 测试载体。点击进入后渲染 dioxus/examples/08-apis 对应 example 的根组件。"
            }

            h2 { "08-apis" }
            for entry in catalog::EXAMPLES {
                div { key: "{entry.id}", style: "margin: 8px 0;",
                    button {
                        onclick: move |_| state.page.set(Page::Example(entry.id)),
                        "{entry.title}"
                    }
                    span { style: "margin-left: 8px; color: #666;", "{entry.note}" }
                }
            }

            hr {}
            button {
                onclick: move |_| state.page.set(Page::Tests),
                "测试套件 (Tests)"
            }
            button {
                style: "margin-left: 8px;",
                onclick: move |_| state.page.set(Page::Manual),
                "手动用例 (Manual)"
            }
        }
    }
}
