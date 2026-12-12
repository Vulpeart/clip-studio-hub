//! Real 3D models for the preview: glTF / GLB, OBJ (+MTL colours) and STL are read from disk,
//! the shapes of Clip Studio's 3D primitives are rebuilt from their names, and everything is
//! drawn by a small CPU rasterizer with a depth buffer into an image the UI shows.
//!
//! Clip Studio's own 3D material data (.cmo / CLIP_STUDIO_3D_DATA2) is encrypted by Celsys and
//! is deliberately not read here.

use egui::{Color32, ColorImage};
use std::path::Path;

#[derive(Clone)]
pub struct Tex {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

#[derive(Clone)]
pub struct Model {
    /// unit-sized and centred; y points down (screen convention)
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[u8; 3]>,
    pub tris: Vec<[u32; 3]>,
    /// texture per triangle (index into `texs`), or u16::MAX for none
    pub tri_tex: Vec<u16>,
    pub texs: Vec<Tex>,
    pub format: &'static str,
}

impl Model {
    pub fn vertices(&self) -> usize {
        self.pos.len()
    }
    pub fn triangles(&self) -> usize {
        self.tris.len()
    }
    /// Turns a Z-up model (Blender, many CAD and print files) upright, or back: 90° about X.
    pub fn swap_up(&mut self) {
        for p in self.pos.iter_mut().chain(self.nrm.iter_mut()) {
            *p = [p[0], -p[2], p[1]];
        }
    }
}

#[cfg(test)]
mod tests {
    /// `HUB_RENDER_DIR=<dir> cargo test` writes a turntable frame of each primitive there.
    #[test]
    fn primitives_render() {
        for name in ["Cube", "Prism", "Pyramid", "Sphere", "Plane", "Cylinder", "Cone", "立方体"] {
            let m = super::primitive(name).expect(name);
            assert!(m.triangles() > 0);
            let img = super::render(&m, 240, 200, 2, &super::View { yaw: -0.6, pitch: -0.35, zoom: 1.0, wire: false, dark: true });
            assert!(img.pixels().iter().any(|c| c.a() == 255), "{name} drew nothing");
            if let Ok(dir) = std::env::var("HUB_RENDER_DIR") {
                let raw: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), c.a()]).collect();
                image::RgbaImage::from_raw(240, 200, raw).unwrap().save(format!("{dir}/{name}.png")).unwrap();
            }
        }
        assert!(super::primitive("3D drawing figure").is_none());
    }
}

// ------------------------------------------------------------------ loading

pub fn is_model_path(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("glb" | "gltf" | "obj" | "stl"))
}

pub fn load(path: &Path) -> Result<Model, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut m = match ext.as_str() {
        "glb" => gltf(&bytes, true, path)?,
        "gltf" => gltf(&bytes, false, path)?,
        "obj" => obj(&bytes, path)?,
        "stl" => stl(&bytes)?,
        _ => return Err("unsupported format".into()),
    };
    if m.tris.is_empty() {
        return Err("no triangles".into());
    }
    finish(&mut m);
    Ok(m)
}

fn empty(format: &'static str) -> Model {
    Model { pos: vec![], nrm: vec![], uv: vec![], col: vec![], tris: vec![], tri_tex: vec![], texs: vec![], format }
}

/// Centres, scales to unit size, flips y to point down, fills missing normals.
fn finish(m: &mut Model) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &m.pos {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max).max(1e-9);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    for p in &mut m.pos {
        *p = [(p[0] - c[0]) / size, -(p[1] - c[1]) / size, (p[2] - c[2]) / size];
    }
    if m.nrm.len() != m.pos.len() {
        // smooth normals: area-weighted face normals summed per vertex
        let mut n = vec![[0.0f32; 3]; m.pos.len()];
        for t in &m.tris {
            let fnm = face_normal(m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
            for &i in t {
                for k in 0..3 {
                    n[i as usize][k] += fnm[k];
                }
            }
        }
        m.nrm = n.into_iter().map(norm).collect();
    } else {
        for v in &mut m.nrm {
            *v = norm([v[0], -v[1], v[2]]);
        }
    }
    if m.col.len() != m.pos.len() {
        m.col = vec![[204, 204, 208]; m.pos.len()];
    }
    if m.uv.len() != m.pos.len() {
        m.uv = vec![[0.0, 0.0]; m.pos.len()];
    }
    if m.tri_tex.len() != m.tris.len() {
        m.tri_tex = vec![u16::MAX; m.tris.len()];
    }
}

fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        [v[0] / l, v[1] / l, v[2] / l]
    }
}

