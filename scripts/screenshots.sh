#!/usr/bin/env bash
# README screenshots from the browser demo (npm run dev must be running on 5174).
set -euo pipefail
OUT="${1:-docs/screenshots}"
EDGE="${EDGE:-/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe}"
mkdir -p "$OUT"
OUT_ABS="$(cd "$OUT" && pwd -W 2>/dev/null || pwd)"
shot() { # name query
  "$EDGE" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --window-size=1500,940 --virtual-time-budget=9000 --user-data-dir="${TMPDIR:-/tmp}/sp-shot-$1-$$" \
    --screenshot="$OUT_ABS/$1.png" "http://127.0.0.1:5174/?$2" >/dev/null 2>&1
  echo "saved $OUT/$1.png"
}
shot themes "page=themes&pick=glass"
shot cyberpunk "page=themes&pick=cyberpunk"
shot synthwave "page=themes&pick=synthwave"
shot brutal "page=themes&pick=brutal"
shot hud "page=themes&pick=hud"
shot wallpaper "page=wallpaper&pick=aurora"
shot editor "page=editor&pick=y2k"
shot desktop "page=desktop"
shot themes-tr "page=themes&pick=sakura&lang=tr"
shot themes-de "page=themes&pick=artdeco&lang=de"
shot live "page=themes&pick=live-aurora"
shot live-wallpaper "page=wallpaper&pick=live-rain"
