"""Open the built CLAP's window as DAWs do, at several scales, and check that its contents fill it at any size, that a
click lands where it should and that its size is saved. Windows only.

usage: python tools/check_window.py [folder for pictures]     (needs NumPy and Pillow)
"""
import ctypes as c
import subprocess
import sys
import time
from ctypes import wintypes as w
from pathlib import Path

import numpy as np
from PIL import Image

from check_plugin import ASK, BOOL, CALL, DIST, F64, GET, P, STR, U32, Descriptor, Entry, Factory, Host, Plugin, struct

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
user, gdi = c.WinDLL('user32'), c.WinDLL('gdi32')
for name in ('CreateWindowExW', 'GetDC', 'GetWindow'):
    getattr(user, name).restype = P
user.CreateWindowExW.argtypes = [U32, w.LPCWSTR, w.LPCWSTR, U32] + [c.c_int] * 4 + [P] * 4
user.GetWindow.argtypes, user.GetDC.argtypes, user.DestroyWindow.argtypes = [P, U32], [P], [P]
user.GetClientRect.argtypes, user.PrintWindow.argtypes = [P, P], [P, P, U32]
user.SetProcessDpiAwarenessContext.argtypes, user.SendMessageW.argtypes = [P], [P, U32, P, P]
user.SetWindowPos.argtypes = [P, P] + [c.c_int] * 4 + [U32]
gdi.CreateCompatibleDC.restype, gdi.CreateCompatibleBitmap.restype = P, P
gdi.CreateCompatibleDC.argtypes, gdi.CreateCompatibleBitmap.argtypes = [P], [P, c.c_int, c.c_int]
gdi.SelectObject.argtypes, gdi.GetDIBits.argtypes = [P, P], [P, P, U32, U32, P, P, U32]


def pump(seconds):
    end, message = time.time() + seconds, w.MSG()
    while time.time() < end:
        while user.PeekMessageW(c.byref(message), None, 0, 0, 1):
            user.TranslateMessage(c.byref(message)), user.DispatchMessageW(c.byref(message))
        time.sleep(0.005)


def picture(window):
    box = w.RECT()
    user.GetClientRect(window, c.byref(box))
    screen = user.GetDC(None)
    dc, bitmap = gdi.CreateCompatibleDC(screen), gdi.CreateCompatibleBitmap(screen, box.right, box.bottom)
    gdi.SelectObject(dc, bitmap)
    user.PrintWindow(window, dc, 3)  # the client area, with what the graphics card drew
    header = (U32 * 10)(40, box.right, c.c_uint32(-box.bottom).value, 1 | 32 << 16)
    pixels = np.zeros((box.bottom, box.right, 4), np.uint8)
    gdi.GetDIBits(dc, bitmap, 0, box.bottom, pixels.ctypes.data, header, 0)
    return pixels[:, :, 2::-1]


def click(window, x, y):
    # all at once: Windows soon notices that the real pointer is elsewhere
    for message, button in [(0x200, 0), (0x201, 1), (0x202, 0)]:  # move, down, up
        user.SendMessageW(window, message, button, y << 16 | x)


def filled(image):
    """How far down and across there is something drawn."""
    drawn = np.abs(image.astype(int) - image[-3, -3]).max(2) > 3
    ends = [np.flatnonzero(drawn.any(axis)) for axis in (1, 0)]
    return [len(end) and (end[-1] + 1) / size for end, size in zip(ends, image.shape)]


class Daw:
    """A plugin of its own, in a DAW that asks for this scale (0 for one that doesn't)."""
    def __init__(self, factory, scale):
        self.scale, self.asked = scale, []
        about = c.cast(factory.contents.describe(factory, 0), c.POINTER(Descriptor)).contents
        self.gui_host = HostGui(CALL(lambda _: None), HostGui._fields_[1][1](self.resize), ASK(lambda _: True),
                                ASK(lambda _: True), HostGui._fields_[4][1](lambda *_: None))
        extension = GET(lambda _, name: c.addressof(self.gui_host) if name == b'clap.gui' else None)
        self.host = Host((1, 2, 0), None, b'check', b'', b'', b'1', extension, *(CALL(lambda _: None),) * 3)
        self.p = p = c.cast(factory.contents.create(factory, c.addressof(self.host), about.id), c.POINTER(Plugin))
        assert p.contents.init(p)
        self.gui = c.cast(p.contents.extension(p, b'clap.gui'), c.POINTER(Gui)).contents
        self.state = c.cast(p.contents.extension(p, b'clap.state'), c.POINTER(State)).contents

    def resize(self, _, width, height):
        self.asked.append((width, height))
        return True

    def open(self):
        gui, p = self.gui, self.p
        assert gui.create(p, b'win32', False)
        if self.scale:
            gui.set_scale(p, self.scale)
        size = self.size()
        # not in the taskbar, nor taking the focus
        self.parent = user.CreateWindowExW(0x08000080, 'STATIC', 'check', 0x90000000, 0, 0, *size, None, None, None, None)
        assert gui.set_parent(p, c.byref(Window(b'win32', self.parent)))
        gui.show(p)
        gui.set_size(p, *size)  # a DAW holds the window to the size it was told
        self.asked.clear()
        pump(1)
        return size

    def close(self):
        self.gui.destroy(self.p), user.DestroyWindow(self.parent)

    def size(self):
        width, height = U32(), U32()
        assert self.gui.get_size(self.p, c.byref(width), c.byref(height))
        return width.value, height.value

    def drag(self, size):
        user.SetWindowPos(self.parent, None, 0, 0, *size, 0x16)
        self.gui.set_size(self.p, *size)

    def picture(self): return picture(user.GetWindow(self.parent, 5))

    def click(self, x, y):
        width, height = self.size()
        click(user.GetWindow(self.parent, 5), int(width * x), int(height * y))
        pump(0.4)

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


def check(awareness, scale, folder):
    """In a process that knows about scaling this much."""
    user.SetProcessDpiAwarenessContext(awareness)
    library = c.CDLL(str(DIST / 'Glottis Boxer.clap'))
    entry = Entry.in_dll(library, 'clap_entry')
    assert entry.init(str(DIST).encode())
    factory = c.cast(entry.factory(b'clap.plugin-factory'), c.POINTER(Factory))
    bad = []

    def look(name, daw, size):
        image = daw.picture()
        if folder:
            Image.fromarray(image).save(Path(folder) / ('%s_%s_%s.png' % (awareness, scale, name)))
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
            pump(0.02)
        pump(0.3)
        look(name, daw, end)
    daw.drag((round(first[0] * 0.8), round(first[1] * 0.8)))
    pump(0.3)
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
    pump(0.3)
    look('reopened', again, left)
    again.close()
    print('awareness %d, scale %.1f: %s' % (awareness, scale, '; '.join(bad) or 'ok'), flush=True)
    sys.exit(bool(bad))


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else ''
    # how much a process knows of scaling is set once, so each case is one of its own
    cases = [subprocess.Popen([sys.executable, __file__, str(awareness), str(scale), folder])
             for awareness, scale in [(-1, 0), (-2, 0), (-3, 0), (-3, 1.0), (-3, 1.5), (-4, 0), (-4, 1.0)]]
    sys.exit(any([case.wait() for case in cases]))


if __name__ == '__main__':
    check(int(sys.argv[1]), float(sys.argv[2]), sys.argv[3]) if len(sys.argv) == 4 else main()
