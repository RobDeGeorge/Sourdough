#!/usr/bin/env python3
"""Asks a window to close, as a window manager does when somebody clicks its X: WM_DELETE_WINDOW,
sent to the window itself. (`xdotool windowquit` asks the window manager, and Xvfb has none.)
close_window.py <window id>"""
import ctypes as c, sys

x = c.CDLL("libX11.so.6")
x.XOpenDisplay.restype = c.c_void_p
x.XInternAtom.argtypes, x.XInternAtom.restype = [c.c_void_p, c.c_char_p, c.c_int], c.c_ulong


class Message(c.Structure):
    _fields_ = [("type", c.c_int), ("serial", c.c_ulong), ("send_event", c.c_int), ("display", c.c_void_p),
                ("window", c.c_ulong), ("message_type", c.c_ulong), ("format", c.c_int), ("data", c.c_long * 5)]


class Event(c.Union):
    _fields_ = [("message", Message), ("pad", c.c_long * 24)]


x.XSendEvent.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.c_long, c.POINTER(Event)]
x.XGetWMProtocols.argtypes = [c.c_void_p, c.c_ulong, c.POINTER(c.POINTER(c.c_ulong)), c.POINTER(c.c_int)]
x.XSync.argtypes = [c.c_void_p, c.c_int]

display, window = x.XOpenDisplay(None), int(sys.argv[1])
protocols, delete = x.XInternAtom(display, b"WM_PROTOCOLS", 0), x.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
known, many = c.POINTER(c.c_ulong)(), c.c_int()
x.XGetWMProtocols(display, window, c.byref(known), c.byref(many))
if delete not in [known[i] for i in range(many.value)]:
    sys.exit("this window does not say that it can be asked to close")
event = Event()
event.message = Message(33, 0, 1, display, window, protocols, 32, (c.c_long * 5)(delete, 0, 0, 0, 0))
x.XSendEvent(display, window, 0, 0, c.byref(event))
x.XSync(display, 0)
