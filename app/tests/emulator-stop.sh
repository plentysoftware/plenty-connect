#!/usr/bin/env bash
# A bounded emulator shutdown (0.36.4, from the Later improvements list): started in the background as the emulator
# step's first line, it waits while the emulator is up. Once the emulator has gone from adb (the step's own "emu kill"
# after the script, pass or fail) but its processes are still running 30 seconds later, it stops qemu, netsimd and
# adb itself, so a walk that has finished never sits silent until the job's time limit (Talk 8254d0d sat from
# "OK: killing emulator" to the 90-minute limit). It changes no walk, check or time limit, and never stops an
# emulator that adb can still see.
GRACE=${GRACE:-30}
seen=0
gone=0
while sleep 5; do
  if timeout 10 adb devices 2>/dev/null | grep -qE '^emulator-[0-9]+[[:space:]]+device$'; then
    seen=1
    gone=0
    continue
  fi
  [ "$seen" = 1 ] || continue
  if ! pgrep -f qemu-system > /dev/null && ! pgrep -x netsimd > /dev/null; then
    echo "$(date -u +%T) the emulator stopped by itself"
    exit 0
  fi
  gone=$((gone + 5))
  if [ "$gone" -ge "$GRACE" ]; then
    echo "$(date -u +%T) the emulator left adb ${gone}s ago and is still running: stopping qemu, netsimd and adb"
    pkill -9 -f qemu-system || true
    pkill -9 -x netsimd || true
    timeout 10 adb kill-server || pkill -9 -x adb || true
    exit 0
  fi
done
