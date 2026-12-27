#!/bin/sh
# Packs a built program into dist/cc-multitool-<version>-<linux|macos>-<arch>.tar.gz, laid out like /usr (bin, share),
# with README, CHANGELOG and LICENSE at the top.
#   packaging/make-release-tarball.sh <version> <arch> [path/to/cc-multitool]
set -eu
version=$1
arch=$2
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${3:-target/release/cc-multitool}
case $(uname -s) in
  Darwin) system=macos ;;
  *) system=linux ;;
esac
name="cc-multitool-$version-$system-$arch"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

make -C "$root" install bin="$bin" PREFIX=/usr DESTDIR="$stage/install" >/dev/null
test -x "$stage/install/usr/bin/cc-multitool"
mkdir -p "$stage/$name"
cp -a "$stage/install/usr/." "$stage/$name/"
cp "$root/README.md" "$root/CHANGELOG.md" "$root/LICENSE" "$stage/$name/"
mkdir -p "$root/dist"
# The files belong to root in the archive; GNU tar and the tar of macOS say that differently.
if tar --version 2>/dev/null | grep -q GNU; then
  tar --owner=0 --group=0 -C "$stage" -czf "$root/dist/$name.tar.gz" "$name"
else
  tar --uid 0 --gid 0 -C "$stage" -czf "$root/dist/$name.tar.gz" "$name"
fi
if command -v sha256sum >/dev/null; then
  (cd "$root/dist" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
else
  (cd "$root/dist" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256")
fi
echo "$root/dist/$name.tar.gz"
