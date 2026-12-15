# Keeps asking a program's accessibility tree for its elements, like a screen reader or the screen tool does while it types.
import sys
import time
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

Atspi.init()


def walk(node, depth=0):
    n = 1
    if depth > 8:
        return n
    for i in range(min(node.get_child_count(), 60)):
        try:
            n += walk(node.get_child_at_index(i), depth + 1)
        except Exception:
            pass
    return n


while True:
    desk = Atspi.get_desktop(0)
    for i in range(desk.get_child_count()):
        app = desk.get_child_at_index(i)
        if app is not None and sys.argv[1] in (app.get_name() or ""):
            walk(app)
    time.sleep(0.05)
