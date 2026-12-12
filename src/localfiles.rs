//! Artwork files in folders the user picks (.clip and .psd), shown in Projects next to
//! Clip Studio's own catalog. Everything here only reads: files are opened read-only,
//! a .clip's embedded database is copied to a temp file before it is queried, and
//! thumbnails go to the Hub's own cache (%LOCALAPPDATA%\ClipStudioHub\thumbs).

use crate::data::{Doc, Loc, Thumb};
use egui::ColorImage;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// What the Hub learned from one file, beyond its name and dates.
#[derive(Clone, Debug, Default)]
pub struct FileInfo {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub layers: u32,
    pub bytes: u64,
}

fn is_art(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("clip" | "psd"))
}

/// Finds .clip and .psd files under `roots`; skips system, hidden and build folders.
pub fn scan(roots: &[PathBuf]) -> Vec<Doc> {
    let offset = crate::data::now_local_secs(false) - unix_now();
    let mut out = vec![];
    let mut stack: Vec<(PathBuf, u32)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                let skip = name.starts_with('$') || name.starts_with('.') || ["System Volume Information", "node_modules", "target", "Windows", "Program Files", "Program Files (x86)", "ProgramData"].contains(&name.as_str());
                if !skip && depth < 14 {
                    stack.push((p, depth + 1));
                }
            } else if is_art(&p) {
                let Ok(md) = e.metadata() else { continue };
                let stamp = |t: std::io::Result<std::time::SystemTime>| {
                    t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| fmt_stamp(d.as_secs() as i64 + offset)).unwrap_or_default()
                };
                out.push(Doc {
                    uuid: format!("file:{}", p.display()),
                    name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                    updated: stamp(md.modified()),
                    created: stamp(md.created()),
                    working_ms: 0,
                    loc: Loc::Local,
                    favorite: false,
                    team: false,
                    thumb: Thumb::Local(p.clone()),
                    file: Some(p),
                });
            }
        }
    }
    out
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn fmt_stamp(secs: i64) -> String {
    let (y, m, d) = crate::data::civil_from_days(secs.div_euclid(86400));
    let s = secs.rem_euclid(86400);
    format!("{y:04}{m:02}{d:02}{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

// ------------------------------------------------------------------ thumbnails

fn cache_path(p: &Path) -> Option<PathBuf> {
    let md = std::fs::metadata(p).ok()?;
    let mt = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let mut h = 0xcbf29ce484222325u64;
    for b in p.to_string_lossy().to_lowercase().bytes().chain(mt.to_le_bytes()).chain(md.len().to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    let base = std::env::var("LOCALAPPDATA").ok()?;
    Some(Path::new(&base).join("ClipStudioHub").join("thumbs").join(format!("{h:016x}.png")))
}

/// Thumbnail for a .clip or .psd, at most `max` px; cached by path, size and date.
pub fn thumbnail(p: &Path, max: u32) -> Option<ColorImage> {
    let cache = cache_path(p);
    let img = match cache.as_ref().and_then(|c| image::open(c).ok()) {
        Some(i) => i,
        None => {
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            let img = if ext == "clip" { clip_preview(p)? } else { psd_preview(p, max)? };
            let img = img.thumbnail(max, max);
            if let Some(c) = &cache {
                let _ = std::fs::create_dir_all(c.parent()?);
                let _ = img.save(c);
            }
            img
        }
    };
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

// ---- .clip: CSFCHUNK container; the "CHNKSQLi" chunk is a SQLite database

/// Copies the SQLite chunk of a .clip to a temp file (the .clip itself is only read).
fn clip_db(p: &Path) -> Option<(PathBuf, rusqlite::Connection)> {
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = [0u8; 24];
    f.read_exact(&mut head).ok()?;
    if &head[0..8] != b"CSFCHUNK" {
        return None;
    }
    let mut o = 24u64;
    while o + 16 <= len {
        f.seek(SeekFrom::Start(o)).ok()?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h).ok()?;
        let n = u64::from_be_bytes(h[8..16].try_into().ok()?);
        if &h[0..8] == b"CHNKSQLi" {
            if n > 512 << 20 {
                return None;
            }
            let mut buf = vec![0u8; n as usize];
            f.read_exact(&mut buf).ok()?;
            let tmp = std::env::temp_dir().join(format!("hub-clip-{}-{:x}.db", std::process::id(), o ^ len ^ (p.as_os_str().len() as u64) << 32));
            std::fs::write(&tmp, &buf).ok()?;
            let db = rusqlite::Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
            return Some((tmp, db));
        }
        o += 16 + n;
    }
    None
}

fn clip_preview(p: &Path) -> Option<image::DynamicImage> {
    let (tmp, db) = clip_db(p)?;
    let blob: Option<Vec<u8>> = db.query_row("SELECT ImageData FROM CanvasPreview ORDER BY ImageWidth DESC LIMIT 1", [], |r| r.get(0)).ok();
    drop(db);
    let _ = std::fs::remove_file(&tmp);
    image::load_from_memory(&blob?).ok()
}

/// Canvas size, resolution and layer count of a .clip.
pub fn clip_info(p: &Path) -> Option<FileInfo> {
    let (tmp, db) = clip_db(p)?;
    let canvas: Option<(f64, f64, f64)> = db.query_row("SELECT CanvasWidth, CanvasHeight, CanvasResolution FROM Canvas LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok();
    let layers: u32 = db.query_row("SELECT count(*) FROM Layer", [], |r| r.get(0)).unwrap_or(0);
    drop(db);
    let _ = std::fs::remove_file(&tmp);
    let (w, h, dpi) = canvas?;
    // the canvas root counts as a layer in the table
    Some(FileInfo { width: w as u32, height: h as u32, dpi: dpi as u32, layers: layers.saturating_sub(1), bytes: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) })
}

// ---- .psd: embedded JPEG thumbnail (resource 1036) or the merged image, subsampled

struct Psd {
    w: u32,
    h: u32,
    ch: u16,
    depth: u16,
    mode: u16,
    psb: bool,
    res: (u64, u64),
    layers: u32,
    image_at: u64,
}

fn psd_header(f: &mut std::fs::File) -> Option<Psd> {
    let mut h = [0u8; 26];
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_exact(&mut h).ok()?;
    if &h[0..4] != b"8BPS" {
        return None;
    }
    let psb = u16::from_be_bytes([h[4], h[5]]) == 2;
    let u32at = |f: &mut std::fs::File| -> Option<u32> {
        let mut b = [0u8; 4];
        f.read_exact(&mut b).ok()?;
        Some(u32::from_be_bytes(b))
    };
    let cm = u32at(f)? as u64; // colour mode data
    f.seek(SeekFrom::Current(cm as i64)).ok()?;
    let rl = u32at(f)? as u64;
    let res_at = f.stream_position().ok()?;
    f.seek(SeekFrom::Current(rl as i64)).ok()?;
    // layer and mask info: length (8 bytes in PSB), then layer info length, then layer count
    let lm = if psb {
        let mut b = [0u8; 8];
        f.read_exact(&mut b).ok()?;
        u64::from_be_bytes(b)
    } else {
        u32at(f)? as u64
    };
    let lm_at = f.stream_position().ok()?;
    let mut layers = 0;
    if lm >= 6 {
        f.seek(SeekFrom::Current(if psb { 8 } else { 4 })).ok()?;
        let mut b = [0u8; 2];
        f.read_exact(&mut b).ok()?;
        layers = i16::from_be_bytes(b).unsigned_abs() as u32;
    }
    Some(Psd {
        w: u32::from_be_bytes(h[18..22].try_into().ok()?),
        h: u32::from_be_bytes(h[14..18].try_into().ok()?),
        ch: u16::from_be_bytes([h[12], h[13]]),
        depth: u16::from_be_bytes([h[22], h[23]]),
        mode: u16::from_be_bytes([h[24], h[25]]),
        psb,
        res: (res_at, rl),
        layers,
        image_at: lm_at + lm,
    })
}

pub fn psd_info(p: &Path) -> Option<FileInfo> {
    let mut f = std::fs::File::open(p).ok()?;
    let h = psd_header(&mut f)?;
    // resolution: resource 1005 (16.16 fixed pixels per inch)
    let mut dpi = 0;
    if let Some(b) = resource(&mut f, &h, 1005) {
        if b.len() >= 4 {
            dpi = (u32::from_be_bytes(b[0..4].try_into().ok()?) >> 16) as u32;
        }
    }
    Some(FileInfo { width: h.w, height: h.h, dpi, layers: h.layers, bytes: f.metadata().map(|m| m.len()).unwrap_or(0) })
}

fn resource(f: &mut std::fs::File, h: &Psd, want: u16) -> Option<Vec<u8>> {
    let (at, len) = h.res;
    if len > 64 << 20 {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut buf).ok()?;
    let mut r = 0usize;
    while r + 12 <= buf.len() && &buf[r..r + 4] == b"8BIM" {
        let id = u16::from_be_bytes([buf[r + 4], buf[r + 5]]);
        let nl = buf[r + 6] as usize;
        let mut k = r + 7 + nl;
        if (nl + 1) % 2 == 1 {
            k += 1;
        }
        let sz = u32::from_be_bytes(buf.get(k..k + 4)?.try_into().ok()?) as usize;
        let data = buf.get(k + 4..k + 4 + sz)?;
        if id == want {
            return Some(data.to_vec());
        }
        r = k + 4 + sz + (sz % 2);
    }
    None
}

fn psd_preview(p: &Path, max: u32) -> Option<image::DynamicImage> {
    let mut f = std::fs::File::open(p).ok()?;
    let h = psd_header(&mut f)?;
    // a ready-made JPEG thumbnail, when Photoshop saved one (it is small, so only for tiny tiles)
    if let Some(t) = resource(&mut f, &h, 1036) {
        if t.len() > 28 && u32::from_be_bytes(t[4..8].try_into().ok()?) >= max.min(160) {
            if let Ok(i) = image::load_from_memory(&t[28..]) {
                if i.width().max(i.height()) >= max.min(h.w.max(h.h)) {
                    return Some(i);
                }
            }
        }
    }
    merged(&mut f, &h, max)
}

/// Decodes the merged (flattened) image at the end of the file, keeping only every k-th
/// row and column, so a 3000 px PSD costs a few MB instead of the full image.
fn merged(f: &mut std::fs::File, h: &Psd, max: u32) -> Option<image::DynamicImage> {
    if h.depth != 8 || !(h.mode == 1 || h.mode == 3 || h.mode == 4) || h.w == 0 || h.h == 0 {
        return None;
    }
    let k = (h.w.max(h.h) / max.max(1)).max(1);
    let (ow, oh) = (h.w.div_ceil(k), h.h.div_ceil(k));
    let nch = match h.mode {
        3 => 3,
        4 => 4,
        _ => 1,
    }
    .min(h.ch as usize);
    let mut chans = vec![vec![0u8; (ow * oh) as usize]; nch];
    f.seek(SeekFrom::Start(h.image_at)).ok()?;
    let mut reader = std::io::BufReader::with_capacity(1 << 20, &mut *f);
    let mut b2 = [0u8; 2];
    reader.read_exact(&mut b2).ok()?;
    let comp = u16::from_be_bytes(b2);
    let rows = h.ch as usize * h.h as usize;
    let mut row = vec![0u8; h.w as usize];
    let keep = |c: usize, y: u32, row: &[u8], chans: &mut Vec<Vec<u8>>| {
        if c < nch && y % k == 0 {
            let oy = (y / k) as usize;
            for ox in 0..ow as usize {
                chans[c][oy * ow as usize + ox] = row[(ox as u32 * k) as usize];
            }
        }
    };
    match comp {
        0 => {
            for i in 0..rows {
                let (c, y) = (i / h.h as usize, (i % h.h as usize) as u32);
                if c >= nch {
                    break;
                }
                reader.read_exact(&mut row).ok()?;
                keep(c, y, &row, &mut chans);
            }
        }
        1 => {
            // PackBits: a table of compressed row lengths, then the rows
            let w = if h.psb { 4 } else { 2 };
            let mut table = vec![0u8; rows * w];
            reader.read_exact(&mut table).ok()?;
            let lens: Vec<usize> = table.chunks_exact(w).map(|b| if w == 4 { u32::from_be_bytes(b.try_into().unwrap()) as usize } else { u16::from_be_bytes(b.try_into().unwrap()) as usize }).collect();
            let mut src = vec![];
            for (i, &n) in lens.iter().enumerate() {
                let (c, y) = (i / h.h as usize, (i % h.h as usize) as u32);
                if c >= nch {
                    break;
                }
                src.resize(n, 0);
                reader.read_exact(&mut src).ok()?;
                if c < nch && y % k == 0 {
                    unpack(&src, &mut row);
                    keep(c, y, &row, &mut chans);
                }
            }
        }
        _ => return None,
    }
    let n = (ow * oh) as usize;
    let mut rgb = Vec::with_capacity(n * 3);
    for i in 0..n {
        let px = match h.mode {
            3 if nch >= 3 => [chans[0][i], chans[1][i], chans[2][i]],
            4 if nch >= 4 => {
                // CMYK stored inverted: 255 = no ink
                let (c, m, y, kk) = (chans[0][i] as u32, chans[1][i] as u32, chans[2][i] as u32, chans[3][i] as u32);
                [(c * kk / 255) as u8, (m * kk / 255) as u8, (y * kk / 255) as u8]
            }
            _ => [chans[0][i]; 3],
        };
        rgb.extend_from_slice(&px);
    }
    image::RgbImage::from_raw(ow, oh, rgb).map(image::DynamicImage::ImageRgb8)
}

fn unpack(src: &[u8], out: &mut [u8]) {
    let (mut i, mut o) = (0usize, 0usize);
    while i < src.len() && o < out.len() {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let len = (n as usize + 1).min(out.len() - o).min(src.len().saturating_sub(i));
            out[o..o + len].copy_from_slice(&src[i..i + len]);
            i += n as usize + 1;
            o += len;
        } else if n != -128 {
            let len = ((1 - n as isize) as usize).min(out.len() - o);
            let v = src.get(i).copied().unwrap_or(0);
            out[o..o + len].fill(v);
            i += 1;
            o += len;
        }
    }
}

pub fn info(p: &Path) -> Option<FileInfo> {
    match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "clip" => clip_info(p),
        "psd" => psd_info(p),
        _ => None,
    }
}

// ------------------------------------------------------------------ folder picker

#[repr(C)]
struct BrowseInfo {
    owner: isize,
    root: isize,
    display: *mut u16,
    title: *const u16,
    flags: u32,
    callback: isize,
    lparam: isize,
    image: i32,
}

#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(bi: *mut BrowseInfo) -> isize;
    fn SHGetPathFromIDListW(pidl: isize, path: *mut u16) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(p: isize);
    fn CoInitializeEx(r: isize, flags: u32) -> i32;
}

