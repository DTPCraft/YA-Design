#!/bin/bash
# YA! Design for the Mac: builds it for Apple Silicon and for Intel, joins both into one universal
# app (each Mac runs the half made for its processor by itself) and puts it in a disk image with a
# shortcut to Applications: target/dist/YA-Design-<version>-macOS.dmg.
#
#   packaging/macos/build-dmg.sh             builds both versions first
#   packaging/macos/build-dmg.sh --no-build  uses the ones already built
#   packaging/macos/build-dmg.sh --this-mac  only the version for this Mac's processor (quicker,
#                                            to install it here; can go with --no-build)
#
# Signing: with APPLE_SIGNING_IDENTITY (a "Developer ID Application: …" certificate in the
# keychain) the app is signed with it; otherwise it gets an ad-hoc signature, which every Mac
# needs to open it at all, and macOS asks once before opening it (README.md, «Instaladores»).
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
BUILD=1
TARGETS="aarch64-apple-darwin x86_64-apple-darwin"
for arg in "$@"; do
  case "$arg" in
    --no-build) BUILD=0 ;;
    --this-mac) TARGETS="$(rustc -vV | sed -n 's/^host: //p')" ;;
  esac
done

if [ "$BUILD" = 1 ]; then
  for t in $TARGETS; do
    rustup target add "$t" >/dev/null 2>&1 || true
    cargo build --release --target "$t"
  done
fi
PROGRAMS=()
for t in $TARGETS; do
  b="target/$t/release/YADesign"
  [ -x "$b" ] || { echo "Falta $b: compílalo primero (sin --no-build)." >&2; exit 1; }
  PROGRAMS+=("$b")
done

WORK="$APP/target/dist/macos"
rm -rf "$WORK"
BUNDLE="$WORK/YA! Design.app"
mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources"

# One program with both processors inside (or this Mac's alone, with --this-mac).
lipo -create -output "$BUNDLE/Contents/MacOS/YADesign" "${PROGRAMS[@]}"
echo "Programa: $(lipo -archs "$BUNDLE/Contents/MacOS/YADesign")"

# The icon, drawn by YA! Design itself at every size the Mac uses (it writes the .icns too:
# `iconutil` refuses every icon set on macOS 26), and the icon the Finder shows for its documents.
ICONS="$WORK/icons"
"$BUNDLE/Contents/MacOS/YADesign" --write-icons "$ICONS"
cp "$ICONS/yadesign.icns" "$BUNDLE/Contents/Resources/YADesign.icns"
cp "$ICONS/yadesign-document.icns" "$BUNDLE/Contents/Resources/YADesignDocument.icns"
# The layered icon (YADesign.icon): from it macOS 26 makes the icon's dark, tinted and clear looks
# by itself. Compiled by Xcode's actool into Assets.car (its .icns is left aside: the one above,
# for older systems, is YA! Design's own).
LAYERED=0
if xcrun --find actool >/dev/null 2>&1; then
  ACT="$WORK/actool"
  mkdir -p "$ACT"
  if xcrun actool --compile "$ACT" --platform macosx --minimum-deployment-target 10.15 --app-icon YADesign \
      --output-partial-info-plist "$ACT/partial.plist" "$ICONS/YADesign.icon" >"$ACT/actool.log" 2>&1 && [ -f "$ACT/Assets.car" ]; then
    cp "$ACT/Assets.car" "$BUNDLE/Contents/Resources/Assets.car"
    LAYERED=1
    echo "Icono por capas: claro, oscuro, tintado y transparente (macOS 26)."
  else
    echo "actool no pudo compilar el icono por capas; queda el .icns ($(tail -n 1 "$ACT/actool.log"))."
  fi
fi

# The Info.plist is assets/macos-Info.plist, the same text the program writes into the bundle it
# makes beside itself (src/macbundle.rs): it names YA! Design as the app for its own documents
# (.presscraft, «Documento de YA! Design») and, as other choices of «Abrir con», for PDF, SVG, EPS,
# AI and pictures, so the Finder opens them with it and shows their kind and icon.
sed "s/@VERSION@/$VERSION/g" "$APP/assets/macos-Info.plist" > "$BUNDLE/Contents/Info.plist"
# With the layered icon, the system reads it by its name in Assets.car.
if [ "$LAYERED" = 1 ]; then
  /usr/libexec/PlistBuddy -c "Add :CFBundleIconName string YADesign" "$BUNDLE/Contents/Info.plist"
fi
plutil -lint "$BUNDLE/Contents/Info.plist" >/dev/null

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$BUNDLE"
  echo "Firmada con: $APPLE_SIGNING_IDENTITY"
else
  codesign --force --sign - "$BUNDLE"
  echo "Firma local (ad hoc): macOS preguntará una vez antes de abrirla."
fi
codesign --verify --strict "$BUNDLE"

# The disk image: the app and a shortcut to Applications, to drag it there.
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
cp -R "$BUNDLE" "$STAGE/"
ln -s /Applications "$STAGE/Aplicaciones"
DMG="$APP/target/dist/YA-Design-$VERSION-macOS.dmg"
rm -f "$DMG"
made=0
# hdiutil sometimes answers «Resource busy» for a moment (it happens on GitHub's Macs): retry.
for attempt in 1 2 3; do
  if hdiutil create -volname "YA! Design $VERSION" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null 2>"$WORK/hdiutil.log"; then
    made=1
    break
  fi
  sleep 3
done
if [ "$made" = 0 ]; then
  # Where disk images can't be attached (some sandboxes answer «Device not configured»): the file
  # system is written straight into an image, which is then compressed.
  echo "hdiutil create no pudo ($(tail -n 1 "$WORK/hdiutil.log")); se crea con makehybrid."
  hdiutil makehybrid -hfs -hfs-volume-name "YA! Design $VERSION" -default-volume-name "YA! Design $VERSION" -o "$WORK/raw.dmg" "$STAGE" >/dev/null
  hdiutil convert "$WORK/raw.dmg" -format UDZO -o "$DMG" >/dev/null
  rm -f "$WORK/raw.dmg"
fi
echo "Listo: $DMG ($(du -h "$DMG" | cut -f1))"
