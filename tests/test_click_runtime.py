"""Windows regression tests. No desktop clicks, hotkeys or GUI required."""
import datetime
import sys
import threading
import time
import unittest
from unittest.mock import MagicMock, patch

from core import click_engine as engine, hotkey_manager as keys
from core.validator import validate_duration, validate_interval, validate_coordinate


class RuntimeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        modules = {name: MagicMock() for name in (
            "PIL", "ttkbootstrap", "utils.font_loader", "utils.translations",
            "ui.main_window", "pystray",
        )}
        with patch.dict(sys.modules, modules), patch.object(engine.ctypes.windll, "user32"):
            import main
            cls.main = main

    def setUp(self):
        self.app = self.main.AutoClickerProApp.__new__(self.main.AutoClickerProApp)
        app = self.app
        app.auto_click_count = 0
        app.auto_running = True
        app.sched_running = False
        app.auto_stop_event = threading.Event()
        app.state_mgr = self.main.StateManager()
        app.state_mgr.set_state(self.main.AppState.AUTO_CLICKING)
        app.t = str
        app.current_lang = "EN"
        app.current_accent = "green"
        for name in ("root", "lbl_auto_status", "btn_auto_toggle", "auto_hotkey_var",
                     "hotkey_mgr", "auto_sound_var", "_update_click_ui"):
            setattr(app, name, MagicMock())
        mock = patch.object(engine.ctypes.windll, "user32")
        self.windows = mock.start()
        self.addCleanup(mock.stop)
        sound = patch.object(self.main, "play_sound_feedback")
        sound.start()
        self.addCleanup(sound.stop)

    def drain(self):
        deadline = time.monotonic() + 2
        while not self.app.state_mgr.is_idle():
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.005)
            self.app.root.after.call_args[0][1]()

    def test_double(self):
        self.windows.SendInput.return_value = 4
        self.assertEqual(engine.win32_fast_click(click_type="Double"), 2)

    def test_partial_send_releases_button(self):
        self.windows.SendInput.return_value = 1
        with self.assertRaises(OSError):
            engine.win32_fast_click()
        self.assertEqual(self.windows.SendInput.call_count, 2)

    def test_failed_move_aborts_click(self):
        self.windows.SetCursorPos.return_value = 0
        with self.assertRaises(OSError):
            engine.win32_fast_click(x=0, y=0)
        self.windows.SendInput.assert_not_called()

    def test_failure_stops_without_counting(self):
        self.windows.SendInput.return_value = 0
        app = self.app
        with patch.object(self.main.messagebox, "showerror") as error:
            app._start_worker(None, app.auto_stop_event, app._click_points, ([(1, 2)], 0))
            self.drain()
            error.assert_called_once()
        self.assertEqual(app.auto_click_count, 0)
        self.assertFalse(app.auto_running)

    def test_stop_keeps_run_reserved_until_exit(self):
        app = self.app
        target = datetime.datetime.now() + datetime.timedelta(seconds=10)
        action = MagicMock()
        app._start_worker(target, app.auto_stop_event, action, ())
        app.stop_auto_clicker()
        self.assertFalse(app.state_mgr.is_idle())
        self.drain()
        action.assert_not_called()
        self.assertFalse(app.auto_running)

    def test_duration_caps_long_interval(self):
        self.windows.SendInput.return_value = 2
        start = time.monotonic()
        self.app._auto_click_loop(threading.Event(), "left", "Single",
                                  (None, None), 2, False, 0.02)
        self.assertLess(time.monotonic() - start, 1)
        self.assertEqual(self.app.auto_click_count, 1)

    def test_short_deadline(self):
        target = datetime.datetime.now() + datetime.timedelta(milliseconds=15)
        with patch.object(engine, "high_precision_sleep", wraps=engine.high_precision_sleep) as sleep:
            self.assertTrue(engine.wait_until(target, threading.Event()))
            sleep.assert_called()
        self.assertGreaterEqual(datetime.datetime.now(), target)

    def test_hotkey_conflict(self):
        with patch.object(keys, "user32") as api:
            api.RegisterHotKey.return_value = 0
            manager = keys.EventHotkeyManager(lambda: None)
            self.assertFalse(manager.start())
            manager.stop()

    def test_invalid_numbers(self):
        self.assertEqual(validate_interval("nan"), 100)
        self.assertEqual(validate_duration("nan"), 10)
        self.assertEqual(validate_coordinate("inf"), 0)
