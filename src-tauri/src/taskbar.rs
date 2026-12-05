// Taskbar shape: cuts the Windows taskbar to a floating bar, or to pills
// around its parts (macOS style: apps in the middle, the tray on its own),
// with a window region the way RoundedTB does it. The parts come from UI
// Automation. Explorer drops the region when the taskbar changes or
// restarts, so a background thread keeps it up to date. Nothing is injected
// into Explorer.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetWindowRgnBox, SetWindowRgn, HRGN, RGN_ERROR, RGN_OR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowRect};

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Shape {
    /// Gap to the screen edge, in logical pixels.
    margin: i32,
    /// Corner radius in logical pixels; large values give round ends.
    radius: i32,
    /// "bar" (one floating bar), "mac" (apps + tray) or "split" (widgets + apps + tray).
    #[serde(default)]
    mode: Option<String>,
}

struct State {
    shape: Option<Shape>,
    /// What we last applied per taskbar: hwnd -> signature.
    applied: HashMap<isize, String>,
    started: bool,
}

static DIRTY: AtomicBool = AtomicBool::new(false);

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { shape: None, applied: HashMap::new(), started: false }))
}

fn taskbars() -> Vec<HWND> {
    let mut out = vec![];
    unsafe {
        if let Ok(h) = FindWindowW(windows::core::w!("Shell_TrayWnd"), PCWSTR::null()) {
            out.push(h);
        }
        let mut after = HWND::default();
        while let Ok(h) = FindWindowExW(None, Some(after), windows::core::w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if h.is_invalid() {
                break;
            }
            out.push(h);
            after = h;
        }
    }
    out
}

fn has_region(h: HWND) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRgnBox(h, &mut r) != RGN_ERROR }
}

/// Screen rectangles of the taskbar parts: (widgets, apps, tray).
#[derive(Default)]
struct Parts {
    widgets: Option<RECT>,
    apps: Option<RECT>,
    tray: Option<RECT>,
}

fn grow(slot: &mut Option<RECT>, r: RECT) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    *slot = Some(match *slot {
        None => r,
        Some(o) => RECT { left: o.left.min(r.left), top: o.top.min(r.top), right: o.right.max(r.right), bottom: o.bottom.max(r.bottom) },
    });
}

fn parts(uia: &IUIAutomation, h: HWND) -> Option<Parts> {
    unsafe {
        let root = uia.ElementFromHandle(h).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition().ok()?).ok()?;
        let mut p = Parts::default();
        for i in 0..all.Length().ok()? {
            let Ok(e) = all.GetElement(i) else { continue };
            let id = e.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default();
            let cls = e.CurrentClassName().map(|s| s.to_string()).unwrap_or_default();
            let Ok(r) = e.CurrentBoundingRectangle() else { continue };
            match () {
                _ if id == "WidgetsButton" => grow(&mut p.widgets, r),
                _ if ["StartButton", "SearchButton", "TaskViewButton", "CopilotButton"].contains(&id.as_str())
                    || cls == "Taskbar.TaskListButtonAutomationPeer" => grow(&mut p.apps, r),
                _ if id == "SystemTrayIcon" || cls == "TrayNotifyWnd" => grow(&mut p.tray, r),
                _ => {}
            }
        }
        (p.apps.is_some() || p.tray.is_some()).then_some(p)
    }
}

/// One rounded pill, in window coordinates.
/// Kept `mx` away from the screen edges, like the floating bar.
fn pill(r: RECT, win: &RECT, pad: i32, mx: i32, my: i32, h: i32, d: i32) -> HRGN {
    let l = (r.left - win.left - pad).max(mx);
    let rr = (r.right - win.left + pad).min(win.right - win.left - mx);
    unsafe { CreateRoundRectRgn(l, my, rr + 1, h - my + 1, d, d) }
}

fn apply_one(h: HWND, shape: Option<&Shape>, applied: &mut HashMap<isize, String>, uia: Option<&IUIAutomation>) {
    let key = h.0 as isize;
    let mut win = RECT::default();
    if unsafe { GetWindowRect(h, &mut win) }.is_err() {
        return;
    }
    let (w, hgt) = (win.right - win.left, win.bottom - win.top);
    let Some(s) = shape else {
        if applied.remove(&key).is_some() || has_region(h) {
            unsafe { SetWindowRgn(h, Some(HRGN::default()), true) };
        }
        return;
    };
    let scale = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
    let m = ((s.margin as f32) * scale).round() as i32;
    let horizontal = w >= hgt;
    let (mx, my) = if horizontal { (m, m.min(hgt / 6)) } else { (m.min(w / 6), m) };
    let short = (w - 2 * mx).min(hgt - 2 * my).max(1);
    let d = ((s.radius as f32 * scale * 2.0).round() as i32).clamp(0, short);
    let mode = s.mode.as_deref().unwrap_or("bar");
    let found = if horizontal && mode != "bar" { uia.and_then(|u| parts(u, h)) } else { None };

    let sig = match &found {
        Some(p) => format!("{w}x{hgt}|{mode}|{m}|{d}|{:?}|{:?}|{:?}", p.widgets.map(|r| (r.left, r.right)), p.apps.map(|r| (r.left, r.right)), p.tray.map(|r| (r.left, r.right))),
        None => format!("{w}x{hgt}|bar|{m}|{d}"),
    };
    if applied.get(&key) == Some(&sig) && has_region(h) {
        return;
    }
    let rgn = unsafe {
        match &found {
            Some(p) => {
                let pad = (8.0 * scale).round() as i32;
                let total = CreateRectRgn(0, 0, 0, 0);
                let add = |r: Option<RECT>| {
                    if let Some(r) = r {
                        let one = pill(r, &win, pad, mx, my, hgt, d);
                        CombineRgn(Some(total), Some(total), Some(one), RGN_OR);
                        let _ = DeleteObject(one.into());
                    }
                };
                if mode == "split" {
                    add(p.widgets);
                }
                add(p.apps);
                add(p.tray);
                total
            }
            None => CreateRoundRectRgn(mx, my, w - mx + 1, hgt - my + 1, d, d),
        }
    };
    // The window owns the region from here on; we must not delete it.
    if unsafe { SetWindowRgn(h, Some(rgn), true) } != 0 {
        applied.insert(key, sig);
    }
}

fn tick(uia: Option<&IUIAutomation>) {
    let mut st = state().lock().unwrap();
    let shape = st.shape.clone();
    let bars = taskbars();
    st.applied.retain(|k, _| bars.iter().any(|h| h.0 as isize == *k));
    for h in bars {
        apply_one(h, shape.as_ref(), &mut st.applied, uia);
    }
}

fn ensure_thread() {
    let mut st = state().lock().unwrap();
    if st.started {
        return;
    }
    st.started = true;
    std::thread::spawn(|| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let uia: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
        let mut since = 0u32;
        loop {
            let active = state().lock().unwrap().shape.is_some();
            let dirty = DIRTY.swap(false, Ordering::Relaxed);
            // Fast when a change was asked for, about once a second otherwise.
            if dirty || (active && since >= 4) || (!active && since >= 10) {
                tick(uia.as_ref());
                since = 0;
            }
            since += 1;
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

/// Sets the taskbar shape; None gives Windows its own taskbar back.
#[tauri::command]
pub fn taskbar_shape(shape: Option<Shape>) {
    state().lock().unwrap().shape = shape;
    DIRTY.store(true, Ordering::Relaxed);
    ensure_thread();
}

/// Called on exit and restore: clears the region right away.
pub fn reset() {
    state().lock().unwrap().shape = None;
    tick(None);
}
