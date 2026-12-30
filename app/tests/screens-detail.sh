#!/usr/bin/env bash
# After Plenty Core's screens walk (app.yml's screens job), with the app joined to the test household: the detail
# pages the walk doesn't open (it walks the tabs and Settings), each pictured in this variant. An app's page (Calendar,
# on the Apps tab) and a person's page (Alex, on the People tab) start with the header card (0.35.1, Plenty Core
# 0.34.1; the Standard 4.7.0 §0b point 3); the check fails if either page doesn't open or its header card's words
# aren't there, or if the app stops.
# The test server is on this computer at PORT, reached through adb reverse (made by screens-join.sh, made again here).
# Usage: app/tests/screens-detail.sh <port>
set -u
PORT=${1:-18990}
OUT=${OUT:-screens-out}
. "$(dirname "$0")/household.sh"
mkdir -p "$OUT"
# the walk takes up to an hour, and when the emulator drops off adb for a moment ("adb: device offline") its reverse
# port goes with it, so the app can't reach the server at all and every page waits on "Loading…" (the 0.36.1 release
# run, 30 Dec): set it up again, and say in the log what's there
adb reverse "tcp:$PORT" "tcp:$PORT" > /dev/null || fail "adb reverse"
echo "reverse ports: $(adb reverse --list | tr '\n' ' ')" >> "$OUT/log.txt"
adb shell am force-stop "$PKG"
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
system_dialog_away
$UI tap "Apps" 30 >> "$OUT/log.txt" || fail "no Apps tab"
$UI tap-start "Calendar" 20 >> "$OUT/log.txt" || fail "no Calendar on the Apps tab"
$UI wait "Phones using it" 20 >> "$OUT/log.txt" || fail "Calendar's page didn't open"
# the header card's words come with the server's list of apps, which can arrive after the page: asked again every
# second for up to 30 s (5 s gave up twice on a busy emulator), and still a failure, with the screen's words, if never
$UI wait "Keeps calendars, events and saved shifts" 30 >> "$OUT/log.txt" || fail "Calendar's page has no header card"
sleep 1
shot detail-app-page
say "an app's page: pictured (detail-app-page.png)"
adb shell input keyevent BACK
$UI tap "People" 30 >> "$OUT/log.txt" || fail "no People tab"
$UI tap-start "Alex (you)" 20 >> "$OUT/log.txt" || fail "no Alex on the People tab"
$UI wait "Their devices" 20 >> "$OUT/log.txt" || fail "Alex's page has no header card"
sleep 1
shot detail-person-page
say "a person's page: pictured (detail-person-page.png)"
adb shell input keyevent BACK
sleep 1
adb shell pidof "$PKG" > /dev/null || fail "the app stopped"
say "detail pages done"
