#!/bin/bash
# YA! Design installed on this Mac (asked for on 2026-12-29: every round of work ends with YA!
# Design in Applications, in place of the one there, as YA! Font and YA! Box do): the build moves
# on (packaging/next-build.sh), YA! Design is built for this Mac's processor and put together as
# the app exactly as for the disk image (build-dmg.sh --this-mac), and copied over
# /Applications/YA! Design.app. A YA! Design open from there is asked to quit first (a program
# can't be replaced while it runs).
#
#   packaging/macos/install-app.sh          the next build, built and installed
#   packaging/macos/install-app.sh --same   the build BUILD.txt names now (to install it again)
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
[ "${1:-}" = "--same" ] || bash packaging/next-build.sh
bash packaging/macos/build-dmg.sh --this-mac
SRC="$APP/target/dist/macos/YA! Design.app"
DEST="/Applications/YA! Design.app"

# The YA! Design running from Applications quits first.
if pgrep -f "$DEST/Contents/MacOS/" >/dev/null 2>&1; then
  osascript -e 'tell application id "app.yadesign" to quit' >/dev/null 2>&1 || true
  for _ in $(seq 1 20); do
    pgrep -f "$DEST/Contents/MacOS/" >/dev/null 2>&1 || break
    sleep 0.5
  done
fi
# Copied over the app there: every file of the new one replaces the old one's (the app keeps the
# same files from one build to the next, so nothing of the old one stays; the signature check
# below would say so).
ditto "$SRC" "$DEST"
codesign --verify --strict "$DEST"
# The Finder and the Dock learn of the new icons and document types.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$DEST" >/dev/null 2>&1 || true
touch "$DEST"
echo "Instalada: $DEST — $("$DEST/Contents/MacOS/YADesign" --version)"
