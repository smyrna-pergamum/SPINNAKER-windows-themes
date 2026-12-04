// One settings document, shared by every window through the backend.
import { api, listen } from './api.js';
import { THEMES } from './themes.js';

const sysLang = (navigator.language || 'en').slice(0, 2);

export const DEFAULTS = {
  version: 1,
  lang: ['de', 'tr'].includes(sysLang) ? sysLang : 'en',
  themeId: 'glass',
  custom: {},
  wallSource: {},
  wallStyle: 'fill',
  apply: { wallpaper: true, lockscreen: true, mode: true, accent: true, transparency: true, taskbarAccent: false, titlebarAccent: false },
  windows: { enabled: false, border: true, caption: false, corner: true, backdrop: false },
  modules: {
    dock: { on: true, position: 'right' },
    island: { on: true },
    clock: { on: true, x: null, y: null },
    widgets: { on: false, x: null, y: null },
    weather: { on: false, x: null, y: null },
    live: { on: true },
  },
  dock: {
    items: [
      { name: 'SPINNAKER', path: 'spinnaker:studio', lucide: 'sailboat' },
      { sep: true },
      { name: 'File Explorer', path: 'C:\\Windows\\explorer.exe' },
      { name: 'Settings', path: 'ms-settings:', lucide: 'settings' },
      { name: 'Terminal', path: 'wt.exe', lucide: 'square-terminal' },
      { sep: true },
      { name: 'Recycle Bin', path: 'shell:RecycleBinFolder', lucide: 'trash-2' },
    ],
  },
  weather: { city: '', lat: null, lon: null },
  h24: true,
  layoutUnlocked: false,
  applied: null,
  theme: null,
};

let state = null;
const subs = new Set();

function merge(base, over) {
  if (!over || typeof over !== 'object' || Array.isArray(over)) return over ?? base;
  const out = { ...base };
  for (const k in over) out[k] = base && typeof base[k] === 'object' && !Array.isArray(base[k]) ? merge(base[k], over[k]) : over[k];
  return out;
}

export async function load() {
  const saved = await api.configGet().catch(() => null);
  state = merge(structuredClone(DEFAULTS), saved || {});
  if (!state.theme) state.theme = findTheme(state.themeId);
  listen('config-changed', (v) => { state = merge(structuredClone(DEFAULTS), v); subs.forEach((f) => f(state)); });
  return state;
}

export const get = () => state;

let timer = null;
export function save(patch) {
  state = merge(state, patch);
  if (patch.themeId || patch.custom) state.theme = findTheme(state.themeId);
  localStorage.setItem('sp-config', JSON.stringify(state));
  clearTimeout(timer);
  timer = setTimeout(() => api.configSet(state), 120);
  subs.forEach((f) => f(state));
  return state;
}

export function onChange(fn) { subs.add(fn); return () => subs.delete(fn); }

export function allThemes() {
  return [...THEMES, ...Object.values(state?.custom || {})];
}

export function findTheme(id) {
  return state?.custom?.[id] || THEMES.find((t) => t.id === id) || THEMES[0];
}
