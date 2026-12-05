// Windows personalization: wallpaper, lock screen, accent colors, light/dark
// mode, transparency, taskbar and desktop icons. Every value we touch is
// backed up first so "Restore" can put the user's own settings back.
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::*;
use winreg::RegKey;

use crate::config::data_dir;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const DESKTOP: &str = r"Control Panel\Desktop";

/// Every registry value SPINNAKER may change. Backup and restore use this list.
const TOUCHED: &[(&str, &str)] = &[
    (PERSONALIZE, "AppsUseLightTheme"),
    (PERSONALIZE, "SystemUsesLightTheme"),
    (PERSONALIZE, "EnableTransparency"),
    (PERSONALIZE, "ColorPrevalence"),
    (DWM, "AccentColor"),
    (DWM, "ColorizationColor"),
    (DWM, "ColorizationAfterglow"),
    (DWM, "ColorPrevalence"),
    (ACCENT, "AccentColorMenu"),
    (ACCENT, "StartColorMenu"),
    (ACCENT, "AccentPalette"),
    (ADVANCED, "TaskbarAl"),
    (DESKTOP, "AutoColorization"),
    (DESKTOP, "WallpaperStyle"),
    (DESKTOP, "TileWallpaper"),
];

fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

fn set_dword(path: &str, name: &str, v: u32) -> Result<(), String> {
    let (k, _) = hkcu().create_subkey(path).map_err(|e| format!("{path}\\{name}: {e}"))?;
    k.set_value(name, &v).map_err(|e| format!("{path}\\{name}: {e}"))
}

fn set_sz(path: &str, name: &str, v: &str) -> Result<(), String> {
    let (k, _) = hkcu().create_subkey(path).map_err(|e| format!("{path}\\{name}: {e}"))?;
    k.set_value(name, &v).map_err(|e| format!("{path}\\{name}: {e}"))
}

fn set_binary(path: &str, name: &str, data: Vec<u8>) -> Result<(), String> {
    let (k, _) = hkcu().create_subkey(path).map_err(|e| e.to_string())?;
    k.set_raw_value(name, &winreg::RegValue { bytes: data.into(), vtype: REG_BINARY })
        .map_err(|e| format!("{path}\\{name}: {e}"))
}

fn get_dword(path: &str, name: &str) -> Option<u32> {
    hkcu().open_subkey(path).ok()?.get_value::<u32, _>(name).ok()
}

/// Tell Explorer, DWM and running apps that colors/settings changed.
fn broadcast(area: &str) {
    let h = HSTRING::from(area);
    unsafe {
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(h.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1500,
            Some(&mut res),
        );
    }
}

fn parse_hex(c: &str) -> Result<(u8, u8, u8), String> {
    let s = c.trim_start_matches('#');
    if s.len() < 6 {
        return Err(format!("bad color {c}"));
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string());
    Ok((p(0)?, p(2)?, p(4)?))
}

fn mix(c: (u8, u8, u8), t: (u8, u8, u8), f: f32) -> (u8, u8, u8) {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f).round() as u8;
    (m(c.0, t.0), m(c.1, t.1), m(c.2, t.2))
}

fn abgr(c: (u8, u8, u8)) -> u32 {
    0xFF00_0000 | (c.2 as u32) << 16 | (c.1 as u32) << 8 | c.0 as u32
}

fn set_accent(hex: &str, on_taskbar: bool, on_titlebars: bool) -> Result<(), String> {
    let c = parse_hex(hex)?;
    let w = (255, 255, 255);
    let k = (0, 0, 0);
    // Windows keeps 8 shades, light to dark; index 3 is the accent itself.
    let shades = [
        mix(c, w, 0.60),
        mix(c, w, 0.42),
        mix(c, w, 0.22),
        c,
        mix(c, k, 0.22),
        mix(c, k, 0.42),
        mix(c, k, 0.60),
        mix(c, k, 0.30),
    ];
    let mut palette = Vec::with_capacity(32);
    for s in shades {
        palette.extend_from_slice(&[s.0, s.1, s.2, 0]);
    }
    set_sz(DESKTOP, "AutoColorization", "0")?;
    set_binary(ACCENT, "AccentPalette", palette)?;
    set_dword(ACCENT, "AccentColorMenu", abgr(shades[4]))?;
    set_dword(ACCENT, "StartColorMenu", abgr(shades[5]))?;
    set_dword(DWM, "AccentColor", abgr(c))?;
    let argb = 0xC400_0000 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32;
    set_dword(DWM, "ColorizationColor", argb)?;
    set_dword(DWM, "ColorizationAfterglow", argb)?;
    set_dword(DWM, "ColorPrevalence", on_titlebars as u32)?;
    set_dword(PERSONALIZE, "ColorPrevalence", on_taskbar as u32)?;
    Ok(())
}

