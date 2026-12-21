#!/usr/bin/env python3
"""A few taps on an emulator or test phone, by the words on screen (uiautomator), for the app's own checks
(takeover.sh, door.sh, rejoin.sh). Plenty Core's screens walk does the full walk; this only finds and taps.

  ui.py tap "Join" [seconds]       taps the first thing whose words or description are exactly that (waits for it)
  ui.py tap-start "Use Plenty" [s] the same, by the words' start
  ui.py wait "Got it" [seconds]    waits until those words are on screen
  ui.py gone "Join your household" fails if those words are on screen
  ui.py words                      prints every word on screen
Uses $ANDROID_SERIAL like adb. Exits 1 when it doesn't find what it was asked for.
"""
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET


def adb(*args):
    return subprocess.run(["adb", *args], capture_output=True, text=True).stdout


def dump():
    for _ in range(3):
        adb("shell", "uiautomator", "dump", "/sdcard/ui.xml")
        text = adb("shell", "cat", "/sdcard/ui.xml")
        if "<hierarchy" in text:
            try:
                return ET.fromstring(text[text.index("<hierarchy"):])
            except ET.ParseError:
                pass
        time.sleep(1)
    return ET.fromstring("<hierarchy/>")


def label(n):
    return (n.get("text") or n.get("content-desc") or "").strip()


def find(match):
    for n in dump().iter("node"):
        if match(label(n)):
            return n
    return None


def centre(n):
    a, b, c, d = map(int, re.findall(r"\d+", n.get("bounds", "[0,0][0,0]")))
    return (a + c) // 2, (b + d) // 2


def until(match, seconds):
    end = time.time() + seconds
    while time.time() < end:
        n = find(match)
        if n is not None:
            return n
        time.sleep(1)
    return None


def main():
    what = sys.argv[1] if len(sys.argv) > 1 else "words"
    words = sys.argv[2] if len(sys.argv) > 2 else ""
    seconds = float(sys.argv[3]) if len(sys.argv) > 3 else 30
    if what == "words":
        print("\n".join(sorted({label(n) for n in dump().iter("node") if label(n)})))
        return 0
    if what in ("tap", "tap-start"):
        exact = what == "tap"
        n = until(lambda l: l == words if exact else l.startswith(words), seconds)
        if n is None:
            print(f"not on screen: {words}")
            return 1
        x, y = centre(n)
        adb("shell", "input", "tap", str(x), str(y))
        print(f"tapped {words}")
        return 0
    if what == "wait":
        if until(lambda l: words in l, seconds) is None:
            print(f"never came: {words}")
            return 1
        print(f"on screen: {words}")
        return 0
    if what == "gone":
        if find(lambda l: words in l) is not None:
            print(f"still on screen: {words}")
            return 1
        print(f"not on screen: {words}")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
