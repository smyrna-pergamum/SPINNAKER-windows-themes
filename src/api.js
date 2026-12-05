// Backend calls. In a plain browser (vite dev without Tauri) every call
// falls back to harmless demo data so the UI can still be developed.
export const isTauri = typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;

let core = null;
async function inv(cmd, args) {
  if (!isTauri) return demo(cmd, args);
  core ||= await import('@tauri-apps/api/core');
  return core.invoke(cmd, args);
}

function demo(cmd) {
  switch (cmd) {
    case 'config_get': return JSON.parse(localStorage.getItem('sp-config') || 'null');
    case 'config_set': return null;
    case 'work_area': return { x: 0, y: 0, w: 1920, h: 1032, screenW: 1920, screenH: 1080 };
    case 'sys_stats': return { cpu: 12 + Math.random() * 20, memUsed: 7.1e9, memTotal: 16e9, uptime: 93000, dark: true };
    case 'media_state': return { title: 'Northern Lights', artist: 'Open Sea Ensemble', playing: true, position: 74, duration: 212, thumb: null };
    case 'backup_info': return { exists: false };
    case 'taskbar_get': return { alignLeft: false, autohide: false };
    case 'desktop_icons_get': return true;
    case 'volume_get': return { level: 0.42, muted: false };
    case 'fullscreen_active': return false;
    case 'start_menu_apps': return [{ name: 'Calculator', path: 'calc.exe' }, { name: 'Notepad', path: 'notepad.exe' }];
    case 'apply_system': return { wallpaper: 'ok', lockscreen: 'ok', mode: 'ok', accent: 'ok' };
    default: return null;
  }
}

export const api = {
  configGet: () => inv('config_get'),
  configSet: (value) => inv('config_set', { value }),
  applySystem: (req) => inv('apply_system', { req }),
  setWallpaperFile: (path, style) => inv('set_wallpaper_file', { path, style }),
  backupInfo: () => inv('backup_info'),
  backupCreate: () => inv('backup_create'),
  backupRestore: () => inv('backup_restore'),
  taskbarGet: () => inv('taskbar_get'),
  taskbarSet: (alignLeft, autohide) => inv('taskbar_set', { alignLeft, autohide }),
  desktopIconsGet: () => inv('desktop_icons_get'),
  desktopIconsSet: (visible) => inv('desktop_icons_set', { visible }),
  workArea: () => inv('work_area'),
  sysStats: () => inv('sys_stats'),
  windowStyle: (opts) => inv('window_style_set', { opts }),
  fileIcon: (path) => inv('file_icon', { path }),
  startMenuApps: () => inv('start_menu_apps'),
  launch: (path) => inv('launch', { path }),
  dockActivate: (path) => (isTauri ? inv('dock_activate', { path }) : Promise.resolve('launched')),
  taskbarShape: (shape) => inv('taskbar_shape', { shape }),
  mediaState: (withThumb) => inv('media_state', { withThumb }),
  mediaControl: (action) => inv('media_control', { action }),
  downloadPhoto: (url, width) => inv('download_photo', { url, width }),
  downloadVideo: (url, id) => inv('download_video', { url, id }),
  httpGet: (url) => (isTauri ? inv('http_get', { url }) : fetch(url).then((r) => r.text())),
  bundledWallpaper: (name) => inv('bundled_wallpaper', { name }),
  pinToDesktop: (label) => inv('pin_to_desktop', { label }),
  refreshWallpaper: () => inv('refresh_wallpaper'),
  fullscreenActive: () => inv('fullscreen_active'),
  volumeGet: () => inv('volume_get'),
  volumeSet: (level, muted) => inv('volume_set', { level, muted }),
};

export async function listen(name, fn) {
  if (!isTauri) return () => {};
  const ev = await import('@tauri-apps/api/event');
  return ev.listen(name, (e) => fn(e.payload));
}

export async function emit(name, payload) {
  if (!isTauri) return;
  const ev = await import('@tauri-apps/api/event');
  return ev.emit(name, payload);
}
