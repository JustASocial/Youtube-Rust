#![windows_subsystem = "windows"]
#[cfg(all(target_env = "gnu", not(debug_assertions)))]
#[path = "../../loader.rs"]
mod loader;
mod bar;
mod engine;
mod extensions;
#[path = "../../locale.rs"]
mod locale;
mod package;
mod panel;
mod pins;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    window::WindowBuilder,
    Manager, WebviewUrl,
};

const HOME: &str = "https://www.youtube.com/";
// Use the same WebView2 environment options for all windows sharing Browser.
const BROWSER_ARGS: &str = "--enable-low-end-device-mode --disk-cache-size=268435456 --disable-features=msWebOOUI,msPdfOOUI";
struct State {
    root: PathBuf,
    light: AtomicBool,
    full: AtomicBool,
    back: AtomicBool,
    zoom: AtomicU32,
}
fn allowed(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|h| {
            h == "youtube.com"
                || h.ends_with(".youtube.com")
                || matches!(
                    h,
                    "accounts.google.com" | "consent.google.com" | "myaccount.google.com"
                )
        })
}
fn external(url: &tauri::Url) {
    if matches!(url.host_str(), Some("mrfdev.com" | "www.mrfdev.com")) && url.path() == "/event" {
        return;
    }
    if matches!(url.scheme(), "http" | "https") {
        let _ = open::that_detached(url.as_str());
    }
}
fn start(app: &mut tauri::App) -> anyhow::Result<()> {
    let root = std::env::current_exe()?.parent().unwrap().join("Data");
    std::fs::create_dir_all(&root)?;
    let light = root.join("light").exists();
    let zoom = std::fs::read_to_string(root.join("zoom"))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100u32)
        .clamp(50, 200);
    app.manage(State {
        root: root.clone(),
        light: light.into(),
        zoom: zoom.into(),
        full: false.into(),
        back: false.into(),
    });
    let win = WindowBuilder::new(app, "main")
        .title("YouTube")
        .decorations(false)
        .shadow(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(25, 25, 25, 255))
        .inner_size(1280., 800.)
        .min_inner_size(480., 340.)
        .center()
        .visible(false)
        .build()?;
    bar::attach(&win)?;
    // Let Windows paint the actual toolbar while WebView2 starts its processes.
    win.show()?;
    bar::repaint(&win);
    unsafe {
        windows_sys::Win32::Graphics::Gdi::UpdateWindow(win.hwnd()?.0);
    }
    let client = win.inner_size()?;
    let top = bar::height(&win);
    let handle = app.handle().clone();
    let setup = extensions::startup(&root);
    let start_url = if setup.defer_navigation() {
        "about:blank"
    } else {
        HOME
    }
    .parse()?;
    let builder = WebviewBuilder::new("site", WebviewUrl::External(start_url))
        .data_directory(root.join("Browser"))
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(include_str!("startup.js"))
        .browser_extensions_enabled(true)
        .disable_drag_drop_handler()
        .background_color(tauri::window::Color(15, 15, 15, 255))
        .on_navigation(|url| {
            if allowed(url) || url.as_str() == "about:blank" {
                true
            } else {
                external(url);
                false
            }
        })
        .on_new_window(move |url, _| {
            if allowed(&url) {
                if let Some(view) = handle.get_webview("site") {
                    let _ = view.navigate(url);
                }
            } else {
                external(&url);
            }
            NewWindowResponse::Deny
        });
    let view = win.add_child(
        builder,
        tauri::PhysicalPosition::new(0, top as i32),
        tauri::PhysicalSize::new(client.width, client.height.saturating_sub(top)),
    )?;
    engine::attach(&view)?;
    pins::load(&win);
    if zoom != 100 {
        view.set_zoom(zoom as f64 / 100.)?;
    }
    let copy = win.clone();
    win.on_window_event(move |event| match event {
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } => {
            bar::layout(&copy)
        }
        tauri::WindowEvent::CloseRequested { .. } => copy.app_handle().exit(0),
        _ => {}
    });
    view.set_focus()?;
    extensions::bootstrap(view, root, setup);
    Ok(())
}
fn main() {
    let result = tauri::Builder::default()
        .setup(|app| start(app).map_err(Into::into))
        .invoke_handler(tauri::generate_handler![panel::action, extensions::manage])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        bar::error(&format!("Не удалось открыть YouTube. Проверьте WebView2 и права записи в папку приложения.\n{e}"));
    }
}
