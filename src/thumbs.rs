//! Background thumbnail pipeline: decode on worker threads, upload to the GPU only
//! for tiles that are actually on screen. Nothing is decoded for off-screen items.

use crate::data::Thumb;
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Largest decoded side in pixels: 512 points × the display density (2× on 4K).
static MAX_PX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(512);

pub fn set_scale(ppp: f32) {
    MAX_PX.store(((512.0 * ppp) as u32).clamp(384, 1024), std::sync::atomic::Ordering::Relaxed);
}

pub enum Slot {
    Pending,
    Ready(TextureHandle, Instant),
    // failed: web images are retried after a pause (a dropped connection is not permanent)
    Missing(Instant, u8),
}

pub struct Thumbs {
    tx: Sender<(String, Thumb)>,
    rx: Receiver<(String, Option<ColorImage>)>,
    map: HashMap<String, Slot>,
    // memory management: textures not drawn for a while are dropped and come
    // back from the disk cache (no fade the second time) when scrolled into view
    used: HashMap<String, Instant>,
    evicted: std::collections::HashSet<String>,
    swept: Instant,
    tries: HashMap<String, u8>,
}

const KEEP_UNUSED_SECS: u64 = 20;
const RETRIES: u8 = 2;

impl Thumbs {
    pub fn new(ctx: &egui::Context) -> Self {
        let (tx, job_rx) = channel::<(String, Thumb)>();
        let (res_tx, rx) = channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        let workers = std::thread::available_parallelism().map(|n| n.get().clamp(2, 2)).unwrap_or(4);
        for _ in 0..workers {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || loop {
                let job = { job_rx.lock().unwrap().recv() };
                let Ok((key, thumb)) = job else { break };
                let img = match thumb {
                    Thumb::File(p) => decode(&p),
                    Thumb::Web(url) => crate::web::fetch_image(&url).and_then(|p| decode(&p)),
                    Thumb::Demo(seed, style) => Some(procedural(seed, style)),
                    Thumb::Local(p) => crate::localfiles::thumbnail(&p, MAX_PX.load(std::sync::atomic::Ordering::Relaxed)),
                    Thumb::None => None,
                };
                if img.is_none() {
                    eprintln!("thumb failed: {key}");
                }
                if res_tx.send((key, img)).is_err() {
                    break;
                }
                ctx.request_repaint();
            });
        }
        Self { tx, rx, map: HashMap::new(), used: HashMap::new(), evicted: Default::default(), swept: Instant::now(), tries: HashMap::new() }
    }

    pub fn pump(&mut self, ctx: &egui::Context) {
        if self.map.values().any(|s| matches!(s, Slot::Ready(..))) {
            // wake up once in a while so idle memory is actually given back
            ctx.request_repaint_after_secs((KEEP_UNUSED_SECS + 6) as f32);
        }
        if self.swept.elapsed().as_secs() >= 5 {
            self.swept = Instant::now();
            let stale: Vec<String> = self
                .map
                .iter()
                .filter(|(k, s)| matches!(s, Slot::Ready(..)) && self.used.get(*k).is_none_or(|t| t.elapsed().as_secs() >= KEEP_UNUSED_SECS))
                .map(|(k, _)| k.clone())
                .collect();
            for k in stale {
                self.map.remove(&k);
                self.used.remove(&k);
                self.evicted.insert(k);
            }
        }
        while let Ok((key, img)) = self.rx.try_recv() {
            let slot = match img {
                Some(img) => {
                    let at = if self.evicted.remove(&key) { Instant::now() - std::time::Duration::from_secs(1) } else { Instant::now() };
                    Slot::Ready(ctx.load_texture(&key, img, TextureOptions::LINEAR), at)
                }
                None => {
                    let tries = self.tries.get(&key).copied().unwrap_or(0);
                    Slot::Missing(Instant::now(), tries)
                }
            };
            self.map.insert(key, slot);
        }
    }

    /// Returns the texture plus a 0..1 fade-in factor.
    pub fn get(&mut self, key: &str, thumb: &Thumb) -> Option<(egui::TextureId, egui::Vec2, f32)> {
        if matches!(thumb, Thumb::None) {
            return None;
        }
        self.used.insert(key.to_string(), Instant::now());
        match self.map.get(key) {
            Some(Slot::Ready(t, at)) => {
                let fade = (at.elapsed().as_secs_f32() / 0.28).min(1.0);
                Some((t.id(), t.size_vec2(), fade))
            }
            Some(Slot::Missing(at, tries)) if matches!(thumb, Thumb::Web(_)) && *tries < RETRIES && at.elapsed().as_secs() >= 8 => {
                self.tries.insert(key.to_string(), tries + 1);
                self.map.insert(key.to_string(), Slot::Pending);
                let _ = self.tx.send((key.to_string(), thumb.clone()));
                None
            }
            Some(_) => None,
            None => {
                self.map.insert(key.to_string(), Slot::Pending);
                let _ = self.tx.send((key.to_string(), thumb.clone()));
                None
            }
        }
    }

    pub fn is_pending(&self, key: &str) -> bool {
        matches!(self.map.get(key), Some(Slot::Pending))
    }

    pub fn pending_count(&self) -> usize {
        // a web image waiting for its retry counts as pending, so screenshots wait for it
        self.map.iter().filter(|(k, s)| matches!(s, Slot::Pending) || (k.starts_with("w:") && matches!(s, Slot::Missing(at, n) if *n < RETRIES && at.elapsed().as_secs() < 12))).count()
    }
}

