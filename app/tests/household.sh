# A test household on the Rust test server for the app's emulator checks (sourced by takeover.sh, door.sh and
# rejoin.sh). Made-up people only; the server runs on this computer and the emulator reaches it through adb reverse.
# Needs: SERVER (the test server binary), PORT, OUT (a folder for logs).
PKG=${PKG:-org.plentysoftware.connect.debug}
B=http://127.0.0.1:$PORT
J=(-s -H "Content-Type: application/json" -H "Host: 127.0.0.1:$PORT")
UI="python3 $(dirname "${BASH_SOURCE[0]}")/ui.py"

say() { echo "== $*" | tee -a "$OUT/log.txt"; }
fail() {
  say "FAILED: $*"
  adb exec-out screencap -p > "$OUT/failed.png" 2>/dev/null
  $UI words > "$OUT/failed-words.txt" 2>/dev/null
  # what was on screen, in the job's own log too
  echo "-- on screen when it failed:"; cat "$OUT/failed-words.txt" 2>/dev/null
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1 && adb shell cat /sdcard/ui.xml > "$OUT/failed-ui.xml" 2>/dev/null
  adb logcat -d > "$OUT/logcat.txt" 2>/dev/null
  exit 1
}
shot() { adb exec-out screencap -p > "$OUT/$1.png" 2>/dev/null; }

# Before an app's first start: the made-up person has already answered "Allow screenshots in this app?" with Allow
# (shared_prefs/Prefs.xml, which the app takes over at its first start). Until it's answered a Plenty app hides itself
# from screenshots, and every picture comes out black (App run 50732596483; Notes' tools/screens-before.sh does the
# same). Usage: allow_screenshots <package>
allow_screenshots() {
  local tmp
  tmp="$(mktemp)"
  printf '%s\n' "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>" '<map>' \
    '    <boolean name="plenty_screenshots_asked" value="true" />' \
    '    <boolean name="plenty_secure_screen" value="false" />' '</map>' > "$tmp"
  adb shell am force-stop "$1"
  adb push "$tmp" /data/local/tmp/plenty-prefs.xml > /dev/null || return 1
  rm -f "$tmp"
  adb shell chmod 644 /data/local/tmp/plenty-prefs.xml
  adb shell "run-as $1 sh -c 'mkdir -p shared_prefs && cp /data/local/tmp/plenty-prefs.xml shared_prefs/Prefs.xml'"
  adb shell rm -f /data/local/tmp/plenty-prefs.xml
  adb shell "run-as $1 cat shared_prefs/Prefs.xml" | grep -q 'plenty_secure_screen" value="false"'
}

# the emulator's launcher stops answering again and again after boot, and Android's "Pixel Launcher isn't responding"
# covered the app (App runs 50804253054 and 50811221113: Wait didn't keep it away). On an emulator only, Android is
# told not to show such dialogs; an app that stops answering is closed instead, so a stuck Plenty app still fails.
quiet_system_dialogs() {
  if [ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" = 1 ]; then
    adb shell settings put global hide_error_dialogs 1
  fi
}

# the server, set up with Alex as its admin and its address, signed in on the web page
household_up() {
  mkdir -p "$OUT"
  PLENTY_TEST_FIXTURES=1 NODE_ENV=test "$SERVER" test-server "$PORT" > "$OUT/server.log" 2>&1 &
  SRV=$!
  trap 'kill $SRV 2>/dev/null; adb reverse --remove tcp:$PORT >/dev/null 2>&1' EXIT
  for _ in $(seq 1 50); do curl -sf "$B/api/v1/health" > /dev/null && break; sleep 0.3; done
  curl "${J[@]}" -c "$OUT/cookies" -X POST "$B/api/v1/setup" \
    -d '{"setupCode":"ABCD-EFGH-IJKL","houseName":"The Testers","yourName":"Alex","passphrase":"bin night kettle reef","apps":["notes","calendar","todo"]}' \
    > "$OUT/setup.json" || fail "setting up the test household"
  W=(-b "$OUT/cookies" -H "Origin: $B")
  curl "${J[@]}" "${W[@]}" -X PUT "$B/api/v1/web/addresses" -d "{\"home\":\"$B\"}" > /dev/null || fail "the server's address"
  ALEX=$(curl "${J[@]}" "${W[@]}" "$B/api/v1/web/overview" | python3 -c 'import json,sys; print(json.load(sys.stdin)["me"]["id"])')
  [ -n "$ALEX" ] || fail "no admin"
  adb reverse "tcp:$PORT" "tcp:$PORT" > /dev/null || fail "adb reverse"
  quiet_system_dialogs
  say "test household up (Alex, an admin)"
}

# a join link for Alex
invite() {
  curl "${J[@]}" "${W[@]}" -X POST "$B/api/v1/web/invite" -d "{\"person\":\"$ALEX\"}" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["link"])'
}

# every live device on the server, one per line: "<id> <app> <seen>"
devices() {
  curl "${J[@]}" "${W[@]}" "$B/api/v1/web/overview" | python3 -c '
import json, sys
o = json.load(sys.stdin)
for u in o.get("users", []):
    for d in u.get("devices", []):
        for a in d.get("apps", []):
            print(a.get("device"), a.get("app"), a.get("seen") or 0)
'
}

# every phone group (the web page's "devices") on the server, one id per line: the emulator is one phone, but Plenty
# Core 0.33.0's sample joins without a group (its AppInfo has none; the family apps send theirs), so the web page
# shows it as a phone of its own (App run 50827311901)
phone_groups() {
  curl "${J[@]}" "${W[@]}" "$B/api/v1/web/overview" | python3 -c '
import json, sys
o = json.load(sys.stdin)
for u in o.get("users", []):
    for d in u.get("devices", []):
        if d.get("apps"):
            print(d.get("id"))
'
}

# the phone group (the web page's "device") holding the Connect app's device, for Remove device
phone_group() {
  curl "${J[@]}" "${W[@]}" "$B/api/v1/web/overview" | python3 -c '
import json, sys
o = json.load(sys.stdin)
for u in o.get("users", []):
    for d in u.get("devices", []):
        if any(a.get("app") == "connect" for a in d.get("apps", [])):
            print(d.get("id")); sys.exit(0)
'
}

# Android's own "<app> isn't responding" over the screen (the emulator's launcher, just after boot): Wait
system_dialog_away() {
  if $UI wait "isn't responding" 1 > /dev/null 2>&1; then
    $UI tap "Wait" 5 >> "$OUT/log.txt"
    say "Android said an app wasn't responding: Wait"
    sleep 2
  fi
}

# opens a join link in the Connect app (the phone's camera or a tapped link would do the same) and taps Join; once
# more after a system dialog covered it
join_by_link() {
  for try in 1 2; do
    system_dialog_away
    adb shell am start -W -a android.intent.action.VIEW -d "'$1'" "$PKG" > /dev/null
    system_dialog_away
    $UI tap "Join" 60 >> "$OUT/log.txt" && return 0
  done
  fail "the join link showed no Join button"
}
