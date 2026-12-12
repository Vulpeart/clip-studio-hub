//! The five pages: Início, Projetos, Materiais, Descobrir, Conta.

use crate::data::*;
use crate::i18n::*;
use crate::icons::{self, Icon};
use crate::theme::*;
use crate::widgets::*;
use crate::{App, Coll, Marquee, Page, Sort};
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

impl App {
    pub fn visible_docs(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let week = self.now - 7 * 86400;
        let mut v: Vec<usize> = (0..self.cat.docs.len())
            .filter(|&i| {
                let d = &self.cat.docs[i];
                let hidden = self.st.hidden.contains(&d.uuid);
                (hidden == self.show_hidden)
                    && match self.scope {
                        1 => d.loc == Loc::Local,
                        2 => d.loc == Loc::Synced,
                        _ => true,
                    }
                    && match self.coll {
                        Coll::All => true,
                        Coll::Favorites => self.is_fav(i),
                        Coll::Team => d.team,
                        Coll::Week => stamp_secs(&d.updated).is_some_and(|s| s >= week),
                    }
                    && (q.is_empty() || self.doc_name(i).to_lowercase().contains(&q))
            })
            .collect();
        match self.sort {
            Sort::Modified => v.sort_by(|&a, &b| self.cat.docs[b].updated.cmp(&self.cat.docs[a].updated)),
            Sort::Name => v.sort_by_key(|&a| self.doc_name(a).to_lowercase()),
            Sort::Time => v.sort_by(|&a, &b| self.cat.docs[b].working_ms.cmp(&self.cat.docs[a].working_ms)),
        }
        v
    }

    pub fn thumb_or_shimmer(&mut self, ui: &Ui, key: &str, thumb: &Thumb, rect: Rect, cover: bool, fallback: Icon, radius: egui::CornerRadius) {
        let p = ui.painter();
        match self.thumbs.get(key, thumb) {
            Some((tex, size, fade)) => {
                p.rect_filled(rect, radius, if cover { SURF2() } else { SURF2() });
                image_fit(p, rect, tex, size, cover, alpha(Color32::WHITE, fade), radius);
                if fade < 1.0 {
                    ui.ctx().request_repaint();
                }
            }
            None if self.thumbs.is_pending(key) => shimmer(ui, rect),
            None => {
                p.rect_filled(rect, radius, SURF2());
                let m = rect.width().min(rect.height());
                icons::draw(p, rect.center(), if m < 48.0 { m * 0.6 } else { m * 0.22 }, if m < 48.0 { Icon::User } else { fallback }, TEXT_LOW());
            }
        }
    }

    // ================================================================ HOME