fn decode(path: &std::path::Path) -> Option<ColorImage> {
    // format from the bytes: cached web images have no extension
    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    // 1024 px keeps tiles sharp at 2x (4K) without holding full-size images in memory
    let m = MAX_PX.load(std::sync::atomic::Ordering::Relaxed);
    let img = if img.width() > m || img.height() > m { img.thumbnail(m, m) } else { img };
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

// ------------------------------------------------------------ demo artwork

fn next(s: &mut u64) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    (*s >> 40) as f32 / (1u64 << 24) as f32
}

/// Grayscale canvas with anti-aliased strokes, for the wireframe demo art.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize, top: f32, bottom: f32) -> Self {
        let mut px = vec![0.0; w * h];
        for y in 0..h {
            let t = y as f32 / h as f32;
            px[y * w..y * w + w].fill(top + (bottom - top) * t);
        }
        Self { w, h, px }
    }

    /// Paints every pixel whose coverage `f(x, y)` is above zero, inside a box.
    fn cover(&mut self, bx: [f32; 4], ink: f32, alpha: f32, f: impl Fn(f32, f32) -> f32) {
        let x0 = bx[0].floor().max(0.0) as usize;
        let y0 = bx[1].floor().max(0.0) as usize;
        let x1 = (bx[2].ceil().max(0.0) as usize).min(self.w);
        let y1 = (bx[3].ceil().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let a = f(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0) * alpha;
                if a > 0.0 {
                    let p = &mut self.px[y * self.w + x];
                    *p += (ink - *p) * a;
                }
            }
        }
    }

    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, ink: f32, alpha: f32) {
        let pad = width + 1.0;
        let bx = [a[0].min(b[0]) - pad, a[1].min(b[1]) - pad, a[0].max(b[0]) + pad, a[1].max(b[1]) + pad];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        self.cover(bx, ink, alpha, |x, y| {
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / len2).clamp(0.0, 1.0);
            let d = ((x - a[0] - t * dx).powi(2) + (y - a[1] - t * dy).powi(2)).sqrt();
            width * 0.5 + 0.5 - d
        });
    }

    fn poly(&mut self, pts: &[[f32; 2]], closed: bool, width: f32, ink: f32, alpha: f32) {
        for i in 0..pts.len().saturating_sub(1) {
            self.line(pts[i], pts[i + 1], width, ink, alpha);
        }
        if closed && pts.len() > 2 {
            self.line(pts[pts.len() - 1], pts[0], width, ink, alpha);
        }
    }

    fn ellipse(&mut self, c: [f32; 2], rx: f32, ry: f32, rot: f32, width: f32, ink: f32, alpha: f32) {
        let pts: Vec<[f32; 2]> = (0..48)
            .map(|i| {
                let t = i as f32 / 48.0 * std::f32::consts::TAU;
                let (x, y) = (t.cos() * rx, t.sin() * ry);
                [c[0] + x * rot.cos() - y * rot.sin(), c[1] + x * rot.sin() + y * rot.cos()]
            })
            .collect();
        self.poly(&pts, true, width, ink, alpha);
    }

    fn disc(&mut self, c: [f32; 2], r: f32, ink: f32, alpha: f32) {
        self.cover([c[0] - r - 1.0, c[1] - r - 1.0, c[0] + r + 1.0, c[1] + r + 1.0], ink, alpha, |x, y| {
            r + 0.5 - ((x - c[0]).powi(2) + (y - c[1]).powi(2)).sqrt()
        });
    }

    fn cube(&mut self, c: [f32; 2], s: f32, width: f32, ink: f32, alpha: f32) {
        let o = [s * 0.42, -s * 0.32];
        let f = [[c[0] - s / 2.0, c[1] - s / 2.0], [c[0] + s / 2.0, c[1] - s / 2.0], [c[0] + s / 2.0, c[1] + s / 2.0], [c[0] - s / 2.0, c[1] + s / 2.0]];
        let b: Vec<[f32; 2]> = f.iter().map(|p| [p[0] + o[0], p[1] + o[1]]).collect();
        self.poly(&f, true, width, ink, alpha);
        self.poly(&b, true, width, ink, alpha * 0.55);
        for i in 0..4 {
            self.line(f[i], b[i], width, ink, alpha * 0.7);
        }
    }

    fn sphere(&mut self, c: [f32; 2], r: f32, width: f32, ink: f32, alpha: f32) {
        self.ellipse(c, r, r, 0.0, width, ink, alpha);
        self.ellipse(c, r, r * 0.32, 0.0, width * 0.8, ink, alpha * 0.6);
        self.ellipse(c, r * 0.32, r, 0.0, width * 0.8, ink, alpha * 0.6);
    }

    fn image(self) -> ColorImage {
        let pixels = self
            .px
            .into_iter()
            .map(|v| {
                let g = (v.clamp(0.0, 1.0) * 255.0) as u8;
                Color32::from_rgb(g, g, g.saturating_add(3))
            })
            .collect();
        ColorImage::new([self.w, self.h], pixels)
    }
}

