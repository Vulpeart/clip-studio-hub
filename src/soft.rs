//! CPU renderer for egui meshes.
//!
//! The Hub draws flat shapes, text and a few dozen thumbnails, which a CPU handles
//! easily. Skipping OpenGL saves the 60–80 MB the GPU driver maps into the process.
//!
//! Colours are premultiplied sRGB and blend in gamma space, as egui_glow does.
//! Triangles are filled with integer edge functions and a top-left rule, so the two
//! triangles of a rectangle never blend the same pixel twice. Rows are split into
//! horizontal bands that run on parallel threads.

use egui::epaint::{ClippedPrimitive, Primitive, Vertex};
use egui::{Color32, ColorImage, TextureFilter, TextureId, TexturesDelta};
use std::collections::HashMap;

const SUB: i64 = 16; // sub-pixel precision (1/16 px)

struct Tex {
    w: usize,
    h: usize,
    px: Vec<Color32>,
    linear: bool,
}

pub struct Soft {
    textures: HashMap<TextureId, Tex>,
    threads: usize,
    /// bumped whenever a texture's pixels change, so meshes using it repaint
    tex_gen: HashMap<TextureId, u64>,
    gen: u64,
    // damage tracking: last frame's mesh fingerprints and our own back buffer
    prev: Vec<(u64, [i64; 4])>,
    back: Vec<u32>,
    back_dims: (usize, usize, u32),
    /// pixels repainted by the last damaged frame (for the metrics)
    pub last_damage_px: usize,
}

impl Soft {
    pub fn new() -> Self {
        let threads = std::thread::available_parallelism().map(|n| n.get().clamp(1, 8)).unwrap_or(4);
        Self { textures: HashMap::new(), threads, tex_gen: HashMap::new(), gen: 0, prev: vec![], back: vec![], back_dims: (0, 0, 0), last_damage_px: 0 }
    }

