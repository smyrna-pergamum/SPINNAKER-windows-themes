// Window styling for other apps: border color, title bar colors, corner shape
// and system backdrop, through DWM attributes (Windows 11 22000+). Nothing is
// injected into other processes; DWM draws these for any top-level window.
// A light background loop styles windows as they open.
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

#[derive(Deserialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StyleOptions {
    pub enabled: bool,
    pub border: Option<String>,
    pub caption: Option<String>,
    pub caption_text: Option<String>,
    /// default | round | small | square
    pub corner: Option<String>,
    /// none | mica | acrylic | tabbed (leave unset to not touch)
    pub backdrop: Option<String>,
}

#[derive(Default)]
pub struct StyleState {
    opts: Arc<Mutex<StyleOptions>>,
    /// set when windows must be returned to their defaults once
    reset: Arc<AtomicBool>,
}

const COLOR_DEFAULT: u32 = 0xFFFF_FFFF;

fn colorref(hex: &Option<String>) -> u32 {
    let Some(h) = hex else { return COLOR_DEFAULT };
    let s = h.trim_start_matches('#');
    if s.len() < 6 {
        return COLOR_DEFAULT;
    }
    let p = |i: usize| u32::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    p(0) | p(2) << 8 | p(4) << 16
}

struct Applied {
    border: u32,
    caption: u32,
    text: u32,
    corner: i32,
    backdrop: Option<i32>,
    own_pid: u32,
}

fn eligible(hwnd: HWND, own_pid: u32) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0 {
            return false;
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 && style & WS_THICKFRAME.0 == 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid != own_pid
    }
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let a = &*(lp.0 as *const Applied);
    if eligible(hwnd, a.own_pid) {
        let set = |attr: DWMWINDOWATTRIBUTE, v: &u32| {
            let _ = DwmSetWindowAttribute(hwnd, attr, v as *const u32 as *const _, 4);
        };
        set(DWMWA_BORDER_COLOR, &a.border);
        set(DWMWA_CAPTION_COLOR, &a.caption);
        set(DWMWA_TEXT_COLOR, &a.text);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &a.corner as *const i32 as *const _, 4);
        if let Some(b) = a.backdrop {
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &b as *const i32 as *const _, 4);
        }
    }
    BOOL(1)
}

fn apply_all(o: &StyleOptions) {
    let a = if o.enabled {
        Applied {
            border: colorref(&o.border),
            caption: colorref(&o.caption),
            text: colorref(&o.caption_text),
            corner: match o.corner.as_deref() {
                Some("square") => 1,
                Some("round") => 2,
                Some("small") => 3,
                _ => 0,
            },
            backdrop: match o.backdrop.as_deref() {
                Some("none") => Some(1),
                Some("mica") => Some(2),
                Some("acrylic") => Some(3),
                Some("tabbed") => Some(4),
                _ => None,
            },
            own_pid: std::process::id(),
        }
    } else {
        Applied { border: COLOR_DEFAULT, caption: COLOR_DEFAULT, text: COLOR_DEFAULT, corner: 0, backdrop: Some(0), own_pid: std::process::id() }
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&a as *const Applied as isize));
    }
}

pub fn start(app: &AppHandle) {
    let st = app.state::<StyleState>();
    let opts = st.opts.clone();
    let reset = st.reset.clone();
    std::thread::spawn(move || loop {
        let o = opts.lock().unwrap().clone();
        if o.enabled {
            apply_all(&o);
        } else if reset.swap(false, Ordering::SeqCst) {
            apply_all(&o);
        }
        std::thread::sleep(Duration::from_millis(1200));
    });
}

pub fn reset_all(app: &AppHandle) {
    let st = app.state::<StyleState>();
    let mut o = st.opts.lock().unwrap();
    if o.enabled {
        o.enabled = false;
        apply_all(&o);
    }
}

#[tauri::command]
pub fn window_style_set(app: AppHandle, opts: StyleOptions) {
    let st = app.state::<StyleState>();
    let was = st.opts.lock().unwrap().enabled;
    if was && !opts.enabled {
        st.reset.store(true, Ordering::SeqCst);
    }
    apply_all(&opts);
    *st.opts.lock().unwrap() = opts;
}
