//! QEMU backend: instance store, qemu-img disks/snapshots, process launch, QMP.
//!
//! Re-implemented from the behaviour of the macOS `rustdroid` binary (same CLI
//! and on-disk layout, same QEMU wiring: virtio disk, user-net with adb
//! hostfwd, VNC on 127.0.0.1, QMP), ported to Linux (KVM) and Windows (WHPX).

use crate::catalog::{self, Family, Image};
use crate::platform::{self, cmd};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Empty ext4 filesystem (16 GiB virtual, ~1 MiB compressed) used as /data.
static DATA_TEMPLATE: &[u8] = include_bytes!("../assets/data-template.qcow2");

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub name: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub adb_port: u16,
    pub vnc_display: u16,
    pub android: String,
    pub resolution: String,
    pub access: String,
    pub model: String,
    pub base: Option<String>,
    pub base_format: String,
    pub iso: Option<String>,
    /// Translate ARM (armeabi-v7a) apps via Houdini.
    pub arm_bridge: bool,
    /// APK files (copied into the instance folder) to install on next boot.
    pub pending_apks: Vec<String>,
    /// Catalog image id (see catalog.rs); empty in configs from v1.0 (inferred from `iso`).
    pub image: String,
    /// Catalog device profile id ("" = custom).
    pub profile: String,
    /// Screen density; 0 = derive from the resolution.
    pub dpi: u32,
    /// "software" (works everywhere) or "gpu" (virgl via the host GPU, Linux).
    pub graphics: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            name: "default".into(),
            memory_mb: 2048,
            cpus: 2,
            adb_port: 5555,
            vnc_display: 1,
            android: "9".into(),
            resolution: "720 x 1280".into(),
            access: "Rooted".into(),
            model: "Generic".into(),
            base: None,
            base_format: "raw".into(),
            iso: None,
            arm_bridge: true,
            pending_apks: vec![],
            image: String::new(),
            profile: "learner".into(),
            dpi: 0,
            graphics: "software".into(),
        }
    }
}

impl Config {
    pub fn resolution_wh(&self) -> Option<(u32, u32)> {
        let s = self.resolution.replace(' ', "");
        let (w, h) = s.split_once(['x', 'X'])?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }
    /// Guest display mode (w, h, dpi) that fits QEMU's VNC server limits
    /// (max 2560x2160, width a multiple of 16), keeping the template's aspect
    /// ratio and dp size: 1080x2400@420 -> 960x2160@373 (same ~411dp width).
    pub fn guest_mode(&self) -> Option<(u32, u32, u32)> {
        let (w, h) = self.resolution_wh()?;
        let base_dpi = if self.dpi > 0 {
            self.dpi as f64
        } else if w.min(h) >= 1400 {
            280.0
        } else if w.min(h) >= 1000 {
            420.0
        } else {
            320.0
        };
        let f = (2560.0 / w as f64).min(2160.0 / h as f64).min(1.0);
        let gw = ((w as f64 * f) as u32) / 16 * 16;
        let gh = ((h as f64 * f) as u32) / 8 * 8;
        let dpi = (base_dpi * gw as f64 / w as f64).round() as u32;
        Some((gw.max(320), gh.max(320), dpi.max(120)))
    }
    /// The catalog image this device boots (None for own disk images).
    pub fn catalog_image(&self) -> Option<&'static Image> {
        catalog::image(&self.image).or_else(|| self.iso.as_deref().and_then(catalog::image_for_file))
    }
    pub fn gpu(&self) -> bool {
        self.graphics == "gpu" && cfg!(unix)
    }
    pub fn adb_serial(&self) -> String {
        format!("127.0.0.1:{}", self.adb_port)
    }
    pub fn vnc_port(&self) -> u16 {
        5900 + self.vnc_display
    }
    pub fn qmp_port(&self) -> u16 {
        45100 + self.vnc_display * 2
    }
    pub fn console_port(&self) -> u16 {
        45101 + self.vnc_display * 2
    }
}