fn rgb(f: &[f32]) -> [u8; 3] {
    let c = |x: f32| (x.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8; // linear → sRGB
    [c(f[0]), c(f[1]), c(f[2])]
}

// ---- OBJ

fn obj(bytes: &[u8], path: &Path) -> Result<Model, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut m = empty("OBJ");
    let (mut vs, mut vts, mut vns) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 2]>::new(), Vec::<[f32; 3]>::new());
    let mut mtl = std::collections::HashMap::<String, [u8; 3]>::new();
    let mut cur = [204u8, 204, 208];
    let mut has_vn = true;
    let mut cache = std::collections::HashMap::<(i64, i64, i64, [u8; 3]), u32>::new();
    let f = |s: &str| s.parse::<f32>().unwrap_or(0.0);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let a: Vec<f32> = it.map(f).collect();
                if a.len() >= 3 {
                    vs.push([a[0], a[1], a[2]]);
                }
            }
            Some("vt") => {
                let a: Vec<f32> = it.map(f).collect();
                vts.push([*a.first().unwrap_or(&0.0), 1.0 - *a.get(1).unwrap_or(&0.0)]);
            }
            Some("vn") => {
                let a: Vec<f32> = it.map(f).collect();
                if a.len() >= 3 {
                    vns.push([a[0], a[1], a[2]]);
                }
            }
            Some("mtllib") => {
                let name = line.trim_start()[6..].trim();
                if let Ok(t) = std::fs::read_to_string(path.with_file_name(name)) {
                    let mut cur_name = String::new();
                    for l in t.lines() {
                        let mut w = l.split_whitespace();
                        match w.next() {
                            Some("newmtl") => cur_name = w.collect::<Vec<_>>().join(" "),
                            Some("Kd") => {
                                let a: Vec<f32> = w.map(f).collect();
                                if a.len() >= 3 {
                                    // MTL colours are usually authored in sRGB already
                                    mtl.insert(cur_name.clone(), [(a[0].clamp(0.0, 1.0) * 255.0) as u8, (a[1].clamp(0.0, 1.0) * 255.0) as u8, (a[2].clamp(0.0, 1.0) * 255.0) as u8]);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Some("usemtl") => {
                let name = it.collect::<Vec<_>>().join(" ");
                cur = *mtl.get(&name).unwrap_or(&[204, 204, 208]);
            }
            Some("f") => {
                let idx = |s: &str, n: usize| -> i64 {
                    let v: i64 = s.parse().unwrap_or(0);
                    if v < 0 {
                        n as i64 + v
                    } else {
                        v - 1
                    }
                };
                let mut poly = vec![];
                for c in it {
                    let mut p = c.split('/');
                    let v = idx(p.next().unwrap_or("0"), vs.len());
                    let t = p.next().filter(|s| !s.is_empty()).map(|s| idx(s, vts.len())).unwrap_or(-1);
                    let n = p.next().filter(|s| !s.is_empty()).map(|s| idx(s, vns.len())).unwrap_or(-1);
                    if v < 0 || v as usize >= vs.len() {
                        continue;
                    }
                    if n < 0 {
                        has_vn = false;
                    }
                    let key = (v, t, n, cur);
                    let id = *cache.entry(key).or_insert_with(|| {
                        m.pos.push(vs[v as usize]);
                        m.uv.push(if t >= 0 && (t as usize) < vts.len() { vts[t as usize] } else { [0.0, 0.0] });
                        m.nrm.push(if n >= 0 && (n as usize) < vns.len() { vns[n as usize] } else { [0.0, 0.0, 0.0] });
                        m.col.push(cur);
                        (m.pos.len() - 1) as u32
                    });
                    poly.push(id);
                }
                for k in 1..poly.len().saturating_sub(1) {
                    m.tris.push([poly[0], poly[k], poly[k + 1]]);
                }
            }
            _ => {}
        }
    }
    if !has_vn {
        m.nrm.clear();
    }
    Ok(m)
}

// ---- STL

fn stl(b: &[u8]) -> Result<Model, String> {
    let mut m = empty("STL");
    let binary = b.len() >= 84 && 84 + u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize * 50 == b.len();
    let mut push = |a: [f32; 3], c: [f32; 3], d: [f32; 3], m: &mut Model| {
        let n = norm(face_normal(a, c, d));
        let base = m.pos.len() as u32;
        for p in [a, c, d] {
            m.pos.push(p);
            m.nrm.push(n);
        }
        m.tris.push([base, base + 1, base + 2]);
    };
    if binary {
        let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
        let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        for i in 0..n {
            let o = 84 + i * 50 + 12;
            let v = |k: usize| [f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8)];
            push(v(0), v(1), v(2), &mut m);
        }
    } else {
        let text = String::from_utf8_lossy(b);
        let mut tri = vec![];
        for line in text.lines() {
            let mut it = line.split_whitespace();
            if it.next() == Some("vertex") {
                let a: Vec<f32> = it.map(|s| s.parse().unwrap_or(0.0)).collect();
                if a.len() >= 3 {
                    tri.push([a[0], a[1], a[2]]);
                }
                if tri.len() == 3 {
                    push(tri[0], tri[1], tri[2], &mut m);
                    tri.clear();
                }
            }
        }
    }
    Ok(m)
}

// ---- glTF 2.0 / GLB

fn b64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn gltf(bytes: &[u8], glb: bool, path: &Path) -> Result<Model, String> {
    use serde_json::Value;
    let (json, bin): (Value, Option<&[u8]>) = if glb {
        if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
            return Err("not a GLB file".into());
        }
        let jl = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json = serde_json::from_slice(&bytes[20..20 + jl]).map_err(|e| e.to_string())?;
        let o = 20 + jl;
        let bin = if bytes.len() >= o + 8 {
            let bl = u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
            Some(&bytes[o + 8..(o + 8 + bl).min(bytes.len())])
        } else {
            None
        };
        (json, bin)
    } else {
        (serde_json::from_slice(bytes).map_err(|e| e.to_string())?, None)
    };
    if json["extensionsRequired"].as_array().is_some_and(|a| a.iter().any(|e| e.as_str() == Some("KHR_draco_mesh_compression") || e.as_str() == Some("EXT_meshopt_compression"))) {
        return Err("compressed glTF (Draco / meshopt) is not supported".into());
    }
    // buffers
    let buffers: Vec<Vec<u8>> = json["buffers"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, b)| match b["uri"].as_str() {
                    Some(u) if u.starts_with("data:") => b64(u.split_once(',').map(|x| x.1).unwrap_or("")),
                    Some(u) => std::fs::read(path.with_file_name(u.replace("%20", " "))).unwrap_or_default(),
                    None if i == 0 => bin.map(|b| b.to_vec()).unwrap_or_default(),
                    None => vec![],
                })
                .collect()
        })
        .unwrap_or_default();
    let views = json["bufferViews"].as_array().cloned().unwrap_or_default();
    let accs = json["accessors"].as_array().cloned().unwrap_or_default();
    let view_bytes = |vi: usize| -> Option<(&[u8], usize)> {
        let v = views.get(vi)?;
        let buf = buffers.get(v["buffer"].as_u64()? as usize)?;
        let off = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = v["byteLength"].as_u64()? as usize;
        Some((buf.get(off..off + len)?, v["byteStride"].as_u64().unwrap_or(0) as usize))
    };
    // reads an accessor as f32 rows (normalized ints are scaled), or u32 for indices
    let read = |ai: usize| -> Option<(Vec<f32>, usize)> {
        let a = accs.get(ai)?;
        let n = a["count"].as_u64()? as usize;
        let comps = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let ct = a["componentType"].as_u64()?;
        let size = match ct {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let normalized = a["normalized"].as_bool().unwrap_or(false);
        let (data, stride) = view_bytes(a["bufferView"].as_u64()? as usize)?;
        let off = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = if stride == 0 { comps * size } else { stride };
        let mut out = Vec::with_capacity(n * comps);
        for i in 0..n {
            for k in 0..comps {
                let o = off + i * stride + k * size;
                let b = data.get(o..o + size)?;
                let v = match ct {
                    5126 => f32::from_le_bytes(b.try_into().ok()?),
                    5125 => u32::from_le_bytes(b.try_into().ok()?) as f32,
                    5123 => {
                        let x = u16::from_le_bytes(b.try_into().ok()?) as f32;
                        if normalized { x / 65535.0 } else { x }
                    }
                    5122 => {
                        let x = i16::from_le_bytes(b.try_into().ok()?) as f32;
                        if normalized { (x / 32767.0).max(-1.0) } else { x }
                    }
                    5121 => {
                        let x = b[0] as f32;
                        if normalized { x / 255.0 } else { x }
                    }
                    _ => {
                        let x = b[0] as i8 as f32;
                        if normalized { (x / 127.0).max(-1.0) } else { x }
                    }
                };
                out.push(v);
            }
        }
        Some((out, comps))
    };
    let read_idx = |ai: usize| -> Option<Vec<u32>> {
        let a = accs.get(ai)?;
        let n = a["count"].as_u64()? as usize;
        let ct = a["componentType"].as_u64()?;
        let size = match ct {
            5121 => 1,
            5123 => 2,
            _ => 4,
        };
        let (data, stride) = view_bytes(a["bufferView"].as_u64()? as usize)?;
        let off = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = if stride == 0 { size } else { stride };
        (0..n)
            .map(|i| {
                let o = off + i * stride;
                let b = data.get(o..o + size)?;
                Some(match size {
                    1 => b[0] as u32,
                    2 => u16::from_le_bytes(b.try_into().ok()?) as u32,
                    _ => u32::from_le_bytes(b.try_into().ok()?),
                })
            })
            .collect()
    };

    let mut m = empty(if glb { "GLB" } else { "glTF" });
    // textures: image index → decoded pixels (only base-colour textures are used)
    let mut tex_slot = std::collections::HashMap::<usize, u16>::new();
    let images = json["images"].as_array().cloned().unwrap_or_default();
    let textures = json["textures"].as_array().cloned().unwrap_or_default();
    let materials = json["materials"].as_array().cloned().unwrap_or_default();
    let mut texture_of = |ti: usize, m: &mut Model| -> Option<u16> {
        let ii = textures.get(ti)?["source"].as_u64()? as usize;
        if let Some(&s) = tex_slot.get(&ii) {
            return Some(s);
        }
        let img = images.get(ii)?;
        let raw: Vec<u8> = if let Some(bv) = img["bufferView"].as_u64() {
            view_bytes(bv as usize)?.0.to_vec()
        } else {
            let u = img["uri"].as_str()?;
            if u.starts_with("data:") {
                b64(u.split_once(',')?.1)
            } else {
                std::fs::read(path.with_file_name(u.replace("%20", " "))).ok()?
            }
        };
        let dec = image::load_from_memory(&raw).ok()?.to_rgb8();
        // cap at 1024 px: plenty for a preview, and keeps memory small
        let dec = if dec.width().max(dec.height()) > 1024 { image::imageops::thumbnail(&dec, 1024 * dec.width() / dec.width().max(dec.height()), 1024 * dec.height() / dec.width().max(dec.height())) } else { dec };
        let (w, h) = (dec.width() as usize, dec.height() as usize);
        m.texs.push(Tex { w, h, px: dec.pixels().map(|p| p.0).collect() });
        let s = (m.texs.len() - 1) as u16;
        tex_slot.insert(ii, s);
        Some(s)
    };

    // walk the scene graph with transforms
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    let meshes = json["meshes"].as_array().cloned().unwrap_or_default();
    let scene = json["scene"].as_u64().unwrap_or(0) as usize;
    let roots: Vec<usize> = json["scenes"][scene]["nodes"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64()).map(|v| v as usize).collect()).unwrap_or_else(|| (0..nodes.len()).collect());
    let mut stack: Vec<(usize, [f32; 16], u32)> = roots.into_iter().map(|r| (r, IDENTITY, 0)).collect();
    while let Some((ni, parent, depth)) = stack.pop() {
        let Some(node) = nodes.get(ni) else { continue };
        if depth > 64 {
            continue;
        }
        let local = node_matrix(node);
        let world = mul(&parent, &local);
        if let Some(children) = node["children"].as_array() {
            for c in children.iter().filter_map(|c| c.as_u64()) {
                stack.push((c as usize, world, depth + 1));
            }
        }
        let Some(mesh) = node["mesh"].as_u64().and_then(|i| meshes.get(i as usize)) else { continue };
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let at = &prim["attributes"];
            let Some((pos, 3)) = at["POSITION"].as_u64().and_then(|a| read(a as usize)) else { continue };
            let nrm = at["NORMAL"].as_u64().and_then(|a| read(a as usize)).filter(|x| x.1 == 3).map(|x| x.0);
            let uv = at["TEXCOORD_0"].as_u64().and_then(|a| read(a as usize)).filter(|x| x.1 == 2).map(|x| x.0);
            let vcol = at["COLOR_0"].as_u64().and_then(|a| read(a as usize));
            let mat = prim["material"].as_u64().and_then(|i| materials.get(i as usize));
            let factor: Vec<f32> = mat.and_then(|m| m["pbrMetallicRoughness"]["baseColorFactor"].as_array()).map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect()).unwrap_or(vec![1.0, 1.0, 1.0, 1.0]);
            let tex = mat.and_then(|mm| mm["pbrMetallicRoughness"]["baseColorTexture"]["index"].as_u64()).and_then(|ti| texture_of(ti as usize, &mut m));
            let n = pos.len() / 3;
            let base = m.pos.len() as u32;
            let nmat = normal_matrix(&world);
            for i in 0..n {
                m.pos.push(xform(&world, [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]));
                if let Some(nr) = &nrm {
                    let v = [nr[i * 3], nr[i * 3 + 1], nr[i * 3 + 2]];
                    m.nrm.push(norm([nmat[0] * v[0] + nmat[1] * v[1] + nmat[2] * v[2], nmat[3] * v[0] + nmat[4] * v[1] + nmat[5] * v[2], nmat[6] * v[0] + nmat[7] * v[1] + nmat[8] * v[2]]));
                }
                m.uv.push(uv.as_ref().map(|u| [u[i * 2], u[i * 2 + 1]]).unwrap_or([0.0, 0.0]));
                let mut c = [factor[0], factor[1], factor[2]];
                if let Some((vc, k)) = &vcol {
                    for j in 0..3 {
                        c[j] *= vc[i * k + j];
                    }
                }
                m.col.push(rgb(&c));
            }
            if nrm.is_none() {
                // keep the vectors aligned; finish() recomputes when any primitive lacked normals
                m.nrm.truncate(0);
            }
            let idx: Vec<u32> = prim["indices"].as_u64().and_then(|a| read_idx(a as usize)).unwrap_or_else(|| (0..n as u32).collect());
            for t in idx.chunks_exact(3) {
                if t.iter().all(|&i| (i as usize) < n) {
                    m.tris.push([base + t[0], base + t[1], base + t[2]]);
                    m.tri_tex.push(tex.unwrap_or(u16::MAX));
                }
            }
        }
    }
    Ok(m)
}

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// column-major 4×4, as glTF stores it
fn node_matrix(n: &serde_json::Value) -> [f32; 16] {
    if let Some(a) = n["matrix"].as_array() {
        if a.len() == 16 {
            let mut m = [0.0; 16];
            for (i, v) in a.iter().enumerate() {
                m[i] = v.as_f64().unwrap_or(0.0) as f32;
            }
            return m;
        }
    }
    let g = |k: &str, d: &[f32]| -> Vec<f32> { n[k].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or(d.to_vec()) };
    let t = g("translation", &[0.0, 0.0, 0.0]);
    let r = g("rotation", &[0.0, 0.0, 0.0, 1.0]);
    let s = g("scale", &[1.0, 1.0, 1.0]);
    let (x, y, z, w) = (r[0], r[1], r[2], r[3]);
    [
        (1.0 - 2.0 * (y * y + z * z)) * s[0],
        (2.0 * (x * y + z * w)) * s[0],
        (2.0 * (x * z - y * w)) * s[0],
        0.0,
        (2.0 * (x * y - z * w)) * s[1],
        (1.0 - 2.0 * (x * x + z * z)) * s[1],
        (2.0 * (y * z + x * w)) * s[1],
        0.0,
        (2.0 * (x * z + y * w)) * s[2],
        (2.0 * (y * z - x * w)) * s[2],
        (1.0 - 2.0 * (x * x + y * y)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

fn mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}

fn xform(m: &[f32; 16], p: [f32; 3]) -> [f32; 3] {
    [m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]]
}

/// inverse-transpose of the upper 3×3 (row-major result), for normals
fn normal_matrix(m: &[f32; 16]) -> [f32; 9] {
    let (a, b, c, d, e, f, g, h, i) = (m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]);
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    let k = if det.abs() < 1e-12 { 1.0 } else { 1.0 / det };
    // cofactor matrix (= inverse-transpose × det)
    [(e * i - f * h) * k, -(d * i - f * g) * k, (d * h - e * g) * k, -(b * i - c * h) * k, (a * i - c * g) * k, -(a * h - b * g) * k, (b * f - c * e) * k, -(a * f - c * d) * k, (a * e - b * d) * k]
}

