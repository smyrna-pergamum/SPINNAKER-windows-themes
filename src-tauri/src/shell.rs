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


// ---------------------------------------------------------------- dock toggle
//
// A dock click works like a taskbar button: when the app already has a
// window, the click brings it forward, or minimizes it if it was already in
// front. The dock itself takes the focus on a click, so a small thread keeps
// track of the last window in front that is not ours.

use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

static LAST_FG: AtomicIsize = AtomicIsize::new(0);

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// Starts the foreground tracker (once, from setup).
pub fn track_foreground() {
    std::thread::spawn(|| {
        let me = unsafe { GetCurrentProcessId() };
        loop {
            let h = unsafe { GetForegroundWindow() };
            if !h.is_invalid() && pid_of(h) != me {
                LAST_FG.store(h.0 as isize, Ordering::Relaxed);
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
}

fn exe_of_pid(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        let p = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&p).file_name().map(|f| f.to_string_lossy().to_lowercase())
    }
}

/// The program a shortcut points to.
fn lnk_target(path: &str) -> Option<String> {
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = windows::core::Interface::cast(&link).ok()?;
        pf.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        (len > 0).then(|| String::from_utf16_lossy(&buf[..len]))
    }
}

/// Process names whose windows belong to this dock item.
fn exe_names(path: &str) -> Vec<String> {
    let low = path.to_lowercase();
    if low.starts_with("ms-settings:") {
        return vec!["systemsettings.exe".into()];
    }
    let target = if low.ends_with(".lnk") { lnk_target(path).unwrap_or_default() } else { path.to_string() };
    let Some(name) = Path::new(&target).file_name().map(|f| f.to_string_lossy().to_lowercase()) else { return vec![] };
    if !name.ends_with(".exe") {
        return vec![];
    }
    let mut v = vec![name.clone()];
    // Consoles may open inside Windows Terminal.
    if ["powershell.exe", "pwsh.exe", "cmd.exe", "wt.exe"].contains(&name.as_str()) {
        v.push("windowsterminal.exe".into());
    }
    v
}

/// Windows that would get a taskbar button.
fn app_windows(names: &[String]) -> Vec<HWND> {
    struct Ctx<'a> {
        names: &'a [String],
        out: Vec<HWND>,
        cache: HashMap<u32, Option<String>>,
    }
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
            return true.into();
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            h,
            windows::Win32::Graphics::Dwm::DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            4,
        );
        if cloaked != 0 {
            return true.into();
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls) as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        if ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW"].contains(&cls.as_str()) {
            return true.into();
        }
        let pid = pid_of(h);
        let exe = ctx.cache.entry(pid).or_insert_with(|| exe_of_pid(pid)).clone();
        if exe.is_some_and(|e| ctx.names.contains(&e)) {
            ctx.out.push(h);
        }
        true.into()
    }
    let mut ctx = Ctx { names, out: vec![], cache: HashMap::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// Dock click: "activated", "minimized" or "launched".
#[tauri::command]
pub async fn dock_activate(path: String) -> Result<String, String> {
    let p = path.clone();
    let found = std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let names = exe_names(&p);
        if names.is_empty() {
            return None;
        }
        // EnumWindows goes front to back: the first one is the most recent.
        let wins = app_windows(&names);
        if wins.is_empty() {
            return None;
        }
        let fg = LAST_FG.load(Ordering::Relaxed);
        let in_front = wins.iter().any(|w| w.0 as isize == fg && unsafe { !IsIconic(*w).as_bool() });
        unsafe {
            if in_front {
                for w in &wins {
                    let _ = ShowWindow(*w, SW_MINIMIZE);
                }
                LAST_FG.store(0, Ordering::Relaxed);
                Some("minimized")
            } else {
                for w in wins.iter().rev() {
                    if IsIconic(*w).as_bool() {
                        let _ = ShowWindow(*w, SW_RESTORE);
                    }
                }
                let top = wins[0];
                let _ = SetForegroundWindow(top);
                LAST_FG.store(top.0 as isize, Ordering::Relaxed);
                Some("activated")
            }
        }
    })
    .join()
    .ok()
    .flatten();
    match found {
        Some(s) => Ok(s.to_string()),
        None => launch(path).map(|_| "launched".to_string()),
    }
}