// ---------------------------------------------------------------- paths

pub fn data_root() -> PathBuf {
    platform::data_root()
}
pub fn images_dir() -> PathBuf {
    data_root().join("images")
}
pub fn instances_dir() -> PathBuf {
    data_root().join("instances")
}
pub fn instance_dir(name: &str) -> PathBuf {
    instances_dir().join(name)
}
pub fn disk_path(name: &str) -> PathBuf {
    instance_dir(name).join("disk.qcow2")
}
/// Proxy CA (DER) re-installed as a system CA at every boot.
pub fn ca_path(name: &str) -> PathBuf {
    instance_dir(name).join("ca.der")
}
pub fn apk_dir(name: &str) -> PathBuf {
    instance_dir(name).join("apks")
}
fn config_path(name: &str) -> PathBuf {
    instance_dir(name).join("config.json")
}
fn pid_path(name: &str) -> PathBuf {
    instance_dir(name).join("qemu.pid")
}
fn boot_dir(name: &str) -> PathBuf {
    instance_dir(name).join("boot")
}
pub fn log_path(name: &str) -> PathBuf {
    instance_dir(name).join("qemu.log")
}
pub fn image_path(img: &Image) -> PathBuf {
    images_dir().join(img.file)
}
/// Downloaded completely (curl finished and wrote the .ok marker).
pub fn image_ready(img: &Image) -> bool {
    let p = image_path(img);
    p.exists() && crate::fetch::ok_path(&p).exists()
}
/// Bytes downloaded so far (partial downloads included).
pub fn image_bytes_on_disk(img: &Image) -> u64 {
    crate::fetch::bytes_done(&image_path(img), img.bytes)
}
pub fn delete_image(img: &Image) -> Result<String, String> {
    let users: Vec<String> = list_instances().into_iter().filter(|c| c.catalog_image().map(|i| i.id) == Some(img.id)).map(|c| c.name).collect();
    if !users.is_empty() {
        return Err(format!("{} is used by: {}. Delete those devices first.", img.title, users.join(", ")));
    }
    let p = image_path(img);
    let _ = std::fs::remove_file(p.with_extension("ok"));
    let _ = std::fs::remove_file(p.with_extension("parts"));
    std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(format!("removed {} ({})", img.title, img.build))
}