// ------------------------------------------------------------------ primitives

/// Rebuilds the shape of a Clip Studio 3D primitive from its material name, flat-shaded.
pub fn primitive(name: &str) -> Option<Model> {
    let n = name.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    let mut m = empty("primitive");
    let ring = |k: usize, r: f32, y: f32, phase: f32| -> Vec<[f32; 3]> { (0..k).map(|i| (i as f32 / k as f32 * std::f32::consts::TAU + phase)).map(|a| [a.cos() * r, y, a.sin() * r]).collect() };
    if has(&["cube", "box", "立方体", "直方体", "キューブ"]) {
        let c = [[-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.], [-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]];
        for f in [[0, 1, 2, 3], [5, 4, 7, 6], [4, 0, 3, 7], [1, 5, 6, 2], [3, 2, 6, 7], [4, 5, 1, 0]] {
            quad_grid(&mut m, [c[f[0]], c[f[1]], c[f[2]], c[f[3]]], 3);
        }
    } else if has(&["pyramid", "角錐", "ピラミッド", "四角錐"]) {
        let b = ring(4, 1.0, -1.0, std::f32::consts::FRAC_PI_4);
        let top = [0.0, 1.0, 0.0];
        for i in 0..4 {
            flat(&mut m, &[b[i], b[(i + 1) % 4], top]);
        }
        flat(&mut m, &[b[3], b[2], b[1], b[0]]);
    } else if has(&["cone", "円錐"]) {
        let b = ring(40, 1.0, -1.0, 0.0);
        smooth_side(&mut m, &b, &vec![[0.0, 1.0, 0.0]; 40]);
        flat(&mut m, &b.iter().rev().copied().collect::<Vec<_>>());
    } else if has(&["cylinder", "円柱"]) {
        let (b, t) = (ring(40, 1.0, -1.0, 0.0), ring(40, 1.0, 1.0, 0.0));
        smooth_side(&mut m, &b, &t);
        flat(&mut m, &b.iter().rev().copied().collect::<Vec<_>>());
        flat(&mut m, &t);
    } else if has(&["prism", "角柱"]) {
        let (b, t) = (ring(6, 1.0, -1.0, 0.0), ring(6, 1.0, 1.0, 0.0));
        for i in 0..6 {
            let j = (i + 1) % 6;
            flat(&mut m, &[b[i], b[j], t[j], t[i]]);
        }
        flat(&mut m, &b.iter().rev().copied().collect::<Vec<_>>());
        flat(&mut m, &t);
    } else if has(&["sphere", "ball", "球", "スフィア"]) {
        let (st, sl) = (24usize, 40usize);
        for j in 0..=st {
            let th = j as f32 / st as f32 * std::f32::consts::PI;
            for i in 0..=sl {
                let ph = i as f32 / sl as f32 * std::f32::consts::TAU;
                let p = [th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin()];
                m.pos.push(p);
                m.nrm.push(p);
            }
        }
        for j in 0..st as u32 {
            for i in 0..sl as u32 {
                let a = j * (sl as u32 + 1) + i;
                let b = a + sl as u32 + 1;
                m.tris.push([a, b, a + 1]);
                m.tris.push([a + 1, b, b + 1]);
            }
        }
    } else if has(&["plane", "平面", "板", "プレーン"]) {
        // standing, as Clip Studio's thumbnail shows it; two-sided lighting covers the back
        quad_grid(&mut m, [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]], 3);
    } else if has(&["torus", "donut", "ドーナツ", "トーラス"]) {
        let (a, b, ra, rb) = (48usize, 20usize, 0.7f32, 0.3f32);
        for i in 0..=a {
            let u = i as f32 / a as f32 * std::f32::consts::TAU;
            for j in 0..=b {
                let v = j as f32 / b as f32 * std::f32::consts::TAU;
                m.pos.push([(ra + rb * v.cos()) * u.cos(), rb * v.sin(), (ra + rb * v.cos()) * u.sin()]);
                m.nrm.push([v.cos() * u.cos(), v.sin(), v.cos() * u.sin()]);
            }
        }
        for i in 0..a as u32 {
            for j in 0..b as u32 {
                let p = i * (b as u32 + 1) + j;
                let q = p + b as u32 + 1;
                m.tris.push([p, q, p + 1]);
                m.tris.push([p + 1, q, q + 1]);
            }
        }
    } else {
        return None;
    }
    finish(&mut m);
    Some(m)
}

