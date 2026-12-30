# The version and build the installers' scripts name their files and fill their fields with, read
# from Cargo.toml and BUILD.txt, so every build (on this computer or on GitHub) says the same as YA!
# Design's About window. Sourced from app/ by the shell scripts (`. packaging/version.sh`):
#   VERSION       1.0.0          the package's version (Cargo.toml)
#   SHORT         1.0            the version as people read it (without a last .0)
#   BUILD         A20261229-1    the build: stage (A Alfa, B Beta, R release candidate, F final),
#                                day and the day's count (BUILD.txt; packaging/next-build.sh)
#   BUILD_NUMBER  20261229.1     the build as a number (macOS and iPadOS compare these)
#   TAG           1.0-A20261229-1  in the files' names
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
SHORT="${VERSION%.0}"
BUILD="$(tr -d ' \r\n' < BUILD.txt)"
BUILD_NUMBER="$(printf '%s' "${BUILD#?}" | tr '-' '.')"
TAG="$SHORT-$BUILD"
