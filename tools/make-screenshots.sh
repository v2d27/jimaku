#!/usr/bin/env bash
# Takes the pictures of the README again (docs/images/*.png) from the real program, in a desktop of its own.
# Nothing of your computer is in them. Needs both translations, Pillow, and a sound file with two sentences:
#   JIMAKU_WAV=speech.wav tools/make-screenshots.sh
# Build with JIMAKU_VERSION before, so that the pictures show a version like the one of a release.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
python3 tools/session/wallpaper.py "$tmp/wallpaper.png"
# Made-up conversations from earlier.
mkdir -p "$tmp/state/transcripts"
earlier() { printf 'jimaku 1\t%s\t%s\n' "$1" "$2"; for ((i = 0; i < $3; i++)); do printf '%d\t%d\t%d\tVí dụ\tExample\n' $i $((i * 4000)) $((i * 4000 + 3000)); done; }
earlier "2026-12-28 20:15" english 212 > "$tmp/state/transcripts/2026-12-28 20.15 001.txt"
earlier "2026-12-29 09:02" japanese 486 > "$tmp/state/transcripts/2026-12-29 09.02 001.txt"
earlier "2026-12-30 14:30" korean 97 > "$tmp/state/transcripts/2026-12-30 14.30 001.txt"
for theme in dark light; do
  printf 'quality = "best"\nlanguage = "en"\ntheme = "%s"\n' "$theme" > "$tmp/$theme.toml"
  scheme=default
  [[ $theme == light ]] || scheme=prefer-dark
  STATE="$tmp/state" CONFIG="$tmp/$theme.toml" SCHEME=$scheme WALLPAPER="$tmp/wallpaper.png" OUT="$tmp/$theme" \
    tools/test-session.sh tools/session/pictures.sh &
done
wait
python3 - "$tmp" docs/images <<'PY'
import pathlib, sys
from PIL import Image
tmp, out = map(pathlib.Path, sys.argv[1:])
def save(picture, name):
    picture.convert("RGB").save(out / f"{name}.png", optimize=True)
save(Image.open(tmp / "dark" / "desktop.png"), "desktop")
for theme in "dark", "light":
    for page in "subtitles", "translation", "transcript", "settings", "about":
        save(Image.open(tmp / theme / f"{page}.png").crop((362, 88, 1302, 786)), f"{page}-{theme}")
    # With the example below the window.
    save(Image.open(tmp / theme / "appearance.png"), f"appearance-{theme}")
PY
