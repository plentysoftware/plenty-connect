#!/bin/sh
# The server's release notes for a tag (v0.35.0). The image's tags have no "v" (0.35.0, 0.35, latest), so the pull
# line never carries one (CONN-10: 0.30.x to 0.34.0 said `:v0.34.0`, which doesn't exist).
# Usage: tools/release-notes.sh v0.35.0 > notes.md
set -eu
tag="$1"
v="${tag#v}"
echo "Plenty Connect $v (beta)"
echo
echo '```'
echo "docker pull ghcr.io/plentysoftware/plenty-connect:$v"
echo '```'
echo
echo "Servers set up from the README's compose file update themselves from the Update button on the web page (the"
echo "image is \`:latest\`). To update by hand in the stack's folder:"
echo
echo '```'
echo "docker compose pull && docker compose up -d"
echo '```'
echo
echo "See the README for the compose file, and docs/guide.md for everything else."
echo
echo "This is the Rust server. To go back to the last Node server: ghcr.io/plentysoftware/plenty-connect:node (the same data folder)."
# a note for this release only (.github/release-note.md), when there is one
if [ -f .github/release-note.md ]; then echo; cat .github/release-note.md; fi
