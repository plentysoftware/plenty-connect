#!/bin/sh
# Refuses any tag for the family apps' test server image (tools/fixtures.Dockerfile) but :fixtures and
# :fixtures-<version>, and only when it is built from that version's tag (0.36.0). Never :latest, a version tag
# (households update from those) or :test (the test server's). Usage:
#   tools/fixtures-tag-guard.sh <source tag, like v0.36.0> <tag> [<tag> ...]   (exit 1 on the first one not allowed)
set -eu
[ "$#" -gt 1 ] || { echo "fixtures-tag-guard: give the source tag and at least one image tag" >&2; exit 1; }
src="$1"; shift
if ! printf '%s' "$src" | grep -Eqx 'v[0-9]+\.[0-9]+\.[0-9]+'; then
  echo "fixtures-tag-guard: refused: built from $src, not a version tag like v0.36.0" >&2; exit 1
fi
r=ghcr.io/plentysoftware/plenty-connect
for t in "$@"; do
  case "$t" in
    "$r:fixtures"|"$r:fixtures-${src#v}") ;;
    *) echo "fixtures-tag-guard: refused $t (only $r:fixtures and $r:fixtures-${src#v} from $src)" >&2; exit 1 ;;
  esac
done
echo "fixtures-tag-guard: allowed from $src: $*"
