# A text box that writes what it holds to a file on every change: the target of the typing measurements.
import sys
import gi

gi.require_version("Gtk", sys.argv[2])
from gi.repository import Gtk

out = sys.argv[1]
view = Gtk.TextView()
buf = view.get_buffer()


def changed(_):
    start, end = buf.get_start_iter(), buf.get_end_iter()
    with open(out, "w") as f:
        f.write(buf.get_text(start, end, False))


buf.connect("changed", changed)
win = Gtk.Window(title=sys.argv[3] if len(sys.argv) > 3 else "type-target")
win.set_default_size(600, 300)
if sys.argv[2] == "3.0":
    win.move(100, 100)
    win.add(view)
    win.connect("destroy", Gtk.main_quit)
    win.show_all()
    Gtk.main()
else:
    win.set_child(view)
    win.connect("close-request", lambda *_: sys.exit(0))
    win.present()
    loop = __import__("gi.repository.GLib", fromlist=["GLib"]).MainLoop()
    loop.run()
