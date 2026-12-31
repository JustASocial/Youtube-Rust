use super::*;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    sync::{mpsc, Mutex},
    time::Duration,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

pub const PACKAGES: &[(&str, &[u8])] = &[
    (
        "youtube-filter",
        include_bytes!("../packages/youtube-filter.zip"),
    ),
    (
        "mnjggcdmjocbbbhaepdhchncahnbgone",
        include_bytes!("../packages/mnjggcdmjocbbbhaepdhchncahnbgone.crx"),
    ),
    (
        "gebbhagfogifgggkldgodflihgfeippi",
        include_bytes!("../packages/gebbhagfogifgggkldgodflihgfeippi.crx"),
    ),
    (
        "hkgfoiooedgoejojocmhlaklaeopbecg",
        include_bytes!("../packages/hkgfoiooedgoejojocmhlaklaeopbecg.crx"),
    ),
    (
        "ponfpcnoihfmfllpaingbgckeeldkhle",
        include_bytes!("../packages/ponfpcnoihfmfllpaingbgckeeldkhle.crx"),
    ),
];
static LOCK: Mutex<()> = Mutex::new(());
static REVIEW: Mutex<Option<(String, tempfile::TempDir)>> = Mutex::new(None);
type Tx = mpsc::Sender<Result<Value>>;

