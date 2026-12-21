#!/usr/bin/env bash
# Before Plenty Core's screens walk (app.yml's screens job), with the debug app installed and not yet started:
#   1. screenshots allowed for the made-up person (household.sh's allow_screenshots), so the pictures aren't black;
#   2. Android's "isn't responding" dialogs kept off the emulator (household.sh's quiet_system_dialogs);
#   3. the app joined to the test household by its join link: opened as the app's own link, Join (scrolled to on a
#      small screen), then "Got it". The walk then starts on Home.
# The walk's own join step (PLENTY_SCREENS_JOIN) taps Join where Android is told it is, which on the emulator's small
# screen is below the end of the page, so the tap landed on nothing (App run 50732596483); this joins the same way a
# person would, and fails the check if the app doesn't join.
# The test server is on this computer at PORT; the emulator reaches it at 127.0.0.1 through adb reverse.
# Usage: app/tests/screens-join.sh <join link> <port>
set -u
LINK=$1
PORT=$2
OUT=${OUT:-screens-out}
. "$(dirname "$0")/household.sh"
mkdir -p "$OUT"
adb reverse "tcp:$PORT" "tcp:$PORT" > /dev/null || fail "adb reverse"
quiet_system_dialogs
allow_screenshots "$PKG" || fail "screenshots not allowed"
say "screenshots allowed"
join_by_link "$LINK"
$UI wait "Got it" 60 >> "$OUT/log.txt" || fail "the app didn't join the test household"
shot joined
$UI tap "Got it" 10 >> "$OUT/log.txt" || fail "no Got it"
say "joined the test household"
