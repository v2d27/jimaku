"""Films the screen of tools/test-session.sh: film.py FILE SECONDS. The desktop stops filming when this ends."""
import sys
import time

from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)
name, path = "org.gnome.Shell.Screencast", "/org/gnome/Shell/Screencast"
options = {
    "framerate": GLib.Variant("i", 60),
    "draw-cursor": GLib.Variant("b", False),
    "pipeline": GLib.Variant("s", "videoconvert ! queue ! vp8enc cpu-used=8 threads=6 deadline=1 min_quantizer=4 max_quantizer=20 ! webmmux"),
}
done = bus.call_sync(name, path, name, "Screencast", GLib.Variant("(sa{sv})", (sys.argv[1], options)), None, 0, 20000, None)
print("filming", done.unpack())
time.sleep(float(sys.argv[2]))
bus.call_sync(name, path, name, "StopScreencast", None, None, 0, 20000, None)
