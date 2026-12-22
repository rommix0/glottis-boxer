"""Open the built CLAP's window as DAWs do, at several scales, and check that its contents fill it at any size, that a
click lands where it should and that its size is saved.

usage: python tools/check_window.py [folder for pictures]     (needs NumPy and Pillow, and on Linux Xvfb)
"""
import ctypes as c
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

from check_plugin import ASK, BOOL, CALL, CLAP, F64, GET, P, STR, U32, Descriptor, Entry, Factory, Host, Plugin, struct

if sys.platform == 'win32':
    import window_win32 as system
else:
    import window_x11 as system

SIZE_OF = c.CFUNCTYPE(BOOL, P, c.POINTER(U32), c.POINTER(U32))
Gui = struct('Gui', ('supports', P), ('preferred', P), ('create', c.CFUNCTYPE(BOOL, P, STR, BOOL)), ('destroy', CALL),
             ('set_scale', c.CFUNCTYPE(BOOL, P, F64)), ('get_size', SIZE_OF), ('can_resize', ASK), ('hints', P),
             ('adjust', P), ('set_size', c.CFUNCTYPE(BOOL, P, U32, U32)), ('set_parent', c.CFUNCTYPE(BOOL, P, P)),
             ('transient', P), ('title', P), ('show', ASK), ('hide', ASK))
HostGui = struct('HostGui', ('hints', CALL), ('resize', c.CFUNCTYPE(BOOL, P, U32, U32)), ('show', ASK), ('hide', ASK),
                 ('closed', c.CFUNCTYPE(None, P, BOOL)))
Stream = struct('Stream', ('ctx', P), ('move', c.CFUNCTYPE(c.c_int64, P, P, c.c_uint64)))
State = struct('State', ('save', c.CFUNCTYPE(BOOL, P, P)), ('load', c.CFUNCTYPE(BOOL, P, P)))
Window = struct('Window', ('api', STR), ('handle', P))


def filled(image):
    """How far down and across there is something drawn."""
    drawn = np.abs(image.astype(int) - image[-3, -3]).max(2) > 3
    ends = [np.flatnonzero(drawn.any(axis)) for axis in (1, 0)]
    return [len(end) and (end[-1] + 1) / size for end, size in zip(ends, image.shape)]


class Daw:
    """A plugin of its own, in a DAW that asks for this scale (0 for one that doesn't)."""
    def __init__(self, factory, scale):
        self.scale, self.asked, self.is_called = scale, [], False
        about = c.cast(factory.contents.describe(factory, 0), c.POINTER(Descriptor)).contents
        self.gui_host = HostGui(CALL(lambda _: None), HostGui._fields_[1][1](self.resize), ASK(lambda _: True),
                                ASK(lambda _: True), HostGui._fields_[4][1](lambda *_: None))
        extension = GET(lambda _, name: c.addressof(self.gui_host) if name == b'clap.gui' else None)
        self.host = Host((1, 2, 0), None, b'check', b'', b'', b'1', extension, *(CALL(lambda _: None),) * 2,
                         CALL(self.call))
        self.p = p = c.cast(factory.contents.create(factory, c.addressof(self.host), about.id), c.POINTER(Plugin))
        assert p.contents.init(p)
        self.gui = c.cast(p.contents.extension(p, b'clap.gui'), c.POINTER(Gui)).contents
        self.state = c.cast(p.contents.extension(p, b'clap.state'), c.POINTER(State)).contents

    def resize(self, _, width, height):
        self.asked.append((width, height))
        return True

    def call(self, _): self.is_called = True

    def wait(self, seconds):
        # on Linux the plugin's window has a thread of its own, and asks to be called on this one
        end = time.time() + seconds
        while time.time() < end:
            system.pump(0.02)
            if self.is_called:
                self.is_called = False
                self.p.contents.main_thread(self.p)

    def open(self):
        gui, p = self.gui, self.p
        assert gui.create(p, system.API, False)
        if self.scale:
            gui.set_scale(p, self.scale)
        size = self.size()
        self.parent = system.create(size)
        assert gui.set_parent(p, c.byref(Window(system.API, self.parent)))
        self.asked.clear()  # before it is shown: from there on it may ask at any time
        gui.show(p)
        gui.set_size(p, *size)  # a DAW holds the window to the size it was told
        self.wait(1)
        return size

    def close(self):
        self.gui.destroy(self.p), system.destroy(self.parent)

    def size(self):
        width, height = U32(), U32()
        assert self.gui.get_size(self.p, c.byref(width), c.byref(height))
        return width.value, height.value

    def drag(self, size):
        system.resize(self.parent, size)
        self.gui.set_size(self.p, *size)

    def picture(self): return system.picture(self.parent)

    def click(self, x, y):
        width, height = self.size()
        system.click(self.parent, int(width * x), int(height * y))
        self.wait(0.4)

    def save(self):
        data = bytearray()

        def write(_, buffer, size):
            data.extend(c.string_at(buffer, size))
            return size
        assert self.state.save(self.p, c.byref(Stream(None, Stream._fields_[1][1](write))))
        return bytes(data)

    def load(self, data):
        rest = [data]

        def read(_, buffer, size):
            part, rest[0] = rest[0][:size], rest[0][size:]
            c.memmove(buffer, part, len(part))
            return len(part)
        assert self.state.load(self.p, c.byref(Stream(None, Stream._fields_[1][1](read))))


