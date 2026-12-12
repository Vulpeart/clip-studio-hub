//! Small design-system components, all custom-painted with hover/press motion.

use crate::icons::{self, Icon};
use crate::theme::*;
use egui::{text::LayoutJob, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

pub fn text_w(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x
}

pub fn button(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Btn) -> Response {
    button_h(ui, icon, text, kind, 36.0)
}

pub fn button_h(ui: &mut Ui, icon: Option<Icon>, text: &str, kind: Btn, h: f32) -> Response {
    let font = semibold(13.5);
    let tw = if text.is_empty() { 0.0 } else { text_w(ui, text, font.clone()) };
    let iw = if icon.is_some() { if text.is_empty() { 16.0 } else { 24.0 } } else { 0.0 };
    let pad = if text.is_empty() { 10.0 } else { 16.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(tw + iw + pad * 2.0, h), Sense::click());
    paint_button(ui, rect, &resp, icon, text, kind);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn paint_button(ui: &Ui, rect: Rect, resp: &Response, icon: Option<Icon>, text: &str, kind: Btn) {
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let r = if down { rect.shrink(1.0) } else { rect };
    let p = ui.painter();
    let (fill, stroke, txt) = match kind {
        Btn::Primary => (lerp(BLUE(), Color32::from_rgb(0x4D, 0x90, 0xFF), hov), Stroke::NONE, Color32::WHITE),
        Btn::Secondary => (lerp(SURF2(), SURF3(), hov), Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.5), hov)), TEXT_HI()),
        Btn::Ghost => (alpha(SURF3(), hov), Stroke::NONE, lerp(TEXT_MID(), TEXT_HI(), hov)),
        Btn::Danger => (alpha(SURF3(), 0.4 + hov * 0.6), Stroke::new(1.0, LINE()), lerp(TEXT_MID(), TEXT_HI(), hov)),
    };
    if kind == Btn::Primary {
        let glow = egui::Shadow { offset: [0, 4], blur: 20, spread: 0, color: alpha(BLUE(), 0.15 + 0.25 * hov) };
        p.add(glow.as_shape(r, R_BTN));
    }
    p.rect(r, R_BTN, fill, stroke, StrokeKind::Inside);
    let mut x = r.left() + if text.is_empty() { r.width() / 2.0 } else { 16.0 };
    if let Some(ic) = icon {
        let cx = if text.is_empty() { x } else { x + 8.0 };
        icons::draw(p, Pos2::new(cx, r.center().y), 16.0, ic, txt);
        x += 24.0;
    }
    if !text.is_empty() {
        p.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, text, semibold(13.5), txt);
    }
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect_filled(rect, R_BTN, alpha(SURF3(), hov));
    icons::draw(p, rect.center(), size * 0.5, icon, lerp(TEXT_MID(), TEXT_HI(), hov));
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Segmented control with a sliding thumb.
pub fn segmented(ui: &mut Ui, id: &str, items: &[(Icon, &str, usize)], selected: &mut usize, h: f32) -> bool {
    let font = semibold(13.5);
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, t, n)| text_w(ui, t, font.clone()) + 52.0 + if *n > 0 { text_w(ui, &n.to_string(), regular(12.0)) + 14.0 } else { 0.0 })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total, h), Sense::hover());
    let p = ui.painter().clone();
    p.rect(rect, 10, BG1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    let mut x = rect.left() + 4.0;
    let mut rects = vec![];
    for w in &widths {
        rects.push(Rect::from_min_size(Pos2::new(x, rect.top() + 4.0), egui::vec2(*w, h - 8.0)));
        x += w;
    }
    let target = rects[*selected];
    let ax = ui.ctx().animate_value_with_time(Id::new(id).with("x"), target.left(), 0.22);
    let aw = ui.ctx().animate_value_with_time(Id::new(id).with("w"), target.width(), 0.22);
    let thumb = Rect::from_min_size(Pos2::new(ax, target.top()), egui::vec2(aw, target.height()));
    p.add(egui::Shadow { offset: [0, 2], blur: 10, spread: 0, color: shade(0.5) }.as_shape(thumb, 8));
    p.rect_filled(thumb, 8, ACCENT());
    let mut changed = false;
    for (i, ((ic, t, n), r)) in items.iter().zip(rects.iter()).enumerate() {
        let resp = ui.interact(*r, Id::new(id).with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        let on = (r.center().x - thumb.center().x).abs() < r.width() * 0.5;
        let col = if on { BG0() } else if resp.hovered() { TEXT_HI() } else { TEXT_MID() };
        icons::draw(&p, Pos2::new(r.left() + 22.0, r.center().y), 16.0, *ic, col);
        p.text(Pos2::new(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, *t, font.clone(), col);
        if *n > 0 {
            let tx = r.right() - 10.0;
            p.text(Pos2::new(tx, r.center().y), Align2::RIGHT_CENTER, n.to_string(), regular(12.0), if on { alpha(BG0(), 0.7) } else { TEXT_LOW() });
        }
    }
    changed
}

/// Sidebar-style list row with icon, label and count.
pub fn list_row(ui: &mut Ui, icon: Icon, label: &str, count: Option<usize>, selected: bool, tint: Color32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 36.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.18);
    let p = ui.painter();
    p.rect_filled(rect, 8, lerp(alpha(SURF2(), hov), alpha(ACCENT(), 0.16), sel));
    if sel > 0.01 {
        let bar = Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 8.0 * sel), egui::vec2(3.0, 16.0 * sel));
        p.rect_filled(bar, 2, ACCENT());
    }
    let col = lerp(TEXT_MID(), TEXT_HI(), hov.max(sel));
    icons::draw(p, Pos2::new(rect.left() + 20.0, rect.center().y), 16.0, icon, if selected { tint } else { col });
    text_trunc(p, Pos2::new(rect.left() + 38.0, rect.center().y - 9.0), label, regular(13.5), col, rect.width() - 80.0);
    if let Some(n) = count {
        p.text(Pos2::new(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, fmt_int(n), regular(12.0), TEXT_LOW());
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let w = text_w(ui, text, regular(12.5)) + 22.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let p = ui.painter();
    let (fill, stroke, col) = if selected {
        (alpha(ACCENT(), 0.2), Stroke::new(1.0, alpha(ACCENT(), 0.7)), ACCENT_GLOW())
    } else {
        (lerp(SURF1(), SURF2(), hov), Stroke::new(1.0, LINE()), TEXT_MID())
    };
    p.rect(rect, 14, fill, stroke, StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, text, regular(12.5), col);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.18);
    let p = ui.painter();
    p.rect_filled(rect, 11, lerp(SURF3(), ACCENT(), t));
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, ease_out(t));
    p.circle_filled(Pos2::new(x, rect.center().y), 8.0, lerp(Color32::WHITE, BG0(), t));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> Response {
    egui::Frame::NONE
        .fill(SURF1())
        .stroke(Stroke::new(1.0, LINE()))
        .corner_radius(R_CARD)
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .response
}

