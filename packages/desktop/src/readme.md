Dioxus Desktop Renderer

Render the Dioxus VirtualDom using the platform's native WebView implementation.

# Desktop

One of Dioxus' flagship features is the ability to quickly build a native desktop app that looks and feels the same across platforms. Apps built with Dioxus are typically <5mb in size and use existing system resources, so they won't hog extreme amounts of RAM or memory.

Dioxus Desktop is built off Tauri. Right now there aren't any Dioxus abstractions over the menubar, handling, etc, so you'll want to leverage Tauri - mostly [Wry](http://github.com/tauri-apps/wry/) and [Tao](http://github.com/tauri-apps/tao) directly. An upcoming release of Dioxus-Desktop will include components and hooks for notifications, global shortcuts, menubar, etc.

## Getting Set up

Getting Set up with Dioxus-Desktop is quite easy. Make sure you have Rust and Cargo installed, and then create a new project:

```shell
$ cargo new --bin demo
$ cd app
```

Add Dioxus and the `desktop` renderer feature:

```shell
$ cargo add dioxus
$ cargo add dioxus-desktop
```

Edit your `main.rs`:

```rust, ignore
// main.rs
use dioxus::prelude::*;

fn main() {
    dioxus_desktop::launch(app);
}

fn app() -> Element {
    rsx! {
        div {
            "hello world!"
        }
    }
}
```

To configure the webview, menubar, and other important desktop-specific features, checkout out some of the launch configuration in the [API reference](https://docs.rs/dioxus-desktop/).

## Future Steps

Make sure to read the [Dioxus Guide](https://dioxuslabs.com/learn/0.7/) if you already haven't!

## OpenHarmony

On OpenHarmony (`target_env = "ohos"`) the desktop menu and tray APIs are
available through the same names as desktop builds:

- `dioxus_desktop::muda` re-exports the OHOS menu fork; build menus with
  `Menu`/`Submenu`/`MenuItem`/`CheckMenuItem`/`PredefinedMenuItem` and attach
  them with `Config::with_menu`.
- `dioxus_desktop::trayicon` re-exports the OHOS tray fork (`TrayIcon`,
  `TrayIconBuilder`, `TrayIconEvent`, `menu`, ...); `init_tray_icon` and
  `default_tray_icon` build a tray icon backed by the status bar, and
  `use_tray_icon` reads it from context.

### Menu snapshot semantics

The OHOS menu bridge is snapshot based: the native menu is built from the
current menu tree when `set_menubar` is called and the resulting items are
recorded for later queries. After mutating a menu, call `set_menubar` again so
the native menubar and the recorded snapshot match; `popup_menu` and
`refresh_menubar` push the current menu tree without updating that snapshot.
Check item clicks toggle
their checked state and emit a `MenuEvent`; like normal items the click is
delivered through `ItemClick` to `use_muda_event_handler`. Tray menu clicks are
delivered through `use_muda_event_handler` as well.

### Tray icon mapping

`TrayIcon` converts the RGBA image into the status bar white/black icon pair.
In template mode (the default for monochrome icons) the alpha channel is
thresholded at 128 to produce single-color `white` and `black` images; in
non-template mode both entries use the same image. The icon is scaled with
`size = min(w, h, 256)` using nearest-neighbor sampling; it is not fixed to
24vp on the Rust side, and the ArkTS side applies density scaling.

Status bar tray support requires API 14+ and is available on phones, tablets
and PC/2in1 devices; unsupported devices report the capability as unavailable.
Status bar clicks carry no coordinates, so events are normalized to tray icon
id `"main"`, position `(0.0, 0.0)`, a default rect and button state `Up`
(`rightClick` maps to the right button, other click types to the left button).

### Compatibility layer

The legacy status bar model and helpers remain available through
`dioxus::mobile::menubar` and `dioxus::mobile::trayicon` (as well as
`dioxus_desktop::trayicon::legacy` on OHOS). Legacy tray operations share the
same `statusbar_client()` as the Route A tray icon API.
