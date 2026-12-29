#!/bin/bash
# YA! Design for iPhone and iPad (ARM64, iOS and iPadOS 15 or later), from a Mac with Xcode: the
# app package target/dist/YA-Design-<version>-iOS.ipa.
#
#   packaging/ipados/build-ipa.sh             builds it first
#   packaging/ipados/build-ipa.sh --no-build  uses the program already built
#
# It carries an ad-hoc signature: AltStore, Sideloadly or TrollStore install it on an iPhone or
# iPad, and Xcode or Apple Configurator with an Apple account (the free one works for your own
# devices); the App Store needs Apple's developer account.
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "No encuentro Rust (cargo). Instálalo desde https://rustup.rs" >&2; exit 1; }
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
TARGET=aarch64-apple-ios
BIN="target/$TARGET/release/YADesign"
# The oldest system it opens on, the same for the program and for its Info.plist.
IPHONEOS_DEPLOYMENT_TARGET="$(/usr/libexec/PlistBuddy -c 'Print :MinimumOSVersion' packaging/ipados/Info.plist)"
export IPHONEOS_DEPLOYMENT_TARGET

if [ "${1:-}" != "--no-build" ]; then
  xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1 || { echo "Falta el SDK de iPhone y iPad: instala Xcode." >&2; exit 1; }
  rustup target add "$TARGET" >/dev/null 2>&1 || true
  cargo build --release --target "$TARGET"
fi
[ -f "$BIN" ] || { echo "Falta $BIN: compílalo primero (sin --no-build)." >&2; exit 1; }

WORK="$APP/target/dist/ios"
rm -rf "$WORK"
BUNDLE="$WORK/Payload/YA! Design.app"
mkdir -p "$BUNDLE"
cp "$BIN" "$BUNDLE/YADesign"
chmod 755 "$BUNDLE/YADesign"
cp packaging/ipados/Info.plist "$BUNDLE/Info.plist"
# iOS wants up to three numbers here (0.3.0, not 0.3.0-beta).
NUMBER="${VERSION%%[-+]*}"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $NUMBER" -c "Set :CFBundleVersion $NUMBER" "$BUNDLE/Info.plist"
plutil -lint "$BUNDLE/Info.plist" >/dev/null
printf 'APPL????' > "$BUNDLE/PkgInfo"
# The icon at the sizes its Info.plist names (iPhone 60 points at 2x and 3x, iPad 76 and 83.5
# points at 2x), scaled by macOS from YA! Design's own icon (`YADesign --write-icons` draws it:
# yadesign-ios-1024.png, kept here as AppIcon-1024.png).
for spec in "40 AppIcon20x20@2x.png" "60 AppIcon20x20@3x.png" "58 AppIcon29x29@2x.png" "87 AppIcon29x29@3x.png" \
  "80 AppIcon40x40@2x.png" "120 AppIcon40x40@3x.png" "120 AppIcon60x60@2x.png" "180 AppIcon60x60@3x.png" \
  "20 AppIcon20x20~ipad.png" "40 AppIcon20x20@2x~ipad.png" "29 AppIcon29x29~ipad.png" "58 AppIcon29x29@2x~ipad.png" \
  "40 AppIcon40x40~ipad.png" "80 AppIcon40x40@2x~ipad.png" "76 AppIcon76x76~ipad.png" "152 AppIcon76x76@2x~ipad.png" \
  "167 AppIcon83.5x83.5@2x~ipad.png"; do
  set -- $spec
  sips -z "$1" "$1" packaging/ipados/AppIcon-1024.png --out "$BUNDLE/$2" >/dev/null
done
# The icon's dark look: for iOS and iPadOS 18 and later, AppIcon-Dark-1024.png beside the light one
# in an asset catalog; for iOS 26, the layered icon (assets/YADesign.icon, as the Mac's), from which
# the system makes its dark and tinted looks. Xcode's actool compiles them when this Mac has iOS's
# simulator runtime (both, else each alone); without it, the pictures above are the icon.
ACT="$WORK/actool"
CAT="$ACT/Iconos.xcassets"
mkdir -p "$CAT/YADesign.appiconset"
cp packaging/ipados/AppIcon-1024.png "$CAT/YADesign.appiconset/claro.png"
cp packaging/ipados/AppIcon-Dark-1024.png "$CAT/YADesign.appiconset/oscuro.png"
printf '{ "info" : { "author" : "xcode", "version" : 1 } }\n' > "$CAT/Contents.json"
cat > "$CAT/YADesign.appiconset/Contents.json" <<'JSON'
{
  "images" : [
    { "filename" : "claro.png", "idiom" : "universal", "platform" : "ios", "size" : "1024x1024" },
    { "appearances" : [ { "appearance" : "luminosity", "value" : "dark" } ], "filename" : "oscuro.png", "idiom" : "universal", "platform" : "ios", "size" : "1024x1024" }
  ],
  "info" : { "author" : "xcode", "version" : 1 }
}
JSON
# One try: its output folder, then what it compiles.
icons_try() {
  local out="$1"
  shift
  mkdir -p "$out"
  xcrun actool --compile "$out" --platform iphoneos --minimum-deployment-target "$IPHONEOS_DEPLOYMENT_TARGET" --app-icon YADesign \
    --target-device iphone --target-device ipad --output-partial-info-plist "$out/partial.plist" "$@" >"$out/actool.log" 2>&1 && [ -f "$out/Assets.car" ]
}
CAR=""
if icons_try "$ACT/ambos" assets/YADesign.icon "$CAT"; then
  CAR="$ACT/ambos/Assets.car" WHAT="oscuro (iOS 18) y por capas (iOS 26)"
elif icons_try "$ACT/capas" assets/YADesign.icon; then
  CAR="$ACT/capas/Assets.car" WHAT="por capas (iOS 26)"
elif icons_try "$ACT/oscuro" "$CAT"; then
  CAR="$ACT/oscuro/Assets.car" WHAT="oscuro (iOS 18)"
fi
if [ -n "$CAR" ]; then
  cp "$CAR" "$BUNDLE/Assets.car"
  /usr/libexec/PlistBuddy -c "Set :CFBundleIcons:CFBundlePrimaryIcon:CFBundleIconName YADesign" -c "Set :CFBundleIcons~ipad:CFBundlePrimaryIcon:CFBundleIconName YADesign" "$BUNDLE/Info.plist"
  echo "Icono $WHAT incluido."
else
  echo "actool no pudo compilar los iconos oscuros; quedan los PNG ($(tail -n 1 "$ACT/ambos/actool.log"))."
fi
# Its documents' icon (the Info.plist names it for .presscraft), from yadesign-document-1024.png
# (kept here as DocumentIcon-1024.png).
for spec in "64 DocumentIcon64.png" "128 DocumentIcon64@2x.png" "320 DocumentIcon320.png" "640 DocumentIcon320@2x.png"; do
  set -- $spec
  sips -z "$1" "$1" packaging/ipados/DocumentIcon-1024.png --out "$BUNDLE/$2" >/dev/null
done

codesign --force --sign - "$BUNDLE"
codesign --verify --strict "$BUNDLE"

IPA="$APP/target/dist/YA-Design-$VERSION-iOS.ipa"
rm -f "$IPA"
(cd "$WORK" && zip -qry "$IPA" Payload)
echo "Listo: $IPA ($(du -h "$IPA" | cut -f1))"
