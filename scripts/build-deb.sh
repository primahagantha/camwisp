#!/usr/bin/env bash
set -euo pipefail

# Build an experimental CamWisp Debian package (.deb) from a compiled Linux binary.
# Usage: scripts/build-deb.sh <tag-or-version> <binary-path> <output-deb> [arch]

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "Usage: $0 <tag-or-version> <binary-path> <output-deb> [arch]" >&2
  exit 2
fi

RAW_VERSION="${1#v}"
BINARY_PATH="$2"
OUTPUT_DEB="$3"
DEB_ARCH="${4:-amd64}"

if [[ ! "$RAW_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "ERROR: Invalid SemVer version '$RAW_VERSION'" >&2
  exit 2
fi

if [ ! -f "$BINARY_PATH" ]; then
  echo "ERROR: Binary not found at '$BINARY_PATH'" >&2
  exit 1
fi

# Debian versions sort pre-releases below final releases using '~' instead of '-'.
DEB_VERSION="${RAW_VERSION//-/\~}"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

PKG_ROOT="$WORK_DIR/pkg"
mkdir -p \
  "$PKG_ROOT/DEBIAN" \
  "$PKG_ROOT/usr/bin" \
  "$PKG_ROOT/usr/share/applications" \
  "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps" \
  "$PKG_ROOT/usr/share/doc/camwisp"

install -m 0755 "$BINARY_PATH" "$PKG_ROOT/usr/bin/camwisp"
install -m 0644 packaging/linux/camwisp.desktop "$PKG_ROOT/usr/share/applications/camwisp.desktop"
if [ -f assets/camwisp.png ]; then
  install -m 0644 assets/camwisp.png "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/camwisp.png"
fi
if [ -f README.md ]; then
  install -m 0644 README.md "$PKG_ROOT/usr/share/doc/camwisp/README.md"
fi
if [ -f LICENSE ]; then
  install -m 0644 LICENSE "$PKG_ROOT/usr/share/doc/camwisp/copyright"
fi

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: camwisp
Version: ${DEB_VERSION}
Section: video
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: CamWisp Contributors <https://github.com/primahagantha/camwisp>
Depends: libc6, libasound2 | libasound2t64, libfontconfig1, libfreetype6, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcb1, libx11-xcb1, libssl3 | libssl3t64
Suggests: v4l2loopback-dkms, adb
Homepage: https://github.com/primahagantha/camwisp
Description: Open-source Android-to-PC webcam (experimental Linux build)
 CamWisp turns an Android phone into a low-latency local webcam over USB or
 Wi-Fi with TLS 1.3 pairing and zero telemetry. Linux support is experimental
 and uses v4l2loopback for virtual camera output.
EOF

mkdir -p "$(dirname "$OUTPUT_DEB")"
dpkg-deb --root-owner-group --build "$PKG_ROOT" "$OUTPUT_DEB"
dpkg-deb --info "$OUTPUT_DEB"
dpkg-deb --contents "$OUTPUT_DEB"
