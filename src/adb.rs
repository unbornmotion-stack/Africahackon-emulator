//! ADB helpers: device control, APK management, ARM bridge, CA install.

use crate::platform::{self, cmd};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

pub fn adb_bin() -> String {
    for var in ["ANDROID_SDK_ROOT", "ANDROID_HOME"] {
        if let Ok(root) = std::env::var(var) {
            let p = PathBuf::from(root).join("platform-tools").join(if cfg!(windows) { "adb.exe" } else { "adb" });
            if p.exists() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    platform::tool("adb", "ADB", &["platform-tools"])
}

fn run(args: &[&str]) -> Result<String, String> {
    let out = cmd(adb_bin()).args(args).output().map_err(|e| format!("ADB: {e} (Kali: sudo apt install adb)"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        Ok(text.trim().to_string())
    } else if text.trim().is_empty() {
        Err(format!("adb {} failed ({})", args.iter().find(|a| !a.starts_with('-') && !a.contains(':')).unwrap_or(&""), out.status))
    } else {
        Err(text.trim().to_string())
    }
}

pub fn connect(serial: &str) -> Result<String, String> {
    let out = run(&["connect", serial])?;
    let l = out.to_lowercase();
    if ["cannot", "failed", "refused", "unable", "error"].iter().any(|w| l.contains(w)) {
        Err(format!("adb not ready: {out}"))
    } else {
        Ok(out)
    }
}

/// adb over TCP can get stuck "offline" when it connected before adbd was up
/// (common on slow, unaccelerated boots). Drop the stale connection so the next
/// connect starts fresh.
fn reset_if_offline(serial: &str, e: &str) -> bool {
    let off = e.contains("offline") || e.contains("unauthorized");
    if off {
        let _ = run(&["disconnect", serial]);
        let _ = connect(serial);
        std::thread::sleep(Duration::from_secs(3));
    }
    off
}

pub fn shell(serial: &str, c: &str) -> Result<String, String> {
    let _ = connect(serial);
    match run(&["-s", serial, "shell", c]) {
        Err(e) if reset_if_offline(serial, &e) => run(&["-s", serial, "shell", c]).map_err(|e| {
            if e.contains("offline") {
                "Android is still starting (adb is offline). Without hardware acceleration the first boot can take \
                 5-10 minutes; try again when the home screen appears."
                    .to_string()
            } else {
                e
            }
        }),
        r => r,
    }
}

/// Run as root: through `su` (Android-x86) or directly when adbd already runs as
/// root (BlissOS, see qemu::BLISS_ADB_SCRIPT).
pub fn root_shell(serial: &str, c: &str) -> Result<String, String> {
    let esc = c.replace('\'', "'\\''");
    shell(serial, &format!("if [ \"$(id -u)\" = 0 ]; then sh -c '{esc}'; else su 0 sh -c '{esc}'; fi"))
}

pub fn keyevent(serial: &str, code: &str) -> Result<String, String> {
    shell(serial, &format!("input keyevent {code}")).map(|_| format!("sent keyevent {code} over adb"))
}

pub fn push(serial: &str, local: &str, remote: &str) -> Result<String, String> {
    let _ = connect(serial);
    run(&["-s", serial, "push", local, remote])
}

pub fn wait_for_boot(serial: &str, timeout: Duration) -> Result<(), String> {
    let t = Instant::now();
    // When adb stays "offline" for 30 s, drop the connection and start over. Not
    // sooner: on a slow (unaccelerated) guest the handshake itself takes seconds.
    let mut offline_since: Option<Instant> = None;
    while t.elapsed() < timeout {
        let _ = connect(serial);
        match run(&["-s", serial, "shell", "getprop sys.boot_completed"]) {
            Ok(s) if s.trim() == "1" => {
                // sys.boot_completed comes before the package manager answers on a
                // slow guest; installs and settings would fail in that gap.
                while t.elapsed() < timeout {
                    if run(&["-s", serial, "shell", "pm path android"]).is_ok_and(|o| o.contains("package:")) {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_secs(3));
                }
                break;
            }
            Err(e) if e.contains("offline") => {
                let since = *offline_since.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(30) {
                    let _ = run(&["disconnect", serial]);
                    offline_since = None;
                }
            }
            _ => offline_since = None,
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    Err(format!("{serial} did not finish booting within {}s", timeout.as_secs()))
}

// ------------------------------------------------------------ apps

pub fn install_apk(serial: &str, apk: &Path) -> Result<String, String> {
    let _ = connect(serial);
    let p = apk.to_string_lossy();
    let name = apk.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    // -r reinstall, -g grant runtime permissions (less friction for learners)
    match run(&["-s", serial, "install", "-r", "-g", &p]) {
        Ok(o) if o.contains("Success") => Ok(format!("installed {name}")),
        Ok(o) | Err(o) => {
            let reason = o.lines().find(|l| l.contains("Failure") || l.contains("INSTALL_")).unwrap_or(o.lines().last().unwrap_or("")).to_string();
            let hint = if reason.contains("NO_MATCHING_ABIS") {
                " - this APK has only native code for another CPU; enable ARM apps (32-bit ARM is supported, arm64-only is not)"
            } else {
                ""
            };
            Err(format!("install {name} failed: {reason}{hint}"))
        }
    }
}

/// Third-party packages installed on the device.
pub fn list_packages(serial: &str) -> Result<Vec<String>, String> {
    let out = shell(serial, "pm list packages -3")?;
    let mut v: Vec<String> = out.lines().filter_map(|l| l.trim().strip_prefix("package:")).map(str::to_string).collect();
    v.sort();
    Ok(v)
}

pub fn uninstall(serial: &str, pkg: &str) -> Result<String, String> {
    run(&["-s", serial, "uninstall", pkg]).map(|_| format!("uninstalled {pkg}"))
}

pub fn launch(serial: &str, pkg: &str) -> Result<String, String> {
    shell(serial, &format!("monkey -p {pkg} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; echo ok")).map(|_| format!("launched {pkg}"))
}

/// Pull an installed app's APK(s) to the host for static analysis.
pub fn pull_apk(serial: &str, pkg: &str) -> Result<String, String> {
    let paths = shell(serial, &format!("pm path {pkg}"))?;
    let dir = platform::output_dir("Documents").join("apks").join(pkg);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut n = 0;
    for p in paths.lines().filter_map(|l| l.trim().strip_prefix("package:")) {
        let file = Path::new(p).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or("base.apk".into());
        run(&["-s", serial, "pull", p, &dir.join(&file).to_string_lossy()])?;
        n += 1;
    }
    if n == 0 {
        return Err(format!("{pkg}: no APK path found"));
    }
    Ok(format!("pulled {n} APK file(s) to {}", dir.display()))
}

// ------------------------------------------------------------ ARM translation (Houdini)

pub fn arm_enabled(serial: &str) -> bool {
    // abilist always advertises armeabi on Android-x86; the real signal is the
    // ARM binfmt handler registered by enable_nativebridge once Houdini is mounted.
    shell(serial, "[ -e /proc/sys/fs/binfmt_misc/arm_exe ] && echo yes || echo no").map(|s| s.trim() == "yes").unwrap_or(false)
}

pub fn enable_arm(serial: &str, sfs: &Path) -> Result<String, String> {
    if arm_enabled(serial) {
        return Ok("ARM apps already enabled".into());
    }
    // android-x86's enable_nativebridge looks for /data/arm/houdini<ver>_y.sfs
    let file = sfs.file_name().and_then(|f| f.to_str()).ok_or("bad Houdini path")?;
    push(serial, &sfs.to_string_lossy(), &format!("/data/local/tmp/{file}"))?;
    root_shell(serial, &format!("mkdir -p /data/arm && mv /data/local/tmp/{file} /data/arm/{file} && setprop persist.sys.nativebridge 1"))?;
    let t = Instant::now();
    let wait = if platform::software_emulation() { 180 } else { 40 };
    while t.elapsed() < Duration::from_secs(wait) {
        if arm_enabled(serial) {
            return Ok("ARM apps enabled (armeabi-v7a via Houdini)".into());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err("ARM bridge did not come up; try again after a reboot".into())
}

// ------------------------------------------------------------ screen recording (in-guest, no ffmpeg)

pub const REC_REMOTE: &str = "/sdcard/africahackon-rec.mp4";

pub fn start_recording(serial: &str) -> Result<Child, String> {
    let _ = connect(serial);
    cmd(adb_bin())
        .args(["-s", serial, "shell", "screenrecord", "--time-limit", "180", REC_REMOTE])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ADB: {e}"))
}

pub fn finish_recording(serial: &str, mut child: Child) -> Result<String, String> {
    let _ = shell(serial, "pkill -INT screenrecord");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(10) {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    std::thread::sleep(Duration::from_millis(500));
    let out = platform::output_dir("Videos").join(format!("recording-{}.mp4", platform::stamp()));
    run(&["-s", serial, "pull", REC_REMOTE, &out.to_string_lossy()])?;
    let _ = shell(serial, &format!("rm -f {REC_REMOTE}"));
    Ok(format!("recording saved: {}", out.display()))
}

// ------------------------------------------------------------ system CA (Burp / mitmproxy)

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0);
    for ch in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = B64.iter().position(|&b| b == ch).ok_or("invalid base64 in PEM")? as u32;
        buf = buf << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}

/// Accept PEM or DER; return DER bytes of the first certificate.
pub fn cert_der(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let text = String::from_utf8_lossy(bytes);
    if let Some(start) = text.find("-----BEGIN CERTIFICATE-----") {
        let body = &text[start + 27..];
        let end = body.find("-----END CERTIFICATE-----").ok_or("PEM has no END CERTIFICATE")?;
        b64_decode(&body[..end])
    } else if bytes.first() == Some(&0x30) {
        Ok(bytes.to_vec())
    } else {
        Err("not a PEM or DER certificate".into())
    }
}

/// Returns (header_len, content_len) of a DER TLV at `d`.
fn tlv(d: &[u8]) -> Result<(usize, usize), String> {
    let l0 = *d.get(1).ok_or("bad DER")? as usize;
    if l0 < 0x80 {
        return Ok((2, l0));
    }
    let n = l0 & 0x7f;
    let mut len = 0usize;
    for i in 0..n {
        len = len << 8 | *d.get(2 + i).ok_or("bad DER")? as usize;
    }
    Ok((2 + n, len))
}

/// OpenSSL `-subject_hash_old`: MD5 of the DER subject Name, first 4 bytes LE.
pub fn subject_hash_old(der: &[u8]) -> Result<String, String> {
    let (h, _) = tlv(der)?; // Certificate SEQUENCE
    let tbs = &der[h..];
    let (th, _) = tlv(tbs)?; // tbsCertificate SEQUENCE
    let mut p = &tbs[th..];
    let skip = |p: &mut &[u8]| -> Result<(), String> {
        let (a, b) = tlv(p)?;
        *p = &p[a + b..];
        Ok(())
    };
    if p.first() == Some(&0xa0) {
        skip(&mut p)?; // [0] version
    }
    skip(&mut p)?; // serial
    skip(&mut p)?; // signature alg
    skip(&mut p)?; // issuer
    skip(&mut p)?; // validity
    let (a, b) = tlv(p)?;
    let subject = &p[..a + b];
    use md5::{Digest, Md5};
    let d = Md5::digest(subject);
    Ok(format!("{:08x}", u32::from_le_bytes([d[0], d[1], d[2], d[3]])))
}

/// Install a CA (PEM or DER file) as a *system* CA. Android-x86's live
/// /system is read-only squashfs, so a tmpfs is mounted over the cacerts dir
/// holding the existing certs + ours. Lasts until reboot.
pub fn install_system_ca(serial: &str, cert_path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(cert_path).map_err(|e| format!("{}: {e}", cert_path.display()))?;
    install_system_ca_bytes(serial, &bytes)
}

pub fn install_system_ca_bytes(serial: &str, bytes: &[u8]) -> Result<String, String> {
    let der = cert_der(bytes)?;
    let hash = subject_hash_old(&der)?;
    let pem = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        b64_encode(&der).as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("\n")
    );
    let tmp = std::env::temp_dir().join(format!("africahackon-{hash}.0"));
    std::fs::write(&tmp, pem).map_err(|e| e.to_string())?;
    let remote = format!("/data/local/tmp/{hash}.0");
    push(serial, &tmp.to_string_lossy(), &remote)?;
    let _ = std::fs::remove_file(&tmp);
    let script = format!(
        "D=/system/etc/security/cacerts; \
         if ! grep -q \" $D tmpfs\" /proc/mounts; then \
           mkdir -p /data/local/tmp/cacerts && cp $D/* /data/local/tmp/cacerts/ && \
           mount -t tmpfs tmpfs $D && cp /data/local/tmp/cacerts/* $D/; fi; \
         cp {remote} $D/{hash}.0 && chmod 644 $D/* && chcon u:object_r:system_file:s0 $D/* 2>/dev/null; \
         ls $D/{hash}.0"
    );
    let out = root_shell(serial, &script)?;
    if out.contains(&format!("{hash}.0")) {
        Ok(format!("installed system CA {hash}.0 (re-apply after reboot)"))
    } else {
        Err(format!("CA install failed: {out}"))
    }
}

/// Fetch Burp's CA from its proxy listener (http://127.0.0.1:8080/cert, DER).
pub fn fetch_burp_ca(port: u16) -> Result<Vec<u8>, String> {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect_timeout(&format!("127.0.0.1:{port}").parse().unwrap(), Duration::from_secs(3))
        .map_err(|e| format!("Burp not reachable on 127.0.0.1:{port}: {e}"))?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok();
    s.write_all(b"GET /cert HTTP/1.0\r\nHost: burp\r\n\r\n").map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    let pos = buf.windows(4).position(|w| w == b"\r\n\r\n").ok_or("bad response from Burp")?;
    Ok(buf[pos + 4..].to_vec())
}
