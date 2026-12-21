#!/usr/bin/env bash
# The Connect app's door with the apps already on phones, and joining again after a phone is removed (plan A1's door
# compatibility, S6's and A2's household scenario), on an emulator:
#   1. the new Connect app joins a test server by link;
#   2. Plenty Core 0.33.0's sample app (what every 0.22.0 family app is built on; a debug build with the family's debug
#      key) opens Join Plenty Connect: it must ask the Connect app (status) and offer "Use Plenty Connect?", and Yes
#      must bring a code from the Connect app (code) made for the same person, which joins on Join (no QR);
#   3. the web page removes the whole phone (every app on it, the Connect app too), the Connect app joins again by
#      link, and a fresh install of the sample joins through it on the first try (no QR, no "removed" shown).
# Usage: app/tests/door.sh <new Connect debug APK> <Core 0.33.0 sample APK> <test server binary>
set -u
NEW=$1 SAMPLE=$2 SERVER=$3
OUT=${OUT:-door-out}
PORT=${PORT:-18322}
SPKG=org.plentysoftware.sample.debug
. "$(dirname "$0")/household.sh"

# the sample's first open, up to its Join Plenty Connect, then "Use Plenty Connect?" and Yes
sample_joins() {
  adb shell pm grant "$SPKG" android.permission.POST_NOTIFICATIONS > /dev/null 2>&1
  adb shell monkey -p "$SPKG" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
  for b in "Let's start" "I agree, carry on" "Start fresh"; do
    $UI tap "$b" 30 >> "$OUT/log.txt" || fail "the sample's first open: no $b"
  done
  $UI tap "Join Plenty Connect" 30 >> "$OUT/log.txt" || fail "the sample's first open: no Join Plenty Connect"
  $UI wait "Use Plenty Connect?" 40 >> "$OUT/log.txt" || fail "$1: the sample didn't find the joined Connect app (its door's status)"
  shot "$1-use-plenty-connect"
  $UI gone "removed" >> "$OUT/log.txt" || fail "$1: the sample showed a removal that isn't its own"
  $UI tap "Yes, use Plenty Connect" 20 >> "$OUT/log.txt" || fail "$1: no Yes, use Plenty Connect"
  # Plenty Core 0.33.0 (what the 0.22.0 apps are built on) shows the code it got from the Connect app on its own join
  # page ("Joining The Testers", "This code was made for Alex"), and joins on Join: no QR and no typing (App run
  # 50817178887 found it waiting there)
  $UI wait "This code was made for" 30 >> "$OUT/log.txt" || fail "$1: the sample didn't get a code made for the person from the Connect app"
  $UI tap "Join" 20 >> "$OUT/log.txt" || fail "$1: the sample's join page had no Join"
  for _ in $(seq 1 60); do
    [ "$(devices | grep -vc ' connect ')" -ge 1 ] && break
    sleep 1
  done
  shot "$1-sample-joined"
  [ "$(devices | grep -vc ' connect ')" -ge 1 ] || fail "$1: the sample didn't join through the Connect app's code"
  $UI gone "Scan the QR code" >> "$OUT/log.txt" || fail "$1: the sample fell back to the QR code"
  say "$1: the sample joined through the Connect app"
}

household_up
adb uninstall "$PKG" > /dev/null 2>&1
adb uninstall "$SPKG" > /dev/null 2>&1
adb install "$NEW" > /dev/null || fail "installing the Connect app"
adb install "$SAMPLE" > /dev/null || fail "installing Plenty Core 0.33.0's sample"
for p in "$PKG" "$SPKG"; do allow_screenshots "$p" || say "screenshots not allowed in $p: its pictures will be black"; done
join_by_link "$(invite)"
for _ in $(seq 1 30); do [ "$(devices | grep -c ' connect ')" = 1 ] && break; sleep 1; done
[ "$(devices | grep -c ' connect ')" = 1 ] || fail "the Connect app didn't join"
say "the Connect app joined"

sample_joins door
devices > "$OUT/devices-1.txt"

# the web page removes the whole phone: every app on it comes off, the Connect app too (the Connect app's phone, and
# the sample's, which the web page lists on its own because 0.33.0's sample sends no group)
DEV=$(phone_group)
[ -n "$DEV" ] || fail "no phone to remove"
for D in $(phone_groups); do
  curl "${J[@]}" "${W[@]}" -X DELETE "$B/api/v1/web/devices/$D" >> "$OUT/remove.json" || fail "removing the phone"
done
for _ in $(seq 1 10); do [ -z "$(devices)" ] && break; sleep 1; done
[ -z "$(devices)" ] || fail "the phone's apps are still on the server after Remove"
say "the web page removed the phone"

# the Connect app joins again by link (once), then a fresh sample joins through it first time
join_by_link "$(invite)"
for _ in $(seq 1 30); do [ "$(devices | grep -c ' connect ')" = 1 ] && break; sleep 1; done
[ "$(devices | grep -c ' connect ')" = 1 ] || fail "the Connect app didn't join again by link"
say "the Connect app joined again"
adb uninstall "$SPKG" > /dev/null 2>&1
adb install "$SAMPLE" > /dev/null || fail "installing the sample again"
allow_screenshots "$SPKG" || say "screenshots not allowed in $SPKG: its pictures will be black"
sample_joins rejoin
devices > "$OUT/devices-2.txt"
say "PASSED: 0.33.0's door questions answered; after the phone was removed, one link in Connect and the next app joined first time"
