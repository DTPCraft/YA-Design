#!/bin/bash
# Installs YA! Design's .deb (as root), checks that it kept the program made for this computer's
# processor, linked it as «yadesign», added it to the applications menu and that it starts; then
# removes it and checks nothing is left.
#
#   sudo packaging/linux/check-deb.sh [target/dist/yadesign_<version>_all.deb]
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
DEB="${1:-$(ls -t "$APP"/target/dist/yadesign_*_all.deb | head -n 1)}"
# apt installs a file only when its path has a folder in it.
case "$DEB" in /*) ;; *) DEB="$PWD/$DEB" ;; esac
ARCH="$(dpkg --print-architecture)"
case "$ARCH" in amd64) OTHER=arm64 WANT=62 ;; arm64) OTHER=amd64 WANT=183 ;; *) echo "Equipo $ARCH: YA! Design no se instala aquí." >&2; exit 1 ;; esac
export DEBIAN_FRONTEND=noninteractive
apt-get install -y --no-install-recommends "$DEB" >/dev/null

ok=1
check() { if eval "$2"; then echo "✓ $1"; else echo "✗ $1"; ok=0; fi; }
KEPT="/usr/lib/yadesign/$ARCH/YADesign"
# The processor an ELF program is for: e_machine, 62 for x86-64 and 183 for ARM64.
MACHINE="$(od -An -tu2 -j18 -N2 "$KEPT" 2>/dev/null | tr -d ' ')"
check "equipo $ARCH: se conserva su programa ($KEPT)" "[ -x '$KEPT' ] && [ '$MACHINE' = '$WANT' ]"
check "el programa de $OTHER se quitó" "[ ! -e /usr/lib/yadesign/$OTHER/YADesign ]"
check "«yadesign» abre ese programa" "[ \"\$(readlink -f /usr/bin/yadesign)\" = '$KEPT' ]"
check "está en el menú de aplicaciones, con su icono" "[ -f /usr/share/applications/yadesign.desktop ] && [ -f /usr/share/icons/hicolor/256x256/apps/yadesign.png ]"
check "sus documentos (.presscraft) tienen tipo e icono propios" "[ -f /usr/share/mime/packages/yadesign.xml ] && [ -f /usr/share/icons/hicolor/256x256/mimetypes/application-x-presscraft.png ] && grep -q 'application/x-presscraft' /usr/share/applications/yadesign.desktop"
check "iconos en todos los tamaños de las vistas (16 a 512) y escalables" "(for n in 16 22 24 32 48 64 96 128 256 512; do [ -f /usr/share/icons/hicolor/\${n}x\${n}/apps/yadesign.png ] && [ -f /usr/share/icons/hicolor/\${n}x\${n}/mimetypes/application-x-presscraft.png ] || exit 1; done) && [ -f /usr/share/icons/hicolor/scalable/apps/yadesign.svg ] && [ -f /usr/share/icons/hicolor/scalable/mimetypes/application-x-presscraft.svg ]"
VERSION_TEXT="$(yadesign --version 2>/dev/null || true)"
check "arranca: ${VERSION_TEXT:-no}" "[ -n \"\$VERSION_TEXT\" ]"

apt-get remove -y yadesign >/dev/null
check "al desinstalarlo no queda nada" "[ ! -e /usr/bin/yadesign ] && [ ! -e /usr/lib/yadesign ]"
if [ "$ok" = 1 ]; then echo "Todo bien."; else echo "Hay problemas."; exit 1; fi
