//! Everything that differs between Linux and Windows lives here.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A Command that never flashes a console window on Windows.
pub fn cmd(bin: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

pub fn home_dir() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    PathBuf::from(std::env::var(var).unwrap_or_else(|_| ".".into()))
}

/// Per-user data root (instances, images).
pub fn data_root() -> PathBuf {
    if let Ok(p) = std::env::var("RUSTDROID_HOME") {
        return PathBuf::from(p);
    }
    if cfg!(windows) {
        let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| home_dir());
        base.join("AfricaHackOn")
    } else {
        home_dir().join(".local/share/rustdroid")
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Find a helper program: bundled next to the app first (Windows installer
/// ships qemu/ and platform-tools/), then PATH.
pub fn tool(name: &str, env: &str, subdirs: &[&str]) -> String {
    if let Ok(v) = std::env::var(env) {
        if !v.is_empty() {
            return v;
        }
    }
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    if let Some(dir) = exe_dir() {
        for sub in subdirs.iter().chain(std::iter::once(&"")) {
            let p = dir.join(sub).join(&file);
            if p.exists() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    file
}

pub fn qemu_bin() -> String {
    tool("qemu-system-x86_64", "QEMU_BIN", &["qemu"])
}
pub fn qemu_img_bin() -> String {
    tool("qemu-img", "QEMU_IMG", &["qemu"])
}

/// Accelerator flags. Linux: KVM (TCG if /dev/kvm is not usable).
/// Windows: WHPX (Windows Hypervisor Platform), falling back to TCG.
pub fn accel_args() -> Vec<String> {
    // Overrides for troubleshooting, e.g. RUSTDROID_ACCEL=tcg RUSTDROID_CPU=max
    if let Ok(a) = std::env::var("RUSTDROID_ACCEL") {
        let cpu = std::env::var("RUSTDROID_CPU").unwrap_or_else(|_| "max".into());
        return vec!["-accel".into(), a, "-cpu".into(), cpu];
    }
    let mut v: Vec<String> = default_accel().iter().map(|s| s.to_string()).collect();
    if let Ok(cpu) = std::env::var("RUSTDROID_CPU") {
        if let Some(i) = v.iter().position(|s| s == "-cpu") {
            v[i + 1] = cpu;
        }
    }
    v
}

fn default_accel() -> Vec<&'static str> {
    if cfg!(windows) {
        vec!["-accel", "whpx,kernel-irqchip=off", "-accel", "tcg,thread=multi", "-cpu", "qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt,+cx16"]
    } else if kvm_available() {
        vec!["-enable-kvm", "-cpu", "host"]
    } else {
        vec!["-accel", "tcg,thread=multi", "-cpu", "max"]
    }
}

pub fn accel_label() -> (&'static str, bool) {
    if cfg!(windows) {
        ("WHPX / TCG", true)
    } else if kvm_available() {
        ("KVM", true)
    } else {
        ("TCG (no KVM - slow)", false)
    }
}

/// DRM render node for virgl (prefers a Mesa driver over NVIDIA's blob).
pub fn render_node() -> Option<String> {
    if let Ok(n) = std::env::var("RUSTDROID_RENDERNODE") {
        return Some(n);
    }
    #[cfg(unix)]
    {
        let mut nodes: Vec<(bool, String)> = std::fs::read_dir("/dev/dri")
            .ok()?
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                if !n.starts_with("renderD") {
                    return None;
                }
                let drv = std::fs::read_link(format!("/sys/class/drm/{n}/device/driver")).ok();
                let nvidia = drv.map(|d| d.to_string_lossy().contains("nvidia")).unwrap_or(false);
                Some((nvidia, format!("/dev/dri/{n}")))
            })
            .collect();
        nodes.sort();
        nodes.into_iter().next().map(|n| n.1)
    }
    #[cfg(windows)]
    None
}

pub fn kvm_available() -> bool {
    if cfg!(windows) {
        return false;
    }
    std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok()
}

// ------------------------------------------------------------ processes

#[cfg(unix)]
pub fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Is `pid` alive and a QEMU started for this instance?
#[cfg(unix)]
pub fn is_our_qemu(pid: u32, tag: &str) -> bool {
    std::fs::read(format!("/proc/{pid}/cmdline")).map(|c| String::from_utf8_lossy(&c).contains(tag)).unwrap_or(false)
}

#[cfg(unix)]
pub fn kill(pid: u32) {
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
}

#[cfg(unix)]
pub fn io_counters(pid: u32) -> Option<(u64, u64)> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/io")).ok()?;
    let get = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split(':').nth(1)).and_then(|v| v.trim().parse::<u64>().ok());
    Some((get("rchar")?, get("wchar")?))
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessIoCounters, OpenProcess, TerminateProcess, IO_COUNTERS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };
    const STILL_ACTIVE: u32 = 259;

    fn open(pid: u32, access: u32) -> Option<HANDLE> {
        let h = unsafe { OpenProcess(access, 0, pid) };
        (!h.is_null()).then_some(h)
    }
    pub fn alive(pid: u32) -> bool {
        let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return false };
        let mut code = 0u32;
        let ok = unsafe { GetExitCodeProcess(h, &mut code) } != 0;
        unsafe { CloseHandle(h) };
        ok && code == STILL_ACTIVE
    }
    pub fn kill(pid: u32) {
        if let Some(h) = open(pid, PROCESS_TERMINATE) {
            unsafe {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
    pub fn io(pid: u32) -> Option<(u64, u64)> {
        let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut c: IO_COUNTERS = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetProcessIoCounters(h, &mut c) } != 0;
        unsafe { CloseHandle(h) };
        ok.then_some((c.ReadTransferCount, c.WriteTransferCount))
    }
}

#[cfg(windows)]
pub fn pid_alive(pid: u32) -> bool {
    win::alive(pid)
}
#[cfg(windows)]
pub fn is_our_qemu(pid: u32, _tag: &str) -> bool {
    win::alive(pid)
}
#[cfg(windows)]
pub fn kill(pid: u32) {
    win::kill(pid)
}
#[cfg(windows)]
pub fn io_counters(pid: u32) -> Option<(u64, u64)> {
    win::io(pid)
}

/// On Windows the GUI binary has no console; when run from cmd/PowerShell
/// with arguments, attach to the parent console so CLI output is visible.
pub fn attach_console() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

/// (total, available) host RAM in MB.
pub fn host_mem_mb() -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        let s = std::fs::read_to_string("/proc/meminfo").ok()?;
        let get = |k: &str| s.lines().find(|l| l.starts_with(k))?.split_whitespace().nth(1)?.parse::<u64>().ok();
        Some((get("MemTotal:")? / 1024, get("MemAvailable:")? / 1024))
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then(|| (m.ullTotalPhys >> 20, m.ullAvailPhys >> 20))
    }
}

// ------------------------------------------------------------ misc

/// Local time-ish stamp (UTC) without external tools: YYYYMMDD-HHMMSS
/// Open a folder or URL with the desktop's default handler.
pub fn open(target: &str) {
    #[cfg(windows)]
    let r = cmd("explorer").arg(target).spawn();
    #[cfg(not(windows))]
    let r = cmd("xdg-open").arg(target).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    let _ = r;
}

pub fn cpu_cores() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(2)
}

pub fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

pub fn rand_hex(n: usize) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    while out.len() < n {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out.truncate(n);
    out
}

/// Where screenshots / recordings / pulled APKs go.
pub fn output_dir(kind: &str) -> PathBuf {
    let d = home_dir().join(kind).join("AfricaHackOn");
    let _ = std::fs::create_dir_all(&d);
    d
}
