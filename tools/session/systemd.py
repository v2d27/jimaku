"""Stands in for systemd in tools/test-session.sh: GNOME asks it to start helpers for X11, and gets a yes for nothing."""
from gi.repository import Gio, GLib

ROOT = "/org/freedesktop/systemd1"
XML = """<node><interface name="org.freedesktop.systemd1.Manager">
<method name="StartUnit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="o" direction="out"/></method>
<method name="StopUnit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="o" direction="out"/></method>
<signal name="JobRemoved"><arg type="u"/><arg type="o"/><arg type="s"/><arg type="s"/></signal>
<method name="GetUnit"><arg type="s" direction="in"/><arg type="o" direction="out"/></method>
</interface><interface name="org.freedesktop.systemd1.Unit">
<property name="ActiveState" type="s" access="read"/>
</interface></node>"""


def call(bus, sender, path, interface, method, values, invocation):
    answer = "/unit/any" if method == "GetUnit" else "/job/1"
    invocation.return_value(GLib.Variant("(o)", (ROOT + answer,)))
    if method != "GetUnit":
        done = GLib.Variant("(uoss)", (1, ROOT + answer, values.unpack()[0], "done"))
        GLib.timeout_add(50, lambda: bus.emit_signal(None, ROOT, interface, "JobRemoved", done) and False)


def ready(bus, name):
    manager, unit = Gio.DBusNodeInfo.new_for_xml(XML).interfaces
    bus.register_object(ROOT, manager, call, None, None)
    bus.register_object(ROOT + "/unit/any", unit, None, lambda *a: GLib.Variant("s", "active"), None)


Gio.bus_own_name(Gio.BusType.SESSION, "org.freedesktop.systemd1", Gio.BusNameOwnerFlags.NONE, ready, None, None)
GLib.MainLoop().run()
