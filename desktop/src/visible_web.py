"""Optional Linux browser adapter. Output visible link centers and article text."""
import json
import signal
import sys

# Bound unresponsive accessibility providers. The caller has a vision fallback.
signal.alarm(2)
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi as api

width, height = map(int, sys.argv[1:])
links, lines = [], []
remaining = 1400
R = api.Role
S = api.StateType


def children(node):
    for index in range(min(200, node.get_child_count())):
        child = node.get_child_at_index(index)
        if child:
            yield child


def shown(node):
    return node.get_state_set().contains(S.SHOWING)


def scan(node, viewport=None, depth=0):
    global remaining
    if remaining <= 0 or depth > 35 or len(links) >= 48:
        return
    remaining -= 1
    role = node.get_role()
    if role == R.DOCUMENT_WEB:
        if viewport is not None or not shown(node):
            return
        box = node.get_extents(api.CoordType.SCREEN)
        viewport = (max(box.x, 0), max(box.y, 0),
                    min(box.x + box.width, width), min(box.y + box.height, height))
    if viewport and role in (R.LINK, R.HEADING, R.PARAGRAPH) and shown(node):
        box = node.get_extents(api.CoordType.SCREEN)
        left, top, right, bottom = viewport
        x, y = box.x + box.width // 2, box.y + box.height // 2
        if (box.width > 0 and box.height > 0 and left <= box.x and top <= box.y
                and box.x + box.width <= right and box.y + box.height <= bottom):
            label = node.get_name() or ""
            if not label and node.get_text_iface():
                label = api.Text.get_text(node, 0, min(450, api.Text.get_character_count(node)))
            label = " ".join(label.split())[:450]
            if role == R.LINK and label and len(label) <= 180:
                links.append([label, x, y])
                return
            if label and len(lines) < 20:
                lines.append(label)
    if role in (R.ENTRY, R.PASSWORD_TEXT, R.TOOL_BAR, R.MENU_BAR, R.PUSH_BUTTON):
        return
    for child in children(node):
        scan(child, viewport, depth + 1)


for app in children(api.get_desktop(0)):
    for window in children(app):
        if window.get_state_set().contains(S.ACTIVE) and shown(window):
            scan(window)
            if lines or links:
                print(json.dumps({"links": links, "lines": lines}))
                sys.exit()
