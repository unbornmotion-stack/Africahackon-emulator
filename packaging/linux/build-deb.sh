#!/bin/sh
# Build the Kali/Debian package:  ./packaging/linux/build-deb.sh  ->  dist/africahackon_<ver>_amd64.deb
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
HOMEPAGE=$(grep -m1 '^repository' Cargo.toml | cut -d'"' -f2)
HOMEPAGE=${HOMEPAGE:-https://africahackon.com}
cargo build --release
PKG=$(mktemp -d)/africahackon_${VER}_amd64
install -Dm755 target/release/africahackon            "$PKG/usr/bin/africahackon"
install -Dm644 packaging/linux/africahackon.desktop   "$PKG/usr/share/applications/africahackon.desktop"
install -Dm644 assets/icon.png                        "$PKG/usr/share/icons/hicolor/256x256/apps/africahackon.png"
install -Dm644 packaging/linux/copyright              "$PKG/usr/share/doc/africahackon/copyright"
install -Dm755 packaging/linux/postinst               "$PKG/DEBIAN/postinst"
SIZE=$(du -sk "$PKG/usr" | cut -f1)
cat > "$PKG/DEBIAN/control" <<CTRL
Package: africahackon
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Maintainer: AfricaHackOn <noreply@africahackon.local>
Depends: libc6 (>= 2.31), libgcc-s1, qemu-system-x86, qemu-utils, adb, curl, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxi6, libxrandr2, libwayland-client0
Recommends: qemu-system-modules-opengl
Homepage: $HOMEPAGE
Description: Lightweight Android emulator for mobile app security learning
 AfricaHackOn runs Android 7.1, 8.1, 9 (Android-x86) and 11/13 (BlissOS) in
 QEMU/KVM with a small native GUI, similar to Genymotion: phone and tablet
 profiles, low-RAM hardware tiers, drag & drop APKs, ARM apps (Houdini),
 HTTP proxy and Burp/mitmproxy system CAs for traffic analysis, APK pull
 for static analysis, snapshots and clones.
CTRL
mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$PKG" "dist/africahackon_${VER}_amd64.deb"
dpkg-deb --info "dist/africahackon_${VER}_amd64.deb" | sed -n '1,12p'
ls -la dist/