/// Windows "choose a folder" dialog, on its own thread.
pub fn pick_folder(done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let _ = std::thread::Builder::new().name("pick-folder".into()).spawn(move || {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        unsafe {
            CoInitializeEx(0, 0x2); // apartment-threaded, required by the dialog
        }
        let title: Vec<u16> = std::ffi::OsStr::new(crate::i18n::tr("Choose a folder with your artwork", "作品のあるフォルダーを選択", "Escolha uma pasta com as suas obras")).encode_wide().chain([0]).collect();
        let mut name = vec![0u16; 260];
        let mut bi = BrowseInfo { owner: 0, root: 0, display: name.as_mut_ptr(), title: title.as_ptr(), flags: 0x1 | 0x40, callback: 0, lparam: 0, image: 0 };
        let pidl = unsafe { SHBrowseForFolderW(&mut bi) };
        if pidl == 0 {
            return done(None);
        }
        let mut buf = vec![0u16; 1024];
        let ok = unsafe { SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) } != 0;
        unsafe { CoTaskMemFree(pidl) };
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        done(if ok && n > 0 { Some(std::ffi::OsString::from_wide(&buf[..n]).into()) } else { None });
    });
}

#[cfg(test)]
mod tests {
    /// `ART_DIR=<folder> cargo test local_art -- --nocapture` reads every .clip/.psd there.
    #[test]
    fn local_art() {
        let Ok(dir) = std::env::var("ART_DIR") else { return };
        let docs = super::scan(&[dir.into()]);
        let (mut ok, mut bad) = (0, vec![]);
        let t0 = std::time::Instant::now();
        for d in &docs {
            let p = d.file.as_ref().unwrap();
            match (super::thumbnail(p, 512), super::info(p)) {
                (Some(_), Some(_)) => ok += 1,
                (t, i) => bad.push(format!("{} thumb={} info={}", p.display(), t.is_some(), i.is_some())),
            }
        }
        println!("files {} ok {} in {:.1}s", docs.len(), ok, t0.elapsed().as_secs_f32());
        for b in &bad {
            println!("FAILED {b}");
        }
    }
}
