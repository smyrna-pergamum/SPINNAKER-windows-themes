// SPINNAKER: theme studio, dock, dynamic island and desktop widgets for Windows 11.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod desktop;
mod media;
mod net;
mod shell;
mod system;
mod taskbar;
mod winstyle;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WindowEvent,
};

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Tray click: open the studio, or tuck it away when it is already in front.
fn toggle_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let shown = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
        if shown && w.is_focused().unwrap_or(false) {
            let _ = w.minimize();
        } else {
            show_main(app);
        }
    }
}

/// The studio has no system frame. Give it the minimize box and system menu
/// so its taskbar button minimizes and restores like any other window, and
/// shrink it to fit small or scaled screens.
fn prepare_main(w: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::*;
    if let Ok(h) = w.hwnd() {
        let hwnd = HWND(h.0);
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let add = (WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0) as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style | add);
        }
    }
    if let (Ok(Some(mon)), Ok(size)) = (w.current_monitor(), w.outer_size()) {
        let area = mon.work_area();
        let (mw, mh) = (area.size.width as f64 * 0.94, area.size.height as f64 * 0.94);
        if size.width as f64 > mw || size.height as f64 > mh {
            let _ = w.set_min_size(Some(tauri::LogicalSize::new(760.0, 520.0)));
            let nw = (size.width as f64).min(mw);
            let nh = (size.height as f64).min(mh);
            let _ = w.set_size(tauri::PhysicalSize::new(nw as u32, nh as u32));
            let x = area.position.x as f64 + (area.size.width as f64 - nw) / 2.0;
            let y = area.position.y as f64 + (area.size.height as f64 - nh) / 2.0;
            let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
        }
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    use tauri_plugin_global_shortcut::{Code, Modifiers, ShortcutState};
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT, Code::Space) {
                        let _ = app.emit_to("main", "tray-action", "launcher");
                    } else if shortcut.matches(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT, Code::KeyQ) {
                        // Emergency exit: undo live changes and quit.
                        winstyle::reset_all(app);
                        let _ = system::desktop_icons_set(true);
                        app.exit(0);
                    }
                })
                .build(),
        )
        .manage(winstyle::StyleState::default())
        .invoke_handler(tauri::generate_handler![
            config::config_get,
            config::config_set,
            system::apply_system,
            system::set_wallpaper_file,
            system::backup_info,
            system::backup_create,
            system::backup_restore,
            system::taskbar_get,
            system::taskbar_set,
            system::desktop_icons_get,
            system::desktop_icons_set,
            system::work_area,
            system::sys_stats,
            system::app_data_dir,
            system::download_photo,
            system::download_video,
            system::bundled_wallpaper,
            system::fullscreen_active,
            audio::volume_get,
            desktop::pin_to_desktop,
            desktop::refresh_wallpaper,
            audio::volume_set,
            winstyle::window_style_set,
            shell::file_icon,
            shell::start_menu_apps,
            shell::launch,
            shell::dock_activate,
            taskbar::taskbar_shape,
            media::media_state,
            media::media_control,
            net::http_get,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            winstyle::start(&handle);
            shell::track_foreground();
            desktop::keep_cards_at_bottom(handle.clone());
            {
                // A shortcut taken by another app must not stop SPINNAKER from starting.
                use tauri_plugin_global_shortcut::GlobalShortcutExt;
                for s in ["ctrl+alt+space", "ctrl+alt+shift+q"] {
                    if let Err(e) = app.global_shortcut().register(s) {
                        eprintln!("shortcut {s}: {e}");
                    }
                }
            }

            let open = MenuItem::with_id(app, "open", "Open SPINNAKER", true, None::<&str>)?;
            let standby = MenuItem::with_id(app, "standby", "Standby screen", true, None::<&str>)?;
            let overlays = MenuItem::with_id(app, "overlays", "Show / hide desktop modules", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &standby, &overlays, &sep, &quit])?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("icon"))
                .tooltip("SPINNAKER")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "standby" => {
                        let _ = app.emit_to("main", "tray-action", "standby");
                    }
                    "overlays" => {
                        let _ = app.emit_to("main", "tray-action", "toggle-overlays");
                    }
                    "quit" => {
                        winstyle::reset_all(app);
                        app.exit(0)
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        toggle_main(tray.app_handle());
                    }
                })
                .build(app)?;

            if let Some(w) = app.get_webview_window("main") {
                prepare_main(&w);
                if std::env::args().any(|a| a == "--minimized") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // The studio hides to the tray so desktop modules keep running.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building SPINNAKER")
        .run(|_, event| {
            // Give Windows its own taskbar back when SPINNAKER quits.
            if let tauri::RunEvent::Exit = event {
                taskbar::reset();
            }
        });
}
