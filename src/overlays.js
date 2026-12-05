// Creates, places and removes the desktop module windows (dock, island,
// clock, widgets, weather, live wallpaper, standby). Runs in the studio window.
import { isTauri, api } from './api.js';
import { sourceFor } from './photos.js';
import { WIDGETS } from './deskwidgets.js';
import { findTheme } from './store.js';

/** Taskbar cut-out for the applied theme, or null for the Windows taskbar. */
export function taskbarSpec(cfg) {
  const mode = cfg.taskbarShape || 'theme';
  if (!cfg.overlaysActive || !cfg.applied || mode === 'off') return null;
  const r = findTheme(cfg.applied)?.radius ?? 12;
  const shape = mode === 'theme' ? (r >= 16 ? 'pill' : r >= 6 ? 'floating' : 'square') : mode;
  // mac: apps in a centered pill, tray on its own; split: widgets, apps and tray.
  if (shape === 'mac' || shape === 'split') return { margin: 5, radius: Math.min(18, Math.max(10, r)), mode: shape };
  return { margin: 6, radius: shape === 'pill' ? 999 : shape === 'square' ? 0 : Math.min(16, Math.max(8, r)), mode: 'bar' };
}

const SPEC = {
  dock: { top: true },
  island: { top: true },
  clock: { bottom: true },
  widgets: { bottom: true },
  weather: { bottom: true },
};

let WW = null;
async function mods() {
  if (!WW) {
    const w = await import('@tauri-apps/api/webviewWindow');
    const d = await import('@tauri-apps/api/dpi');
    WW = { ...w, ...d };
  }
  return WW;
}

function dockSize(cfg) {
  const items = cfg.dock.items;
  const len = items.reduce((a, it) => a + (it.sep ? 10 : 54), 0) + 16;
  const thick = 64 + 12;
  return cfg.modules.dock.position === 'bottom' ? [len + 40, thick + 20] : [thick + 20, len + 40];
}

function clockSize(theme) {
  return { stack: [360, 360], big: [620, 260], serif: [560, 240], mono: [400, 230], pixel: [380, 200], card: [440, 200], ring: [310, 310], paper: [380, 220], cat: [400, 360] }[theme.clock] || [420, 300];
}

/** Logical geometry {x,y,w,h} of a module on the primary work area. */
export function geometry(name, cfg, wa, dpr) {
  const L = { x: wa.x / dpr, y: wa.y / dpr, w: wa.w / dpr, h: wa.h / dpr };
  const m = cfg.modules[name] || {};
  if (name === 'dock') {
    const [w, h] = dockSize(cfg);
    const p = m.position;
    if (p === 'bottom') return { x: L.x + (L.w - w) / 2, y: L.y + L.h - h, w, h };
    if (p === 'left') return { x: L.x, y: L.y + (L.h - h) / 2, w, h };
    return { x: L.x + L.w - w, y: L.y + (L.h - h) / 2, w, h };
  }
  if (name === 'island') return { x: L.x + (L.w - 340) / 2, y: L.y + 6, w: 340, h: 56 };
  if (name === 'clock') {
    const [w, h] = clockSize(cfg.theme);
    return { x: m.x ?? L.x + (L.w - w) / 2, y: m.y ?? L.y + L.h * 0.3 - h / 2, w, h };
  }
  if (name === 'widgets') return { x: m.x ?? L.x + 24, y: m.y ?? L.y + 90, w: 300, h: 620 };
  if (name === 'weather') return { x: m.x ?? L.x + L.w - 470, y: m.y ?? L.y + L.h - 320, w: 440, h: 290 };
  return { x: 0, y: 0, w: 300, h: 300 };
}

export async function syncOverlays(cfg, visible = true) {
  if (!isTauri) return;
  api.taskbarShape(taskbarSpec(cfg)).catch(() => {});
  const { WebviewWindow, LogicalPosition, LogicalSize } = await mods();
  const wa = await api.workArea();
  const dpr = window.devicePixelRatio || 1;
  for (const name of Object.keys(SPEC)) {
    const want = visible && cfg.modules[name]?.on;
    let win = await WebviewWindow.getByLabel(name);
    if (!want) { if (win) await win.destroy().catch(() => {}); continue; }
    const g = geometry(name, cfg, wa, dpr);
    if (win) {
      if (name === 'dock') continue; // the dock sizes and places itself
      if (name !== 'clock') await win.setSize(new LogicalSize(g.w, g.h)).catch(() => {}); // the clock fits itself
      await win.setPosition(new LogicalPosition(g.x, g.y)).catch(() => {});
      continue;
    }
    win = new WebviewWindow(name, {
      url: `index.html?w=${name}`,
      x: g.x, y: g.y, width: g.w, height: g.h,
      transparent: true, decorations: false, shadow: false, resizable: false,
      skipTaskbar: true, focus: false, visible: true,
      alwaysOnTop: !!SPEC[name].top, alwaysOnBottom: !!SPEC[name].bottom,
      title: `SPINNAKER ${name}`,
    });
    win.once('tauri://error', (e) => console.warn('overlay', name, e));
  }
  await syncDeskWidgets(cfg, visible);
  await syncLive(cfg, visible);
}

