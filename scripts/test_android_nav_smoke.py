"""Synthetic navigation safety checks. Never open a device."""
import os
import unittest
from unittest.mock import patch

import android_nav_smoke as nav


class NavigationTests(unittest.TestCase):
    def test_bar_and_rail(self):
        for rectangles in (
            [(n, 0, n + 5, 7) for n in range(0, 40, 10)],
            [(0, n, 5, n + 7) for n in range(0, 40, 10)],
        ):
            self.assertTrue(nav.aligned_tabs(rectangles))
            self.assertFalse(nav.aligned_tabs(rectangles[::-1]))
            self.assertFalse(nav.aligned_tabs(rectangles[:-1]))
            self.assertFalse(nav.aligned_tabs([rectangles[1], *rectangles[1:]]))
            for bad in [(), (-1, 0, 5, 7), (0, 0, 0, 0), (1, 1, 5, 7)]:
                self.assertFalse(nav.aligned_tabs([bad, *rectangles[1:]]))

    @patch("android_nav_smoke.subprocess.run")
    def test_target_selection(self, run):
        run.return_value.returncode = 0
        run.return_value.stdout = b"device"
        for target, selector in [("", ["-d"]), ("fixture", ["-s", "fixture"])]:
            with patch.dict(os.environ, ANDROID_SERIAL=target):
                nav.adb("get-state")
                self.assertEqual(run.call_args.args[0][1:], [*selector, "get-state"])

    @patch("android_nav_smoke.adb", return_value="mCurrentFocus=other")
    def test_lost_focus_stops_before_tap(self, adb):
        with self.assertRaises(RuntimeError):
            nav.nav_nodes()
        adb.assert_called_once_with("shell", "dumpsys", "window")


if __name__ == "__main__":
    unittest.main()
