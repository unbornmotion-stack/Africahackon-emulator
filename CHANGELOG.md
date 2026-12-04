# Changelog

## 1.4.1
- Fixed: the ☰ menu on each device row (Clone, Snapshots, Show files, Delete) did not open.
- Stopping a phone is now near-instant (about 1 s instead of up to 13 s, no more force shutdown):
  Android's writes are flushed first, then the emulator closes its disks cleanly.
- Running phones get a clear red **Stop** button right on the Devices page (and "Stopping..." while it
  shuts down), next to **Open**.
- Android 10 (and other Android-x86 versions) now open to the normal full-screen phone home screen.
  The desktop-style Taskbar launcher, which showed a small floating start menu, is switched off
  automatically, also on existing phones at their next start.

## 1.4.0
- Light and dark mode: ☀/🌙 switch in the top bar, or *Settings & help → Appearance*
  (Same as system / Dark / Light). Saved between runs.
- Larger, easier-to-read text everywhere, plus a **Text size** setting (Normal, Large, Extra large).
- New look: bundled Lato font (regular + semibold) instead of the thin default, a richer dark
  palette and a clean light one, soft card shadows, a red-to-orange brand strip, coloured tiles for
  each Android version, colour-coded badges (tested / ARM / GPU) and bolder headings. All text
  colours checked against WCAG AA contrast (4.5:1) in both themes.
- Android versions are now **10, 11, 12 and 13**:
  - Android 10 (new, the lightest: runs in 2 GB, boots in about 20 s with KVM). Community build of
    Android-x86's q-x86 branch (Android-x86 never released 10 officially), verified by MD5. Rooted,
    adb, system CA, proxy, APK install/pull tested. Runs x86 and universal APKs (no ARM translation).
  - Android 12 (new): BlissOS 15.9.2 (Android 12L), ARM and ARM64 built in.
  - Android 7.1 retired (devices made with it keep working).
- The setup check and wizard recommend Android 10 on slow or low-RAM computers and in software mode.

## 1.3.1
- Fixed: the 1.3.0 Linux package only ran on fully updated Kali (it needed glibc 2.43) and failed to
  start on Debian 12, Ubuntu 22.04/24.04 and older Kali. Linux packages are now always built on an
  older system (Ubuntu 22.04 on GitHub, Debian 11 for local builds) and declare the glibc they need,
  so apt refuses rather than installing something that cannot start. Tested on clean Kali, Debian 12, Ubuntu 22.04 and 24.04: install,
  window, Android 7.1 and 11 boot, APK install, proxy.
- Setup check: `africahackon doctor` (and a card in the app, at first start and in Settings & help)
  checks QEMU, qemu-img, adb, curl, KVM/WHPX, disk space, RAM and internet, and says exactly how to
  fix each problem. **Fix** buttons / `africahackon doctor --fix` give KVM access or load the KVM
  module (asks for the password), or turn on Windows Hypervisor Platform.
- KVM works right after installing, without logging out (udev "uaccess" rule + ACL for the user).
- One-line installer: checks the OS/CPU, works as root or with sudo, refreshes stale apt lists and
  retries failed downloads (`--fix-missing`), explains common apt problems, runs the setup check and
  opens the app.
- Windows: the app now detects whether Windows Hypervisor Platform is really running; without it the
  faster software-emulation boot settings are used, as on Linux.
- The window falls back to software OpenGL if the graphics driver cannot open it (VMs, remote
  desktops); `africahackon --version`; a clear message when started without a desktop.
- Release builds: apt steps time out and retry instead of hanging.

## 1.3.0
- Runs better inside virtual machines (VirtualBox, VMware, Hyper-V, QEMU/Proxmox):
  the app detects the hypervisor and, when nested virtualization is off, shows the exact
  steps to turn it on (then Android runs at full speed with KVM).
- Software emulation (no KVM) boots much faster: the boot animation and the first-boot
  compilation of every app are skipped, so the phone is usable in minutes instead of
  20+ and adb no longer sits "offline".
  Measured on Android 7.1: ready in about 2.5 minutes instead of 18, APK installs in 20 s
  instead of 3 minutes. Google Play services, Play Store, Google, YouTube and Gmail are
  paused in this mode (they hog the CPU) and switched back on once the computer has KVM.
- adb recovers by itself from a stuck "offline" connection, and explains when Android is
  still starting instead of showing "device offline".
- Android versions: 7.1, 11 and 13. Android 8.1 and 9.0 are retired: existing devices keep
  working and their images can still be deleted, but new devices use the others.
  The wizard recommends Android 11 on computers with KVM and 8 GB+ RAM, otherwise 7.1,
  and marks Android 11/13 as too slow when there is no KVM.

## 1.2.0
- New layout: navigation moved from the left sidebar to a top bar with tabs
  (Devices, Android images, Settings & help); each running device gets its own tab,
  and "+ New device", RAM and acceleration status are always visible top right.
- Downloads can be paused (continue later from the same point) or cancelled
  (stop and delete the partial file), from the Android images page or from the
  device that is waiting for its download. A paused download can also be discarded.
- Much faster Android downloads: the app times SourceForge mirrors (African mirrors
  included), picks the fastest and downloads 8 MB pieces over 6 connections at once.
  Progress shows speed and time left.
- Downloads resume where they stopped (also after closing the app) and are checked
  against the official MD5 before use; a corrupted download is detected and removed.
- "Import image file..." (and `africahackon import-image FILE.iso`): copy an image from a
  USB stick or a classmate's laptop instead of downloading it again. Verified by MD5.
- Android 11 and 13 (BlissOS 14/16) are now tested and works like the other images: phone-sized
  screen, adb with root, system CA, APK install/pull, and ARM + ARM64 apps built in.
- `africahackon images` shows how much of a partial download is done.

## 1.1.0
- New Genymotion-style interface: device list, 3-step "New device" wizard,
  device window with a side toolbar and tool drawer (Apps, Proxy & CA, Battery,
  Network, Identity, Info), Android images manager, Settings & help page.
- Android catalog: Android 7.1, 8.1 and 9.0 (Android-x86) and Android 11 and 13
  (BlissOS, experimental). Each image is downloaded once and shared by all devices.
- 17 device profiles (Tecno, Infinix, Nokia, Samsung, Xiaomi and Google phones and tablets)
  and 4 hardware tiers (Light 1.5 GB to Maximum 8 GB), with a "best fit" for the computer.
- Optional GPU graphics (virgl) on Linux.
- Proxy CA can be re-installed automatically at every boot.
- Faster screen: only the changed part of the Android screen is uploaded to the GPU;
  device and host status are read on a background thread.
- Update check against GitHub releases.
- CLI: `images`, `profiles`, `get-android --image`, `start --image/--profile/--gpu`.

## 1.0.0
- First Kali (.deb) and Windows (installer) release, rebuilt from the macOS app.