    pub fn set_textures(&mut self, delta: &TexturesDelta) {
        for (id, list) in &delta.set {
            self.gen += 1;
            self.tex_gen.insert(*id, self.gen);
            for d in list {
                let egui::ImageData::Color(img) = &d.image;
                let [w, h] = img.size();
                let pixels = img.pixels();
                let linear = d.options.magnification == TextureFilter::Linear;
                match d.pos {
                    None => {
                        self.textures.insert(*id, Tex { w, h, px: pixels.to_vec(), linear });
                    }
                    Some([x0, y0]) => {
                        if let Some(t) = self.textures.get_mut(id) {
                            for y in 0..h {
                                let dst = (y0 + y) * t.w + x0;
                                if y0 + y < t.h && x0 + w <= t.w {
                                    t.px[dst..dst + w].copy_from_slice(&pixels[y * w..y * w + w]);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn free_textures(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
            self.tex_gen.remove(id);
        }
    }

    /// Paints the whole frame into a `0x00RRGGBB` buffer of `w * h` pixels.
    pub fn paint(&self, buf: &mut [u32], w: usize, h: usize, prims: &[ClippedPrimitive], ppp: f32, clear: Color32) {
        self.paint_rect(buf, w, [0, 0, w as i64, h as i64], prims, ppp, clear);
    }

    /// Clears `r` (pixels, half-open) and draws every primitive clipped to it,
    /// splitting tall regions into bands on parallel threads.
    fn paint_rect(&self, buf: &mut [u32], w: usize, r: [i64; 4], prims: &[ClippedPrimitive], ppp: f32, clear: Color32) {
        let clear = (clear.r() as u32) << 16 | (clear.g() as u32) << 8 | clear.b() as u32;
        let (ry0, ry1) = (r[1].max(0) as usize, r[3].max(0) as usize);
        if ry1 <= ry0 || r[2] <= r[0] {
            return;
        }
        let area = (r[2] - r[0]) as usize * (ry1 - ry0);
        let bands = if area < 200_000 { 1 } else { self.threads };
        let rows = (ry1 - ry0).div_ceil(bands).max(1);
        // Once per call, not once per band: vertices in fixed point and each triangle's pixel rows.
        // Bands then drop triangles outside their rows before any setup work.
        let prep: Vec<Option<(Vec<[i64; 2]>, Vec<(i64, i64)>)>> = prims
            .iter()
            .map(|p| {
                let Primitive::Mesh(mesh) = &p.primitive else { return None };
                let c = p.clip_rect;
                if (c.max.y * ppp) < ry0 as f32 || (c.min.y * ppp) > ry1 as f32 || (c.max.x * ppp) < r[0] as f32 || (c.min.x * ppp) > r[2] as f32 {
                    return None;
                }
                let fixed: Vec<[i64; 2]> = mesh.vertices.iter().map(|v| [(v.pos.x * ppp * SUB as f32).round() as i64, (v.pos.y * ppp * SUB as f32).round() as i64]).collect();
                let rows = mesh
                    .indices
                    .chunks_exact(3)
                    .map(|t| {
                        let (a, b, c) = (fixed[t[0] as usize][1], fixed[t[1] as usize][1], fixed[t[2] as usize][1]);
                        (a.min(b).min(c) / SUB, (a.max(b).max(c) + SUB - 1) / SUB)
                    })
                    .collect();
                Some((fixed, rows))
            })
            .collect();
        let job = |y0: usize, chunk: &mut [u32]| {
            let y1 = y0 + chunk.len() / w;
            for y in 0..(y1 - y0) {
                chunk[y * w + r[0] as usize..y * w + r[2] as usize].fill(clear);
            }
            for (p, pre) in prims.iter().zip(&prep) {
                let Primitive::Mesh(mesh) = &p.primitive else { continue };
                let Some((fixed, tri_rows)) = pre else { continue };
                let Some(tex) = self.textures.get(&mesh.texture_id) else { continue };
                let c = p.clip_rect;
                let clip = [
                    ((c.min.x * ppp).round().max(r[0] as f32) as i64).min(r[2]),
                    ((c.min.y * ppp).round().max(y0 as f32) as i64).min(y1 as i64),
                    ((c.max.x * ppp).round().max(0.0) as i64).min(r[2]),
                    ((c.max.y * ppp).round().max(0.0) as i64).min(y1 as i64),
                ];
                if clip[0] >= clip[2] || clip[1] >= clip[3] {
                    continue;
                }
                for (tri, &(ty0, ty1)) in mesh.indices.chunks_exact(3).zip(tri_rows) {
                    if ty1 <= clip[1] || ty0 >= clip[3] {
                        continue;
                    }
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    raster(chunk, w, y0, clip, [&mesh.vertices[a], &mesh.vertices[b], &mesh.vertices[c]], [fixed[a], fixed[b], fixed[c]], tex);
                }
            }
        };
        let region = &mut buf[ry0 * w..ry1 * w];
        if bands == 1 {
            job(ry0, region);
        } else {
            std::thread::scope(|s| {
                for (i, chunk) in region.chunks_mut(rows * w).enumerate() {
                    let job = &job;
                    s.spawn(move || job(ry0 + i * rows, chunk));
                }
            });
        }
    }

    /// Fingerprint + pixel bounds of every mesh (bounds already clipped).
    fn fingerprints(&self, prims: &[ClippedPrimitive], ppp: f32, w: usize, h: usize) -> Vec<(u64, [i64; 4])> {
        let mut out = Vec::with_capacity(prims.len());
        for p in prims {
            let Primitive::Mesh(mesh) = &p.primitive else { continue };
            let mut hsh = 0xcbf29ce484222325u64;
            let mut mix = |x: u64| hsh = (hsh ^ x).wrapping_mul(0x100000001b3);
            let c = p.clip_rect;
            for f in [c.min.x, c.min.y, c.max.x, c.max.y] {
                mix(f.to_bits() as u64);
            }
            mix(match mesh.texture_id {
                TextureId::Managed(m) => m,
                TextureId::User(u) => u ^ (1 << 63),
            });
            mix(*self.tex_gen.get(&mesh.texture_id).unwrap_or(&0));
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for v in &mesh.vertices {
                mix((v.pos.x.to_bits() as u64) << 32 | v.pos.y.to_bits() as u64);
                mix((v.uv.x.to_bits() as u64) << 32 | v.uv.y.to_bits() as u64);
                mix(u32::from_ne_bytes(v.color.to_array()) as u64);
                x0 = x0.min(v.pos.x);
                y0 = y0.min(v.pos.y);
                x1 = x1.max(v.pos.x);
                y1 = y1.max(v.pos.y);
            }
            for &i in &mesh.indices {
                mix(i as u64);
            }
            let b = [
                ((x0.max(c.min.x) * ppp).floor() as i64 - 1).clamp(0, w as i64),
                ((y0.max(c.min.y) * ppp).floor() as i64 - 1).clamp(0, h as i64),
                ((x1.min(c.max.x) * ppp).ceil() as i64 + 1).clamp(0, w as i64),
                ((y1.min(c.max.y) * ppp).ceil() as i64 + 1).clamp(0, h as i64),
            ];
            if b[0] < b[2] && b[1] < b[3] {
                out.push((hsh, b));
            }
        }
        out
    }

    /// Repaints only what changed since the last call, into `out` (the window's
    /// buffer). `out_kept` says whether `out` still holds the previous frame.
    /// Returns the damaged rectangles, for `present_with_damage`.
    pub fn paint_damaged(&mut self, out: &mut [u32], out_kept: bool, w: usize, h: usize, prims: &[ClippedPrimitive], ppp: f32, clear: Color32) -> Vec<[i64; 4]> {
        let fp = self.fingerprints(prims, ppp, w, h);
        let clear_key = u32::from_ne_bytes(clear.to_array());
        let full = [0, 0, w as i64, h as i64];
        let mut damage: Vec<[i64; 4]> = if self.back_dims != (w, h, clear_key) || self.back.len() != w * h {
            self.back = vec![0; w * h];
            self.back_dims = (w, h, clear_key);
            vec![full]
        } else {
            // symmetric difference of the two frames' meshes
            let mut old: HashMap<u64, Vec<[i64; 4]>> = HashMap::new();
            for (k, b) in &self.prev {
                old.entry(*k).or_default().push(*b);
            }
            let mut d = vec![];
            for (k, b) in &fp {
                match old.get_mut(k).and_then(|v| v.pop()) {
                    Some(_) => {}
                    None => d.push(*b),
                }
            }
            d.extend(old.into_values().flatten());
            d
        };
        // merge overlapping rectangles; too many → one bounding box
        let mut merged: Vec<[i64; 4]> = vec![];
        damage.sort_by_key(|r| (r[1], r[0]));
        for r in damage.drain(..) {
            if let Some(m) = merged.iter_mut().find(|m| m[0] <= r[2] + 8 && r[0] <= m[2] + 8 && m[1] <= r[3] + 8 && r[1] <= m[3] + 8) {
                *m = [m[0].min(r[0]), m[1].min(r[1]), m[2].max(r[2]), m[3].max(r[3])];
            } else {
                merged.push(r);
            }
        }
        if merged.len() > 12 {
            let u = merged.iter().fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |a, r| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]);
            merged = vec![u];
        }
        let mut back = std::mem::take(&mut self.back);
        let mut px = 0usize;
        for r in &merged {
            self.paint_rect(&mut back, w, *r, prims, ppp, clear);
            px += ((r[2] - r[0]) * (r[3] - r[1])) as usize;
        }
        // copy to the window buffer: only the damage when it kept the last frame
        if out_kept {
            for r in &merged {
                for y in r[1] as usize..r[3] as usize {
                    let (a, b) = (y * w + r[0] as usize, y * w + r[2] as usize);
                    out[a..b].copy_from_slice(&back[a..b]);
                }
            }
        } else {
            out[..w * h].copy_from_slice(&back);
            merged = vec![full];
        }
        self.back = back;
        self.prev = fp;
        self.last_damage_px = px;
        merged
    }
}

pub fn to_image(buf: &[u32], w: usize, h: usize) -> ColorImage {
    let px = buf[..w * h].iter().map(|&c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)).collect();
    ColorImage::new([w, h], px)
}

#[inline]
fn edge(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// A pixel on an edge belongs to one of the two triangles sharing it.
#[inline]
fn owns_edge(a: [i64; 2], b: [i64; 2]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    dy < 0 || (dy == 0 && dx > 0)
}

#[inline]
fn rgba(c: Color32) -> [f32; 4] {
    [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
}

#[inline]
fn sample(t: &Tex, u: f32, v: f32) -> [f32; 4] {
    if !t.linear {
        let x = ((u * t.w as f32) as isize).clamp(0, t.w as isize - 1) as usize;
        let y = ((v * t.h as f32) as isize).clamp(0, t.h as isize - 1) as usize;
        return rgba(t.px[y * t.w + x]);
    }
    let fx = u * t.w as f32 - 0.5;
    let fy = v * t.h as f32 - 0.5;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let (ax, ay) = (fx - x0, fy - y0);
    let cl = |x: f32, n: usize| (x as isize).clamp(0, n as isize - 1) as usize;
    let (xa, xb) = (cl(x0, t.w), cl(x0 + 1.0, t.w));
    let (ya, yb) = (cl(y0, t.h), cl(y0 + 1.0, t.h));
    let p = |x: usize, y: usize| rgba(t.px[y * t.w + x]);
    let (c00, c10, c01, c11) = (p(xa, ya), p(xb, ya), p(xa, yb), p(xb, yb));
    let mut o = [0.0; 4];
    for i in 0..4 {
        let top = c00[i] + (c10[i] - c00[i]) * ax;
        let bot = c01[i] + (c11[i] - c01[i]) * ax;
        o[i] = top + (bot - top) * ay;
    }
    o
}

#[inline]
fn blend(dst: &mut u32, s: [f32; 4]) {
    let a = s[3];
    if a <= 0.5 && s[0] + s[1] + s[2] <= 0.5 {
        return;
    }
    if a >= 254.5 {
        *dst = (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32;
        return;
    }
    let k = 1.0 - a / 255.0;
    let d = *dst;
    let r = (s[0] + ((d >> 16) & 255) as f32 * k).min(255.0) as u32;
    let g = (s[1] + ((d >> 8) & 255) as f32 * k).min(255.0) as u32;
    let b = (s[2] + (d & 255) as f32 * k).min(255.0) as u32;
    *dst = r << 16 | g << 8 | b;
}

fn raster(buf: &mut [u32], w: usize, y0: usize, clip: [i64; 4], v: [&Vertex; 3], p: [[i64; 2]; 3], tex: &Tex) {
    let mut p = p;
    let mut vv = v;
    let mut area = edge(p[0], p[1], p[2]);
    if area == 0 {
        return;
    }
    if area < 0 {
        p.swap(1, 2);
        vv.swap(1, 2);
        area = -area;
    }
    // bounding box in pixels, clipped
    let minx = (p[0][0].min(p[1][0]).min(p[2][0]) / SUB).max(clip[0]);
    let maxx = ((p[0][0].max(p[1][0]).max(p[2][0]) + SUB - 1) / SUB).min(clip[2]);
    let miny = (p[0][1].min(p[1][1]).min(p[2][1]) / SUB).max(clip[1]);
    let maxy = ((p[0][1].max(p[1][1]).max(p[2][1]) + SUB - 1) / SUB).min(clip[3]);
    if minx >= maxx || miny >= maxy {
        return;
    }
    // edge functions at the first pixel centre; w_i is opposite vertex i
    let e = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
    let bias = [!owns_edge(e[0].0, e[0].1) as i64, !owns_edge(e[1].0, e[1].1) as i64, !owns_edge(e[2].0, e[2].1) as i64];
    let start = [minx * SUB + SUB / 2, miny * SUB + SUB / 2];
    let mut row = [edge(e[0].0, e[0].1, start) - bias[0], edge(e[1].0, e[1].1, start) - bias[1], edge(e[2].0, e[2].1, start) - bias[2]];
    let dx = [-(e[0].1[1] - e[0].0[1]) * SUB, -(e[1].1[1] - e[1].0[1]) * SUB, -(e[2].1[1] - e[2].0[1]) * SUB];
    let dy = [(e[0].1[0] - e[0].0[0]) * SUB, (e[1].1[0] - e[1].0[0]) * SUB, (e[2].1[0] - e[2].0[0]) * SUB];

    let cols = [rgba(vv[0].color), rgba(vv[1].color), rgba(vv[2].color)];
    let flat_col = vv[0].color == vv[1].color && vv[1].color == vv[2].color;
    let flat_uv = vv[0].uv == vv[1].uv && vv[1].uv == vv[2].uv;
    let inv = 1.0 / area as f32;
    let flat_src = if flat_col && flat_uv {
        let t = sample(tex, vv[0].uv.x, vv[0].uv.y);
        Some(mul(cols[0], t))
    } else {
        None
    };
    let t_const = if flat_uv { Some(sample(tex, vv[0].uv.x, vv[0].uv.y)) } else { None };

    for y in miny..maxy {
        let mut wv = row;
        let line = (y as usize - y0) * w;
        row[0] += dy[0];
        row[1] += dy[1];
        row[2] += dy[2];
        // jump straight to where the row enters the triangle
        let mut skip = 0i64;
        let mut empty = false;
        for i in 0..3 {
            if wv[i] < 0 {
                if dx[i] <= 0 {
                    empty = true;
                } else {
                    skip = skip.max((-wv[i] + dx[i] - 1) / dx[i]);
                }
            }
        }
        if empty {
            continue;
        }
        let mut x = minx + skip;
        for i in 0..3 {
            wv[i] += dx[i] * skip;
        }
        while x < maxx && (wv[0] | wv[1] | wv[2]) >= 0 {
            let px = &mut buf[line + x as usize];
            if let Some(s) = flat_src {
                blend(px, s);
            } else {
                let b = [(wv[0] + bias[0]) as f32 * inv, (wv[1] + bias[1]) as f32 * inv, (wv[2] + bias[2]) as f32 * inv];
                let c = if flat_col { cols[0] } else { lerp3(&cols, b) };
                let t = match t_const {
                    Some(t) => t,
                    None => {
                        let u = vv[0].uv.x * b[0] + vv[1].uv.x * b[1] + vv[2].uv.x * b[2];
                        let v = vv[0].uv.y * b[0] + vv[1].uv.y * b[1] + vv[2].uv.y * b[2];
                        sample(tex, u, v)
                    }
                };
                blend(px, mul(c, t));
            }
            wv[0] += dx[0];
            wv[1] += dx[1];
            wv[2] += dx[2];
            x += 1;
        }
    }
}

#[inline]
fn lerp3(c: &[[f32; 4]; 3], b: [f32; 3]) -> [f32; 4] {
    let mut o = [0.0; 4];
    for i in 0..4 {
        o[i] = c[0][i] * b[0] + c[1][i] * b[1] + c[2][i] * b[2];
    }
    o
}

#[inline]
fn mul(c: [f32; 4], t: [f32; 4]) -> [f32; 4] {
    [c[0] * t[0] / 255.0, c[1] * t[1] / 255.0, c[2] * t[2] / 255.0, c[3] * t[3] / 255.0]
}