fn set_wallpaper_path(path: &Path, style: &str) -> Result<(), String> {
    // 10 = fill, 6 = fit, 2 = stretch, 0 = center
    let st = match style {
        "fit" => "6",
        "stretch" => "2",
        "center" => "0",
        _ => "10",
    };
    set_sz(DESKTOP, "WallpaperStyle", st)?;
    set_sz(DESKTOP, "TileWallpaper", "0")?;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide_vec();
    wide.push(0);
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_mut_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("wallpaper: {e}"))
    }
}

trait WideVec {
    fn encode_wide_vec(&self) -> Vec<u16>;
}
impl WideVec for std::ffi::OsStr {
    fn encode_wide_vec(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().collect()
    }
}

fn current_wallpaper() -> Option<String> {
    let mut buf = [0u16; 1024];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let s = String::from_utf16_lossy(&buf[..len]);
    (!s.is_empty()).then_some(s)
}

fn set_lockscreen_once(path: &Path) -> windows::core::Result<()> {
    use windows::Storage::StorageFile;
    use windows::System::UserProfile::LockScreen;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    LockScreen::SetImageFileAsync(&file)?.join()
}

/// Sets the lock screen picture. Runs on its own COM thread and tries a few
/// times: the lock screen service sometimes refuses while it still reads the
/// previous picture. Returns "retry" when Windows keeps refusing.
fn set_lockscreen(path: &Path) -> Result<(), String> {
    // WinRT wants a plain Windows path: backslashes, no \\?\ prefix.
    let plain = path.to_string_lossy().replace('/', "\\");
    let plain = PathBuf::from(plain.strip_prefix(r"\\?\").unwrap_or(&plain));
    if !plain.is_file() {
        return Err(format!("lock screen: file not found ({})", plain.display()));
    }
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut last = None;
        for i in 0..4 {
            match set_lockscreen_once(&plain) {
                Ok(()) => return Ok(()),
                Err(e) => last = Some(e),
            }
            std::thread::sleep(std::time::Duration::from_millis(500 * (i + 1)));
        }
        Err(last.map(|e| format!("retry:{:#010x}", e.code().0)).unwrap_or_else(|| "retry".into()))
    })
    .join()
    .unwrap_or_else(|_| Err("retry".into()))
}

fn write_image(app: &AppHandle, name: &str, b64: &str) -> Result<PathBuf, String> {
    let data = base64::engine::general_purpose::STANDARD
        .decode(b64.split(',').next_back().unwrap_or(""))
        .map_err(|e| e.to_string())?;
    let dir = data_dir(app).join("images");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // A new file name each time: Windows caches the lock screen by path.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("{name}-{stamp}.jpg"));
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    // Keep the newest two: Windows may still be reading the previous one.
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut old: Vec<_> = rd
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&format!("{name}-")))
            .map(|e| e.path())
            .collect();
        old.sort();
        let n = old.len();
        for p in old.into_iter().take(n.saturating_sub(2)) {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(path)
}

// ---------------------------------------------------------------- backup

#[derive(Serialize, Deserialize)]
struct SavedValue {
    path: String,
    name: String,
    /// None when the value did not exist; restore then deletes it.
    kind: Option<u32>,
    bytes: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    created: u64,
    wallpaper: Option<String>,
    values: Vec<SavedValue>,
}

fn backup_path(app: &AppHandle) -> PathBuf {
    data_dir(app).join("windows-backup.json")
}

fn make_backup(app: &AppHandle) -> Result<(), String> {
    let mut values = vec![];
    for (path, name) in TOUCHED {
        let raw = hkcu().open_subkey(path).ok().and_then(|k| k.get_raw_value(name).ok());
        values.push(SavedValue {
            path: path.to_string(),
            name: name.to_string(),
            kind: raw.as_ref().map(|r| r.vtype.clone() as u32),
            bytes: raw.map(|r| r.bytes.to_vec()).unwrap_or_default(),
        });
    }
    let b = Backup {
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        wallpaper: current_wallpaper(),
        values,
    };
    // Keep a copy of the wallpaper file: Windows may delete its own cache.
    let text = serde_json::to_string_pretty(&b).map_err(|e| e.to_string())?;
    std::fs::write(backup_path(app), text).map_err(|e| e.to_string())?;
    if let Some(wp) = &b.wallpaper {
        let _ = std::fs::copy(wp, data_dir(app).join("backup-wallpaper"));
    }
    Ok(())
}

