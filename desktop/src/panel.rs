use super::*;
use anyhow::{bail, Context, Result};
use std::process::Command;
use tauri::{LogicalSize, Webview, WebviewWindowBuilder};

static OPENING: AtomicBool = AtomicBool::new(false);
fn size(w: &tauri::Window, mode: &str) -> Result<()> {
    let panel = w.get_webview_window("panel").context("Меню закрыто")?;
    let scale = w.scale_factor()?;
    let pos = w.inner_position()?;
    let client = w.inner_size()?.to_logical::<f64>(scale);
    let (width, height) = match mode {
        "extensions" => (580f64, 654f64),
        "about" => (396., 410.),
        "find" => (366., 270.),
        "remove" => (380., 244.),
        _ => (352., 330.),
    };
    let width = width.min(client.width - 16.);
    let height = height.min(client.height - 42.);
    let offset = if client.width > width + 152. {
        138.
    } else {
        8.
    };
    panel.set_size(LogicalSize::new(width, height))?;
    panel.set_position(tauri::PhysicalPosition::new(
        pos.x + ((client.width - width - offset) * scale) as i32,
        pos.y + bar::height(w) as i32 + 3,
    ))?;
    Ok(())
}
pub fn show(w: &tauri::Window, mode: &'static str) {
    if OPENING.swap(true, Relaxed) {
        return;
    }
    let win = w.clone();
    std::thread::spawn(move || {
        let res = (|| -> Result<()> {
            if let Some(p) = win.get_webview_window("panel") {
                p.eval(format!("window.change('{mode}')"))?;
                p.set_focus()?;
                return Ok(());
            }
            let state = win.state::<State>();
            let color = if state.light.load(Relaxed) { 247 } else { 25 };
            let p = WebviewWindowBuilder::new(
                win.app_handle(),
                "panel",
                WebviewUrl::App(locale::choose("index.html", "index.en.html").into()),
            )
            .data_directory(state.root.join("Interface"))
            .initialization_script(format!(
                "window.initial='{mode}';window.light={};",
                state.light.load(Relaxed)
            ))
            .on_navigation(|u| u.host_str() == Some("tauri.localhost"))
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .background_color(tauri::window::Color(color, color, color, 255))
            .owner_raw(win.hwnd()?)
            .title(locale::choose("YouTube • Меню", "YouTube • Menu"))
            .decorations(false)
            .visible(false)
            .resizable(false)
            .skip_taskbar(true)
            .shadow(false)
            .theme(Some(tauri::Theme::Dark))
            .inner_size(352., 330.)
            .build()?;
            size(&win, mode)?;
            p.show()?;
            p.set_focus()?;
            Ok(())
        })();
        OPENING.store(false, Relaxed);
        if let Err(e) = res {
            bar::error(&e.to_string());
        }
    });
}
pub fn zoom(w: &tauri::Window, step: i32) -> Result<u32> {
    let state = w.state::<State>();
    let z = if step == 0 {
        100
    } else {
        (state.zoom.load(Relaxed) as i32 + step * 10).clamp(50, 200) as u32
    };
    w.get_webview("site")
        .context("YouTube")?
        .set_zoom(z as f64 / 100.)?;
    state.zoom.store(z, Relaxed);
    std::fs::write(state.root.join("zoom"), z.to_string())?;
    Ok(z)
}
pub fn check(v: &Webview) -> Result<()> {
    if v.label() != "panel" || v.url()?.host_str() != Some("tauri.localhost") {
        bail!("Доступ запрещён")
    }
    Ok(())
}
fn chrome(url: &str) -> Result<()> {
    for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(dir) = std::env::var_os(root) {
            let path = PathBuf::from(dir).join(r"Google\Chrome\Application\chrome.exe");
            if path.is_file() {
                Command::new(path).arg(url).spawn()?;
                return Ok(());
            }
        }
    }
    bail!("Google Chrome не найден")
}
fn cast() -> Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let input = |(k, flags)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [
        (VK_LWIN, 0),
        (VK_K, 0),
        (VK_K, KEYEVENTF_KEYUP),
        (VK_LWIN, KEYEVENTF_KEYUP),
    ]
    .map(input);
    if unsafe { SendInput(4, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) } != 4 {
        bail!("Нажмите Win + K для трансляции экрана")
    }
    Ok(())
}
#[tauri::command]
pub async fn action(
    webview: Webview,
    op: String,
    value: String,
) -> Result<serde_json::Value, String> {
    run(webview, &op, &value).map_err(|e| locale::message(&format!("{e:#}")))
}
fn run(v: Webview, op: &str, value: &str) -> Result<serde_json::Value> {
    use serde_json::json;
    check(&v)?;
    let w = v.get_window("main").context("Окно закрыто")?;
    let site = w.get_webview("site").context("YouTube")?;
    let state = w.state::<State>();
    let setup = state.root.with_file_name("YouTubeSetup.exe");
    let installed = setup.is_file() && state.root.with_file_name(".installed").is_file();
    let url = || -> Result<tauri::Url> {
        let u = site.url()?;
        if !allowed(&u) || !u.host_str().unwrap_or("").ends_with("youtube.com") {
            bail!("Сначала откройте страницу YouTube")
        }
        Ok(u)
    };
    match op {
        "state" => {
            return Ok(
                json!({"zoom":state.zoom.load(Relaxed),"installed":installed,"light":state.light.load(Relaxed),"version":env!("CARGO_PKG_VERSION")}),
            )
        }
        "size" => size(&w, value)?,
        "close" => v.window().destroy()?,
        "theme" => {
            let light = value == "light";
            let file = state.root.join("light");
            if light {
                std::fs::write(&file, b"1")?
            } else if file.exists() {
                std::fs::remove_file(file)?
            }
            state.light.store(light, Relaxed);
            bar::repaint(&w);
        }
        "zoom" => return Ok(json!(zoom(&w, value.parse::<i32>()?.clamp(-1, 1))?)),
        "fullscreen" => engine::fullscreen(&w, !state.full.load(Relaxed)),
        "copy" => arboard::Clipboard::new()?.set_text(url()?.to_string())?,
        "chrome" => chrome(url()?.as_str())?,
        "print" => site.print()?,
        "cast" => cast()?,
        "edit" => match value {
            "copy" | "cut" | "paste" | "selectAll" => {
                site.eval(format!("document.execCommand('{value}')"))?
            }
            _ => bail!("Команда не поддерживается"),
        },
        "find" | "previous" => {
            let term = serde_json::to_string(value)?;
            site.eval(format!(
                "window.find({term}, false, {}, true)",
                op == "previous"
            ))?;
        }
        "store" => open::that_detached("https://chromewebstore.google.com/category/extensions")?,
        "pip" => site.eval(locale::message(include_str!("pip.js")))?,
        "reload" => site.reload()?,
        "folder" => open::that_detached(state.root.parent().unwrap())?,
        "remove" if installed => {
            Command::new(setup).arg("--uninstall").spawn()?;
        }
        _ => bail!("Недоступно"),
    }
    Ok(json!(null))
}
