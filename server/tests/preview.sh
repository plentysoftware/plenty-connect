#!/bin/sh
# The preview (the move to Rust, step 16): one household's nightly backup, two copies of it, the Node server on one
# and the Rust server on the other, the same calls to both (server/tests/preview.mjs), and Plenty Core's comparison
# tool on the answers. Everything runs in a network of its own with only loopback (unshare): the copies hold the
# household's real Home Assistant, music and calendar settings, and nothing may reach them or anything else.
#
#   server/tests/preview.sh <backup folder (backups/YYYY-MM-DD)> <keys.json> [admin name, default Declan]
#
# The backup and keys.json are only read: they're copied into ~/.cache/plenty-preview-<time>/ first, and that folder
# is removed at the end unless KEEP=1. A known passphrase is set on the copy (through the recovery code, as a
# locked-out admin would), so the calls can sign in; the household's own passphrase is never needed.
set -eu
BACKUP="${1:?a backup folder (backups/YYYY-MM-DD)}"
KEYS="${2:?keys.json}"
NAME="${3:-Declan}"
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
CORE="${CORE:-$REPO/../plenty-core-connect}"
[ -f "$BACKUP/plenty.db" ] || { echo "preview: no plenty.db in $BACKUP" >&2; exit 2; }
[ -f "$KEYS" ] || { echo "preview: no $KEYS" >&2; exit 2; }
[ -x "$REPO/server/target/release/plenty-connect" ] || { echo "preview: build it first (cargo build --release)" >&2; exit 2; }
WORK="$HOME/.cache/plenty-preview-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$WORK/base"
cp "$BACKUP/plenty.db" "$WORK/base/plenty.db"
[ -d "$BACKUP/files" ] && cp -a "$BACKUP/files" "$WORK/base/files" || mkdir -p "$WORK/base/files"
cp "$KEYS" "$WORK/base/keys.json"
chmod 700 "$WORK" "$WORK/base"; chmod 600 "$WORK/base/plenty.db" "$WORK/base/keys.json"
export WORK NAME REPO CORE
status=0
unshare --user --map-root-user --net sh -eu <<'INSIDE' || status=$?
ip link set lo up 2>/dev/null || true
if curl -s -m 3 https://api.github.com > /dev/null 2>&1; then echo "preview: the outside can be reached, so it stops" >&2; exit 1; fi
PASS="preview kettle reef night"
up() { for i in $(seq 1 150); do curl -fs "http://127.0.0.1:$1/api/v1/health" > /dev/null 2>&1 && return 0; sleep 0.2; done; echo "preview: port $1 didn't answer" >&2; return 1; }
export TZ=Australia/Brisbane
# 1. a passphrase the calls know, set on the copy through the recovery code (Node, as a locked-out admin would)
touch "$WORK/base/reset-passphrase"
PORT=18960 DATA_DIR="$WORK/base" node --disable-warning=ExperimentalWarning "$REPO/src/server.mjs" > "$WORK/recovery.log" 2>&1 &
pid=$!
up 18960
for i in $(seq 1 150); do grep -q "RECOVERY CODE" "$WORK/recovery.log" && break; sleep 0.2; done
CODE="$(sed -n 's/.*RECOVERY CODE \([A-Z0-9-]*\).*/\1/p' "$WORK/recovery.log" | tail -1)"
[ -n "$CODE" ] || { echo "preview: no recovery code" >&2; kill $pid; exit 1; }
curl -fs -X POST http://127.0.0.1:18960/api/v1/recover -H 'Content-Type: application/json' -H 'Origin: http://127.0.0.1:18960' \
  -d "{\"recoveryCode\":\"$CODE\",\"name\":\"$NAME\",\"passphrase\":\"$PASS\",\"twoStepOff\":true}" > /dev/null || { echo "preview: the recovery didn't take (is \"$NAME\" an admin's name?)" >&2; kill $pid; exit 1; }
kill $pid; wait $pid 2>/dev/null || true
# 2. two copies of it, one for each server
cp -a "$WORK/base" "$WORK/node"
cp -a "$WORK/base" "$WORK/rust"
PORT=18961 DATA_DIR="$WORK/node" node --disable-warning=ExperimentalWarning "$REPO/src/server.mjs" > "$WORK/node.log" 2>&1 &
npid=$!
PORT=18962 DATA_DIR="$WORK/rust" "$REPO/server/target/release/plenty-connect" > "$WORK/rust.log" 2>&1 &
rpid=$!
up 18961; up 18962
# 3. the same calls to both, and the comparison
status=0
node "$REPO/server/tests/preview.mjs" http://127.0.0.1:18961 http://127.0.0.1:18962 "$WORK/calls" "$NAME" "$PASS" || status=$?
kill $npid $rpid; wait 2>/dev/null || true
[ $status = 0 ] && { node "$CORE/tools/compare/compare.mjs" "$WORK/calls/a" "$WORK/calls/b" --ignore "$REPO/server/tests/compare-ignore.json" || status=$?; }
exit $status
INSIDE
if [ "${KEEP:-0}" = 1 ]; then echo "preview: kept in $WORK"; else rm -rf "$WORK"; fi
exit $status
