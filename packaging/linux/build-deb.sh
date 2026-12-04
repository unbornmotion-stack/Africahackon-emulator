#!/bin/sh
# Build the Kali/Debian package:  ./packaging/linux/build-deb.sh  ->  dist/africahackon_<ver>_amd64.deb
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
HOMEPAGE=$(grep -m1 '^repository' Cargo.toml | cut -d'"' -f2)
HOMEPAGE=${HOMEPAGE:-https://africahackon.com}
# The binary must run on older systems than the one building it: glibc is only
# backward compatible. Build inside Debian 11 (glibc 2.31) when Docker is there,
# so the .deb works on Debian 11+, Ubuntu 20.04+ and any Kali since 2020. (CI already
# builds on an old Ubuntu, so it builds natively.)
if [ -z "${CI:-}" ] && [ -z "${NATIVE:-}" ] && command -v docker >/dev/null 2>&1; then
    echo "==> building in rust:1-bullseye (portable glibc)"
    docker run --rm -u "$(id -u):$(id -g)" -v "$ROOT:/src" -w /src \
        -e CARGO_HOME=/src/target/portable/cargo-home -e CARGO_TARGET_DIR=/src/target/portable \
        rust:1-bullseye cargo build --release --locked
    BIN=target/portable/release/africahackon
else
    cargo build --release --locked
    BIN=target/release/africahackon
fi
# Newest glibc symbol the binary needs -> Depends, so apt refuses to install it
# where it could not start (instead of installing a program that fails to run).
GLIBC=$(objdump -T "$BIN" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
echo "==> needs glibc >= $GLIBC"
case "$GLIBC" in
    2.2[0-9]*|2.3[0-5]|2.3[0-5].*) ;;
    *) echo "WARNING: glibc $GLIBC is too new: the .deb will not install on Debian 12 / Ubuntu 22.04. Install Docker or build on an older system." >&2 ;;
esac
PKG=$(mktemp -d)/africahackon_${VER}_amd64
install -Dm755 "$BIN"                                  "$PKG/usr/bin/africahackon"
install -Dm644 packaging/linux/africahackon.desktop   "$PKG/usr/share/applications/africahackon.desktop"
install -Dm644 assets/icon.png                        "$PKG/usr/share/icons/hicolor/256x256/apps/africahackon.png"
install -Dm644 packaging/linux/copyright              "$PKG/usr/share/doc/africahackon/copyright"
install -Dm644 assets/fonts/LICENSE-Lato.txt          "$PKG/usr/share/doc/africahackon/LICENSE-Lato-font.txt"
install -Dm755 packaging/linux/postinst               "$PKG/DEBIAN/postinst"
install -Dm644 packaging/linux/70-africahackon-kvm.rules "$PKG/usr/lib/udev/rules.d/70-africahackon-kvm.rules"
SIZE=$(du -sk "$PKG/usr" | cut -f1)
cat > "$PKG/DEBIAN/control" <<CTRL
Package: africahackon
Version: $VER
Section: devel
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Maintainer: AfricaHackOn <noreply@africahackon.local>
Depends: libc6 (>= $GLIBC), libgcc-s1, qemu-system-x86, qemu-utils, adb, curl, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxcursor1, libxi6, libxrandr2, libwayland-client0
Recommends: qemu-system-modules-opengl, acl, xdg-utils
Homepage: $HOMEPAGE
Description: Lightweight Android emulator for mobile app security learning
 AfricaHackOn runs Android 10 (Android-x86) and 11, 12, 13 (BlissOS) in
 QEMU/KVM with a small native GUI: phone and tablet profiles, low-RAM
 hardware tiers, drag & drop APKs, ARM apps, HTTP proxy and Burp/mitmproxy
 system CAs for traffic analysis, APK pull for static analysis, snapshots
 and clones. Run "africahackon doctor" to check the computer is ready.
CTRL
mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$PKG" "dist/africahackon_${VER}_amd64.deb"
dpkg-deb --info "dist/africahackon_${VER}_amd64.deb" | sed -n '1,12p'
ls -la dist/
