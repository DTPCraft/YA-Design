#!/bin/bash
# Opens YA! Design's disk image read-only (without showing it in the Finder) and checks what a
# person would get: the universal app (Apple Silicon and Intel), its signature, version and icon,
# and the shortcut to Applications. It always closes the image again.
#
#   packaging/macos/check-dmg.sh [target/dist/YA-Design-<version>-macOS.dmg]
#
# Where disk images can't be opened (some sandboxes answer «Device not configured») it checks the
# folder that build-dmg.sh put into the image instead, and says so; with CHECK_DMG_STRICT=1 (the
# GitHub build) the image itself must open.
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
DMG="${1:-$(ls -t "$APP"/target/dist/YA-Design-*-macOS.dmg | head -n 1)}"
MNT="$APP/target/dist/macos/mnt"
mkdir -p "$MNT"
if hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$MNT" "$DMG" >/dev/null 2>"$APP/target/dist/macos/attach.log"; then
  trap 'hdiutil detach "$MNT" >/dev/null 2>&1 || hdiutil detach -force "$MNT" >/dev/null 2>&1' EXIT
  ROOT="$MNT"
  echo "Imagen abierta: $(basename "$DMG")"
elif [ "${CHECK_DMG_STRICT:-0}" = 1 ]; then
  echo "No se pudo abrir la imagen: $(tail -n 1 "$APP/target/dist/macos/attach.log")" >&2
  exit 1
else
  ROOT="$APP/target/dist/macos/dmg"
  echo "No se pudo abrir la imagen aquí ($(tail -n 1 "$APP/target/dist/macos/attach.log")): se comprueba la carpeta que se metió en ella."
fi
ok=1
check() { if eval "$2"; then echo "✓ $1"; else echo "✗ $1"; ok=0; fi; }
BUNDLE="$ROOT/YA! Design.app"
BIN="$BUNDLE/Contents/MacOS/YADesign"
check "la app está en la imagen" "[ -d '$BUNDLE' ]"
check "el programa se puede ejecutar" "[ -x '$BIN' ]"
check "lleva Apple Silicon e Intel ($(lipo -archs "$BIN" 2>/dev/null))" "lipo -archs '$BIN' | grep -q arm64 && lipo -archs '$BIN' | grep -q x86_64"
check "la firma es válida" "codesign --verify --strict '$BUNDLE' 2>/dev/null"
check "$("$BIN" --version 2>/dev/null) arranca en este Mac ($(uname -m))" "'$BIN' --version >/dev/null 2>&1"
check "el icono está" "[ -s '$BUNDLE/Contents/Resources/YADesign.icns' ]"
# The Finder opens .presscraft with it and shows their kind and icon: the document types in its
# Info.plist (the owner of its own, an alternative for PDF, SVG, EPS, AI and pictures).
PLIST="$BUNDLE/Contents/Info.plist"
plist() { plutil -extract "$1" raw -o - "$PLIST" 2>/dev/null; }
check "sabe abrir sus documentos .presscraft (tipo propio, editor y propietario)" "[ \"\$(plist CFBundleDocumentTypes.0.LSItemContentTypes.0)\" = app.yadesign.document ] && [ \"\$(plist CFBundleDocumentTypes.0.CFBundleTypeRole)\" = Editor ] && [ \"\$(plist CFBundleDocumentTypes.0.LSHandlerRank)\" = Owner ]"
check "el tipo «Documento de YA! Design» (.presscraft) está declarado para el sistema" "[ \"\$(plist UTExportedTypeDeclarations.0.UTTypeIdentifier)\" = app.yadesign.document ] && [ \"\$(plist 'UTExportedTypeDeclarations.0.UTTypeTagSpecification.public\\.filename-extension.0')\" = presscraft ] && [ \"\$(plist UTExportedTypeDeclarations.0.UTTypeDescription)\" = 'Documento de YA! Design' ]"
check "ofrece PDF, SVG, EPS, AI e imágenes como alternativas de «Abrir con»" "[ \"\$(plist CFBundleDocumentTypes.1.LSHandlerRank)\" = Alternate ] && grep -q com.adobe.pdf '$PLIST' && grep -q public.svg-image '$PLIST' && grep -q com.adobe.illustrator.ai-image '$PLIST' && grep -q public.png '$PLIST'"
check "el icono de los documentos está" "[ -s '$BUNDLE/Contents/Resources/YADesignDocument.icns' ]"
# The layered icon (light, dark, tinted and clear on macOS 26), when the Mac that built it had
# Xcode's actool: named in the Info.plist, with its dark look inside.
if [ -f "$BUNDLE/Contents/Resources/Assets.car" ]; then
  check "icono por capas con su versión oscura" "/usr/libexec/PlistBuddy -c 'Print :CFBundleIconName' '$BUNDLE/Contents/Info.plist' | grep -q YADesign && assetutil --info '$BUNDLE/Contents/Resources/Assets.car' | grep -q NSAppearanceNameDarkAqua"
fi
check "el acceso a Aplicaciones apunta a /Applications" "[ \"\$(readlink '$ROOT/Aplicaciones')\" = /Applications ]"
if [ "$ok" = 1 ]; then echo "Todo bien."; else echo "Hay problemas."; exit 1; fi
