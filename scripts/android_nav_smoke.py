"""Opt-in UI smoke on an unlocked phone with CamWisp debug already installed.

Set ANDROID_SERIAL to select an authorized ADB endpoint, including Wi-Fi.
Without a selector, require a single USB device.

Only select the four navigation tabs. No installation, pairing, permission changes,
port forwarding, files on the phone, screenshots or system navigation.
"""
import os
import re
import subprocess
import xml.etree.ElementTree as ET

APP = ("com.phonecam.camera.navtest190" if os.environ.get("CAMWISP_NAV_ONLY") == "1"
       else "com.phonecam.camera.debug") + "/com.phonecam.camera.ui.MainActivity"
LABELS = (("Status",), ("Kamera", "Camera"), ("Output",), ("Diagnostik", "Diagnostics"))


def adb(*args):
    device = os.environ.get("ANDROID_SERIAL")
    selector = ["-s", device] if device else ["-d"]
    result = subprocess.run([os.environ.get("PHONECAM_ADB_PATH") or "adb", *selector, *args],
                            capture_output=True, timeout=20)
    if result.returncode:
        raise RuntimeError("ADB request failed")
    return result.stdout.decode("utf-8", errors="replace")


def foreground():
    if not any(APP in line and "mCurrentFocus=" in line
               for line in adb("shell", "dumpsys", "window").splitlines()):
        raise RuntimeError("CamWisp debug must be in focus")


def aligned_tabs(bounds):
    if len(bounds) != len(LABELS) or any(len(b) != 4 for b in bounds):
        return False
    if any(not (0 <= x < r and 0 <= y < bottom) for x, y, r, bottom in bounds):
        return False
    return any(
        all(b[1-axis::2] == bounds[0][1-axis::2] for b in bounds)
        and all(a[axis+2] <= b[axis] for a, b in zip(bounds, bounds[1:]))
        for axis in (0, 1)
    )


def nav_nodes():
    foreground()
    xml = adb("exec-out", "uiautomator", "dump", "/dev/tty")
    match = re.search(r"<hierarchy.*</hierarchy>", xml, re.S)
    if not match:
        raise RuntimeError("No accessibility tree")
    root = ET.fromstring(match[0])
    tabs = []
    for labels in LABELS:
        matches = [p for p in root.iter("node")
                   if p.get("package") == APP.split("/")[0] and p.get("class") == "android.view.View"
                   and (p.get("clickable") == "true" or p.get("selected") == "true")
                   and any(c.get("text") in labels for c in p)]
        if len(matches) != 1:
            raise RuntimeError("Missing or ambiguous navigation label")
        tabs.append(matches[0])
    bounds = [tuple(map(int, re.findall(r"-?\d+", t.get("bounds", "")))) for t in tabs]
    if not aligned_tabs(bounds):
        raise RuntimeError("Expected an ordered tab bar or navigation rail")
    if sum(t.get("selected") == "true" for t in tabs) != 1:
        raise RuntimeError("Unexpected tab state")
    return tabs


def main():
    if adb("get-state").strip() != "device":
        raise RuntimeError("Need one authorized test phone")
    adb("shell", "am", "start", "-W", "-n", APP)
    tabs = nav_nodes()
    start = next(i for i, tab in enumerate(tabs) if tab.get("selected") == "true")
    for step in range(1, 5):
        index = (start + step) % 4
        target = tabs[index]
        if target.get("enabled") != "true" or target.get("clickable") != "true":
            raise RuntimeError("Tab unavailable")
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", target.get("bounds", "")))
        if not (0 <= x1 < x2 and 0 <= y1 < y2):
            raise RuntimeError("Invalid bounds")
        foreground()
        adb("shell", "input", "tap", str((x1 + x2) // 2), str((y1 + y2) // 2))
        tabs = nav_nodes()
        if tabs[index].get("selected") != "true":
            raise RuntimeError("Selection did not change")
        print("PASS", LABELS[index][0], flush=True)


if __name__ == "__main__":
    main()