def check(display, scale, folder):
    """In a process of its own, with the display's scaling as the system's CASES have it."""
    system.prepare(display)
    library = c.CDLL(str(CLAP))
    entry = Entry.in_dll(library, 'clap_entry')
    assert entry.init(str(CLAP).encode())
    factory = c.cast(entry.factory(b'clap.plugin-factory'), c.POINTER(Factory))
    bad = []

    def look(name, daw, size):
        image = daw.picture()
        if folder:
            Image.fromarray(image).save(Path(folder) / ('%s_%s_%s.png' % (display, scale, name)))
        down, across = filled(image)
        good = min(down, across) > 0.95 and image.shape[1::-1] == daw.size() == size and not daw.asked
        if not good:
            bad.append('%s: %s of %s, filled %.2f down and %.2f across, asked for %s' % (
                name, image.shape[1::-1], size, down, across, daw.asked))
        return image

    daw = Daw(factory, scale)
    assert daw.gui.can_resize(daw.p)
    for opening in ('first', 'second'):
        first = daw.open()
        before = look(opening, daw, first)
        # the button for the colours opens a menu under it
        daw.click(1198 / 1240, 30 / 680)
        after = daw.picture()
        height, width = after.shape[:2]
        menu = np.s_[height // 5:height // 2, -width // 6:]
        if np.abs(after[menu].astype(int) - before[menu]).max(2).mean() < 10:
            bad.append('%s: the click missed' % opening)
        daw.click(0.4, 0.02)
        if opening == 'first':
            daw.close()
    for name, x, y in [('small', 0.6, 0.6), ('wide', 1.3, 0.8), ('tall', 0.7, 1.2), ('large', 1.4, 1.4)]:
        # there in steps, as by hand
        start, end = daw.size(), (round(first[0] * x), round(first[1] * y))
        for part in np.linspace(0, 1, 12):
            daw.drag(tuple(round(a + (b - a) * part) for a, b in zip(start, end)))
            daw.wait(0.02)
        daw.wait(0.3)
        look(name, daw, end)
    daw.drag((round(first[0] * 0.8), round(first[1] * 0.8)))
    daw.wait(0.3)
    left = daw.size()
    project = daw.save()
    daw.close()
    again = Daw(factory, scale)
    again.load(project)
    again.open()
    if again.asked != [left]:
        bad.append('reopened: asked for %s, not %s' % (again.asked, left))
    again.drag(left)
    again.asked.clear()
    again.wait(0.3)
    look('reopened', again, left)
    again.close()
    print('display %d, scale %.1f: %s' % (display, scale, '; '.join(bad) or 'ok'), flush=True)
    sys.exit(bool(bad))


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else ''
    # what a process knows of scaling is set once, so each case is one of its own
    cases = [subprocess.Popen([*system.COMMAND, sys.executable, __file__, str(display), str(scale), folder])
             for display, scale in system.CASES]
    sys.exit(any([case.wait() for case in cases]))


if __name__ == '__main__':
    check(int(sys.argv[1]), float(sys.argv[2]), sys.argv[3]) if len(sys.argv) == 4 else main()
