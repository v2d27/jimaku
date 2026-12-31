#!/usr/bin/env bash
# Installs Jimaku on Ubuntu or macOS for the current user. No root needed.
#   curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash
#   curl -fsSL https://github.com/v2d27/jimaku/releases/latest/download/install.sh | bash -s remove
# Inside a copy of the source code it builds the program instead of downloading it:
#   ./install.sh            build and install
#   ./install.sh remove     uninstall (settings, conversations and models are kept)
# Jimaku runs it too, for an upgrade. The last line is then the place of the program.
set -euo pipefail

releases="${JIMAKU_RELEASES:-https://github.com/v2d27/jimaku/releases/latest/download}"
upgrade="${JIMAKU_UPGRADE:-}"
system="$(uname -s)"
tmp=""
# Ubuntu
bin="$HOME/.local/bin/jimaku"
desktop="$HOME/.local/share/applications/jimaku.desktop"
icon="$HOME/.local/share/icons/hicolor/scalable/apps/jimaku.svg"
uuid="jimaku@local"
extension="$HOME/.local/share/gnome-shell/extensions/$uuid"

fail() { echo "jimaku: $*" >&2; exit 1; }

need() {
  local tool
  for tool in "$@"; do
    command -v "$tool" > /dev/null || fail "\"$tool\" is missing"
  done
}

# Adds the small extension for the left click to the list of enabled ones, or takes it out; the others stay as they are.
set_extension() {
  command -v gnome-shell > /dev/null || return 0
  python3 - "$1" "$uuid" <<'PY'
import ast, subprocess, sys
action, uuid = sys.argv[1:]
key = ["org.gnome.shell", "enabled-extensions"]
text = subprocess.check_output(["gsettings", "get", *key], text=True).strip().removeprefix("@as ")
old = ast.literal_eval(text)
new = [e for e in old if e != uuid] + ([uuid] if action == "on" else [])
if new != old:
    subprocess.check_call(["gsettings", "set", *key, str(new)])
PY
}

# Where Jimaku is on macOS, or where it should go.
mac_app() {
  local folder
  for folder in /Applications "$HOME/Applications"; do
    if [[ -d "$folder/Jimaku.app" && -w "$folder" ]]; then
      echo "$folder/Jimaku.app"
      return
    fi
  done
  if [[ -w /Applications ]]; then echo /Applications/Jimaku.app; else echo "$HOME/Applications/Jimaku.app"; fi
}

is_running() { pgrep -u "$(id -u)" -f "^$1( |\$)" > /dev/null; }

remove() {
  if [[ "$system" == Darwin ]]; then
    local app
    app="$(mac_app)"
    [[ ! -e "$app" ]] || "$app/Contents/MacOS/jimaku" quit > /dev/null 2>&1 || true
    rm -rf "$app"
    echo "Removed. Settings, conversations and models are still in ~/Library/Application Support/jimaku"
    return
  fi
  "$bin" quit > /dev/null 2>&1 || true
  rm -f "$bin" "$desktop" "$icon"
  set_extension off
  rm -rf "$extension"
  echo "Removed. Settings are still in ~/.config/jimaku, conversations in ~/.local/state/jimaku, models in ~/.local/share/jimaku."
}

# download <package>: gets it into $tmp, checks it and unpacks it.
download() {
  local package="$1" sum=(sha256sum)
  [[ "$system" != Darwin ]] || sum=(shasum -a 256)
  need curl tar "${sum[0]}"
  echo "Downloading Jimaku..."
  curl -fsSL --retry 3 -o "$tmp/$package" "$releases/$package" || fail "download failed: $releases/$package"
  curl -fsSL --retry 3 -o "$tmp/SHA256SUMS" "$releases/SHA256SUMS" || fail "download failed: $releases/SHA256SUMS"
  (cd "$tmp" && grep " $package\$" SHA256SUMS > sum && "${sum[@]}" -c sum > /dev/null) || fail "the download is damaged, try again"
  if [[ "$system" == Darwin ]]; then ditto -x -k "$tmp/$package" "$tmp"; else tar -xzf "$tmp/$package" -C "$tmp"; fi
}

