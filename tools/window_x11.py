"""The Linux side of check_window.py: a window as a DAW has it, what is in it, and the mouse, on a display of its own."""
import ctypes as c
import time

import numpy as np
from PIL import ImageGrab

P, U32, INT, XID = c.c_void_p, c.c_uint32, c.c_int, c.c_ulong
API = b'x11'
# the desktop's dots per inch, and the scale the DAW asks for
CASES = [(96, 0), (144, 0), (192, 0), (96, 1.5), (144, 1.0)]
COMMAND = ['xvfb-run', '-a', '-s', '-screen 0 3600x2200x24']
RESOURCE_MANAGER, STRING = 23, 31
x, xtest = c.CDLL('libX11.so.6'), c.CDLL('libXtst.so.6')
x.XOpenDisplay.restype, x.XOpenDisplay.argtypes = P, [c.c_char_p]
x.XDefaultRootWindow.restype, x.XDefaultRootWindow.argtypes = XID, [P]
x.XCreateSimpleWindow.restype = XID
x.XCreateSimpleWindow.argtypes = [P, XID, INT, INT, U32, U32, U32, XID, XID]
x.XChangeProperty.argtypes = [P, XID, XID, XID, INT, INT, c.c_char_p, INT]
x.XResizeWindow.argtypes = [P, XID, U32, U32]
x.XMapWindow.argtypes = x.XDestroyWindow.argtypes = [P, XID]
x.XSync.argtypes = [P, INT]
x.XGetGeometry.argtypes = [P, XID] + [P] * 7
x.XQueryTree.argtypes = [P, XID, P, P, P, P]
xtest.XTestFakeMotionEvent.argtypes = [P, INT, INT, INT, XID]
xtest.XTestFakeButtonEvent.argtypes = [P, U32, INT, XID]
display = x.XOpenDisplay(None)
assert display, 'no display'
root = x.XDefaultRootWindow(display)


def prepare(dpi):
    text = b'Xft.dpi:\t%d\n' % dpi
    x.XChangeProperty(display, root, RESOURCE_MANAGER, STRING, 8, 0, text, len(text))
    x.XSync(display, 0)


def create(size):
    parent = x.XCreateSimpleWindow(display, root, 0, 0, *size, 0, 0, 0)
    x.XMapWindow(display, parent), x.XSync(display, 0)
    return parent


def destroy(parent): x.XDestroyWindow(display, parent), x.XSync(display, 0)


def resize(parent, size): x.XResizeWindow(display, parent, *size), x.XSync(display, 0)


def pump(seconds): time.sleep(seconds)  # the plugin's window has a thread of its own


def picture(parent):
    """What is on the screen where the plugin's window, the parent's only child, is."""
    a, b, children, count = XID(), XID(), c.POINTER(XID)(), U32()
    x.XQueryTree(display, parent, c.byref(a), c.byref(b), c.byref(children), c.byref(count))
    assert count.value == 1, count.value
    left, top, width, height, border, depth = INT(), INT(), U32(), U32(), U32(), U32()
    x.XGetGeometry(display, children[0], c.byref(a), *map(c.byref, (left, top, width, height, border, depth)))
    assert (left.value, top.value) == (0, 0)
    return np.asarray(ImageGrab.grab((0, 0, width.value, height.value), xdisplay='').convert('RGB'))


def click(_, across, down):
    xtest.XTestFakeMotionEvent(display, -1, across, down, 0), x.XSync(display, 0)
    time.sleep(0.1)
    for is_down in (1, 0):
        xtest.XTestFakeButtonEvent(display, 1, is_down, 0), x.XSync(display, 0)
        time.sleep(0.05)
