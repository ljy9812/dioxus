//! Manual operation panel.
//!
//! Capabilities that need a human — the system file picker, cross-app
//! clipboard, deep-link launch, autostart settings and the permission dialog —
//! cannot be automated. Each button here invokes the capability and appends the
//! outcome to a log so the operator can verify it on the device. Non-OHOS
//! builds only render an explanatory note.

use dioxus::prelude::*;

#[component]
pub fn Manual() -> Element {
    let log = use_signal(String::new);
    let controls = controls(log);
    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            h1 { "手动用例 (Manual)" }
            p {
                "以下操作需要真机确认，自动套件只记录 Skip。步骤见 \
                 notes/manual-tests-ohos.md。"
            }
            {controls}
            pre {
                style: "white-space: pre-wrap; background: #f4f4f4; padding: 8px; min-height: 80px;",
                "{log}"
            }
        }
    }
}

#[cfg(all(target_env = "ohos", any(feature = "mobile", feature = "desktop")))]
mod ohos_panel {
    use super::*;

    #[cfg(all(not(feature = "mobile"), feature = "desktop"))]
    use dioxus::desktop as platform;
    #[cfg(feature = "mobile")]
    use dioxus::mobile as platform;

    use platform::window_ops::{self, WindowOp};

    fn window_op(log: Signal<String>, op: WindowOp, label: &str) {
        let context = platform::window();
        let window: &platform::tao::window::Window = &context.window;
        let line = match window_ops::perform(window, op) {
            Ok(()) => format!(
                "{label}: ok (kind={:?}, state={:?}, visible={})",
                window_ops::kind_of(window),
                window_ops::state_of(window),
                window.is_visible()
            ),
            Err(error) => format!("{label}: {error}"),
        };
        append(log, line);
    }

    fn append(mut log: Signal<String>, line: impl std::fmt::Display) {
        let mut text = log.write();
        text.push_str(&line.to_string());
        text.push('\n');
    }

    #[cfg(debug_assertions)]
    fn devtools_controls(log: Signal<String>) -> Element {
        rsx! {
            button {
                onclick: move |_| {
                    let context = platform::window();
                    context.webview.open_devtools();
                    append(
                        log,
                        format!(
                            "devtools open: is_devtools_open={}",
                            context.webview.is_devtools_open()
                        ),
                    );
                },
                "devtools 打开"
            }
            button {
                onclick: move |_| {
                    let context = platform::window();
                    context.webview.close_devtools();
                    append(
                        log,
                        format!(
                            "devtools close: is_devtools_open={}",
                            context.webview.is_devtools_open()
                        ),
                    );
                },
                "devtools 关闭"
            }
        }
    }

    #[cfg(not(debug_assertions))]
    fn devtools_controls(log: Signal<String>) -> Element {
        rsx! {
            button {
                onclick: move |_| {
                    append(log, "devtools 在 release 构建中禁用");
                },
                "devtools（release 禁用）"
            }
        }
    }

    fn dialog(
        log: Signal<String>,
        options: platform::file_dialog::FileDialogOptions,
        label: &'static str,
    ) {
        spawn(async move {
            match platform::file_dialog::show(options).await {
                Ok(selection) => {
                    let paths: Vec<String> = selection
                        .files
                        .iter()
                        .map(|uri| match platform::file_dialog::file_uri_to_path(uri) {
                            Ok(path) => format!("{} -> {}", uri, path.display()),
                            Err(error) => format!("{uri} -> ({error})"),
                        })
                        .collect();
                    append(
                        log,
                        format!("{label}: filter={} {paths:?}", selection.filter_index),
                    );
                }
                Err(error) => append(log, format!("{label} error: {error}")),
            }
        });
    }