fn vtype_from(n: u32) -> RegType {
    match n {
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        11 => REG_QWORD,
        7 => REG_MULTI_SZ,
        _ => REG_BINARY,
    }
}

#[tauri::command]
pub fn backup_info(app: AppHandle) -> Value {
    match std::fs::read_to_string(backup_path(&app)).ok().and_then(|s| serde_json::from_str::<Backup>(&s).ok()) {
        Some(b) => json!({ "exists": true, "created": b.created }),
        None => json!({ "exists": false }),
    }
}

#[tauri::command]
pub fn backup_create(app: AppHandle) -> Result<Value, String> {
    make_backup(&app)?;
    Ok(backup_info(app))
}

#[tauri::command]
pub fn backup_restore(app: AppHandle) -> Result<(), String> {
    let text = std::fs::read_to_string(backup_path(&app)).map_err(|_| "No backup yet".to_string())?;
    let b: Backup = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    for v in &b.values {
        let Ok((k, _)) = hkcu().create_subkey(&v.path) else { continue };
        match v.kind {
            Some(t) => {
                let _ = k.set_raw_value(&v.name, &winreg::RegValue { bytes: v.bytes.clone().into(), vtype: vtype_from(t) });
            }
            None => {
                let _ = k.delete_value(&v.name);
            }
        }
    }
    let copy = data_dir(&app).join("backup-wallpaper");
    if let Some(wp) = &b.wallpaper {
        let p = if Path::new(wp).exists() { PathBuf::from(wp) } else { copy };
        if p.exists() {
            let style = hkcu()
                .open_subkey(DESKTOP)
                .ok()
                .and_then(|k| k.get_value::<String, _>("WallpaperStyle").ok())
                .unwrap_or_else(|| "10".into());
            let name = match style.as_str() { "6" => "fit", "2" => "stretch", "0" => "center", _ => "fill" };
            let _ = set_wallpaper_path(&p, name);
        }
    }
    crate::taskbar::reset();
    broadcast("ImmersiveColorSet");
    broadcast("WindowsThemeElement");
    broadcast("TraySettings");
    Ok(())
}

// ---------------------------------------------------------------- apply

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRequest {
    wallpaper: Option<String>,
    wallpaper_path: Option<String>,
    lockscreen_path: Option<String>,
    wallpaper_style: Option<String>,
    lockscreen: Option<String>,
    dark: Option<bool>,
    /// Start and taskbar mode. Windows draws the accent on the taskbar only
    /// in dark system mode, so a light theme with a colored taskbar sets
    /// apps light and the system dark.
    system_dark: Option<bool>,
    accent: Option<String>,
    accent_on_taskbar: Option<bool>,
    accent_on_titlebars: Option<bool>,
    transparency: Option<bool>,
}

/// Applies the parts of a theme the user enabled. Each step reports on its
/// own, so one refusal (a locked-down lock screen, say) does not stop the rest.
#[tauri::command]
pub async fn apply_system(app: AppHandle, req: ApplyRequest) -> Result<Value, String> {
    if !backup_path(&app).exists() {
        make_backup(&app)?;
    }
    let mut report = serde_json::Map::new();
    let mut put = |k: &str, r: Result<(), String>| {
        report.insert(k.into(), match r { Ok(()) => json!("ok"), Err(e) => json!(e) });
    };
    if let Some(b64) = &req.wallpaper {
        put("wallpaper", write_image(&app, "wallpaper", b64).and_then(|p| set_wallpaper_path(&p, req.wallpaper_style.as_deref().unwrap_or("fill"))));
    }
    if let Some(p) = &req.wallpaper_path {
        put("wallpaper", set_wallpaper_path(Path::new(p), req.wallpaper_style.as_deref().unwrap_or("fill")));
    }
    if let Some(p) = &req.lockscreen_path {
        put("lockscreen", set_lockscreen(Path::new(p)));
    }
    if let Some(b64) = &req.lockscreen {
        put("lockscreen", write_image(&app, "lockscreen", b64).and_then(|p| set_lockscreen(&p)));
    }
    if let Some(dark) = req.dark {
        let sys = req.system_dark.unwrap_or(dark);
        put("mode", set_dword(PERSONALIZE, "AppsUseLightTheme", (!dark) as u32).and_then(|_| set_dword(PERSONALIZE, "SystemUsesLightTheme", (!sys) as u32)));
    }
    if let Some(t) = req.transparency {
        put("transparency", set_dword(PERSONALIZE, "EnableTransparency", t as u32));
    }
    if let Some(a) = &req.accent {
        put("accent", set_accent(a, req.accent_on_taskbar.unwrap_or(false), req.accent_on_titlebars.unwrap_or(false)));
    }
    broadcast("ImmersiveColorSet");
    broadcast("WindowsThemeElement");
    broadcast("TraySettings");
    Ok(Value::Object(report))
}

