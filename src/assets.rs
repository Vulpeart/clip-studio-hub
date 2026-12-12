//! CLIP STUDIO ASSETS inside the Hub: the same picks the official site shows (real
//! images, real links), laid out after assets.clip-studio.com but in the Hub's
//! monochrome system. Data comes from `web.rs` (disk cache first, network after).

use crate::data::Thumb;
use crate::i18n::*;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::web::{self, Card, SITE};
use crate::widgets::*;
use crate::{App, Page};
use egui::{Align2, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

const CARD_MIN_W: f32 = 176.0;
const GAP: f32 = 14.0;

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn ago(secs: i64) -> String {
    let s = secs.max(0);
    if s < 60 {
        tr("just now", "たった今", "agora").to_string()
    } else if s < 3600 {
        fill(tr("{} min ago", "{}分前", "há {} min"), &[&(s / 60)])
    } else if s < 86400 {
        fill(tr("{} h ago", "{}時間前", "há {} h"), &[&(s / 3600)])
    } else {
        fill(tr("{} days ago", "{}日前", "há {} dias"), &[&(s / 86400)])
    }
}

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            b' ' => o.push('+'),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

/// UTC timestamp in the format the Assets search expects.
fn iso(t: i64) -> String {
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs / 60 % 60, secs % 60)
}

fn lang_code() -> &'static str {
    lang().web()
}

pub fn search_url(q: &str) -> String {
    format!("{SITE}/{}/search?word={}", lang_code(), enc(q.trim()))
}

fn profile_url(user: &str) -> String {
    format!("{SITE}/{}/search?user={}&order=new", lang_code(), enc(user))
}

/// The quick-search chips of the official site, same targets.
fn quick_links() -> Vec<(Icon, &'static str, String)> {
    let l = lang_code();
    let now = unix_now();
    let period = |base: &str, days: i64| format!("{SITE}/{l}/search?{base}&published_from={}&published_to={}&order=dl", enc(&iso(now - days * 86400)), enc(&iso(now)));
    vec![
        (Icon::Star, tr("Popular new brushes", "人気の新作ブラシ", "Pincéis novos populares"), period("type=brush", 7)),
        (Icon::Download, tr("Top free daily", "今日の無料トップ", "Grátis do dia"), period("pay=free", 1)),
        (Icon::Bolt, tr("New", "新着", "Novos"), format!("{SITE}/{l}/search?order=new")),
        (Icon::Check, tr("Official materials", "公式素材", "Materiais oficiais"), format!("{SITE}/{l}/search?user=ClipStudioOfficial&order=dl")),
        (Icon::Brush, tr("Pens & Brushes", "ペン・ブラシ", "Canetas e pincéis"), format!("{SITE}/{l}/search?type=brush&order=dl")),
        (Icon::Tag, tr("Stamps", "スタンプ", "Carimbos"), format!("{SITE}/{l}/search?tag=stamp&order=dl")),
        (Icon::Image, tr("Backgrounds", "背景", "Fundos"), format!("{SITE}/{l}/search?type=image&tag=Background&order=dl")),
        (Icon::Grid, tr("Patterns", "パターン", "Padrões"), format!("{SITE}/{l}/search?type=image&tag=Pattern&order=dl")),
        (Icon::Pose, tr("Pose", "ポーズ", "Poses"), format!("{SITE}/{l}/search?type=pose&order=dl")),
        (Icon::Cube, "3D", format!("{SITE}/{l}/search?type=other_3dmodel%2C3dhead%2C3dhand&order=dl")),
    ]
}

