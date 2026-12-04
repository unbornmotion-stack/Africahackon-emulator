#!/bin/sh
# Build the Windows installer from Kali:  ./packaging/windows/build-installer.sh
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64, nsis, p7zip-full, curl.
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
QEMU_SETUP=qemu-w64-setup-20260811.exe
CACHE="$ROOT/packaging/windows/.cache"
STAGE="$ROOT/packaging/windows/.stage"
mkdir -p "$CACHE" dist

cargo build --release --target x86_64-pc-windows-gnu

# --- third-party binaries (cached)
# Pinned checksum (from the official .sha512): upstream moves older builds into a
# yearly archive folder, so try the archive first, then the current folder.
QEMU_SHA512=5bcf9eed634e8575a37b74f445af41a2fe4106da512d0c30c368301d4c105037fdfab40a5287367a28a957624cddebbc8c07e16c88ab6634f554cdf3d16bf543
if [ ! -f "$CACHE/$QEMU_SETUP" ]; then
    Y=$(echo "$QEMU_SETUP" | sed 's/.*-\([0-9]\{4\}\)[0-9]\{4\}\.exe/\1/')
    curl -fL --retry 3 -o "$CACHE/$QEMU_SETUP" "https://qemu.weilnetz.de/w64/$Y/$QEMU_SETUP" \
        || curl -fL --retry 3 -o "$CACHE/$QEMU_SETUP" "https://qemu.weilnetz.de/w64/$QEMU_SETUP"
fi
have=$(sha512sum "$CACHE/$QEMU_SETUP" | cut -d' ' -f1)
[ "$QEMU_SHA512" = "$have" ] || { echo "QEMU installer checksum mismatch"; rm -f "$CACHE/$QEMU_SETUP"; exit 1; }
[ -f "$CACHE/platform-tools.zip" ] || curl -fL -o "$CACHE/platform-tools.zip" https://dl.google.com/android/repository/platform-tools-latest-windows.zip
[ -d "$CACHE/qemu" ] || 7z x -y -o"$CACHE/qemu" "$CACHE/$QEMU_SETUP" >/dev/null
[ -d "$CACHE/pt" ] || 7z x -y -o"$CACHE/pt" "$CACHE/platform-tools.zip" >/dev/null

# --- stage
rm -rf "$STAGE"; B="$STAGE/bundle"
mkdir -p "$B/qemu/share/keymaps" "$B/platform-tools" "$B/licenses"
cp target/x86_64-pc-windows-gnu/release/africahackon.exe "$B/"
# minimal DLL closure of qemu-system-x86_64 + qemu-img
Q="$CACHE/qemu"; todo="qemu-system-x86_64.exe qemu-img.exe"; seen=""
while [ -n "$todo" ]; do
  set -- $todo; f=$1; shift; todo="$*"
  case " $seen " in *" $f "*) continue;; esac
  seen="$seen $f"; cp "$Q/$f" "$B/qemu/"
  for d in $(x86_64-w64-mingw32-objdump -p "$Q/$f" | awk '/DLL Name:/{print $3}'); do [ -f "$Q/$d" ] && todo="$todo $d"; done
done
for f in bios-256k.bin vgabios-stdvga.bin kvmvapic.bin linuxboot_dma.bin multiboot_dma.bin; do cp "$Q/share/$f" "$B/qemu/share/"; done
cp "$Q/share/keymaps/en-us" "$B/qemu/share/keymaps/"
cp "$Q/COPYING" "$B/licenses/QEMU-COPYING.txt"; cp "$Q/COPYING.LIB" "$B/licenses/QEMU-COPYING.LIB.txt"
cp "$CACHE/pt/platform-tools/adb.exe" "$CACHE/pt/platform-tools/AdbWinApi.dll" "$CACHE/pt/platform-tools/AdbWinUsbApi.dll" "$B/platform-tools/"
[ -f "$CACHE/pt/platform-tools/NOTICE.txt" ] && cp "$CACHE/pt/platform-tools/NOTICE.txt" "$B/licenses/adb-NOTICE.txt"
cp packaging/linux/copyright "$B/licenses/AfricaHackOn.txt"
cp assets/fonts/LICENSE-Lato.txt "$B/licenses/Lato-font.txt"
cp assets/icon.ico "$STAGE/"
cat > "$STAGE/LICENSE.txt" <<LIC
AfricaHackOn $VER - lightweight Android emulator for mobile security learning.
Licensed under the GNU GPL v3 or later.

Bundled: QEMU (GPL-2.0, https://www.qemu.org, Windows build by Stefan Weil),
Android SDK platform-tools adb (Apache-2.0, see licenses\\adb-NOTICE.txt).
Downloaded only when you choose them: Android-x86 (https://www.android-x86.org),
BlissOS (https://blissos.org) and, if you enable ARM apps, Intel Houdini from
dl.android-x86.org.
Use only on apps and systems you are authorised to test.
LIC
OUT="$ROOT/dist/AfricaHackOn-Setup-$VER.exe"
makensis -V2 -DVERSION="$VER" -DSRC="$STAGE" -DOUTFILE="$OUT" packaging/windows/installer.nsi
du -sh "$B"; ls -la "$OUT"