#[tauri::command]
pub fn set_wallpaper_file(path: String, style: Option<String>, app: AppHandle) -> Result<(), String> {
    if !backup_path(&app).exists() {
        make_backup(&app)?;
    }
    set_wallpaper_path(Path::new(&path), style.as_deref().unwrap_or("fill"))
}

// ---------------------------------------------------------------- taskbar

fn tray_hwnd() -> Option<HWND> {
    unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), PCWSTR::null()).ok() }
}

#[tauri::command]
pub fn taskbar_get() -> Value {
    let left = get_dword(ADVANCED, "TaskbarAl") == Some(0);
    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
    if let Some(h) = tray_hwnd() {
        d.hWnd = h;
    }
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) };
    json!({ "alignLeft": left, "autohide": state & 1 == 1 })
}

#[tauri::command]
pub fn taskbar_set(app: AppHandle, align_left: bool, autohide: bool) -> Result<(), String> {
    if !backup_path(&app).exists() {
        make_backup(&app)?;
    }
    set_dword(ADVANCED, "TaskbarAl", if align_left { 0 } else { 1 })?;
    let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
    if let Some(h) = tray_hwnd() {
        d.hWnd = h;
    }
    // ABS_AUTOHIDE = 1, ABS_ALWAYSONTOP = 2
    d.lParam = LPARAM(if autohide { 1 } else { 2 });
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    broadcast("TraySettings");
    Ok(())
}

// ---------------------------------------------------------------- desktop icons

fn desktop_listview() -> Option<(HWND, HWND)> {
    unsafe {
        let progman = FindWindowW(windows::core::w!("Progman"), PCWSTR::null()).ok()?;
        let mut defview = FindWindowExW(Some(progman), None, windows::core::w!("SHELLDLL_DefView"), PCWSTR::null()).ok();
        if defview.is_none() {
            // After a wallpaper slideshow the view lives in a WorkerW window.
            let mut worker: Option<HWND> = None;
            loop {
                let w = FindWindowExW(None, worker, windows::core::w!("WorkerW"), PCWSTR::null()).ok();
                let Some(w) = w else { break };
                if let Ok(dv) = FindWindowExW(Some(w), None, windows::core::w!("SHELLDLL_DefView"), PCWSTR::null()) {
                    defview = Some(dv);
                    break;
                }
                worker = Some(w);
            }
        }
        let defview = defview?;
        let list = FindWindowExW(Some(defview), None, windows::core::w!("SysListView32"), PCWSTR::null()).ok()?;
        Some((defview, list))
    }
}

#[tauri::command]
pub fn desktop_icons_get() -> bool {
    desktop_listview().map(|(_, l)| unsafe { IsWindowVisible(l).as_bool() }).unwrap_or(true)
}

