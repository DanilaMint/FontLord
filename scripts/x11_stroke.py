#!/usr/bin/env python3
"""Синтез движения мыши в X11 через расширение XTEST (для проверки ввода).

Скрипт нужен, чтобы проверить конвейер рисования без участия человека:
он двигает указатель по окну приложения и «рисует» ломаную.

Запуск: python3 scripts/x11_stroke.py <x0> <y0> <x1> <y1> <шаг> [задержка_мс]
"""

import ctypes
import ctypes.util
import sys
import time

X11 = ctypes.cdll.LoadLibrary(ctypes.util.find_library("X11"))
XTEST = ctypes.cdll.LoadLibrary(ctypes.util.find_library("Xtst"))

X11.XOpenDisplay.restype = ctypes.c_void_p
X11.XOpenDisplay.argtypes = [ctypes.c_char_p]
X11.XFlush.argtypes = [ctypes.c_void_p]
X11.XFlush.restype = ctypes.c_int
XTEST.XTestFakeMotionEvent.argtypes = [
    ctypes.c_void_p,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_ulong,
]
XTEST.XTestFakeMotionEvent.restype = ctypes.c_int
XTEST.XTestFakeButtonEvent.argtypes = [
    ctypes.c_void_p,
    ctypes.c_uint,
    ctypes.c_int,
    ctypes.c_ulong,
]
XTEST.XTestFakeButtonEvent.restype = ctypes.c_int
XTEST.XTestQueryExtension.argtypes = [
    ctypes.c_void_p,
    ctypes.POINTER(ctypes.c_int),
    ctypes.POINTER(ctypes.c_int),
    ctypes.POINTER(ctypes.c_int),
    ctypes.POINTER(ctypes.c_int),
]
XTEST.XTestQueryExtension.restype = ctypes.c_int


def open_display():
    display = X11.XOpenDisplay(None)
    if not display:
        raise SystemExit("не удалось открыть X-дисплей")
    # Проверяем наличие расширения XTEST.
    event_base = ctypes.c_int()
    error_base = ctypes.c_int()
    major = ctypes.c_int()
    minor = ctypes.c_int()
    if not XTEST.XTestQueryExtension(
        display, ctypes.byref(event_base), ctypes.byref(error_base),
        ctypes.byref(major), ctypes.byref(minor)
    ):
        raise SystemExit("расширение XTEST недоступно")
    return display


def move(display, x, y):
    XTEST.XTestFakeMotionEvent(display, -1, ctypes.c_int(int(x)), ctypes.c_int(int(y)), 0)
    X11.XFlush(display)


def button(display, button, press):
    XTEST.XTestFakeButtonEvent(display, ctypes.c_uint(button), ctypes.c_int(1 if press else 0), 0)
    X11.XFlush(display)


def draw_stroke(display, x0, y0, x1, y1, step, delay_ms):
    """Прямой штрих с лёгкой дрожью, как от настоящей руки."""
    move(display, x0, y0)
    time.sleep(0.05)
    button(display, 1, True)
    time.sleep(0.02)
    steps = max(1, int(abs(x1 - x0) / max(step, 1)))
    for index in range(1, steps + 1):
        ratio = index / steps
        x = x0 + (x1 - x0) * ratio
        y = y0 + (y1 - y0) * ratio + (3.0 if index % 2 == 0 else -3.0)
        move(display, x, y)
        time.sleep(delay_ms / 1000.0)
    button(display, 1, False)
    X11.XFlush(display)
    time.sleep(0.05)


def draw_zigzag(display, x0, y0, width, height, teeth, step, delay_ms):
    """Зигзаг: много резких поворотов."""
    move(display, x0, y0)
    time.sleep(0.05)
    button(display, 1, True)
    time.sleep(0.02)
    points = []
    for index in range(teeth + 1):
        points.append((x0 + width * index / teeth, y0 + (height if index % 2 else 0.0)))
    for (x_start, y_start), (x_end, y_end) in zip(points, points[1:]):
        steps = max(1, int(abs(x_end - x_start) / max(step, 1)))
        for index in range(1, steps + 1):
            ratio = index / steps
            move(
                display,
                x_start + (x_end - x_start) * ratio,
                y_start + (y_end - y_start) * ratio,
            )
            time.sleep(delay_ms / 1000.0)
    button(display, 1, False)
    X11.XFlush(display)
    time.sleep(0.05)


def main():
    if len(sys.argv) < 6:
        raise SystemExit(__doc__)
    x0, y0, x1, y1 = (float(value) for value in sys.argv[1:5])
    step = float(sys.argv[5])
    delay = float(sys.argv[6]) if len(sys.argv) > 6 else 8.0
    display = open_display()
    draw_stroke(display, x0, y0, x1, y1, step, delay)
    print(f"штрих: ({x0}, {y0}) → ({x1}, {y1}), шаг={step} px, задержка={delay} мс")


if __name__ == "__main__":
    main()