    pub fn page_home(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let total_ms: i64 = self.cat.docs.iter().map(|d| d.working_ms).sum();
            ui.label(egui::RichText::new(greeting(self.now)).font(semibold(28.0)).color(TEXT_HI()));
            ui.add_space(-6.0);
            ui.label(
                egui::RichText::new(fill(tr("{} · {} artworks · {} drawing", "{} · 作品{}点 · 描画 {}", "{} · {} obras · {} desenhando"), &[&today_label(self.now), &self.cat.docs.len(), &hours(total_ms)]))
                    .font(regular(14.0))
                    .color(TEXT_LOW()),
            );
            ui.add_space(14.0);

            // quick actions
            let w = ui.available_width();
            let qa = [
                (Icon::Plus, tr("New canvas", "新規キャンバス", "Nova tela"), tr("Opens Clip Studio Paint", "CLIP STUDIO PAINTを開く", "Abre o Clip Studio Paint"), ACCENT(), 0),
                (Icon::Grid, tr("All projects", "すべてのプロジェクト", "Todos os projetos"), tr("On this PC and in the cloud", "このPCとクラウド", "Neste PC e na nuvem"), VIOLET(), 1),
                (Icon::Brush, tr("My brushes", "マイブラシ", "Meus pincéis"), tr("Instant search", "すぐに検索", "Busca instantânea"), OK(), 2),
                (Icon::Compass, tr("Clip Studio Assets", "CLIP STUDIO ASSETS", "Clip Studio Assets"), tr("Live picks from the community", "コミュニティの人気素材", "Destaques da comunidade"), WARN(), 3),
            ];
            let gap = 12.0;
            // responsive: 4 columns on wide windows, 2 when narrow
            let cols = if w < 1040.0 { 2 } else { 4 };
            let cw = (w - gap * (cols - 1) as f32) / cols as f32;
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, (72.0 + gap) * (4 / cols) as f32 - gap), Sense::hover());
            for (k, (ic, title, sub, col, act)) in qa.into_iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(row.left() + (k % cols) as f32 * (cw + gap), row.top() + (k / cols) as f32 * (72.0 + gap)), egui::vec2(cw, 72.0));
                let resp = ui.interact(r, Id::new(("qa", k)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.14);
                let r2 = r.translate(egui::vec2(0.0, -2.0 * hv));
                let p = ui.painter();
                p.rect(r2, R_CARD, lerp(SURF1(), SURF2(), hv), Stroke::new(1.0, lerp(LINE(), alpha(col, 0.6), hv)), StrokeKind::Inside);
                let ir = Rect::from_center_size(Pos2::new(r2.left() + 36.0, r2.center().y), Vec2::splat(40.0));
                p.rect_filled(ir, 10, alpha(col, 0.16 + 0.1 * hv));
                icons::draw(p, ir.center(), 19.0, ic, col);
                text_trunc(p, Pos2::new(r2.left() + 66.0, r2.center().y - 19.0), title, semibold(14.5), TEXT_HI(), cw - 100.0);
                text_trunc(p, Pos2::new(r2.left() + 66.0, r2.center().y + 2.0), sub, regular(12.5), TEXT_LOW(), cw - 100.0);
                icons::draw(p, Pos2::new(r2.right() - 20.0 + 3.0 * hv, r2.center().y), 12.0, Icon::ChevronRight, alpha(TEXT_MID(), 0.4 + 0.6 * hv));
                if resp.clicked() {
                    match act {
                        0 => self.new_canvas(&ctx),
                        1 => self.go(&ctx, Page::Projects),
                        2 => {
                            self.mkind = Some(Kind::Brush);
                            self.go(&ctx, Page::Materials)
                        }
                        _ => self.go(&ctx, Page::Discover),
                    }
                }
            }
            ui.add_space(18.0);

            // hero + recents
            let order = {
                let mut v: Vec<usize> = (0..self.cat.docs.len()).filter(|&i| !self.st.hidden.contains(&self.cat.docs[i].uuid)).collect();
                v.sort_by(|&a, &b| self.cat.docs[b].updated.cmp(&self.cat.docs[a].updated));
                v
            };
            let hero_h = 340.0;
            let stack = w < 1040.0;
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, if stack { hero_h * 2.0 + gap } else { hero_h }), Sense::hover());
            let (hero, side) = if stack {
                (Rect::from_min_size(row.min, egui::vec2(w, hero_h)), Rect::from_min_size(row.min + egui::vec2(0.0, hero_h + gap), egui::vec2(w, hero_h)))
            } else {
                let hero = Rect::from_min_size(row.min, egui::vec2(w * 0.62 - gap / 2.0, hero_h));
                (hero, Rect::from_min_max(Pos2::new(hero.right() + gap, row.top()), row.max))
            };
            if let Some(&i) = order.first() {
                self.hero_card(ui, hero, i);
            }
            self.recents_card(ui, side, &order[1.min(order.len())..order.len().min(6)]);
            ui.add_space(18.0);

            // live community picks from CLIP STUDIO ASSETS
            self.home_community(ui);
            ui.add_space(18.0);

            // stat tiles
            let synced = self.cat.docs.iter().filter(|d| d.loc == Loc::Synced).count();
            let stats = [
                (Icon::Grid, fmt_int(self.cat.docs.len()), tr("artworks", "作品", "obras"), fill(tr("{} synced", "{}点 同期済み", "{} sincronizadas"), &[&synced]), ACCENT()),
                (Icon::Clock, format!("{} h", total_ms / 3_600_000), tr("drawing", "描画時間", "desenhando"), tr("time tracked by Paint", "PAINTが記録した時間", "tempo registrado pelo Paint").to_string(), VIOLET()),
                (Icon::Shapes, fmt_int(self.cat.materials.len()), tr("materials", "素材", "materiais"), fill(tr("{} brushes", "ブラシ {}点", "{} pincéis"), &[&self.cat.materials.iter().filter(|m| m.kind == Kind::Brush).count()]), OK()),
                (Icon::Cloud, "47%".to_string(), tr("of cloud", "クラウド使用", "da nuvem"), tr("4.66 GB of 10 GB", "4.66 GB / 10 GB", "4,66 GB de 10 GB").to_string(), WARN()),
            ];
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, (96.0 + gap) * (4 / cols) as f32 - gap), Sense::hover());
            for (k, (ic, big, unit, sub, col)) in stats.into_iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(row.left() + (k % cols) as f32 * (cw + gap), row.top() + (k / cols) as f32 * (96.0 + gap)), egui::vec2(cw, 96.0));
                let p = ui.painter();
                p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
                icons::draw(p, Pos2::new(r.right() - 26.0, r.top() + 26.0), 18.0, ic, alpha(col, 0.8));
                let bw = p.text(Pos2::new(r.left() + 18.0, r.top() + 36.0), Align2::LEFT_CENTER, &big, semibold(28.0), TEXT_HI()).width();
                p.text(Pos2::new(r.left() + 24.0 + bw, r.top() + 40.0), Align2::LEFT_CENTER, unit, regular(13.0), TEXT_MID());
                p.text(Pos2::new(r.left() + 18.0, r.top() + 70.0), Align2::LEFT_CENTER, &sub, regular(12.5), TEXT_LOW());
                if k == 3 {
                    progress(p, Rect::from_min_size(Pos2::new(r.left() + 18.0, r.bottom() - 12.0), egui::vec2(r.width() - 36.0, 4.0)), 0.466, col);
                }
            }
            ui.add_space(18.0);

            // drawing activity: 26 weeks of days with artwork created or edited
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, 236.0), Sense::hover());
            self.activity_card(ui, row);
            ui.add_space(18.0);

            // time per artwork + news
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, if stack { 280.0 * 2.0 + gap } else { 280.0 }), Sense::hover());
            let (left, right) = if stack {
                (Rect::from_min_size(row.min, egui::vec2(w, 280.0)), Rect::from_min_size(row.min + egui::vec2(0.0, 280.0 + gap), egui::vec2(w, 280.0)))
            } else {
                let left = Rect::from_min_size(row.min, egui::vec2(w * 0.5 - gap / 2.0, 280.0));
                (left, Rect::from_min_max(Pos2::new(left.right() + gap, row.top()), row.max))
            };
            self.time_chart(ui, left);
            self.news_card(ui, right);
            ui.add_space(28.0);
        });
    }

    fn hero_card(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let img = Rect::from_min_size(r.min + egui::vec2(1.0, 1.0), egui::vec2(r.height() * 0.82, r.height() - 2.0));
        let d = self.cat.docs[i].clone();
        let key = format!("d:{}", d.uuid);
        {
            let clip = ui.painter().with_clip_rect(img);
            let _ = clip;
        }
        self.thumb_or_shimmer(ui, &key, &d.thumb, img, true, Icon::Image, egui::CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 });
        // round the image's left corners by painting card-colored corner masks
        p.rect_stroke(r, R_CARD, Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let info = Rect::from_min_max(Pos2::new(img.right() + 26.0, r.top() + 26.0), r.max - egui::vec2(24.0, 24.0));
        let tag = Rect::from_min_size(info.min, egui::vec2(186.0, 24.0));
        p.rect_filled(tag, 12, alpha(ACCENT(), 0.16));
        icons::draw(&p, Pos2::new(tag.left() + 14.0, tag.center().y), 11.0, Icon::Play, ACCENT_GLOW());
        p.text(Pos2::new(tag.left() + 26.0, tag.center().y), Align2::LEFT_CENTER, tr("PICK UP WHERE YOU LEFT OFF", "前回の続きから", "CONTINUAR DE ONDE PAROU"), semibold(10.5), ACCENT_GLOW());
        let name = self.doc_name(i).to_string();
        text_wrap(&p, Pos2::new(info.left(), info.top() + 40.0), &name, semibold(26.0), TEXT_HI(), info.width(), 2);
        let mut y = info.top() + 112.0;
        for (ic, txt) in [
            (Icon::Clock, fill(tr("Edited {}", "編集 {}", "Editado {}"), &[&relative(&d.updated, self.now)])),
            if d.uuid.starts_with("file:") {
                (Icon::Frame, self.doc_detail(&d))
            } else {
                (Icon::Brush, fill(tr("{} of work", "作業時間 {}", "{} de trabalho"), &[&hours(d.working_ms)]))
            },
            (if d.loc == Loc::Synced { Icon::Cloud } else { Icon::Monitor }, if d.loc == Loc::Synced { tr("Synced to the cloud", "クラウドと同期済み", "Sincronizado com a nuvem").to_string() } else { tr("Saved on this PC", "このPCに保存", "Salvo neste PC").to_string() }),
        ] {
            icons::draw(&p, Pos2::new(info.left() + 8.0, y), 14.0, ic, TEXT_LOW());
            p.text(Pos2::new(info.left() + 24.0, y), Align2::LEFT_CENTER, txt, regular(13.5), TEXT_MID());
            y += 26.0;
        }
        let btn = Rect::from_min_size(Pos2::new(info.left(), info.bottom() - 44.0), egui::vec2(206.0, 44.0));
        let resp = ui.interact(btn, Id::new("hero-open"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(ui, btn, &resp, Some(Icon::Play), tr("Continue in Paint", "PAINTで続ける", "Continuar no Paint"), Btn::Primary);
        if resp.clicked() {
            self.open_in_paint(&ctx, i);
        }
        let b2 = Rect::from_min_size(Pos2::new(btn.right() + 10.0, btn.top()), egui::vec2(170.0, 44.0));
        let r2 = ui.interact(b2, Id::new("hero-reveal"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(ui, b2, &r2, Some(Icon::Folder), tr("Show in folder", "フォルダーで表示", "Mostrar na pasta"), Btn::Secondary);
        if r2.clicked() {
            self.reveal(&ctx, d.file.clone());
        }
        let b3 = Rect::from_min_size(Pos2::new(b2.right() + 10.0, btn.top()), egui::vec2(44.0, 44.0));
        if b3.right() < info.right() + 40.0 {
            let r3 = ui.interact(b3, Id::new("hero-3d"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Preview in 3D", "3Dでプレビュー", "Ver em 3D"));
            paint_button(ui, b3, &r3, Some(Icon::Cube), "", Btn::Secondary);
            if r3.clicked() {
                self.open_3d_doc(&ctx, i);
            }
        }
    }

    fn recents_card(&mut self, ui: &mut Ui, r: Rect, items: &[usize]) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(Pos2::new(r.left() + 18.0, r.top() + 26.0), Align2::LEFT_CENTER, tr("Recent", "最近", "Recentes"), semibold(15.5), TEXT_HI());
        let all = Rect::from_min_size(Pos2::new(r.right() - 96.0, r.top() + 12.0), egui::vec2(82.0, 28.0));
        let ar = ui.interact(all, Id::new("rec-all"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.text(all.right_center(), Align2::RIGHT_CENTER, tr("See all →", "すべて見る →", "Ver todos →"), regular(12.5), if ar.hovered() { ACCENT_GLOW() } else { TEXT_LOW() });
        if ar.clicked() {
            self.go(&ctx, Page::Projects);
        }
        let mut y = r.top() + 50.0;
        let rh = ((r.bottom() - y - 10.0) / 5.0).min(56.0);
        for &i in items {
            let row = Rect::from_min_size(Pos2::new(r.left() + 8.0, y), egui::vec2(r.width() - 16.0, rh));
            let resp = ui.interact(row, Id::new(("rec", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            p.rect_filled(row, 8, alpha(SURF2(), hv));
            let th = Rect::from_min_size(row.min + egui::vec2(8.0, 6.0), egui::vec2(rh - 12.0, rh - 12.0));
            let d = self.cat.docs[i].clone();
            self.thumb_or_shimmer(ui, &format!("d:{}", d.uuid), &d.thumb, th, true, Icon::Image, egui::CornerRadius::same(6));
            let name = self.doc_name(i).to_string();
            text_trunc(&p, Pos2::new(th.right() + 12.0, row.center().y - 17.0), &name, semibold(13.5), TEXT_HI(), row.width() - th.width() - 80.0);
            p.text(Pos2::new(th.right() + 12.0, row.center().y + 9.0), Align2::LEFT_CENTER, format!("{} · {}", relative(&d.updated, self.now), self.doc_meta(&d)), regular(12.0), TEXT_LOW());
            if hv > 0.01 {
                let pr = Rect::from_center_size(Pos2::new(row.right() - 24.0, row.center().y), Vec2::splat(30.0));
                p.circle_filled(pr.center(), 15.0, alpha(BLUE(), hv));
                icons::draw(&p, pr.center() + egui::vec2(1.0, 0.0), 11.0, Icon::Play, alpha(Color32::WHITE, hv));
            }
            if resp.double_clicked() || resp.clicked() && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|pp| pp.x > row.right() - 44.0) {
                self.open_in_paint(&ctx, i);
            } else if resp.clicked() {
                self.go(&ctx, Page::Projects);
                self.sel = [i].into();
                self.anchor = Some(i);
            }
            y += rh;
        }
    }

    /// Heatmap of the last 26 weeks: one cell per day, darker grey to white by how many
    /// artworks were created or edited that day (from the catalogs' own dates).
    fn activity_card(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(Pos2::new(r.left() + 18.0, r.top() + 26.0), Align2::LEFT_CENTER, tr("Drawing activity", "制作のアクティビティ", "Atividade de desenho"), semibold(15.5), TEXT_HI());
        p.text(Pos2::new(r.left() + 18.0, r.top() + 46.0), Align2::LEFT_CENTER, tr("Days you created or edited an artwork · last 26 weeks", "作品を作成・編集した日 · 直近26週", "Dias em que você criou ou editou uma obra · últimas 26 semanas"), regular(12.5), TEXT_LOW());
        let today = self.now.div_euclid(86400);
        let day_of = |s: &str| -> Option<i64> {
            if s.len() < 8 {
                return None;
            }
            Some(days_from_civil(s[0..4].parse().ok()?, s[4..6].parse().ok()?, s[6..8].parse().ok()?))
        };
        let weeks = 26i64;
        // grid starts on the Monday 25 weeks before this week's Monday (day 0 was a Thursday)
        let monday = today - (today + 3).rem_euclid(7);
        let start = monday - (weeks - 1) * 7;
        let mut count = vec![0u32; (weeks * 7) as usize];
        for d in self.cat.docs.iter().filter(|d| !self.st.hidden.contains(&d.uuid)) {
            let mut days: Vec<i64> = [day_of(&d.updated), day_of(&d.created)].into_iter().flatten().collect();
            days.dedup();
            for day in days {
                if (start..=today).contains(&day) {
                    count[(day - start) as usize] += 1;
                }
            }
        }
        let active = count.iter().filter(|&&c| c > 0).count();
        let mut streak = 0;
        let mut k = today - start;
        // a streak still counts if today is empty but yesterday was active
        if count.get(k as usize) == Some(&0) {
            k -= 1;
        }
        while k >= 0 && count[k as usize] > 0 {
            streak += 1;
            k -= 1;
        }
        let best = count.iter().copied().max().unwrap_or(0);
        // stats, right side
        let stats = [(fmt_int(active), tr("active days", "活動日", "dias ativos")), (fmt_int(streak), tr("day streak", "日連続", "dias seguidos")), (fmt_int(best as usize), tr("most in one day", "1日の最多", "máximo em um dia"))];
        // grid: fixed cells on the left; the stats fill the space beside it
        let gap = 3.0;
        let cell = 17.0;
        let area = Rect::from_min_size(Pos2::new(r.left() + 18.0, r.top() + 72.0), egui::vec2(weeks as f32 * (cell + gap) - gap, 7.0 * (cell + gap) - gap));
        let ox = area.left();
        let stacked = r.width() < area.width() + 420.0;
        let mut sx = r.right() - 18.0;
        let sy = if stacked { r.top() + 28.0 } else { area.center().y - 22.0 };
        // legend: less → more
        if !stacked {
            for k in 0..5 {
                let lv = if k == 0 { 0.0 } else { 0.35 + 0.65 * k as f32 / 4.0 };
                let c = Rect::from_min_size(Pos2::new(r.right() - 18.0 - (5 - k) as f32 * 15.0 + 3.0, area.bottom() - 12.0), Vec2::splat(12.0));
                p.rect_filled(c, 3, if k == 0 { SURF2() } else { lerp(SURF2(), TEXT_HI(), lv) });
            }
        }
        for (big, unit) in stats.iter().rev() {
            let uw = text_w(ui, unit, regular(12.0));
            let bw = text_w(ui, big, semibold(22.0));
            let cw = uw.max(bw);
            let (bs, us) = if stacked { (22.0, 12.0) } else { (30.0, 12.5) };
            p.text(Pos2::new(sx - cw.max(text_w(ui, big, semibold(bs))), sy), Align2::LEFT_CENTER, big, semibold(bs), TEXT_HI());
            p.text(Pos2::new(sx - cw.max(text_w(ui, big, semibold(bs))), sy + if stacked { 22.0 } else { 30.0 }), Align2::LEFT_CENTER, *unit, regular(us), TEXT_LOW());
            sx -= cw.max(text_w(ui, big, semibold(bs))) + if stacked { 28.0 } else { 44.0 };
        }
        let grow = ((ui.input(|i| i.time) - self.page_at) as f32 / 0.6).clamp(0.0, 1.0);
        let hover = ui.interact(area, Id::new("activity"), Sense::hover()).hover_pos();
        let mut tip: Option<(Rect, i64, u32)> = None;
        for wk in 0..weeks {
            for dw in 0..7 {
                let idx = wk * 7 + dw;
                let day = start + idx;
                if day > today {
                    continue;
                }
                let c = count[idx as usize];
                let cr = Rect::from_min_size(Pos2::new(ox + wk as f32 * (cell + gap), area.top() + dw as f32 * (cell + gap)), Vec2::splat(cell));
                // columns appear left to right when the page opens
                let shown = ((grow * (weeks as f32 + 6.0)) - wk as f32).clamp(0.0, 1.0);
                let level = if c == 0 { 0.0 } else { 0.35 + 0.65 * (c as f32 / best.max(1) as f32) };
                let col = if c == 0 { SURF2() } else { lerp(SURF2(), TEXT_HI(), level * shown) };
                p.rect_filled(cr, 3, col);
                if day == today {
                    p.rect_stroke(cr.expand(1.0), 4, Stroke::new(1.5, ACCENT()), StrokeKind::Outside);
                }
                if hover.is_some_and(|h| cr.expand(gap / 2.0).contains(h)) {
                    tip = Some((cr, day, c));
                }
            }
        }
        if grow < 1.0 {
            ui.ctx().request_repaint();
        }
        if let Some((cr, day, c)) = tip {
            p.rect_stroke(cr.expand(1.0), 4, Stroke::new(1.5, TEXT_HI()), StrokeKind::Outside);
            let (y, m, d) = civil_from_days(day);
            let text = format!("{} · {}", short_date(y as i32, m as usize, d as u32), fill(tr("{} artworks", "{}点", "{} obras"), &[&c]));
            let tw = text_w(ui, &text, regular(12.0)) + 20.0;
            let tr_ = Rect::from_min_size(Pos2::new((cr.center().x - tw / 2.0).clamp(r.left() + 6.0, r.right() - tw - 6.0), cr.top() - 34.0), egui::vec2(tw, 26.0));
            let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("activity-tip")));
            fg.rect_filled(tr_, 7, BG0());
            fg.rect_stroke(tr_, 7, Stroke::new(1.0, LINE()), StrokeKind::Inside);
            fg.text(tr_.center(), Align2::CENTER_CENTER, text, regular(12.0), TEXT_HI());
        }
    }

    /// Short second line for a project: hours of work, or the format and canvas size of a folder file.
    pub fn doc_meta(&self, d: &Doc) -> String {
        if !d.uuid.starts_with("file:") {
            return hours(d.working_ms);
        }
        match self.file_info.get(&d.uuid) {
            Some(i) if i.width > 0 => format!("{} · {}×{}", file_ext(d), i.width, i.height),
            _ => file_ext(d).to_string(),
        }
    }

    /// Full description of a folder file: size, resolution, layers, file size.
    pub fn doc_detail(&self, d: &Doc) -> String {
        let Some(i) = self.file_info.get(&d.uuid) else { return file_ext(d).to_string() };
        let mut parts = vec![format!("{} · {} × {} px", file_ext(d), i.width, i.height)];
        if i.dpi > 0 {
            parts.push(format!("{} dpi", i.dpi));
        }
        if i.layers > 0 {
            parts.push(fill(tr("{} layers", "{}レイヤー", "{} camadas"), &[&i.layers]));
        }
        parts.push(crate::disk::fmt_bytes(i.bytes));
        parts.join(" · ")
    }

    fn time_chart(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(Pos2::new(r.left() + 18.0, r.top() + 26.0), Align2::LEFT_CENTER, tr("Where your time went", "時間の使い道", "Onde seu tempo foi"), semibold(15.5), TEXT_HI());
        p.text(Pos2::new(r.left() + 18.0, r.top() + 46.0), Align2::LEFT_CENTER, tr("Artworks with the most drawing hours", "描画時間が長い作品", "Obras com mais horas de desenho"), regular(12.5), TEXT_LOW());
        let mut top: Vec<usize> = (0..self.cat.docs.len()).collect();
        top.sort_by(|&a, &b| self.cat.docs[b].working_ms.cmp(&self.cat.docs[a].working_ms));
        top.truncate(6);
        let max = top.first().map(|&i| self.cat.docs[i].working_ms).unwrap_or(1).max(1) as f32;
        let mut y = r.top() + 76.0;
        let t = ui.ctx().animate_bool_with_time(Id::new(("chart", self.page_at.to_bits())), true, 0.0);
        let grow = ((ui.input(|i| i.time) - self.page_at) as f32 / 0.7).clamp(0.0, 1.0);
        let _ = t;
        if grow < 1.0 {
            ui.ctx().request_repaint();
        }
        for (k, &i) in top.iter().enumerate() {
            let d = &self.cat.docs[i];
            let name = self.doc_name(i).to_string();
            let lw = 170.0;
            text_trunc(&p, Pos2::new(r.left() + 18.0, y - 9.0), &name, regular(12.5), TEXT_MID(), lw - 10.0);
            let bar_max = r.width() - lw - 100.0;
            let f = d.working_ms as f32 / max * ease_out((grow * 1.3 - k as f32 * 0.06).clamp(0.0, 1.0));
            let br = Rect::from_min_size(Pos2::new(r.left() + 18.0 + lw, y - 7.0), egui::vec2(bar_max, 14.0));
            p.rect_filled(br, 7, SURF2());
            let mut fill = br;
            fill.set_width((bar_max * f).max(14.0));
            p.rect_filled(fill, 7, lerp(ACCENT(), VIOLET(), k as f32 / 6.0));
            p.text(Pos2::new(r.right() - 18.0, y), Align2::RIGHT_CENTER, hours(d.working_ms), semibold(12.5), TEXT_HI());
            y += 32.0;
        }
    }

    fn news_card(&mut self, ui: &mut Ui, r: Rect) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(Pos2::new(r.left() + 18.0, r.top() + 26.0), Align2::LEFT_CENTER, tr("News", "お知らせ", "Novidades"), semibold(15.5), TEXT_HI());
        p.text(Pos2::new(r.left() + 18.0, r.top() + 46.0), Align2::LEFT_CENTER, tr("Summary — the full list is under the bell", "概要 — すべてはベルから", "Resumo — o completo fica no sino"), regular(12.5), TEXT_LOW());
        let mut y = r.top() + 64.0;
        let notes = self.cat.notes.clone();
        for (i, n) in notes.iter().enumerate().take(3) {
            let row = Rect::from_min_size(Pos2::new(r.left() + 8.0, y), egui::vec2(r.width() - 16.0, 66.0));
            let resp = ui.interact(row, Id::new(("news", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            p.rect_filled(row, 8, alpha(SURF2(), hv));
            let col = match n.kind {
                NoteKind::Update => ACCENT(),
                NoteKind::Event => VIOLET(),
                NoteKind::Materials => OK(),
            };
            p.rect_filled(Rect::from_min_size(row.min + egui::vec2(10.0, 12.0), egui::vec2(3.0, 42.0)), 2, col);
            text_trunc(&p, Pos2::new(row.left() + 24.0, row.top() + 10.0), n.title(), semibold(13.5), TEXT_HI(), row.width() - 110.0);
            text_trunc(&p, Pos2::new(row.left() + 24.0, row.top() + 34.0), n.summary(), regular(12.5), TEXT_LOW(), row.width() - 40.0);
            let dw = p.text(Pos2::new(row.right() - 12.0, row.top() + 18.0), Align2::RIGHT_CENTER, n.date(), regular(11.0), TEXT_LOW()).width();
            if n.unread {
                p.circle_filled(Pos2::new(row.right() - 20.0 - dw, row.top() + 18.0), 3.5, BLUE());
            }
            if resp.clicked() {
                self.bell_open = true;
                self.bell_opened_at = ui.input(|i| i.time);
                self.note_open = Some(i);
            }
            y += 70.0;
        }
    }

    // ================================================================ PROJECTS

    pub fn page_projects(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let n_local = self.cat.docs.iter().filter(|d| d.loc == Loc::Local).count();
        let n_sync = self.cat.docs.len() - n_local;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("Projects", "プロジェクト", "Projetos")).font(semibold(26.0)).color(TEXT_HI()));
                ui.add_space(-6.0);
                ui.label(egui::RichText::new(tr("Your .clip and .psd artworks — on this PC and in the cloud, in one place", ".clip と .psd の作品を、このPCもクラウドもひとつの場所に", "Suas obras .clip e .psd — neste PC e na nuvem, num só lugar")).font(regular(13.5)).color(TEXT_LOW()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut s = self.scope;
                if segmented(ui, "scope", &[(Icon::Layers, tr("All", "すべて", "Tudo"), self.cat.docs.len()), (Icon::Monitor, tr("This PC", "このPC", "Neste PC"), n_local), (Icon::Cloud, tr("Cloud", "クラウド", "Nuvem"), n_sync)], &mut s, 44.0) {
                    self.scope = s;
                    self.sel.clear();
                }
            });
        });
        ui.add_space(14.0);

        let full = ui.available_rect_before_wrap();
        let side_w = 210.0;
        let side = Rect::from_min_size(full.min, egui::vec2(side_w, full.height()));
        let main = Rect::from_min_max(Pos2::new(side.right() + 20.0, full.top()), full.max);

        // ---- collections column
        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side));
        side_ui.label(egui::RichText::new(tr("COLLECTIONS", "コレクション", "COLEÇÕES")).font(semibold(11.0)).color(TEXT_LOW()));
        let week = self.now - 7 * 86400;
        let in_scope = |d: &Doc, scope: usize| match scope {
            1 => d.loc == Loc::Local,
            2 => d.loc == Loc::Synced,
            _ => true,
        };
        let cnt = |f: &dyn Fn(usize) -> bool| (0..self.cat.docs.len()).filter(|&i| in_scope(&self.cat.docs[i], self.scope) && !self.st.hidden.contains(&self.cat.docs[i].uuid) && f(i)).count();
        let rows = [
            (Coll::All, Icon::Grid, tr("All artworks", "すべての作品", "Todas as obras"), cnt(&|_| true)),
            (Coll::Week, Icon::Clock, tr("Last 7 days", "過去7日間", "Últimos 7 dias"), cnt(&|i| stamp_secs(&self.cat.docs[i].updated).is_some_and(|s| s >= week))),
            (Coll::Favorites, Icon::Star, tr("Favorites", "お気に入り", "Favoritas"), cnt(&|i| self.is_fav(i))),
            (Coll::Team, Icon::Users, tr("Team", "チーム", "Em equipe"), cnt(&|i| self.cat.docs[i].team)),
        ];
        for (c, ic, label, n) in rows {
            if list_row(&mut side_ui, ic, label, Some(n), self.coll == c && !self.show_hidden, ACCENT_GLOW()).clicked() {
                self.coll = c;
                self.show_hidden = false;
                self.sel.clear();
            }
        }
        let hidden = self.st.hidden.len();
        if hidden > 0 && list_row(&mut side_ui, Icon::EyeOff, tr("Hidden in Hub", "Hubで非表示", "Ocultas no Hub"), Some(hidden), self.show_hidden, TEXT_MID()).clicked() {
            self.show_hidden = !self.show_hidden;
            self.sel.clear();
        }
        side_ui.add_space(14.0);
        // storage legend
        let (lr, _) = side_ui.allocate_exact_size(egui::vec2(side_w, 118.0), Sense::hover());
        let p = side_ui.painter();
        p.rect(lr, 10, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.text(lr.min + egui::vec2(14.0, 18.0), Align2::LEFT_CENTER, tr("Where they are", "保存場所", "Onde estão"), semibold(12.5), TEXT_HI());
        let tot = self.cat.docs.len().max(1) as f32;
        let bar = Rect::from_min_size(lr.min + egui::vec2(14.0, 34.0), egui::vec2(side_w - 28.0, 8.0));
        p.rect_filled(bar, 4, SURF3());
        let mut lb = bar;
        lb.set_width(bar.width() * n_local as f32 / tot);
        p.rect_filled(lb, 4, ACCENT());
        let mut sb = bar;
        sb.min.x = lb.max.x + 2.0;
        p.rect_filled(sb, 4, TEXT_LOW());
        for (k, (col, label, n)) in [(ACCENT(), tr("Only on this PC", "このPCのみ", "Só neste PC"), n_local), (TEXT_LOW(), tr("Synced", "同期済み", "Sincronizadas"), n_sync)].into_iter().enumerate() {
            let y = lr.top() + 62.0 + k as f32 * 22.0;
            p.circle_filled(Pos2::new(lr.left() + 18.0, y), 4.0, col);
            p.text(Pos2::new(lr.left() + 30.0, y), Align2::LEFT_CENTER, label, regular(12.5), TEXT_MID());
            p.text(Pos2::new(lr.right() - 14.0, y), Align2::RIGHT_CENTER, n.to_string(), semibold(12.5), TEXT_HI());
        }

        // ---- main column
        let mut mui = ui.new_child(egui::UiBuilder::new().max_rect(main));
        mui.horizontal(|ui| {
            search_field(ui, &mut self.query, tr("Filter by name…", "名前で絞り込み…", "Filtrar por nome…"), 280.0);
            ui.add_space(4.0);
            for (s, label) in [(Sort::Modified, tr("Recent", "最近", "Recentes")), (Sort::Name, tr("Name", "名前", "Nome")), (Sort::Time, tr("Most hours", "時間が長い順", "Mais horas"))] {
                if chip(ui, label, self.sort == s).clicked() {
                    self.sort = s;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut v = if self.list_view { 1 } else { 0 };
                if segmented(ui, "view", &[(Icon::Grid, tr("Grid", "グリッド", "Grade"), 0), (Icon::List, tr("List", "リスト", "Lista"), 0)], &mut v, 38.0) {
                    self.list_view = v == 1;
                }
                if !self.list_view {
                    ui.add_space(6.0);
                    ui.spacing_mut().slider_width = 110.0;
                    ui.add(egui::Slider::new(&mut self.tile, 130.0..=260.0).show_value(false)).on_hover_text(tr("Thumbnail size", "サムネイルのサイズ", "Tamanho das miniaturas"));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    icons::draw(ui.painter(), r.center(), 14.0, Icon::Image, TEXT_LOW());
                }
            });
        });
        mui.add_space(6.0);
        let docs = self.visible_docs();
        let hint = if self.sel.is_empty() {
            fill(tr("{} artworks · drag on the background to select several · Ctrl/Shift+click · double-click opens in Paint", "作品{}点 · 背景をドラッグして複数選択 · Ctrl/Shift+クリック · ダブルクリックでPAINTで開く", "{} obras · arraste no fundo para selecionar várias · Ctrl/Shift+clique · duplo clique abre no Paint"), &[&docs.len()])
        } else {
            fill(tr("{} of {} selected · F2 renames · Del hides · Esc clears", "{} / {}件選択 · F2 名前変更 · Del 非表示 · Esc 解除", "{} de {} selecionadas · F2 renomeia · Del oculta · Esc limpa"), &[&self.sel.len(), &docs.len()])
        };
        mui.label(egui::RichText::new(hint).font(regular(12.5)).color(TEXT_LOW()));
        mui.add_space(4.0);

        let area = mui.available_rect_before_wrap();
        // background: marquee + click-to-clear. Registered before the cards, so cards win clicks.
        let bg = mui.interact(area, Id::new("grid-bg"), Sense::click_and_drag());
        let mods = ctx.input(|i| i.modifiers);
        if bg.drag_started() {
            if let Some(pos) = bg.interact_pointer_pos() {
                let base = if mods.ctrl || mods.shift { self.sel.clone() } else { Default::default() };
                self.marquee = Some(Marquee { start: pos, base });
            }
        }
        if bg.clicked() && !mods.ctrl {
            self.sel.clear();
        }
        let mut rects: Vec<(usize, Rect)> = vec![];
        let mut open: Option<usize> = None;
        let mut ctx_action: Option<(usize, u8)> = None;

        if docs.is_empty() {
            let mut e = mui.new_child(egui::UiBuilder::new().max_rect(area));
            e.add_space(80.0);
            e.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 32.0, SURF2());
                icons::draw(ui.painter(), r.center(), 28.0, if self.query.is_empty() { Icon::Folder } else { Icon::Search }, TEXT_LOW());
                ui.add_space(8.0);
                ui.label(egui::RichText::new(if self.query.is_empty() { tr("No artwork here yet", "まだ作品がありません", "Nenhuma obra aqui ainda") } else { tr("Nothing with that name", "その名前の作品はありません", "Nada com esse nome") }).font(semibold(16.0)).color(TEXT_HI()));
                ui.label(egui::RichText::new(tr("Change the collection or location above, or create a new canvas.", "上のコレクションや保存場所を切り替えるか、新規キャンバスを作成してください。", "Troque a coleção ou o local acima, ou crie uma nova tela.")).color(TEXT_LOW()));
            });
        } else if self.list_view {
            let row_h = 60.0;
            let mut sa = mui.new_child(egui::UiBuilder::new().max_rect(area));
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut sa, row_h, docs.len(), |ui, range| {
                for k in range {
                    let i = docs[k];
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), Sense::hover());
                    rects.push((i, r));
                    let resp = ui.interact(r, Id::new(("doc", i)), Sense::click());
                    self.doc_row(ui, r, i, &resp);
                    self.handle_doc_click(&ctx, &resp, i, &docs, &mut open, &mut ctx_action);
                }
            });
        } else {
            let gap = 16.0;
            let avail = area.width() - 12.0;
            let cols = (((avail + gap) / (self.tile + gap)).floor() as usize).max(1);
            let tw = (avail - gap * (cols - 1) as f32) / cols as f32;
            let row_h = tw * 1.22 + 56.0;
            let nrows = docs.len().div_ceil(cols);
            let mut sa = mui.new_child(egui::UiBuilder::new().max_rect(area));
            sa.spacing_mut().item_spacing.y = gap;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut sa, row_h, nrows, |ui, range| {
                for row in range {
                    let (rr, _) = ui.allocate_exact_size(egui::vec2(avail, row_h), Sense::hover());
                    for c in 0..cols {
                        let k = row * cols + c;
                        let Some(&i) = docs.get(k) else { break };
                        let r = Rect::from_min_size(Pos2::new(rr.left() + c as f32 * (tw + gap), rr.top()), egui::vec2(tw, row_h));
                        rects.push((i, r));
                        let resp = ui.interact(r, Id::new(("doc", i)), Sense::click());
                        self.doc_card(ui, r, i, &resp);
                        self.handle_doc_click(&ctx, &resp, i, &docs, &mut open, &mut ctx_action);
                    }
                }
            });
        }

        // marquee update + draw
        if let Some(m) = &self.marquee {
            if let Some(cur) = ctx.pointer_interact_pos() {
                let mr = Rect::from_two_pos(m.start, cur);
                let mut s = m.base.clone();
                for (i, r) in &rects {
                    if r.intersects(mr) {
                        s.insert(*i);
                    }
                }
                self.sel = s;
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("marquee")));
                p.rect(mr, 4, alpha(ACCENT(), 0.12), Stroke::new(1.0, ACCENT_GLOW()), StrokeKind::Inside);
            }
            if !bg.dragged() {
                self.marquee = None;
            }
        }
        if let Some(i) = open {
            self.open_in_paint(&ctx, i);
        }
        if let Some((i, a)) = ctx_action {
            self.sel = [i].into();
            self.run_action(&ctx, a);
        }
        self.action_bar(&ctx, main);
    }

    fn handle_doc_click(&mut self, ctx: &egui::Context, resp: &egui::Response, i: usize, docs: &[usize], open: &mut Option<usize>, ctx_action: &mut Option<(usize, u8)>) {
        let mods = ctx.input(|m| m.modifiers);
        if resp.double_clicked() {
            *open = Some(i);
        } else if resp.clicked() {
            if mods.shift {
                if let Some(a) = self.anchor {
                    let pa = docs.iter().position(|&x| x == a).unwrap_or(0);
                    let pb = docs.iter().position(|&x| x == i).unwrap_or(0);
                    let (lo, hi) = (pa.min(pb), pa.max(pb));
                    if !mods.ctrl {
                        self.sel.clear();
                    }
                    self.sel.extend(docs[lo..=hi].iter().copied());
                }
            } else if mods.ctrl {
                if !self.sel.remove(&i) {
                    self.sel.insert(i);
                }
                self.anchor = Some(i);
            } else {
                self.sel = [i].into();
                self.anchor = Some(i);
            }
        }
        let fav = self.is_fav(i);
        resp.context_menu(|ui| {
            ui.set_min_width(200.0);
            for (a, ic, label) in [(0u8, Icon::Play, tr("Open in Paint", "PAINTで開く", "Abrir no Paint")), (1, if fav { Icon::StarFill } else { Icon::Star }, if fav { tr("Remove from favorites", "お気に入りから外す", "Remover dos favoritos") } else { tr("Favorite", "お気に入り", "Favoritar") }), (2, Icon::Pencil, tr("Rename in Hub (F2)", "Hubで名前を変更 (F2)", "Renomear no Hub (F2)")), (3, Icon::Folder, tr("Show in folder", "フォルダーで表示", "Mostrar na pasta")), (5, Icon::Cube, tr("Preview in 3D (Space)", "3Dでプレビュー (Space)", "Ver em 3D (Espaço)")), (4, Icon::EyeOff, tr("Hide from Hub (Del)", "Hubで非表示 (Del)", "Ocultar do Hub (Del)"))] {
                if menu_item(ui, ic, label).clicked() {
                    *ctx_action = Some((i, a));
                    ui.close();
                }
            }
        });
    }

    fn run_action(&mut self, ctx: &egui::Context, a: u8) {
        let sel: Vec<usize> = self.sel.iter().copied().collect();
        match a {
            0 => {
                if let Some(&i) = sel.first() {
                    self.open_in_paint(ctx, i);
                }
            }
            5 => {
                if let Some(&i) = sel.first() {
                    self.open_3d_doc(ctx, i);
                }
            }
            1 => {
                let all_fav = sel.iter().all(|&i| self.is_fav(i));
                for &i in &sel {
                    let u = self.cat.docs[i].uuid.clone();
                    if all_fav {
                        self.st.favorites.remove(&u);
                    } else {
                        self.st.favorites.insert(u);
                    }
                }
                self.st.save();
                self.flash(ctx, if all_fav { tr("Removed from favorites", "お気に入りから外しました", "Removido dos favoritos") } else { tr("Added to favorites", "お気に入りに追加しました", "Adicionado aos favoritos") });
            }
            2 => {
                if let Some(&i) = sel.first() {
                    self.renaming = Some((i, self.doc_name(i).to_string()));
                }
            }
            3 => {
                if let Some(&i) = sel.first() {
                    let f = self.cat.docs[i].file.clone();
                    self.reveal(ctx, f);
                }
            }
            4 => {
                if self.show_hidden {
                    for &i in &sel {
                        self.st.hidden.remove(&self.cat.docs[i].uuid);
                    }
                    self.st.save();
                    self.sel.clear();
                    self.flash(ctx, tr("Restored in Hub", "Hubに戻しました", "Restaurado no Hub"));
                } else {
                    self.hide_selected(ctx);
                }
            }
            _ => {}
        }
    }

    fn doc_card(&mut self, ui: &Ui, r: Rect, i: usize, resp: &egui::Response) {
        let ctx = ui.ctx();
        let selected = self.sel.contains(&i);
        let hv = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.14);
        let sv = ctx.animate_bool_with_time(resp.id.with("s"), selected, 0.16);
        let lift = -3.0 * hv;
        let r = r.translate(egui::vec2(0.0, lift));
        let p = ui.painter().clone();
        if hv > 0.0 {
            p.add(egui::Shadow { offset: [0, 10], blur: 26, spread: 0, color: shade(0.45 * hv) }.as_shape(r, R_CARD));
        }
        p.rect_filled(r, R_CARD, lerp(SURF1(), SURF2(), sv));
        let img = Rect::from_min_size(r.min + egui::vec2(6.0, 6.0), egui::vec2(r.width() - 12.0, r.width() * 1.22 - 12.0));
        let d = self.cat.docs[i].clone();
        p.rect_filled(img, 8, SURF2());
        let key = format!("d:{}", d.uuid);
        self.thumb_or_shimmer(ui, &key, &d.thumb, img, false, Icon::Image, egui::CornerRadius::same(8));
        // location badge
        let ext = file_ext(&d);
        let (bic, bcol, btxt) = if !ext.is_empty() { (Icon::Folder, TEXT_MID(), ext) } else if d.loc == Loc::Synced { (Icon::Cloud, OK(), tr("Cloud", "クラウド", "Nuvem")) } else { (Icon::Monitor, TEXT_MID(), tr("This PC", "このPC", "Neste PC")) };
        let bw = text_w(ui, btxt, semibold(10.5)) + 30.0;
        let br = Rect::from_min_size(img.min + egui::vec2(8.0, 8.0), egui::vec2(bw, 22.0));
        p.rect_filled(br, 11, alpha(BG0(), 0.78));
        icons::draw(&p, Pos2::new(br.left() + 12.0, br.center().y), 11.0, bic, bcol);
        p.text(Pos2::new(br.left() + 22.0, br.center().y), Align2::LEFT_CENTER, btxt, semibold(10.5), TEXT_HI());
        if self.is_fav(i) {
            let fr = Rect::from_min_size(Pos2::new(br.right() + 6.0, br.top()), Vec2::splat(22.0));
            p.circle_filled(fr.center(), 11.0, alpha(BG0(), 0.78));
            icons::draw(&p, fr.center(), 12.0, Icon::StarFill, WARN());
        }
        // selection check
        let cc = Pos2::new(img.right() - 18.0, img.top() + 18.0);
        let show_check = hv.max(sv).max(if self.sel.is_empty() { 0.0 } else { 0.6 });
        if show_check > 0.01 {
            p.circle(cc, 11.0, lerp(alpha(BG0(), 0.6 * show_check), ACCENT(), sv), Stroke::new(1.5, alpha(Color32::WHITE, 0.9 * show_check.max(sv))));
            if sv > 0.01 {
                icons::draw(&p, cc, 12.0 * (0.6 + 0.4 * sv), Icon::Check, alpha(BG0(), sv));
            }
        }
        // hover open hint
        if hv > 0.01 && !selected {
            let pr = Rect::from_center_size(Pos2::new(img.right() - 24.0, img.bottom() - 24.0), Vec2::splat(34.0));
            p.circle_filled(pr.center(), 17.0, alpha(BLUE(), hv));
            icons::draw(&p, pr.center() + egui::vec2(1.0, 0.0), 12.0, Icon::Play, alpha(Color32::WHITE, hv));
        }
        let name = self.doc_name(i).to_string();
        text_trunc(&p, Pos2::new(r.left() + 12.0, img.bottom() + 9.0), &name, semibold(13.5), TEXT_HI(), r.width() - 24.0);
        p.text(Pos2::new(r.left() + 12.0, img.bottom() + 38.0), Align2::LEFT_CENTER, format!("{} · {}", relative(&d.updated, self.now), self.doc_meta(&d)), regular(12.0), TEXT_LOW());
        let stroke = if sv > 0.0 { Stroke::new(2.0, alpha(ACCENT(), sv)) } else { Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.45), hv)) };
        p.rect_stroke(r, R_CARD, stroke, StrokeKind::Inside);
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn doc_row(&mut self, ui: &Ui, r: Rect, i: usize, resp: &egui::Response) {
        let ctx = ui.ctx();
        let selected = self.sel.contains(&i);
        let hv = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
        let sv = ctx.animate_bool_with_time(resp.id.with("s"), selected, 0.16);
        let p = ui.painter().clone();
        p.rect_filled(r.shrink2(egui::vec2(0.0, 2.0)), 10, lerp(alpha(SURF1(), 0.6 + 0.4 * hv), alpha(ACCENT(), 0.16), sv));
        if sv > 0.0 {
            p.rect_stroke(r.shrink2(egui::vec2(0.0, 2.0)), 10, Stroke::new(1.5, alpha(ACCENT(), sv)), StrokeKind::Inside);
        }
        let cc = Pos2::new(r.left() + 22.0, r.center().y);
        p.circle(cc, 9.0, lerp(SURF2(), ACCENT(), sv), Stroke::new(1.2, lerp(LINE(), ACCENT_GLOW(), sv.max(hv * 0.6))));
        if sv > 0.0 {
            icons::draw(&p, cc, 10.0, Icon::Check, BG0());
        }
        let d = self.cat.docs[i].clone();
        let th = Rect::from_min_size(Pos2::new(r.left() + 44.0, r.top() + 7.0), egui::vec2(38.0, r.height() - 14.0));
        self.thumb_or_shimmer(ui, &format!("d:{}", d.uuid), &d.thumb, th, true, Icon::Image, egui::CornerRadius::same(6));
        let x = th.right() + 14.0;
        let w = r.width() - (x - r.left());
        let name = self.doc_name(i).to_string();
        text_trunc(&p, Pos2::new(x, r.center().y - 10.0), &name, semibold(14.0), TEXT_HI(), w * 0.4);
        if self.is_fav(i) {
            icons::draw(&p, Pos2::new(x + w * 0.42, r.center().y), 13.0, Icon::StarFill, WARN());
        }
        p.text(Pos2::new(x + w * 0.46, r.center().y), Align2::LEFT_CENTER, relative(&d.updated, self.now), regular(13.0), TEXT_MID());
        p.text(Pos2::new(x + w * 0.62, r.center().y), Align2::LEFT_CENTER, self.doc_meta(&d), regular(13.0), TEXT_MID());
        let (ic, col, txt) = if d.loc == Loc::Synced { (Icon::Cloud, OK(), tr("Cloud", "クラウド", "Nuvem")) } else { (Icon::Monitor, TEXT_MID(), tr("This PC", "このPC", "Neste PC")) };
        let pill = Rect::from_min_size(Pos2::new(x + w * 0.78, r.center().y - 12.0), egui::vec2(96.0, 24.0));
        p.rect_filled(pill, 12, alpha(col, 0.12));
        icons::draw(&p, Pos2::new(pill.left() + 15.0, pill.center().y), 12.0, ic, col);
        p.text(Pos2::new(pill.left() + 28.0, pill.center().y), Align2::LEFT_CENTER, txt, semibold(11.5), col);
    }

    fn action_bar(&mut self, ctx: &egui::Context, main: Rect) {
        let n = self.sel.len();
        let k = ctx.animate_bool_with_time(Id::new("actionbar"), n > 0, 0.26);
        if k <= 0.001 {
            return;
        }
        let k = ease_out(k);
        let mut act: Option<u8> = None;
        let restoring = self.show_hidden;
        let w = 720.0;
        let pos = Pos2::new(main.center().x - w / 2.0, main.bottom() - 84.0 + (1.0 - k) * 60.0);
        egui::Area::new(Id::new("actionbar-area")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_opacity(k);
            egui::Frame::NONE
                .fill(SURF2())
                .stroke(Stroke::new(1.0, alpha(ACCENT(), 0.35)))
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .shadow(egui::Shadow { offset: [0, 14], blur: 36, spread: 0, color: shade(0.6) })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 16.0, ACCENT());
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, n.max(1).to_string(), semibold(13.0), BG0());
                        ui.label(egui::RichText::new(if n == 1 { tr("selected", "件選択", "selecionada") } else { tr("selected", "件選択", "selecionadas") }).font(regular(13.5)).color(TEXT_MID()));
                        ui.add_space(8.0);
                        if button_h(ui, Some(Icon::Play), tr("Open in Paint", "PAINTで開く", "Abrir no Paint"), Btn::Primary, 36.0).clicked() {
                            act = Some(0);
                        }
                        if button_h(ui, Some(Icon::Star), tr("Favorite", "お気に入り", "Favoritar"), Btn::Ghost, 36.0).clicked() {
                            act = Some(1);
                        }
                        ui.add_enabled_ui(n == 1, |ui| {
                            if button_h(ui, Some(Icon::Pencil), tr("Rename", "名前を変更", "Renomear"), Btn::Ghost, 36.0).clicked() {
                                act = Some(2);
                            }
                        });
                        if button_h(ui, Some(Icon::Folder), tr("Folder", "フォルダー", "Pasta"), Btn::Ghost, 36.0).clicked() {
                            act = Some(3);
                        }
                        if button_h(ui, Some(Icon::EyeOff), if restoring { tr("Restore", "戻す", "Restaurar") } else { tr("Hide", "非表示", "Ocultar") }, Btn::Danger, 36.0).clicked() {
                            act = Some(4);
                        }
                        if icon_button(ui, Icon::Close, tr("Clear selection (Esc)", "選択を解除 (Esc)", "Limpar seleção (Esc)"), 34.0).clicked() {
                            act = Some(9);
                        }
                    });
                });
        });
        match act {
            Some(9) => self.sel.clear(),
            Some(a) => self.run_action(ctx, a),
            None => {}
        }
    }

    // ================================================================ MATERIALS

    fn refilter_materials(&mut self) {
        let key = (self.mquery.to_lowercase(), self.mkind, self.mine_only);
        if key == self.mfilter_key {
            return;
        }
        let t0 = std::time::Instant::now();
        let q = &key.0;
        self.mfiltered = self
            .cat
            .materials
            .iter()
            .enumerate()
            .filter(|(_, m)| key.1.is_none_or(|k| m.kind == k) && (!key.2 || m.downloaded) && (q.is_empty() || m.search.contains(q.as_str())))
            .map(|(i, _)| i)
            .collect();
        self.msearch_us = t0.elapsed().as_secs_f64() * 1e6;
        self.mfilter_key = key;
    }

    pub fn page_materials(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refilter_materials();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("Materials", "素材", "Materiais")).font(semibold(26.0)).color(TEXT_HI()));
                ui.add_space(-6.0);
                ui.label(egui::RichText::new(tr("Installed brushes, images, 3D and poses — all searchable", "インストール済みのブラシ・画像・3D・ポーズをまとめて検索", "Pincéis, imagens, 3D e poses instalados — tudo pesquisável")).font(regular(13.5)).color(TEXT_LOW()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, Some(Icon::External), tr("Get more on Assets", "ASSETSで探す", "Baixar mais no Assets"), Btn::Secondary).clicked() {
                    self.open_url(&ctx, &web("https://assets.clip-studio.com/"));
                }
                if button(ui, Some(Icon::Cube), tr("Open 3D file", "3Dファイルを開く", "Abrir arquivo 3D"), Btn::Secondary).on_hover_text(tr(".glb, .gltf, .obj or .stl — or drop the file on the window", ".glb・.gltf・.obj・.stl（ウィンドウにドロップしても開けます）", ".glb, .gltf, .obj ou .stl — ou solte o arquivo na janela")).clicked() {
                    self.pick_model(&ctx);
                }
            });
        });
        ui.add_space(14.0);
        let full = ui.available_rect_before_wrap();
        let side_w = 220.0;
        let side = Rect::from_min_size(full.min, egui::vec2(side_w, full.height()));
        let detail_k = ease_out(ctx.animate_bool_with_time(Id::new("mdetail"), self.msel.is_some(), 0.22));
        let dw = 300.0 * detail_k;
        let main = Rect::from_min_max(Pos2::new(side.right() + 20.0, full.top()), Pos2::new(full.right() - dw - if dw > 1.0 { 16.0 } else { 0.0 }, full.bottom()));

        let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(side));
        sui.label(egui::RichText::new(tr("TYPE", "種類", "TIPO")).font(semibold(11.0)).color(TEXT_LOW()));
        let total = self.cat.materials.iter().filter(|m| !self.mine_only || m.downloaded).count();
        if list_row(&mut sui, Icon::Layers, tr("All", "すべて", "Todos"), Some(total), self.mkind.is_none(), ACCENT_GLOW()).clicked() {
            self.mkind = None;
        }
        for k in Kind::ALL {
            let n = self.cat.materials.iter().filter(|m| m.kind == k && (!self.mine_only || m.downloaded)).count();
            if n == 0 {
                continue;
            }
            if list_row(&mut sui, k.icon(), k.label(), Some(n), self.mkind == Some(k), k.tint()).clicked() {
                self.mkind = Some(k);
                self.msel = None;
            }
        }
        sui.add_space(10.0);
        sui.horizontal(|ui| {
            toggle(ui, &mut self.mine_only);
            ui.label(egui::RichText::new(tr("Only ones I downloaded", "ダウンロードしたものだけ", "Só os que eu baixei")).font(regular(13.0)).color(TEXT_MID()));
        });

        let mut mui = ui.new_child(egui::UiBuilder::new().max_rect(main));
        mui.horizontal(|ui| {
            let r = search_field(ui, &mut self.mquery, tr("Search by name or tag (e.g. leaves, ink, 3d)…", "名前やタグで検索（例：葉、ink、3d）…", "Buscar por nome ou tag (ex.: folhas, ink, 3d)…"), (main.width() - 220.0).max(240.0));
            if r.changed() {
                self.msel = None;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new(fill(tr("{} items", "{}件", "{} itens"), &[&fmt_int(self.mfiltered.len())])).font(semibold(13.0)).color(TEXT_HI()));
            ui.label(egui::RichText::new(fill(tr("in {} µs", "{} µsで検索", "em {} µs"), &[&format!("{:.0}", self.msearch_us.max(1.0))])).font(regular(12.5)).color(OK()));
        });
        mui.add_space(8.0);
        let area = mui.available_rect_before_wrap();
        let gap = 12.0;
        let tile = 150.0;
        let avail = area.width() - 12.0;
        let cols = (((avail + gap) / (tile + gap)).floor() as usize).max(1);
        let tw = (avail - gap * (cols - 1) as f32) / cols as f32;
        let row_h = tw + 50.0;
        let list = self.mfiltered.clone();
        let nrows = list.len().div_ceil(cols);
        let mut sa = mui.new_child(egui::UiBuilder::new().max_rect(area));
        sa.spacing_mut().item_spacing.y = gap;
        let mut clicked: Option<usize> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut sa, row_h, nrows, |ui, range| {
            for row in range {
                let (rr, _) = ui.allocate_exact_size(egui::vec2(avail, row_h), Sense::hover());
                for c in 0..cols {
                    let Some(&i) = list.get(row * cols + c) else { break };
                    let r = Rect::from_min_size(Pos2::new(rr.left() + c as f32 * (tw + gap), rr.top()), egui::vec2(tw, row_h));
                    let resp = ui.interact(r, Id::new(("mat", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    self.material_tile(ui, r, i, &resp);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            }
        });
        if let Some(i) = clicked {
            self.msel = if self.msel == Some(i) { None } else { Some(i) };
        }
        if dw > 1.0 {
            let dr = Rect::from_min_max(Pos2::new(full.right() - dw, full.top()), full.max);
            self.material_detail(ui, dr, detail_k);
        }
    }

    fn material_tile(&mut self, ui: &Ui, r: Rect, i: usize, resp: &egui::Response) {
        let ctx = ui.ctx();
        let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let on = self.msel == Some(i);
        let p = ui.painter().clone();
        let r = r.translate(egui::vec2(0.0, -2.0 * hv));
        p.rect_filled(r, R_CARD, if on { SURF2() } else { lerp(SURF1(), SURF2(), hv * 0.6) });
        let m = self.cat.materials[i].clone();
        let img = Rect::from_min_size(r.min + egui::vec2(6.0, 6.0), Vec2::splat(r.width() - 12.0));
        let key = format!("m:{}", m.uuid);
        match self.thumbs.get(&key, &m.thumb) {
            Some((tex, size, fade)) => {
                p.rect_filled(img, 8, Color32::from_rgb(0xEC, 0xEE, 0xF2));
                image_fit(&p, img.shrink(4.0), tex, size, false, alpha(Color32::WHITE, fade), 4);
            }
            None if self.thumbs.is_pending(&key) => shimmer(ui, img),
            None => {
                // designed placeholder: tinted tile with the kind's icon
                let col = m.kind.tint();
                p.rect_filled(img, 8, lerp(SURF2(), col, 0.10));
                p.circle_filled(img.center(), img.width() * 0.2, alpha(col, 0.14));
                icons::draw(&p, img.center(), img.width() * 0.22, m.kind.icon(), col);
            }
        }
        let kc = m.kind.tint();
        let kw = text_w(ui, m.kind.short(), semibold(10.0)) + 14.0;
        let kr = Rect::from_min_size(img.min + egui::vec2(6.0, 6.0), egui::vec2(kw, 18.0));
        p.rect_filled(kr, 9, alpha(BG0(), 0.8));
        p.text(kr.center(), Align2::CENTER_CENTER, m.kind.short(), semibold(10.0), kc);
        text_trunc(&p, Pos2::new(r.left() + 10.0, img.bottom() + 8.0), &m.name, regular(13.0), TEXT_HI(), r.width() - 20.0);
        let tags = m.tags.iter().take(2).cloned().collect::<Vec<_>>().join(" · ");
        text_trunc(&p, Pos2::new(r.left() + 10.0, img.bottom() + 26.0), &tags, regular(11.5), TEXT_LOW(), r.width() - 20.0);
        p.rect_stroke(r, R_CARD, if on { Stroke::new(2.0, ACCENT()) } else { Stroke::new(1.0, lerp(LINE(), alpha(kc, 0.5), hv)) }, StrokeKind::Inside);
    }

    fn material_detail(&mut self, ui: &mut Ui, r: Rect, k: f32) {
        let ctx = ui.ctx().clone();
        let Some(i) = self.msel else { return };
        let m = self.cat.materials[i].clone();
        let mut dui = ui.new_child(egui::UiBuilder::new().max_rect(r));
        dui.set_opacity(k);
        let p = dui.painter().clone();
        p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        let inner = r.shrink(16.0);
        let img = Rect::from_min_size(inner.min, Vec2::splat(inner.width()));
        let key = format!("m:{}", m.uuid);
        match self.thumbs.get(&key, &m.thumb) {
            Some((tex, size, _)) => {
                p.rect_filled(img, 10, Color32::from_rgb(0xEC, 0xEE, 0xF2));
                image_fit(&p, img.shrink(8.0), tex, size, false, Color32::WHITE, 6);
            }
            _ => {
                p.rect_filled(img, 10, lerp(SURF2(), m.kind.tint(), 0.1));
                icons::draw(&p, img.center(), img.width() * 0.3, m.kind.icon(), m.kind.tint());
            }
        }
        let close = Rect::from_min_size(Pos2::new(img.right() - 34.0, img.top() + 6.0), Vec2::splat(28.0));
        let cr = dui.interact(close, Id::new("mclose"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        p.circle_filled(close.center(), 14.0, alpha(BG0(), 0.8));
        icons::draw(&p, close.center(), 11.0, Icon::Close, TEXT_HI());
        if cr.clicked() {
            self.msel = None;
        }
        let mut y = img.bottom() + 14.0;
        p.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, m.kind.label().to_uppercase(), semibold(10.5), m.kind.tint());
        y += 18.0;
        let name_r = text_wrap(&p, Pos2::new(inner.left(), y), &m.name, semibold(17.0), TEXT_HI(), inner.width(), 2);
        y = name_r.bottom() + 10.0;
        let mut x = inner.left();
        for t in m.tags.iter().take(6) {
            let w = text_w(&dui, t, regular(11.5)) + 16.0;
            if x + w > inner.right() {
                x = inner.left();
                y += 28.0;
            }
            let cr = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, 22.0));
            p.rect_filled(cr, 11, SURF2());
            p.text(cr.center(), Align2::CENTER_CENTER, t, regular(11.5), TEXT_MID());
            x += w + 6.0;
        }
        y += 36.0;
        p.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, if m.downloaded { tr("Downloaded by you", "ダウンロードした素材", "Baixado por você") } else { tr("Included with Clip Studio", "CLIP STUDIOに付属", "Incluído com o Clip Studio") }, regular(12.5), TEXT_LOW());
        y += 26.0;
        let br = Rect::from_min_size(Pos2::new(inner.left(), y), egui::vec2(inner.width(), 38.0));
        let resp = dui.interact(br, Id::new("mreveal"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(&dui, br, &resp, Some(Icon::Folder), tr("Show in folder", "フォルダーで表示", "Mostrar na pasta"), Btn::Secondary);
        if resp.clicked() {
            let f = m.folder.clone();
            if self.demo || f.is_none() {
                self.flash(&ctx, tr("Demo: would open the material’s folder", "デモ：素材のフォルダーを開きます", "Demonstração: abriria a pasta do material"));
            } else if let Some(f) = f {
                let _ = std::process::Command::new("explorer").arg(f).spawn();
            }
        }
        let b2 = br.translate(egui::vec2(0.0, 46.0));
        let r2 = dui.interact(b2, Id::new("mpaint"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(&dui, b2, &r2, Some(Icon::Brush), tr("Use in Paint", "PAINTで使う", "Usar no Paint"), Btn::Primary);
        if r2.clicked() {
            self.flash(&ctx, tr("In Paint: Materials palette → drag onto the canvas", "PAINTの素材パレットからキャンバスへドラッグ", "No Paint: janela Materiais → arraste para a tela"));
        }
        let b3 = b2.translate(egui::vec2(0.0, 46.0));
        let r3 = dui.interact(b3, Id::new("m3d"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(&dui, b3, &r3, Some(Icon::Cube), tr("Preview in 3D", "3Dでプレビュー", "Ver em 3D"), Btn::Ghost);
        if r3.clicked() {
            let t = self.time(&ctx);
            let mut pv = crate::preview3d::Preview3d::new(m.name.clone(), m.kind.label(), key.clone(), m.thumb.clone(), t);
            if m.kind == Kind::ThreeD {
                match crate::model3d::primitive(&m.name) {
                    Some(model) => pv = pv.with_model(model),
                    None => pv.note = Some(tr("Thumbnail only: Clip Studio keeps this model's 3D data encrypted", "サムネイルのみ：この3DデータはCLIP STUDIOが暗号化しています", "Só a miniatura: o Clip Studio guarda os dados 3D deste modelo criptografados")),
                }
            }
            self.p3d = Some(pv);
        }
    }

    // ================================================================ ACCOUNT

    pub fn page_account(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width().min(980.0);
            ui.vertical(|ui| {
                ui.set_max_width(w);
                // profile header
                let (hr, _) = ui.allocate_exact_size(egui::vec2(w, 128.0), Sense::hover());
                let p = ui.painter().clone();
                p.rect(hr, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
                let c = Pos2::new(hr.left() + 70.0, hr.center().y);
                p.circle(c, 40.0, ACCENT_DEEP(), Stroke::new(2.0, ACCENT_GLOW()));
                icons::draw(&p, c, 34.0, Icon::User, TEXT_HI());
                p.text(Pos2::new(hr.left() + 130.0, hr.center().y - 20.0), Align2::LEFT_CENTER, tr("Your profile", "プロフィール", "Seu perfil"), semibold(24.0), TEXT_HI());
                let pl = Rect::from_min_size(Pos2::new(hr.left() + 130.0, hr.center().y + 4.0), egui::vec2(168.0, 24.0));
                p.rect_filled(pl, 12, alpha(ACCENT(), 0.16));
                p.text(pl.center(), Align2::CENTER_CENTER, "Clip Studio Paint EX · 5.2", semibold(11.5), ACCENT_GLOW());
                let er = Rect::from_min_size(Pos2::new(hr.right() - 190.0, hr.center().y - 18.0), egui::vec2(170.0, 36.0));
                let eresp = ui.interact(er, Id::new("acc-edit"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                paint_button(ui, er, &eresp, Some(Icon::External), tr("Edit profile", "プロフィールを編集", "Editar perfil"), Btn::Secondary);
                if eresp.clicked() {
                    self.open_url(&ctx, "https://www.clip-studio.com/");
                }
                ui.add_space(14.0);

                // cloud + points
                let gap = 14.0;
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, 132.0), Sense::hover());
                let a = Rect::from_min_size(row.min, egui::vec2((w - gap) / 2.0, 132.0));
                let b = Rect::from_min_max(Pos2::new(a.right() + gap, row.top()), row.max);
                for r in [a, b] {
                    p.rect(r, R_CARD, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
                }
                icons::draw(&p, a.min + egui::vec2(28.0, 30.0), 20.0, Icon::Cloud, ACCENT_GLOW());
                p.text(a.min + egui::vec2(48.0, 30.0), Align2::LEFT_CENTER, tr("Cloud", "クラウド", "Nuvem"), semibold(15.0), TEXT_HI());
                let bw = p.text(a.min + egui::vec2(18.0, 72.0), Align2::LEFT_CENTER, tr("4.66 GB", "4.66 GB", "4,66 GB"), semibold(26.0), TEXT_HI()).width();
                p.text(a.min + egui::vec2(24.0 + bw, 76.0), Align2::LEFT_CENTER, tr("of 10 GB", "/ 10 GB", "de 10 GB"), regular(13.0), TEXT_MID());
                progress(&p, Rect::from_min_size(a.min + egui::vec2(18.0, 100.0), egui::vec2(a.width() - 36.0, 8.0)), 0.466, ACCENT());
                icons::draw(&p, b.min + egui::vec2(28.0, 30.0), 20.0, Icon::Sparkle, OK());
                p.text(b.min + egui::vec2(48.0, 30.0), Align2::LEFT_CENTER, tr("Points", "ポイント", "Pontos"), semibold(15.0), TEXT_HI());
                for (k, (col, label, v)) in [(WARN(), "GOLD", "0"), (OK(), "CLIPPY", "190")].into_iter().enumerate() {
                    let x = b.left() + 18.0 + k as f32 * (b.width() / 2.0);
                    p.circle_filled(Pos2::new(x + 8.0, b.top() + 78.0), 8.0, col);
                    p.text(Pos2::new(x + 24.0, b.top() + 70.0), Align2::LEFT_CENTER, label, semibold(11.0), TEXT_LOW());
                    p.text(Pos2::new(x + 24.0, b.top() + 92.0), Align2::LEFT_CENTER, v, semibold(22.0), TEXT_HI());
                }
                ui.add_space(14.0);

                // license
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter().rect_filled(r, 10, alpha(VIOLET(), 0.16));
                        icons::draw(ui.painter(), r.center(), 18.0, Icon::Key, VIOLET());
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(tr("License and activation code", "ライセンスとアクティベーションコード", "Licença e código de ativação")).font(semibold(15.5)).color(TEXT_HI()));
                            ui.add_space(-6.0);
                            ui.label(egui::RichText::new(tr("Codes of 12–13 characters (tablets, stores, events). For a 30-digit serial number, use “I already have a license” inside Paint.", "12〜13文字のコード（タブレット・ストア・イベント）。30桁のシリアルナンバーはPAINT内の「ライセンスをお持ちの方」から入力します。", "Códigos de 12–13 caracteres (mesas digitalizadoras, lojas, eventos). Número de série de 30 dígitos: use “Eu já tenho uma licença” dentro do Paint.")).font(regular(12.5)).color(TEXT_LOW()));
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.license_code)
                                .hint_text("XXXX-XXXX-XXXX")
                                .char_limit(16)
                                .font(semibold(16.0))
                                .desired_width(260.0)
                                .margin(egui::Margin::symmetric(12, 9)),
                        );
                        let _ = r;
                        let valid = self.license_code.chars().filter(|c| c.is_ascii_alphanumeric()).count() >= 12;
                        ui.add_enabled_ui(valid, |ui| {
                            if button(ui, Some(Icon::External), tr("Activate on the official site", "公式サイトでアクティベート", "Ativar no site oficial"), Btn::Primary).clicked() {
                                self.open_url(&ctx, "https://www.clip-studio.com/");
                            }
                        });
                        if button(ui, None, tr("Manage plans", "プランを管理", "Gerenciar planos"), Btn::Ghost).clicked() {
                            self.open_url(&ctx, "https://www.clip-studio.com/");
                        }
                    });
                    ui.label(egui::RichText::new(tr("The Hub never stores or sends your code: activation happens on the official page.", "Hubはコードを保存も送信もしません。アクティベートは公式ページで行います。", "O Hub nunca guarda nem envia seu código: a ativação acontece na página oficial.")).font(regular(11.5)).color(TEXT_LOW()));
                });
                ui.add_space(14.0);

                // links
                card(ui, |ui| {
                    heading(ui, tr("Activity and community", "アクティビティとコミュニティ", "Atividade e comunidade"), None);
                    ui.add_space(4.0);
                    for (ic, label, url) in [
                        (Icon::Bubble, tr("Private messages", "メッセージ", "Mensagens privadas"), "https://www.clip-studio.com/"),
                        (Icon::Clock, "My Creative Hours", "https://www.clip-studio.com/"),
                        (Icon::Users, tr("Manage teams", "チームを管理", "Gerenciar equipes"), "https://www.clip-studio.com/"),
                        (Icon::Star, tr("Favorites on Assets and Tips", "ASSETSとTIPSのお気に入り", "Favoritos em Assets e Tips"), &web("https://assets.clip-studio.com/")),
                    ] {
                        let resp = list_row(ui, ic, label, None, false, ACCENT());
                        let rr = resp.rect;
                        icons::draw(ui.painter(), Pos2::new(rr.right() - 18.0, rr.center().y), 12.0, Icon::External, TEXT_LOW());
                        if resp.clicked() {
                            self.open_url(&ctx, url);
                        }
                    }
                });
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if button(ui, None, tr("Sign out", "ログアウト", "Sair da conta"), Btn::Danger).clicked() {
                        self.flash(&ctx, tr("Sign out in the official Clip Studio — the Hub keeps no sign-in", "ログアウトは公式のCLIP STUDIOで行います。Hubはログイン情報を持ちません", "Sair é feito no Clip Studio oficial — o Hub não guarda login"));
                    }
                    ui.label(egui::RichText::new(tr("Account data shown as a preview: the Hub does not read your credentials.", "アカウント情報はプレビューです。Hubは認証情報を読み取りません。", "Dados de conta exibidos como prévia: o Hub não lê suas credenciais.")).font(regular(11.5)).color(TEXT_LOW()));
                });
                ui.add_space(28.0);
            });
        });
    }
}