#[tauri::command]
pub fn desktop_icons_set(visible: bool) -> Result<(), String> {
    let (defview, _) = desktop_listview().ok_or("Desktop window not found")?;
    if desktop_icons_get() != visible {
        unsafe {
            // 0x7402 is Explorer's own "Show desktop icons" command.
            let _ = SendMessageW(defview, WM_COMMAND, Some(WPARAM(0x7402)), Some(LPARAM(0)));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- info

#[tauri::command]
pub fn work_area() -> Value {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        json!({
            "x": r.left, "y": r.top, "w": r.right - r.left, "h": r.bottom - r.top,
            "screenW": GetSystemMetrics(SM_CXSCREEN), "screenH": GetSystemMetrics(SM_CYSCREEN)
        })
    }
}

#[tauri::command]
pub fn app_data_dir(app: AppHandle) -> String {
    data_dir(&app).to_string_lossy().into_owned()
}

#[tauri::command]
pub async fn sys_stats() -> Value {
    use std::sync::{Mutex, OnceLock};
    static SYS: OnceLock<Mutex<sysinfo::System>> = OnceLock::new();
    let m = SYS.get_or_init(|| Mutex::new(sysinfo::System::new().expect("sysinfo")));
    let mut s = m.lock().unwrap();
    s.refresh_cpu_usage();
    s.refresh_memory();
    json!({
        "cpu": s.global_cpu_usage(),
        "memUsed": s.used_memory(),
        "memTotal": s.total_memory(),
        "uptime": sysinfo::System::uptime().unwrap_or(0),
        "dark": get_dword(PERSONALIZE, "AppsUseLightTheme") == Some(0),
    })
}

/// Downloads a theme photo from its CDN once and keeps it in the app's data
/// folder. Photos are never shipped with the app; they stay the
/// photographers' work under their site's license.
#[tauri::command]
pub async fn download_photo(app: AppHandle, url: String, width: Option<u32>) -> Result<String, String> {
    let allowed = ["https://raw.githubusercontent.com/smyrna-pergamum/", "https://images.unsplash.com/", "https://images.pexels.com/", "https://cdn.pixabay.com/", "https://pixabay.com/"];
    if !allowed.iter().any(|a| url.starts_with(a)) {
        return Err("Unsupported image host".into());
    }
    let w = width.unwrap_or(3840).clamp(640, 7680);
    let full = if url.contains("unsplash.com") || url.contains("pexels.com") {
        format!("{url}{}w={w}&q=85&fm=jpg&auto=compress", if url.contains('?') { "&" } else { "?" })
    } else {
        url.clone()
    };
    let mut hash: u64 = 1469598103934665603;
    for b in full.bytes() {
        hash = (hash ^ b as u64).wrapping_mul(1099511628211);
    }
    let dir = data_dir(&app).join("photos");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{hash:016x}.jpg"));
    if path.exists() {
        return Ok(path.to_string_lossy().into_owned());
    }
    let p2 = path.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let resp = ureq::get(&full)
            .set("User-Agent", "SPINNAKER-theme-app")
            .timeout(std::time::Duration::from_secs(60))
            .call()
            .map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        use std::io::Read;
        resp.into_reader().take(40_000_000).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() < 1000 {
            return Err("Download was empty".into());
        }
        std::fs::write(&p2, bytes).map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "download thread failed".to_string())??;
    Ok(path.to_string_lossy().into_owned())
}

/// Downloads a video wallpaper (Pexels 1080p) once into the data folder and
/// returns its path. Only the Pexels video CDN is allowed.
#[tauri::command]
pub async fn download_video(app: AppHandle, url: String, id: u64) -> Result<String, String> {
    if !url.starts_with("https://videos.pexels.com/video-files/") || url.contains("..") {
        return Err("Unsupported video host".into());
    }
    let dir = data_dir(&app).join("videos");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{id}.mp4"));
    if path.exists() {
        return Ok(path.to_string_lossy().into_owned());
    }
    let part = dir.join(format!("{id}.part"));
    let (p2, part2) = (path.clone(), part.clone());
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let resp = ureq::get(&url)
            .set("User-Agent", "SPINNAKER-theme-app")
            .timeout(std::time::Duration::from_secs(300))
            .call()
            .map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create(&part2).map_err(|e| e.to_string())?;
        use std::io::Read;
        let n = std::io::copy(&mut resp.into_reader().take(250_000_000), &mut file).map_err(|e| e.to_string())?;
        drop(file);
        if n < 100_000 {
            let _ = std::fs::remove_file(&part2);
            return Err("Download was empty".into());
        }
        std::fs::rename(&part2, &p2).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(path.to_string_lossy().into_owned())
}

/// Path of a theme photo shipped with the app (2560 px), if present.
#[tauri::command]
pub fn bundled_wallpaper(app: AppHandle, name: String) -> Option<String> {
    use tauri::Manager;
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let p = app.path().resource_dir().ok()?.join("resources").join("wallpapers").join(format!("{name}.jpg"));
    p.exists().then(|| p.to_string_lossy().into_owned())
}

/// True while a full-screen app (game, video) covers the foreground monitor.
#[tauri::command]
pub fn fullscreen_active() -> bool {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls) as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&cls.as_str()) {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}
