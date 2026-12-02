# Changelog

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
