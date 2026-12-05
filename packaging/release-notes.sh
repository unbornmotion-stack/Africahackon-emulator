#!/bin/sh
# Release notes for version $1 (e.g. 1.3.1): install/run instructions + that
# version's CHANGELOG section. Used by .github/workflows/release.yml.
set -eu
VER=$1
REPO=unbornmotion-stack/Africahackon-emulator
cat <<NOTES
## Install

**Kali / Debian 12+ / Ubuntu 22.04+** - paste in a terminal:
\`\`\`sh
curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | sh
\`\`\`
It installs everything (QEMU, adb), sets up KVM, runs a setup check and opens the app.
Or download \`africahackon_amd64.deb\` below and run \`sudo apt update && sudo apt install ./africahackon_amd64.deb\`.

**Windows 10/11** - download \`AfricaHackOn-Setup.exe\` below and run it (SmartScreen: *More info → Run anyway*).
Keep *Windows Hypervisor Platform* ticked and restart Windows if asked.

## Run
Open **AfricaHackOn** from the applications menu / Start menu (Linux terminal: \`africahackon\`).
Check the setup card (click **Fix** if offered), then **+ New device** → the *Recommended* Android version → **Create device**.
Problems? Run \`africahackon doctor\` and see the [README](https://github.com/$REPO#problems).

## What's new in $VER
NOTES
awk -v v="## $VER" '$0==v{f=1;next} /^## /{f=0} f' CHANGELOG.md
