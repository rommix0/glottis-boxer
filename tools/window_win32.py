"""The Windows side of check_window.py: a window as a DAW has it, what is in it, and the mouse."""
import ctypes as c
import time
from ctypes import wintypes as w

import numpy as np

P, U32 = c.c_void_p, c.c_uint32
API = b'win32'
# how much the process knows of scaling, and the scale the DAW asks for
CASES = [(-1, 0), (-2, 0), (-3, 0), (-3, 1.0), (-3, 1.5), (-4, 0), (-4, 1.0)]
COMMAND = []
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


def prepare(awareness): user.SetProcessDpiAwarenessContext(awareness)


def create(size):
    # not in the taskbar, nor taking the focus
    return user.CreateWindowExW(0x08000080, 'STATIC', 'check', 0x90000000, 0, 0, *size, None, None, None, None)


def destroy(parent): user.DestroyWindow(parent)


def resize(parent, size): user.SetWindowPos(parent, None, 0, 0, *size, 0x16)


def pump(seconds):
    end, message = time.time() + seconds, w.MSG()
    while time.time() < end:
        while user.PeekMessageW(c.byref(message), None, 0, 0, 1):
            user.TranslateMessage(c.byref(message)), user.DispatchMessageW(c.byref(message))
        time.sleep(0.005)


def picture(parent):
    window = user.GetWindow(parent, 5)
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


def click(parent, x, y):
    window = user.GetWindow(parent, 5)
    # all at once: Windows soon notices that the real pointer is elsewhere
    for message, button in [(0x200, 0), (0x201, 1), (0x202, 0)]:  # move, down, up
        user.SendMessageW(window, message, button, y << 16 | x)
