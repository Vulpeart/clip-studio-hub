//! 3D preview: an artwork or material shown as a physical card you can turn.
//! Drawn with plain egui meshes (a subdivided, perspective-projected quad with lighting),
//! so it runs on the same software renderer as the rest of the app: no GPU, no extra crate.

use crate::data::Thumb;
use crate::i18n::*;
use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{epaint::WHITE_UV, Align2, Color32, CursorIcon, Mesh, Pos2, Rect, Sense, Shape, Vec2};

pub struct Preview3d {
    pub title: String,
    pub sub: String,
    pub key: String,
    pub thumb: Thumb,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    vyaw: f32,
    vpitch: f32,
    last_touch: f64,
    pub spin: bool,
    /// a real mesh (file or rebuilt primitive); None shows the image as a card
    pub model: Option<std::sync::Arc<crate::model3d::Model>>,
    pub wire: bool,
    /// shown at the top of the stage (e.g. why only the thumbnail is available)
    pub note: Option<&'static str>,
    img: Option<egui::TextureHandle>,
    img_key: (i32, i32, i32, bool, bool, u32, u32, usize),
}

impl Preview3d {
    pub fn new(title: impl Into<String>, sub: impl Into<String>, key: impl Into<String>, thumb: Thumb, now: f64) -> Self {
        Self { title: title.into(), sub: sub.into(), key: key.into(), thumb, yaw: -0.55, pitch: -0.16, zoom: 1.0, vyaw: 0.9, vpitch: 0.0, last_touch: now - 10.0, spin: true, model: None, wire: false, note: None, img: None, img_key: (0, 0, 0, false, false, 0, 0, 0) }
    }

    /// forces the next frame to re-render the model
    pub fn invalidate(&mut self) {
        self.img_key.5 = 0;
    }

    pub fn with_model(mut self, m: crate::model3d::Model) -> Self {
        self.model = Some(std::sync::Arc::new(m));
        self.pitch = -0.28;
        self
    }

    pub fn reset(&mut self, now: f64) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.zoom = 1.0;
        self.vyaw = 0.0;
        self.vpitch = 0.0;
        self.last_touch = now;
    }
}

#[derive(Clone, Copy)]
struct V3 {
    x: f32,
    y: f32,
    z: f32,
}

fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    fn norm(self) -> V3 {
        let l = self.dot(self).sqrt().max(1e-6);
        v3(self.x / l, self.y / l, self.z / l)
    }
}

/// Card space → view space (yaw about Y, then pitch about X). The camera looks down -Z from +Z.
struct Cam {
    cy: f32,
    sy: f32,
    cp: f32,
    sp: f32,
    dist: f32,
    scale: f32,
    center: Pos2,
}

impl Cam {
    fn rot(&self, p: V3) -> V3 {
        let x1 = p.x * self.cy + p.z * self.sy;
        let z1 = -p.x * self.sy + p.z * self.cy;
        let y2 = p.y * self.cp - z1 * self.sp;
        let z2 = p.y * self.sp + z1 * self.cp;
        v3(x1, y2, z2)
    }
    fn proj(&self, v: V3) -> Pos2 {
        let s = self.dist / (self.dist - v.z).max(0.05);
        Pos2::new(self.center.x + v.x * s * self.scale, self.center.y + v.y * s * self.scale)
    }
    fn eye(&self) -> V3 {
        v3(0.0, 0.0, self.dist)
    }
}

