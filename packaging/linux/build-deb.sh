#!/bin/bash
# YA! Design for Linux (Debian, Ubuntu, Linux Mint, Pop!_OS, Raspberry Pi OS 64-bit…): one .deb for
# 64-bit PCs (amd64) and ARM computers (arm64). It carries both programs; when it's installed it
# sees which one the computer needs, keeps that one, removes the other and adds YA! Design to the
# applications menu: target/dist/yadesign_<version>_all.deb.
#
#   packaging/linux/build-deb.sh             builds both programs first
#   packaging/linux/build-deb.sh --no-build  uses the ones already built
#
# Runs on Debian or Ubuntu with Rust, dpkg-deb and, for the ARM64 half on a PC (or the x64 half on
# an ARM computer), the cross compiler: sudo apt install gcc-aarch64-linux-gnu (or
# gcc-x86-64-linux-gnu).
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
# The version and build (Cargo.toml and BUILD.txt), as YA! Design's About window shows them.
. packaging/version.sh
X64=target/x86_64-unknown-linux-gnu/release/YADesign
ARM=target/aarch64-unknown-linux-gnu/release/YADesign

if [ "${1:-}" != "--no-build" ]; then
  rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu >/dev/null 2>&1 || true
  # The half for the other processor needs its cross linker (the libraries YA! Design draws with
  # are loaded when it starts, so nothing else is needed to build it).
  if [ "$(uname -m)" = x86_64 ]; then
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER:-aarch64-linux-gnu-gcc}"
  else
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER:-x86_64-linux-gnu-gcc}"
  fi
  cargo build --release --target x86_64-unknown-linux-gnu
  cargo build --release --target aarch64-unknown-linux-gnu
fi
for b in "$X64" "$ARM"; do
  [ -x "$b" ] || { echo "Falta $b: compílalo primero (sin --no-build)." >&2; exit 1; }
done

# The oldest system library (glibc) each program asks for: the package asks for at least that.
glibc_of() { readelf -V "$1" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n 1; }
GLIBC="$(printf '%s\n%s\n' "$(glibc_of "$X64")" "$(glibc_of "$ARM")" | sort -V | tail -n 1)"

WORK="$APP/target/dist/linux"
ROOT="$WORK/yadesign"
rm -rf "$WORK"
mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/lib/yadesign/amd64" "$ROOT/usr/lib/yadesign/arm64" \
  "$ROOT/usr/share/applications" "$ROOT/usr/share/doc/yadesign" "$ROOT/usr/share/mime/packages"
install -m 755 "$X64" "$ROOT/usr/lib/yadesign/amd64/YADesign"
install -m 755 "$ARM" "$ROOT/usr/lib/yadesign/arm64/YADesign"

# The icon at every size of the icon theme, drawn by YA! Design itself (with the program this
# computer can run).
case "$(uname -m)" in aarch64 | arm64) HOST="$ARM" ;; *) HOST="$X64" ;; esac
"$HOST" --write-icons "$WORK/icons"
# Every size the menus and the file managers' views use (lists, small to huge icons), and the
# drawing itself (scalable) for any other.
for n in 16 22 24 32 48 64 96 128 256 512; do
  mkdir -p "$ROOT/usr/share/icons/hicolor/${n}x${n}/apps" "$ROOT/usr/share/icons/hicolor/${n}x${n}/mimetypes"
  install -m 644 "$WORK/icons/yadesign-$n.png" "$ROOT/usr/share/icons/hicolor/${n}x${n}/apps/yadesign.png"
  # The icons file managers show for YA! Design's documents (.presscraft) and libraries (.ydl).
  install -m 644 "$WORK/icons/yadesign-document-$n.png" "$ROOT/usr/share/icons/hicolor/${n}x${n}/mimetypes/application-x-presscraft.png"
  install -m 644 "$WORK/icons/yadesign-library-$n.png" "$ROOT/usr/share/icons/hicolor/${n}x${n}/mimetypes/application-x-yadesign-library.png"
done
mkdir -p "$ROOT/usr/share/icons/hicolor/scalable/apps" "$ROOT/usr/share/icons/hicolor/scalable/mimetypes"
install -m 644 "$WORK/icons/yadesign.svg" "$ROOT/usr/share/icons/hicolor/scalable/apps/yadesign.svg"
install -m 644 "$WORK/icons/yadesign-document.svg" "$ROOT/usr/share/icons/hicolor/scalable/mimetypes/application-x-presscraft.svg"
install -m 644 "$WORK/icons/yadesign-library.svg" "$ROOT/usr/share/icons/hicolor/scalable/mimetypes/application-x-yadesign-library.svg"

