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

<p align="center">
<img src="docs/screenshots/images-dark.png" width="49%" alt="Android images, dark mode">
<img src="docs/screenshots/devices-light.png" width="49%" alt="Devices, light mode">
</p>

---

## Install

**Works on:** Kali Linux (2020 or newer), Debian 12+, Ubuntu 22.04+ and their derivatives (Parrot, Linux Mint,
Pop!_OS...), and Windows 10/11, on a 64-bit Intel/AMD computer. Tested on clean installs of Kali, Debian 12,
Ubuntu 22.04 and Ubuntu 24.04.

### Kali Linux / Debian / Ubuntu: one-line install (recommended)
Open a terminal and paste:
```sh
curl -fsSL https://raw.githubusercontent.com/unbornmotion-stack/africahackon-emulator/main/install.sh | sh
```
Type your password when asked. The installer:
1. checks your computer is supported,
2. refreshes apt and installs AfricaHackOn with QEMU, adb and curl (and retries if a mirror fails),
3. sets up KVM acceleration for you (no logout needed),
4. runs a **setup check** and tells you exactly what, if anything, still needs fixing,
5. opens AfricaHackOn.

### Kali Linux / Debian / Ubuntu: .deb file
1. Download **`africahackon_amd64.deb`** from [Releases](https://github.com/unbornmotion-stack/africahackon-emulator/releases/latest).
2. In a terminal, go to the folder you saved it in (usually Downloads) and install it:
   ```sh
   cd ~/Downloads
   sudo apt update
   sudo apt install ./africahackon_amd64.deb
   ```
   Keep the `./` in front of the file name, otherwise apt looks for it online.

Then check everything is ready (and fix what can be fixed automatically):
```sh
africahackon doctor --fix
```

### Windows 10 / 11: .exe installer
1. Download **`AfricaHackOn-Setup.exe`** from [Releases](https://github.com/unbornmotion-stack/africahackon-emulator/releases/latest).
2. Double-click it. The installer is not code-signed yet, so if SmartScreen warns, click *More info → Run anyway*.
3. Keep **Windows Hypervisor Platform** ticked (it makes Android fast), click *Install*, and **restart Windows if asked**
   (acceleration only starts working after the restart). QEMU and adb are included; nothing else to install.
4. Leave *Start AfricaHackOn* ticked on the last page and click *Finish*. The app opens with a **setup check**:
   if it shows **Fix** next to *Hardware acceleration*, click it (accept the admin prompt) and restart Windows.

## Run the emulator

### Start it
| | How |
|---|---|
| Kali / Linux | Applications menu → **AfricaHackOn**, or type `africahackon` in a terminal |
| Windows | Start menu → **AfricaHackOn**, or the desktop icon |

Check the top bar: it should say **KVM** (Linux) or **WHPX** (Windows) with a green dot.
An orange dot with **TCG (no KVM)** means Android will be slow; open **Settings & help** for the fix
(also see [Running inside a virtual machine](#running-inside-a-virtual-machine)).

### Create and open your first phone
1. Click **+ New device** (top right).
2. **Android version**: pick the one marked *Recommended* (Android 11 on laptops with 8 GB+ RAM and KVM,
   otherwise Android 10). It is downloaded once (0.75-2.2 GB, with progress, speed and time left;
   *Pause* or *Cancel* at any time, downloads resume where they stopped).
3. **Device**: pick a phone model (e.g. *AfricaHackOn Learner Phone*). **Hardware & options**: keep the suggested tier.
4. Click **Create device** (or **Download … & create** the first time). The phone starts and its screen appears in the app; the first boot takes about a minute
   with KVM (2-3 minutes without). The *Log* bar at the bottom shows progress.
5. Next time, start it from the **Devices** tab with **▶ Start**; each running phone also gets a tab in the top bar.

No internet in class? Get the `.iso` from a classmate or USB stick and use
**Android images → Import image file...** instead of downloading.

### Update or uninstall
- **Update**: *Settings & help → Check for updates*, or run the one-line install again / install the newer `.deb` or `.exe`.
  Your phones and downloaded images are kept.
- **Uninstall**: Linux `sudo apt remove africahackon`; Windows *Settings → Apps → AfricaHackOn → Uninstall*.
  Phones and images stay in `~/.local/share/rustdroid` (Linux) or `%LOCALAPPDATA%\AfricaHackOn` (Windows); delete that folder to free the space.

### Problems?
First run the setup check. In the app it is at the top of **Settings & help** (with **Fix** buttons); in a terminal:
```sh
africahackon doctor          # what is wrong and how to fix it
africahackon doctor --fix    # fix KVM access / load KVM automatically
```

| You see | Do this |
|---|---|
| `apt` errors like *404 Not Found* for other packages | Your package lists are old: `sudo apt update && sudo apt full-upgrade`, then install again (the one-line installer does this for you) |
| Top bar says **TCG (no KVM)** | Click **Fix** in the setup check (or `africahackon doctor --fix`); if it says there is no VT-x/AMD-V, enable it in the BIOS; in a VM, enable nested virtualization (below) |
| The window does not open | Run `africahackon` in a terminal to see why; it retries with software graphics by itself. `africahackon doctor` checks the rest |
| *Android is still starting (adb is offline)* | Wait for the home screen, then try again (normal on the first boot without KVM) |
| Download is slow | It depends on your internet; download once and share the `.iso` with *Import image file...* |
| Windows: Android very slow | Click **Fix** in the setup check (turns on *Windows Hypervisor Platform*), then restart Windows |

### Requirements
| | Minimum | Comfortable |
|---|---|---|
| RAM | 4 GB (Light tier, Android 10) | 8 GB+ |
| Disk | 2 GB free + 0.9-2.2 GB per Android version | 10 GB |
| CPU | 64-bit with VT-x / AMD-V enabled in BIOS | 4+ cores |

## What you get
- **Devices like Genymotion**: pick an Android version, a phone or tablet model and a hardware tier in a 3-step wizard.
- **Android versions**: 10 (Android-x86), 11, 12 and 13 (BlissOS), all tested. Each is downloaded once and shared by all devices.
- **Fast downloads**: the fastest mirrors are picked automatically and each image comes down over 6 connections, resumes if interrupted, and is checked against its official MD5. In a classroom, download once and share the `.iso`: others use *Import image file...* (no internet needed).
- **17 device models**: Tecno Spark 10, Infinix Hot 30, Nokia G21, Samsung Galaxy A14/S10/S23, Redmi Note 12, Pixel 3a/5/7/8 Pro, Nexus 5X, tablets and more, or any custom size.
- **Hardware tiers**: Light (1.5 GB), Standard (2 GB), Performance (4 GB), Maximum (8 GB). The app suggests the best fit for your laptop.
- **APKs**: drag & drop onto the screen, or queue them for first boot. Launch, uninstall, or pull an installed APK back for static analysis.
- **ARM apps**: built in (ARM and ARM64) on Android 11, 12 and 13. Android 10 runs x86 and universal APKs.
- **Light and dark mode** and three **text sizes** (Normal, Large, Extra large): the ☀/🌙 button in the top bar, or *Settings & help → Appearance*. Clear Lato type, and every text colour meets WCAG AA contrast in both themes.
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

Then start the VM (a full start, not a saved state):
- **Linux VM (Kali, Ubuntu...)**: run `africahackon doctor --fix`; the top bar shows **KVM**.
- **Windows VM**: tick *Windows Hypervisor Platform* in *Turn Windows features on or off* (the installer does this),
  restart, and check the top bar shows **WHPX**. Windows inside VirtualBox does not always manage to use it even with
  nested virtualization on (it works more reliably in VMware and Hyper-V); if the top bar still says
  **TCG (WHPX off)**, AfricaHackOn runs in software mode.

Software mode works everywhere but is slower: use Android 10 (the lightest; Android 11-13 are too
heavy), one device at a time, and give the VM 4+ CPU cores and 4 GB+ RAM. Downloads are not affected (they depend
on the network). Testing the Windows version is best done on a real Windows laptop.

## Learning workflow
1. **New device** → Android 11 (or 10 on a 4 GB laptop) → Learner Phone → Standard → *Create*.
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
africahackon import-image Bliss-v14.10.3-x86_64-OFFICIAL-foss-20241012.iso   # from a USB stick, no download
africahackon start --name lab1 --image android-10 --profile pixel-5 --wait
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
- ARM-only APKs do not run on Android 10; use Android 11, 12 or 13 for those.
- Android 10 is a community build: Android-x86 never released 10 officially, so it comes from the project's `q-x86` source branch built by Deboniet ([archive.org](https://archive.org/details/androidx86-10-isos)), checked against its published MD5.
- Android 7.1, 8.1 and 9.0 are retired (devices made with them keep working).
- No Google Play: install apps from APK files.

## License
GPL-3.0-or-later. Bundles/downloads QEMU (GPL-2.0), Android SDK platform-tools (Apache-2.0),
Android-x86 and BlissOS (Apache-2.0/GPL). Intel Houdini is downloaded from android-x86.org only when you enable ARM apps.
**Only test apps and systems you are authorised to test.**
