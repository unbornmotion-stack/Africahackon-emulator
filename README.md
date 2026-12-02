<p align="center"><img src="assets/icon.png" width="96" alt="AfricaHackOn"></p>

<h1 align="center">AfricaHackOn Android Emulator</h1>

<p align="center">
A lightweight Android emulator for learning mobile application security,<br>
built for laptops where Genymotion or Android Studio are too heavy.<br>
<b>Kali / Debian / Ubuntu</b> and <b>Windows 10/11</b>.
</p>

<p align="center">
<a href="https://github.com/unbornmotion-stack/africahackon-emulator/releases/latest"><b>⬇ Download the latest release</b></a>
</p>

---

## Install

### Kali Linux / Debian / Ubuntu
One line (downloads the latest release and installs it with apt):
```sh
curl -fsSL https://raw.githubusercontent.com/unbornmotion-stack/africahackon-emulator/main/install.sh | sh
```
Or download `africahackon_amd64.deb` from [Releases](https://github.com/unbornmotion-stack/africahackon-emulator/releases/latest) and run:
```sh
sudo apt install ./africahackon_amd64.deb
```
apt installs QEMU, adb and curl as needed. Log out and back in once after the first install so KVM acceleration is enabled.

### Windows 10 / 11
Download **`AfricaHackOn-Setup.exe`** from [Releases](https://github.com/unbornmotion-stack/africahackon-emulator/releases/latest) and run it.
QEMU and adb are included. Keep **Windows Hypervisor Platform** ticked, and restart if asked.
The installer is not code-signed yet, so SmartScreen may warn: click *More info → Run anyway*.

### Requirements
| | Minimum | Comfortable |
|---|---|---|
| RAM | 4 GB (Light tier, Android 7.1) | 8 GB+ |
| Disk | 2 GB free + 0.9-2.2 GB per Android version | 10 GB |
| CPU | 64-bit with VT-x / AMD-V enabled in BIOS | 4+ cores |

## What you get
- **Devices like Genymotion**: pick an Android version, a phone or tablet model and a hardware tier in a 3-step wizard.
- **Android versions**: 7.1 (Android-x86) and 11, 13 (BlissOS), all tested. Each is downloaded once and shared by all devices.
- **Fast downloads**: the fastest mirrors are picked automatically and each image comes down over 6 connections, resumes if interrupted, and is checked against its official MD5. In a classroom, download once and share the `.iso`: others use *Import image file...* (no internet needed).
- **17 device models**: Tecno Spark 10, Infinix Hot 30, Nokia G21, Samsung Galaxy A14/S10/S23, Redmi Note 12, Pixel 3a/5/7/8 Pro, Nexus 5X, tablets and more, or any custom size.
- **Hardware tiers**: Light (1.5 GB), Standard (2 GB), Performance (4 GB), Maximum (8 GB). The app suggests the best fit for your laptop.
- **APKs**: drag & drop onto the screen, or queue them for first boot. Launch, uninstall, or pull an installed APK back for static analysis.
- **ARM apps** on Android 7.1 through Intel Houdini (downloaded on demand); built in (ARM and ARM64) on Android 11/13.
- **Traffic analysis**: one click sets the proxy to your Burp/mitmproxy and installs its CA as a *system* CA, re-applied at every boot.
- **Rooted** devices, `adb` on localhost (Frida, objection and drozer work as usual), snapshots, clones, screenshots and screen recording.
- **Small**: one ~10 MB app; each new device starts at about 1 MB on disk.

## Running inside a virtual machine
AfricaHackOn works inside VirtualBox, VMware, Hyper-V or Proxmox, but Android is only fast when
**nested virtualization** is on, so the VM can use KVM. The app detects the VM and shows the steps
in *Settings & help*. In short, with the VM shut down, on the host:
- **VirtualBox**: Settings → System → Processor → *Enable Nested VT-x/AMD-V*
  (or `VBoxManage modifyvm "<VM name>" --nested-hw-virt on`).
- **VMware**: Settings → Processors → *Virtualize Intel VT-x/EPT or AMD-V/RVI*.
- **Hyper-V**: `Set-VMProcessor -VMName "<VM name>" -ExposeVirtualizationExtensions $true`.
- **Proxmox / virt-manager**: CPU type `host`.

Then inside the VM run `sudo usermod -aG kvm $USER`, log out and back in; the top bar shows **KVM**.
Without it the app falls back to software emulation: use Android 7.1, one device at a time, and give
the VM 4+ CPU cores and 4 GB+ RAM. Downloads are not affected (they depend on the network).

## Learning workflow
1. **New device** → Android 11 (or 7.1 on a 4 GB laptop) → Learner Phone → Standard → *Create*.
2. Drag your target `.apk` onto the device screen.
3. Start Burp on `127.0.0.1:8080`. In the device's **🔒 Proxy & CA** tool, click *Apply* (proxy `10.0.2.2:8080`), then *Install as system CA*.
4. Static analysis: **Apps → Pull APK** saves the APK to `Documents/AfricaHackOn/apks/` for jadx, apktool or MobSF.
5. Dynamic analysis: `adb connect 127.0.0.1:<port>` (shown in **ℹ Device info**), then use Frida, objection or drozer.
6. Take a **snapshot** before each exercise and restore it afterwards.

## Command line
```
africahackon images                       # Android versions you can download
africahackon profiles                     # device models
africahackon get-android --image bliss-14
africahackon import-image android-x86_64-7.1-r5.iso   # from a USB stick, no download
africahackon start --name lab1 --image android-x86-7.1 --profile pixel-5 --wait
africahackon install app.apk --name lab1  # installs now, or queues if the device is off
africahackon apps | pull <pkg> | arm | proxy 10.0.2.2:8080 | install-ca burp.der
africahackon snapshot create clean | snapshot apply clean | clone | list | stop
```

## Develop
```sh
git clone https://github.com/unbornmotion-stack/africahackon-emulator.git
cd africahackon-emulator
code .                                   # VS Code: accept the recommended extensions
cargo run --release                      # GUI
./packaging/linux/build-deb.sh           # -> dist/africahackon_<ver>_amd64.deb
./packaging/windows/build-installer.sh   # -> dist/AfricaHackOn-Setup-<ver>.exe (mingw-w64 + nsis)
```
See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [CONTRIBUTING.md](CONTRIBUTING.md).
Pushing a tag `vX.Y.Z` builds both installers on GitHub Actions and publishes a release; the app's *Check for updates* finds it.

## Known limits
- Android 11/13 (BlissOS) need more RAM (3-4 GB for the device); GPU graphics (virgl) is Linux-only.
- On Android 7.1, arm64-only APKs do not run (Houdini translates 32-bit ARM only); use Android 11 for those.
- Android 8.1 and 9.0 are retired (devices made with them keep working). There is no Android 10: no official x86 PC build of it exists.
- No Google Play: install apps from APK files.

## License
GPL-3.0-or-later. Bundles/downloads QEMU (GPL-2.0), Android SDK platform-tools (Apache-2.0),
Android-x86 and BlissOS (Apache-2.0/GPL). Intel Houdini is downloaded from android-x86.org only when you enable ARM apps.
**Only test apps and systems you are authorised to test.**