# YA! Design's documents and libraries as kinds of file of their own: «Documento de YA! Design» and
# «Librería de YA! Design», with their icons, opened with YA! Design.
cat > "$ROOT/usr/share/mime/packages/yadesign.xml" <<'MIME'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-presscraft">
    <comment>YA! Design document</comment>
    <comment xml:lang="es">Documento de YA! Design</comment>
    <icon name="application-x-presscraft"/>
    <generic-icon name="image-x-generic"/>
    <glob pattern="*.presscraft"/>
  </mime-type>
  <mime-type type="application/x-yadesign-library">
    <comment>YA! Design library</comment>
    <comment xml:lang="es">Librería de YA! Design</comment>
    <icon name="application-x-yadesign-library"/>
    <generic-icon name="image-x-generic"/>
    <glob pattern="*.ydl"/>
  </mime-type>
</mime-info>
MIME

cat > "$ROOT/usr/share/applications/yadesign.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=YA! Design
GenericName=Ilustración, maquetación y fotografía
GenericName[en]=Illustration, page layout and photo editing
Comment=Dibuja, maqueta publicaciones y retoca fotos (modos Draw, Form y Pixel)
Comment[en]=Draw, lay out publications and retouch photos (Draw, Form and Pixel modes)
Exec=yadesign %F
Icon=yadesign
Terminal=false
StartupWMClass=yadesign
Categories=Graphics;2DGraphics;VectorGraphics;RasterGraphics;Publishing;
MimeType=application/x-presscraft;application/x-yadesign-library;application/pdf;image/svg+xml;application/postscript;application/illustrator;image/png;image/jpeg;image/tiff;image/webp;
Keywords=ilustración;maquetación;fotografía;vector;píxeles;pdf;imprimir;
DESKTOP

cat > "$ROOT/usr/share/doc/yadesign/copyright" <<'COPYRIGHT'
YA! Design
Los iconos de la interfaz son de Lucide (https://lucide.dev), licencia ISC.
COPYRIGHT

SIZE_KB="$(du -sk "$ROOT/usr" | cut -f1)"
# Conflicts and Replaces: it takes the place of the package the app had before it was renamed
# («presscraft»), which is then uninstalled.
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: yadesign
Version: $SHORT~$BUILD
Section: graphics
Priority: optional
Architecture: all
Installed-Size: $((SIZE_KB / 2))
Depends: libc6 (>= $GLIBC), libgcc-s1, libfontconfig1, libxkbcommon0, libegl1
Conflicts: presscraft
Replaces: presscraft
Recommends: libvulkan1, mesa-vulkan-drivers, libwayland-client0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxrandr2, libxi6, xdg-desktop-portal
Maintainer: YA! Design <packaging@yadesign.invalid>
Description: Ilustración, maquetación y fotografía en una sola app
 YA! Design reúne la ilustración vectorial (Draw), la maquetación de
 publicaciones (Form) y el retoque fotográfico (Pixel) en un mismo documento,
 que guarda en PDF. Este paquete sirve para equipos amd64 y arm64: al
 instalarse conserva solo el programa del procesador del equipo.
CONTROL

# Before unpacking: only amd64 and arm64 computers.
cat > "$ROOT/DEBIAN/preinst" <<'PREINST'
#!/bin/sh
set -e
case "$(dpkg --print-architecture)" in
  amd64 | arm64) ;;
  *)
    echo "YA! Design funciona en equipos amd64 (Intel y AMD de 64 bits) y arm64; este es $(dpkg --print-architecture)." >&2
    exit 1
    ;;
esac
exit 0
PREINST

# After unpacking: keep this computer's program, link it as «yadesign» and refresh the menu.
cat > "$ROOT/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
  ARCH="$(dpkg --print-architecture)"
  ln -sf "/usr/lib/yadesign/$ARCH/YADesign" /usr/bin/yadesign
  for other in amd64 arm64; do
    [ "$other" = "$ARCH" ] || rm -f "/usr/lib/yadesign/$other/YADesign"
  done
  if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
  if command -v update-mime-database >/dev/null 2>&1; then update-mime-database /usr/share/mime || true; fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true; fi
fi
exit 0
POSTINST

# After removing: the link, and the folders dpkg left because of the program removed above.
cat > "$ROOT/DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
case "$1" in
  remove | purge)
    rm -f /usr/bin/yadesign
    rmdir /usr/lib/yadesign/amd64 /usr/lib/yadesign/arm64 /usr/lib/yadesign 2>/dev/null || true
    if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
    if command -v update-mime-database >/dev/null 2>&1; then update-mime-database /usr/share/mime || true; fi
    ;;
esac
exit 0
POSTRM
chmod 755 "$ROOT/DEBIAN/preinst" "$ROOT/DEBIAN/postinst" "$ROOT/DEBIAN/postrm"

DEB="$APP/target/dist/yadesign_${TAG}_all.deb"
rm -f "$DEB"
dpkg-deb --build --root-owner-group "$ROOT" "$DEB" >/dev/null
echo "Listo: $DEB ($(du -h "$DEB" | cut -f1)); pide glibc $GLIBC o posterior."