fn menu_item(ui: &mut Ui, ic: Icon, label: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(200.0), 32.0), Sense::click());
    let hv = resp.hovered();
    let p = ui.painter();
    if hv {
        p.rect_filled(r, 6, alpha(ACCENT(), 0.18));
    }
    icons::draw(p, Pos2::new(r.left() + 16.0, r.center().y), 14.0, ic, if hv { ACCENT_GLOW() } else { TEXT_MID() });
    p.text(Pos2::new(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, label, regular(13.5), TEXT_HI());
    resp
}

fn greeting(now: i64) -> String {
    let h = (now.rem_euclid(86400)) / 3600;
    match h {
        5..=11 => tr("Good morning", "おはようございます", "Bom dia"),
        12..=17 => tr("Good afternoon", "こんにちは", "Boa tarde"),
        _ => tr("Good evening", "こんばんは", "Boa noite"),
    }
    .to_string()
}

fn today_label(now: i64) -> String {
    let days = now.div_euclid(86400);
    let (_, m, d) = civil_from_days(days);
    let k = (days.rem_euclid(7)) as usize; // 1970-01-01 was a Thursday
    let mi = (m - 1) as usize;
    match lang() {
        Lang::En => {
            let wd = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"][k];
            let mo = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][mi];
            format!("{wd}, {mo} {d}")
        }
        Lang::Ja => {
            let wd = ["木", "金", "土", "日", "月", "火", "水"][k];
            format!("{m}月{d}日（{wd}）")
        }
        Lang::Pt => {
            let wd = ["quinta", "sexta", "sábado", "domingo", "segunda", "terça", "quarta"][k];
            let mo = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"][mi];
            format!("{wd}, {d} de {mo}")
        }
        // 1970-01-01 was a Thursday: k = 0 is Thursday, so Monday-first index is k + 3
        _ => table_date(true, 0, m as usize, d as u32, (k + 3) % 7).unwrap_or_default(),
    }
}

/// "CLIP" / "PSD" for files from the user's folders, empty for catalog artworks.
fn file_ext(d: &Doc) -> &'static str {
    if !d.uuid.starts_with("file:") {
        return "";
    }
    match d.file.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("psd") => "PSD",
        _ => "CLIP",
    }
}
