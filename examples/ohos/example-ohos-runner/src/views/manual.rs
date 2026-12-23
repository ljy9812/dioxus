//! Manual operation panel.
//!
//! Capabilities that need a human — the system file picker, cross-app
//! clipboard, deep-link launch, autostart settings and the permission dialog —
//! cannot be automated. Each button here invokes the capability and appends the
//! outcome to a log so the operator can verify it on the device. Non-OHOS
//! builds only render an explanatory note.

use dioxus::prelude::*;

/// Returns the message shown when the manual panel is unavailable.
#[cfg_attr(
    all(
        target_env = "ohos",
        any(feature = "mobile", feature = "desktop"),
        not(test)
    ),
    allow(dead_code)
)]
pub(crate) fn manual_panel_unavailable_message(
    is_ohos: bool,
    platform_feature: bool,
) -> &'static str {
    if !is_ohos {
        "Manual panel is only available on OHOS device builds."
    } else if !platform_feature {
        "Manual panel is unavailable in this OHOS build; enable the `mobile` or `desktop` platform feature."
    } else {
        ""
    }
}

#[component]
pub fn Manual() -> Element {
    let log = use_signal(String::new);
    let controls = controls(log);
    rsx! {
        div { style: "padding: 16px; font-family: sans-serif;",
            h1 { "手动用例 (Manual)" }
            p {
                "以下操作需要真机确认，自动套件只记录 Skip。步骤见工作区外的 \
                 notes/manual-tests-ohos.md（不随仓库分发）。"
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

    fn menu_fixture() -> platform::menubar::Menu {
        let mut menu = platform::menubar::Menu::new();
        menu.append(platform::menubar::MenuItem::with_id(
            "runner-manual-menu",
            "Runner Manual",
            true,
            None,
        ));
        menu
    }

    fn tray_icon_fixture() -> platform::trayicon::TrayIconImage {
        // The platform StatusBarIcon requires both white and black PixelMaps
        // (a missing variant fails addToStatusBar with 401).
        platform::trayicon::TrayIconImage::new(2)
            .with_white(vec![0xFF; 16])
            .with_black(vec![0x00; 16])
    }

    fn tray_item_fixture() -> platform::trayicon::TrayItem {
        // Empty ability name: no QuickOperation panel (legacy contract), so
        // clicks fire statusBarIconClick instead of referencing the main
        // UIAbility singleton (which the platform rejects with 401).
        let quick_operation = platform::trayicon::TrayQuickOperation {
            ability_name: String::new(),
            ..platform::trayicon::TrayQuickOperation::default()
        };
        platform::trayicon::TrayItem::new(tray_icon_fixture())
            .with_quick_operation(quick_operation)
            .with_hover_tips("runner manual tray")
            .with_menu_groups(tray_menu_groups())
    }

    fn tray_menu_groups() -> Vec<Vec<platform::trayicon::TrayMenuItem>> {
        vec![vec![platform::trayicon::TrayMenuItem {
            title: "打开主窗".to_string(),
            menu_code: Some("runner-open".to_string()),
            action: None,
            submenu: None,
            options: None,
        }]]
    }

    fn p5_controls(log: Signal<String>) -> Element {
        let mut shortcut_handle = use_signal(|| None::<platform::ShortcutHandle>);

        let _ = platform::use_menu_event_handler(move |event| {
            append(log, format!("menu event: {event:?}"));
        });
        let _ = platform::use_tray_icon_event_handler(move |event| {
            append(log, format!("tray icon event: {event:?}"));
        });
        let _ = platform::use_tray_menu_event_handler(move |event| {
            append(log, format!("tray menu event: {event:?}"));
        });

        rsx! {
            h2 { "菜单（plugin-menu）" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let window = platform::window();
                        let menu = menu_fixture();
                        let line = match platform::menubar::set_menubar(&menu, &window).await {
                            Ok(()) => "menu apply ok".to_string(),
                            Err(error) => format!("menu apply error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "应用自定义菜单"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let window = platform::window();
                        let line = match platform::menubar::set_menubar_visible(false, &window).await {
                            Ok(()) => "menu hide ok".to_string(),
                            Err(error) => format!("menu hide error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "隐藏菜单栏"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let window = platform::window();
                        let line = match platform::menubar::set_menubar_visible(true, &window).await {
                            Ok(()) => "menu show ok".to_string(),
                            Err(error) => format!("menu show error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "显示菜单栏"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let window = platform::window();
                        let menu = menu_fixture();
                        let line = match platform::menubar::popup_menu(&menu, &window, 10.0, 10.0).await {
                            Ok(()) => "menu popup ok".to_string(),
                            Err(error) => format!("menu popup error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "弹窗 (10,10)"
            }

            h2 { "托盘（plugin-statusbar）" }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::trayicon::add(tray_item_fixture()).await {
                            Ok(()) => "tray add ok (item kept)".to_string(),
                            Err(error) => format!("tray add error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "添加托盘（保留）"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::trayicon::remove().await {
                            Ok(()) => "tray remove ok".to_string(),
                            Err(error) => format!("tray remove error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "移除托盘"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::trayicon::update_menu(tray_menu_groups()).await {
                            Ok(()) => "tray update_menu ok".to_string(),
                            Err(error) => format!("tray update_menu error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "更新托盘菜单"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::trayicon::update_tips("runner manual tray").await {
                            Ok(()) => "tray update_tips ok".to_string(),
                            Err(error) => format!("tray update_tips error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "更新托盘提示"
            }
            button {
                onclick: move |_| {
                    spawn(async move {
                        let line = match platform::trayicon::update_icon(tray_icon_fixture()).await {
                            Ok(()) => "tray update_icon ok".to_string(),
                            Err(error) => format!("tray update_icon error: {error}"),
                        };
                        append(log, line);
                    });
                },
                "更新托盘图标"
            }

            h2 { "全局快捷键" }
            button {
                onclick: move |_| {
                    let hotkey = match "ctrl+shift+f12".parse::<platform::HotKey>() {
                        Ok(hotkey) => hotkey,
                        Err(error) => {
                            append(log, format!("shortcut parse error: {error}"));
                            return;
                        }
                    };
                    match platform::window().create_shortcut(hotkey, move |state| {
                        append(log, format!("shortcut ctrl+shift+f12: {state:?}"));
                    }) {
                        Ok(handle) => {
                            append(log, format!("shortcut register ok: {handle:?}"));
                            shortcut_handle.set(Some(handle));
                        }
                        Err(error) => append(log, format!("shortcut register error: {error}")),
                    }
                },
                "注册 ctrl+shift+f12"
            }
            button {
                onclick: move |_| {
                    let existing = shortcut_handle.write().take();
                    match existing {
                        Some(handle) => {
                            handle.remove();
                            append(log, "shortcut removed");
                        }
                        None => append(log, "shortcut: none registered"),
                    }
                },
                "移除快捷键"
            }
        }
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

            {p5_controls(log)}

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
    let message = manual_panel_unavailable_message(
        cfg!(target_env = "ohos"),
        cfg!(any(feature = "mobile", feature = "desktop")),
    );
    rsx! {
        p { "{message}" }
    }
}
