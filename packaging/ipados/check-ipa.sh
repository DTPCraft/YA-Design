#!/bin/bash
# Opens YA! Design's iPhone and iPad package in a temporary folder and checks what a phone or
# tablet would get: the app inside Payload, its program for ARM64 iPhones and iPads, the name,
# version and oldest system in its Info.plist (the program's own), the launch screen that gives it
# the whole screen, the icons at their sizes and the signature.
#
#   packaging/ipados/check-ipa.sh [target/dist/YA-Design-<version>-iOS.ipa]
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
IPA="${1:-$(ls -t "$APP"/target/dist/YA-Design-*-iOS.ipa | head -n 1)}"
SHORT="$(cd "$APP" && . packaging/version.sh && printf '%s' "$SHORT")"
BUILD_NUMBER="$(cd "$APP" && . packaging/version.sh && printf '%s' "$BUILD_NUMBER")"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/yadesign-ipa.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
unzip -q "$IPA" -d "$TMP"
echo "Paquete: $(basename "$IPA") ($(du -h "$IPA" | cut -f1))"

ok=1
check() {
  local what="$1"
  shift
  if "$@" >/dev/null 2>&1; then echo "✓ $what"; else echo "✗ $what"; ok=0; fi
}
BUNDLE="$TMP/Payload/YA! Design.app"
BIN="$BUNDLE/YADesign"
PLIST="$BUNDLE/Info.plist"
get() { /usr/libexec/PlistBuddy -c "Print :$1" "$PLIST" 2>/dev/null || true; }
build_field() { { otool -l "$BIN" 2>/dev/null || true; } | awk -v f="$1" '/LC_BUILD_VERSION/ { on = 1 } on && $1 == f { print $2; exit }'; }
at_most() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$2" ]; }
pixels() { sips -g pixelWidth "$1" 2>/dev/null | awk '/pixelWidth/ { print $2 }'; }

check "solo la carpeta Payload en el paquete" [ -z "$(unzip -Z1 "$IPA" | grep -v '^Payload/')" ]
check "la app está en Payload" [ -d "$BUNDLE" ]
check "el programa se puede ejecutar" [ -x "$BIN" ]
check "el programa es ARM64 ($(lipo -archs "$BIN" 2>/dev/null))" [ "$(lipo -archs "$BIN" 2>/dev/null)" = arm64 ]
# 2 is iOS (iPhone and iPad) in the program's build record; 1 would be the Mac.
check "el programa es para iPhone y iPad" [ "$(build_field platform)" = 2 ]
check "Info.plist correcto" plutil -lint "$PLIST"
check "se llama YA! Design (app.yadesign)" [ "$(get CFBundleIdentifier)/$(get CFBundleExecutable)/$(get CFBundleDisplayName)" = "app.yadesign/YADesign/YA! Design" ]
check "versión $(get CFBundleShortVersionString) y build $(get CFBundleVersion) (Cargo.toml y BUILD.txt)" [ "$(get CFBundleShortVersionString)/$(get CFBundleVersion)" = "$SHORT/$BUILD_NUMBER" ]
MIN="$(get MinimumOSVersion)"
MINOS="$(build_field minos)"
check "abre desde iOS $MIN (el programa pide iOS ${MINOS:-?})" at_most "${MINOS:-99}" "$MIN"
check "pantalla de inicio: usa la pantalla entera" /usr/libexec/PlistBuddy -c "Print :UILaunchScreen" "$PLIST"
check "iPhone y iPad" [ "$(get UIDeviceFamily | tr -d ' \n')" = "Array{12}" ]
for spec in "40 AppIcon20x20@2x.png" "60 AppIcon20x20@3x.png" "58 AppIcon29x29@2x.png" "87 AppIcon29x29@3x.png" \
  "80 AppIcon40x40@2x.png" "120 AppIcon40x40@3x.png" "120 AppIcon60x60@2x.png" "180 AppIcon60x60@3x.png" \
  "20 AppIcon20x20~ipad.png" "40 AppIcon20x20@2x~ipad.png" "29 AppIcon29x29~ipad.png" "58 AppIcon29x29@2x~ipad.png" \
  "40 AppIcon40x40~ipad.png" "80 AppIcon40x40@2x~ipad.png" "76 AppIcon76x76~ipad.png" "152 AppIcon76x76@2x~ipad.png" \
  "167 AppIcon83.5x83.5@2x~ipad.png"; do
  set -- $spec
  check "icono $2 de $1 px" [ "$(pixels "$BUNDLE/$2")" = "$1" ]
done
# The layered icon (iOS 26: light, dark and tinted), when the Mac that built it could compile it.
if [ -f "$BUNDLE/Assets.car" ]; then
  check "icono por capas con su versión oscura" sh -c "assetutil --info '$BUNDLE/Assets.car' | grep -qi dark"
fi
for spec in "64 DocumentIcon64.png" "128 DocumentIcon64@2x.png" "320 DocumentIcon320.png" "640 DocumentIcon320@2x.png"; do
  set -- $spec
  check "icono de documentos $2 de $1 px" [ "$(pixels "$BUNDLE/$2")" = "$1" ]
done
check "sus documentos (.presscraft) son tipo propio" [ "$(get UTExportedTypeDeclarations:0:UTTypeIdentifier)" = app.yadesign.document ]
check "la firma es válida" codesign --verify --strict "$BUNDLE"
if [ "$ok" = 1 ]; then echo "Todo bien."; else echo "Hay problemas."; exit 1; fi
