#!/bin/bash
# For GitHub's builds (.github/workflows/build.yml) only: YA! Design's own copies of two libraries
# (vendor/: winit and egui's text painting) are copied out of the project's folder with an old
# date on every file, and Cargo.toml points at them there.
#
# Why: GitHub's Rust cache keeps the libraries compiled before outside the project's folder and
# drops the ones inside it, and Cargo compiles again a library it reads from a folder when its
# files look newer than what it compiled (as every file does right after GitHub fetches them).
# Left in vendor/, they — and egui, eframe and the rest built on them — were compiled again on
# every build. Out of the folder and dated in the past, they come from the cache; a change in
# vendor/ starts a new cache (the cache's key holds vendor/'s fingerprint).
set -euo pipefail
APP="$(cd "$(dirname "$0")/.." && pwd)"
cd "$APP"
DEST="$HOME/yad-vendor"
rm -rf "$DEST"
mkdir -p "$DEST"
cp -R vendor/. "$DEST/"
# An old date: what Cargo compiled from them (and the cache kept) counts as up to date.
find "$DEST" -exec touch -t 200001010000 {} +
# The path as Cargo reads it on this system (C:/Users/… on Windows).
WHERE="$DEST"
if command -v cygpath >/dev/null 2>&1; then
  WHERE="$(cygpath -m "$DEST")"
fi
sed -i.bak "s#path = \"vendor/#path = \"$WHERE/#g" Cargo.toml
rm -f Cargo.toml.bak
echo "Bibliotecas propias en $WHERE:"
grep -n "path = \"$WHERE/" Cargo.toml
