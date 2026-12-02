//! Tiny ISO9660 reader: extract a file from the root directory of an ISO.
//! Used to pull `kernel` and `initrd.img` out of the Android-x86 ISO without
//! needing 7z/bsdtar (so it works the same on Linux and Windows).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const SECTOR: u64 = 2048;

fn le32(b: &[u8]) -> u64 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64
}

pub fn extract_root_file(iso: &Path, name: &str, dest: &Path) -> Result<(), String> {
    let mut f = File::open(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
    let mut pvd = vec![0u8; SECTOR as usize];
    f.seek(SeekFrom::Start(16 * SECTOR)).map_err(|e| e.to_string())?;
    f.read_exact(&mut pvd).map_err(|e| e.to_string())?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return Err("not an ISO9660 image".into());
    }
    let root = &pvd[156..190];
    let (dir_lba, dir_len) = (le32(&root[2..6]), le32(&root[10..14]));
    let mut dir = vec![0u8; dir_len as usize];
    f.seek(SeekFrom::Start(dir_lba * SECTOR)).map_err(|e| e.to_string())?;
    f.read_exact(&mut dir).map_err(|e| e.to_string())?;

    let want = name.to_ascii_uppercase();
    let mut off = 0usize;
    while off < dir.len() {
        let len = dir[off] as usize;
        if len == 0 {
            // records don't cross sector boundaries: skip to next sector
            off = (off / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let rec = &dir[off..off + len];
        let nlen = rec[32] as usize;
        let raw = String::from_utf8_lossy(&rec[33..33 + nlen]).to_ascii_uppercase();
        let clean = raw.split(';').next().unwrap_or("").trim_end_matches('.').to_string();
        if clean == want {
            let (lba, size) = (le32(&rec[2..6]), le32(&rec[10..14]));
            f.seek(SeekFrom::Start(lba * SECTOR)).map_err(|e| e.to_string())?;
            let tmp = dest.with_extension("part");
            let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
            std::io::copy(&mut (&mut f).take(size), &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            drop(out);
            std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
            return Ok(());
        }
        off += len;
    }
    Err(format!("{name} not found in ISO"))
}
