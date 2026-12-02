//! Fast, resumable, verified downloads of large Android images.
//!
//! SourceForge serves each file from many mirrors, and one mirror over one
//! connection is often slow (tens of KB/s from Africa). We therefore:
//! 1. ask SourceForge for signed URLs on a list of mirrors (African mirrors first),
//! 2. time a 1 MB range request on each and keep the fastest few,
//! 3. download 8 MB pieces over several connections in parallel,
//!    recording finished pieces in `<file>.parts` so a download resumes,
//! 4. check the result against the official MD5 before marking it ready.
//!
//! Only `curl` is used (shipped with Kali and Windows 10/11).

use crate::platform::cmd;
use md5::{Digest, Md5};
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PIECE: u64 = 8 << 20;
const CONNECTIONS: usize = 6;
const MAX_MIRRORS: usize = 4;
/// Tried in this order; SourceForge silently substitutes a working mirror for retired ones.
const SF_MIRRORS: &[&str] = &[
    "liquidtelecom",
    "tenet",
    "deac-fra",
    "deac-riga",
    "netix",
    "yer",
    "freefr",
    "kumisystems",
    "altushost-swe",
    "excellmedia",
    "gigenet",
    "phoenixnap",
    "sinalbr",
    "cytranet",
];

#[cfg(windows)]
const NULL: &str = "NUL";
#[cfg(not(windows))]
const NULL: &str = "/dev/null";

/// Downloads in progress: destination -> stop request (0 = run, 1 = pause, 2 = cancel and delete).
static ACTIVE: Mutex<Vec<(PathBuf, Arc<AtomicU8>)>> = Mutex::new(Vec::new());
pub const STOPPED: &str = "download paused";
pub const CANCELLED: &str = "download cancelled";

/// Ask a running download to stop. `discard` also deletes what was downloaded so far.
/// If nothing is downloading, `discard` just deletes the partial file.
pub fn stop(dest: &Path, discard: bool) {
    let found = ACTIVE.lock().unwrap().iter().find(|(p, _)| p == dest).map(|(_, f)| f.clone());
    match found {
        Some(f) => f.store(if discard { 2 } else { 1 }, Ordering::Relaxed),
        None if discard => remove_partial(dest),
        None => {}
    }
}

fn remove_partial(dest: &Path) {
    if !ok_path(dest).exists() {
        let _ = std::fs::remove_file(dest);
        let _ = std::fs::remove_file(parts_path(dest));
    }
}

/// Registers the download for `stop()` and unregisters it when dropped.
struct Active(PathBuf, Arc<AtomicU8>);
impl Active {
    fn new(dest: &Path) -> Self {
        let f = Arc::new(AtomicU8::new(0));
        ACTIVE.lock().unwrap().push((dest.to_path_buf(), f.clone()));
        Active(dest.to_path_buf(), f)
    }
    fn check(&self) -> Result<(), String> {
        match self.1.load(Ordering::Relaxed) {
            0 => Ok(()),
            1 => Err(STOPPED.into()),
            _ => Err(CANCELLED.into()),
        }
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.lock().unwrap().retain(|(p, _)| p != &self.0);
        if self.1.load(Ordering::Relaxed) == 2 {
            remove_partial(&self.0);
        }
    }
}

fn parts_path(dest: &Path) -> PathBuf {
    dest.with_extension("parts")
}
pub fn ok_path(dest: &Path) -> PathBuf {
    dest.with_extension("ok")
}

/// Bytes already downloaded (for a "Resume" button / progress bar).
pub fn bytes_done(dest: &Path, total: u64) -> u64 {
    if ok_path(dest).exists() {
        return std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    }
    match std::fs::read_to_string(parts_path(dest)) {
        Ok(s) => done_pieces(&s).iter().map(|&i| piece_len(i, total)).sum(),
        Err(_) => std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0),
    }
}

fn done_pieces(s: &str) -> BTreeSet<u64> {
    s.lines().filter_map(|l| l.trim().parse().ok()).collect()
}
fn piece_count(total: u64) -> u64 {
    total.div_ceil(PIECE)
}
fn piece_len(i: u64, total: u64) -> u64 {
    PIECE.min(total.saturating_sub(i * PIECE))
}