/// Wireframe shapes used by --demo, so screenshots never show anyone's artwork.
/// style 0..3 = documents (paper, mid gray, dark, light); 10+ = material tiles by kind.
fn procedural(seed: u64, style: u8) -> ColorImage {
    let mut s = seed | 1;
    if style >= 10 {
        return material_tile(&mut s, style - 10);
    }
    let (w, h) = (256usize, 320usize);
    let (wf, hf) = (w as f32, h as f32);
    let (top, bottom, ink) = match style {
        0 => (0.93, 0.88, 0.22),
        1 => (0.52, 0.42, 0.95),
        2 => (0.20, 0.14, 0.86),
        _ => (0.80, 0.72, 0.18),
    };
    let mut c = Canvas::new(w, h, top, bottom);
    // perspective floor
    let horizon = hf * (0.52 + next(&mut s) * 0.14);
    let vp = [wf * (0.25 + next(&mut s) * 0.5), horizon];
    c.line([0.0, horizon], [wf, horizon], 1.0, ink, 0.35);
    for i in -6..=6 {
        c.line(vp, [vp[0] + i as f32 * wf * 0.22, hf + 4.0], 1.0, ink, 0.18);
    }
    for k in 1..6 {
        let y = horizon + (hf - horizon) * (k as f32 / 6.0).powf(1.7);
        c.line([0.0, y], [wf, y], 1.0, ink, 0.14);
    }
    // a few solids with construction lines
    let n = 2 + (next(&mut s) * 3.0) as usize;
    for k in 0..n {
        let cx = wf * (0.18 + next(&mut s) * 0.64);
        let cy = hf * (0.22 + next(&mut s) * 0.5);
        let r = wf * (0.10 + next(&mut s) * 0.14);
        let alpha = 0.75 + next(&mut s) * 0.25;
        if k == 0 {
            c.disc([cx, cy], r * 0.95, ink, 0.08);
        }
        match (next(&mut s) * 4.0) as u32 {
            0 => c.sphere([cx, cy], r, 1.6, ink, alpha),
            1 => c.cube([cx, cy], r * 1.5, 1.6, ink, alpha),
            2 => {
                let t = [[cx, cy - r], [cx + r, cy + r * 0.8], [cx - r, cy + r * 0.8]];
                c.poly(&t, true, 1.6, ink, alpha);
                c.line([cx, cy - r], [cx, cy + r * 0.8], 1.0, ink, alpha * 0.4);
            }
            _ => {
                let q = [[cx - r, cy - r * 0.7], [cx + r, cy - r * 0.7], [cx + r, cy + r * 0.7], [cx - r, cy + r * 0.7]];
                c.poly(&q, true, 1.6, ink, alpha);
                c.line(q[0], q[2], 1.0, ink, alpha * 0.35);
                c.line(q[1], q[3], 1.0, ink, alpha * 0.35);
            }
        }
        // construction cross
        c.line([cx - r * 1.4, cy], [cx + r * 1.4, cy], 1.0, ink, 0.22);
        c.line([cx, cy - r * 1.4], [cx, cy + r * 1.4], 1.0, ink, 0.22);
    }
    c.image()
}

