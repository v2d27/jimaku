"""Pastes into a window of its own, as another program would. For tools/session/copy.sh."""
import gi
gi.require_version("Gtk","3.0"); gi.require_version("Gdk","3.0")
from gi.repository import Gtk,Gdk,GLib
w=Gtk.Window(title="paste"); w.add(Gtk.Label(label="x")); w.show_all(); w.present()
def go():
    print("   pasted into a Wayland window (focus %s):"%w.is_active(), repr((Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() or "")[:60])); Gtk.main_quit()
GLib.timeout_add(900,go); Gtk.main()
