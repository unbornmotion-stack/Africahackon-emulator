#!/bin/sh
# AfricaHackOn one-line installer for Kali / Debian / Ubuntu (amd64):
#   curl -fsSL https://raw.githubusercontent.com/unbornmotion-stack/africahackon-emulator/main/install.sh | sh
# Downloads the latest release .deb from GitHub and installs it with apt
# (apt also installs QEMU, adb and curl).
set -eu
REPO="unbornmotion-stack/africahackon-emulator"
URL="https://github.com/$REPO/releases/latest/download/africahackon_amd64.deb"
TMP=$(mktemp -d)
chmod 755 "$TMP"
trap 'rm -rf "$TMP"' EXIT
echo "==> Downloading AfricaHackOn (latest release)"
curl -fL --progress-bar -o "$TMP/africahackon_amd64.deb" "$URL"
echo "==> Installing (you may be asked for your password)"
sudo apt-get update -qq || true
sudo apt-get install -y "$TMP/africahackon_amd64.deb"
echo
echo "Done. Start AfricaHackOn from the applications menu, or run: africahackon"
echo "If this is the first install, log out and back in once so KVM acceleration works."
