#!/usr/bin/env bash
# Runs a test script against a real Jimaku in a GNOME session of its own, without a visible window.
# Your desktop and settings are not touched: HOME is a temporary folder. Nothing is recorded or played: the sound comes
# from the file in JIMAKU_WAV (16 kHz, one channel, 16 bit), at the speed of real time, then silence.
#   JIMAKU_WAV=speech.wav tools/test-session.sh tools/session/example.sh [program]
# The test script can use:
#   $b                 the program
#   grab NAME          picture of the whole screen, target/session/NAME.png
#   click X Y          press the left button there        drag X Y X2 Y2     move something
#   top left|right X Y  press a button in the bar at the top
#   right X Y          press the right button             ctrl KEY           Ctrl and a letter
#   memory PID         memory in MB                      cpu PID            processor time so far, in milliseconds
# Also: CONFIG (settings file), STATE (folder with "update" and "transcripts" from earlier), WALLPAPER (picture), SCHEME (prefer-dark), OUT (folder for pictures).
# Needs: gnome-shell Xwayland python3, and the models in ~/.local/share/jimaku (or MODELS).
set -euo pipefail
cd "$(dirname "$0")/.."
script="$(realpath "$1")"
program="$(realpath "${2:-target/release/jimaku}")"
models="$(realpath "${MODELS:-${XDG_DATA_HOME:-$HOME/.local/share}/jimaku}")"
wav="$(realpath "${JIMAKU_WAV:?names the sound file}")"
out="${OUT:-$PWD/target/session}"
mkdir -p "$out"
tmp="$(mktemp -d)"
finish() {
  for m in doc gvfs; do fusermount3 -uz "$tmp/run/$m" 2> /dev/null || true; done
  # Helpers of the desktop may still write something for a moment.
  rm -rf "$tmp" 2> /dev/null || { sleep 2; rm -rf "$tmp"; } || true
}
trap finish EXIT
mkdir -p "$tmp/home/.local/share" "$tmp/home/.config/jimaku"
mkdir -m700 "$tmp/run"
install -Dm644 packaging/jimaku.desktop "$tmp/home/.local/share/applications/jimaku.desktop"
install -Dm644 ui/icon.svg "$tmp/home/.local/share/icons/hicolor/scalable/apps/jimaku.svg"
ln -s "$models" "$tmp/home/.local/share/jimaku"
mkdir -p "$tmp/home/.local/share/gnome-shell/extensions"
cp -r packaging/gnome-extension "$tmp/home/.local/share/gnome-shell/extensions/jimaku@local"
# A new look at GitHub is not needed for a test.
mkdir -p "$tmp/home/.local/state/jimaku"
echo "$(date +%s) $("$program" --version | grep -oE '[0-9]{8}-[0-9]{4}' || true)" > "$tmp/home/.local/state/jimaku/update"
[[ -z "${STATE:-}" ]] || cp -r "$STATE/." "$tmp/home/.local/state/jimaku/"
[[ -z "${CONFIG:-}" ]] || cp "$CONFIG" "$tmp/home/.config/jimaku/config.toml"
timeout "${SECONDS_MAX:-110}" env -i PATH=/usr/bin:/bin LANG="${TEST_LANG:-en_US.UTF-8}" USER="$USER" HOME="$tmp/home" \
  XDG_RUNTIME_DIR="$tmp/run" XDG_CURRENT_DESKTOP=ubuntu:GNOME GNOME_SHELL_SESSION_MODE=ubuntu XDG_SESSION_TYPE=wayland \
  JIMAKU_WAV="$wav" JIMAKU_LOG=1 PAGE="${PAGE:-}" LIVE="${LIVE:-}" MINUTES="${MINUTES:-}" JIMAKU_SPEED="${JIMAKU_SPEED:-1}" ${JIMAKU_LOOP:+JIMAKU_LOOP=1} WALLPAPER="${WALLPAPER:-}" SCHEME="${SCHEME:-default}" b="$program" out="$out" tools="$PWD/tools/session" \
  dbus-run-session -- bash "$PWD/tools/session/inside.sh" "$script" 3>&1 > "$out/desktop.log" 2>&1