pub fn columns(w: f32) -> usize {
    (((w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(2)
}

pub fn card_h(cw: f32) -> f32 {
    cw + 100.0
}

impl App {
    /// A remote image (cached on disk) with the shared fade-in / shimmer behaviour.
    pub fn web_img(&mut self, ui: &Ui, url: &str, rect: Rect, cover: bool, radius: impl Into<egui::CornerRadius>) {
        if url.is_empty() {
            ui.painter().rect_filled(rect, radius, SURF2());
            return;
        }
        let key = format!("w:{url}");
        self.thumb_or_shimmer(ui, &key, &Thumb::Web(url.to_string()), rect, cover, Icon::Image, radius.into());
    }

    fn is_saved(&self, id: u64) -> bool {
        self.st.assets_saved.iter().any(|c| c.id == id)
    }

    fn toggle_saved(&mut self, ctx: &egui::Context, card: &Card) {
        if let Some(i) = self.st.assets_saved.iter().position(|c| c.id == card.id) {
            self.st.assets_saved.remove(i);
            self.flash(ctx, tr("Removed from Saved", "保存から外しました", "Removido dos salvos"));
        } else {
            self.st.assets_saved.insert(0, card.clone());
            self.flash(ctx, tr("Saved — kept on this PC, works offline", "保存しました（このPCに保存・オフラインでも表示）", "Salvo — fica neste PC, funciona offline"));
        }
        self.st.save();
    }

    fn card_for(&self, id: u64) -> Option<Card> {
        let feed = self.feed.iter().flat_map(|f| f.sections.iter()).flat_map(|s| s.cards.iter());
        feed.chain(self.st.assets_saved.iter()).find(|c| c.id == id).cloned()
    }

    /// One material card, after the Assets site: stacked sheets for catalogs, type,
    /// title, author, downloads, price, star.
    pub fn asset_card(&mut self, ui: &Ui, r: Rect, c: &Card, salt: &str) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::new(("acard", salt, c.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hv = if self.st.reduce_motion { resp.hovered() as u8 as f32 } else { ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.14) };
        let r = r.translate(egui::vec2(0.0, -3.0 * hv));
        let p = ui.painter().clone();
        if hv > 0.01 {
            p.add(egui::Shadow { offset: [0, 10], blur: 24, spread: 0, color: shade(0.35 * hv) }.as_shape(r, 10));
        }
        p.rect(r, 10, SURF1(), Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.45), hv)), StrokeKind::Inside);
        let side = r.width() - 20.0;
        let tr_ = Rect::from_min_size(r.min + egui::vec2(10.0, 10.0), Vec2::splat(side));
        let stacked = c.kind.to_lowercase().contains("catalog") || c.kind.contains("カタログ") || c.kind.to_lowercase().contains("catálogo");
        let img = if stacked {
            for k in [2.0, 1.0] {
                let s = Rect::from_min_max(tr_.min + egui::vec2(4.0 * k, 4.0 * k), tr_.max);
                p.rect(s, 3, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            }
            Rect::from_min_max(tr_.min, tr_.max - egui::vec2(8.0, 8.0))
        } else {
            tr_
        };
        self.web_img(ui, &c.thumb, img, true, 4);
        if stacked {
            p.rect_stroke(img, 4, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        }
        // open-in-browser affordance on hover
        let mut consumed = false;
        if hv > 0.05 {
            let er = Rect::from_center_size(Pos2::new(img.right() - 18.0, img.top() + 18.0), Vec2::splat(28.0));
            let e = ui.interact(er, Id::new(("acard-ext", salt, c.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Open on clip-studio.com", "サイトで開く", "Abrir no site"));
            p.circle_filled(er.center(), 14.0, alpha(SURF1(), 0.92 * hv));
            icons::draw(&p, er.center(), 13.0, Icon::External, alpha(TEXT_HI(), hv));
            if e.clicked() {
                self.open_url(&ctx, &c.url(lang_code()));
                consumed = true;
            }
        }
        let x = r.left() + 12.0;
        let w = r.width() - 24.0;
        let mut y = tr_.bottom() + 10.0;
        text_trunc(&p, Pos2::new(x, y), &c.kind, regular(11.0), TEXT_LOW(), w);
        y += 16.0;
        text_trunc(&p, Pos2::new(x, y), &c.title, semibold(13.0), TEXT_HI(), w);
        y += 22.0;
        let av = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(18.0));
        self.web_img(ui, &c.avatar, av, true, 9);
        text_trunc(&p, Pos2::new(x + 24.0, y + 1.0), &c.author, regular(12.0), TEXT_MID(), w - 24.0);
        y += 26.0;
        icons::draw(&p, Pos2::new(x + 6.0, y + 7.0), 11.0, Icon::Download, TEXT_LOW());
        p.text(Pos2::new(x + 16.0, y + 7.0), Align2::LEFT_CENTER, fmt_int(c.downloads as usize), regular(11.5), TEXT_LOW());
        let price = c.price.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("  |  ");
        p.text(Pos2::new(x, y + 25.0), Align2::LEFT_CENTER, price, semibold(12.5), BLUE());
        // star: saved locally
        let sr = Rect::from_center_size(Pos2::new(r.right() - 22.0, y + 20.0), Vec2::splat(28.0));
        let s = ui.interact(sr, Id::new(("acard-star", salt, c.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let saved = self.is_saved(c.id);
        icons::draw(&p, sr.center(), 17.0, if saved { Icon::StarFill } else { Icon::Star }, if saved { BLUE() } else if s.hovered() { TEXT_HI() } else { TEXT_LOW() });
        if s.clicked() {
            self.toggle_saved(&ctx, c);
            consumed = true;
        }
        if resp.clicked() && !consumed {
            self.open_detail(&ctx, c.id);
        }
    }

    /// A row of cards (one line, as many as fit) — shimmer placeholders while loading.
    pub fn card_row(&mut self, ui: &mut Ui, cards: &[Card], salt: &str, rows: usize) {
        let w = ui.available_width();
        let cols = columns(w);
        let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
        let n = if cards.is_empty() { cols } else { cards.len().min(cols * rows) };
        let lines = n.div_ceil(cols);
        let (area, _) = ui.allocate_exact_size(egui::vec2(w, lines as f32 * (card_h(cw) + GAP) - GAP + 4.0), Sense::hover());
        for k in 0..n {
            let r = Rect::from_min_size(Pos2::new(area.left() + (k % cols) as f32 * (cw + GAP), area.top() + 4.0 + (k / cols) as f32 * (card_h(cw) + GAP)), egui::vec2(cw, card_h(cw)));
            if !ui.is_rect_visible(r) {
                continue;
            }
            match cards.get(k) {
                Some(c) => self.asset_card(ui, r, c, salt),
                None => {
                    ui.painter().rect(r, 10, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
                    shimmer(ui, Rect::from_min_size(r.min + egui::vec2(10.0, 10.0), Vec2::splat(cw - 20.0)));
                }
            }
        }
    }

    fn section_header(&mut self, ui: &mut Ui, title: &str, more: Option<&str>) -> bool {
        let ctx = ui.ctx().clone();
        let mut clicked = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(semibold(19.0)).color(TEXT_HI()));
            if let Some(m) = more {
                ui.add_space(10.0);
                let g = ui.painter().layout_no_wrap(format!("{m}  ›"), regular(14.5), BLUE());
                let (r, resp) = ui.allocate_exact_size(g.size() + egui::vec2(0.0, 4.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().galley(r.min + egui::vec2(0.0, 3.0), g, BLUE());
                if resp.hovered() {
                    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, alpha(BLUE(), 0.6)));
                }
                clicked = resp.clicked();
            }
        });
        let _ = ctx;
        clicked
    }

    /// Live / cached / offline pill, right-aligned on the current row.
    fn feed_status(&self, ui: &mut Ui) {
        let (txt, dot) = match (&self.feed, self.feed_live, &self.feed_err) {
            (None, _, None) => (tr("Connecting to Clip Studio Assets…", "CLIP STUDIO ASSETSに接続中…", "Conectando ao Clip Studio Assets…").to_string(), TEXT_LOW()),
            (None, _, Some(_)) => (tr("Offline — nothing saved yet", "オフライン — 保存データなし", "Offline — nada salvo ainda").to_string(), TEXT_LOW()),
            (Some(f), true, _) => (fill(tr("Live · updated {}", "ライブ · {}に更新", "Ao vivo · atualizado {}"), &[&ago(unix_now() - f.fetched)]), BLUE()),
            (Some(f), false, Some(_)) => (fill(tr("Offline · showing picks from {}", "オフライン · {}の内容を表示", "Offline · mostrando a seleção de {}"), &[&ago(unix_now() - f.fetched)]), TEXT_LOW()),
            (Some(f), false, None) => (fill(tr("Saved {} · refreshing…", "{}に保存 · 更新中…", "Salvo {} · atualizando…"), &[&ago(unix_now() - f.fetched)]), TEXT_MID()),
        };
        let g = ui.painter().layout_no_wrap(txt, regular(12.5), TEXT_MID());
        let (r, _) = ui.allocate_exact_size(egui::vec2(g.size().x + 34.0, 28.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 14, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.circle_filled(Pos2::new(r.left() + 14.0, r.center().y), 3.5, dot);
        p.galley(Pos2::new(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, TEXT_MID());
    }

    // ================================================================ HOME ROW

    /// "Popular on Clip Studio Assets" — the community row on the home page.
    pub fn home_community(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let cards: Vec<Card> = self.feed.as_ref().and_then(|f| f.sections.first()).map(|s| s.cards.clone()).unwrap_or_default();
        let title = self.feed.as_ref().and_then(|f| f.sections.first()).map(|s| s.title.clone()).unwrap_or_else(|| tr("Today's top materials", "今日の人気素材", "Materiais em alta hoje").into());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("From the community", "コミュニティから", "Da comunidade")).font(semibold(11.0)).color(TEXT_LOW()));
                ui.add_space(-6.0);
                ui.label(egui::RichText::new(&title).font(semibold(19.0)).color(TEXT_HI()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button_h(ui, None, tr("See all on Assets  →", "ASSETSですべて見る →", "Ver tudo no Assets  →"), Btn::Ghost, 32.0).clicked() {
                    self.go(&ctx, Page::Discover);
                }
                ui.add_space(6.0);
                self.feed_status(ui);
            });
        });
        ui.add_space(6.0);
        if cards.is_empty() && self.feed_err.is_some() {
            self.offline_card(ui);
        } else {
            self.card_row(ui, &cards, "home", 1);
        }
    }

    fn offline_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                ui.painter().rect_filled(r, 10, SURF2());
                icons::draw(ui.painter(), r.center(), 18.0, Icon::Cloud, TEXT_MID());
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr("Community picks need the internet once", "コミュニティのおすすめは一度だけ接続が必要です", "As escolhas da comunidade precisam de internet uma vez")).font(semibold(14.0)).color(TEXT_HI()));
                    ui.label(egui::RichText::new(tr("Everything else in the Hub works offline. After the first load, the picks stay saved on this PC.", "Hubのほかの機能はすべてオフラインで動作します。一度読み込めば、このPCに保存されます。", "Todo o resto do Hub funciona offline. Depois da primeira carga, a seleção fica salva neste PC.")).font(regular(12.5)).color(TEXT_LOW()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, Some(Icon::External), tr("Open in browser", "ブラウザで開く", "Abrir no navegador"), Btn::Secondary).clicked() {
                        self.open_url(&ctx, &web("https://assets.clip-studio.com/"));
                    }
                });
            });
        });
    }

    // ================================================================ ASSETS PAGE

    pub fn page_discover(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width();
            // header: brand + search + status
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(210.0, 40.0), Sense::hover());
                let p = ui.painter();
                icons::draw(p, Pos2::new(r.left() + 12.0, r.center().y), 20.0, Icon::Shapes, TEXT_HI());
                p.text(Pos2::new(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, "CLIP STUDIO ASSETS", regular(15.0), TEXT_MID());
                let sw = (w - 210.0 - 300.0).clamp(220.0, 640.0);
                let resp = search_field(ui, &mut self.assets_q, tr("Search by keyword", "キーワードで検索", "Buscar por palavra-chave"), sw);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.assets_q.trim().is_empty() {
                    let q = self.assets_q.clone();
                    self.open_url(&ctx, &search_url(&q));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.feed_status(ui));
            });
            ui.add_space(12.0);

            // quick search chips (wrap on narrow windows)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for (k, (ic, label, url)) in quick_links().into_iter().enumerate() {
                    let tw = text_w(ui, label, regular(13.5));
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(tw + 46.0, 36.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    let hv = ctx.animate_bool_with_time(Id::new(("qchip", k)), resp.hovered(), 0.12);
                    let p = ui.painter();
                    p.rect(r, 18, lerp(SURF1(), SURF2(), hv), Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.5), hv)), StrokeKind::Inside);
                    icons::draw(p, Pos2::new(r.left() + 20.0, r.center().y), 14.0, ic, TEXT_MID());
                    p.text(Pos2::new(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, label, regular(13.5), TEXT_HI());
                    if resp.clicked() {
                        self.open_url(&ctx, &url);
                    }
                }
            });
            ui.add_space(18.0);

            // banner carousel
            let banners = self.feed.as_ref().map(|f| f.banners.clone()).unwrap_or_default();
            self.carousel(ui, &banners);
            ui.add_space(22.0);

            // saved for later (local, offline)
            if !self.st.assets_saved.is_empty() {
                self.section_header(ui, tr("Saved on this PC", "このPCに保存", "Salvos neste PC"), None);
                ui.add_space(4.0);
                let saved = self.st.assets_saved.clone();
                self.card_row(ui, &saved, "saved", 2);
                ui.add_space(22.0);
            }

            // the site's sections, in the site's order
            let sections = self.feed.as_ref().map(|f| f.sections.clone()).unwrap_or_default();
            if sections.is_empty() {
                if self.feed_err.is_some() {
                    self.offline_card(ui);
                } else {
                    for k in 0..2 {
                        self.section_header(ui, if k == 0 { tr("Today's top materials", "今日の人気素材", "Materiais em alta hoje") } else { tr("New", "新着", "Novos") }, None);
                        self.card_row(ui, &[], &format!("ph{k}"), 1);
                        ui.add_space(22.0);
                    }
                }
            }
            for (k, s) in sections.iter().enumerate() {
                if self.section_header(ui, &s.title, Some(tr("View more", "もっと見る", "Ver mais"))) {
                    self.open_url(&ctx, &s.more);
                }
                ui.add_space(4.0);
                self.card_row(ui, &s.cards, &format!("s{k}"), 1);
                ui.add_space(24.0);
            }

            // recommended categories
            let cats = self.feed.as_ref().map(|f| f.categories.clone()).unwrap_or_default();
            if !cats.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(tr("Recommended Materials", "おすすめ素材", "Materiais recomendados")).font(semibold(22.0)).color(TEXT_HI()));
                });
                ui.add_space(12.0);
                let cols = if w < 760.0 { 2 } else { 3 };
                let tw = (w - GAP * (cols - 1) as f32) / cols as f32;
                let th = (tw * 0.56).round();
                let rows = cats.len().div_ceil(cols);
                let (area, _) = ui.allocate_exact_size(egui::vec2(w, rows as f32 * (th + GAP)), Sense::hover());
                for (k, c) in cats.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(area.left() + (k % cols) as f32 * (tw + GAP), area.top() + (k / cols) as f32 * (th + GAP)), egui::vec2(tw, th));
                    let resp = ui.interact(r, Id::new(("cat", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.14);
                    let r = r.translate(egui::vec2(0.0, -3.0 * hv));
                    if hv > 0.01 {
                        ui.painter().add(egui::Shadow { offset: [0, 10], blur: 24, spread: 0, color: shade(0.35 * hv) }.as_shape(r, 10));
                    }
                    self.web_img(ui, &c.img, r, true, 10);
                    let band = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 46.0), r.max);
                    let p = ui.painter();
                    p.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 }, alpha(SURF1(), 0.9));
                    p.text(band.center() - egui::vec2(8.0, 0.0), Align2::CENTER_CENTER, &c.title, regular(15.5), TEXT_HI());
                    let tw2 = text_w(ui, &c.title, regular(15.5));
                    icons::draw(p, Pos2::new(band.center().x + tw2 / 2.0 + 4.0 + 3.0 * hv, band.center().y), 12.0, Icon::ChevronRight, BLUE());
                    p.rect_stroke(r, 10, Stroke::new(1.0, LINE()), StrokeKind::Inside);
                    if resp.clicked() {
                        self.open_url(&ctx, &c.url);
                    }
                }
                ui.add_space(20.0);
            }

            // learn + help
            self.section_header(ui, tr("Learn and get help", "学ぶ・サポート", "Aprender e ajuda"), None);
            ui.add_space(6.0);
            let links = [
                (Icon::Sparkle, "CLIP STUDIO TIPS", tr("Community tutorials", "コミュニティの講座", "Tutoriais da comunidade"), web("https://tips.clip-studio.com/")),
                (Icon::Play, tr("Official tutorials", "公式講座", "Tutoriais oficiais"), tr("From the basics to advanced features", "基本から上級機能まで", "Do básico às funções avançadas"), web("https://www.clipstudio.net/")),
                (Icon::Bubble, tr("Questions and answers", "質問と回答", "Perguntas e respostas"), tr("Ask the community", "コミュニティに質問", "Pergunte à comunidade"), web("https://ask.clip-studio.com/")),
                (Icon::User, tr("User support", "ユーザーサポート", "Suporte ao usuário"), tr("Guides and contact", "ガイドとお問い合わせ", "Guias e contato"), web("https://support.clip-studio.com/")),
            ];
            let cols = if w < 900.0 { 2 } else { 4 };
            let lw = (w - GAP * (cols - 1) as f32) / cols as f32;
            let rows = links.len().div_ceil(cols);
            let (area, _) = ui.allocate_exact_size(egui::vec2(w, rows as f32 * (76.0 + GAP)), Sense::hover());
            for (k, (ic, title, sub, url)) in links.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(area.left() + (k % cols) as f32 * (lw + GAP), area.top() + (k / cols) as f32 * (76.0 + GAP)), egui::vec2(lw, 76.0));
                let resp = ui.interact(r, Id::new(("learn", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.14);
                let p = ui.painter();
                p.rect(r, R_CARD, lerp(SURF1(), SURF2(), hv), Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.5), hv)), StrokeKind::Inside);
                let ir = Rect::from_center_size(Pos2::new(r.left() + 36.0, r.center().y), Vec2::splat(40.0));
                p.rect_filled(ir, 10, SURF2());
                icons::draw(p, ir.center(), 18.0, *ic, TEXT_HI());
                text_trunc(p, Pos2::new(r.left() + 66.0, r.center().y - 19.0), title, semibold(14.0), TEXT_HI(), lw - 100.0);
                text_trunc(p, Pos2::new(r.left() + 66.0, r.center().y + 3.0), sub, regular(12.5), TEXT_LOW(), lw - 100.0);
                icons::draw(p, Pos2::new(r.right() - 22.0, r.center().y), 13.0, Icon::External, alpha(TEXT_MID(), 0.5 + 0.5 * hv));
                if resp.clicked() {
                    self.open_url(&ctx, url);
                }
            }
            ui.add_space(28.0);
        });
    }

    fn carousel(&mut self, ui: &mut Ui, banners: &[web::Banner]) {
        let ctx = ui.ctx().clone();
        let w = ui.available_width();
        let k = (((w + GAP) / (360.0 + GAP)).floor() as usize).clamp(1, 4);
        let bw = (w - GAP * (k - 1) as f32) / k as f32;
        let bh = (bw / 1.74).round();
        let (area, resp) = ui.allocate_exact_size(egui::vec2(w, bh + 26.0), Sense::hover());
        let strip = Rect::from_min_size(area.min, egui::vec2(w, bh));
        if banners.is_empty() {
            for i in 0..k {
                shimmer(ui, Rect::from_min_size(Pos2::new(strip.left() + i as f32 * (bw + GAP), strip.top()), egui::vec2(bw, bh)));
            }
            return;
        }
        let n = banners.len() as i64;
        let t = ui.input(|i| i.time);
        let still = self.st.reduce_motion || self.auto.is_some();
        let (mut idx, mut at, mut from) = self.banner;
        if !still && !resp.hovered() && t - at > 5.0 {
            from = idx;
            idx += 1;
            at = t;
        }
        let k_anim = if still { 1.0 } else { ease_out(((t - at) / 0.7) as f32) };
        let pos = from as f32 + (idx - from) as f32 * k_anim;
        let base = pos.floor();
        let frac = pos - base;
        let p = ui.painter().with_clip_rect(strip.expand(2.0));
        for i in 0..=(k as i64) {
            let j = (base as i64 + i).rem_euclid(n) as usize;
            let x = strip.left() + (i as f32 - frac) * (bw + GAP);
            let r = Rect::from_min_size(Pos2::new(x, strip.top()), egui::vec2(bw, bh));
            if r.right() < strip.left() || r.left() > strip.right() {
                continue;
            }
            let b = &banners[j];
            let br = ui.interact(r.intersect(strip), Id::new(("banner", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let key = format!("w:{}", b.img);
            match self.thumbs.get(&key, &Thumb::Web(b.img.clone())) {
                Some((tex, size, fade)) => image_fit(&p, r, tex, size, true, alpha(egui::Color32::WHITE, fade), 10),
                None => {
                    p.rect_filled(r, 10, SURF2());
                    ctx.request_repaint_after_secs(if self.thumbs.is_pending(&key) { 0.0 } else { 1.0 });
                }
            }
            p.rect_stroke(r, 10, Stroke::new(1.0, LINE()), StrokeKind::Inside);
            if br.clicked() {
                self.open_url(&ctx, &b.url);
            }
        }
        // arrows on hover
        if resp.hovered() || resp.contains_pointer() {
            for (dir, x) in [(-1i64, strip.left() + 26.0), (1, strip.right() - 26.0)] {
                let ar = Rect::from_center_size(Pos2::new(x, strip.center().y), Vec2::splat(36.0));
                let a = ui.interact(ar, Id::new(("bar", dir)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                ui.painter().circle(ar.center(), 18.0, alpha(SURF1(), 0.94), Stroke::new(1.0, LINE()));
                let c = ar.center();
                let s = 5.0 * dir as f32;
                ui.painter().line(vec![c + egui::vec2(-s * 0.6, -7.0), c + egui::vec2(s * 0.6, 0.0), c + egui::vec2(-s * 0.6, 7.0)], Stroke::new(2.0, TEXT_HI()));
                if a.clicked() {
                    from = idx;
                    idx += dir;
                    at = t;
                }
            }
        }
        self.banner = (idx, at, from);
        // dots
        let active = idx.rem_euclid(n) as usize;
        let dw = n as f32 * 18.0;
        for d in 0..n as usize {
            let c = Pos2::new(area.center().x - dw / 2.0 + 9.0 + d as f32 * 18.0, strip.bottom() + 15.0);
            ui.painter().circle_filled(c, if d == active { 4.0 } else { 3.5 }, if d == active { BLUE() } else { SURF3() });
        }
        if !still {
            ctx.request_repaint_after_secs(if k_anim < 1.0 { 0.0 } else { 0.5 });
        }
    }

    // ================================================================ DETAIL

    /// One material, after the Assets detail page: preview, lead, type, tags,
    /// software, author. "Get" sends you to the site (your own sign-in).
    pub fn asset_detail(&mut self, ctx: &egui::Context) {
        let Some((id, detail, failed, _)) = self.detail.clone() else { return };
        let card = self.card_for(id);
        let screen = ctx.content_rect();
        let width = (screen.width() - 80.0).clamp(640.0, 1120.0);
        let mut close = false;
        let url = format!("{SITE}/{}/detail?id={id}", lang_code());
        let modal = egui::Modal::new(Id::new("asset-detail")).frame(crate::modal_frame()).show(ctx, |ui| {
            ui.set_width(width);
            let max_h = (screen.height() - 120.0).max(420.0);
            egui::ScrollArea::vertical().max_height(max_h).min_scrolled_height(max_h.min(720.0)).auto_shrink([false, true]).show(ui, |ui| {
                let narrow = width < 860.0;
                let rw = if narrow { width } else { 300.0 };
                let lw = if narrow { width } else { width - rw - 20.0 };
                let title = detail.as_ref().map(|d| d.title.clone()).or_else(|| card.as_ref().map(|c| c.title.clone())).unwrap_or_default();
                let author = detail.as_ref().map(|d| d.author.clone()).or_else(|| card.as_ref().map(|c| c.author.clone())).unwrap_or_default();
                let avatar = detail.as_ref().map(|d| d.avatar.clone()).or_else(|| card.as_ref().map(|c| c.avatar.clone())).unwrap_or_default();
                let thumb = detail.as_ref().map(|d| d.thumb.clone()).or_else(|| card.as_ref().map(|c| c.thumb.clone())).unwrap_or_default();
                let downloads = detail.as_ref().map(|d| d.downloads).or_else(|| card.as_ref().map(|c| c.downloads)).unwrap_or(0);

                let left = |app: &mut App, ui: &mut Ui| {
                    ui.set_width(lw);
                    // title row
                    let (row, _) = ui.allocate_exact_size(egui::vec2(lw, 64.0), Sense::hover());
                    let th = Rect::from_min_size(row.min + egui::vec2(0.0, 4.0), Vec2::splat(56.0));
                    app.web_img(ui, &thumb, th, true, 8);
                    let p = ui.painter().clone();
                    let chips_w = 196.0;
                    text_trunc(&p, Pos2::new(th.right() + 14.0, row.top() + 4.0), &title, semibold(21.0), TEXT_HI(), lw - 70.0 - chips_w);
                    let y = row.top() + 44.0;
                    let mut x = th.right() + 14.0;
                    let av = Rect::from_center_size(Pos2::new(x + 9.0, y), Vec2::splat(18.0));
                    app.web_img(ui, &avatar, av, true, 9);
                    x += 24.0;
                    let ar = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, &author, regular(13.5), TEXT_HI());
                    let a = ui.interact(ar, Id::new("det-author"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    if a.clicked() {
                        app.open_url(ui.ctx(), &profile_url(&author));
                    }
                    x = ar.right() + 12.0;
                    p.vline(x, (y - 8.0)..=(y + 8.0), Stroke::new(1.0, LINE()));
                    x += 12.0;
                    let r1 = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, tr("Content ID: ", "コンテンツID：", "ID do conteúdo: "), regular(13.0), TEXT_MID());
                    let r2 = p.text(Pos2::new(r1.right(), y), Align2::LEFT_CENTER, id.to_string(), regular(13.0), BLUE());
                    x = r2.right() + 12.0;
                    p.vline(x, (y - 8.0)..=(y + 8.0), Stroke::new(1.0, LINE()));
                    x += 14.0;
                    icons::draw(&p, Pos2::new(x + 6.0, y), 12.0, Icon::Download, TEXT_MID());
                    p.text(Pos2::new(x + 18.0, y), Align2::LEFT_CENTER, fmt_int(downloads as usize), regular(13.0), TEXT_MID());
                    // action chips: favorites, save, share/open
                    let fav = detail.as_ref().map(|d| d.favorites).unwrap_or(0);
                    let mut cx = row.right();
                    let saved = app.is_saved(id);
                    for (k, (ic, label)) in [(Icon::External, String::new()), (if saved { Icon::StarFill } else { Icon::Star }, String::new()), (Icon::Heart, if fav > 0 { fmt_int(fav as usize) } else { "—".into() })].into_iter().enumerate() {
                        let bw = if label.is_empty() { 34.0 } else { 34.0 + text_w(ui, &label, regular(12.5)) + 6.0 };
                        let r = Rect::from_min_size(Pos2::new(cx - bw, row.top() + 8.0), egui::vec2(bw, 34.0));
                        cx = r.left() - 8.0;
                        let resp = ui.interact(r, Id::new(("det-chip", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        p.rect(r, 8, if resp.hovered() { SURF2() } else { SURF1() }, Stroke::new(1.0, LINE()), StrokeKind::Inside);
                        let col = if k == 1 && saved { BLUE() } else { TEXT_MID() };
                        icons::draw(&p, Pos2::new(r.left() + 17.0, r.center().y), 14.0, ic, col);
                        if !label.is_empty() {
                            p.text(Pos2::new(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, &label, regular(12.5), TEXT_MID());
                        }
                        if resp.clicked() {
                            match k {
                                0 => app.open_url(ui.ctx(), &url),
                                1 => {
                                    if let Some(c) = app.card_for(id).or_else(|| {
                                        detail.as_ref().map(|d| Card { id, title: d.title.clone(), kind: d.kind.clone(), author: d.author.clone(), avatar: d.avatar.clone(), thumb: d.thumb.clone(), downloads: d.downloads, price: vec![] })
                                    }) {
                                        app.toggle_saved(ui.ctx(), &c);
                                    }
                                }
                                _ => app.open_url(ui.ctx(), &url),
                            }
                        }
                    }
                    ui.add_space(8.0);
                    // lead
                    match &detail {
                        Some(d) if !d.lead.is_empty() => {
                            ui.label(egui::RichText::new(&d.lead).font(regular(14.5)).color(TEXT_MID()));
                        }
                        None if !failed => {
                            for k in 0..2 {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(lw * if k == 0 { 0.8 } else { 0.5 }, 14.0), Sense::hover());
                                shimmer(ui, r);
                            }
                        }
                        _ => {}
                    }
                    ui.add_space(10.0);
                    // preview: the first description image, else the thumbnail
                    let sel_id = Id::new(("det-img", id));
                    let images: Vec<String> = detail.as_ref().map(|d| d.images.clone()).filter(|v| !v.is_empty()).unwrap_or_else(|| vec![thumb.clone()]);
                    let mut sel: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0).min(images.len().saturating_sub(1));
                    let ph = (lw * 0.6).min(460.0);
                    let (pr, _) = ui.allocate_exact_size(egui::vec2(lw, ph), Sense::hover());
                    ui.painter().rect_filled(pr, 10, SURF2());
                    let key = format!("w:{}", images[sel]);
                    match app.thumbs.get(&key, &Thumb::Web(images[sel].clone())) {
                        Some((tex, size, fade)) => {
                            let inner = pr.shrink(10.0);
                            let s = (inner.width() / size.x).min(inner.height() / size.y).min(2.5);
                            image_fit(ui.painter(), Rect::from_center_size(inner.center(), size * s), tex, size, false, alpha(egui::Color32::WHITE, fade), 6);
                        }
                        None if app.thumbs.is_pending(&key) => shimmer(ui, pr),
                        None => icons::draw(ui.painter(), pr.center(), 28.0, Icon::Image, TEXT_LOW()),
                    }
                    if images.len() > 1 {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for (k, im) in images.iter().enumerate().take(12) {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::click());
                                app.web_img(ui, im, r, true, 6);
                                ui.painter().rect_stroke(r, 6, Stroke::new(if k == sel { 2.0 } else { 1.0 }, if k == sel { BLUE() } else { LINE() }), StrokeKind::Inside);
                                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    sel = k;
                                }
                            }
                        });
                        ui.data_mut(|d| d.insert_temp(sel_id, sel));
                    }
                    if failed && detail.is_none() {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(tr("Couldn't load this page — you may be offline.", "ページを読み込めませんでした（オフラインの可能性）。", "Não deu para carregar — talvez você esteja offline.")).font(regular(13.0)).color(TEXT_LOW()));
                    }
                };

                let right = |app: &mut App, ui: &mut Ui| {
                    ui.set_width(rw);
                    let price = card.as_ref().map(|c| c.price.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("  |  ")).unwrap_or_default();
                    card_box(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if !price.is_empty() {
                                ui.label(egui::RichText::new(&price).font(semibold(24.0)).color(BLUE()));
                                ui.add_space(4.0);
                            }
                        });
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        paint_button(ui, r, &resp, Some(Icon::Download), tr("Get it on Clip Studio Assets", "CLIP STUDIO ASSETSで入手", "Obter no Clip Studio Assets"), Btn::Primary);
                        if resp.clicked() {
                            app.open_url(ui.ctx(), &url);
                        }
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(tr("Downloads use your own sign-in on the site and Clip Studio. The Hub never touches your account.", "ダウンロードはサイトとCLIP STUDIOでのあなたのログインで行います。Hubはアカウントに触れません。", "O download usa o seu login no site e no Clip Studio. O Hub nunca mexe na sua conta.")).font(regular(11.5)).color(TEXT_LOW()));
                    });
                    ui.add_space(10.0);
                    card_box(ui, |ui| {
                        let group = |app: &mut App, ui: &mut Ui, title: &str, items: &[String]| {
                            ui.label(egui::RichText::new(title).font(semibold(13.5)).color(TEXT_HI()));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                if items.is_empty() {
                                    ui.label(egui::RichText::new("—").color(TEXT_LOW()));
                                }
                                for it in items {
                                    if chip(ui, it, false).clicked() {
                                        app.open_url(ui.ctx(), &search_url(it));
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.separator();
                        };
                        match &detail {
                            Some(d) => {
                                group(app, ui, tr("Type", "種類", "Tipo"), &[d.kind.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>());
                                group(app, ui, tr("Tag", "タグ", "Tags"), &d.tags);
                                group(app, ui, tr("Compatible software", "対応ソフト", "Software compatível"), &d.software);
                                let meta = |ui: &mut Ui, k: &str, v: &str| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(k).font(regular(12.5)).color(TEXT_LOW()));
                                        ui.label(egui::RichText::new(v).font(regular(12.5)).color(TEXT_MID()));
                                    });
                                };
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(tr("Content ID:", "コンテンツID：", "ID do conteúdo:")).font(regular(12.5)).color(TEXT_LOW()));
                                    ui.label(egui::RichText::new(id.to_string()).font(regular(12.5)).color(BLUE()));
                                    if button_h(ui, None, tr("Copy", "コピー", "Copiar"), Btn::Ghost, 24.0).clicked() {
                                        ui.ctx().copy_text(id.to_string());
                                        app.flash(ui.ctx(), tr("Content ID copied", "コンテンツIDをコピーしました", "ID copiado"));
                                    }
                                });
                                meta(ui, tr("Published:", "公開：", "Publicado:"), &d.published);
                                meta(ui, tr("Last updated:", "最終更新：", "Atualizado:"), &d.updated);
                            }
                            None => {
                                for _ in 0..4 {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), Sense::hover());
                                    shimmer(ui, r);
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                    card_box(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            app.web_img(ui, &avatar, r, true, 22);
                            ui.vertical(|ui| {
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(&author).font(semibold(14.5)).color(TEXT_HI()));
                                ui.label(egui::RichText::new(tr("Creator on Clip Studio Assets", "CLIP STUDIO ASSETSのクリエイター", "Criador no Clip Studio Assets")).font(regular(12.0)).color(TEXT_LOW()));
                            });
                        });
                        ui.add_space(6.0);
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        paint_button(ui, r, &resp, Some(Icon::User), tr("View profile", "プロフィールを見る", "Ver perfil"), Btn::Secondary);
                        if resp.clicked() {
                            app.open_url(ui.ctx(), &profile_url(&author));
                        }
                    });
                };

                // close button row
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("CLIP STUDIO ASSETS").font(regular(12.5)).color(TEXT_LOW()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, tr("Close", "閉じる", "Fechar"), 30.0).clicked() {
                            close = true;
                        }
                    });
                });
                if narrow {
                    left(self, ui);
                    ui.add_space(14.0);
                    right(self, ui);
                } else {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| left(self, ui));
                        ui.add_space(20.0);
                        ui.vertical(|ui| right(self, ui));
                    });
                }
            });
        });
        if close || modal.should_close() {
            self.detail = None;
        }
    }
}

/// Bordered card with inner padding (detail sidebar).
fn card_box(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(SURF1())
        .stroke(Stroke::new(1.0, LINE()))
        .corner_radius(R_CARD)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_dates() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso(1796630400), "2026-12-07T00:00:00Z");
    }
}
