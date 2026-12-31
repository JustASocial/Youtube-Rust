use super::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, BOOL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub fn fullscreen(w: &tauri::Window, on: bool) {
    if w.set_fullscreen(on).is_ok() {
        w.state::<State>().full.store(on, Relaxed);
        bar::layout(w);
    }
}
pub fn back(w: &tauri::Window) {
    if let Some(v) = w.get_webview("site") {
        let _ = v.with_webview(|wv| unsafe {
            if let Ok(c) = wv.controller().CoreWebView2() {
                let _ = c.GoBack();
            }
        });
    }
}
static MIN: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(true);
pub fn active(w: &tauri::Window, active: bool) {
    if ACTIVE.swap(active, Relaxed) != active && !MIN.load(Relaxed) {
        apply_memory(w, false, !active);
    }
}
pub fn memory(w: &tauri::Window, hidden: bool) {
    if MIN.swap(hidden, Relaxed) == hidden {
        return;
    }
    apply_memory(w, hidden, hidden || !ACTIVE.load(Relaxed));
}
fn apply_memory(w: &tauri::Window, hidden: bool, low: bool) {
    if let Some(v) = w.get_webview("site") {
        let _ = v.with_webview(move |wv| unsafe {
            let ctl = wv.controller();
            let _ = ctl.SetIsVisible(!hidden);
            if let Ok(api) = ctl
                .CoreWebView2()
                .and_then(|c| c.cast::<ICoreWebView2_19>())
            {
                let _ = api.SetMemoryUsageTargetLevel(if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                });
            }
        });
    }
}
pub fn attach(view: &tauri::Webview) -> tauri::Result<()> {
    let win = view.window();
    view.with_webview(move |wv| unsafe {
        let ctl = wv.controller();
        let Ok(core) = ctl.CoreWebView2() else { return };
        let mut token = 0;
        let w = win.clone();
        let _ = core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |source, _| {
                if let Some(c) = source {
                    let mut can = BOOL(0);
                    c.CanGoBack(&mut can)?;
                    w.state::<State>().back.store(can.as_bool(), Relaxed);
                    bar::repaint(&w);
                }
                Ok(())
            })),
            &mut token,
        );
        let w = win.clone();
        let _ = core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |source, _| {
                if let Some(c) = source {
                    let mut on = BOOL(0);
                    c.ContainsFullScreenElement(&mut on)?;
                    fullscreen(&w, on.as_bool());
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = ctl.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut key = 0;
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP;
                    a.KeyEventKind(&mut kind)?;
                    a.VirtualKey(&mut key)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        let alt = GetKeyState(VK_MENU as i32) < 0;
                        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                        let full = win.state::<State>().full.load(Relaxed);
                        match key as u16 {
                            VK_F11 => fullscreen(&win, !full),
                            VK_ESCAPE if full => {
                                if let Some(v) = win.get_webview("site") {
                                    let _ = v.eval(
                                        "if(document.fullscreenElement)document.exitFullscreen()",
                                    );
                                }
                                fullscreen(&win, false)
                            }
                            VK_F if alt => panel::show(&win, "menu"),
                            VK_E if alt => panel::show(&win, "extensions"),
                            VK_P if alt => {
                                if let Some(v) = win.get_webview("site") {
                                    let _ = v.eval(locale::message(include_str!("pip.js")));
                                }
                            }
                            VK_OEM_PLUS | VK_ADD | VK_OEM_MINUS | VK_SUBTRACT | VK_0 if ctrl => {
                                let n = match key as u16 {
                                    VK_0 => 0,
                                    VK_SUBTRACT | VK_OEM_MINUS => -1,
                                    _ => 1,
                                };
                                let _ = panel::zoom(&win, n);
                            }
                            _ => return Ok(()),
                        }
                        a.SetHandled(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    })
}
