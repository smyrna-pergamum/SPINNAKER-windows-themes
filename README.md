<p align="center"><img src="docs/icon.png" width="112" alt="SPINNAKER icon"></p>

<h1 align="center">SPINNAKER</h1>

<p align="center"><b>Theme studio for Windows 11.</b> 66 complete desktop themes, 11 of them animated — wallpaper, lock screen,
accent colors, dark mode, window borders — plus a live weather wallpaper, a themed dock, a dynamic island, a launcher,
a desktop clock, a weather widget and more.<br>
English · Deutsch · Türkçe</p>

<p align="center"><img src="docs/screenshots/synthwave.webp" alt="SPINNAKER theme studio showing the Synthwave theme"></p>

> A *spinnaker* is the big, colorful sail a ship raises when the wind is behind it. SPINNAKER raises a new set of colors on your desktop.

**Website:** [smyrna-pergamum.github.io/SPINNAKER-windows-themes](https://smyrna-pergamum.github.io/SPINNAKER-windows-themes/)

## Download

Get the installer from the [latest release](https://github.com/smyrna-pergamum/SPINNAKER-windows-themes/releases/latest):
`SPINNAKER_x.y.z_x64-setup.exe` (recommended, installs for your user without admin rights) or the `.msi`.

Requires Windows 11 (window borders and corners need build 22000 or later; most other features also work on Windows 10).
WebView2 is part of Windows 11; the installer adds it if it is missing.

## What a theme changes

Click **Apply theme** and SPINNAKER sets, in one step:

| Part | How |
|---|---|
| Desktop wallpaper | a photo, the theme's own generated artwork, an animated scene, live weather, or your own picture |
| Lock screen picture | the same picture, through Windows' own lock screen API |
| Light / dark mode | apps and system follow the theme |
| Accent color | Start, buttons, links, optionally taskbar and title bars |
| Transparency effects | on for glass themes |
| App windows (optional) | border color, title bar colors, corner shape and Mica/acrylic for open windows |
| Dock, island, clock, widgets | restyled live to the theme's colors, fonts, shapes and surface style |

Each part can be switched off under **What gets changed**. Before the first change SPINNAKER saves your own Windows
settings; **Backup & restore** puts them back with one click. No system files are modified, nothing is injected into
other apps, Explorer is never restarted and no admin rights are needed.

## The themes

Glass Morphism · Cyberpunk · Modern Black · Minimalism · Linear Dark · Bauhaus · Neobrutalism · Bento Grid · Cybercore ·
Claymorphism · Surrealism · Scrapbook · Pixel Art · Y2K Aesthetic · Neumorphism · Editorial Design · Synthwave · Maximalism ·
Swiss Design · Luxury Typography · Conceptual Sketch · Ethereal · Bohemian · Victorian · Wabi-Sabi · AI Style · Comic ·
Holographic HUD · Retro · Nordic · Zen · Retro Classic · Fluent Modern · Aero Glass · Soft Aqua · Vaporwave · Solarpunk ·
Art Deco · Memphis · Material You · Terminal · Frutiger Aero · Steampunk · Kawaii Pastel · Deep Sea · Midnight Aurora ·
Mocha · Sakura · Gothic · Blueprint · De Stijl · Sumi-e Ink · Desert Dune · Lo-fi Sunset · Monochrome Paper

**Animated (live) themes** — Rainy Window · Snowfall · Neon Drive · Aurora Live · Hyperspace · Code Rain ·
Ocean Breeze · Firefly Forest · Lava Lamp · Neural Plexus · Live Weather. Their wallpaper moves behind your desktop
icons (filter by **Live** in the studio).

![Aurora Live, an animated theme](docs/screenshots/live.webp)

Every theme is a full design system: palette (contrast-checked), a display and a text font, corner radius, blur,
opacity, border, one of 13 surface styles (glass, neon, brutal, neumorphic, clay, pixel, paper, sketch, HUD, chrome,
deco, bevel, flat), one of 8 clock layouts and its own wallpaper generator.

| | |
|---|---|
| ![Glass Morphism](docs/screenshots/themes.webp) | ![Cyberpunk](docs/screenshots/cyberpunk.webp) |
| ![Neobrutalism](docs/screenshots/brutal.webp) | ![Holographic HUD](docs/screenshots/hud.webp) |

### Wallpapers in any resolution

* **Photos** — two hand-picked photos per theme (110 in total) from Unsplash photographers, credited in the app and in
  [CREDITS.md](CREDITS.md). The originals (up to 7680 px wide) live in [`wallpapers/`](wallpapers/). The app ships
  2560 px copies; on a larger screen (4K, 5K, 8K) it fetches the full-resolution original from this repository once and keeps it.
* **Generated artwork** — every theme can draw its own original artwork in code (47 generators: synthwave grids,
  Bauhaus shapes, pixel landscapes, aurora, blueprint, Mondrian, ink wash, topographic lines…) at the exact size of
  your screen, so it is always sharp. **Save artwork as 8K PNG** exports it.
* **Animated scenes** — the live themes draw rain on a window, snowfall, a neon highway, aurora, a star warp,
  code rain, waves, fireflies, a lava lamp or a neural network, in code, at up to 30 fps.
* **Live weather** — available for every theme. The sky follows the weather outside: sun and rays, moon and stars
  at night, light or overcast clouds, drizzle, rain, snow, fog or a thunderstorm with lightning; clouds move with
  the wind. Data comes from [Open-Meteo](https://open-meteo.com) every 10 minutes (pick your city in Settings).
* **Your own image** — any JPG, PNG, BMP or WebP.

Animated wallpapers sit behind the desktop icons, the way live-wallpaper apps do it, and pause while a full-screen app
or game is in front. Windows itself keeps a still picture of the same theme as wallpaper and
lock screen, so nothing looks broken when SPINNAKER is closed.

![Animated scene and live weather wallpapers](docs/screenshots/live-wallpaper.webp)

![Wallpaper picker](docs/screenshots/wallpaper.webp)

## Desktop modules

* **Dock** — left, right or bottom. Add apps from the Start menu, any program or shortcut; real app icons are read from Windows.
* **Dynamic island** — a pill at the top that shows the time or the song that is playing (Spotify, browsers, any app
  in Windows' media controls). Hover to open it: cover, play/pause/skip, weather, CPU/RAM, and quick buttons for
  light/dark, desktop icons, standby screen and a surprise theme.
  The open island also has a volume slider with mute, and a 25-minute focus timer that counts down in the pill.
  It hides itself while a full-screen app or game is running.
* **Weather widget** — temperature, condition, feels like, humidity, wind, today's low/high and the next 8 hours.
* **Clock** and **widgets** (weather, system load, calendar) — they sit on the desktop under your windows, are
  click-through, and can be dragged anywhere with **Move widgets**.
* **Launcher** — press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> anywhere and type: apps from the Start menu,
  any theme (Enter applies it) and commands such as dark/light mode, hide desktop icons or standby.
* **Standby screen** — a full-screen themed clock with what's playing, for when you step away (Esc closes it).
* **Taskbar & desktop** — left or centered taskbar icons, auto-hide, hide desktop icons for a clean look.

![Desktop settings](docs/screenshots/desktop.webp)

### Shortcuts

| Keys | Does |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> | open or close the launcher |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Q</kbd> | emergency exit: reset every window, show desktop icons and quit |

## Theme editor

Change any color, the two fonts, radius, blur, opacity, border, surface style, clock layout and artwork, with a live
preview and a WCAG contrast check (text on surface, text on background, accent on surface). Save as your own theme,
export it as a `.spinnaker-theme.json` file and import themes from others.

![Theme editor](docs/screenshots/editor.webp)

## Three languages

The whole interface is available in English, German and Turkish (Settings → Language); it starts in your Windows
language.

| Türkçe | Deutsch |
|---|---|
| ![Turkish](docs/screenshots/themes-tr.webp) | ![German](docs/screenshots/themes-de.webp) |

## How it works

* **Tauri 2 + Rust** backend, plain JavaScript front end (Vite), no framework.
* Personalization uses documented per-user settings: `SystemParametersInfo` for the wallpaper,
  `Windows.System.UserProfile.LockScreen` for the lock screen, the `HKCU` personalization and accent keys followed by a
  `WM_SETTINGCHANGE` broadcast, `SHAppBarMessage` for taskbar auto-hide.
* App window styling uses `DwmSetWindowAttribute` (border color, caption color, text color, corner preference,
  system backdrop). DWM draws these itself; no code runs inside other apps. Turning it off resets every window.
* Now playing comes from `GlobalSystemMediaTransportControlsSessionManager`; volume from `IAudioEndpointVolume`;
  weather from Open-Meteo (no account or key).
* The live wallpaper window is placed behind the desktop icons inside Explorer's desktop window (`Progman`/`WorkerW`,
  both the classic and the Windows 11 24H2 layout). Closing it repaints your normal wallpaper.
* Settings are one JSON file in `%APPDATA%\app.spinnaker.themes\`; the backup of your Windows settings is next to it.

### Build from source

Needs Node.js 20+, Rust (stable) and the Microsoft C++ Build Tools.

```powershell
npm install
npm run app      # development window
npm run bundle   # installer in src-tauri/target/release/bundle/
```

`npm run dev` runs the studio in a browser with demo data. `node scripts/fetch-wallpapers.mjs` downloads the theme
photos listed in `src/photos.json` in all three sizes; `node scripts/credits.mjs` rebuilds CREDITS.md.

### Limits

* The secure sign-in screen is drawn by Windows and cannot be themed; SPINNAKER changes the lock screen *picture*
  and offers its own standby screen instead.
* Organization-managed PCs may block lock screen or personalization changes; SPINNAKER reports which part was refused.
* Mica/acrylic for other apps is experimental: apps that draw their own background ignore it.
* Taskbar accent color needs Windows dark mode.
* Live wallpapers cover the primary monitor; other monitors keep the still picture.

### Not yet

Tiling window management and virtual-workspace switching (as in Seelen UI) are out of scope for 1.0 and may come later.

## Credits and license

Code: MIT — see [LICENSE](LICENSE). Photos: Unsplash photographers under the Unsplash License — see
[CREDITS.md](CREDITS.md). Icons: Lucide (ISC). Fonts: Google Fonts via Fontsource (SIL OFL 1.1).
Reference projects that inspired the feature set: Seelen UI, LunaDock and Notchify; no code from them is used.
