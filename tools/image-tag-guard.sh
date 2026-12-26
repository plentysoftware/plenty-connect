#!/bin/sh
# Refuses any image tag a branch build may not push (0.36.0): only ghcr.io/plentysoftware/plenty-connect:test and
# :test-<commit> are allowed. Real households update from :latest and the version tags, which only release.yml pushes,
# from a version tag. Usage: tools/image-tag-guard.sh <tag> [<tag> ...]  (exit 1 on the first one that isn't allowed)
set -eu
[ "$#" -gt 0 ] || { echo "image-tag-guard: no tags given" >&2; exit 1; }
for t in "$@"; do
  case "$t" in
    ghcr.io/plentysoftware/plenty-connect:test) ;;
    ghcr.io/plentysoftware/plenty-connect:test-*)
      sha="${t#ghcr.io/plentysoftware/plenty-connect:test-}"
      if ! printf '%s' "$sha" | grep -Eqx '[0-9a-f]{7,40}'; then
        echo "image-tag-guard: refused $t (test-<commit> only)" >&2; exit 1
      fi ;;
    *) echo "image-tag-guard: refused $t (a branch image is only ever :test or :test-<commit>)" >&2; exit 1 ;;
  esac
done
echo "image-tag-guard: allowed: $*"
