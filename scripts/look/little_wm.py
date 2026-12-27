#!/usr/bin/env python3
"""The least of a window manager, for a screen that is not there (Xvfb): a window that asks to be
over the whole screen gets it, and gets its old size back. Says each change in a line. Ends when killed."""
import ctypes as c

x = c.CDLL("libX11.so.6")
P, UL, I = c.c_void_p, c.c_ulong, c.c_int


class Message(c.Structure):
    _fields_ = [("type", I), ("serial", UL), ("send_event", I), ("display", P), ("window", UL), ("message_type", UL), ("format", I), ("data", c.c_long * 5)]


class Event(c.Union):
    _fields_ = [("type", I), ("message", Message), ("pad", c.c_long * 24)]


x.XOpenDisplay.restype = P
x.XDefaultRootWindow.argtypes, x.XDefaultRootWindow.restype = [P], UL
x.XInternAtom.argtypes, x.XInternAtom.restype = [P, c.c_char_p, I], UL
x.XSelectInput.argtypes = [P, UL, c.c_long]
x.XNextEvent.argtypes = [P, c.POINTER(Event)]
x.XChangeProperty.argtypes = [P, UL, UL, UL, I, I, P, I]
x.XMoveResizeWindow.argtypes = [P, UL, I, I, c.c_uint, c.c_uint]
x.XCreateSimpleWindow.argtypes, x.XCreateSimpleWindow.restype = [P, UL, I, I, c.c_uint, c.c_uint, c.c_uint, UL, UL], UL
x.XGetGeometry.argtypes = [P, UL] + [P] * 7
x.XSync.argtypes = [P, I]
HEARD = c.CFUNCTYPE(I, P, P)(lambda *_: 0)  # a window that is gone already is no reason to stop
x.XSetErrorHandler(HEARD)

d = x.XOpenDisplay(None)
root = x.XDefaultRootWindow(d)
atom = lambda name: x.XInternAtom(d, name.encode(), 0)
ATOM, WINDOW, STRING = 4, 33, 31
state, full = atom("_NET_WM_STATE"), atom("_NET_WM_STATE_FULLSCREEN")


def tell(window, name, kind, values):
    x.XChangeProperty(d, window, name, kind, 32, 0, (c.c_long * max(1, len(values)))(*values), len(values))


def size(window):
    r, a, b, w, h, e, f = UL(), I(), I(), c.c_uint(), c.c_uint(), c.c_uint(), c.c_uint()
    x.XGetGeometry(d, window, *map(c.byref, (r, a, b, w, h, e, f)))
    return w.value, h.value


me = x.XCreateSimpleWindow(d, root, -9, -9, 1, 1, 0, 0, 0)
for window in (root, me):
    tell(window, atom("_NET_SUPPORTING_WM_CHECK"), WINDOW, [me])
x.XChangeProperty(d, me, atom("_NET_WM_NAME"), atom("UTF8_STRING"), 8, 0, c.c_char_p(b"little"), 6)
tell(root, atom("_NET_SUPPORTED"), ATOM, [state, full, atom("_NET_SUPPORTING_WM_CHECK")])
x.XSelectInput(d, root, 1 << 19)  # what happens to windows
x.XSync(d, 0)
before, event = {}, Event()
while True:
    x.XNextEvent(d, c.byref(event))
    m = event.message
    # Gone: the next window may get the same number. (Here the third field says which, not `window`.)
    if event.type in (17, 18):
        before.pop(m.message_type, None)
        continue
    if event.type != 33 or m.message_type != state or full not in (m.data[1], m.data[2]):
        continue
    want = m.data[0] == 1 or (m.data[0] == 2 and m.window not in before)
    if want and m.window not in before:
        before[m.window] = size(m.window)
        x.XMoveResizeWindow(d, m.window, 0, 0, *size(root))
    elif not want and m.window in before:
        x.XMoveResizeWindow(d, m.window, 0, 0, *before.pop(m.window))
    tell(m.window, state, ATOM, [full] if want else [])
    x.XSync(d, 0)
    print("whole screen" if want else "window", *size(m.window), f"(number {m.window})", flush=True)
