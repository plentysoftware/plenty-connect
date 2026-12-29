#!/bin/sh
# The family apps' test server image answers the way start-node.mjs needs (0.36.0): its /app/plenty-connect, copied
# out and run here as `test-server`, is listening within 25 seconds (Plenty Core's app-restore.yml and
# app-household.yml wait that long), says <version> in its health, and has the fixtures (/__test/clock answers).
# Usage: tools/fixtures-check.sh <image> <version> [port]
set -eu
image="$1"; want="$2"; port="${3:-18997}"
dir=$(mktemp -d)
id=$(docker create "$image")
docker cp "$id:/app/plenty-connect" "$dir/plenty-connect" > /dev/null
docker rm "$id" > /dev/null
chmod 755 "$dir/plenty-connect"
cd "$dir"
PLENTY_TEST_FIXTURES=1 NODE_ENV=test ./plenty-connect test-server "$port" > server.log 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
up=""
for i in $(seq 1 50); do
  if curl -sf "http://127.0.0.1:$port/api/v1/health" > health.json; then up=1; break; fi
  sleep 0.5
done
[ -n "$up" ] || { echo "fixtures-check: $image's test server wasn't listening within 25 s"; cat server.log; exit 1; }
grep -q "\"version\":\"$want\"" health.json || { echo "fixtures-check: health doesn't say $want:"; cat health.json; exit 1; }
curl -sf "http://127.0.0.1:$port/__test/clock" | grep -q '"now"' || { echo "fixtures-check: no /__test/ fixtures"; cat server.log; exit 1; }
echo "fixtures-check: $image runs test-server, says $want, and has its fixtures"
