"""Mouse and keyboard for tools/test-session.sh: click X Y, right X Y, drag X Y X2 Y2, ctrl KEY."""
import ctypes as C
import sys
import time

x, t = C.CDLL("libX11.so.6"), C.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = C.c_void_p
d = C.c_void_p(x.XOpenDisplay(None))


def move(px, py):
    t.XTestFakeMotionEvent(d, -1, px, py, 0)
    x.XFlush(d)
    time.sleep(.05)


def button(down, number=1):
    time.sleep(.15)
    t.XTestFakeButtonEvent(d, number, down, 0)
    x.XFlush(d)
    time.sleep(.15)


if sys.argv[1] == "ctrl":
    keys = [x.XKeysymToKeycode(d, C.c_ulong(k)) for k in (0xffe3, ord(sys.argv[2]))]
    for key, down in (keys[0], 1), (keys[1], 1), (keys[1], 0), (keys[0], 0):
        t.XTestFakeKeyEvent(d, key, down, 0)
    x.XFlush(d)
    time.sleep(.2)
    sys.exit()

place = list(map(int, sys.argv[2:]))
move(*place[:2])
if sys.argv[1] == "right":
    button(1, 3)
    button(0, 3)
    sys.exit()
button(1)
if sys.argv[1] == "drag":
    for i in range(1, 21):
        move(*(a + (b - a) * i // 20 for a, b in zip(place[:2], place[2:])))
button(0)