pub fn valid_tag(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

fn check_name(name: &str) -> Result<(), String> {
    if valid_tag(name) {
        Ok(())
    } else {
        Err(format!("invalid instance name '{name}': use 1-64 ASCII letters, digits, '.', '_' or '-'"))
    }
}

fn qemu_img(args: &[&str]) -> Result<String, String> {
    let bin = platform::qemu_img_bin();
    let out = cmd(&bin).args(args).output().map_err(|e| format!("run qemu-img ({bin}): {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("qemu-img failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

// ---------------------------------------------------------------- config store

pub fn load_config(name: &str) -> Result<Config, String> {
    let s = std::fs::read_to_string(config_path(name)).map_err(|e| format!("instance '{name}': {e}"))?;
    serde_json::from_str(&s).map_err(|e| format!("parse config: {e}"))
}

pub fn save_config(cfg: &Config) -> Result<(), String> {
    std::fs::create_dir_all(instance_dir(&cfg.name)).map_err(|e| format!("write config: {e}"))?;
    let s = serde_json::to_string_pretty(cfg).unwrap();
    std::fs::write(config_path(&cfg.name), s).map_err(|e| format!("write config: {e}"))
}

pub fn list_instances() -> Vec<Config> {
    let mut v: Vec<Config> = std::fs::read_dir(instances_dir())
        .map(|rd| rd.flatten().filter_map(|e| load_config(&e.file_name().to_string_lossy()).ok()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// First adb port / VNC display not used by another instance.
pub fn next_free_ports() -> (u16, u16) {
    let all = list_instances();
    let mut port = 5555;
    while all.iter().any(|c| c.adb_port == port) {
        port += 2;
    }
    let mut disp = 1;
    while all.iter().any(|c| c.vnc_display == disp) {
        disp += 1;
    }
    (port, disp)
}

/// Copy an APK into the instance so it is installed on the next boot.
pub fn queue_apk(name: &str, apk: &Path) -> Result<String, String> {
    let mut cfg = load_config(name)?;
    let dir = apk_dir(name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = apk.file_name().ok_or("bad APK path")?;
    let dest = dir.join(file);
    std::fs::copy(apk, &dest).map_err(|e| format!("{}: {e}", apk.display()))?;
    let d = dest.to_string_lossy().into_owned();
    if !cfg.pending_apks.contains(&d) {
        cfg.pending_apks.push(d);
    }
    save_config(&cfg)?;
    Ok(format!("{} queued for '{name}' (installs on next boot)", file.to_string_lossy()))
}

// ---------------------------------------------------------------- process state

pub fn running_pid(name: &str) -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(pid_path(name)).ok()?.trim().parse().ok()?;
    platform::is_our_qemu(pid, &format!("rustdroid-{name}")).then_some(pid)
}

pub fn is_running(name: &str) -> bool {
    running_pid(name).is_some()
}

pub fn io_counters(name: &str) -> Option<(u64, u64)> {
    platform::io_counters(running_pid(name)?)
}

// ---------------------------------------------------------------- disks / boot files

fn extract_boot_files(name: &str, iso: &Path) -> Result<(PathBuf, PathBuf), String> {
    let dir = boot_dir(name);
    let kernel = dir.join("kernel");
    let initrd = dir.join("initrd.img");
    if !(kernel.exists() && initrd.exists()) {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::iso::extract_root_file(iso, "kernel", &kernel)?;
        crate::iso::extract_root_file(iso, "initrd.img", &initrd)?;
    }
    Ok((kernel, initrd))
}

/// Minimal "newc" cpio archive (what the Linux initramfs loader reads).
fn cpio_newc(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut entry = |ino: usize, name: &str, mode: u32, data: &[u8]| {
        let hdr = format!(
            "070701{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}",
            ino,
            mode,
            0,
            0,
            1,
            0,
            data.len(),
            0,
            0,
            0,
            0,
            name.len() + 1,
            0
        );
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    };
    for (i, (name, data)) in files.iter().enumerate() {
        entry(i + 1, name, 0o100644, data);
    }
    entry(0, "TRAILER!!!", 0, &[]);
    out
}

/// Runs inside the BlissOS initrd (sourced from /scripts, as root, with /system mounted)
/// and enables adb over TCP like Android-x86 has by default: adbd as root, no
/// authorisation prompt. /android is the read-only system image, so the edited
/// prop.default lives in /tmp and is bind-mounted over the original - the same way
/// BlissOS's own initrd overrides device.prop (the mount survives switch_root).
const BLISS_ADB_SCRIPT: &str = r#"# AfricaHackOn: adb over TCP (as root) for the emulator host
# BlissOS 14 keeps these props in etc/prop.default, BlissOS 16 in build.prop.
n=0
for P in /android/system/etc/prop.default /android/system/build.prop; do
  [ -f $P ] || continue
  n=$((n+1))
  busybox sed -e 's/^ro.adb.secure=.*/ro.adb.secure=0/' -e 's/^ro.secure=.*/ro.secure=0/' -e 's/^ro.debuggable=.*/ro.debuggable=1/' $P > /tmp/africahackon$n.prop
  if [ $n = 1 ]; then
    printf 'persist.sys.usb.config=adb\npersist.adb.tcp.port=5555\nservice.adb.tcp.port=5555\npersist.sys.root_access=3\nservice.adb.root=1\n' >> /tmp/africahackon$n.prop
  fi
  busybox mount --bind /tmp/africahackon$n.prop $P
done
"#;

/// Software emulation (no KVM, e.g. inside a VM without nested virtualization):
/// skip the boot animation and the first-boot compilation of every app, which
/// otherwise keep the CPU busy for 10+ minutes and leave adb "offline". Apps then
/// start from the interpreter/JIT instead. Runs inside the initrd like the script
/// above; the edited build.prop lives in /tmp and is bind-mounted over the original.
fn software_speedup_script(api: u32) -> String {
    // Compiler filter names changed in Android 8.0 (API 26).
    // Every app, install and runtime-loaded dex (e.g. Google Play services modules)
    // is only extracted/verified, never fully compiled; the JIT handles hot code.
    let filter = if api >= 26 { "extract" } else { "verify-none" };
    format!(
        r#"# AfricaHackOn: faster boots under software emulation
P=/android/system/build.prop
if [ -f $P ]; then
  busybox sed -e '/^pm.dexopt\./d' -e '/^dalvik.vm.dex2oat-filter=/d' -e '/^debug.sf.nobootanimation=/d' $P > /tmp/africahackon-sw.prop
  echo debug.sf.nobootanimation=1 >> /tmp/africahackon-sw.prop
  for k in first-boot boot install bg-dexopt core-app shared-apk nsys-library forced-dexopt ab-ota; do
    echo pm.dexopt.$k={filter} >> /tmp/africahackon-sw.prop
  done
  echo dalvik.vm.dex2oat-filter={filter} >> /tmp/africahackon-sw.prop
  busybox mount --bind /tmp/africahackon-sw.prop $P
fi
"#
    )
}

/// The image's initrd plus a small extra cpio archive (the kernel unpacks both).
fn initrd_with_scripts(name: &str, initrd: &Path, scripts: &[(&str, &[u8])]) -> Result<PathBuf, String> {
    let mut data = std::fs::read(initrd).map_err(|e| e.to_string())?;
    while data.len() % 4 != 0 {
        data.push(0);
    }
    data.extend(cpio_newc(scripts));
    let out = boot_dir(name).join("initrd-adb.img");
    std::fs::write(&out, data).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Create an instance (config + disk) without starting it.
pub fn create(cfg: &Config) -> Result<(), String> {
    check_name(&cfg.name)?;
    if config_path(&cfg.name).exists() {
        return Err(format!("instance '{}' already exists", cfg.name));
    }
    ensure_disk(cfg)?;
    save_config(cfg)
}

fn ensure_disk(cfg: &Config) -> Result<(), String> {
    let disk = disk_path(&cfg.name);
    if disk.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(instance_dir(&cfg.name)).map_err(|e| e.to_string())?;
    if let Some(base) = &cfg.base {
        let base = std::fs::canonicalize(base).map_err(|e| format!("base image {base}: {e}"))?;
        qemu_img(&["create", "-f", "qcow2", "-F", &cfg.base_format, "-b", &base.to_string_lossy(), &disk.to_string_lossy()])?;
        Ok(())
    } else if cfg.iso.is_some() {
        std::fs::write(&disk, DATA_TEMPLATE).map_err(|e| format!("create disk: {e}"))
    } else {
        Err(format!("no disk at {}; pass --base <image> to create one", disk.display()))
    }
}

pub fn build_args(cfg: &Config) -> Result<Vec<String>, String> {
    let name = &cfg.name;
    let dir = instance_dir(name);
    let mut a: Vec<String> = Vec::new();
    let mut push = |xs: &[&str]| a.extend(xs.iter().map(|s| s.to_string()));

    push(&["-name", &format!("rustdroid-{name}")]);
    // Windows bundle: point QEMU at its firmware folder explicitly.
    if let Some(share) = Path::new(&platform::qemu_bin()).parent().map(|d| d.join("share")).filter(|d| d.join("bios-256k.bin").exists()) {
        push(&["-L", &share.to_string_lossy()]);
    }
    push(&["-machine", "q35"]);
    a.extend(platform::accel_args());
    let mut push = |xs: &[&str]| a.extend(xs.iter().map(|s| s.to_string()));
    push(&["-m", &cfg.memory_mb.to_string(), "-smp", &cfg.cpus.to_string()]);
    push(&["-drive", &format!("file={},if=virtio,format=qcow2", disk_path(name).display())]);

    if let Some(iso) = &cfg.iso {
        push(&["-cdrom", iso]);
        match extract_boot_files(name, Path::new(iso)) {
            Ok((k, mut i)) => {
                // VIRT_WIFI=0: keep the NIC as plain ethernet (DHCP works at boot)
                // DATA=vda:    the instance disk is the persistent /data partition
                let mut cmdline = String::from("root=/dev/ram0 androidboot.selinux=permissive console=ttyS0 VIRT_WIFI=0 SRC= DATA=vda");
                if cfg.catalog_image().map(|i| i.family) == Some(Family::Bliss) {
                    // BlissOS's own "VM Options" boot entries (efi/boot/android.cfg)
                    cmdline.push_str(" quiet SETUPWIZARD=0");
                    // software: no nomodeset, so bochs-drm drives the screen at the EDID size (xres/yres below)
                    cmdline.push_str(if cfg.gpu() { " HWC=drm_minigbm GRALLOC=minigbm_arcvm" } else { " HWACCEL=0" });
                }
                let mut scripts: Vec<(&str, Vec<u8>)> = Vec::new();
                if cfg.catalog_image().map(|i| i.family) == Some(Family::Bliss) {
                    scripts.push(("scripts/99-africahackon", BLISS_ADB_SCRIPT.as_bytes().to_vec()));
                }
                if platform::software_emulation() {
                    let api = cfg.catalog_image().map(|i| i.api).unwrap_or(25);
                    scripts.push(("scripts/98-africahackon-sw", software_speedup_script(api).into_bytes()));
                }
                if !scripts.is_empty() {
                    let refs: Vec<(&str, &[u8])> = scripts.iter().map(|(n, d)| (*n, d.as_slice())).collect();
                    i = initrd_with_scripts(name, &i, &refs)?;
                }
                if let Some((w, h, dpi)) = cfg.guest_mode() {
                    cmdline.push_str(&format!(" video={w}x{h} UVESA_MODE={w}x{h} DPI={dpi}"));
                }
                push(&["-kernel", &k.to_string_lossy(), "-initrd", &i.to_string_lossy(), "-append", &cmdline]);
            }
            Err(_) => push(&["-boot", "d"]),
        }
    }

    push(&["-netdev", &format!("user,id=net0,hostfwd=tcp:127.0.0.1:{}-:5555", cfg.adb_port), "-device", "virtio-net-pci,netdev=net0,romfile="]);
    if cfg.gpu() {
        // virgl: the guest renders with the host GPU; egl-headless still feeds VNC.
        let (w, h, _) = cfg.guest_mode().unwrap_or((720, 1280, 320));
        push(&["-vga", "none", "-device", &format!("virtio-vga-gl,xres={w},yres={h}")]);
    } else {
        // xres/yres: preferred mode in the EDID, which DRM-based images (BlissOS) follow
        let (w, h, _) = cfg.guest_mode().unwrap_or((720, 1280, 320));
        push(&["-vga", "none", "-device", &format!("VGA,vgamem_mb=64,xres={w},yres={h}")]);
    }
    push(&["-device", "qemu-xhci", "-device", "usb-tablet"]);
    push(&["-vnc", &format!("127.0.0.1:{}", cfg.vnc_display)]);
    push(&["-qmp", &format!("tcp:127.0.0.1:{},server=on,wait=off", cfg.qmp_port())]);
    push(&[
        "-chardev",
        &format!("socket,id=ser0,host=127.0.0.1,port={},server=on,wait=off,logfile={}", cfg.console_port(), dir.join("console.log").display()),
        "-serial",
        "chardev:ser0",
    ]);
    if cfg.gpu() {
        let display = match platform::render_node() {
            Some(n) => format!("egl-headless,rendernode={n}"),
            None => "egl-headless".into(),
        };
        push(&["-display", &display]);
    } else {
        push(&["-display", "none"]);
    }
    push(&["-D", &log_path(name).to_string_lossy()]);
    if cfg!(unix) {
        push(&["-pidfile", &pid_path(name).to_string_lossy(), "-daemonize"]);
    }
    Ok(a)
}

pub fn start(cfg: &Config) -> Result<String, String> {
    check_name(&cfg.name)?;
    if is_running(&cfg.name) {
        return Err(format!("instance '{}' is already running", cfg.name));
    }
    ensure_disk(cfg)?;
    save_config(cfg)?;
    let _ = std::fs::remove_file(pid_path(&cfg.name));
    let _ = std::fs::remove_file(log_path(&cfg.name));
    let args = build_args(cfg)?;
    let bin = platform::qemu_bin();
    let log = || std::fs::read_to_string(log_path(&cfg.name)).unwrap_or_default().trim().to_string();

    if cfg!(unix) {
        let out = cmd(&bin).args(&args).stdin(Stdio::null()).output().map_err(|e| format!("spawn {bin}: {e}"))?;
        if !out.status.success() {
            return Err(format!("QEMU failed to start: {} {}", String::from_utf8_lossy(&out.stderr).trim(), log()));
        }
    } else {
        let errlog = std::fs::File::create(instance_dir(&cfg.name).join("qemu-stderr.log")).map_err(|e| e.to_string())?;
        let mut child =
            cmd(&bin).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(errlog).spawn().map_err(|e| format!("spawn {bin}: {e}"))?;
        std::fs::write(pid_path(&cfg.name), child.id().to_string()).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(2500));
        if let Ok(Some(st)) = child.try_wait() {
            let err = std::fs::read_to_string(instance_dir(&cfg.name).join("qemu-stderr.log")).unwrap_or_default();
            return Err(format!("QEMU exited ({st}): {} {}", err.trim(), log()));
        }
    }
    let pid = running_pid(&cfg.name).map(|p| p.to_string()).unwrap_or("?".into());
    let what = match cfg.catalog_image() {
        Some(i) => format!("booting {} ({})", i.title, i.build),
        None => "booting".into(),
    };
    Ok(format!(
        "instance '{}' {what} (pid {pid})\n  vnc: 127.0.0.1:{} (port {})\n  adb: adb connect 127.0.0.1:{} (once the guest boots)",
        cfg.name,
        cfg.vnc_display,
        cfg.vnc_port(),
        cfg.adb_port
    ))
}

// ---------------------------------------------------------------- QMP

pub struct Qmp {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Qmp {
    pub fn connect(name: &str) -> Result<Self, String> {
        let cfg = load_config(name)?;
        let addr = format!("127.0.0.1:{}", cfg.qmp_port()).parse().unwrap();
        let s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("QMP connect {addr}: {e}"))?;
        s.set_read_timeout(Some(Duration::from_secs(5))).ok();
        let writer = s.try_clone().map_err(|e| e.to_string())?;
        let mut q = Qmp { reader: BufReader::new(s), writer };
        q.read_msg()?; // greeting
        q.exec("qmp_capabilities")?;
        Ok(q)
    }

    fn read_msg(&mut self) -> Result<serde_json::Value, String> {
        let mut line = String::new();
        let n = self.reader.read_line(&mut line).map_err(|e| format!("QMP read: {e}"))?;
        if n == 0 {
            return Err("QMP read: connection closed".into());
        }
        serde_json::from_str(&line).map_err(|e| format!("bad QMP message: {e}"))
    }

    pub fn exec(&mut self, cmd: &str) -> Result<serde_json::Value, String> {
        self.exec_args(cmd, "")
    }

    /// `args_json` is a JSON object string, or "" for none.
    pub fn exec_args(&mut self, cmd: &str, args_json: &str) -> Result<serde_json::Value, String> {
        let msg = if args_json.is_empty() {
            format!("{{\"execute\":\"{cmd}\"}}\n")
        } else {
            format!("{{\"execute\":\"{cmd}\",\"arguments\":{args_json}}}\n")
        };
        self.writer.write_all(msg.as_bytes()).map_err(|e| format!("QMP write: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if Instant::now() > deadline {
                return Err(format!("QMP timeout: {cmd}"));
            }
            let v = self.read_msg()?;
            if let Some(r) = v.get("return") {
                return Ok(r.clone());
            }
            if let Some(e) = v.get("error") {
                return Err(format!("QMP {cmd}: {}", e.get("desc").and_then(|d| d.as_str()).unwrap_or("unknown error")));
            }
        }
    }
}

pub fn status(name: &str) -> String {
    if !is_running(name) {
        return "Powered off".into();
    }
    match Qmp::connect(name).and_then(|mut q| q.exec("query-status")) {
        Ok(v) => v.get("status").and_then(|s| s.as_str()).unwrap_or("unknown").to_string(),
        Err(_) => "running".into(),
    }
}

/// Graceful ACPI power-down, then QMP quit, then kill; waits for full exit.
pub fn stop(name: &str) -> Result<String, String> {
    let Some(pid) = running_pid(name) else {
        return Ok(format!("instance '{name}' is not running"));
    };
    // Fast and safe: flush Android's file writes (`sync`, at most 3 s), then tell QEMU
    // to quit, which closes the disk images cleanly. A guest power-down (ACPI) is not
    // used: Android-x86 often shows a dialog or takes a minute without KVM.
    if let Ok(c) = load_config(name) {
        let serial = c.adb_serial();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::adb::shell(&serial, "sync"));
        });
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
    if let Ok(mut q) = Qmp::connect(name) {
        let _ = q.exec("quit");
    }
    let wait = |secs| {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(secs) && platform::pid_alive(pid) {
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait(5);
    if platform::pid_alive(pid) {
        platform::kill(pid);
        wait(3);
    }
    let _ = std::fs::remove_file(pid_path(name));
    Ok(format!("instance '{name}' stopped"))
}

// ---------------------------------------------------------------- delete / clone

pub fn delete(name: &str) -> Result<String, String> {
    check_name(name)?;
    if is_running(name) {
        return Err(format!("instance '{name}' is running"));
    }
    std::fs::remove_dir_all(instance_dir(name)).map_err(|e| format!("delete failed: {e}"))?;
    Ok(format!("deleted '{name}'"))
}

pub fn clone_instance(name: &str) -> Result<String, String> {
    if is_running(name) {
        return Err(format!("instance '{name}' is running"));
    }
    let src = load_config(name)?;
    let mut new_name = format!("{name}-clone");
    let mut i = 2;
    while instance_dir(&new_name).exists() {
        new_name = format!("{name}-clone-{i}");
        i += 1;
    }
    check_name(&new_name)?;
    let (port, disp) = next_free_ports();
    let mut cfg = src.clone();
    cfg.name = new_name.clone();
    cfg.adb_port = port;
    cfg.vnc_display = disp;
    cfg.pending_apks.clear();
    std::fs::create_dir_all(instance_dir(&new_name)).map_err(|e| format!("clone failed: {e}"))?;
    if let Err(e) = std::fs::copy(disk_path(name), disk_path(&new_name)) {
        let _ = std::fs::remove_dir_all(instance_dir(&new_name));
        return Err(format!("clone failed: {e}"));
    }
    save_config(&cfg)?;
    Ok(format!("cloned '{name}' to '{new_name}'"))
}

// ---------------------------------------------------------------- snapshots (powered-off disk)

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub tag: String,
    pub date: String,
}

pub fn snapshots(name: &str) -> Result<Vec<Snapshot>, String> {
    let disk = disk_path(name);
    if !disk.exists() {
        return Err(format!("no disk at {}", disk.display()));
    }
    let out = qemu_img(&["snapshot", "-U", "-l", &disk.to_string_lossy()])?;
    Ok(out
        .lines()
        .skip_while(|l| !l.starts_with("ID"))
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let di = f.iter().position(|s| s.len() == 10 && s.chars().nth(4) == Some('-'))?;
            Some(Snapshot { tag: f.get(1)?.to_string(), date: format!("{} {}", f[di], f.get(di + 1).unwrap_or(&"")) })
        })
        .collect())
}

fn snapshot_op(name: &str, flag: &str, tag: &str) -> Result<(), String> {
    if !valid_tag(tag) {
        return Err(format!("invalid snapshot tag '{tag}': use 1-64 ASCII letters, digits, '.', '_' or '-'"));
    }
    if is_running(name) {
        return Err("Stop the device to create, apply, or delete snapshots.".into());
    }
    qemu_img(&["snapshot", flag, tag, &disk_path(name).to_string_lossy()]).map(|_| ())
}
pub fn snapshot_create(name: &str, tag: &str) -> Result<(), String> {
    snapshot_op(name, "-c", tag)
}
pub fn snapshot_apply(name: &str, tag: &str) -> Result<(), String> {
    snapshot_op(name, "-a", tag)
}
pub fn snapshot_delete(name: &str, tag: &str) -> Result<(), String> {
    snapshot_op(name, "-d", tag)
}

// ---------------------------------------------------------------- downloads

/// Blocking download with resume (curl ships with Kali and Windows 10/11).
pub fn download(url: &str, dest: &Path, expected: u64, progress: impl Fn(u64, u64)) -> Result<PathBuf, String> {
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let done_marker = dest.with_extension("ok");
    if dest.exists() && done_marker.exists() {
        return Ok(dest.to_path_buf());
    }
    let mut child = cmd("curl")
        .args(["--fail", "--location", "--retry", "3", "--continue-at", "-", "-sS", "--output"])
        .arg(dest)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("run curl: {e}"))?;
    loop {
        let have = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
        progress(have, expected.max(have));
        match child.try_wait() {
            Ok(Some(st)) => {
                if st.success() {
                    let _ = std::fs::write(&done_marker, b"");
                    return Ok(dest.to_path_buf());
                }
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                return Err(format!("download failed: {}", err.trim()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Parallel multi-mirror download with resume and MD5 check (see fetch.rs).
pub fn download_image(img: &Image, progress: impl Fn(u64, u64), log: impl Fn(String)) -> Result<PathBuf, String> {
    crate::fetch::fetch(img.url, &image_path(img), img.bytes, Some(img.md5), &progress, &log)
}

/// Pause (`discard` = false) or cancel and delete (`discard` = true) a download.
pub fn stop_download(img: &Image, discard: bool) {
    crate::fetch::stop(&image_path(img), discard)
}

/// Add an image file copied from elsewhere (USB stick, classroom share). The catalog
/// entry is found by size and the copy is verified against its MD5.
pub fn import_image(src: &Path, progress: impl Fn(u64, u64)) -> Result<&'static Image, String> {
    let len = std::fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?.len();
    let name = src.file_name().unwrap_or_default().to_string_lossy();
    let img = crate::catalog::IMAGES
        .iter()
        .find(|i| i.bytes == len || i.file == name)
        .ok_or(format!("{name} is not one of the Android images AfricaHackOn knows (wrong file or incomplete copy)"))?;
    crate::fetch::import(src, &image_path(img), Some(img.md5), &progress)?;
    Ok(img)
}

/// Fetch the Houdini ARM translator matching this device's Android version.
pub fn download_houdini(cfg: &Config) -> Result<PathBuf, String> {
    let img = cfg.catalog_image().ok_or("ARM translation is only available for the built-in Android images")?;
    let (url, file, bytes) = img.houdini.ok_or(format!("{} cannot run ARM-only apps; use x86/universal APKs, or Android 11, 12 or 13 (ARM and ARM64 built in)", img.title))?;
    download(url, &images_dir().join(file), bytes, |_, _| {})
}
