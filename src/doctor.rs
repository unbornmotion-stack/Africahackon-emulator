//! Setup check ("doctor"): is everything this computer needs in place, and how to
//! fix what is not. Shared by `africahackon doctor`, the installer and the GUI's
//! first-run check, so learners on any machine get the same, concrete advice.

use crate::platform::{self, cmd};
use std::process::Stdio;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Ok,
    /// Works, but slower or limited.
    Warn,
    /// Android cannot run until this is fixed.
    Fail,
}

/// Something the app can fix itself (asks for the admin password when needed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fix {
    /// Linux: give this user access to /dev/kvm now and for future logins.
    KvmAccess,
    /// Linux: load the KVM kernel module.
    #[cfg_attr(windows, allow(dead_code))]
    KvmModule,
    /// Windows: turn on Windows Hypervisor Platform (then restart).
    #[cfg_attr(not(windows), allow(dead_code))]
    EnableWhpx,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub title: &'static str,
    pub level: Level,
    /// What was found.
    pub status: String,
    /// What to do about it (empty when Ok).
    pub advice: Vec<String>,
    pub fix: Option<Fix>,
}

fn ok(title: &'static str, status: String) -> Check {
    Check { title, level: Level::Ok, status, advice: vec![], fix: None }
}

fn first_line(bin: &str, arg: &str) -> Option<String> {
    let out = cmd(bin).arg(arg).stdin(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    // "QEMU emulator version 9.2.0 (Debian ...)" -> "QEMU emulator version 9.2.0"
    out.status.success().then(|| text.lines().next().unwrap_or("").split(" (").next().unwrap_or("").trim().to_string())
}

fn install_hint(pkg: &str) -> String {
    if cfg!(windows) {
        "Reinstall AfricaHackOn (AfricaHackOn-Setup.exe) - it includes this tool.".into()
    } else {
        format!("Install it:  sudo apt update && sudo apt install {pkg}")
    }
}

fn tool_check(title: &'static str, bin: String, arg: &str, pkg: &str) -> Check {
    match first_line(&bin, arg) {
        Some(v) => ok(title, v),
        None => Check { title, level: Level::Fail, status: format!("not found ({bin})"), advice: vec![install_hint(pkg)], fix: None },
    }
}

#[cfg(unix)]
fn cpu_has_virt() -> bool {
    std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("flags"))
        .any(|l| l.split_whitespace().any(|f| f == "vmx" || f == "svm"))
}

#[cfg(unix)]
fn accel_check() -> Check {
    const T: &str = "Hardware acceleration";
    if platform::kvm_available() {
        return ok(T, "KVM - Android runs at full speed".into());
    }
    let vm = platform::virtual_machine();
    let slow = "Without it Android still runs, in software emulation (much slower; use Android 10).".to_string();
    if std::path::Path::new("/dev/kvm").exists() {
        return Check {
            title: T,
            level: Level::Warn,
            status: "KVM is there, but this user may not use it yet".into(),
            advice: vec!["Click Fix in the app, or run:  africahackon doctor --fix".into(), slow],
            fix: Some(Fix::KvmAccess),
        };
    }
    if cpu_has_virt() {
        return Check {
            title: T,
            level: Level::Warn,
            status: "the CPU supports it, but the KVM module is not loaded".into(),
            advice: vec!["Click Fix in the app, or run:  africahackon doctor --fix".into(), slow],
            fix: Some(Fix::KvmModule),
        };
    }
    let mut advice = match vm {
        Some(vm) => {
            let mut v = vec![format!("This computer is a {vm} virtual machine without nested virtualization:")];
            v.extend(platform::nested_virt_steps(vm));
            v
        }
        None => vec!["Turn on Intel VT-x / AMD-V (SVM) in the BIOS/UEFI settings, then restart.".into()],
    };
    advice.push(slow);
    Check { title: T, level: Level::Warn, status: "not available (software emulation, slow)".into(), advice, fix: None }
}

#[cfg(windows)]
fn accel_check() -> Check {
    const T: &str = "Hardware acceleration";
    if platform::whpx_available() {
        return ok(T, "Windows Hypervisor Platform - Android runs at full speed".into());
    }
    let enabled = platform::whpx_feature_installed();
    Check {
        title: T,
        level: Level::Warn,
        status: if enabled {
            "Windows Hypervisor Platform is on but not running yet".into()
        } else {
            "Windows Hypervisor Platform is off (software emulation, slow)".into()
        },
        advice: if enabled {
            vec![
                "Restart Windows. If it is still off afterwards, turn on Intel VT-x / AMD-V (SVM) in the BIOS/UEFI.".into(),
                "Inside VirtualBox/VMware, enable nested virtualization for this VM on the host.".into(),
            ]
        } else {
            vec!["Click Fix (asks for admin rights), then restart Windows.".into()]
        },
        fix: (!enabled).then_some(Fix::EnableWhpx),
    }
}