/// one flat polygon (fan), its own vertices so edges stay crisp
fn flat(m: &mut Model, poly: &[[f32; 3]]) {
    let n = norm(face_normal(poly[0], poly[1], poly[2]));
    let base = m.pos.len() as u32;
    for p in poly {
        m.pos.push(*p);
        m.nrm.push(n);
    }
    for k in 1..poly.len() as u32 - 1 {
        m.tris.push([base, base + k, base + k + 1]);
    }
}

/// a flat quad split into an n×n grid (Clip Studio's cube shows its subdivisions)
fn quad_grid(m: &mut Model, q: [[f32; 3]; 4], n: usize) {
    let lerp = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    for j in 0..n {
        for i in 0..n {
            let (u0, u1, v0, v1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32, j as f32 / n as f32, (j + 1) as f32 / n as f32);
            let at = |u: f32, v: f32| lerp(lerp(q[0], q[1], u), lerp(q[3], q[2], u), v);
            // a slightly lighter or darker cell, checkerboard-style, shows the subdivisions without gaps
            let k = if (i + j) % 2 == 0 { 214 } else { 196 };
            let start = m.pos.len();
            flat(m, &[at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)]);
            m.col.resize(start, [204, 204, 208]);
            m.col.extend(std::iter::repeat_n([k, k, k + 4], m.pos.len() - start));
        }
    }
}

