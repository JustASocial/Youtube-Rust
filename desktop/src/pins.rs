use super::*;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{fs, io::Cursor, path::Path, sync::Mutex};

struct Icon {
    id: String,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}
static PINS: Mutex<Vec<Icon>> = Mutex::new(Vec::new());
pub fn image(path: &Path, m: &Value) -> Option<Vec<u8>> {
    let icons = m["icons"]
        .as_object()
        .or_else(|| m["action"]["default_icon"].as_object())?;
    let name = icons
        .iter()
        .filter_map(|(s, v)| Some((s.parse::<u32>().ok()?, v.as_str()?)))
        .min_by_key(|(size, _)| size.abs_diff(48))?
        .1;
    let base = path.canonicalize().ok()?;
    let p = base
        .join(name.trim_start_matches('/'))
        .canonicalize()
        .ok()?;
    if !p.starts_with(&base) || p.metadata().ok()?.len() > 524288 {
        return None;
    }
    let bytes = fs::read(p).ok()?;
    bytes.starts_with(b"\x89PNG\r\n\x1a\n").then_some(bytes)
}
fn decode(root: &Path, key: &str) -> Result<Icon> {
    ensure!(package::valid_id(key), "ID");
    let filter = fs::read_to_string(root.join("filter-id")).unwrap_or_default();
    let dir = root
        .join("Extensions")
        .join(if key == filter { "youtube-filter" } else { key });
    let bytes = image(&dir, &package::read(&dir)?).context("Нет значка PNG для закрепления")?;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info()?;
    let size = reader
        .output_buffer_size()
        .filter(|n| *n <= 4_194_304)
        .context("Значок слишком большой")?;
    let mut buf = vec![0; size];
    let out = reader.next_frame(&mut buf)?;
    let rgba = match out.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        _ => anyhow::bail!("Неподдерживаемый тип PNG"),
    };
    Ok(Icon {
        id: key.into(),
        width: out.width as usize,
        height: out.height as usize,
        rgba,
    })
}
pub fn load(w: &tauri::Window) {
    let st = w.state::<State>();
    if let Ok(text) = fs::read_to_string(st.root.join("pins")) {
        let list = text
            .lines()
            .take(8)
            .filter_map(|k| decode(&st.root, k).ok())
            .collect();
        *PINS.lock().unwrap() = list;
    }
}
pub fn count() -> usize {
    PINS.lock().unwrap().len()
}
pub fn contains(id: &str) -> bool {
    PINS.lock().unwrap().iter().any(|e| e.id == id)
}
pub fn update(w: &tauri::Window, id: &str, on: bool) -> Result<()> {
    let root = &w.state::<State>().root;
    let next = if on { Some(decode(root, id)?) } else { None };
    let mut icons = PINS.lock().unwrap();
    let mut ids: Vec<_> = icons
        .iter()
        .map(|e| e.id.clone())
        .filter(|k| k != id)
        .collect();
    if on {
        ensure!(ids.len() < 8, "Можно закрепить до 8 расширений");
        ids.push(id.to_owned())
    }
    fs::write(root.join("pins"), ids.join("\n"))?;
    icons.retain(|e| e.id != id);
    if let Some(icon) = next {
        icons.push(icon)
    }
    drop(icons);
    bar::repaint(w);
    Ok(())
}
pub fn launch(w: &tauri::Window, index: usize) {
    let id = PINS.lock().unwrap().get(index).map(|p| p.id.clone());
    if let (Some(key), Some(v)) = (id, w.get_webview("site")) {
        extensions::open_pin(v, key)
    }
}
pub fn raster(index: usize, side: usize, bg: u32, pixels: &mut [u32]) {
    let pins = PINS.lock().unwrap();
    let Some(img) = pins.get(index) else { return };
    for y in 0..side {
        for x in 0..side {
            let xi = (2 * x + 1) * img.width / (side * 2);
            let yi = (2 * y + 1) * img.height / (side * 2);
            let p = &img.rgba[(yi * img.width + xi) * 4..];
            let mix = |value: u8| {
                (value as u32 * p[3] as u32 + (bg & 255) * (255 - p[3] as u32) + 127) / 255
            };
            pixels[y * side + x] = (mix(p[0]) << 16) | (mix(p[1]) << 8) | mix(p[2]);
        }
    }
}
