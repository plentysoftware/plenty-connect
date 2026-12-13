#!/usr/bin/env bash
# The takeover test (outline Part B, M1): today's Kotlin Connect 0.22.0 (debug) joins a Rust test server as Alice,
# an admin; then the Rust app (debug, same key) is installed over it and must still be joined, as the same device.
# Uses the test phone over adb; the server runs on this computer and the phone reaches it through adb reverse.
set -u
# Needs: the Rust server built (cd server && cargo build), today's app built as a debug APK without the shared Plenty
# permissions (android/app/src/debug/AndroidManifest.xml as app/android's, not committed), the Rust app's debug APK,
# and ANDROID_SERIAL set to the test phone. Pictures and logs go to $OUT (a new folder by default).
R=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${OUT:-$(mktemp -d)}; mkdir -p "$OUT"
PKG=org.plentysoftware.connect.debug
PORT=18321
B=http://127.0.0.1:$PORT
KT=$R/android/app/build/outputs/apk/foss/debug/plenty-connect-30-foss-debug.apk
RS=$R/app/android/app/build/outputs/apk/debug/app-arm64-v8a-debug.apk
say() { echo "== $*" | tee -a "$OUT/log.txt"; }
fail() { say "FAILED: $*"; exit 1; }

# the server, in its own folder
cd "$R"
PLENTY_TEST_FIXTURES=1 NODE_ENV=test server/target/debug/plenty-connect test-server $PORT > "$OUT/server.log" 2>&1 &
SRV=$!
echo $SRV > "$OUT/server.pid"
trap 'kill $SRV 2>/dev/null; adb reverse --remove tcp:$PORT >/dev/null 2>&1' EXIT
for i in $(seq 1 50); do grep -q listening "$OUT/server.log" && break; sleep 0.2; done
J=(-s -H "Content-Type: application/json" -H "Host: 127.0.0.1:$PORT")
curl "${J[@]}" -c "$OUT/cookies" -X POST $B/api/v1/setup \
  -d '{"setupCode":"ABCD-EFGH-IJKL","houseName":"Home","yourName":"Alice","passphrase":"correct horse battery staple"}' > "$OUT/setup.json" || fail "setup"
W=(-b "$OUT/cookies" -H "Origin: $B")
curl "${J[@]}" "${W[@]}" -X PUT $B/api/v1/web/addresses -d "{\"home\":\"$B\"}" > /dev/null || fail "addresses"
ALICE=$(curl "${J[@]}" "${W[@]}" $B/api/v1/web/overview | python3 -c 'import json,sys; print(json.load(sys.stdin)["me"]["id"])')
LINK=$(curl "${J[@]}" "${W[@]}" -X POST $B/api/v1/web/invite -d "{\"person\":\"$ALICE\"}" | python3 -c 'import json,sys; print(json.load(sys.stdin)["link"])')
[ -n "$LINK" ] || fail "no invite link"
say "server up, invite for Alice"
adb reverse tcp:$PORT tcp:$PORT > /dev/null || fail "adb reverse"

