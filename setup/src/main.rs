#![windows_subsystem = "windows"]
#[path = "../../locale.rs"]
mod locale;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{WebviewUrl, WebviewWindowBuilder};

const APP: &[u8] = include_bytes!("../../target/release/YouTube.exe");
const DLL: &[u8] = include_bytes!("../../target/release/WebView2Loader.dll");
const MARKER: &[u8] = b"local.youtube.desktop/1";
const FILES: [&str; 4] = [
    "YouTube.exe",
    "WebView2Loader.dll",
    "YouTubeSetup.exe",
    ".installed",
];
static BUSY: AtomicBool = AtomicBool::new(false);
fn here() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .context("Нет папки")?
        .to_owned())
}
fn installed(p: &Path) -> bool {
    fs::read(p.join(".installed")).is_ok_and(|v| v == MARKER)
}
fn removing() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--uninstall")
}
fn shell(script: &str, p: &Path, desktop: bool) -> Command {
    let mut c = Command::new("powershell.exe");
    c.creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            script,
        ])
        .env("YT_HOME", p)
        .env("YT_DESKTOP", if desktop { "1" } else { "0" })
        .env("YT_PID", std::process::id().to_string());
    c
}
fn powershell(script: &str, p: &Path, desktop: bool) -> Result<String> {
    let out = shell(script, p, desktop).output()?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn owner(v: &tauri::Webview) -> Result<()> {
    ensure!(
        v.label() == "setup" && v.url()?.host_str() == Some("tauri.localhost"),
        "Нет доступа"
    );
    Ok(())
}
fn default_dir() -> Result<PathBuf> {
    let base = dirs::data_local_dir().context("Не найден LocalAppData")?;
    let file = base.join("local.youtube.setup").join("location.txt");
    if let Ok(p) = fs::read_to_string(file) {
        let dir = PathBuf::from(p);
        if installed(&dir) {
            return Ok(dir);
        }
    }
    Ok(base.join("Programs").join("YouTube Desktop"))
}
fn install(dir: &Path, desktop: bool, register: bool) -> Result<()> {
    ensure!(
        dir.is_absolute() && dir.parent().is_some() && dir.to_string_lossy().len() < 210,
        "Введите полный путь к папке приложения"
    );
    fs::create_dir_all(dir)?;
    let dir = &dir.canonicalize()?;
    if !installed(dir) {
        ensure!(
            fs::read_dir(dir)?.next().is_none(),
            "Выберите пустую папку. Чужие файлы не будут заменены."
        );
    }
    let exe = std::env::current_exe()?;
    ensure!(
        exe.canonicalize()?.parent() != Some(dir),
        "Запустите установщик из папки Release"
    );
    let setup = fs::read(exe)?;
    let parts: [&[u8]; 4] = [APP, DLL, &setup, MARKER];
    let staging = dir.join(format!(".setup-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let mut replaced = vec![];
    let result = (|| -> Result<()> {
        for (name, data) in FILES.into_iter().zip(parts) {
            let path = staging.join(name);
            fs::write(&path, data)?;
            ensure!(fs::read(path)? == data, "Ошибка проверки {name}");
        }
        for name in FILES {
            let target = dir.join(name);
            let old = staging.join(format!("old-{name}"));
            if target.exists() {
                fs::rename(&target, &old).context("Закройте YouTube и повторите установку")?;
            }
            replaced.push((target.clone(), old));
            fs::rename(staging.join(name), target)?;
        }
        if register {
            let display = dir.to_string_lossy();
            let plain = Path::new(display.strip_prefix(r"\\?\").unwrap_or(&display));
            powershell(include_str!("register.ps1"), plain, desktop)?;
            let settings = dirs::data_local_dir().unwrap().join("local.youtube.setup");
            let _ = fs::create_dir_all(&settings);
            let _ = fs::write(
                settings.join("location.txt"),
                plain.to_string_lossy().as_bytes(),
            );
        }
        Ok(())
    })();
    if result.is_err() {
        for (target, backup) in replaced.iter().rev() {
            if target.is_file() {
                fs::remove_file(target)?;
            }
            if backup.exists() {
                fs::rename(backup, target)?;
            }
        }
    }
    fs::remove_dir_all(&staging)?;
    result
}
fn uninstall() -> Result<()> {
    let dir = here()?;
    ensure!(installed(&dir), "Нет отметки установленной копии");
    let app = dir.join("YouTube.exe");
    if app.exists() {
        fs::remove_file(&app).context("Закройте YouTube и повторите удаление")?;
    }
    powershell(include_str!("remove.ps1"), &dir, false)?;
    // The setup executable and its loader remain mapped until this process exits.
    shell(r#"
      Wait-Process -Id ([int]$env:YT_PID) -ErrorAction SilentlyContinue
      foreach ($name in 'YouTubeSetup.exe','WebView2Loader.dll','.installed') {
        Remove-Item -LiteralPath (Join-Path $env:YT_HOME $name) -Force -ErrorAction SilentlyContinue
      }
      if (!(Get-ChildItem -LiteralPath $env:YT_HOME -Force)) { [IO.Directory]::Delete($env:YT_HOME,$false) }
    "#,&dir,false).spawn()?;
    Ok(())
}
fn run(v: &tauri::Webview, mode: &str, path: &str, desktop: bool) -> Result<Value> {
    owner(v)?;
    let window = v.window();
    let remove = removing();
    let dir = PathBuf::from(path.trim());
    match mode {
        "init" => {
            let p = if remove { here()? } else { default_dir()? };
            return Ok(
                json!({"path":p,"remove":remove,"installed":installed(&p),"size":(APP.len()+DLL.len()+std::env::current_exe()?.metadata()?.len() as usize)/1048576,"version":env!("CARGO_PKG_VERSION")}),
            );
        }
        "min" => window.minimize()?,
        "drag" => window.start_dragging()?,
        "close" => window.close()?,
        "choose" if !remove => {
            let out = powershell(
                r#"
              $ErrorActionPreference='Stop'
              [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
              $folder=(New-Object -ComObject Shell.Application).BrowseForFolder(0,'YouTube Desktop',0x51,0)
              if ($folder) { [Console]::WriteLine($folder.Self.Path) }
            "#,
                Path::new(""),
                false,
            )?;
            if out.is_empty() {
                return Ok(Value::Null);
            }
            let mut p = PathBuf::from(out);
            if !installed(&p) && p.file_name().is_none_or(|n| n != "YouTube Desktop") {
                p.push("YouTube Desktop")
            }
            return Ok(json!(p));
        }
        "install" if !remove => install(&dir, desktop, true)?,
        "uninstall" if remove => uninstall()?,
        "launch" if !remove && installed(&dir) => {
            let target = dir.join("YouTube.exe");
            ensure!(
                fs::read(&target)? == APP,
                "Установленный файл изменён. Повторите установку."
            );
            Command::new(target).spawn()?;
            window.close()?;
        }
        _ => bail!("Недоступно"),
    }
    Ok(Value::Null)
}
#[tauri::command]
async fn setup_action(
    webview: tauri::Webview,
    mode: String,
    path: String,
    desktop: bool,
) -> Result<Value, String> {
    let lock = matches!(mode.as_str(), "install" | "uninstall" | "choose");
    if lock && BUSY.swap(true, Ordering::SeqCst) {
        return Err(locale::message("Уже выполняется операция"));
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        run(&webview, &mode, &path, desktop).map_err(|e| locale::message(&format!("{e:#}")))
    })
    .await;
    if lock {
        BUSY.store(false, Ordering::SeqCst);
    }
    result.map_err(|e| e.to_string())?
}
fn main() {
    if let Some(path) = std::env::args_os()
        .nth(1)
        .filter(|s| s == "--verify")
        .and_then(|_| std::env::args_os().nth(2))
    {
        let dir = PathBuf::from(path);
        if dir.exists() || install(&dir, false, false).is_err() {
            std::process::exit(1)
        }
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![setup_action])
        .setup(|app| {
            let w = WebviewWindowBuilder::new(
                app,
                "setup",
                WebviewUrl::App(locale::choose("setup.html", "setup.en.html").into()),
            )
            .on_navigation(|u| u.host_str() == Some("tauri.localhost"))
            .title("YouTube")
            .inner_size(550., 500.)
            .min_inner_size(436., 420.)
            .decorations(false)
            .shadow(false)
            .theme(Some(tauri::Theme::Dark))
            .background_color(tauri::window::Color(25, 25, 25, 255))
            .center()
            .build()?;
            w.on_window_event(|e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    if BUSY.load(Ordering::SeqCst) {
                        api.prevent_close();
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("WebView2");
}
