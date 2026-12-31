use super::*;
use std::ptr::null_mut;
use std::sync::atomic::AtomicI32;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

static HOT: AtomicI32 = AtomicI32::new(-1);
static DOWN: AtomicI32 = AtomicI32::new(-1);
const H: i32 = 25;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn error(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(&locale::message(s)).as_ptr(),
            wide("YouTube").as_ptr(),
            MB_ICONERROR,
        );
    }
}
pub fn height(w: &tauri::Window) -> u32 {
    if w.state::<State>().full.load(Relaxed) {
        0
    } else {
        (H as f64 * w.scale_factor().unwrap_or(1.)).round() as u32
    }
}
pub fn repaint(w: &tauri::Window) {
    if let Ok(hwnd) = w.hwnd() {
        unsafe {
            InvalidateRect(
                hwnd.0,
                &RECT {
                    left: 0,
                    top: 0,
                    right: 32767,
                    bottom: height(w) as i32,
                },
                0,
            );
        }
    }
}
pub fn layout(w: &tauri::Window) {
    let Ok(s) = w.inner_size() else { return };
    if s.width == 0 || s.height == 0 {
        return;
    }
    let y = height(w);
    if let Some(v) = w.get_webview("site") {
        let _ = v.set_bounds(tauri::Rect {
            position: tauri::PhysicalPosition::new(0, y as i32).into(),
            size: tauri::PhysicalSize::new(s.width, s.height.saturating_sub(y)).into(),
        });
    }
    repaint(w);
}
pub fn attach(w: &tauri::Window) -> anyhow::Result<()> {
    let hwnd = w.hwnd()?.0;
    let ptr = Box::into_raw(Box::new(w.clone()));
    unsafe {
        if SetWindowSubclass(hwnd, Some(proc), 1, ptr as usize) == 0 {
            drop(Box::from_raw(ptr));
            anyhow::bail!("SetWindowSubclass");
        }
    }
    Ok(())
}
fn bounds(width: i32) -> Vec<(i32, i32)> {
    let mut list = vec![
        (0, 28),
        (31, 61),
        (61, 89),
        (width - 224, width - 184),
        (width - 184, width - 144),
        (width - 138, width - 92),
        (width - 92, width - 46),
        (width - 46, width),
    ];
    for i in 0..pins::count() as i32 {
        let edge = width - 224 - i * 30;
        if edge < 180 {
            break;
        }
        list.push((edge - 30, edge));
    }
    list
}
unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    _: usize,
    data: usize,
) -> isize {
    let ptr = data as *mut tauri::Window;
    let w = &*ptr;
    if msg == WM_NCDESTROY {
        drop(Box::from_raw(ptr));
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    if msg == WM_SIZE {
        engine::memory(w, wp == SIZE_MINIMIZED as usize);
    } else if msg == WM_ACTIVATE {
        engine::active(w, (wp & 0xffff) != 0);
    }
    if matches!(
        msg,
        WM_PAINT
            | WM_MOUSEMOVE
            | WM_MOUSELEAVE
            | WM_NCHITTEST
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_LBUTTONDBLCLK
            | WM_CANCELMODE
    ) && height(w) > 0
    {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let scale = w.scale_factor().unwrap_or(1.);
        let width = (r.right as f64 / scale).round() as i32;
        let mut p = POINT {
            x: lp as i16 as i32,
            y: (lp >> 16) as i16 as i32,
        };
        if msg == WM_NCHITTEST {
            ScreenToClient(hwnd, &mut p);
        }
        let x = (p.x as f64 / scale).floor() as i32;
        let hit = if p.y >= 0 && p.y < (height(w) as i32) {
            bounds(width)
                .iter()
                .position(|&(a, b)| x >= a && x < b)
                .map_or(-1, |i| i as i32)
        } else {
            -1
        };
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                if r.right > 0 {
                    draw(dc, w, r.right, width, scale);
                }
                EndPaint(hwnd, &ps);
                return 0;
            }
            WM_NCHITTEST if hit < 0 && p.y >= (4. * scale) as i32 && p.y < height(w) as i32 => {
                return HTCAPTION as isize
            }
            WM_MOUSEMOVE => {
                if HOT.swap(hit, Relaxed) != hit {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                    repaint(w);
                }
            }
            WM_MOUSELEAVE => {
                HOT.store(-1, Relaxed);
                repaint(w);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if hit >= 0 => {
                SetCapture(hwnd);
                DOWN.store(hit, Relaxed);
                repaint(w);
                return 0;
            }
            WM_LBUTTONUP | WM_CANCELMODE => {
                let old = DOWN.swap(-1, Relaxed);
                if old >= 0 {
                    ReleaseCapture();
                    repaint(w);
                    if old == hit && msg == WM_LBUTTONUP {
                        match hit {
                            0 => {
                                if let Some(v) = w.get_webview("site") {
                                    let _ = v.navigate(HOME.parse().unwrap());
                                }
                            }
                            1 => engine::back(w),
                            2 => {
                                if let Some(v) = w.get_webview("site") {
                                    let _ = v.reload();
                                }
                            }
                            3 => panel::show(w, "extensions"),
                            4 => panel::show(w, "menu"),
                            5 => {
                                let _ = w.minimize();
                            }
                            6 => {
                                let _ = if w.is_maximized().unwrap_or(false) {
                                    w.unmaximize()
                                } else {
                                    w.maximize()
                                };
                            }
                            7 => {
                                let _ = w.close();
                            }
                            8..=15 => pins::launch(w, (hit - 8) as usize),
                            _ => {}
                        }
                    }
                    return 0;
                }
            }
            _ => {}
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
// Only paint the title strip. No frame timer and no extra renderer for navigation.
unsafe fn draw(dst: HDC, w: &tauri::Window, px: i32, width: i32, s: f64) {
    let h = height(w) as i32;
    let q = |x: i32| (s * x as f64).round() as i32;
    let dc = CreateCompatibleDC(dst);
    let bitmap = CreateCompatibleBitmap(dst, px, h);
    let prev = SelectObject(dc, bitmap);
    let st = w.state::<State>();
    let light = st.light.load(Relaxed);
    let fg = if light { 0x191919 } else { 0xeeeeee };
    let fill = |a, b, c, d, r, col| {
        let brush = CreateSolidBrush(col);
        let old = SelectObject(dc, brush);
        let pen = SelectObject(dc, GetStockObject(NULL_PEN));
        RoundRect(dc, q(a), q(b), q(c) + 1, q(d) + 1, q(r), q(r));
        SelectObject(dc, pen);
        SelectObject(dc, old);
        DeleteObject(brush);
    };
    let bg = if light { 0xf6f6f6 } else { 0x212121 };
    fill(0, 0, width + 1, H, 0, bg);
    SetBkMode(dc, TRANSPARENT as i32);
    let label = |x, y, l, txt: &str, font: &str, size, weight, color| {
        let f = CreateFontW(
            -q(size),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(font).as_ptr(),
        );
        let old = SelectObject(dc, f);
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            wide(txt).as_ptr(),
            -1,
            &mut RECT {
                left: q(x),
                right: q(x + l),
                top: q(y),
                bottom: q(H + y),
            },
            DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(f);
    };
    label(88, -1, 58, "YouTube", "Segoe UI", 12, 500, fg);
    for (i, (a, b)) in bounds(width).into_iter().enumerate() {
        let hot = HOT.load(Relaxed) == i as i32;
        let active = DOWN.load(Relaxed) == i as i32;
        let x = (a + b) / 2;
        let col = if !hot {
            bg
        } else {
            match (i, light, active) {
                (7, _, _) => 0x2311cf,
                (_, true, _) => 0xdddddd,
                (_, _, true) => 0x494949,
                _ => 0x323232,
            }
        };
        if hot {
            if (5..8).contains(&i) {
                fill(a, 0, b, H, 0, col)
            } else {
                fill(x - 13, 1, x + 13, 24, if active { 12 } else { 24 }, col)
            }
        }
        let color = if i == 1 && !st.back.load(Relaxed) {
            0x888888
        } else if i == 7 && hot {
            0xffffff
        } else {
            fg
        };
        match i {
            0 => {
                fill(x - 8, 6, x + 8, 18, 6, 0x3300ff);
                let brush = CreateSolidBrush(0xffffff);
                let old = SelectObject(dc, brush);
                let pen = SelectObject(dc, GetStockObject(NULL_PEN));
                Polygon(
                    dc,
                    [
                        POINT {
                            x: q(x - 2),
                            y: q(9),
                        },
                        POINT {
                            x: q(x + 4),
                            y: q(12),
                        },
                        POINT {
                            x: q(x - 2),
                            y: q(15),
                        },
                    ]
                    .as_ptr(),
                    3,
                );
                SelectObject(dc, pen);
                SelectObject(dc, old);
                DeleteObject(brush);
            }
            1..=4 | 8..=15 => {
                let n = q(if i >= 8 { 16 } else { [0, 20, 20, 20, 18][i] }).clamp(12, 64) as usize;
                let mut pixels = [0u32; 4096];
                if i >= 8 {
                    pins::raster(i - 8, n, col, &mut pixels)
                } else {
                    let start = (12..n).map(|d| d * d * 4).sum::<usize>() + (i - 1) * n * n;
                    let mask = &include_bytes!("../icons/icons.bin")[start..start + n * n];
                    for (p, &alpha) in pixels.iter_mut().zip(mask) {
                        let a = alpha as u32;
                        *p = (((color & 255) * a + (col & 255) * (255 - a) + 127) / 255) * 0x10101;
                    }
                }
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: 40,
                        biWidth: n as i32,
                        biHeight: -(n as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                SetDIBitsToDevice(
                    dc,
                    q(x) - (n / 2) as i32,
                    q(12) - (n / 2) as i32,
                    n as u32,
                    n as u32,
                    0,
                    0,
                    0,
                    n as u32,
                    pixels.as_ptr().cast(),
                    &bmi,
                    DIB_RGB_COLORS,
                );
            }
            _ => {
                let glyph = match i {
                    5 => "\u{e921}",
                    6 if w.is_maximized().unwrap_or(false) => "\u{e923}",
                    6 => "\u{e922}",
                    _ => "\u{e8bb}",
                };
                label(a, -1, b - a, glyph, "Segoe MDL2 Assets", 10, 400, color)
            }
        }
    }
    BitBlt(dst, 0, 0, px, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, prev);
    DeleteObject(bitmap);
    DeleteDC(dc);
}