unsafe fn info(e: &ICoreWebView2BrowserExtension) -> Result<Value> {
    let mut p = PWSTR::null();
    e.Id(&mut p)?;
    let id = take_pwstr(p);
    e.Name(&mut p)?;
    let name = take_pwstr(p);
    let mut enabled = BOOL(0);
    e.IsEnabled(&mut enabled)?;
    Ok(json!({"id":id,"name":name,"enabled":enabled.as_bool()}))
}
unsafe fn enumerate(
    list: ICoreWebView2BrowserExtensionList,
    op: &str,
    key: &str,
    tx: &Tx,
) -> Result<()> {
    let mut n = 0;
    list.Count(&mut n)?;
    let mut rows = vec![];
    for i in 0..n {
        let ext = list.GetValueAtIndex(i)?;
        let item = info(&ext)?;
        if op == "list" {
            rows.push(item);
            continue;
        }
        if item["id"] != key {
            continue;
        }
        let result = tx.clone();
        let cb = move |r: windows::core::Result<()>| {
            let _ = result.send(r.map(|_| json!(true)).map_err(Into::into));
            Ok(())
        };
        match op {
            "remove" => ext.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(
                cb,
            )))?,
            "enable" | "disable" => ext.Enable(
                op == "enable",
                &BrowserExtensionEnableCompletedHandler::create(Box::new(cb)),
            )?,
            _ => bail!("Недоступно"),
        }
        return Ok(());
    }
    ensure!(op == "list", "Расширение не найдено");
    let _ = tx.send(Ok(json!(rows)));
    Ok(())
}
// All COM objects stay on the STA. Only owned data crosses into the blocking worker.
fn engine(v: &tauri::Webview, op: &str, key: &str) -> Result<Value> {
    let (tx, rx) = mpsc::channel::<Result<Value>>();
    let op = op.to_owned();
    let key = key.to_owned();
    v.with_webview(move |wv| unsafe {
        let r = (|| -> Result<()> {
            let profile = wv
                .controller()
                .CoreWebView2()?
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .cast::<ICoreWebView2Profile7>()?;
            let reply = tx.clone();
            if op == "add" {
                profile.AddBrowserExtension(
                    &HSTRING::from(key),
                    &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
                        move |result, e| {
                            let status = (|| -> Result<Value> {
                                result.context("WebView2 отклонил пакет")?;
                                info(&e.context("Нет данных расширения")?)
                            })();
                            let _ = reply.send(status);
                            Ok(())
                        },
                    )),
                )?;
            } else {
                profile.GetBrowserExtensions(
                    &ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                        move |result, list| {
                            let status = (|| -> Result<()> {
                                result?;
                                enumerate(list.context("Нет профиля")?, &op, &key, &reply)
                            })();
                            if let Err(e) = status {
                                let _ = reply.send(Err(e));
                            }
                            Ok(())
                        },
                    )),
                )?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            let _ = tx.send(Err(e));
        }
    })?;
    rx.recv_timeout(Duration::from_secs(45))
        .context("WebView2 не ответил")?
}
fn folder(root: &Path) -> Result<PathBuf> {
    let dir = root.join("Extensions");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
const ENHANCER: &str = "ponfpcnoihfmfllpaingbgckeeldkhle";
// Apply only to the private, verified unpacked copy. Keep the options action and storage migrations.
fn quiet_enhancer(path: &Path) -> Result<()> {
    let worker = path.join("js/service-worker.js");
    let mut js = fs::read_to_string(&worker)?;
    if !js.contains("www.mrfdev.com/event?n=install") {
        return Ok(());
    }
    let start = js
        .find("chrome.runtime.setUninstallURL(")
        .context("Неизвестный формат Enhancer")?;
    let listener = js[start..]
        .find("chrome.runtime.onInstalled.addListener")
        .context("Нет обработчика установки Enhancer")?
        + start;
    js.replace_range(start..listener, "");
    let marker = r#"if("install"===c.reason)"#;
    let from = js.find(marker).context("Неизвестный обработчик Enhancer")? + marker.len();
    let to = js[from..]
        .find("chrome.storage.local.set({date:Date.now()")
        .context("Не найдена инициализация Enhancer")?
        + from;
    ensure!(
        js[from..to].contains("youtube_tabs_open")
            && js[from..to].contains("mrfdev.com/event?n=install"),
        "Изменён сценарий установки Enhancer"
    );
    js.replace_range(from..to, "");
    fs::write(worker, js)?;
    Ok(())
}
fn install(v: &tauri::Webview, root: &Path, key: &str, temp: tempfile::TempDir) -> Result<Value> {
    if key == ENHANCER {
        quiet_enhancer(temp.path())?;
    }
    let dest = folder(root)?.join(key);
    let backup = tempfile::tempdir_in(root)?;
    let old = backup.path().join("previous");
    if dest.exists() {
        fs::rename(&dest, &old)?
    }
    let result = (|| -> Result<Value> {
        fs::rename(temp.path(), &dest)?;
        engine(v, "add", &dest.to_string_lossy())
    })();
    if result.is_err() {
        let _ = fs::rename(&dest, temp.path());
        if old.exists() {
            fs::rename(old, dest)?;
        }
    }
    result
}
fn bundle(v: &tauri::Webview, root: &Path, key: &str) -> Result<Value> {
    let (_, bytes) = PACKAGES
        .iter()
        .find(|(k, _)| *k == key)
        .context("Неизвестный пакет")?;
    let temp = tempfile::tempdir_in(root)?;
    package::unpack(key, bytes, temp.path())?;
    install(v, root, key, temp)
}
fn filter_id(root: &Path) -> Result<String> {
    Ok(fs::read_to_string(root.join("filter-id"))?)
}
fn save_filter(root: &Path, obj: &Value) -> Result<()> {
    Ok(fs::write(
        root.join("filter-id"),
        obj["id"].as_str().context("Нет ID")?,
    )?)
}
pub struct Startup {
    registered: bool,
    upgrade: bool,
}
impl Startup {
    pub fn defer_navigation(&self) -> bool {
        !self.registered || self.upgrade
    }
}
pub fn startup(root: &Path) -> Startup {
    let registered = fs::read_to_string(root.join("registered")).ok().as_deref() == root.to_str();
    // Respect explicit removal. Inspect the bundled extension alone, not the entire profile.
    let dir = root.join("Extensions/youtube-filter");
    let upgrade = package::read(&dir).is_ok_and(|manifest| manifest["version"] == "1.0.0");
    Startup {
        registered,
        upgrade,
    }
}
fn update_filter(v: &tauri::Webview, root: &Path) -> Result<()> {
    let id = filter_id(root).unwrap_or_default();
    let rows = engine(v, "list", "")?;
    let off = rows
        .as_array()
        .context("Список")?
        .iter()
        .any(|e| e["id"] == id && e["enabled"] == false);
    let obj = bundle(v, root, "youtube-filter")?;
    save_filter(root, &obj)?;
    if off {
        engine(v, "disable", obj["id"].as_str().context("Нет ID")?)?;
    }
    Ok(())
}
pub fn bootstrap(v: tauri::Webview, root: PathBuf, setup: Startup) {
    if setup.registered && !setup.upgrade {
        let enhancer = root.join("Extensions").join(ENHANCER);
        if enhancer.is_dir() && !root.join("quiet-enhancer").exists() {
            std::thread::spawn(move || {
                let _guard = LOCK.lock().unwrap();
                let result = (|| -> Result<()> {
                    let temp = tempfile::tempdir_in(&root)?;
                    package::copy_tree(&enhancer, temp.path())?;
                    let rows = engine(&v, "list", "")?;
                    let disabled = rows
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r["id"] == ENHANCER && r["enabled"] == false);
                    install(&v, &root, ENHANCER, temp)?;
                    if disabled {
                        engine(&v, "disable", ENHANCER)?;
                    }
                    fs::write(root.join("quiet-enhancer"), b"1")?;
                    Ok(())
                })();
                if let Err(e) = result {
                    bar::error(&format!("Enhancer — {e:#}"));
                }
            });
        }
        return;
    }
    std::thread::spawn(move || {
        let _guard = LOCK.lock().unwrap();
        let mut errors = vec![];
        let first = !root.join("registered").is_file();
        if setup.upgrade {
            if let Err(e) = update_filter(&v, &root) {
                errors.push(format!("YouTube filter — {e:#}"));
            }
        }
        if first {
            for (key, _) in PACKAGES {
                match bundle(&v, &root, key) {
                    Ok(obj) => {
                        if *key == ENHANCER {
                            let _ = fs::write(root.join("quiet-enhancer"), b"1");
                        }
                        if *key == "youtube-filter" {
                            let _ = save_filter(&root, &obj);
                        }
                    }
                    Err(e) => errors.push(format!("{key} — {e:#}")),
                }
            }
        } else if !setup.registered {
            let dir = root.join("Extensions");
            for file in fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = file.path();
                if setup.upgrade && file.file_name() == "youtube-filter" {
                    continue;
                }
                if !p.join("manifest.json").is_file() {
                    continue;
                }
                match engine(&v, "add", &p.to_string_lossy()) {
                    Ok(obj) => {
                        if file.file_name() == "youtube-filter" {
                            let _ = save_filter(&root, &obj);
                        }
                    }
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }
        let _ = fs::write(root.join("registered"), root.to_string_lossy().as_bytes());
        // Extensions now see the very first document. No duplicate load or late reload.
        if let Err(e) = v.navigate(HOME.parse().unwrap()) {
            errors.push(e.to_string());
        }
        if !errors.is_empty() {
            let _ = fs::write(root.join("install-errors.txt"), errors.join("\n"));
            bar::error(&format!(
                "Не удалось установить часть расширений. Повторите в меню расширений.\n{}",
                errors.join("\n")
            ));
        }
    });
}
#[tauri::command]
pub async fn manage(webview: tauri::Webview, op: String, key: String) -> Result<Value, String> {
    panel::check(&webview).map_err(|e| locale::message(&e.to_string()))?;
    let v = webview.get_webview("site").ok_or("YouTube")?;
    let root = v.state::<State>().root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = LOCK.lock().unwrap();
        run(&v, &root, &op, &key).map_err(|e| locale::message(&format!("{e:#}")))
    })
    .await
    .map_err(|e| e.to_string())?
}
pub fn open_pin(v: tauri::Webview, key: String) {
    std::thread::spawn(move || {
        let root = &v.state::<State>().root;
        if key == "hkgfoiooedgoejojocmhlaklaeopbecg" {
            let _ = v.eval(locale::message(include_str!("pip.js")));
            return;
        }
        if key == filter_id(root).unwrap_or_default() || run(&v, root, "options", &key).is_err() {
            panel::show(&v.window(), "extensions");
        }
    });
}
fn run(v: &tauri::Webview, root: &Path, op: &str, key: &str) -> Result<Value> {
    let dir = folder(root)?;
    let id = filter_id(root).unwrap_or_default();
    let local = |k: &str| {
        dir.join(if !k.is_empty() && k == id {
            "youtube-filter"
        } else {
            k
        })
    };
    match op {
        "list" => {
            let mut rows = engine(v, "list", "")?;
            rows.as_array_mut().context("Список")?.retain(|row| {
                !matches!(
                    row["id"].as_str(),
                    Some("dgiklkfkllikcanfonkcabmbdfmgleag" | "mhjfbmdgcfjbbpaeojofohoefgiehjai")
                )
            });
            for row in rows.as_array_mut().context("Список")? {
                let Some(k) = row["id"].as_str() else {
                    continue;
                };
                if !package::valid_id(k) {
                    continue;
                }
                if let Ok(m) = package::details(&local(k)) {
                    let pinned = pins::contains(k);
                    row["name"] = m["name"].clone();
                    row["pinned"] = json!(pinned);
                    row["icon"] = m["icon"].clone();
                    row["version"] = m["version"].clone();
                    row["options"] = m["options"].clone();
                }
            }
            let missing: Vec<_> = PACKAGES
                .iter()
                .filter(|(k, _)| {
                    let sk = if *k == "youtube-filter" {
                        id.as_str()
                    } else {
                        *k
                    };
                    !rows.as_array().unwrap().iter().any(|r| r["id"] == sk)
                })
                .map(|(k, _)| *k)
                .collect();
            Ok(json!({"rows":rows,"missing":missing}))
        }
        "profiles" => {
            let mut rows = vec![];
            for (source, k, p) in package::profiles() {
                if let Ok(mut m) = package::details(&p) {
                    m["key"] = json!(format!("{source}/{k}"));
                    m["source"] = json!(source);
                    rows.push(m);
                }
            }
            Ok(json!(rows))
        }
        "review" | "import" | "export" => {
            let temp = tempfile::tempdir_in(root)?;
            let id = if op == "review" {
                let id = package::store_id(key)?;
                package::download(&id, temp.path())?;
                id
            } else {
                let (_, id, path) = package::profiles()
                    .into_iter()
                    .find(|(s, k, _)| format!("{s}/{k}") == key)
                    .context("Расширение больше не найдено в профиле")?;
                if op == "export" {
                    let export = dirs::download_dir()
                        .context("Загрузки")?
                        .join("YouTube Extensions");
                    fs::create_dir_all(&export)?;
                    let out = tempfile::Builder::new()
                        .prefix(&format!("{id}-"))
                        .tempdir_in(export)?;
                    package::copy_tree(&path, out.path())?;
                    let p = out.keep();
                    open::that_detached(&p)?;
                    return Ok(json!(p));
                }
                package::copy_tree(&path, temp.path())?;
                id
            };
            let mut m = package::details(temp.path())?;
            m["key"] = json!(id);
            *REVIEW.lock().unwrap() = Some((id, temp));
            Ok(m)
        }
        "install" => {
            let (id, tmp) = REVIEW
                .lock()
                .unwrap()
                .take()
                .context("Сначала проверьте расширение")?;
            ensure!(id == key, "Пакет изменился");
            install(v, root, key, tmp)
        }
        "restore" => {
            let obj = bundle(v, root, key)?;
            if key == "youtube-filter" {
                save_filter(root, &obj)?;
            }
            Ok(obj)
        }
        "pin" | "unpin" => {
            ensure!(package::valid_id(key), "ID");
            pins::update(&v.window(), key, op == "pin")?;
            Ok(json!(true))
        }
        "remove" | "enable" | "disable" => {
            ensure!(package::valid_id(key), "ID");
            let r = engine(v, op, key)?;
            if op != "enable" && pins::contains(key) {
                pins::update(&v.window(), key, false)?;
            }
            if op == "remove" && local(key).exists() {
                fs::remove_dir_all(local(key))?;
            }
            Ok(r)
        }
        "options" => {
            ensure!(package::valid_id(key), "ID");
            let m = package::details(&local(key))?;
            let path = m["options"]
                .as_str()
                .context("Настроек нет")?
                .trim_start_matches('/');
            let u: tauri::Url = format!("chrome-extension://{key}/{path}").parse()?;
            ensure!(u.host_str() == Some(key), "ID");
            if let Some(p) = v.get_webview_window("options") {
                p.destroy()?;
            }
            tauri::WebviewWindowBuilder::new(v.app_handle(), "options", WebviewUrl::External(u))
                .data_directory(root.join("Browser"))
                .additional_browser_args(BROWSER_ARGS)
                .browser_extensions_enabled(true)
                .theme(Some(tauri::Theme::Dark))
                .title(
                    m["name"]
                        .as_str()
                        .unwrap_or(locale::choose("Настройки", "Settings")),
                )
                .inner_size(900., 680.)
                .on_navigation(|u| u.scheme() == "chrome-extension")
                .on_new_window(|u, _| {
                    external(&u);
                    NewWindowResponse::Deny
                })
                .build()?;
            Ok(json!(true))
        }
        _ => bail!("Неизвестная операция"),
    }
}