pub fn heading(ui: &mut Ui, title: &str, sub: Option<&str>) {
    ui.label(egui::RichText::new(title).font(semibold(15.5)).color(TEXT_HI()));
    if let Some(s) = sub {
        ui.add_space(-4.0);
        ui.label(egui::RichText::new(s).font(regular(12.5)).color(TEXT_LOW()));
    }
}

pub fn text_trunc(p: &Painter, pos: Pos2, text: &str, font: egui::FontId, color: Color32, max_w: f32) -> Rect {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap.max_width = max_w.max(10.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos, g.size());
    p.galley(pos, g, color);
    r
}

pub fn text_wrap(p: &Painter, pos: Pos2, text: &str, font: egui::FontId, color: Color32, max_w: f32, rows: usize) -> Rect {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap.max_width = max_w.max(10.0);
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos, g.size());
    p.galley(pos, g, color);
    r
}

pub fn fmt_int(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push_str(crate::i18n::thousands_sep());
        }
        out.push(c);
    }
    out
}

/// Draw a texture into `rect` either covering it (cropping) or contained (letterboxed),
/// with rounded corners.
pub fn image_fit(p: &Painter, rect: Rect, tex: egui::TextureId, size: Vec2, cover: bool, tint: Color32, radius: impl Into<egui::CornerRadius>) {
    let ar = size.x / size.y.max(1.0);
    let rr = rect.width() / rect.height().max(1.0);
    let (r, uv) = if cover {
        let uv = if ar > rr {
            let w = rr / ar;
            Rect::from_min_max(Pos2::new(0.5 - w / 2.0, 0.0), Pos2::new(0.5 + w / 2.0, 1.0))
        } else {
            let h = ar / rr;
            Rect::from_min_max(Pos2::new(0.0, 0.5 - h / 2.0), Pos2::new(1.0, 0.5 + h / 2.0))
        };
        (rect, uv)
    } else {
        let s = if ar > rr { egui::vec2(rect.width(), rect.width() / ar) } else { egui::vec2(rect.height() * ar, rect.height()) };
        (Rect::from_center_size(rect.center(), s), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))
    };
    let shape = egui::epaint::RectShape::filled(r, radius, tint).with_texture(tex, uv);
    p.add(shape);
}

/// Loading shimmer for thumbnails that are still decoding.
pub fn shimmer(ui: &Ui, rect: Rect) {
    let t = ui.input(|i| i.time) as f32;
    let p = ui.painter();
    p.rect_filled(rect, 8, SURF2());
    let x = rect.left() + ((t * 0.9).fract() * 1.6 - 0.3) * rect.width();
    let band = Rect::from_min_max(Pos2::new(x - 30.0, rect.top()), Pos2::new(x + 30.0, rect.bottom())).intersect(rect);
    if band.width() > 0.0 {
        p.rect_filled(band, 0, alpha(TEXT_HI(), 0.04));
    }
    ui.ctx().request_repaint();
}

pub fn badge_dot(p: &Painter, center: Pos2, n: usize) {
    let txt = if n > 9 { "9+".to_string() } else { n.to_string() };
    let r = if n > 9 { 9.0 } else { 8.0 };
    p.circle(center, r, BLUE(), Stroke::new(2.0, BG1()));
    p.text(center, Align2::CENTER_CENTER, txt, semibold(10.5), Color32::WHITE);
}

