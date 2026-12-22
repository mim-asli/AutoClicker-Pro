# core/click_engine.py

import time
import atexit
import ctypes

PUL = ctypes.POINTER(ctypes.c_ulong)


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", ctypes.c_long),
        ("dy", ctypes.c_long),
        ("mouseData", ctypes.c_ulong),
        ("dwFlags", ctypes.c_ulong),
        ("time", ctypes.c_ulong),
        ("dwExtraInfo", PUL),
    ]


class INPUT(ctypes.Structure):
    class _INPUT(ctypes.Union):
        _fields_ = [("mi", MOUSEINPUT)]

    _anonymous_ = ("_input",)
    _fields_ = [
        ("type", ctypes.c_ulong),
        ("_input", _INPUT),
    ]


INPUT_MOUSE = 0
MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004
MOUSEEVENTF_RIGHTDOWN = 0x0008
MOUSEEVENTF_RIGHTUP = 0x0010
MOUSEEVENTF_MIDDLEDOWN = 0x0020
MOUSEEVENTF_MIDDLEUP = 0x0040

try:
    ctypes.windll.winmm.timeBeginPeriod(1)
    atexit.register(lambda: ctypes.windll.winmm.timeEndPeriod(1))
except Exception:
    pass


def win32_fast_click(button="left", click_type="Single", x=None, y=None):
    if x is not None and y is not None:
        if not ctypes.windll.user32.SetCursorPos(int(x), int(y)):
            raise OSError("SetCursorPos failed")

    down_flag = MOUSEEVENTF_LEFTDOWN
    up_flag = MOUSEEVENTF_LEFTUP
    if button == "right":
        down_flag, up_flag = MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP
    elif button == "middle":
        down_flag, up_flag = MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP

    inp_down = INPUT(type=INPUT_MOUSE)
    inp_down.mi = MOUSEINPUT(0, 0, 0, down_flag, 0, None)
    inp_up = INPUT(type=INPUT_MOUSE)
    inp_up.mi = MOUSEINPUT(0, 0, 0, up_flag, 0, None)

    if click_type == "Double":
        inputs = (INPUT * 4)(inp_down, inp_up, inp_down, inp_up)
    else:
        inputs = (INPUT * 2)(inp_down, inp_up)

    sent = ctypes.windll.user32.SendInput(len(inputs), inputs, ctypes.sizeof(INPUT))
    if sent != len(inputs):
        # An incomplete pair can leave a mouse button held down.
        if sent % 2:
            ctypes.windll.user32.SendInput(1, ctypes.byref(inp_up), ctypes.sizeof(INPUT))
        raise OSError(f"SendInput: {sent}/{len(inputs)} events")
    return sent // 2


def high_precision_sleep(seconds, stop_event=None):
    """Wait interruptibly, spinning only for the final fraction of a millisecond."""
    end = time.perf_counter() + seconds
    while stop_event is None or not stop_event.is_set():
        remaining = end - time.perf_counter()
        if remaining <= 0:
            return
        if remaining > 0.0005:
            if stop_event is None:
                time.sleep(remaining - 0.0003)
            elif stop_event.wait(remaining - 0.0003):
                return


def wait_until(target, stop_event):
    """Recheck wall time periodically and use a short final wait near the deadline."""
    import datetime

    while not stop_event.is_set():
        remaining = (target - datetime.datetime.now()).total_seconds()
        if remaining <= 0:
            return True
        if remaining > 0.025:
            stop_event.wait(min(0.2, remaining - 0.020))
        else:
            high_precision_sleep(remaining, stop_event)
    return False