fn disk_check() -> Check {
    const T: &str = "Free disk space";
    let root = platform::data_root();
    let _ = std::fs::create_dir_all(&root);
    match platform::free_disk_mb(&root) {
        Some(mb) if mb >= 6000 => ok(T, format!("{:.1} GB free", mb as f64 / 1024.0)),
        Some(mb) => Check {
            title: T,
            level: if mb < 2500 { Level::Fail } else { Level::Warn },
            status: format!("only {:.1} GB free in {}", mb as f64 / 1024.0, root.display()),
            advice: vec!["Each Android version needs 0.9-2.2 GB and each phone 1-3 GB as you use it. Free up some space.".into()],
            fix: None,
        },
        None => ok(T, "unknown".into()),
    }
}

fn ram_check() -> Check {
    const T: &str = "Memory (RAM)";
    match platform::host_mem_mb() {
        Some((total, _)) if total >= 7000 => ok(T, format!("{:.0} GB - Android 10, 11, 12 and 13 all fit", total as f64 / 1024.0)),
        Some((total, _)) if total >= 3500 => Check {
            title: T,
            level: Level::Ok,
            status: format!("{:.0} GB - use Android 10 (Android 11-13 need 8 GB+ to run smoothly)", total as f64 / 1024.0),
            advice: vec![],
            fix: None,
        },
        Some((total, _)) => Check {
            title: T,
            level: Level::Warn,
            status: format!("{:.1} GB - very tight", total as f64 / 1024.0),
            advice: vec!["Use Android 10 with the Light tier and close other programs while a phone runs.".into()],
            fix: None,
        },
        None => ok(T, "unknown".into()),
    }
}

fn network_check() -> Check {
    const T: &str = "Internet (image downloads)";
    let reachable = cmd("curl")
        .args(["-sS", "-o", platform::NULL, "-m", "10", "-I", "https://downloads.sourceforge.net/project/android-x86/"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if reachable {
        ok(T, "SourceForge reachable".into())
    } else {
        Check {
            title: T,
            level: Level::Warn,
            status: "cannot reach SourceForge".into(),
            advice: vec!["Check the internet connection, or copy an Android .iso from a classmate and use Android images → Import image file...".into()],
            fix: None,
        }
    }
}

/// All checks. Takes a few seconds (network probe); call it off the UI thread.
pub fn run() -> Vec<Check> {
    vec![
        tool_check("QEMU (runs Android)", platform::qemu_bin(), "--version", "qemu-system-x86 qemu-utils"),
        tool_check("qemu-img (phone disks)", platform::qemu_img_bin(), "--version", "qemu-utils"),
        tool_check("adb (talks to Android)", crate::adb::adb_bin(), "version", "adb"),
        tool_check("curl (downloads)", "curl".into(), "--version", "curl"),
        accel_check(),
        disk_check(),
        ram_check(),
        network_check(),
    ]
}

/// Apply a fix; returns what happened, for the log.
pub fn apply(fix: Fix) -> Result<String, String> {
    match fix {
        Fix::KvmAccess => {
            let user = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).map_err(|_| "unknown user".to_string())?;
            // ACL: works right away; group: works after the next login (ACLs reset at reboot).
            let script = format!(
                "setfacl -m u:{user}:rw /dev/kvm 2>/dev/null || chmod 0666 /dev/kvm; getent group kvm >/dev/null && usermod -aG kvm {user}; true"
            );
            elevate(&script)?;
            Ok(if platform::kvm_available() {
                "KVM enabled - new phones run at full speed".into()
            } else {
                "KVM access granted - log out and back in to use it".into()
            })
        }
        Fix::KvmModule => {
            elevate("modprobe kvm_intel 2>/dev/null || modprobe kvm_amd 2>/dev/null; modprobe kvm 2>/dev/null; true")?;
            if std::path::Path::new("/dev/kvm").exists() && !platform::kvm_available() {
                return apply(Fix::KvmAccess);
            }
            Ok(if platform::kvm_available() {
                "KVM module loaded - new phones run at full speed".into()
            } else {
                "could not load KVM: turn on VT-x / AMD-V in the BIOS".into()
            })
        }
        Fix::EnableWhpx => {
            elevate("dism.exe /online /enable-feature /featurename:HypervisorPlatform /all /norestart")?;
            Ok("Windows Hypervisor Platform turned on - restart Windows to use it".into())
        }
    }
}

/// Run a command with admin rights: pkexec (graphical password prompt) on Linux,
/// UAC on Windows.
fn elevate(script: &str) -> Result<(), String> {
    let status = if cfg!(windows) {
        let ps = format!(
            "Start-Process -FilePath cmd.exe -ArgumentList '/c {}' -Verb RunAs -Wait -WindowStyle Hidden",
            script.replace('\'', "''")
        );
        cmd("powershell").args(["-NoProfile", "-Command", &ps]).status()
    } else if first_line("pkexec", "--version").is_some() && (std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()) {
        cmd("pkexec").args(["sh", "-c", script]).status()
    } else {
        cmd("sudo").args(["sh", "-c", script]).status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err("cancelled or not allowed (admin password needed)".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// Text report for the terminal.
pub fn print(checks: &[Check]) -> bool {
    let mut good = true;
    for c in checks {
        let mark = match c.level {
            Level::Ok => "  ok  ",
            Level::Warn => " warn ",
            Level::Fail => " FAIL ",
        };
        good &= c.level != Level::Fail;
        println!("[{mark}] {}: {}", c.title, c.status);
        for a in &c.advice {
            println!("         {a}");
        }
    }
    good
}