/// Draws the preview into `rect` and handles its input. Returns true while it is animating.
pub fn show(ui: &mut egui::Ui, rect: Rect, st: &mut Preview3d, tex: Option<(egui::TextureId, Vec2)>, now: f64) -> bool {
    let dt = ui.ctx().input(|i| i.stable_dt).min(0.05);
    let resp = ui.interact(rect, ui.id().with("p3d"), Sense::click_and_drag());
    let reduce = ui.style().animation_time == 0.0;

    // ---- input: drag to turn (with inertia), wheel to zoom, double-click to reset
    if resp.dragged() {
        let d = resp.drag_delta();
        st.yaw += d.x * 0.0085;
        st.pitch = (st.pitch - d.y * 0.0085).clamp(-1.25, 1.25);
        st.vyaw = d.x * 0.0085 / dt.max(1e-3);
        st.vpitch = -d.y * 0.0085 / dt.max(1e-3);
        st.last_touch = now;
    } else {
        let k = (-dt * 3.2).exp();
        st.yaw += st.vyaw * dt;
        st.pitch = (st.pitch + st.vpitch * dt).clamp(-1.25, 1.25);
        let idle = now - st.last_touch > 2.5;
        if st.spin && idle && !reduce {
            // settle into a slow turntable
            st.vyaw += (0.38 - st.vyaw) * (1.0 - k);
            st.pitch += (-0.12 - st.pitch) * (1.0 - (-dt * 1.4).exp());
            st.vpitch *= k;
        } else {
            st.vyaw *= k;
            st.vpitch *= k;
        }
    }
    if resp.double_clicked() {
        st.reset(now);
    }
    if resp.hovered() {
        let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            st.zoom = (st.zoom * (1.0 + scroll * 0.0015)).clamp(0.55, 2.4);
            st.last_touch = now;
        }
        ui.ctx().set_cursor_icon(if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
    }
    let moving = st.vyaw.abs() > 0.002 || st.vpitch.abs() > 0.002 || resp.dragged();

    let p = ui.painter_at(rect);
    // ---- stage: soft spotlight and a receding floor grid
    let c = rect.center();
    radial(&p, Pos2::new(c.x, c.y - rect.height() * 0.08), rect.width() * 0.62, rect.height() * 0.58, alpha(TEXT_HI(), if is_dark() { 0.07 } else { 0.5 }));
    let floor_y = c.y + rect.height() * 0.36;
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let y = floor_y + (t * t) * rect.height() * 0.12;
        p.line_segment([Pos2::new(rect.left() + 30.0, y), Pos2::new(rect.right() - 30.0, y)], egui::Stroke::new(1.0, alpha(LINE(), 0.35 + 0.4 * t)));
    }
    for i in -8..=8 {
        let x = c.x + i as f32 * rect.width() * 0.06;
        let xb = c.x + i as f32 * rect.width() * 0.12;
        p.line_segment([Pos2::new(x, floor_y), Pos2::new(xb, floor_y + rect.height() * 0.12)], egui::Stroke::new(1.0, alpha(LINE(), 0.45)));
    }

    if let Some(model) = st.model.clone() {
        draw_model(ui, &p, rect, st, &model, moving, floor_y);
        hud(&p, rect, st);
        return moving || (st.spin && !reduce);
    }

    // ---- card geometry
    let (tex_id, size) = match tex {
        Some((t, s)) => (Some(t), s),
        None => (None, Vec2::new(4.0, 3.0)),
    };
    let aspect = (size.y / size.x.max(1.0)).clamp(0.4, 2.2);
    let (hw, hh) = if aspect > 1.0 { (0.5 / aspect, 0.5) } else { (0.5, 0.5 * aspect) };
    let th = 0.018;
    let cam = Cam {
        cy: st.yaw.cos(),
        sy: st.yaw.sin(),
        cp: st.pitch.cos(),
        sp: st.pitch.sin(),
        dist: 3.0 / st.zoom,
        scale: rect.height().min(rect.width() * 0.8) * 0.62,
        center: Pos2::new(c.x, c.y - rect.height() * 0.04),
    };
    let light = v3(-0.45, -0.7, 1.0).norm();

    // floor shadow: stretches as the card turns
    let spread = (cam.cy.abs() * hw * 2.0).max(0.25);
    let sh_c = Pos2::new(c.x, floor_y + 6.0);
    soft_ellipse(&p, sh_c, Vec2::new(spread * cam.scale * 0.62 * st.zoom.sqrt(), 16.0 + 10.0 * st.zoom), shade(0.55));

    // faces: back, four edges, front; only those facing the camera are drawn (convex box)
    let corners = |z: f32| [v3(-hw, -hh, z), v3(hw, -hh, z), v3(hw, hh, z), v3(-hw, hh, z)];
    let front = corners(th / 2.0);
    let back = corners(-th / 2.0);
    let faces: [([V3; 4], V3); 4] = [
        ([front[0], front[1], back[1], back[0]], v3(0.0, -1.0, 0.0)),
        ([front[1], front[2], back[2], back[1]], v3(1.0, 0.0, 0.0)),
        ([front[2], front[3], back[3], back[2]], v3(0.0, 1.0, 0.0)),
        ([front[3], front[0], back[0], back[3]], v3(-1.0, 0.0, 0.0)),
    ];
    let visible = |n: V3, on: V3| cam.rot(n).dot(cam.eye().sub(cam.rot(on))) > 0.0;
    let edge_col = |n: V3| {
        let l = cam.rot(n).dot(light).max(0.0);
        lerp(if is_dark() { Color32::from_rgb(52, 53, 58) } else { Color32::from_rgb(196, 197, 202) }, Color32::from_rgb(236, 236, 240), l * 0.6)
    };
    for (q, n) in faces.iter() {
        if visible(*n, q[0]) {
            quad(&p, &cam, q, edge_col(*n));
        }
    }
    let n_front = v3(0.0, 0.0, 1.0);
    if visible(n_front, front[0]) {
        // lit, subdivided front so perspective holds across the image
        let n_rot = cam.rot(n_front);
        let lam = 0.72 + 0.28 * n_rot.dot(light).max(0.0);
        let g = 18usize;
        let mut mesh = tex_id.map(Mesh::with_texture).unwrap_or_default();
        let mut sheen = Mesh::default();
        for j in 0..=g {
            for i in 0..=g {
                let (u, v) = (i as f32 / g as f32, j as f32 / g as f32);
                let pt = cam.rot(v3(-hw + u * 2.0 * hw, -hh + v * 2.0 * hh, th / 2.0));
                let sp = cam.proj(pt);
                let k = (lam * 255.0) as u8;
                if tex_id.is_some() {
                    mesh.colored_vertex(sp, Color32::from_rgb(k, k, k));
                    mesh.vertices.last_mut().unwrap().uv = Pos2::new(u, v);
                } else {
                    mesh.colored_vertex(sp, lerp(SURF2(), SURF1(), v));
                }
                // specular: reflect the light about the normal, compare with the view direction
                let view = cam.eye().sub(pt).norm();
                let ndl = n_rot.dot(light);
                let r = v3(2.0 * ndl * n_rot.x - light.x, 2.0 * ndl * n_rot.y - light.y, 2.0 * ndl * n_rot.z - light.z);
                let s = r.dot(view).max(0.0).powf(26.0) * 0.42;
                sheen.vertices.push(egui::epaint::Vertex { pos: sp, uv: WHITE_UV, color: Color32::from_white_alpha((s * 255.0) as u8) });
            }
        }
        for j in 0..g {
            for i in 0..g {
                let a = (j * (g + 1) + i) as u32;
                let b = a + 1;
                let c2 = a + (g + 1) as u32;
                let d = c2 + 1;
                mesh.add_triangle(a, b, d);
                mesh.add_triangle(a, d, c2);
                sheen.add_triangle(a, b, d);
                sheen.add_triangle(a, d, c2);
            }
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::mesh(sheen));
        if tex_id.is_none() {
            let ctr = cam.proj(cam.rot(v3(0.0, 0.0, th / 2.0)));
            icons::draw(&p, ctr, 34.0, Icon::Image, TEXT_LOW());
        }
    } else {
        // the back: plain board with the Hub mark
        quad(&p, &cam, &[back[1], back[0], back[3], back[2]], edge_col(v3(0.0, 0.0, -1.0)));
        let ctr = cam.proj(cam.rot(v3(0.0, 0.0, -th / 2.0)));
        p.text(ctr, Align2::CENTER_CENTER, "Clip Studio Hub", semibold(14.0), alpha(TEXT_LOW(), 0.8));
    }

    hud(&p, rect, st);
    moving || (st.spin && !reduce)
}

