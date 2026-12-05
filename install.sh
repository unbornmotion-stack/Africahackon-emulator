#!/bin/sh
# AfricaHackOn one-line installer for Kali / Debian / Ubuntu (64-bit PCs):
#   curl -fsSL https://raw.githubusercontent.com/unbornmotion-stack/Africahackon-emulator/main/install.sh | sh
#
# Downloads the latest release .deb from GitHub and installs it with apt (which
# also installs QEMU, adb and curl), checks the computer is ready and opens the app.
# Options (environment variables):
#   AFRICAHACKON_DEB=/path/file.deb   install this file instead of downloading
#   AFRICAHACKON_NO_LAUNCH=1          do not open the app at the end
set -eu
REPO="unbornmotion-stack/Africahackon-emulator"
URL="https://github.com/$REPO/releases/latest/download/africahackon_amd64.deb"

say()  { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m==> %s\033[0m\n' "$*"; }
die()  { printf '\033[1;31mERROR:\033[0m %s\n' "$*" >&2; exit 1; }

# --- is this computer supported? ------------------------------------------
[ "$(uname -s)" = Linux ] || die "this installer is for Linux. On Windows, download AfricaHackOn-Setup.exe from https://github.com/$REPO/releases/latest"
case "$(uname -m)" in
    x86_64|amd64) ;;
    aarch64|arm64) die "this is an ARM computer (e.g. Apple Silicon or Raspberry Pi). AfricaHackOn needs a 64-bit Intel/AMD PC." ;;
    *) die "unsupported CPU '$(uname -m)': AfricaHackOn needs a 64-bit Intel/AMD PC." ;;
esac
command -v apt-get >/dev/null 2>&1 || die "apt was not found. This installer supports Kali, Debian, Ubuntu and their derivatives (Parrot, Mint, Pop!_OS...)."

if [ "$(id -u)" = 0 ]; then
    SUDO=""
    warn "running as root: AfricaHackOn will be set up for root. Better: run this as your normal user."
else
    command -v sudo >/dev/null 2>&1 || die "sudo is not installed. Run this as root, or install sudo first."
    SUDO="sudo"
    say "Administrator rights are needed to install packages (you may be asked for your password)"
    $SUDO -v || die "could not get administrator rights"
fi

TMP=$(mktemp -d)
chmod 755 "$TMP"   # apt's _apt user must be able to read the .deb
trap 'rm -rf "$TMP"' EXIT
DEB="$TMP/africahackon_amd64.deb"

# --- download --------------------------------------------------------------
if [ -n "${AFRICAHACKON_DEB:-}" ]; then
    [ -f "$AFRICAHACKON_DEB" ] || die "AFRICAHACKON_DEB: $AFRICAHACKON_DEB not found"
    cp "$AFRICAHACKON_DEB" "$DEB"
else
    command -v curl >/dev/null 2>&1 || { say "Installing curl"; $SUDO apt-get install -y curl >/dev/null || die "could not install curl"; }
    say "Downloading AfricaHackOn (latest release)"
    curl -fL --retry 3 --retry-delay 3 --progress-bar -o "$DEB" "$URL" || die "download failed - check your internet connection and try again"
fi
chmod 644 "$DEB"

# --- install ---------------------------------------------------------------
# An outdated package list is the most common failure ("404 Not Found" for some
# qemu dependency): always refresh it first, and once more if apt still fails.
apt_update() {
    say "Updating the package list"
    if ! $SUDO apt-get update -q; then
        warn "some package sources could not be updated (see above). Trying to install anyway."
    fi
}
apt_install() {
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -q -o Acquire::Retries=3 "$@" "$DEB"
}
apt_update
say "Installing AfricaHackOn, QEMU and adb (this can take a few minutes the first time)"
if ! apt_install; then
    warn "install failed - refreshing the package list and retrying"
    apt_update
    if ! apt_install --fix-missing; then
        echo
        echo "The install did not finish. Usual causes and fixes:"
        echo "  * Outdated mirror / 404 errors:  sudo apt update && sudo apt full-upgrade, then run this again"
        echo "  * Kali: check /etc/apt/sources.list has:  deb http://http.kali.org/kali kali-rolling main contrib non-free non-free-firmware"
        echo "  * Another program is installing updates: wait for it to finish, then run this again"
        die "apt could not install AfricaHackOn"
    fi
fi
command -v africahackon >/dev/null 2>&1 || die "africahackon was not installed"

# --- check and start -------------------------------------------------------
echo
say "Checking this computer"
africahackon doctor || true
echo
say "AfricaHackOn $(africahackon --version | cut -d' ' -f2) is installed."
echo "    Start it any time from the applications menu (AfricaHackOn), or run:  africahackon"
echo "    Next: click '+ New device', pick the Recommended Android version and click Create."
if [ -z "${AFRICAHACKON_NO_LAUNCH:-}" ] && [ "$(id -u)" != 0 ] && { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; }; then
    say "Opening AfricaHackOn..."
    nohup africahackon >/dev/null 2>&1 &
fi
