# Part of tools/test-session.sh: starts the desktop, then runs the test script.
gsettings set org.gnome.shell welcome-dialog-last-shown-version 99
gsettings set org.gnome.shell enabled-extensions "['jimaku@local']"
gsettings set org.gnome.desktop.interface enable-animations false
gsettings set org.gnome.desktop.interface color-scheme "$SCHEME"
if [[ -n "$WALLPAPER" ]]; then
  gsettings set org.gnome.desktop.background picture-uri "file://$WALLPAPER"
  gsettings set org.gnome.desktop.background picture-uri-dark "file://$WALLPAPER"
fi
/usr/bin/python3 "$tools/systemd.py" &
helper=$!
sleep .5
# Unsafe mode allows pictures of the screen.
gnome-shell --unsafe-mode --headless --wayland --wayland-display wl-test --virtual-monitor 1600x900 > "$HOME/shell.log" 2>&1 &
shell=$!
for _ in $(seq 80); do [[ -S $XDG_RUNTIME_DIR/wl-test ]] && grep -q 'public X11 display' "$HOME/shell.log" && break; sleep .25; done
sleep 2
DISPLAY="$(grep -oP 'public X11 display \K:[0-9]+' "$HOME/shell.log" | head -1)"
XAUTHORITY="$(ls "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth.* 2> /dev/null | head -1)"
export DISPLAY XAUTHORITY WAYLAND_DISPLAY=wl-test
# Also for helpers that the desktop starts by itself, such as the one that films.
dbus-update-activation-environment DISPLAY XAUTHORITY WAYLAND_DISPLAY

ask() { gdbus call --session --dest "org.gnome.Shell$1" --object-path "/org/gnome/Shell$2" --method "org.gnome.Shell$3" "${@:4}"; }
# The desktop starts with the overview, which would hide the windows.
ask "" "" .Eval "Main.overview.hide()" > /dev/null
grab() { ask .Screenshot /Screenshot .Screenshot.Screenshot false false "$out/$1.png" > /dev/null; }
click() { python3 "$tools/x11.py" click "$@"; }
right() { python3 "$tools/x11.py" right "$@"; }
ctrl() { python3 "$tools/x11.py" ctrl "$@"; }
drag() { python3 "$tools/x11.py" drag "$@"; }
# The bar belongs to the desktop itself, so it needs a mouse of the desktop.
top() {
  local button=1; [[ $1 == left ]] || button=3
  ask "" "" .Eval "
    const {Clutter, GLib} = imports.gi;
    global.testMouse ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    const m = global.testMouse, now = () => GLib.get_monotonic_time();
    m.notify_absolute_motion(now(), $2, $3);
    GLib.timeout_add(0, 200, () => { m.notify_button(now(), $button, 1); GLib.timeout_add(0, 60, () => { m.notify_button(now(), $button, 0); return false; }); return false; });" > /dev/null
  sleep 1
}
memory() { awk '/^Pss:/ { printf "%d", $2 / 1024 }' "/proc/$1/smaps_rollup"; }
cpu() { cat "/proc/$1/task/"*/schedstat | awk '{ s += $1 } END { printf "%d", s / 1000000 }'; }

source "$1" >&3 2>&3
"$b" quit 2> /dev/null
sleep .5
cat "$HOME/shell.log"
kill "$shell" "$helper"