/// Renders the mesh on the CPU (depth-buffered) into a texture sized to the stage.
fn draw_model(ui: &egui::Ui, p: &egui::Painter, rect: Rect, st: &mut Preview3d, model: &crate::model3d::Model, moving: bool, floor_y: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = ((rect.width() * ppp) as usize, (rect.height() * ppp) as usize);
    if w < 8 || h < 8 {
        return;
    }
    // soft contact shadow under the model
    soft_ellipse(p, Pos2::new(rect.center().x, floor_y + 6.0), Vec2::new(rect.height() * 0.28 * st.zoom.sqrt(), 16.0 + 10.0 * st.zoom), shade(0.55));
    // still frames get 2× supersampling; while turning, 1× keeps it fluid
    let ss = if moving || (st.spin && ui.style().animation_time > 0.0) { 1 } else { 2 };
    let q = |x: f32| (x * 2000.0) as i32;
    let key = (q(st.yaw), q(st.pitch), q(st.zoom), st.wire, is_dark(), w as u32, h as u32, ss);
    if st.img.is_none() || st.img_key != key {
        let img = crate::model3d::render(model, w, h, ss, &crate::model3d::View { yaw: st.yaw, pitch: st.pitch, zoom: st.zoom, wire: st.wire, dark: is_dark() });
        match &mut st.img {
            Some(t) => t.set(img, egui::TextureOptions::NEAREST),
            None => st.img = Some(ui.ctx().load_texture("p3d-model", img, egui::TextureOptions::NEAREST)),
        }
        st.img_key = key;
    }
    if let Some(t) = &st.img {
        p.image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    p.text(
        Pos2::new(rect.left() + 18.0, rect.top() + 16.0),
        Align2::LEFT_TOP,
        format!("{} · {} {} · {} {}", model.format, fmt_count(model.vertices()), tr("vertices", "頂点", "vértices"), fmt_count(model.triangles()), tr("triangles", "三角形", "triângulos")),
        regular(11.5),
        TEXT_LOW(),
    );
}

fn fmt_count(n: usize) -> String {
    crate::widgets::fmt_int(n)
}

fn hud(p: &egui::Painter, rect: Rect, st: &Preview3d) {
    if let Some(n) = st.note {
        p.text(Pos2::new(rect.left() + 18.0, rect.top() + 16.0), Align2::LEFT_TOP, n, regular(11.5), TEXT_LOW());
    }
    // ---- HUD: angle readout, bottom-left
    let deg = |r: f32| {
        let d = r.to_degrees().rem_euclid(360.0);
        if d > 180.0 { d - 360.0 } else { d }
    };
    p.text(
        Pos2::new(rect.left() + 18.0, rect.bottom() - 16.0),
        Align2::LEFT_BOTTOM,
        format!("{:+.0}° · {:+.0}° · {:.0}%", deg(st.yaw), deg(-st.pitch), st.zoom * 100.0),
        regular(11.5),
        TEXT_LOW(),
    );
    p.text(Pos2::new(rect.right() - 18.0, rect.bottom() - 16.0), Align2::RIGHT_BOTTOM, tr("Drag to turn · scroll to zoom · double-click to reset", "ドラッグで回転 · スクロールでズーム · ダブルクリックでリセット", "Arraste para girar · role para zoom · duplo clique para voltar"), regular(11.5), TEXT_LOW());
}

fn quad(p: &egui::Painter, cam: &Cam, q: &[V3; 4], col: Color32) {
    let mut m = Mesh::default();
    for v in q {
        m.colored_vertex(cam.proj(cam.rot(*v)), col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Filled ellipse fading from `col` at the center to transparent at the rim.
fn soft_ellipse(p: &egui::Painter, c: Pos2, r: Vec2, col: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(c, col);
    let n = 48;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(Pos2::new(c.x + a.cos() * r.x, c.y + a.sin() * r.y), Color32::TRANSPARENT);
        if i > 0 {
            m.add_triangle(0, i as u32, i as u32 + 1);
        }
    }
    p.add(Shape::mesh(m));
}

/// Soft radial glow (two rings so the falloff is smooth).
fn radial(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, col: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(c, col);
    let n = 64u32;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(Pos2::new(c.x + a.cos() * rx * 0.5, c.y + a.sin() * ry * 0.5), alpha(col, 0.45));
        m.colored_vertex(Pos2::new(c.x + a.cos() * rx, c.y + a.sin() * ry), Color32::TRANSPARENT);
    }
    for i in 0..n {
        let (a1, b1) = (1 + 2 * i, 2 + 2 * i);
        let (a2, b2) = (1 + 2 * ((i + 1) % n), 2 + 2 * ((i + 1) % n));
        m.add_triangle(0, a1, a2);
        m.add_triangle(a1, b1, b2);
        m.add_triangle(a1, b2, a2);
    }
    p.add(Shape::mesh(m));
}
