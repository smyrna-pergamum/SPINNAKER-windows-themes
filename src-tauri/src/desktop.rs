// Live wallpaper: puts a SPINNAKER window behind the desktop icons, the way
// live-wallpaper apps do it. Works with both desktop layouts: the classic
// one (a separate WorkerW behind the icons) and the Windows 11 24H2 one
// (WorkerW and the icon view are children of Progman).
use tauri::{AppHandle, Manager};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe fn find(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    FindWindowExW(parent, after, class, PCWSTR::null()).ok()
}

/// Returns (parent to use, window to sit just below, if any).
unsafe fn desktop_host() -> Option<(HWND, Option<HWND>)> {
    let progman = FindWindowW(windows::core::w!("Progman"), PCWSTR::null()).ok()?;
    // Ask Explorer to create the WorkerW layer behind the icons.
    let mut r = 0usize;
    let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, Some(&mut r));

    // Windows 11 24H2+: icon view and WorkerW are children of Progman.
    if let Some(defview) = find(Some(progman), None, windows::core::w!("SHELLDLL_DefView")) {
        if find(Some(progman), None, windows::core::w!("WorkerW")).is_some() {
            return Some((progman, Some(defview)));
        }
    }
    // Classic: find the top-level window holding the icon view, then the
    // WorkerW that follows it; that one draws the wallpaper.
    let mut w: Option<HWND> = None;
    loop {
        let next = find(None, w, windows::core::w!("WorkerW"));
        let Some(cur) = next else { break };
        if find(Some(cur), None, windows::core::w!("SHELLDLL_DefView")).is_some() {
            if let Some(behind) = find(None, Some(cur), windows::core::w!("WorkerW")) {
                return Some((behind, None));
            }
        }
        w = Some(cur);
    }
    // Progman holds the icon view and no WorkerW appeared: use Progman.
    let defview = find(Some(progman), None, windows::core::w!("SHELLDLL_DefView"));
    Some((progman, defview))
}

#[tauri::command]
pub fn pin_to_desktop(app: AppHandle, label: String) -> Result<(), String> {
    let win = app.get_webview_window(&label).ok_or("window not found")?;
    let hwnd = HWND(win.hwnd().map_err(|e| e.to_string())?.0);
    unsafe {
        let (host, below) = desktop_host().ok_or("desktop window not found")?;
        // Primary monitor, in the host's coordinates (it spans the virtual screen).
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        SetWindowLongW(hwnd, GWL_STYLE, ((style & !WS_POPUP.0 & !WS_CAPTION.0 & !WS_THICKFRAME.0) | WS_CHILD.0 | WS_VISIBLE.0) as i32);
        SetParent(hwnd, Some(host)).map_err(|e| format!("SetParent: {e}"))?;
        let after = below.unwrap_or(HWND_TOP);
        SetWindowPos(hwnd, Some(after), -vx, -vy, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED)
            .map_err(|e| format!("SetWindowPos: {e}"))?;
    }
    Ok(())
}

/// Repaints the normal wallpaper after the live window is gone.
#[tauri::command]
pub fn refresh_wallpaper() {
    let mut buf = [0u16; 1024];
    unsafe {
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() {
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(buf.as_mut_ptr() as *mut _), SPIF_SENDCHANGE);
        }
    }
}

/// Desktop cards (clock, widgets, weather, added widgets) belong under every
/// app window. Windows forgets "always on bottom" when such a window is
/// created or resized, so this thread pushes them back down once a second.
pub fn keep_cards_at_bottom(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(1000));
        for (label, win) in app.webview_windows() {
            let card = matches!(label.as_str(), "clock" | "widgets" | "weather") || label.starts_with("dw-");
            if !card {
                continue;
            }
            let Ok(h) = win.hwnd() else { continue };
            let hwnd = HWND(h.0);
            unsafe {
                // Already at the bottom when nothing visible sits below it.
                let mut below = GetWindow(hwnd, GW_HWNDNEXT).ok();
                let mut covered = false;
                while let Some(b) = below {
                    if b.is_invalid() {
                        break;
                    }
                    if IsWindowVisible(b).as_bool() && GetWindowLongW(b, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 {
                        let mut cls = [0u16; 32];
                        let n = GetClassNameW(b, &mut cls) as usize;
                        let c = String::from_utf16_lossy(&cls[..n]);
                        if c != "Progman" && c != "WorkerW" {
                            covered = true;
                            break;
                        }
                    }
                    below = GetWindow(b, GW_HWNDNEXT).ok();
                }
                if covered {
                    let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            }
        }
    });
}