/// a smooth side band between two rings (cylinder, cone)
fn smooth_side(m: &mut Model, b: &[[f32; 3]], t: &[[f32; 3]]) {
    let k = b.len();
    let base = m.pos.len() as u32;
    for i in 0..k {
        let rn = norm([b[i][0], 0.4 * (1.0 - (t[i][0].abs() + t[i][2].abs()).min(1.0)), b[i][2]]);
        m.pos.push(b[i]);
        m.nrm.push(rn);
        m.pos.push(t[i]);
        m.nrm.push(rn);
    }
    for i in 0..k as u32 {
        let j = (i + 1) % k as u32;
        let (b0, t0, b1, t1) = (base + i * 2, base + i * 2 + 1, base + j * 2, base + j * 2 + 1);
        m.tris.push([b0, b1, t1]);
        m.tris.push([b0, t1, t0]);
    }
}

// ------------------------------------------------------------------ rendering

pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub wire: bool,
    pub dark: bool,
}

/// Renders the model into a `w × h` premultiplied image with a transparent background.
/// `ss` = supersampling factor (2 for still frames: smooth edges).
pub fn render(m: &Model, w: usize, h: usize, ss: usize, v: &View) -> ColorImage {
    let (rw, rh) = (w * ss, h * ss);
    let (cy, sy, cp, sp) = (v.yaw.cos(), v.yaw.sin(), v.pitch.cos(), v.pitch.sin());
    let dist = 3.0 / v.zoom;
    let scale = (rh as f32).min(rw as f32 * 0.8) * 0.62;
    let (cx, cyy) = (rw as f32 / 2.0, rh as f32 / 2.0 - rh as f32 * 0.04);
    let rot = |p: [f32; 3]| {
        let x1 = p[0] * cy + p[2] * sy;
        let z1 = -p[0] * sy + p[2] * cy;
        [x1, p[1] * cp - z1 * sp, p[1] * sp + z1 * cp]
    };
    // key light from upper left-front, fill from the right, rim from behind
    let key = norm([-0.45, -0.7, 0.9]);
    let fill = norm([0.8, -0.1, 0.4]);
    // per-vertex: screen x, y, 1/w, and lighting
    struct Sv {
        x: f32,
        y: f32,
        iw: f32,
        lit: f32,
        spec: f32,
    }
    let sv: Vec<Sv> = m
        .pos
        .iter()
        .zip(&m.nrm)
        .map(|(p, n)| {
            let q = rot(*p);
            let iw = 1.0 / (dist - q[2]).max(0.05);
            let s = dist * iw * scale;
            let mut nn = rot(*n);
            let view = norm([-q[0], -q[1], dist - q[2]]);
            // two-sided: light the side that faces the camera
            if nn[0] * view[0] + nn[1] * view[1] + nn[2] * view[2] < 0.0 {
                nn = [-nn[0], -nn[1], -nn[2]];
            }
            let d = |l: [f32; 3]| (nn[0] * l[0] + nn[1] * l[1] + nn[2] * l[2]).max(0.0);
            let ndv = (nn[0] * view[0] + nn[1] * view[1] + nn[2] * view[2]).clamp(0.0, 1.0);
            let rim = (1.0 - ndv).powi(3) * 0.35;
            let hv = norm([key[0] + view[0], key[1] + view[1], key[2] + view[2]]);
            let spec = d(hv).powf(40.0) * 0.28;
            Sv { x: cx + q[0] * s, y: cyy + q[1] * s, iw, lit: 0.24 + 0.68 * d(key) + 0.2 * d(fill) + rim, spec }
        })
        .collect();

    let mut out = vec![Color32::TRANSPARENT; rw * rh];
    let threads = std::thread::available_parallelism().map(|n| n.get().clamp(1, 8)).unwrap_or(4);
    let rows = rh.div_ceil(threads).max(1);
    // per-triangle row span, so each band only visits its own triangles
    let spans: Vec<(i32, i32)> = m
        .tris
        .iter()
        .map(|t| {
            let ys = [sv[t[0] as usize].y, sv[t[1] as usize].y, sv[t[2] as usize].y];
            (ys[0].min(ys[1]).min(ys[2]).floor() as i32, ys[0].max(ys[1]).max(ys[2]).ceil() as i32)
        })
        .collect();
    std::thread::scope(|s| {
        for (bi, band) in out.chunks_mut(rows * rw).enumerate() {
            let sv = &sv;
            let spans = &spans;
            s.spawn(move || {
                let y0 = bi * rows;
                let bh = band.len() / rw;
                let mut z = vec![0.0f32; band.len()];
                for (ti, t) in m.tris.iter().enumerate() {
                    let (sy0, sy1) = spans[ti];
                    if sy1 < y0 as i32 || sy0 > (y0 + bh) as i32 {
                        continue;
                    }
                    let (a, b, c) = (&sv[t[0] as usize], &sv[t[1] as usize], &sv[t[2] as usize]);
                    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                    if area.abs() < 1e-6 {
                        continue;
                    }
                    let minx = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
                    let maxx = (a.x.max(b.x).max(c.x).ceil() as usize).min(rw);
                    let miny = (sy0.max(y0 as i32) as usize).max(y0);
                    let maxy = (sy1.max(0) as usize).min(y0 + bh);
                    if minx >= maxx || miny >= maxy {
                        continue;
                    }
                    let tex = m.texs.get(m.tri_tex[ti] as usize);
                    let (ca, cb, cc) = (m.col[t[0] as usize], m.col[t[1] as usize], m.col[t[2] as usize]);
                    let (ua, ub, uc) = (m.uv[t[0] as usize], m.uv[t[1] as usize], m.uv[t[2] as usize]);
                    let inv = 1.0 / area;
                    for py in miny..maxy {
                        let fy = py as f32 + 0.5;
                        for px in minx..maxx {
                            let fx = px as f32 + 0.5;
                            let w0 = ((b.x - fx) * (c.y - fy) - (b.y - fy) * (c.x - fx)) * inv;
                            let w1 = ((c.x - fx) * (a.y - fy) - (c.y - fy) * (a.x - fx)) * inv;
                            let w2 = 1.0 - w0 - w1;
                            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                                continue;
                            }
                            let iw = w0 * a.iw + w1 * b.iw + w2 * c.iw;
                            let zi = (py - y0) * rw + px;
                            if iw <= z[zi] {
                                continue;
                            }
                            z[zi] = iw;
                            let lit = w0 * a.lit + w1 * b.lit + w2 * c.lit;
                            let spec = (w0 * a.spec + w1 * b.spec + w2 * c.spec) * 255.0;
                            let base = if let Some(tx) = tex {
                                // perspective-correct uv
                                let (p0, p1, p2) = (w0 * a.iw / iw, w1 * b.iw / iw, w2 * c.iw / iw);
                                let u = (p0 * ua[0] + p1 * ub[0] + p2 * uc[0]).rem_euclid(1.0);
                                let vv = (p0 * ua[1] + p1 * ub[1] + p2 * uc[1]).rem_euclid(1.0);
                                let tp = tx.px[((vv * tx.h as f32) as usize).min(tx.h - 1) * tx.w + ((u * tx.w as f32) as usize).min(tx.w - 1)];
                                let k = |j: usize| tp[j] as f32 * (w0 * ca[j] as f32 + w1 * cb[j] as f32 + w2 * cc[j] as f32) / 255.0;
                                [k(0), k(1), k(2)]
                            } else {
                                let k = |j: usize| w0 * ca[j] as f32 + w1 * cb[j] as f32 + w2 * cc[j] as f32;
                                [k(0), k(1), k(2)]
                            };
                            let mut px_col = [0u8; 3];
                            for j in 0..3 {
                                px_col[j] = (base[j] * lit + spec).min(255.0) as u8;
                            }
                            if v.wire {
                                // distance to the nearest edge in pixels → thin dark lines
                                let e = (w0 * area.abs() / ((b.x - c.x).hypot(b.y - c.y))).min(w1 * area.abs() / ((c.x - a.x).hypot(c.y - a.y))).min(w2 * area.abs() / ((a.x - b.x).hypot(a.y - b.y)));
                                if e < 0.9 * ss as f32 {
                                    let line = if v.dark { [40u8, 42, 48] } else { [70, 72, 78] };
                                    px_col = line;
                                }
                            }
                            band[zi] = Color32::from_rgb(px_col[0], px_col[1], px_col[2]);
                        }
                    }
                }
            });
        }
    });
    if ss == 1 {
        return ColorImage::new([w, h], out);
    }
    // box-filter down: smooth edges against the transparent background (premultiplied)
    let mut img = Vec::with_capacity(w * h);
    let n = (ss * ss) as u32;
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for dy in 0..ss {
                for dx in 0..ss {
                    let c = out[(y * ss + dy) * rw + x * ss + dx];
                    r += c.r() as u32;
                    g += c.g() as u32;
                    b += c.b() as u32;
                    a += c.a() as u32;
                }
            }
            img.push(Color32::from_rgba_premultiplied((r / n) as u8, (g / n) as u8, (b / n) as u8, (a / n) as u8));
        }
    }
    ColorImage::new([w, h], img)
}

