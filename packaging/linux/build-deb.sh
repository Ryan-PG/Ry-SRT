#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.6}"
ARCH="amd64"
PKG="dist/deb/rysrt_${VERSION}_${ARCH}"

rm -rf "$PKG"
mkdir -p "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/icons/hicolor/256x256/apps" \
  "$PKG/usr/share/kio/servicemenus" \
  "$PKG/usr/share/nautilus-python/extensions"

cp target/release/rysrt "$PKG/usr/bin/rysrt"
chmod 755 "$PKG/usr/bin/rysrt"
cp packaging/linux/rysrt.desktop "$PKG/usr/share/applications/rysrt.desktop"
cp assets/logo.png "$PKG/usr/share/icons/hicolor/256x256/apps/rysrt.png"
cp packaging/linux/rysrt-dolphin.desktop "$PKG/usr/share/kio/servicemenus/rysrt-dolphin.desktop"
cp packaging/linux/rysrt-nautilus.py "$PKG/usr/share/nautilus-python/extensions/rysrt-nautilus.py"

cat > "$PKG/DEBIAN/control" <<EOF
Package: rysrt
Version: ${VERSION}
Section: sound
Priority: optional
Architecture: ${ARCH}
Depends: libc6, libfontconfig1, libasound2 | libasound2t64
Recommends: ffmpeg
Maintainer: RySRT <https://github.com/Ryan-PG/Ry-SRT>
Description: Local-first offline subtitle generator powered by TinyASR
EOF

dpkg-deb --build "$PKG" "dist/RySRT-${VERSION}-linux-x86_64.deb"
echo "Built dist/RySRT-${VERSION}-linux-x86_64.deb"
