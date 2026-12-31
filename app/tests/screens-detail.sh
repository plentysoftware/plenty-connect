#!/usr/bin/env bash
# After Plenty Core's screens walk (app.yml's screens job), with the app joined to the test household: the detail
# pages the walk doesn't open (it walks the tabs and Settings), each pictured in this variant. An app's page (Calendar,
# on the Apps tab) and a person's page (Alex, on the People tab) start with the header card (0.35.1, Plenty Core
# 0.34.1; the Standard 4.7.0 §0b point 3); the check fails if either page doesn't open or its header card's words
# aren't there, if the app page stays on "Loading…" or doesn't say so when the server can't be reached, or if the app
# stops.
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
$UI wait "What it keeps here" 20 >> "$OUT/log.txt" || fail "Calendar's page didn't open"
# the header card's words come with the server's list of apps, which can arrive after the page: asked again every
# second for up to 30 s (5 s gave up twice on a busy emulator), and still a failure, with the screen's words, if never
$UI wait "Calendars, events and saved shifts" 30 >> "$OUT/log.txt" || fail "Calendar's page doesn't say what it keeps"
sleep 1
shot detail-app-page
say "an app's page: pictured (detail-app-page.png)"
# the server out of reach (0.36.2): the page says so with Try again, keeps its header card and words, and nothing on
# it stays on "Loading…"; with the server back, Try again brings the page back. The app starts again after the port
# goes, so no connection it already had open still reaches the server (taking the port away alone left them working:
# App run 52689332725, tablet)
adb shell input keyevent BACK
adb reverse --remove "tcp:$PORT" > /dev/null || fail "adb reverse --remove"
adb shell am force-stop "$PKG"
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
system_dialog_away
$UI tap "Apps" 30 >> "$OUT/log.txt" || fail "no Apps tab without the server"
$UI tap-start "Calendar" 20 >> "$OUT/log.txt" || fail "no Calendar on the Apps tab without the server"
$UI wait "Couldn't reach your server" 30 >> "$OUT/log.txt" || fail "Calendar's page never said it couldn't reach the server"
$UI gone "Loading" >> "$OUT/log.txt" || fail "Calendar's page still says Loading… after its calls failed"
$UI wait "Calendar. " 5 >> "$OUT/log.txt" || fail "Calendar's page lost its header card"
shot detail-app-unreached
adb reverse "tcp:$PORT" "tcp:$PORT" > /dev/null || fail "adb reverse"
$UI tap-start "Try again" 20 >> "$OUT/log.txt" || fail "no Try again on Calendar's page"
back=no
for _ in $(seq 1 30); do
  if $UI gone "Couldn't reach your server" >> "$OUT/log.txt" && $UI gone "Loading" >> "$OUT/log.txt"; then back=yes; break; fi
  sleep 1
done
[ "$back" = yes ] || fail "Try again didn't bring Calendar's page back"
$UI wait "Calendars, events and saved shifts" 10 >> "$OUT/log.txt" || fail "Calendar's page lost what it keeps after Try again"
say "an app's page without the server: said, with Try again (detail-app-unreached.png)"
adb shell input keyevent BACK
$UI tap "People" 30 >> "$OUT/log.txt" || fail "no People tab"
$UI tap-start "Alex (you)" 20 >> "$OUT/log.txt" || fail "no Alex on the People tab"
# the header card's line is their role and when they joined (0.36.4, A12): "Admin · joined 31 Dec 2026"
$UI wait "joined " 20 >> "$OUT/log.txt" || fail "Alex's page has no header card"
sleep 1
shot detail-person-page
say "a person's page: pictured (detail-person-page.png)"
# their devices, a page of their own (0.36.4, A12)
$UI tap-start "Devices" 20 >> "$OUT/log.txt" || fail "no Devices on Alex's page"
$UI wait "'s devices" 20 >> "$OUT/log.txt" || fail "Alex's devices page didn't open"
sleep 1
shot detail-person-devices
say "a person's devices: pictured (detail-person-devices.png)"
adb shell input keyevent BACK
adb shell input keyevent BACK
# Server health (0.36.4, K5): Home's health card opens it, with its rows in words
$UI tap "Home" 30 >> "$OUT/log.txt" || fail "no Home tab"
# Home last asked while the server was out of reach (the unreached check above): ask again first
$UI tap "Refresh" 20 >> "$OUT/log.txt" || fail "no Refresh on Home"
$UI wait "Everything's in step" 45 >> "$OUT/log.txt" || fail "Home's health card didn't come back once the server was reachable"
$UI tap-start "Everything's in step" 30 >> "$OUT/log.txt" || fail "no health card on Home"
$UI wait "Running" 20 >> "$OUT/log.txt" || fail "Server health didn't open from Home's card"
sleep 1
shot detail-server-health
say "Server health: pictured (detail-server-health.png)"
adb shell input keyevent BACK
# the activity log (0.36.4, A19), from the Server tab
$UI tap "Server" 30 >> "$OUT/log.txt" || fail "no Server tab"
$UI tap-start "Activity log" 20 >> "$OUT/log.txt" || fail "no Activity log on the Server tab"
$UI gone "Loading" >> "$OUT/log.txt" || sleep 3
sleep 1
shot detail-activity
say "the activity log: pictured (detail-activity.png)"
adb shell input keyevent BACK
sleep 1
adb shell pidof "$PKG" > /dev/null || fail "the app stopped"
say "detail pages done"
