// No console window for the GUI on Windows (CLI attaches to the parent console).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod adb;
mod catalog;
mod doctor;
mod fetch;
mod gui;
mod iso;
mod platform;
mod provision;
mod qemu;
mod vnc;

use std::path::Path;
use std::time::Duration;

const USAGE: &str = "africahackon - lightweight Android emulator for mobile security learning (QEMU + Android-x86)

USAGE:
    africahackon                         open the GUI
    africahackon doctor [--fix]          check this computer is ready (QEMU, adb, KVM/WHPX, disk, internet)
    africahackon --version
    africahackon images                  list downloadable Android versions
    africahackon profiles                list device models (phones, tablets)
    africahackon get-android [--image ID]   download an Android version and create a device for it
    africahackon import-image FILE.iso      add an Android image copied from a USB stick / another laptop
    africahackon start  [OPTIONS]        start (or create + start) a device
    africahackon stop   [--name NAME]
    africahackon status [--name NAME]
    africahackon list                    list devices
    africahackon install APK... [--name NAME]   install APKs (queued if the device is off)
    africahackon apps   [--name NAME]           list installed user apps
    africahackon pull   PACKAGE [--name NAME]   copy an installed APK to the host (static analysis)
    africahackon arm    [--name NAME]           enable ARM (armeabi-v7a) apps via Houdini
    africahackon proxy  HOST:PORT|off [--name NAME]   guest HTTP proxy (10.0.2.2 = this computer)
    africahackon install-ca CERT [--name NAME]        install a system CA (PEM or DER: Burp, mitmproxy)
    africahackon snapshot list|create|apply|delete [TAG] [--name NAME]
    africahackon clone  [--name NAME]

START OPTIONS:
    --name NAME          device name                   [default: android-x86 if it exists, else default]
    --image ID           Android version (see: images) [default: android-x86-7.1]
    --profile ID         device model (see: profiles)  [default: learner]
    --gpu                GPU graphics via virgl (Linux)
    --iso ISO            boot an Android-x86 ISO (persistent /data disk)
    --base IMAGE         base disk image for the qcow2 overlay (first start only)
    --base-format FMT    raw|qcow2                     [default: raw]
    --memory MB          guest RAM in MiB              [default: 2048]
    --cpus N             guest vCPUs                   [default: 2]
    --adb-port PORT      host port forwarded to 5555   [default: 5555]
    --vnc-display N      QEMU VNC display (5900 + N)   [default: 1]
    --resolution WxH     screen size                   [default: 720x1280]
    --wait               wait for boot, enable ARM apps, install queued APKs

QEMU_BIN / QEMU_IMG / ADB override the helper programs. RUSTDROID_HOME overrides the data folder.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        open_gui();
        return;
    }
    platform::attach_console();
    if matches!(args[0].as_str(), "--version" | "-V" | "version") {
        println!("africahackon {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args[0] == "doctor" {
        println!("AfricaHackOn {} setup check\n", env!("CARGO_PKG_VERSION"));
        let mut checks = doctor::run();
        if args.iter().any(|a| a == "--fix") {
            let fixes: Vec<_> = checks.iter().filter_map(|c| c.fix).collect();
            for f in &fixes {
                println!("fixing: {f:?}");
                println!("  {}", doctor::apply(*f).unwrap_or_else(|e| format!("error: {e}")));
            }
            if !fixes.is_empty() {
                println!();
                checks = doctor::run();
            }
        } else if checks.iter().any(|c| c.fix.is_some()) {
            println!("(run 'africahackon doctor --fix' to fix the items marked Fix automatically)\n");
        }
        let good = doctor::print(&checks);
        println!("\n{}", if good { "Ready. Start the app from the menu, or run: africahackon" } else { "Fix the FAIL items above, then run: africahackon doctor" });
        std::process::exit(if good { 0 } else { 1 });
    }
    match cli(&args) {
        Ok(msg) => {
            use std::io::Write;
            let _ = writeln!(std::io::stdout(), "{msg}");
        }
        Err(e) => {
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "error: {e}");
            std::process::exit(1);
        }
    }
}

