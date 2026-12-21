#!/usr/bin/env python3
"""A few taps on an emulator or test phone, by the words on screen (uiautomator), for the app's own checks
(takeover.sh, door.sh, rejoin.sh). Plenty Core's screens walk does the full walk; this only finds and taps.

  ui.py tap "Join" [seconds]       taps the first thing whose words or description are exactly that (waits for it);
                                   one below the screen's end (a long page on a small screen) is scrolled to first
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


def find(match, root=None):
    for n in (dump() if root is None else root).iter("node"):
        if match(label(n)):
            return n
    return None


def other_app_stuck(root):
    """Android's "<app> isn't responding" for another app (the emulator's launcher, just after boot) over the screen:
    Wait is tapped and True given. One naming a Plenty app is left alone, so the check sees it."""
    if find(lambda l: l.endswith("isn't responding") and "Plenty" not in l, root) is None:
        return False
    wait = find(lambda l: l == "Wait", root)
    if wait is not None:
        x, y = centre(wait)
        adb("shell", "input", "tap", str(x), str(y))
        print("Android said another app wasn't responding: Wait")
        time.sleep(2)
    return True


def centre(n):
    a, b, c, d = map(int, re.findall(r"\d+", n.get("bounds", "[0,0][0,0]")))
    return (a + c) // 2, (b + d) // 2


def screen():
    """The screen's width and height in pixels (an override, as the screens walk's variants set, wins)."""
    sizes = re.findall(r"(\d+)x(\d+)", adb("shell", "wm", "size"))
    return tuple(map(int, sizes[-1])) if sizes else (1080, 2400)


def off_screen(n):
    """Below the screen's end, or too thin to tap: Slint tells Android of a button further down a scrolling page
    than the screen reaches, and a tap there lands on nothing (Connect's Join on the emulator's small screen)."""
    a, b, c, d = map(int, re.findall(r"\d+", n.get("bounds", "[0,0][0,0]")))
    w, h = screen()
    return d - b < 8 or c - a < 8 or (b + d) // 2 > h - h // 12


def scroll_to(match, n):
    """Swipes up until `n` (found by `match`) is on screen; it, found again, or None."""
    w, h = screen()
    for _ in range(8):
        if not off_screen(n):
            return n
        adb("shell", "input", "swipe", str(w // 2), str(h * 3 // 4), str(w // 2), str(h // 4), "400")
        time.sleep(1)
        n = find(match)
        if n is None:
            return None
    return None if off_screen(n) else n


def until(match, seconds):
    end = time.time() + seconds
    while time.time() < end:
        root = dump()
        if other_app_stuck(root):
            continue
        n = find(match, root)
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
        match = (lambda l: l == words) if exact else (lambda l: l.startswith(words))
        n = until(match, seconds)
        if n is not None:
            n = scroll_to(match, n)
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
