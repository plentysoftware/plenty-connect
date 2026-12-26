#!/bin/sh
# The Rust image as compose.yaml runs it (the move to Rust, step 14): read-only root, /tmp a tmpfs, every capability
# dropped, no new privileges, the data in a folder of its own. Checks it runs as uid 1000, keeps its files 0600 (0700
# folders), answers its health check, can be set up over HTTP, comes back after a restart, and has no test switch.
# Usage: server/tests/image.sh [image] [podman|docker]
set -eu
IMAGE="${1:-plenty-connect-rust:dev}"
RUN="${2:-podman}"
NAME="pc-image-test-$$"
DATA="$(mktemp -d)"
KEYS="$(mktemp -d)"
PORT=18995
fail() { echo "image test: $*" >&2; $RUN logs "$NAME" >&2 2>/dev/null || true; $RUN rm -f "$NAME" > /dev/null 2>&1 || true; exit 1; }
cleanup() { $RUN rm -f "$NAME" > /dev/null 2>&1 || true; for d in "$DATA" "$KEYS"; do $RUN unshare rm -rf "$d" 2>/dev/null || rm -rf "$d"; done; }
trap cleanup EXIT
# podman rootless: uid 1000 in the container is a sub-uid outside, so the folder is handed over inside the namespace
# (and on an SELinux machine such as Fedora the folder is relabelled for the container: ":Z")
VOL="$DATA:/data"
KVOL="$KEYS:/keys"
if [ "$RUN" = podman ]; then podman unshare chown 1000:1000 "$DATA" "$KEYS"; VOL="$DATA:/data:Z"; KVOL="$KEYS:/keys:Z"; else chown 1000:1000 "$DATA" "$KEYS" 2>/dev/null || chmod 777 "$DATA" "$KEYS"; fi
start() {
  $RUN run -d --name "$NAME" -p "127.0.0.1:$PORT:8787" -e TZ=Australia/Brisbane -e PLENTY_REQUIRE_ENCRYPTION=1 \
    -e PLENTY_KEY_DIR=/keys -v "$KVOL" -v "$VOL" --read-only --tmpfs /tmp --security-opt no-new-privileges:true --cap-drop ALL "$IMAGE" > /dev/null
  for i in $(seq 1 100); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" > /dev/null 2>&1 && return 0; sleep 0.2; done
  fail "it didn't answer"
}
start
[ "$($RUN exec "$NAME" id -u)" = 1000 ] || fail "not uid 1000"
$RUN exec "$NAME" /app/plenty-connect health || fail "its health check failed"
# 0.35.0: it says the version it was built as (EXPECT_VERSION: server/Cargo.toml's, or the release tag's)
if [ -n "${EXPECT_VERSION:-}" ]; then
  SAYS="$(curl -fs "http://127.0.0.1:$PORT/api/v1/health" | sed -n 's/.*"version":"\([^"]*\)".*/\1/p')"
  [ "$SAYS" = "$EXPECT_VERSION" ] || fail "its health says version $SAYS, not $EXPECT_VERSION"