# today's app, joined through its own join screen
adb uninstall $PKG > /dev/null 2>&1
adb install "$KT" > /dev/null || fail "installing 0.22.0"
adb shell am start -W -a android.intent.action.VIEW -d "'$LINK'" $PKG > /dev/null
tap() { # the middle of the first thing on screen whose text is $1 (the last one with $2 = last)
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  adb pull /sdcard/ui.xml "$OUT/ui.xml" > /dev/null 2>&1
  python3 - "$1" "$OUT/ui.xml" "${2:-first}" <<'PY'
import re, sys
want, f, which = sys.argv[1], sys.argv[2], sys.argv[3]
x = open(f, encoding="utf-8").read()
found = []
for m in re.finditer(r'<node [^>]*>', x):
    n = m.group(0)
    t = re.search(r' text="([^"]*)"', n)
    c = re.search(r' content-desc="([^"]*)"', n)
    # a Slint row reads "label. line"
    if any(v and (v.group(1).strip().lower() == want.lower() or v.group(1).lower().startswith(want.lower() + ". ")) for v in (t, c)):
        b = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', n)
        if b:
            a, c, d, e = map(int, b.groups())
            found.append(((a + d) // 2, (c + e) // 2))
if not found:
    sys.exit(1)
print(*(found[-1] if which == "last" else found[0]))
PY
}
press() { local xy; for i in $(seq 1 20); do xy=$(tap "$1") && { adb shell input tap $xy; return 0; }; adb shell input swipe 540 1600 540 800 200; sleep 1; done; return 1; }
sleep 3
press "Check this server" && sleep 3
press "Join" || { adb exec-out screencap -p > "$OUT/kotlin-join.png"; fail "no Join button"; }
sleep 6
adb exec-out screencap -p > "$OUT/1-kotlin-joined.png"
adb shell run-as $PKG cat shared_prefs/plenty_connect.xml > "$OUT/kotlin-prefs.xml"
grep -q 'name="server"' "$OUT/kotlin-prefs.xml" || fail "0.22.0 didn't join"
DEV=$(python3 -c 'import re,sys; print(re.search(r"name=\"device\">([^<]+)<", open(sys.argv[1]).read()).group(1))' "$OUT/kotlin-prefs.xml")
say "0.22.0 joined as device $DEV"
devices() { curl "${J[@]}" "${W[@]}" $B/api/v1/web/users; }
devices > "$OUT/devices-before.json"

# the Rust app over it
adb install -r "$RS" > /dev/null || fail "installing the Rust app over 0.22.0"
say "Rust app installed over it"
adb shell am force-stop $PKG
adb shell am start -W -n $PKG/org.plentysoftware.connect.app.MainActivity > /dev/null
sleep 8
adb exec-out screencap -p > "$OUT/2-rust-opened.png"
# first open, if 0.22.0's welcome wasn't done: its main buttons, in order
for b in "Let's start" "I agree, carry on" "Start fresh" "Not now"; do
  xy=$(tap "$b") && { adb shell input tap $xy; sleep 2; }
done
sleep 8
adb exec-out screencap -p > "$OUT/3-rust-main.png"
# the other screens while the server's up: the Apps tab, then an app's page
xy=$(tap "Apps") && { adb shell input tap $xy; sleep 4; adb exec-out screencap -p > "$OUT/4-rust-apps.png"; }
xy=$(tap "Notes") && { adb shell input tap $xy; sleep 5; adb exec-out screencap -p > "$OUT/5-rust-app-page.png"; adb shell input keyevent KEYCODE_BACK; sleep 2; }
xy=$(tap "People") && { adb shell input tap $xy; sleep 3; adb exec-out screencap -p > "$OUT/6-rust-people.png"; }
xy=$(tap "Add or remove people") && { adb shell input tap $xy; sleep 4; adb exec-out screencap -p > "$OUT/7-rust-people-page.png"; adb shell input keyevent KEYCODE_BACK; sleep 2; }
xy=$(tap "Server") && { adb shell input tap $xy; sleep 3; adb exec-out screencap -p > "$OUT/8-rust-server.png"; }
xy=$(tap "Backups") && { adb shell input tap $xy; sleep 4; adb exec-out screencap -p > "$OUT/9-rust-backups.png"; adb shell input keyevent KEYCODE_BACK; sleep 2; }
xy=$(tap "Download data") && { adb shell input tap $xy; sleep 4; adb exec-out screencap -p > "$OUT/10-rust-download.png"; adb shell input keyevent KEYCODE_BACK; sleep 2; }
xy=$(tap "Settings") && { adb shell input tap $xy; sleep 3; adb exec-out screencap -p > "$OUT/11-rust-settings.png"; }
xy=$(tap "Plenty Connect" last) && { adb shell input tap $xy; sleep 3; adb exec-out screencap -p > "$OUT/12-rust-settings-connect.png"; adb shell input keyevent KEYCODE_BACK; sleep 1; }
adb shell input keyevent KEYCODE_BACK; sleep 1
adb shell run-as $PKG ls files/connect > "$OUT/rust-files.txt" 2>&1
devices > "$OUT/devices-after.json"
adb logcat -d -t 400 | grep -iE "plenty|rust|panic" | tail -60 > "$OUT/logcat.txt"
python3 - "$OUT" "$DEV" <<'PY'
import json, sys
out, dev = sys.argv[1], sys.argv[2]
def apps(n):
    v = json.load(open(f"{out}/{n}"))
    people = v.get("users") or v.get("people") or []
    return {a["device"]: a for p in people for d in p.get("devices", []) for a in d.get("apps", [])}
before, after = apps("devices-before.json"), apps("devices-after.json")
print("devices before", sorted(before), "after", sorted(after))
print("SAME DEVICE" if sorted(before) == sorted(after) and dev in after else "DEVICE CHANGED")
b, a = before.get(dev, {}), after.get(dev, {})
print("version before", b.get("version"), "after", a.get("version"), "; seen before", b.get("seen"), "after", a.get("seen"))
print("HEARD FROM THE RUST APP" if a.get("version") == "0.30.0" else "NOT HEARD FROM YET")
PY
say "done (pictures and log in $OUT)"
