#!/usr/bin/env bash
# Renders the tray icons in src-tauri/icons/tray from the SVG sources in
# design/. Requires resvg (cargo install resvg) and ImageMagick (magick).
#
# The app icons in src-tauri/icons are generated separately:
#   resvg -w 1024 -h 1024 design/app-icon-b.svg app-icon.png
#   cargo tauri icon app-icon.png
set -euo pipefail
cd "$(dirname "$0")/.."

out=src-tauri/icons/tray
mkdir -p "$out/black" "$out/white"

render() { # <svg> <name>
  # Black on transparent. macOS uses it as a template image and recolors it;
  # Windows uses it on a light taskbar.
  resvg -w 44 -h 44 "$1" "$out/black/$2.png"
  # White on transparent, for a dark Windows taskbar.
  magick "$out/black/$2.png" -channel RGB -negate "$out/white/$2.png"
}

render design/icon-b-cursor-ghost.svg on
render design/icon-b-off.svg off
for i in 0 1 2 3 4 5; do
  render "design/frames/icon-b-wave-$i.svg" "wave-$i"
done
