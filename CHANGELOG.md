# Changelog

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
