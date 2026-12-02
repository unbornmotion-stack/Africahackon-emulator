# Changelog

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
