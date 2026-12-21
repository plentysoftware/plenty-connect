#!/usr/bin/env bash
# The takeover test (plan A1): the last released app (0.34.0, on Plenty Core 0.11.1, built as a debug app with the
# family's debug key) joins a test server as Alex; then the new app (on Plenty Core 0.34.0) is installed over it and
# must still be joined, as the same device, without a QR code: a person updating from F-Droid stays joined.
# Runs on an emulator (app.yml's takeover job) or a test phone (ANDROID_SERIAL); never on Declan's phone.
# Usage: app/tests/takeover.sh <0.34.0 debug APK> <new debug APK> <test server binary>
set -u
OLD=$1 NEW=$2 SERVER=$3
OUT=${OUT:-takeover-out}
PORT=${PORT:-18321}
. "$(dirname "$0")/household.sh"

household_up
adb uninstall "$PKG" > /dev/null 2>&1
adb install "$OLD" > /dev/null || fail "installing 0.34.0"
allow_screenshots "$PKG" || say "screenshots not allowed in 0.34.0: its pictures will be black"
LINK=$(invite)
[ -n "$LINK" ] || fail "no join link"
join_by_link "$LINK"
for _ in $(seq 1 30); do [ "$(devices | grep -c ' connect ')" = 1 ] && break; sleep 1; done
BEFORE=$(devices | grep ' connect ' | awk '{print $1}')
[ -n "$BEFORE" ] || fail "0.34.0 didn't join"
shot 1-old-joined
say "0.34.0 joined as device $BEFORE"

adb install -r "$NEW" > /dev/null || fail "installing the new app over 0.34.0"
SEEN_BEFORE=$(devices | grep "^$BEFORE " | awk '{print $3}')
sleep 2
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
sleep 15
shot 2-new-opened
$UI gone "Join your household" >> "$OUT/log.txt" || fail "the new app asks to join again"
$UI wait "Home" 30 >> "$OUT/log.txt" || fail "the new app didn't open on Home"
AFTER=$(devices | grep ' connect ' | awk '{print $1}')
[ "$AFTER" = "$BEFORE" ] || fail "the new app is device '$AFTER', not $BEFORE (a new join)"
SEEN_AFTER=$(devices | grep "^$BEFORE " | awk '{print $3}')
[ "$SEEN_AFTER" -gt "$SEEN_BEFORE" ] 2>/dev/null || fail "the new app didn't talk to the server as $BEFORE (seen $SEEN_BEFORE, then $SEEN_AFTER)"
say "PASSED: the new app is still joined, as $BEFORE, and talking to the server"
