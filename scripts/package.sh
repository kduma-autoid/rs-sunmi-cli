#!/usr/bin/env bash
# Package a built binary into dist/: sunmi-v<version>-<target>.{tar.gz|zip} + .sha256
# Usage: scripts/package.sh <version> <target>
set -euo pipefail

version="$1"
target="$2"
name="sunmi-v${version}-${target}"
bin="sunmi"
case "$target" in
  *windows*) bin="sunmi.exe" ;;
esac

stage="dist/${name}"
rm -rf "$stage"
mkdir -p "$stage"
cp "target/${target}/release/${bin}" "$stage/"
cp README.md LICENSE "$stage/" 2>/dev/null || true

cd dist
case "$target" in
  *windows*)
    archive="${name}.zip"
    if command -v 7z >/dev/null 2>&1; then
      7z a -tzip "$archive" "$name" >/dev/null
    else
      zip -qr "$archive" "$name"
    fi
    ;;
  *)
    archive="${name}.tar.gz"
    tar -czf "$archive" "$name"
    ;;
esac
rm -rf "$name"

if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$archive" > "${archive}.sha256"
else
  shasum -a 256 "$archive" > "${archive}.sha256"
fi
echo "dist/${archive}"
