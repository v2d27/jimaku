#!/usr/bin/env bash
# Builds Jimaku for this computer and packs it into dist/: on Ubuntu, macOS or Windows (Git Bash).
set -euo pipefail
cd "$(dirname "$0")/.."
export JIMAKU_VERSION="${JIMAKU_VERSION:-$(git describe --tags --always --dirty)}"
export MACOSX_DEPLOYMENT_TARGET=14.6
cargo build --release --locked
rm -rf dist
mkdir dist
# On Windows, "uname" may tell the processor of Git instead of the one of the computer.
case "$(rustc -vV | sed -n 's/^host: //p')" in
  x86_64-*) cpu=x64 ;;
  aarch64-*) cpu=arm64 ;;
  *) echo "unknown processor" >&2; exit 1 ;;
esac
python="$(command -v python3 || command -v python)"
"$python" tools/licenses.py > dist/THIRD-PARTY.txt
case "$(uname -s)" in
  Linux)
    # The same places as in the source code, so that install.sh can use both.
    files=(ui/icon.svg packaging/jimaku.desktop packaging/gnome-extension/extension.js packaging/gnome-extension/metadata.json)
    for f in "${files[@]}"; do install -Dm644 "$f" "dist/jimaku/$f"; done
    install -m755 target/release/jimaku dist/jimaku/jimaku
    install -m644 LICENSE dist/THIRD-PARTY.txt dist/jimaku/
    tar -C dist --owner=0 --group=0 --numeric-owner -czf "dist/Jimaku-Linux-$cpu.tar.gz" jimaku
    ;;
  Darwin)
    app=dist/Jimaku.app
    mkdir -p $app/Contents/{MacOS,Resources}
    cp target/release/jimaku $app/Contents/MacOS/
    cp packaging/macos/jimaku.icns LICENSE dist/THIRD-PARTY.txt $app/Contents/Resources/
    # Apple wants numbers and dots.
    number="$(tr -c '0-9\n' . <<< "$JIMAKU_VERSION")"
    [[ "$number" =~ ^[0-9]+(\.[0-9]+)*$ ]] || number=0
    sed "s/VERSION/$number/" packaging/macos/Info.plist > $app/Contents/Info.plist
    # Without a certificate: enough for the system to remember the permissions of this very program.
    codesign --force --sign - $app
    ditto -c -k --keepParent $app "dist/Jimaku-macOS-$cpu.zip"
    ;;
  *)
    mkdir -p dist/Jimaku
    cp target/release/jimaku.exe LICENSE dist/THIRD-PARTY.txt dist/Jimaku/
    # The translation engine needs this file of Microsoft for its threads, and not every computer has it.
    # The folder is called OpenMP for x64 and OPENMP for arm64.
    redist="$(ls -d "/c/Program Files/Microsoft Visual Studio"/*/*/VC/Redist/MSVC/*/"$cpu"/Microsoft.VC*.O*MP/vcomp140.dll | tail -1)"
    cp "$redist" dist/Jimaku/
    (cd dist && 7z a -bso0 "Jimaku-Windows-$cpu.zip" Jimaku)
    ;;
esac
ls -l dist
