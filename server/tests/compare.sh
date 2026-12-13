#!/bin/sh
# The comparison (the move to Rust, step 15): the whole black-box suite against the Node test server and against the
# Rust test server, every call and answer recorded (PLENTY_RECORD, PLENTY_RECORD_WEB), then Plenty Core's comparison
# tool says where the answers differ (times and random values set aside). Run from the repo, after `cargo build`.
# Usage: server/tests/compare.sh [path to plenty-core] (default ../plenty-core-connect, then ../plenty-core)
set -eu
CORE="${1:-}"
[ -n "$CORE" ] || for c in ../plenty-core-connect ../plenty-core; do [ -f "$c/tools/compare/compare.mjs" ] && CORE="$c" && break; done
[ -f "$CORE/tools/compare/compare.mjs" ] || { echo "compare: can't find plenty-core's tools/compare" >&2; exit 2; }
OUT="$(mktemp -d)"
run() { # $1 name, $2 port, then the server's command
  name="$1"; port="$2"; shift 2
  PLENTY_TEST_FIXTURES=1 NODE_ENV=test "$@" > "$OUT/$name.log" 2>&1 &
  pid=$!
  for i in $(seq 1 100); do curl -fs "http://127.0.0.1:$port/api/v1/health" > /dev/null 2>&1 && break; sleep 0.2; done
  PLENTY_TEST_URL="http://127.0.0.1:$port" PLENTY_RECORD="$OUT/$name" PLENTY_RECORD_WEB=1 \
    node --disable-warning=ExperimentalWarning --test --test-concurrency=1 --test-timeout=120000 "test/*.test.mjs" > "$OUT/$name.tests" 2>&1 || true
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  echo "$name: $(grep -E '^# (pass|fail)' "$OUT/$name.tests" | tr '\n' ' ')"
}
run node 18986 node --disable-warning=ExperimentalWarning test/blackbox/start-node.mjs 18986
run rust 18987 ./server/target/debug/plenty-connect test-server 18987
status=0
node "$CORE/tools/compare/compare.mjs" "$OUT/node" "$OUT/rust" --ignore server/tests/compare-ignore.json || status=$?
echo "transcripts: $OUT"
exit $status