fi
$RUN exec "$NAME" /app/pmtiles version > /dev/null || fail "the map tool (pmtiles) doesn't run"
$RUN exec "$NAME" test -f "/app/map-fonts/Noto Sans Regular/0-255.pbf" || fail "the map fonts aren't in the image"
# set up over HTTP (the setup code is in its log)
CODE="$($RUN logs "$NAME" 2>&1 | sed -n 's/.*setup code: \([A-Z0-9-]*\).*/\1/p' | tail -1)"
[ -n "$CODE" ] || fail "no setup code in the log"
JAR="$DATA.cookies"
curl -fs -c "$JAR" -X POST "http://127.0.0.1:$PORT/api/v1/setup" -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:$PORT" \
  -d "{\"setupCode\":\"$CODE\",\"houseName\":\"Image test\",\"yourName\":\"Declan\",\"passphrase\":\"bin night kettle reef\"}" > /dev/null || fail "setup failed"
# its files are its own: 0600 files, 0700 folders
MODES="$($RUN exec "$NAME" stat -c '%a %n' /data/plenty.db /data/keys.json /data/files)"
echo "$MODES" | grep -q '^600 /data/plenty.db$' || fail "plenty.db isn't 0600: $MODES"
echo "$MODES" | grep -q '^600 /data/keys.json$' || fail "keys.json isn't 0600: $MODES"
echo "$MODES" | grep -q '^700 /data/files$' || fail "files isn't 0700: $MODES"
# 0.36.0 (SEC-03): a new server makes its data key in PLENTY_KEY_DIR, 0600, apart from the data folder, and says so
[ "$($RUN exec "$NAME" stat -c '%a' /keys/plenty-data-key)" = 600 ] || fail "the data key isn't in /keys, 0600"
$RUN exec "$NAME" grep -q '"dataKey"' /data/keys.json && fail "the data key is in the data folder too"
$RUN logs "$NAME" 2>&1 | grep -q 'the data key is in /keys/plenty-data-key' || fail "the log doesn't say where the data key is"
# the test switch is refused in a container, even when asked for
$RUN exec -e PLENTY_TEST_FIXTURES=1 "$NAME" /app/plenty-connect test-server 18999 > /dev/null 2>&1 && fail "the test server started in a container"
# the root filesystem is read-only
$RUN exec "$NAME" sh -c 'touch /app/x' > /dev/null 2>&1 && fail "the root filesystem isn't read-only"
# Restock inside: its helper (Node, on a Unix socket in the /tmp tmpfs) starts when it's turned on
curl -fs -b "$JAR" -X PUT "http://127.0.0.1:$PORT/api/v1/web/apps/restock" -H 'Content-Type: application/json' -H "Origin: http://127.0.0.1:$PORT" -d '{"on":true}' > /dev/null || fail "Restock couldn't be turned on"
curl -fs -b "$JAR" "http://127.0.0.1:$PORT/api/v1/web/restock" -H "Origin: http://127.0.0.1:$PORT" | grep -q '"running":true' || fail "Restock didn't start: $(curl -s -b "$JAR" "http://127.0.0.1:$PORT/api/v1/web/restock")"
rm -f "$JAR"
# after a restart it's the same household
$RUN restart "$NAME" > /dev/null
for i in $(seq 1 100); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" > /dev/null 2>&1 && break; sleep 0.2; done
curl -fs "http://127.0.0.1:$PORT/api/v1/about" | grep -q '"Image test"' || fail "the household wasn't there after a restart"
# 0.36.0: the compose.yaml default, Docker named volumes: a new one takes /data's and /keys' owner from the image,
# so it starts with no steps
VOLN="pc-image-vol-$$"
$RUN rm -f "$NAME" > /dev/null
$RUN run -d --name "$NAME" -p "127.0.0.1:$PORT:8787" -e PLENTY_KEY_DIR=/keys -v "$VOLN-data:/data" -v "$VOLN-keys:/keys" \
  --read-only --tmpfs /tmp --cap-drop ALL "$IMAGE" > /dev/null
ok=""; for i in $(seq 1 100); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" > /dev/null 2>&1 && { ok=1; break; }; sleep 0.2; done
[ -n "$ok" ] || fail "it didn't start on new named volumes"
$RUN logs "$NAME" 2>&1 | grep -q 'running as uid 1000' || fail "the log doesn't say which uid it runs as"
$RUN rm -f "$NAME" > /dev/null; $RUN volume rm "$VOLN-data" "$VOLN-keys" > /dev/null 2>&1 || true
# a bind-mounted folder Docker made as root: it stops, saying exactly what to run
ROOTED="$(mktemp -d)"
if [ "$RUN" = podman ]; then podman unshare chown 0:0 "$ROOTED"; RVOL="$ROOTED:/data:Z"; else chown 0:0 "$ROOTED"; RVOL="$ROOTED:/data"; fi
chmod 755 "$ROOTED"
$RUN run -d --name "$NAME" -v "$RVOL" --read-only --tmpfs /tmp --cap-drop ALL "$IMAGE" > /dev/null
for i in $(seq 1 50); do $RUN logs "$NAME" 2>&1 | grep -q 'chown' && break; sleep 0.2; done
SAID="$($RUN logs "$NAME" 2>&1)"
$RUN unshare rm -rf "$ROOTED" 2>/dev/null || rm -rf "$ROOTED"
echo "$SAID" | grep -q 'Run: sudo chown -R 1000:1000 ./data, then restart the server' || fail "a root-owned data folder doesn't say what to run: $SAID"
echo "image test: all good ($IMAGE)"