/// Open the GUI. On Linux, if the graphics driver cannot give us OpenGL (some
/// VMs, remote desktops, broken drivers), retry once with Mesa's software renderer.
fn open_gui() {
    #[cfg(unix)]
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("africahackon: no desktop session found (DISPLAY/WAYLAND_DISPLAY not set).");
        eprintln!("Start it from the applications menu of your desktop, or use the command line: africahackon --help");
        std::process::exit(1);
    }
    let Err(e) = gui::run() else { return };
    #[cfg(unix)]
    if std::env::var_os("AFRICAHACKON_SOFTWARE_GL").is_none() {
        eprintln!("GUI: {e} - retrying with software rendering");
        if let Ok(exe) = std::env::current_exe() {
            let status = std::process::Command::new(exe)
                .env("AFRICAHACKON_SOFTWARE_GL", "1")
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env("WINIT_UNIX_BACKEND", "x11")
                .status();
            std::process::exit(status.map(|s| s.code().unwrap_or(1)).unwrap_or(1));
        }
    }
    eprintln!("GUI: {e}");
    platform::attach_console();
    eprintln!("The window could not open. Run 'africahackon doctor' and see the README's Problems section.");
    std::process::exit(1);
}

fn running_serial(name: &str) -> Result<String, String> {
    let cfg = qemu::load_config(name)?;
    if !qemu::is_running(name) {
        return Err(format!("device '{name}' is not running (africahackon start --name {name})"));
    }
    Ok(cfg.adb_serial())
}

/// Wait for boot and run the shared post-boot setup (CA, ARM, queued APKs).
fn provision(name: &str) -> Result<String, String> {
    let log = |m: String| eprintln!("{m}");
    if !provision::run(name, &log)? {
        let cfg = qemu::load_config(name)?;
        adb::wait_for_boot(&cfg.adb_serial(), Duration::from_secs(900))?;
    }
    Ok(format!("'{name}' is ready"))
}

