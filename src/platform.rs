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
        // Always try WHPX first (QEMU falls back to TCG by itself), so a wrong
        // whpx_available() guess can never slow down a machine that has it.
        vec!["-accel", "whpx,kernel-irqchip=off", "-accel", "tcg,thread=multi", "-cpu", "qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt,+cx16"]
    } else if kvm_available() {
        vec!["-enable-kvm", "-cpu", "host"]
    } else {
        vec!["-accel", "tcg,thread=multi", "-cpu", "max"]
    }
}

pub fn accel_label() -> (&'static str, bool) {
    if cfg!(windows) {
        if software_emulation() {
            ("TCG (WHPX off - slow)", false)
        } else {
            ("WHPX", true)
        }
    } else if !software_emulation() {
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

/// The hypervisor this computer runs inside, if it is a virtual machine (Linux only).
pub fn virtual_machine() -> Option<&'static str> {
    if cfg!(windows) {
        return None;
    }
    let rd = |f: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{f}")).unwrap_or_default().to_lowercase();
    let id = format!("{} {} {}", rd("sys_vendor"), rd("product_name"), rd("board_vendor"));
    let known = [
        ("virtualbox", "VirtualBox"),
        ("innotek", "VirtualBox"),
        ("vmware", "VMware"),
        ("microsoft", "Hyper-V"),
        ("parallels", "Parallels"),
        ("qemu", "QEMU/KVM"),
        ("kvm", "QEMU/KVM"),
        ("proxmox", "Proxmox"),
        ("xen", "Xen"),
    ];
    if let Some((_, n)) = known.iter().find(|(k, _)| id.contains(k)) {
        // A physical Microsoft Surface is not a VM.
        if *n != "Hyper-V" || id.contains("virtual machine") {
            return Some(n);
        }
    }
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    cpu.lines().find(|l| l.starts_with("flags")).filter(|l| l.split_whitespace().any(|f| f == "hypervisor")).map(|_| "a virtual machine")
}

/// How to turn on nested virtualization for `vm`, so KVM works inside it.
#[cfg_attr(windows, allow(dead_code))]
pub fn nested_virt_steps(vm: &str) -> Vec<String> {
    let host = match vm {
        "VirtualBox" => vec![
            "On the HOST: shut the VM down (not save state), then VM Settings → System → Processor → tick \"Enable Nested VT-x/AMD-V\".".into(),
            "If the box is greyed out, run on the host: VBoxManage modifyvm \"<VM name>\" --nested-hw-virt on".into(),
            "On a Windows host, VirtualBox cannot nest while Hyper-V / Memory integrity is on: turn them off (bcdedit /set hypervisorlaunchtype off) and restart.".into(),
        ],
        "VMware" => vec![
            "On the HOST: shut the VM down, then VM Settings → Processors → tick \"Virtualize Intel VT-x/EPT or AMD-V/RVI\".".into(),
            "On a Windows host, also turn off Memory integrity (Core isolation) if VMware says the option is not supported.".into(),
        ],
        "Hyper-V" => vec![
            "On the HOST, with the VM off, in an admin PowerShell: Set-VMProcessor -VMName \"<VM name>\" -ExposeVirtualizationExtensions $true".into(),
        ],
        "Parallels" => vec!["On the HOST: VM Configuration → Hardware → CPU & Memory → Advanced → Enable nested virtualization.".into()],
        "QEMU/KVM" | "Proxmox" => vec![
            "On the HOST: set the VM's CPU type to host (virt-manager: CPU → host-passthrough; Proxmox: Hardware → Processors → Type: host).".into(),
            "Nested KVM must be on in the host kernel (cat /sys/module/kvm_intel/parameters/nested should show Y or 1).".into(),
        ],
        _ => vec!["On the HOST: enable nested virtualization (\"VT-x/AMD-V for the guest\") in your hypervisor's CPU settings for this VM.".into()],
    };
    let mut v = host;
    v.push("Then, inside this VM, run:  sudo usermod -aG kvm $USER  and log out and back in. Settings will show Acceleration: KVM.".into());
    v
}

/// True when Android runs in pure software emulation (TCG) on Linux: no usable
/// /dev/kvm, or forced with RUSTDROID_ACCEL=tcg.
pub fn software_emulation() -> bool {
    let forced = std::env::var("RUSTDROID_ACCEL").map(|a| a.starts_with("tcg")).unwrap_or(false);
    if cfg!(windows) {
        return forced || !whpx_available();
    }
    forced || !kvm_available()
}

/// /dev/null for child process output.
#[cfg(windows)]
pub const NULL: &str = "NUL";
#[cfg(not(windows))]
pub const NULL: &str = "/dev/null";

/// Windows: the "Windows Hypervisor Platform" feature is installed.
pub fn whpx_feature_installed() -> bool {
    cfg!(windows)
        && std::env::var("SystemRoot")
            .map(|r| Path::new(&r).join("System32").join("WinHvPlatform.dll").exists())
            .unwrap_or(false)
}

/// Windows: WHPX can actually be used - the feature is installed and Hyper-V is
/// running underneath Windows (CPUID hypervisor vendor "Microsoft Hv"; inside a
/// VirtualBox/VMware guest without nested virtualization it is theirs instead).
pub fn whpx_available() -> bool {
    whpx_feature_installed() && hypervisor_vendor().as_deref() == Some("Microsoft Hv")
}

/// CPUID hypervisor vendor string, if a hypervisor is present.
pub fn hypervisor_vendor() -> Option<String> {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        #[allow(unused_unsafe)]
        let (l1, l4) = unsafe { (__cpuid(1), __cpuid(0x4000_0000)) };
        if l1.ecx & (1 << 31) == 0 {
            return None;
        }
        let mut b = Vec::with_capacity(12);
        for r in [l4.ebx, l4.ecx, l4.edx] {
            b.extend_from_slice(&r.to_le_bytes());
        }
        Some(String::from_utf8_lossy(&b).trim_end_matches('\0').to_string())
    }
    #[cfg(not(target_arch = "x86_64"))]
    None
}

/// Free space (MiB) on the disk holding `p`.
pub fn free_disk_mb(p: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        let out = cmd("df").arg("-Pk").arg(p).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let kb: u64 = text.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
        Some(kb / 1024)
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free: u64 = 0;
        (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free >> 20)
    }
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