pub fn kbd(p: &Painter, right_center: Pos2, text: &str) -> Rect {
    let g = p.layout_no_wrap(text.to_string(), regular(11.0), TEXT_LOW());
    let r = Rect::from_min_size(Pos2::new(right_center.x - g.size().x - 12.0, right_center.y - 10.0), egui::vec2(g.size().x + 12.0, 20.0));
    p.rect(r, 5, SURF3(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    p.galley(Pos2::new(r.left() + 6.0, r.center().y - g.size().y / 2.0), g, TEXT_LOW());
    r
}

pub fn progress(p: &Painter, rect: Rect, t: f32, col: Color32) {
    p.rect_filled(rect, rect.height() as u8 / 2, SURF3());
    let mut f = rect;
    f.set_width(rect.width() * t.clamp(0.0, 1.0));
    p.rect_filled(f, rect.height() as u8 / 2, col);
}

pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let id = ui.make_persistent_id(("search", hint));
    // Reserve the background slots first so they paint *under* the text edit.
    let p = ui.painter().clone();
    let glow_idx = p.add(egui::Shape::Noop);
    let bg_idx = p.add(egui::Shape::Noop);
    let resp = ui.add_sized(
        egui::vec2(width, 38.0),
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(TEXT_LOW()))
            .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 36, right: 30, top: 0, bottom: 0 }))
            .font(regular(14.0))
            .text_color(TEXT_HI())
            .vertical_align(egui::Align::Center),
    );
    let rect = resp.rect;
    let f = ui.ctx().animate_bool_with_time(id.with("f"), resp.has_focus(), 0.15);
    p.set(bg_idx, egui::epaint::RectShape::new(rect, 10, lerp(SURF1(), SURF2(), f), Stroke::new(1.0, lerp(LINE(), ACCENT(), f)), StrokeKind::Inside));
    if f > 0.0 {
        p.set(glow_idx, egui::Shadow { offset: [0, 0], blur: 12, spread: 0, color: alpha(ACCENT(), 0.25 * f) }.as_shape(rect, 10));
    }
    icons::draw(&p, Pos2::new(rect.left() + 20.0, rect.center().y), 15.0, Icon::Search, lerp(TEXT_LOW(), ACCENT_GLOW(), f));
    if !text.is_empty() {
        let cr = Rect::from_center_size(Pos2::new(rect.right() - 18.0, rect.center().y), Vec2::splat(20.0));
        let c = ui.interact(cr, id.with("clear"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        icons::draw(&p, cr.center(), 11.0, Icon::Close, if c.hovered() { TEXT_HI() } else { TEXT_LOW() });
        if c.clicked() {
            text.clear();
        }
    }
    resp
}

/// Language picker: a grid of cards, native name over the English name, the current one filled.
/// `filter` narrows the list by either name. Returns the language clicked, if any.
pub fn lang_grid(ui: &mut Ui, current: crate::i18n::Lang, filter: &str) -> Option<crate::i18n::Lang> {
    use crate::i18n::Lang;
    let f = filter.trim().to_lowercase();
    let list: Vec<Lang> = Lang::ALL
        .iter()
        .copied()
        .filter(|l| f.is_empty() || l.native().to_lowercase().contains(&f) || l.english().to_lowercase().contains(&f) || l.code().to_lowercase().starts_with(&f))
        .collect();
    let cols = 4usize;
    let gap = 6.0;
    let w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let h = 44.0;
    let rows = list.len().div_ceil(cols).max(1);
    let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), rows as f32 * (h + gap) - gap), Sense::hover());
    let mut picked = None;
    for (i, l) in list.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(area.left() + (i % cols) as f32 * (w + gap), area.top() + (i / cols) as f32 * (h + gap)),
            egui::vec2(w, h),
        );
        let resp = ui.interact(r, Id::new("lang-card").with(l.code()), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let on = *l == current;
        let p = ui.painter();
        let (fill, stroke, hi, lo) = if on {
            (ACCENT(), Stroke::NONE, BG0(), alpha(BG0(), 0.62))
        } else {
            (lerp(SURF1(), SURF2(), hov), Stroke::new(1.0, LINE()), TEXT_HI(), TEXT_LOW())
        };
        p.rect(r, 9, fill, stroke, StrokeKind::Inside);
        let x = r.left() + 12.0;
        text_trunc(p, Pos2::new(x, r.top() + 6.0), l.native(), semibold(13.0), hi, w - 34.0);
        text_trunc(p, Pos2::new(x, r.top() + 24.0), l.english(), regular(11.0), lo, w - 20.0);
        if on {
            icons::draw(p, Pos2::new(r.right() - 14.0, r.top() + 15.0), 13.0, Icon::Check, BG0());
        }
        if resp.clicked() && !on {
            picked = Some(*l);
        }
    }
    if list.is_empty() {
        ui.painter().text(area.left_center(), Align2::LEFT_CENTER, "—", regular(13.0), TEXT_LOW());
    }
    picked
}
