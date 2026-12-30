#!/bin/bash
# Names the next build in BUILD.txt (asked for on 2026-12-29, as in YA! Font and YA! Box): the stage
# letter (A Alfa, B Beta, R release candidate, F the final version; it stays as it is unless one is
# given), today's date and the day's count, 1 for a day's first build, then 2, 3…: A20261229-1,
# A20261229-2, A20261230-1… packaging/macos/install-app.sh calls it before each build it installs.
#
#   packaging/next-build.sh       the next build, in the same stage
#   packaging/next-build.sh B     the next build, now in Beta
set -euo pipefail
APP="$(cd "$(dirname "$0")/.." && pwd)"
cd "$APP"
OLD="$(tr -d ' \r\n' < BUILD.txt 2>/dev/null || true)"
STAGE="${1:-${OLD:0:1}}"
STAGE="${STAGE:-A}"
case "$STAGE" in
  A|B|R|F) ;;
  *) echo "Etapa desconocida: $STAGE (A Alfa, B Beta, R candidata, F final)." >&2; exit 1 ;;
esac
TODAY="$(date +%Y%m%d)"
COUNT=1
if [ "${OLD:1:8}" = "$TODAY" ] && [[ "${OLD#*-}" =~ ^[0-9]+$ ]]; then
  COUNT=$(( ${OLD#*-} + 1 ))
fi
echo "$STAGE$TODAY-$COUNT" > BUILD.txt
echo "Build: $STAGE$TODAY-$COUNT"