/** One small window per desktop widget the user added (label dw-<id>). */
async function syncDeskWidgets(cfg, visible) {
  const { WebviewWindow, getAllWebviewWindows } = await mods();
  const list = visible ? (cfg.deskWidgets || []).filter((w) => WIDGETS[w.type]) : [];
  const want = new Set(list.map((w) => `dw-${w.id}`));
  for (const win of await getAllWebviewWindows()) {
    if (win.label.startsWith('dw-') && !want.has(win.label)) await win.destroy().catch(() => {});
  }
  const wa = await api.workArea();
  const dpr = window.devicePixelRatio || 1;
  let row = 0;
  for (const w of list) {
    const label = `dw-${w.id}`;
    if (await WebviewWindow.getByLabel(label)) continue;
    const [ww, wh] = WIDGETS[w.type].size;
    const x = w.x ?? (wa.x + wa.w) / dpr - ww - 120 - Math.floor(row / 3) * (ww + 16);
    const y = w.y ?? wa.y / dpr + 90 + (row % 3) * 300;
    row++;
    const win = new WebviewWindow(label, {
      url: `index.html?w=dw&id=${encodeURIComponent(w.id)}`,
      x, y, width: ww, height: wh,
      transparent: true, decorations: false, shadow: false, resizable: false,
      skipTaskbar: true, focus: false, visible: true, alwaysOnBottom: true,
      title: `SPINNAKER widget`,
    });
    win.once('tauri://error', (e) => console.warn('widget', label, e));
  }
}

/** True when the applied theme's wallpaper is an animated scene. */
export function liveWanted(cfg) {
  const th = cfg.theme;
  if (!th || cfg.applied !== th.id || cfg.modules.live?.on === false) return false;
  return !!cfg.weatherWall || /^(live|video):/.test(sourceFor(cfg, th));
}

// The live wallpaper is a plain window that the backend moves behind the
// desktop icons. Removing it repaints the normal (static) wallpaper.
async function syncLive(cfg, visible) {
  const { WebviewWindow } = await mods();
  let win = await WebviewWindow.getByLabel('live');
  const want = visible && liveWanted(cfg);
  if (!want) {
    if (win) { await win.destroy().catch(() => {}); await api.refreshWallpaper().catch(() => {}); }
    return;
  }
  if (win) return; // the view follows config changes itself
  const wa = await api.workArea();
  const dpr = window.devicePixelRatio || 1;
  win = new WebviewWindow('live', {
    url: 'index.html?w=live',
    x: 0, y: 0, width: wa.screenW / dpr, height: wa.screenH / dpr,
    decorations: false, shadow: false, resizable: false, skipTaskbar: true, focus: false,
    visible: true, alwaysOnBottom: true, backgroundColor: cfg.theme.c.bg, title: 'SPINNAKER live',
  });
  win.once('tauri://created', () => setTimeout(() => api.pinToDesktop('live').catch((e) => console.warn('pin', e)), 250));
  win.once('tauri://error', (e) => console.warn('live', e));
}

/** Ctrl+Alt+Space: a centred search box for apps, themes and commands. */
export async function openLauncher() {
  if (!isTauri) return;
  const { WebviewWindow } = await mods();
  const old = await WebviewWindow.getByLabel('launcher');
  if (old) { await old.destroy().catch(() => {}); return; } // the shortcut toggles it
  const wa = await api.workArea();
  const dpr = window.devicePixelRatio || 1;
  const w = 640, h = 440;
  const win = new WebviewWindow('launcher', {
    url: 'index.html?w=launcher',
    x: (wa.x + wa.w / 2) / dpr - w / 2, y: wa.y / dpr + (wa.h / dpr) * 0.2, width: w, height: h,
    transparent: true, decorations: false, shadow: false, resizable: false, skipTaskbar: true,
    alwaysOnTop: true, focus: true, title: 'SPINNAKER launcher',
  });
  win.once('tauri://created', () => win.setFocus().catch(() => {}));
}

export async function openStandby() {
  if (!isTauri) return;
  const { WebviewWindow } = await mods();
  const old = await WebviewWindow.getByLabel('standby');
  if (old) { await old.setFocus(); return; }
  new WebviewWindow('standby', {
    url: 'index.html?w=standby', fullscreen: true, decorations: false, alwaysOnTop: true,
    skipTaskbar: true, focus: true, title: 'SPINNAKER Standby', backgroundColor: '#000000',
  });
}
