// MinGW normally imports two WebView2 entry points from a sibling DLL.
// Resolve them lazily from the verified SDK payload bundled in each binary.
use std::{
    ffi::c_void,
    fs,
    io::{self, Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    sync::OnceLock,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
type Ptr = *mut c_void;
type Create = unsafe extern "system" fn(*const u16, *const u16, Ptr, Ptr) -> i32;
type Version = unsafe extern "system" fn(*const u16, *mut *mut u16) -> i32;
static DLL: &[u8] = include_bytes!("target/release/WebView2Loader.dll");
static API: OnceLock<Option<(Create, Version)>> = OnceLock::new();
fn load() -> io::Result<(Create, Version)> {
    let dir = dirs::cache_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join("Local.YouTube.Desktop")
        .join(env!("CARGO_PKG_VERSION"));
    fs::create_dir_all(&dir)?;
    let path = dir.join("WebView2Loader.dll");
    if !path.exists() {
        let tmp = dir.join(format!("{}.tmp", std::process::id()));
        let mut out = fs::File::create_new(&tmp)?;
        out.write_all(DLL)?;
        drop(out);
        if let Err(e) = fs::rename(&tmp, &path) {
            fs::remove_file(tmp)?;
            if !path.exists() {
                return Err(e);
            }
        }
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)?;
    let mut bytes = Vec::new();
    (&mut file)
        .take(DLL.len() as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes != DLL {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let h = LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let create = GetProcAddress(
            h,
            c"CreateCoreWebView2EnvironmentWithOptions".as_ptr().cast(),
        )
        .ok_or(io::ErrorKind::NotFound)?;
        let version = GetProcAddress(
            h,
            c"GetAvailableCoreWebView2BrowserVersionString"
                .as_ptr()
                .cast(),
        )
        .ok_or(io::ErrorKind::NotFound)?;
        Ok((
            std::mem::transmute::<_, Create>(create),
            std::mem::transmute::<_, Version>(version),
        ))
    }
}
#[export_name = "__imp_CreateCoreWebView2EnvironmentWithOptions"]
pub static CREATE: Create = create;
#[export_name = "__imp_GetAvailableCoreWebView2BrowserVersionString"]
pub static VERSION: Version = version;
#[export_name="CreateCoreWebView2EnvironmentWithOptions"]
pub unsafe extern "system" fn create(a: *const u16, b: *const u16, c: Ptr, d: Ptr) -> i32 {
    match API.get_or_init(|| load().ok()) {
        Some((f, _)) => f(a, b, c, d),
        None => 0x80004005u32 as i32,
    }
}
#[export_name="GetAvailableCoreWebView2BrowserVersionString"]
pub unsafe extern "system" fn version(a: *const u16, b: *mut *mut u16) -> i32 {
    match API.get_or_init(|| load().ok()) {
        Some((_, f)) => f(a, b),
        None => 0x80004005u32 as i32,
    }
}
