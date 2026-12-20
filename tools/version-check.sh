#!/bin/sh
# The server's version is raised in one place, server/Cargo.toml (0.35.0, CONN-01). This holds everything else to it:
# Cargo.lock's entry and, on a release, the tag (v0.35.0 = 0.35.0). With --app, the Android app's Cargo files and
# Gradle too (the app's own workflow runs it that way once the app reads its version from Cargo).
# Usage: tools/version-check.sh [--tag v0.35.0] [--app]
set -eu
cd "$(dirname "$0")/.."
tag=""
app=false
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) tag="$2"; shift 2 ;;
    --app) app=true; shift ;;
    *) echo "version check: unknown option $1" >&2; exit 2 ;;
  esac
done
fail=0
say() { echo "version check: $*" >&2; fail=1; }
server=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' server/Cargo.toml | head -1)
[ -n "$server" ] || { echo "version check: no version in server/Cargo.toml" >&2; exit 1; }
echo "$server" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || say "server/Cargo.toml's version isn't like 0.35.0: $server"
lock=$(awk '/^name = "plenty-connect"$/ { getline; print; exit }' server/Cargo.lock | sed 's/^version = "\(.*\)"$/\1/')
[ "$lock" = "$server" ] || say "server/Cargo.lock says $lock, server/Cargo.toml says $server"
if grep -n 'const VERSION: &str = "' server/src/main.rs; then say "server/src/main.rs types its version: use env!(\"CARGO_PKG_VERSION\")"; fi
if [ -n "$tag" ]; then
  [ "${tag#v}" = "$server" ] || say "the tag $tag isn't server/Cargo.toml's $server"
fi
if $app; then
  ws=$(awk '/^\[workspace.package\]/ { f = 1; next } /^\[/ { f = 0 } f && /^version = / { print; exit }' app/Cargo.toml | sed 's/^version = "\(.*\)"$/\1/')
  [ "$ws" = "$server" ] || say "app/Cargo.toml says $ws, server/Cargo.toml says $server"
  grep -Eq '^version(\.workspace)? *= *(true|"'"$server"'")' app/crates/app/Cargo.toml || grep -q '^version.workspace = true' app/crates/app/Cargo.toml \
    || say "app/crates/app/Cargo.toml neither takes the workspace's version nor says $server"
fi
[ "$fail" = 0 ] && echo "version check: $server${tag:+ (tag $tag)} everywhere"
exit "$fail"
