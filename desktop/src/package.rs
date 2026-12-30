use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Message)]
struct Proof {
    #[prost(bytes, tag = "1")]
    key: Vec<u8>,
    #[prost(bytes, tag = "2")]
    signature: Vec<u8>,
}
#[derive(Clone, Message)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ec: Vec<Proof>,
    #[prost(bytes, tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Clone, Message)]
struct SignedData {
    #[prost(bytes, tag = "1")]
    id: Vec<u8>,
}

pub fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
pub fn store_id(text: &str) -> Result<String> {
    let s = text.trim();
    if valid_id(s) {
        return Ok(s.into());
    }
    let u = tauri::Url::parse(s).context("Вставьте ссылку на расширение или его ID")?;
    ensure!(
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some("chromewebstore.google.com" | "chrome.google.com")
            ),
        "Нужна ссылка из Chrome Web Store"
    );
    Ok(u.path_segments()
        .and_then(|mut segments| segments.find(|s| valid_id(s)))
        .context("В ссылке нет ID расширения")?
        .to_owned())
}
fn spki_data(bytes: &[u8]) -> Option<&[u8]> {
    fn der<'a>(input: &mut &'a [u8], tag: u8) -> Option<&'a [u8]> {
        if *input.first()? != tag {
            return None;
        }
        let mut len = usize::from(*input.get(1)?);
        *input = input.get(2..)?;
        if len >= 128 {
            let n = len - 128;
            if n == 0 || n > 4 {
                return None;
            }
            len = input
                .get(..n)?
                .iter()
                .fold(0, |v, b| (v << 8) | usize::from(*b));
            *input = input.get(n..)?;
        }
        let val = input.get(..len)?;
        *input = input.get(len..)?;
        Some(val)
    }
    let mut seq = der(&mut &bytes[..], 0x30)?;
    der(&mut seq, 0x30)?;
    der(&mut seq, 3)?.strip_prefix(&[0])
}
fn verify<'a>(id: &str, bytes: &'a [u8]) -> Result<(&'a [u8], String)> {
    use ring::signature::*;
    ensure!(
        bytes.len() > 12 && bytes[..8] == *b"Cr24\x03\0\0\0",
        "Google не вернул пакет CRX3"
    );
    let offset = 12 + u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
    ensure!(
        offset < bytes.len() && offset < 1_048_576,
        "Повреждён заголовок CRX"
    );
    let h = Header::decode(&bytes[12..offset])?;
    let signed = SignedData::decode(&h.signed[..])?;
    let name: String = signed
        .id
        .iter()
        .flat_map(|b| [char::from(b'a' + (b >> 4)), char::from(b'a' + (b & 15))])
        .collect();
    ensure!(
        name == id && valid_id(id),
        "Идентификатор пакета не совпадает"
    );
    let zip = &bytes[offset..];
    let payload = [
        &b"CRX3 SignedData\0"[..],
        &(h.signed.len() as u32).to_le_bytes(),
        &h.signed,
        zip,
    ]
    .concat();
    // Require a separate store proof, including for legacy publisher identities.
    let store_ok = h.rsa.iter().any(|p| {
        format!("{:x}", Sha256::digest(&p.key))
            == "b5e4096227b83f82101fc2aa49f2a251accde3d98471464dd17d1819b43786b0"
            && spki_data(&p.key).is_some_and(|k| {
                UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, k)
                    .verify(&payload, &p.signature)
                    .is_ok()
            })
    });
    ensure!(store_ok, "Не подтверждена подпись Chrome Web Store");
    for (proofs, alg) in [
        (
            &h.rsa,
            &RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY as &dyn VerificationAlgorithm,
        ),
        (&h.ec, &ECDSA_P256_SHA256_ASN1),
    ] {
        for p in proofs {
            if Sha256::digest(&p.key)[..16] != signed.id {
                continue;
            }
            if let Some(key) = spki_data(&p.key) {
                if UnparsedPublicKey::new(alg, key)
                    .verify(&payload, &p.signature)
                    .is_ok()
                {
                    return Ok((zip, STANDARD.encode(&p.key)));
                }
            }
        }
    }
    bail!("Проверка подписи CRX3 не пройдена")
}
pub fn download(id: &str, path: &Path) -> Result<()> {
    let url=format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion=159.0.8154.113&acceptformat=crx3&x=id%3D{id}%26uc");
    let mut bytes = Vec::new();
    ureq::get(&url)
        .timeout(std::time::Duration::from_secs(60))
        .call()?
        .into_reader()
        .take(100_000_001)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 100_000_000, "Пакет больше 100 МБ");
    unpack(id, &bytes, path)
}
fn safe(path: &Path) -> bool {
    path.components().all(|c| {
        matches!(c, std::path::Component::Normal(_)) && {
            let name = c.as_os_str().to_string_lossy();
            !name.contains([':', '\\', '/'])
                && !name.ends_with([' ', '.'])
                && !matches!(
                    name.split('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "LPT1"
                )
        }
    })
}
pub fn unpack(id: &str, data: &[u8], path: &Path) -> Result<()> {
    let (bytes, key) = if id == "youtube-filter" {
        (data, None)
    } else {
        let (zip, key) = verify(id, data)?;
        (zip, Some(key))
    };
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut remaining = 300_000_000u64;
    ensure!(archive.len() < 24000, "Слишком много файлов");
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.enclosed_name().context("Недопустимый путь в ZIP")?;
        ensure!(
            safe(&name) && !entry.is_symlink(),
            "Небезопасный путь в ZIP"
        );
        if entry.is_dir() || name.starts_with("_metadata") {
            continue;
        }
        let file = path.join(name);
        fs::create_dir_all(file.parent().unwrap())?;
        let mut out = fs::File::create_new(file)?;
        let count = std::io::copy(&mut entry.by_ref().take(remaining + 1), &mut out)?;
        remaining = remaining
            .checked_sub(count)
            .context("Распакованный пакет больше 300 МБ")?;
    }
    let mut manifest = read(path)?;
    if let Some(key) = key {
        manifest["key"] = json!(key);
        fs::write(
            path.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
    }
    Ok(())
}
pub fn read(path: &Path) -> Result<Value> {
    let file = path.join("manifest.json");
    ensure!(
        file.metadata()?.len() < 5_000_000,
        "Слишком большой manifest.json"
    );
    let raw = fs::read_to_string(file)?;
    Ok(serde_json::from_str(raw.trim_start_matches('\u{feff}'))?)
}
fn name(path: &Path, m: &Value) -> String {
    let s = m["name"].as_str().unwrap_or("Расширение");
    if let Some(k) = s.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) {
        for locale in [
            crate::locale::language(),
            m["default_locale"].as_str().unwrap_or("en"),
            "en",
        ] {
            if !locale
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                continue;
            }
            if let Ok(b) = fs::read(path.join("_locales").join(locale).join("messages.json")) {
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    if let Some(val) = v[k]["message"].as_str() {
                        return val.to_owned();
                    }
                }
            }
        }
    }
    crate::locale::message(s)
}
pub fn details(path: &Path) -> Result<Value> {
    let m = read(path)?;
    let permissions: Vec<_> = ["permissions", "host_permissions"]
        .iter()
        .filter_map(|k| m[k].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .chain(
            m["content_scripts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["matches"].as_array())
                .flatten()
                .filter_map(Value::as_str),
        )
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    Ok(
        json!({"name":name(path,&m),"version":m["version"],"mv":m["manifest_version"],"permissions":permissions,
        "icon":crate::pins::image(path,&m).map(|b|format!("data:image/png;base64,{}",STANDARD.encode(b))),
        "options":m["options_page"].as_str().or(m["options_ui"]["page"].as_str()).or(m["action"]["default_popup"].as_str())}),
    )
}
fn entries(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 == 0))
}
pub fn profiles() -> Vec<(String, String, PathBuf)> {
    let mut result = Vec::new();
    let Some(local) = dirs::data_local_dir() else {
        return result;
    };
    for (browser, base) in [
        ("Chrome", r"Google\Chrome\User Data"),
        ("Edge", r"Microsoft\Edge\User Data"),
    ] {
        for profile in entries(&local.join(base)) {
            let p = profile.file_name().unwrap().to_string_lossy();
            if p != "Default" && !p.starts_with("Profile ") {
                continue;
            }
            for folder in entries(&profile.join("Extensions")) {
                let id = folder.file_name().unwrap().to_string_lossy();
                if !valid_id(&id) {
                    continue;
                }
                if let Some(path) = entries(&folder)
                    .filter(|e| e.join("manifest.json").is_file())
                    .max_by_key(|e| {
                        e.file_name()
                            .unwrap()
                            .to_string_lossy()
                            .split(['.', '_'])
                            .map(|s| s.parse::<u32>().unwrap_or(0))
                            .collect::<Vec<_>>()
                    })
                {
                    result.push((format!("{browser} · {p}"), id.to_string(), path))
                }
            }
        }
    }
    result
}
pub fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for file in entries(src) {
        let name = file.file_name().unwrap();
        if name == "_metadata" {
            continue;
        }
        let target = dest.join(name);
        if file.is_dir() {
            copy_tree(&file, &target)?;
        } else {
            fs::copy(file, target)?;
        }
    }
    Ok(())
}