# install_mac <Jimaku.app>
install_mac() {
  local app program running=""
  app="$(mac_app)"
  program="$app/Contents/MacOS/jimaku"
  "$1/Contents/MacOS/jimaku" --version > /dev/null || fail "the program does not run here, it needs macOS 14.6 or newer"
  ! is_running "$program" || running=1
  mkdir -p "$(dirname "$app")"
  # The old one only goes away when the new one is there.
  rm -rf "$app.new"
  ditto "$1" "$app.new"
  rm -rf "$app"
  mv "$app.new" "$app"
  finished "$program" "$running" "Open Jimaku from the applications. When it listens for the first time, allow the recording."
}

# install_linux <folder with the source layout> <program>
install_linux() {
  local from="$1" running="" new=""
  "$2" --version > /dev/null || fail "the program does not run here, it needs Ubuntu 24.04 or newer"
  ! is_running "$bin" || running=1
  # A running Jimaku goes on with the old file.
  install -Dm755 "$2" "$bin.new"
  mv "$bin.new" "$bin"
  install -Dm644 "$from/ui/icon.svg" "$icon"
  # The desktop looks for new icons only when this folder has changed. Otherwise it shows a gear until the next login.
  touch "$HOME/.local/share/icons/hicolor"
  install -Dm644 "$from/packaging/jimaku.desktop" "$desktop"
  cmp -s "$from/packaging/gnome-extension/extension.js" "$extension/extension.js" || new=1
  install -Dm644 -t "$extension" "$from/packaging/gnome-extension/extension.js" "$from/packaging/gnome-extension/metadata.json"
  set_extension on
  finished "$bin" "$running" "Open Jimaku from the applications."
  [[ -z "$new" || -n "$upgrade" ]] || echo "Log out and in once, then a left click on the icon at the top of the screen starts and stops the subtitles."
}

# finished <program> <was it running> <what to do now>
finished() {
  if [[ -n "$upgrade" ]]; then
    echo "$1"
    return
  fi
  echo "Installed $("$1" --version). $3"
  [[ -z "$2" ]] || echo "Jimaku is running: quit and open it again for the new version."
}

main() {
  [[ $EUID -ne 0 ]] || fail "run this as your normal user, without sudo"
  if [[ "${1:-}" == remove ]]; then
    remove
    return
  fi
  [[ $# -eq 0 ]] || fail "unknown option \"$1\""
  local cpu
  case "$(uname -m)" in
    x86_64 | amd64) cpu=x64 ;;
    arm64 | aarch64) cpu=arm64 ;;
    *) fail "there is no package for this processor: $(uname -m)" ;;
  esac
  if [[ "$system" == Darwin ]]; then
    # Not "uname": a shell for Intel on an Apple chip says x86_64.
    [[ "$(sysctl -n hw.optional.arm64 2> /dev/null)" == 1 ]] || fail "Jimaku needs a Mac with an Apple chip, not Intel"
    cpu=arm64
  fi
  [[ "$system" != Linux ]] || need install python3 pw-record curl

  # Empty when the script comes from a pipe.
  local self="${BASH_SOURCE[0]:-}" here=""
  [[ ! -f "$self" ]] || here="$(cd "$(dirname "$self")" && pwd)"
  if [[ -n "$here" ]] && grep -qsx 'name = "jimaku"' "$here/Cargo.toml"; then
    cd "$here"
    need cargo c++
    source tools/cmake.sh
    JIMAKU_VERSION="${JIMAKU_VERSION:-$(git describe --tags --always --dirty 2> /dev/null || true)}"
    export JIMAKU_VERSION
    if [[ "$system" == Darwin ]]; then
      tools/package.sh
      install_mac dist/Jimaku.app
      return
    fi
    echo "Building. The first time takes about 10 minutes."
    # Low priority and not all cores, so the computer stays usable.
    nice -n 15 cargo build --release --locked -j "${JOBS:-$((($(nproc) * 2 + 2) / 3))}"
    install_linux "$here" "${CARGO_TARGET_DIR:-target}/release/jimaku"
    return
  fi
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  case "$system" in
    Linux)
      download "Jimaku-Linux-$cpu.tar.gz"
      install_linux "$tmp/jimaku" "$tmp/jimaku/jimaku"
      ;;
    Darwin)
      download "Jimaku-macOS-$cpu.zip"
      install_mac "$tmp/Jimaku.app"
      ;;
    *) fail "this is for Ubuntu and macOS. On Windows, use install.ps1, see https://github.com/v2d27/jimaku" ;;
  esac
}

# Last line: a download that stops half way runs nothing.
main "$@"