// ------------------------------------------------------------------ file dialog

/// Windows "Open" dialog for 3D files, run on its own thread so the window keeps painting.
pub fn pick_file(done: impl FnOnce(Option<std::path::PathBuf>) + Send + 'static) {
    let _ = std::thread::Builder::new().name("open-3d".into()).spawn(move || done(open_dialog()));
}

#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: isize,
    instance: isize,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_ext: u16,
    def_ext: *const u16,
    cust_data: isize,
    hook: isize,
    template: *const u16,
    reserved_p: isize,
    reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
}

fn open_dialog() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let wide = |s: &str| -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() };
    let filter: Vec<u16> = "3D (*.glb;*.gltf;*.obj;*.stl)\0*.glb;*.gltf;*.obj;*.stl\0\0".encode_utf16().collect();
    let title = wide(crate::i18n::tr("Open a 3D model", "3Dモデルを開く", "Abrir modelo 3D"));
    let mut buf = vec![0u16; 4096];
    let mut ofn: OpenFileName = unsafe { std::mem::zeroed() };
    ofn.size = std::mem::size_of::<OpenFileName>() as u32;
    ofn.filter = filter.as_ptr();
    ofn.filter_index = 1;
    ofn.file = buf.as_mut_ptr();
    ofn.max_file = buf.len() as u32;
    ofn.title = title.as_ptr();
    ofn.flags = 0x0000_1000 | 0x0000_0800 | 0x0008_0000 | 0x0000_0008; // FILEMUSTEXIST | PATHMUSTEXIST | EXPLORER | NOCHANGEDIR
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    Some(std::ffi::OsString::from_wide(&buf[..n]).into())
}