    pub fn controls(log: Signal<String>) -> Element {
        use platform::file_dialog::{FileDialogOptions, FileDialogType};

        let open_one = FileDialogOptions {
            dialog_type: FileDialogType::OpenFile,
            allow_many: false,
            suggested_name: None,
            default_location: None,
            filters: Vec::new(),
            parent_window_id: 0,
        };
        let open_many = FileDialogOptions {
            allow_many: true,
            ..open_one.clone()
        };
        let open_folder = FileDialogOptions {
            dialog_type: FileDialogType::OpenFolder,
            allow_many: false,
            ..open_one.clone()
        };
        let save = FileDialogOptions {
            dialog_type: FileDialogType::SaveFile,
            suggested_name: Some("dioxus-runner.txt".to_string()),
            ..open_one.clone()
        };

        rsx! {
            h2 { "文件对话框" }
            button { onclick: move |_| dialog(log, open_one.clone(), "open-file"), "打开文件" }
            button { onclick: move |_| dialog(log, open_many.clone(), "open-many"), "打开多个文件" }
            button { onclick: move |_| dialog(log, open_folder.clone(), "open-folder"), "选择目录" }
            button { onclick: move |_| dialog(log, save.clone(), "save-file"), "保存文件" }

            h2 { "外部 URL 与文件管理器" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::url::open_url("https://www.openharmony.cn").await {
                            Ok(()) => "open_url ok".to_string(),
                            Err(error) => format!("open_url error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "打开 https://www.openharmony.cn"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::url::reveal_in_dir(
                            "/storage/Users/currentUser/Documents",
                        )
                        .await
                        {
                            Ok(()) => "reveal_in_dir ok".to_string(),
                            Err(error) => format!("reveal_in_dir error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "在文件管理器中打开 Documents"
            }

            h2 { "深链" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let initial = platform::deep_link::initial_uri().await;
                        let latest = platform::deep_link::latest_uri().await;
                        append(log, format!("initial={initial:?} latest={latest:?}"));
                    });
                },
                "查询 initial / latest URI"
            }

            h2 { "剪贴板" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::write_text("runner-manual").await {
                            Ok(()) => "write_text ok".to_string(),
                            Err(error) => format!("write_text error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "写文本"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::read_text().await {
                            Ok(Some(text)) => format!("read_text: {text:?}"),
                            Ok(None) => "read_text: empty (READ_PASTEBOARD?)".to_string(),
                            Err(error) => format!("read_text error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "读文本"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::write_html("<b>runner-manual</b>").await {
                            Ok(()) => "write_html ok".to_string(),
                            Err(error) => format!("write_html error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "写 HTML"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::read_html().await {
                            Ok(Some(html)) => format!("read_html: {html:?}"),
                            Ok(None) => "read_html: empty".to_string(),
                            Err(error) => format!("read_html error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "读 HTML"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line =
                            match platform::clipboard::write_image_rgba(&[255, 0, 0, 255], 1, 1)
                                .await
                            {
                                Ok(()) => "write_image_rgba ok".to_string(),
                                Err(error) => format!("write_image_rgba error: {error}"),
                            };
                        append(log, line);
                    });
                },
                "写 1x1 红色图片"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::read_image_png().await {
                            Ok(Some(png)) => format!("read_image_png: {} bytes", png.len()),
                            Ok(None) => "read_image_png: empty".to_string(),
                            Err(error) => format!("read_image_png error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "读图片"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::clipboard::clear().await {
                            Ok(()) => "clipboard clear ok".to_string(),
                            Err(error) => format!("clipboard clear error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "清空剪贴板"
            }

            h2 { "权限与自启" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::permission::request_permissions(vec![
                            "ohos.permission.READ_PASTEBOARD".to_string(),
                        ])
                        .await
                        {
                            Ok(results) => format!(
                                "request_permissions: {}",
                                results
                                    .iter()
                                    .map(|result| format!("{}={}", result.permission, result.code))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                            Err(error) => format!("request_permissions error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "请求 READ_PASTEBOARD"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::autostart::enable().await {
                            Ok(()) => "autostart enable opened".to_string(),
                            Err(error) => format!("autostart enable error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "打开自启设置（enable）"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::autostart::disable().await {
                            Ok(()) => "autostart disable opened".to_string(),
                            Err(error) => format!("autostart disable error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "打开自启设置（disable）"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::autostart::is_enabled().await {
                            Ok(enabled) => format!("autostart is_enabled: {enabled}"),
                            Err(error) => format!("autostart is_enabled error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "查询自启状态"
            }

            h2 { "窗口" }
            button {
                onclick: move |_| window_op(log, WindowOp::Minimize, "minimize"),
                "窗口最小化"
            }
            button {
                onclick: move |_| window_op(log, WindowOp::Maximize, "maximize"),
                "窗口最大化"
            }
            button {
                onclick: move |_| window_op(log, WindowOp::Restore, "restore"),
                "恢复"
            }
            button {
                onclick: move |_| window_op(log, WindowOp::Hide, "hide"),
                "尝试隐藏主窗"
            }
            button {
                onclick: move |_| {
                    let context = platform::window();
                    let window: &platform::tao::window::Window = &context.window;
                    append(
                        log,
                        format!(
                            "status: kind={:?} state={:?} visible={} minimized={} maximized={} title={:?}",
                            window_ops::kind_of(window),
                            window_ops::state_of(window),
                            window.is_visible(),
                            window.is_minimized(),
                            window.is_maximized(),
                            window.title()
                        ),
                    );
                },
                "状态刷新"
            }

            h2 { "WebView" }
            button {
                onclick: move |_| {
                    let result = platform::window().webview.print();
                    let line = match result {
                        Ok(()) => "print: ok".to_string(),
                        Err(error) => format!("print error: {error}"),
                    };
                    append(log, line);
                },
                "print"
            }
            {devtools_controls(log)}

            h2 { "输入（IME）" }
            input {
                id: "manual-ime-input",
                oninput: move |event| append(log, format!("input: {:?}", event.value())),
            }
        }
    }
}

#[cfg(all(target_env = "ohos", any(feature = "mobile", feature = "desktop")))]
use ohos_panel::controls;

#[cfg(not(all(target_env = "ohos", any(feature = "mobile", feature = "desktop"))))]
fn controls(_log: Signal<String>) -> Element {
    rsx! {
        p { "非 OHOS 构建：手动面板在设备上可用。" }
    }
}
