use std::future::Future;
use std::time::Duration;

use dioxus::prelude::*;
use futures_timer::Delay;
use futures_util::future::{select, Either};

/// `tokio::time` is not usable here: the OHOS launch path does not create a
/// tokio runtime, so `Handle::current()` panics inside a Dioxus future.
/// `futures-timer` only needs a std thread and works without a runtime.
async fn with_timeout<F: Future>(duration: Duration, future: F) -> Option<F::Output> {
    let mut future = Box::pin(future);
    let mut delay = Box::pin(Delay::new(duration));
    match select(future.as_mut(), delay.as_mut()).await {
        Either::Left((output, _)) => Some(output),
        Either::Right(_) => None,
    }
}

/// Synthetic 8 MB asset produced by `build.rs`.
const LARGE_ASSET: Asset = asset!("/assets/large-8mb.bin");

fn main() {
    dioxus::launch(App);
}

/// Emits a self-check line to hilog on device; falls back to stdout elsewhere.
fn self_check_log(message: &str) {
    #[cfg(target_env = "ohos")]
    {
        use ohos_hilog_binding::{Hilog, LogOptions};
        use std::sync::OnceLock;

        static HILOG: OnceLock<Hilog> = OnceLock::new();
        let hilog = HILOG.get_or_init(|| {
            let hilog = Hilog::new();
            hilog.with_options(LogOptions {
                domain: 0x0000,
                tag: "DioxusSelfCheck",
            });
            hilog
        });
        // The binding passes the message as the printf format string.
        hilog.info(message.replace('%', "%%"));
    }
    #[cfg(not(target_env = "ohos"))]
    {
        println!("{message}");
    }
}

/// Exercises the full eval round trip:
/// Rust -> wry `evaluate_script` -> ArkWeb -> IPC `query` return -> Rust.
async fn run_eval_check(label: &str) -> String {
    let script = r#"return {
        sum: 1 + 1,
        title: document.title,
        href: location.href,
        readyState: document.readyState,
        hasIpc: typeof window.ipc !== "undefined" && typeof window.ipc.postMessage === "function",
        ua: navigator.userAgent
    };"#;

    let result = with_timeout(
        Duration::from_secs(10),
        document::eval(script).join::<serde_json::Value>(),
    )
    .await;

    let message = match result {
        Some(Ok(value)) => format!("eval[{label}]: ok {value}"),
        Some(Err(err)) => format!("eval[{label}]: error {err}"),
        None => format!("eval[{label}]: timeout after 10s (no IPC return)"),
    };
    self_check_log(&message);
    message
}

/// Exercises the custom-protocol asset pipeline:
/// one 8 MB fetch, then four concurrent 8 MB fetches, with magic checks at
/// both ends of the body and byte counts returned from JS.
async fn run_asset_check(label: &str) -> String {
    let url = serde_json::to_string(&LARGE_ASSET.to_string()).unwrap();
    let script = format!(
        r#"
        const url = {url};
        const t0 = performance.now();
        const single = await fetch(url);
        const singleBody = await single.arrayBuffer();
        const singleMs = performance.now() - t0;
        const bytes = new Uint8Array(singleBody);
        const decoder = new TextDecoder();
        const head = decoder.decode(bytes.slice(0, 8));
        const tail = decoder.decode(bytes.slice(bytes.length - 8));
        const t1 = performance.now();
        const responses = await Promise.all([0, 1, 2, 3].map(() => fetch(url)));
        const bodies = await Promise.all(responses.map((response) => response.arrayBuffer()));
        const concurrentMs = performance.now() - t1;
        return {{
            url,
            single: {{
                status: single.status,
                bytes: singleBody.byteLength,
                ms: Math.round(singleMs),
                head,
                tail
            }},
            concurrent: {{
                count: responses.length,
                statuses: responses.map((response) => response.status),
                bytes: bodies.map((body) => body.byteLength),
                ms: Math.round(concurrentMs)
            }}
        }};
        "#
    );

    let result = with_timeout(
        Duration::from_secs(60),
        document::eval(&script).join::<serde_json::Value>(),
    )
    .await;

    let message = match result {
        Some(Ok(value)) => format!("asset[{label}]: ok {value}"),
        Some(Err(err)) => format!("asset[{label}]: error {err}"),
        None => format!("asset[{label}]: timeout after 60s"),
    };
    self_check_log(&message);
    message
}

#[component]
pub fn App() -> Element {
    let mut count = use_signal(|| 0);
    let mut eval_status = use_signal(|| "eval: pending".to_string());
    let mut asset_status = use_signal(|| "asset: pending".to_string());
    let mut reload_status = use_signal(|| "reload: not run".to_string());

    // Run both checks once on startup so a plain install/launch produces a
    // complete hilog record without needing UI interaction.
    //
    // The reload phase runs automatically too: UI input injection is not
    // reliable on this device, and what matters here is whether the IPC query
    // bridge and the asset protocol survive `location.reload()`.
    use_future(move || async move {
        let message = run_eval_check("auto").await;
        eval_status.set(message);
        let message = run_asset_check("auto").await;
        asset_status.set(message);

        Delay::new(Duration::from_secs(3)).await;
        reload_status.set("reload: calling location.reload()".to_string());
        let _ = document::eval("location.reload();");
        Delay::new(Duration::from_secs(5)).await;
        let eval_message = run_eval_check("after-reload").await;
        let asset_message = run_asset_check("after-reload").await;
        reload_status.set(format!("reload: {eval_message}; {asset_message}"));
    });

    rsx! {
        div {
            style: "font-family: sans-serif; text-align: center; padding: 2rem;",
            h1 { "Hello, Dioxus on OpenHarmony" }
            p { "Rendered inside the OHOS ArkWeb WebView via wry + tao." }
            button { onclick: move |_| count += 1, "Clicked {count}" }

            hr {}

            h2 { "eval / asset pipeline self-check" }
            p { "eval: Rust -> wry evaluate_script -> ArkWeb -> IPC query return -> Rust." }
            button {
                onclick: move |_| {
                    spawn(async move {
                        eval_status.set("eval: running".to_string());
                        let message = run_eval_check("manual").await;
                        eval_status.set(message);
                    });
                },
                "Run eval check"
            }

            p { "asset: dioxus:// custom protocol -> rawfile ResourceManager." }
            button {
                onclick: move |_| {
                    spawn(async move {
                        asset_status.set("asset: running".to_string());
                        let message = run_asset_check("manual").await;
                        asset_status.set(message);
                    });
                },
                "Run 8 MB asset check (1 + 4 concurrent)"
            }

            button {
                onclick: move |_| {
                    spawn(async move {
                        reload_status.set("reload: calling location.reload()".to_string());
                        let _ = document::eval("location.reload();");
                        Delay::new(Duration::from_secs(3)).await;
                        let eval_message = run_eval_check("after-reload").await;
                        let asset_message = run_asset_check("after-reload").await;
                        reload_status.set(format!(
                            "reload: expected page reloaded; {eval_message}; {asset_message}"
                        ));
                    });
                },
                "Reload page, then re-run checks"
            }

            pre { style: "text-align: left; white-space: pre-wrap;", "{eval_status}" }
            pre { style: "text-align: left; white-space: pre-wrap;", "{asset_status}" }
            pre { style: "text-align: left; white-space: pre-wrap;", "{reload_status}" }
        }
    }
}