/// Run curl and capture stdout as text.
fn curl_text(args: &[&str]) -> Option<String> {
    let out = cmd("curl").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Signed direct URLs for the fastest mirrors, best first.
fn fastest_sources(url: &str, log: &dyn Fn(String)) -> Vec<String> {
    let candidates: Vec<String> = if url.contains("downloads.sourceforge.net") {
        let sep = if url.contains('?') { '&' } else { '?' };
        let resolved: Vec<Option<String>> = std::thread::scope(|s| {
            let hs: Vec<_> = SF_MIRRORS
                .iter()
                .map(|m| {
                    let u = format!("{url}{sep}use_mirror={m}");
                    s.spawn(move || curl_text(&["-s", "-o", NULL, "--max-time", "15", "-w", "%{redirect_url}", &u]))
                })
                .collect();
            hs.into_iter().map(|h| h.join().ok().flatten().filter(|u| u.starts_with("http"))).collect()
        });
        let mut seen = BTreeSet::new();
        resolved.into_iter().flatten().filter(|u| seen.insert(host(u).to_string())).collect()
    } else {
        vec![url.to_string()]
    };
    // time a 1 MB piece from each candidate in parallel
    let mut timed: Vec<(f64, String)> = std::thread::scope(|s| {
        let hs: Vec<_> = candidates
            .iter()
            .map(|u| {
                s.spawn(move || {
                    let r =
                        curl_text(&["-s", "-L", "-o", NULL, "--range", "0-1048575", "--max-time", "12", "-w", "%{http_code} %{speed_download}", u])?;
                    let mut it = r.split_whitespace();
                    let code = it.next()?;
                    let speed: f64 = it.next()?.parse().ok()?;
                    (code == "206" && speed > 0.0).then(|| (speed, u.clone()))
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    });
    timed.sort_by(|a, b| b.0.total_cmp(&a.0));
    timed.truncate(MAX_MIRRORS);
    if !timed.is_empty() {
        let names: Vec<String> = timed.iter().map(|(sp, u)| format!("{} ({:.0} KB/s)", host(u), sp / 1024.0)).collect();
        log(format!("downloading from {} with {CONNECTIONS} connections", names.join(", ")));
    }
    timed.into_iter().map(|(_, u)| u).collect()
}

fn host(u: &str) -> &str {
    u.split("://").nth(1).unwrap_or(u).split('/').next().unwrap_or(u)
}

/// Download `url` to `dest` (resumable, parallel, verified). `progress(done, total)` is
/// called about twice a second. Returns immediately if `dest` is already complete.
pub fn fetch(url: &str, dest: &Path, total: u64, md5: Option<&str>, progress: &dyn Fn(u64, u64), log: &dyn Fn(String)) -> Result<PathBuf, String> {
    if dest.exists() && ok_path(dest).exists() {
        return Ok(dest.to_path_buf());
    }
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if ACTIVE.lock().unwrap().iter().any(|(p, _)| p == dest) {
        return Err("this image is already downloading".into());
    }
    let active = Active::new(dest);
    let sources = fastest_sources(url, log);
    active.check()?;
    if sources.is_empty() {
        return Err("could not reach any download mirror; check your internet connection and try again".into());
    }

    // Which pieces are done? A partial file from an older single-stream download counts too.
    let parts = parts_path(dest);
    let mut done = match std::fs::read_to_string(&parts) {
        Ok(s) => done_pieces(&s),
        Err(_) => {
            let have = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0).min(total);
            let n = have / PIECE;
            let set: BTreeSet<u64> = (0..n).collect();
            let text: String = set.iter().map(|i| format!("{i}\n")).collect();
            std::fs::write(&parts, text).map_err(|e| e.to_string())?;
            set
        }
    };
    done.retain(|&i| i < piece_count(total));
    {
        let f = OpenOptions::new().create(true).truncate(false).write(true).open(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        f.set_len(total).map_err(|e| format!("not enough disk space? {e}"))?;
    }

    let queue: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new((0..piece_count(total)).rev().filter(|i| !done.contains(i)).collect()));
    let got = Arc::new(AtomicU64::new(done.iter().map(|&i| piece_len(i, total)).sum()));
    let parts_file = Arc::new(Mutex::new(OpenOptions::new().append(true).open(&parts).map_err(|e| e.to_string())?));
    let failures = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let request = active.1.clone();
    // running curl processes, so a pause/cancel can end them at once
    let children: Arc<Mutex<Vec<(usize, Child)>>> = Arc::new(Mutex::new(Vec::new()));
    let sources = Arc::new(sources);

    let workers: Vec<_> = (0..CONNECTIONS)
        .map(|w| {
            let (queue, got, parts_file, failures, stop, sources, request) =
                (queue.clone(), got.clone(), parts_file.clone(), failures.clone(), stop.clone(), sources.clone(), request.clone());
            let children = children.clone();
            let dest = dest.to_path_buf();
            std::thread::spawn(move || -> Result<(), String> {
                let mut file = OpenOptions::new().write(true).open(&dest).map_err(|e| e.to_string())?;
                // the fastest mirror gets the extra connections
                let mut src = if w < sources.len() { w } else { 0 };
                let mut buf = vec![0u8; 256 << 10];
                while !stop.load(Ordering::Relaxed) && request.load(Ordering::Relaxed) == 0 {
                    let Some(i) = queue.lock().unwrap().pop() else { return Ok(()) };
                    let (start, len) = (i * PIECE, piece_len(i, total));
                    let range = format!("{}-{}", start, start + len - 1);
                    let mut written = 0u64;
                    let ok = (|| -> Result<(), String> {
                        let mut child = cmd("curl")
                            .args(["-s", "-L", "--fail", "--range", &range, "--connect-timeout", "15", "--speed-limit", "4096", "--speed-time", "30"])
                            .arg(&sources[src])
                            .stdin(Stdio::null())
                            .stdout(Stdio::piped())
                            .stderr(Stdio::null())
                            .spawn()
                            .map_err(|e| format!("run curl: {e}"))?;
                        let mut out = child.stdout.take().unwrap();
                        children.lock().unwrap().push((w, child));
                        file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
                        loop {
                            let n = out.read(&mut buf).map_err(|e| e.to_string())?;
                            if n == 0 || stop.load(Ordering::Relaxed) || request.load(Ordering::Relaxed) != 0 {
                                break;
                            }
                            let n = n.min((len - written) as usize);
                            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                            written += n as u64;
                            got.fetch_add(n as u64, Ordering::Relaxed);
                            if written == len {
                                break; // a mirror that ignores the range would otherwise send the whole file
                            }
                        }
                        let mine = {
                            let mut cs = children.lock().unwrap();
                            cs.iter().position(|(k, _)| *k == w).map(|p| cs.remove(p).1)
                        };
                        let st = match mine {
                            Some(mut child) => {
                                let _ = child.kill();
                                child.wait().map(|s| s.to_string()).unwrap_or_default()
                            }
                            None => "stopped".into(),
                        };
                        if written == len {
                            Ok(())
                        } else {
                            Err(format!("piece {i}: got {written}/{len} bytes ({st})"))
                        }
                    })();
                    match ok {
                        Ok(()) => {
                            let mut pf = parts_file.lock().unwrap();
                            let _ = writeln!(pf, "{i}");
                        }
                        Err(_) => {
                            got.fetch_sub(written, Ordering::Relaxed);
                            queue.lock().unwrap().push(i);
                            if request.load(Ordering::Relaxed) != 0 {
                                return Ok(());
                            }
                            src = (src + 1) % sources.len();
                            if failures.fetch_add(1, Ordering::Relaxed) > 40 {
                                stop.store(true, Ordering::Relaxed);
                                return Err("too many failed pieces; the connection may be down. Click Resume to continue later.".into());
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
                Ok(())
            })
        })
        .collect();

    while workers.iter().any(|h| !h.is_finished()) {
        if request.load(Ordering::Relaxed) != 0 {
            for (_, c) in children.lock().unwrap().iter_mut() {
                let _ = c.kill(); // the worker's read() returns and it exits
            }
        }
        progress(got.load(Ordering::Relaxed), total);
        std::thread::sleep(Duration::from_millis(500));
    }
    for h in workers {
        let r = h.join().map_err(|_| "download thread crashed".to_string())?;
        active.check()?;
        r?;
    }
    active.check()?;
    if !queue.lock().unwrap().is_empty() {
        return Err("download incomplete; click Resume to continue".into());
    }
    progress(total, total);

    if let Some(want) = md5 {
        log(format!("verifying {}...", dest.file_name().unwrap_or_default().to_string_lossy()));
        let have = md5_file(dest)?;
        if have != want {
            let _ = std::fs::remove_file(dest);
            let _ = std::fs::remove_file(&parts);
            return Err(format!("downloaded file is corrupted (MD5 {have}, expected {want}); it was deleted, please download again"));
        }
    }
    std::fs::write(ok_path(dest), b"").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&parts);
    Ok(dest.to_path_buf())
}

pub fn md5_file(p: &Path) -> Result<String, String> {
    let mut f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Copy a file someone already downloaded (USB stick, shared folder) into place,
/// checking it against the expected MD5 while copying.
pub fn import(src: &Path, dest: &Path, md5: Option<&str>, progress: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    let total = std::fs::metadata(src).map_err(|e| format!("{}: {e}", src.display()))?.len();
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("importing");
    let mut r = File::open(src).map_err(|e| e.to_string())?;
    let mut w = File::create(&tmp).map_err(|e| e.to_string())?;
    let mut h = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    let (mut done, mut last) = (0u64, Instant::now());
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        w.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(300) {
            progress(done, total);
            last = Instant::now();
        }
    }
    drop(w);
    let have: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if md5.is_some_and(|m| m != have) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{} is not an intact copy of this image (MD5 {have}); copy it again", src.display()));
    }
    let _ = std::fs::remove_file(parts_path(dest));
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    std::fs::write(ok_path(dest), b"").map_err(|e| e.to_string())?;
    progress(total, total);
    Ok(dest.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pieces() {
        assert_eq!(piece_count(PIECE * 2 + 1), 3);
        assert_eq!(piece_len(2, PIECE * 2 + 1), 1);
        assert_eq!(piece_len(0, 10), 10);
        assert_eq!(host("https://yer.dl.sourceforge.net/project/x?a=1"), "yer.dl.sourceforge.net");
        assert_eq!(done_pieces("1\n3\nbad\n3\n").len(), 2);
    }
}
