// Dock support: app icons (as PNG data URLs), Start menu shortcuts, launching.
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Controls::IImageList;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn hicon_to_png(icon: HICON) -> Option<Vec<u8>> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(info.hbmColor.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, info.hbmColor, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        // Old icons have no alpha channel: take transparency from the mask.
        if px.chunks(4).all(|p| p[3] == 0) {
            let mut mask = vec![0u8; (w * h * 4) as usize];
            GetDIBits(dc, info.hbmMask, 0, h as u32, Some(mask.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
            for (p, m) in px.chunks_mut(4).zip(mask.chunks(4)) {
                p[3] = if m[0] == 0 { 255 } else { 0 };
            }
        }
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        for p in px.chunks_mut(4) {
            p.swap(0, 2); // BGRA -> RGBA
        }
        // Jumbo images of small icons sit in the top-left corner: crop to content.
        let (mut maxx, mut maxy) = (0, 0);
        for y in 0..h {
            for x in 0..w {
                if px[((y * w + x) * 4 + 3) as usize] > 0 {
                    maxx = maxx.max(x);
                    maxy = maxy.max(y);
                }
            }
        }
        let side = (maxx.max(maxy) + 1).max(16);
        let side = if side <= 48 && w == 256 { 48 } else { w };
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, side as u32, side as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().ok()?;
            let mut data = Vec::with_capacity((side * side * 4) as usize);
            for y in 0..side {
                let start = ((y * w) * 4) as usize;
                data.extend_from_slice(&px[start..start + (side * 4) as usize]);
            }
            wr.write_image_data(&data).ok()?;
        }
        Some(out)
    }
}

fn icon_for(path: &str) -> Option<Vec<u8>> {
    unsafe {
        let mut sfi = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            &HSTRING::from(path),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        if r == 0 {
            return None;
        }
        let list: IImageList = SHGetImageList(SHIL_JUMBO as i32).ok()?;
        let icon = list.GetIcon(sfi.iIcon, 0x1 /* ILD_TRANSPARENT */).ok()?;
        let png = hicon_to_png(icon);
        let _ = DestroyIcon(icon);
        png
    }
}

#[tauri::command]
pub async fn file_icon(path: String) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().unwrap().get(&path) {
        return v.clone();
    }
    let p = path.clone();
    let v = std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        icon_for(&p).map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
    })
    .join()
    .ok()
    .flatten();
    cache.lock().unwrap().insert(path, v.clone());
    v
}

fn collect(dir: &Path, out: &mut Vec<(String, PathBuf)>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 3 {
            collect(&p, out, depth + 1);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let low = name.to_lowercase();
            if ["uninstall", "deinstall", "kaldır", "readme", "help", "hilfe", "website"].iter().any(|w| low.contains(w)) {
                continue;
            }
            out.push((name, p));
        }
    }
}

/// Shortcuts from the user's and the shared Start menu, sorted by name.
#[tauri::command]
pub async fn start_menu_apps() -> Vec<Value> {
    let mut v = vec![];
    for base in [std::env::var("APPDATA").ok(), std::env::var("ProgramData").ok()].into_iter().flatten() {
        collect(&Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"), &mut v, 0);
    }
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    v.into_iter().map(|(n, p)| json!({ "name": n, "path": p.to_string_lossy() })).collect()
}

/// Opens a file, shortcut, folder or URI (ms-settings:, shell:RecycleBinFolder).
#[tauri::command]
pub fn launch(path: String) -> Result<(), String> {
    // Consoles start in the user's home folder, not in SPINNAKER's.
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let home_w = HSTRING::from(home.as_str());
    let dir = if home.is_empty() { PCWSTR::null() } else { PCWSTR(home_w.as_ptr()) };
    let r = unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(path.as_str()), PCWSTR::null(), dir, SW_SHOWNORMAL)
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Could not open {path}"))
    }
}

