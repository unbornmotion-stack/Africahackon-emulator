# Architecture

```
africahackon (one Rust binary, ~10 MB)
├── GUI  (egui/eframe; src/gui/)        ── VNC client ──► QEMU display (127.0.0.1:5900+N)
├── CLI  (src/main.rs)                  ── QMP (TCP)  ──► QEMU control (127.0.0.1:45100+2N)
├── qemu.rs   devices, disks, boot      ── adb (TCP)  ──► Android (127.0.0.1:5555+2k → guest :5555)
├── adb.rs    APKs, ARM, proxy, CA
└── catalog.rs  images, profiles, tiers
```

| File | Role |
|---|---|
| `src/catalog.rs` | Downloadable Android images (with official MD5s), device profiles, hardware tiers |
| `src/fetch.rs` | Image downloads: fastest-mirror selection, parallel 8 MB pieces, resume (`<file>.parts`), MD5 check, offline import |
| `src/qemu.rs` | Device store (`<data>/instances/<name>/config.json`), qcow2 disks, QEMU command line, QMP, snapshots, downloads |
| `src/adb.rs` | adb wrapper: install/uninstall/pull APKs, Houdini ARM bridge, screen recording, system CA install |
| `src/iso.rs` | Minimal ISO9660 reader (extracts kernel + initrd, no 7z needed) |
| `src/vnc.rs` | Minimal RFB client with dirty-rectangle tracking |
| `src/platform.rs` | Linux/Windows differences: paths, acceleration, processes, memory |
| `src/gui/` | `mod.rs` app/state/navigation, `devices.rs`, `wizard.rs`, `player.rs` (device screen + tools), `images.rs`, `settings.rs`, `widgets.rs`, `browser.rs` |

## How a device boots
1. The ISO's `kernel` and `initrd.img` are extracted once into the device folder.
2. QEMU direct-boots them (q35, KVM/WHPX) with `DATA=vda`: the device's own qcow2 disk
   (an empty ext4 template, 16 GB virtual, starts at ~1 MB) becomes `/data`.
   The ISO stays read-only and shared, so ten devices cost one image plus their data.
3. `VIRT_WIFI=0` keeps networking as plain Ethernet so `adb` always connects.
4. The resolution is scaled to fit QEMU's VNC limits (max 2560×2160) while keeping the dp size.
5. After boot, `provision()` re-installs the saved proxy CA, enables Houdini and installs queued APKs.

## Data folders
- Linux: `~/.local/share/rustdroid/` (`images/`, `instances/`). Windows: `%LOCALAPPDATA%\AfricaHackOn\`.
- Override with `RUSTDROID_HOME`. Engine overrides: `QEMU_BIN`, `QEMU_IMG`, `ADB`, `RUSTDROID_ACCEL`, `RUSTDROID_CPU`, `RUSTDROID_RENDERNODE`.