fn cli(args: &[String]) -> Result<String, String> {
    let cmd = args[0].as_str();
    let mut name: Option<String> = None;
    let mut opts: Vec<(String, String)> = Vec::new();
    let mut pos: Vec<String> = Vec::new();
    let mut wait = false;
    let mut gpu = false;
    let mut i = 1;
    while i < args.len() {
        let k = &args[i];
        match k.as_str() {
            "-h" | "--help" => return Ok(USAGE.into()),
            "--wait" => wait = true,
            "--gpu" => gpu = true,
            _ if !k.starts_with("--") => pos.push(k.clone()),
            _ => {
                let v = args.get(i + 1).ok_or(format!("{k} needs a value"))?.clone();
                if k == "--name" {
                    name = Some(v);
                } else {
                    opts.push((k.clone(), v));
                }
                i += 1;
            }
        }
        i += 1;
    }
    let name = name.unwrap_or_else(|| if qemu::instance_dir("android-x86").exists() { "android-x86".into() } else { "default".into() });
    let num = |k: &str, v: &str| -> Result<u32, String> {
        v.parse::<u32>().ok().filter(|n| *n > 0).ok_or(format!("invalid {k} '{v}': must be a non-zero number"))
    };

    match cmd {
        "start" => {
            let existing = qemu::load_config(&name).ok();
            let mut cfg = existing.unwrap_or_else(|| {
                let (port, disp) = qemu::next_free_ports();
                qemu::Config { name: name.clone(), adb_port: port, vnc_display: disp, ..Default::default() }
            });
            for (k, v) in &opts {
                match k.as_str() {
                    "--base" => cfg.base = Some(v.clone()),
                    "--base-format" => {
                        if v != "raw" && v != "qcow2" {
                            return Err(format!("invalid --base-format '{v}': raw|qcow2"));
                        }
                        cfg.base_format = v.clone()
                    }
                    "--iso" => cfg.iso = Some(std::fs::canonicalize(v).map_err(|e| format!("{v}: {e}"))?.to_string_lossy().into()),
                    "--memory" => cfg.memory_mb = num(k, v)?,
                    "--cpus" => cfg.cpus = num(k, v)?,
                    "--adb-port" => cfg.adb_port = num(k, v)? as u16,
                    "--vnc-display" => cfg.vnc_display = v.parse().map_err(|_| format!("invalid {k} '{v}'"))?,
                    "--resolution" => cfg.resolution = v.to_lowercase().replace('x', " x "),
                    "--image" => {
                        let img = catalog::image(v).ok_or(format!("unknown image '{v}' (see: africahackon images)"))?;
                        if !qemu::image_ready(img) {
                            return Err(format!("{} is not downloaded yet: africahackon get-android --image {v}", img.title));
                        }
                        cfg.image = img.id.into();
                        cfg.android = img.version.into();
                        cfg.iso = Some(qemu::image_path(img).to_string_lossy().into());
                        if cfg.memory_mb < img.min_ram_mb {
                            cfg.memory_mb = img.min_ram_mb;
                        }
                    }
                    "--profile" => {
                        let p = catalog::profile(v).ok_or(format!("unknown profile '{v}' (see: africahackon profiles)"))?;
                        cfg.profile = p.id.into();
                        cfg.model = format!("{} {}", p.maker, p.name);
                        cfg.resolution = format!("{} x {}", p.width, p.height);
                        cfg.dpi = p.dpi;
                    }
                    _ => return Err(format!("unknown option {k}\n\n{USAGE}")),
                }
            }
            if gpu {
                cfg.graphics = "gpu".into();
            }
            let def = catalog::default_image();
            if cfg.iso.is_none() && cfg.base.is_none() && qemu::image_ready(def) {
                cfg.iso = Some(qemu::image_path(def).to_string_lossy().into());
                cfg.image = def.id.into();
            }
            let msg = qemu::start(&cfg)?;
            if wait {
                Ok(format!("{msg}\n{}", provision(&name)?))
            } else {
                Ok(msg)
            }
        }
        "stop" => qemu::stop(&name),
        "status" => {
            let cfg = qemu::load_config(&name)?;
            Ok(format!(
                "device '{name}': {}\n  vnc: 127.0.0.1:{} (port {})\n  adb: {}\n  queued APKs: {}",
                qemu::status(&name),
                cfg.vnc_display,
                cfg.vnc_port(),
                cfg.adb_serial(),
                cfg.pending_apks.len()
            ))
        }
        "list" => {
            let v = qemu::list_instances();
            if v.is_empty() {
                return Ok("No devices. Run: africahackon get-android".into());
            }
            Ok(v.iter()
                .map(|c| format!("{:<20} {:<12} {} MB  {}  adb {}", c.name, qemu::status(&c.name), c.memory_mb, c.resolution, c.adb_serial()))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "install" => {
            if pos.is_empty() {
                return Err("install needs one or more .apk files".into());
            }
            let mut out = vec![];
            for apk in &pos {
                let p = Path::new(apk);
                if !p.is_file() {
                    out.push(format!("error: {apk}: not found"));
                    continue;
                }
                out.push(if qemu::is_running(&name) {
                    adb::install_apk(&qemu::load_config(&name)?.adb_serial(), p).unwrap_or_else(|e| format!("error: {e}"))
                } else {
                    qemu::queue_apk(&name, p).unwrap_or_else(|e| format!("error: {e}"))
                });
            }
            Ok(out.join("\n"))
        }
        "apps" => Ok(adb::list_packages(&running_serial(&name)?)?.join("\n")),
        "pull" => adb::pull_apk(&running_serial(&name)?, pos.first().ok_or("pull needs a package name (see: africahackon apps)")?),
        "arm" => {
            let serial = running_serial(&name)?;
            let mut cfg = qemu::load_config(&name)?;
            if cfg.catalog_image().is_some_and(|i| i.arm_builtin) {
                return Ok("ARM apps (armeabi-v7a and arm64-v8a) are built into this Android image".into());
            }
            let r = qemu::download_houdini(&cfg).and_then(|p| adb::enable_arm(&serial, &p))?;
            cfg.arm_bridge = true;
            qemu::save_config(&cfg)?;
            Ok(r)
        }
        "images" => Ok(catalog::IMAGES
            .iter()
            .filter(|i| i.listed || qemu::image_bytes_on_disk(i) > 0)
            .map(|i| {
                let part = qemu::image_bytes_on_disk(i);
                let st = if qemu::image_ready(i) {
                    "downloaded".to_string()
                } else if part > 0 {
                    format!("{}% (resume with get-android)", part * 100 / i.bytes.max(1))
                } else {
                    String::new()
                };
                let tag = match i.stability {
                    catalog::Stability::Tested => "tested",
                    catalog::Stability::Experimental => "experimental",
                };
                format!("{:<17} {:<20} API {:<3} {:>7}  {:<12} {st}", i.id, i.title, i.api, catalog::human_bytes(i.bytes), tag)
            })
            .collect::<Vec<_>>()
            .join("\n")),
        "profiles" => Ok(catalog::PROFILES
            .iter()
            .map(|p| format!("{:<16} {:<28} {:>4}x{:<4} {} dpi", p.id, format!("{} {}", p.maker, p.name), p.width, p.height, p.dpi))
            .collect::<Vec<_>>()
            .join("\n")),
        "import-image" => {
            let f = pos.first().ok_or("usage: africahackon import-image FILE.iso")?;
            let img = qemu::import_image(Path::new(f), |a, b| eprint!("\rcopying and verifying: {} / {} MB   ", a >> 20, b >> 20))?;
            eprintln!();
            Ok(format!("{} imported and verified. Create a device: africahackon start --name lab1 --image {} --wait", img.title, img.id))
        }
        "get-android" => {
            let id = opts.iter().find(|(k, _)| k == "--image").map(|(_, v)| v.as_str()).unwrap_or(catalog::default_image().id);
            let img = catalog::image(id).ok_or(format!("unknown image '{id}' (see: africahackon images)"))?;
            let t0 = std::time::Instant::now();
            let start = qemu::image_bytes_on_disk(img);
            let iso = qemu::download_image(
                img,
                |have, total| {
                    let rate = have.saturating_sub(start) as f64 / t0.elapsed().as_secs_f64().max(0.1);
                    let eta = if rate > 1.0 { format!(" ({:.0} min left)", (total - have.min(total)) as f64 / rate / 60.0) } else { String::new() };
                    eprint!("\rdownloading {}: {} / {} MB  {:.1} MB/s{eta}    ", img.title, have >> 20, total >> 20, rate / 1048576.0);
                },
                |m| eprintln!("\n{m}"),
            )?;
            eprintln!();
            let dev = if img.id == catalog::default_image().id { "android-x86".to_string() } else { img.id.to_string() };
            if qemu::instance_dir(&dev).exists() {
                return Ok(format!("device '{dev}' already exists. Start it with: africahackon start --name {dev} --wait"));
            }
            let (port, disp) = qemu::next_free_ports();
            let cfg = qemu::Config {
                name: dev.clone(),
                iso: Some(iso.to_string_lossy().into()),
                image: img.id.into(),
                android: img.version.into(),
                memory_mb: img.min_ram_mb.max(2048),
                graphics: if img.gpu_recommended && cfg!(unix) { "gpu".into() } else { "software".into() },
                arm_bridge: img.houdini.is_some(),
                adb_port: port,
                vnc_display: disp,
                ..Default::default()
            };
            qemu::create(&cfg)?;
            Ok(format!("created device '{dev}'. Start it with: africahackon start --name {dev} --wait"))
        }
        "clone" => qemu::clone_instance(&name),
        "snapshot" => {
            let tag = pos.get(1).cloned().unwrap_or_default();
            match pos.first().map(|s| s.as_str()).unwrap_or("list") {
                "list" => {
                    let l = qemu::snapshots(&name)?;
                    if l.is_empty() {
                        return Ok("No snapshots.".into());
                    }
                    Ok(l.iter().map(|s| format!("{}\t{}", s.tag, s.date)).collect::<Vec<_>>().join("\n"))
                }
                "create" => qemu::snapshot_create(&name, &tag).map(|_| format!("snapshot '{tag}' created")),
                "apply" => qemu::snapshot_apply(&name, &tag).map(|_| format!("snapshot '{tag}' applied")),
                "delete" => qemu::snapshot_delete(&name, &tag).map(|_| format!("snapshot '{tag}' deleted")),
                o => Err(format!("unknown snapshot action '{o}'")),
            }
        }
        "proxy" => {
            let serial = running_serial(&name)?;
            let p = pos.first().ok_or("proxy needs HOST:PORT or off")?;
            let v = if p == "off" { ":0".to_string() } else { p.clone() };
            adb::shell(&serial, &format!("settings put global http_proxy {v}")).map(|_| format!("proxy set to {v}"))
        }
        "install-ca" => adb::install_system_ca(&running_serial(&name)?, Path::new(pos.first().ok_or("install-ca needs a certificate file")?)),
        "help" | "-h" | "--help" => Ok(USAGE.into()),
        _ => Err(format!("unknown command '{cmd}'\n\n{USAGE}")),
    }
}