fn material_tile(s: &mut u64, kind: u8) -> ColorImage {
    let (w, h) = (192usize, 192usize);
    let shade = 0.17 + next(s) * 0.06;
    let mut c = Canvas::new(w, h, shade + 0.04, shade - 0.02);
    let ink = 0.86;
    let m = [96.0, 96.0];
    let j = |s: &mut u64| (next(s) - 0.5) * 18.0;
    match kind {
        0 => {
            // brush: a tapered wavy stroke
            let phase = next(s) * 6.0;
            let pts: Vec<[f32; 2]> = (0..40).map(|i| {
                let t = i as f32 / 39.0;
                [36.0 + t * 120.0, 96.0 + (t * 6.0 + phase).sin() * 26.0]
            }).collect();
            for i in 0..pts.len() - 1 {
                let t = i as f32 / pts.len() as f32;
                c.line(pts[i], pts[i + 1], 2.0 + (t * std::f32::consts::PI).sin() * 9.0, ink, 0.9);
            }
        }
        1 => {
            // image: frame with mountains and a sun
            let r = [[40.0, 52.0], [152.0, 52.0], [152.0, 140.0], [40.0, 140.0]];
            c.poly(&r, true, 2.0, ink, 0.85);
            let peak = 70.0 + next(s) * 20.0;
            c.poly(&[[40.0, 140.0], [84.0, peak + 10.0], [110.0, 118.0], [128.0, peak + 24.0], [152.0, 140.0]], false, 2.0, ink, 0.85);
            c.ellipse([126.0, 78.0], 10.0, 10.0, 0.0, 2.0, ink, 0.85);
        }
        2 => {
            let cs = 64.0 + j(s);
            c.cube([86.0, 104.0], cs, 2.0, ink, 0.9);
        }
        3 => {
            // pose: mannequin made of joints and limbs
            let lean = j(s) * 0.6;
            let head = [96.0 + lean, 46.0];
            let neck = [96.0 + lean * 0.8, 62.0];
            let hip = [96.0, 112.0];
            c.ellipse(head, 12.0, 14.0, 0.0, 2.0, ink, 0.9);
            c.line(neck, hip, 2.4, ink, 0.9);
            let sh = [neck[0], neck[1] + 8.0];
            c.poly(&[[sh[0] - 30.0, sh[1] + 30.0 + j(s)], [sh[0] - 22.0, sh[1] + 4.0], sh, [sh[0] + 22.0, sh[1] + 4.0], [sh[0] + 34.0, sh[1] + 28.0 + j(s)]], false, 2.0, ink, 0.9);
            c.poly(&[[hip[0] - 22.0, 160.0], [hip[0] - 10.0, 136.0], hip, [hip[0] + 12.0, 136.0], [hip[0] + 26.0, 160.0]], false, 2.0, ink, 0.9);
            for p in [head, neck, hip] {
                c.disc(p, 3.0, ink, 0.9);
            }
        }
        4 => {
            c.ellipse([96.0, 86.0], 58.0, 38.0, 0.0, 2.2, ink, 0.9);
            c.poly(&[[78.0, 118.0], [66.0, 150.0], [98.0, 123.0]], false, 2.2, ink, 0.9);
        }
        5 => {
            // frame template: three panels
            let gap = 6.0;
            c.poly(&[[36.0, 40.0], [156.0, 40.0], [156.0, 92.0 - gap], [36.0, 92.0 - gap]], true, 2.0, ink, 0.9);
            c.poly(&[[36.0, 92.0], [92.0 - gap, 92.0], [92.0 - gap, 152.0], [36.0, 152.0]], true, 2.0, ink, 0.9);
            c.poly(&[[92.0, 92.0], [156.0, 92.0], [156.0, 152.0], [92.0, 152.0]], true, 2.0, ink, 0.9);
        }
        6 => {
            c.poly(&[[108.0, 36.0], [70.0, 104.0], [98.0, 104.0], [84.0, 156.0], [126.0, 82.0], [98.0, 82.0]], true, 2.2, ink, 0.9);
        }
        _ => c.sphere(m, 46.0 + j(s), 2.0, ink, 0.9),
    }
    c.image()
}

#[cfg(test)]
mod decode_test {
    #[test]
    fn decodes_cached_web_images() {
        let Ok(dir) = std::env::var("DECODE_DIR") else { return };
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            let r = image::ImageReader::open(&p).unwrap().with_guessed_format().unwrap();
            let fmt = r.format();
            if let Err(err) = r.decode() {
                println!("FAIL {} {:?} {}", p.display(), fmt, err);
            }
        }
    }
}
