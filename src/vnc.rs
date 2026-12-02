//! Minimal RFB (VNC) client for QEMU's VNC server on 127.0.0.1.
//! Supports RFB 3.3/3.7/3.8, security "None", Raw + CopyRect + DesktopSize.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub generation: u64,
    pub connected: bool,
    pub status: String,
    /// Changed area since the UI last uploaded: (x0, y0, x1, y1), exclusive.
    pub dirty: Option<(usize, usize, usize, usize)>,
    /// Size changed: the UI must upload the whole frame.
    pub resized: bool,
}

impl Frame {
    fn mark(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let (x1, y1) = ((x + w).min(self.width), (y + h).min(self.height));
        if x >= x1 || y >= y1 {
            return;
        }
        self.dirty = Some(match self.dirty {
            Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x1), d.max(y1)),
            None => (x, y, x1, y1),
        });
    }
}

pub struct VncClient {
    pub frame: Arc<Mutex<Frame>>,
    writer: Arc<Mutex<Option<TcpStream>>>,
    stop: Arc<AtomicBool>,
    pub port: u16,
}

impl VncClient {
    pub fn connect(port: u16, repaint: impl Fn() + Send + 'static) -> Self {
        let frame = Arc::new(Mutex::new(Frame { status: "Connecting to display...".into(), ..Default::default() }));
        let writer = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (f, w, s) = (frame.clone(), writer.clone(), stop.clone());
        std::thread::spawn(move || {
            // keep retrying while the guest/QEMU comes up
            while !s.load(Ordering::Relaxed) {
                match session(port, &f, &w, &s, &repaint) {
                    Ok(()) => {}
                    Err(e) => {
                        let mut fr = f.lock().unwrap();
                        fr.connected = false;
                        fr.status = format!("VNC 127.0.0.1:{} {e}", port - 5900);
                    }
                }
                *w.lock().unwrap() = None;
                repaint();
                for _ in 0..10 {
                    if s.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        VncClient { frame, writer, stop, port }
    }

    fn send(&self, bytes: &[u8]) {
        if let Some(s) = self.writer.lock().unwrap().as_mut() {
            let _ = s.write_all(bytes);
        }
    }

    pub fn pointer(&self, x: u16, y: u16, buttons: u8) {
        let mut m = vec![5u8, buttons];
        m.extend_from_slice(&x.to_be_bytes());
        m.extend_from_slice(&y.to_be_bytes());
        self.send(&m);
    }

    pub fn key(&self, keysym: u32, down: bool) {
        let mut m = vec![4u8, down as u8, 0, 0];
        m.extend_from_slice(&keysym.to_be_bytes());
        self.send(&m);
    }

    pub fn tap_key(&self, keysym: u32, shift: bool) {
        if shift {
            self.key(0xffe1, true);
        }
        self.key(keysym, true);
        self.key(keysym, false);
        if shift {
            self.key(0xffe1, false);
        }
    }
}

impl Drop for VncClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(s) = self.writer.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

fn rd<const N: usize>(s: &mut TcpStream) -> std::io::Result<[u8; N]> {
    let mut b = [0u8; N];
    s.read_exact(&mut b)?;
    Ok(b)
}
fn u16be(s: &mut TcpStream) -> std::io::Result<u16> {
    Ok(u16::from_be_bytes(rd::<2>(s)?))
}
fn u32be(s: &mut TcpStream) -> std::io::Result<u32> {
    Ok(u32::from_be_bytes(rd::<4>(s)?))
}

fn session(
    port: u16,
    frame: &Arc<Mutex<Frame>>,
    writer: &Arc<Mutex<Option<TcpStream>>>,
    stop: &Arc<AtomicBool>,
    repaint: &impl Fn(),
) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let mut s = TcpStream::connect_timeout(&addr.parse().unwrap(), Duration::from_secs(2)).map_err(|e| format!("unavailable ({e})"))?;
    s.set_nodelay(true).ok();
    let io = |e: std::io::Error| format!("disconnected ({e})");

    // --- version
    let ver = rd::<12>(&mut s).map_err(io)?;
    let minor = match &ver {
        b"RFB 003.003\n" => 3,
        b"RFB 003.007\n" => 7,
        _ => 8,
    };
    let reply: &[u8] = match minor {
        3 => b"RFB 003.003\n",
        7 => b"RFB 003.007\n",
        _ => b"RFB 003.008\n",
    };
    s.write_all(reply).map_err(io)?;

    // --- security
    if minor == 3 {
        let t = u32be(&mut s).map_err(io)?;
        if t != 1 {
            return Err(format!("VNC: invalid security type {t}"));
        }
    } else {
        let n = rd::<1>(&mut s).map_err(io)?[0] as usize;
        let mut types = vec![0u8; n];
        s.read_exact(&mut types).map_err(io)?;
        if !types.contains(&1) {
            return Err("VNC security type not supported (need None)".into());
        }
        s.write_all(&[1]).map_err(io)?;
        if minor == 8 {
            let r = u32be(&mut s).map_err(io)?;
            if r != 0 {
                return Err("VNC security handshake failed".into());
            }
        }
    }

    // --- init
    s.write_all(&[1]).map_err(io)?; // shared
    let w = u16be(&mut s).map_err(io)? as usize;
    let h = u16be(&mut s).map_err(io)? as usize;
    let _pf = rd::<16>(&mut s).map_err(io)?;
    let nlen = u32be(&mut s).map_err(io)? as usize;
    let mut nm = vec![0u8; nlen];
    s.read_exact(&mut nm).map_err(io)?;

    // SetPixelFormat: 32bpp, depth 24, little-endian, true colour, R@0 G@8 B@16 => RGBX bytes
    let pf: [u8; 20] = [0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 0, 8, 16, 0, 0, 0];
    s.write_all(&pf).map_err(io)?;
    // SetEncodings: Raw, CopyRect, DesktopSize
    let mut enc = vec![2u8, 0, 0, 3];
    for e in [0i32, 1, -223] {
        enc.extend_from_slice(&e.to_be_bytes());
    }
    s.write_all(&enc).map_err(io)?;

    {
        let mut fr = frame.lock().unwrap();
        fr.width = w;
        fr.height = h;
        fr.rgba = vec![0; w * h * 4];
        fr.connected = true;
        fr.status = format!("QEMU VNC on 127.0.0.1:{}", port - 5900);
        fr.generation += 1;
        fr.resized = true;
    }
    *writer.lock().unwrap() = Some(s.try_clone().map_err(|e| e.to_string())?);

    let request = |s: &mut TcpStream, inc: bool, w: usize, h: usize| -> std::io::Result<()> {
        let mut m = vec![3u8, inc as u8, 0, 0, 0, 0];
        m.extend_from_slice(&(w as u16).to_be_bytes());
        m.extend_from_slice(&(h as u16).to_be_bytes());
        s.write_all(&m)
    };
    request(&mut s, false, w, h).map_err(io)?;

    let mut buf = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let t = rd::<1>(&mut s).map_err(io)?[0];
        match t {
            0 => {
                let _pad = rd::<1>(&mut s).map_err(io)?;
                let n = u16be(&mut s).map_err(io)?;
                for _ in 0..n {
                    let x = u16be(&mut s).map_err(io)? as usize;
                    let y = u16be(&mut s).map_err(io)? as usize;
                    let rw = u16be(&mut s).map_err(io)? as usize;
                    let rh = u16be(&mut s).map_err(io)? as usize;
                    let e = u32be(&mut s).map_err(io)? as i32;
                    match e {
                        0 => {
                            buf.resize(rw * rh * 4, 0);
                            s.read_exact(&mut buf).map_err(io)?;
                            let mut fr = frame.lock().unwrap();
                            let fw = fr.width;
                            for row in 0..rh {
                                let dy = y + row;
                                if dy >= fr.height || x >= fw {
                                    continue;
                                }
                                let n = rw.min(fw - x);
                                let d = (dy * fw + x) * 4;
                                let src = &buf[row * rw * 4..row * rw * 4 + n * 4];
                                let dst = &mut fr.rgba[d..d + n * 4];
                                dst.copy_from_slice(src);
                                for px in dst.chunks_exact_mut(4) {
                                    px[3] = 255;
                                }
                            }
                            fr.mark(x, y, rw, rh);
                        }
                        1 => {
                            let sx = u16be(&mut s).map_err(io)? as usize;
                            let sy = u16be(&mut s).map_err(io)? as usize;
                            let mut fr = frame.lock().unwrap();
                            let fw = fr.width;
                            let copy: Vec<u8> = (0..rh)
                                .flat_map(|r| {
                                    let o = ((sy + r) * fw + sx) * 4;
                                    fr.rgba[o..o + rw * 4].to_vec()
                                })
                                .collect();
                            for r in 0..rh {
                                let o = ((y + r) * fw + x) * 4;
                                fr.rgba[o..o + rw * 4].copy_from_slice(&copy[r * rw * 4..(r + 1) * rw * 4]);
                            }
                            fr.mark(x, y, rw, rh);
                        }
                        -223 => {
                            let mut fr = frame.lock().unwrap();
                            fr.width = rw;
                            fr.height = rh;
                            fr.rgba = vec![0; rw * rh * 4];
                            fr.resized = true;
                            fr.dirty = None;
                        }
                        other => return Err(format!("unsupported encoding {other}")),
                    }
                }
                let (fw, fh) = {
                    let mut fr = frame.lock().unwrap();
                    fr.generation += 1;
                    (fr.width, fr.height)
                };
                repaint();
                request(&mut s, true, fw, fh).map_err(io)?;
            }
            1 => {
                // colour map – not used with true colour, skip
                let _ = rd::<3>(&mut s).map_err(io)?;
                let n = u16be(&mut s).map_err(io)? as usize;
                let mut skip = vec![0u8; n * 6];
                s.read_exact(&mut skip).map_err(io)?;
            }
            2 => {} // bell
            3 => {
                let _ = rd::<3>(&mut s).map_err(io)?;
                let n = u32be(&mut s).map_err(io)? as usize;
                let mut skip = vec![0u8; n];
                s.read_exact(&mut skip).map_err(io)?;
            }
            other => return Err(format!("unexpected server message {other}")),
        }
    }
    Ok(())
}
