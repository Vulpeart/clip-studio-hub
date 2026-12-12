#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(deprecated)]
//! Clip Studio Hub — a native, read-only companion launcher (personal experiment).

mod assets;
mod data;
mod disk;
mod i18n;
mod localfiles;
mod model3d;
mod preview3d;
mod icons;
mod pages;
mod soft;
mod theme;
mod thumbs;
mod web;
mod widgets;

use data::*;
use i18n::*;
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use icons::Icon;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use theme::*;
use widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Projects,
    Materials,
    Discover,
    Account,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Coll {
    All,
    Favorites,
    Team,
    Week,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Modified,
    Name,
    Time,
}

pub struct Marquee {
    start: Pos2,
    base: HashSet<usize>,
}

pub struct App {
    cat: Catalog,
    st: HubState,
    thumbs: thumbs::Thumbs,
    demo: bool,
    now: i64,

    page: Page,
    page_at: f64,
    rail_collapsed: bool,

    // projects
    scope: usize,
    coll: Coll,
    sort: Sort,
    list_view: bool,
    tile: f32,
    query: String,
    sel: HashSet<usize>,
    anchor: Option<usize>,
    marquee: Option<Marquee>,
    renaming: Option<(usize, String)>,
    show_hidden: bool,

    // materials
    mkind: Option<Kind>,
    mquery: String,
    mine_only: bool,
    msel: Option<usize>,
    mfiltered: Vec<usize>,
    mfilter_key: (String, Option<Kind>, bool),
    msearch_us: f64,

    // overlays
    bell_open: bool,
    bell_opened_at: f64,
    note_filter: Option<NoteKind>,
    note_open: Option<usize>,
    toast: Option<(usize, f64)>,
    settings_open: bool,
    palette_open: bool,
    palette_q: String,
    palette_idx: usize,
    license_code: String,
    flash: Option<(String, f64)>,

    // metrics
    boot: Instant,
    first_frame_ms: Option<f64>,
    mem: (f64, f64),
    mem_at: f64,
    stats_rx: Option<std::sync::mpsc::Receiver<((f64, f64), usize)>>,
    threads_now: usize,
    switched: bool,
    switch_ms: Vec<f64>,
    switch_ui_ms: Vec<f64>,
    switch_pages: Vec<String>,
    frame_ms: Vec<f64>,
    damage_pct: Vec<f64>,
    cache_report: Option<disk::CacheReport>,
    cache_rx: Option<std::sync::mpsc::Receiver<disk::CacheReport>>,
    cat_rx: Option<std::sync::mpsc::Receiver<Catalog>>,

    // CLIP STUDIO ASSETS (community picks)
    pub feed: Option<web::Feed>,
    pub feed_live: bool,
    pub feed_err: Option<String>,
    feed_lang: String,
    lang_filter: String,
    pub p3d: Option<preview3d::Preview3d>,
    /// .clip / .psd files found in the user's folders, merged into the project list
    files: Vec<data::Doc>,
    pub file_info: HashMap<String, localfiles::FileInfo>,
    files_rx: Option<std::sync::mpsc::Receiver<FilesMsg>>,
    picked_folder: std::sync::Arc<Mutex<Option<PathBuf>>>,
    /// a 3D file passed on the command line ("Open with"), opened on the first frame
    pub model_arg: Option<PathBuf>,
    model_arg_done: bool,
    picked: std::sync::Arc<Mutex<Option<PathBuf>>>,
    keys_open: bool,
    web_rx: Option<std::sync::mpsc::Receiver<web::Msg>>,
    pub web_tx: Option<std::sync::mpsc::Sender<web::Msg>>,
    /// open material: id, page data once loaded, failed, opened at
    pub detail: Option<(u64, Option<web::Detail>, bool, f64)>,
    pub assets_q: String,
    pub banner: (i64, f64, i64),
    /// last time web data arrived (screenshots wait for its images to be requested)
    web_at: f64,
    /// lay out the feed's text once in an idle frame, so opening Assets is instant
    warm_text: bool,

    auto: Option<Auto>,
}

/// Scripted run used for --shot (screenshots) and --bench (metrics).
struct Auto {
    out: PathBuf,
    step: usize,
    step_at: f64,
    waiting: bool,
    rx: std::sync::mpsc::Receiver<std::sync::Arc<egui::ColorImage>>,
    tx: std::sync::mpsc::Sender<std::sync::Arc<egui::ColorImage>>,
    bench: bool,
}

const SHOTS: [&str; 12] = ["home", "projects", "projects-list", "materials", "notifications", "palette", "account", "assets", "asset-detail", "settings", "preview3d", "keys"];

// ---------------------------------------------------------------- metrics

#[repr(C)]
struct Pmc {
    cb: u32,
    faults: u32,
    peak_ws: usize,
    ws: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
}
#[link(name = "kernel32")]
extern "system" {
    fn K32GetProcessMemoryInfo(h: isize, p: *mut Pmc, cb: u32) -> i32;
    fn GetCurrentProcess() -> isize;
}
#[repr(C)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    tid: u32,
    owner: u32,
    base: i32,
    delta: i32,
    flags: u32,
}
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Thread32First(h: isize, e: *mut ThreadEntry) -> i32;
    fn Thread32Next(h: isize, e: *mut ThreadEntry) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    base: i32,
    flags: u32,
    exe: [u16; 260],
}
extern "system" {
    fn Process32FirstW(h: isize, e: *mut ProcessEntry) -> i32;
    fn Process32NextW(h: isize, e: *mut ProcessEntry) -> i32;
}

/// Whether Clip Studio Paint is running: one process snapshot, no handles kept.
pub fn paint_running() -> bool {
    let mut found = false;
    unsafe {
        let snap = CreateToolhelp32Snapshot(2, 0);
        if snap == -1 {
            return false;
        }
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = std::mem::size_of::<ProcessEntry>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 && !found {
            let n = e.exe.iter().position(|&c| c == 0).unwrap_or(260);
            found = String::from_utf16_lossy(&e.exe[..n]).eq_ignore_ascii_case("CLIPStudioPaint.exe");
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    found
}

/// Polls `paint_running` every 3 s on its own thread; repaints only when the answer changes.
static PAINT_UP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2); // 2 = not checked yet
fn start_paint_watch(ctx: &egui::Context) {
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("paint-watch".into()).stack_size(64 * 1024).spawn(move || loop {
        let up = paint_running() as u8;
        if PAINT_UP.swap(up, std::sync::atomic::Ordering::Relaxed) != up {
            ctx.request_repaint();
        }
        std::thread::sleep(Duration::from_secs(3));
    });
}

enum FilesMsg {
    Docs(Vec<data::Doc>),
    Info(String, localfiles::FileInfo),
    Done,
}

/// Threads that belong to this process right now.
pub fn thread_count() -> usize {
    let pid = std::process::id();
    let mut n = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(4, 0);
        if snap == -1 {
            return 0;
        }
        let mut e: ThreadEntry = std::mem::zeroed();
        e.size = std::mem::size_of::<ThreadEntry>() as u32;
        let mut ok = Thread32First(snap, &mut e);
        while ok != 0 {
            if e.owner == pid {
                n += 1;
            }
            ok = Thread32Next(snap, &mut e);
        }
        CloseHandle(snap);
    }
    n
}

pub fn memory_mb() -> (f64, f64) {
    unsafe {
        let mut m: Pmc = std::mem::zeroed();
        m.cb = std::mem::size_of::<Pmc>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) != 0 {
            return (m.ws as f64 / 1048576.0, m.private as f64 / 1048576.0);
        }
    }
    (0.0, 0.0)
}

// ---------------------------------------------------------------- app

impl App {
    fn new(ctx: &egui::Context, demo: bool, auto: Option<(PathBuf, bool)>, boot: Instant) -> Self {
        apply_style(ctx);
        let (cat, demo) = if demo {
            (load_demo(), true)
        } else {
            match load_real() {
                Ok(c) => (c, false),
                Err(_) => (load_demo(), true),
            }
        };
        let mut st = HubState::load();
        if auto.is_some() {
            st = HubState::default();
        }
        set_lang(st.lang.unwrap_or_else(system_lang));
        install_fonts(ctx);
        if auto.is_none() {
            start_paint_watch(ctx);
        }
        set_dark(match st.theme {
            1 => false,
            2 => true,
            _ => system_dark(),
        });
        apply_style(ctx);
        let mut cat = cat;
        for (i, n) in cat.notes.iter_mut().enumerate() {
            if st.read_notes.contains(&i.to_string()) {
                n.unread = false;
            }
        }
        let now = now_local_secs(demo);
        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = Self {
            thumbs: thumbs::Thumbs::new(ctx),
            cat,
            st,
            demo,
            now,
            page: Page::Home,
            page_at: 0.0,
            rail_collapsed: false,
            scope: 0,
            coll: Coll::All,
            sort: Sort::Modified,
            list_view: false,
            tile: 176.0,
            query: String::new(),
            sel: HashSet::new(),
            anchor: None,
            marquee: None,
            renaming: None,
            show_hidden: false,
            mkind: None,
            mquery: String::new(),
            mine_only: false,
            msel: None,
            mfiltered: vec![],
            mfilter_key: ("\u{0}".into(), None, false),
            msearch_us: 0.0,
            bell_open: false,
            bell_opened_at: 0.0,
            note_filter: None,
            note_open: None,
            toast: None,
            settings_open: false,
            palette_open: false,
            palette_q: String::new(),
            palette_idx: 0,
            license_code: String::new(),
            flash: None,
            boot,
            first_frame_ms: None,
            mem: (0.0, 0.0),
            mem_at: -10.0,
            stats_rx: None,
            threads_now: 0,
            switched: false,
            switch_ms: vec![],
            switch_ui_ms: vec![],
            switch_pages: vec![],
            frame_ms: vec![],
            damage_pct: vec![],
            cache_report: None,
            cache_rx: None,
            cat_rx: None,
            feed: None,
            feed_live: false,
            feed_err: None,
            feed_lang: String::new(),
            lang_filter: String::new(),
            p3d: None,
            files: vec![],
            file_info: HashMap::new(),
            files_rx: None,
            picked_folder: Default::default(),
            model_arg: None,
            model_arg_done: false,
            picked: Default::default(),
            keys_open: false,
            web_rx: None,
            web_tx: None,
            detail: None,
            assets_q: String::new(),
            banner: (0, 0.0, 0),
            web_at: 0.0,
            warm_text: false,
            auto: auto.map(|(out, bench)| Auto { out, step: 0, step_at: 0.0, waiting: false, rx, tx, bench }),
        };
        if app.auto.is_none() && !app.demo {
            let (tx, rx) = std::sync::mpsc::channel();
            disk::watch_catalogs(tx, ctx.clone());
            app.cat_rx = Some(rx);
        }
        if app.auto.is_none() {
            if let Some(i) = app.cat.notes.iter().position(|n| n.unread) {
                app.toast = Some((i, 0.9));
            }
        }
        if !app.demo {
            // first run: suggest D:\ when it exists (the usual place for an artwork drive)
            if !app.st.folders_chosen {
                app.st.folders_chosen = true;
                if std::path::Path::new("D:\\").is_dir() {
                    app.st.folders.push("D:\\".into());
                }
                // capture runs use a blank state and must not overwrite the user's settings
                if app.auto.is_none() {
                    app.st.save();
                }
            }
            app.scan_folders(ctx);
        }
        app
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, t: u8) {
        self.st.theme = t;
        set_dark(match t {
            1 => false,
            2 => true,
            _ => system_dark(),
        });
        apply_style(ctx);
        self.st.save();
        ctx.request_repaint();
    }

    fn time(&self, ctx: &egui::Context) -> f64 {
        ctx.input(|i| i.time)
    }

    fn go(&mut self, ctx: &egui::Context, p: Page) {
        if self.page != p {
            self.page = p;
            self.switched = true;
            self.page_at = self.time(ctx);
        }
    }

    fn unread(&self) -> usize {
        self.cat.notes.iter().filter(|n| n.unread).count()
    }

    pub fn doc_name(&self, i: usize) -> &str {
        let d = &self.cat.docs[i];
        self.st.aliases.get(&d.uuid).map(String::as_str).unwrap_or(&d.name)
    }
    pub fn is_fav(&self, i: usize) -> bool {
        let d = &self.cat.docs[i];
        d.favorite || self.st.favorites.contains(&d.uuid)
    }

    pub fn flash(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.flash = Some((msg.into(), self.time(ctx)));
    }

    pub fn open_in_paint(&mut self, ctx: &egui::Context, i: usize) {
        let name = self.doc_name(i).to_string();
        if self.demo {
            self.flash(ctx, fill(tr("Demo: would open “{}” in Clip Studio Paint", "デモ：CLIP STUDIO PAINTで「{}」を開きます", "Demonstração: abriria “{}” no Clip Studio Paint"), &[&name]));
            return;
        }
        match (paint_exe(), self.cat.docs[i].file.clone()) {
            (Some(exe), Some(file)) if file.exists() => {
                let _ = std::process::Command::new(exe).arg(file).spawn();
                self.flash(ctx, fill(tr("Opening “{}” in Clip Studio Paint…", "CLIP STUDIO PAINTで「{}」を開いています…", "Abrindo “{}” no Clip Studio Paint…"), &[&name]));
            }
            (Some(exe), _) => {
                let _ = std::process::Command::new(exe).spawn();
                self.flash(ctx, fill(tr("“{}” is not on this PC — opening Paint", "「{}」はこのPCにありません。PAINTを開きます", "“{}” não está neste PC — abrindo o Paint"), &[&name]));
            }
            (None, _) => self.flash(ctx, tr("Clip Studio Paint not found", "CLIP STUDIO PAINTが見つかりません", "Clip Studio Paint não encontrado")),
        }
    }

    pub fn new_canvas(&mut self, ctx: &egui::Context) {
        if self.demo {
            self.flash(ctx, tr("Demo: would open Clip Studio Paint with a new canvas", "デモ：CLIP STUDIO PAINTで新規キャンバスを開きます", "Demonstração: abriria o Clip Studio Paint para uma nova tela"));
            return;
        }
        if let Some(exe) = paint_exe() {
            let _ = std::process::Command::new(exe).spawn();
            self.flash(ctx, tr("Opening Clip Studio Paint…", "CLIP STUDIO PAINTを開いています…", "Abrindo o Clip Studio Paint…"));
        }
    }

    pub fn reveal(&mut self, ctx: &egui::Context, path: Option<PathBuf>) {
        use std::os::windows::process::CommandExt;
        match path {
            Some(p) if !self.demo && p.exists() => {
                let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
            }
            _ => self.flash(ctx, tr("File not available on this PC", "このPCにファイルがありません", "Arquivo indisponível neste PC")),
        }
    }

    pub fn open_url(&mut self, ctx: &egui::Context, url: &str) {
        if self.auto.is_none() {
            let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
        }
        self.flash(ctx, tr("Opening in your browser…", "ブラウザで開いています…", "Abrindo no navegador…"));
    }

    // ------------------------------------------------------------ top bar

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        // the whole bar drags the window; widgets drawn later sit on top
        let drag = ui.interact(rect, Id::new("titlebar"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        let p = ui.painter().clone();
        p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE()));

        // logo
        let logo = Rect::from_center_size(Pos2::new(rect.left() + 34.0, rect.center().y), Vec2::splat(30.0));
        logo_mark(&p, logo);
        p.text(Pos2::new(logo.right() + 12.0, rect.center().y - 1.0), Align2::LEFT_CENTER, "Clip Studio", semibold(15.0), TEXT_HI());
        let hub = Rect::from_min_size(Pos2::new(logo.right() + 102.0, rect.center().y - 9.0), egui::vec2(34.0, 18.0));
        p.rect(hub, 9, alpha(ACCENT(), 0.15), Stroke::new(1.0, alpha(ACCENT(), 0.5)), StrokeKind::Inside);
        p.text(hub.center(), Align2::CENTER_CENTER, "HUB", semibold(10.0), ACCENT_GLOW());

        // command search
        // responsive: the cloud / points pills give way first, then the search shrinks
        let wide = rect.width() >= 1300.0;
        let (left_edge, right_edge) = (rect.left() + 236.0, rect.right() - if wide { 740.0 } else { 350.0 });
        let sw = (rect.width() * 0.34).clamp(200.0, 520.0).min(right_edge - left_edge);
        let cx = (rect.center().x - 40.0).min(right_edge - sw / 2.0).max(left_edge + sw / 2.0);
        let srect = Rect::from_center_size(Pos2::new(cx, rect.center().y), egui::vec2(sw, 36.0));
        let sresp = ui.interact(srect, Id::new("cmdk"), Sense::click()).on_hover_cursor(CursorIcon::Text);
        let h = ctx.animate_bool_with_time(sresp.id, sresp.hovered(), 0.12);
        p.rect(srect, 10, lerp(SURF1(), SURF2(), h), Stroke::new(1.0, lerp(LINE(), alpha(ACCENT(), 0.5), h)), StrokeKind::Inside);
        icons::draw(&p, Pos2::new(srect.left() + 20.0, srect.center().y), 15.0, Icon::Search, TEXT_LOW());
        text_trunc(&p, Pos2::new(srect.left() + 38.0, srect.center().y - 9.0), tr("Search artwork, materials, commands…", "作品・素材・コマンドを検索…", "Buscar obras, materiais, comandos…"), regular(13.5), TEXT_LOW(), sw - 110.0);
        kbd(&p, Pos2::new(srect.right() - 8.0, srect.center().y), "Ctrl K");
        if sresp.clicked() {
            self.palette_open = true;
            self.palette_q.clear();
        }

        // right cluster (laid out right→left)
        let mut x = rect.right() - 8.0;
        let mut slot = |w: f32| {
            x -= w;
            let r = Rect::from_min_size(Pos2::new(x, rect.center().y - 18.0), egui::vec2(w, 36.0));
            x -= 6.0;
            r
        };
        // window controls
        for (ic, id) in [(Icon::Close, "close"), (Icon::Maximize, "max"), (Icon::Minimize, "min")] {
            let r = slot(40.0);
            let resp = ui.interact(r, Id::new(("win", id)), Sense::click());
            let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.1);
            let bg = if id == "close" { alpha(DANGER(), hv) } else { alpha(SURF3(), hv) };
            p.rect_filled(r, 8, bg);
            icons::draw(&p, r.center(), 13.0, ic, if id == "close" { lerp(TEXT_MID(), Color32::WHITE, hv) } else { TEXT_MID() });
            if resp.clicked() {
                match id {
                    "close" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    "max" => {
                        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max))
                    }
                    _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                }
            }
        }
        let sep = slot(1.0);
        p.line_segment([Pos2::new(sep.center().x, rect.center().y - 12.0), Pos2::new(sep.center().x, rect.center().y + 12.0)], Stroke::new(1.0, LINE()));
        // avatar
        let ar = slot(36.0);
        let aresp = ui.interact(ar, Id::new("avatar"), Sense::click()).on_hover_text(tr("Account & license", "アカウントとライセンス", "Conta e licença")).on_hover_cursor(CursorIcon::PointingHand);
        p.circle(ar.center(), 15.0, ACCENT_DEEP(), Stroke::new(if aresp.hovered() { 2.0 } else { 1.0 }, ACCENT_GLOW()));
        icons::draw(&p, ar.center(), 15.0, Icon::User, TEXT_HI());
        if aresp.clicked() {
            self.go(&ctx, Page::Account);
        }
        // settings
        let gr = slot(36.0);
        let gresp = ui.interact(gr, Id::new("gear"), Sense::click()).on_hover_text(tr("Settings", "設定", "Configurações")).on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(gr, 8, alpha(SURF3(), ctx.animate_bool_with_time(gresp.id, gresp.hovered(), 0.1)));
        icons::draw(&p, gr.center(), 18.0, Icon::Gear, TEXT_MID());
        if gresp.clicked() {
            self.settings_open = true;
        }
        // bell
        let br = slot(36.0);
        let bresp = ui.interact(br, Id::new("bell"), Sense::click()).on_hover_text(tr("Notifications", "お知らせ", "Notificações")).on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(br, 8, alpha(SURF3(), ctx.animate_bool_with_time(bresp.id, bresp.hovered() || self.bell_open, 0.1)));
        let t = self.time(&ctx);
        let unread = self.unread();
        let shake = if unread > 0 && self.auto.is_none() {
            let k = ((t - 1.0) % 6.0) as f32;
            if (0.0..0.6).contains(&k) {
                ctx.request_repaint();
                (k * 40.0).sin() * 2.2 * (1.0 - k / 0.6)
            } else {
                ctx.request_repaint_after_secs(0.5);
                0.0
            }
        } else {
            0.0
        };
        icons::draw(&p, br.center() + egui::vec2(shake, 0.0), 18.0, Icon::Bell, if self.bell_open { ACCENT_GLOW() } else { TEXT_MID() });
        if unread > 0 {
            badge_dot(&p, br.center() + egui::vec2(9.0, -9.0), unread);
        }
        if bresp.clicked() {
            self.bell_open = !self.bell_open;
            self.bell_opened_at = t;
            self.toast = None;
        }
        // shortcuts
        let kr = slot(36.0);
        let kresp = ui.interact(kr, Id::new("keys"), Sense::click()).on_hover_text(tr("Keyboard shortcuts (F1)", "キーボードショートカット (F1)", "Atalhos de teclado (F1)")).on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(kr, 8, alpha(SURF3(), ctx.animate_bool_with_time(kresp.id, kresp.hovered() || self.keys_open, 0.1)));
        icons::draw(&p, kr.center(), 18.0, Icon::Key, if self.keys_open { TEXT_HI() } else { TEXT_MID() });
        if kresp.clicked() {
            self.keys_open = !self.keys_open;
        }
        if !wide {
            return;
        }
        // Clip Studio Paint status: open or closed, live
        let up = PAINT_UP.load(std::sync::atomic::Ordering::Relaxed);
        if up != 2 || self.demo {
            let up = up == 1;
            let label = if up { tr("Paint open", "PAINT起動中", "Paint aberto") } else { tr("Paint closed", "PAINT未起動", "Paint fechado") };
            let lw = text_w(ui, label, semibold(12.0));
            let pr = slot(lw + 40.0);
            let presp = ui
                .interact(pr, Id::new("paint-hud"), Sense::click())
                .on_hover_text(if up { tr("Clip Studio Paint is running", "CLIP STUDIO PAINTが起動しています", "O Clip Studio Paint está aberto") } else { tr("Click to open Clip Studio Paint", "クリックでCLIP STUDIO PAINTを開く", "Clique para abrir o Clip Studio Paint") })
                .on_hover_cursor(if up { CursorIcon::Default } else { CursorIcon::PointingHand });
            let hv = ctx.animate_bool_with_time(presp.id, presp.hovered() && !up, 0.1);
            p.rect(pr, 18, lerp(SURF1(), SURF2(), hv), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let dot = Pos2::new(pr.left() + 17.0, pr.center().y);
            if up {
                // slow breathing ring, then sleep: costs one repaint every 50 ms only while visible
                let k = ((t * 0.8) % 1.0) as f32;
                p.circle_stroke(dot, 4.0 + 6.0 * k, Stroke::new(1.5, alpha(ACCENT(), 0.5 * (1.0 - k))));
                p.circle_filled(dot, 4.0, ACCENT());
                if !self.st.reduce_motion && self.auto.is_none() {
                    ctx.request_repaint_after_secs(0.05);
                }
            } else {
                p.circle_stroke(dot, 4.0, Stroke::new(1.5, TEXT_LOW()));
            }
            p.text(Pos2::new(pr.left() + 28.0, pr.center().y), Align2::LEFT_CENTER, label, semibold(12.0), if up { TEXT_HI() } else { TEXT_MID() });
            if presp.clicked() && !up {
                self.new_canvas(&ctx);
            }
        }
        // points pill
        let pr = slot(112.0);
        p.rect(pr, 18, SURF1(), Stroke::new(1.0, LINE()), StrokeKind::Inside);
        p.circle_filled(Pos2::new(pr.left() + 18.0, pr.center().y), 6.0, WARN());
        p.text(Pos2::new(pr.left() + 30.0, pr.center().y), Align2::LEFT_CENTER, "0", semibold(12.5), TEXT_HI());
        p.line_segment([Pos2::new(pr.center().x - 4.0, pr.top() + 9.0), Pos2::new(pr.center().x - 4.0, pr.bottom() - 9.0)], Stroke::new(1.0, LINE()));
        icons::draw(&p, Pos2::new(pr.center().x + 12.0, pr.center().y), 13.0, Icon::Sparkle, OK());
        p.text(Pos2::new(pr.center().x + 24.0, pr.center().y), Align2::LEFT_CENTER, "190", semibold(12.5), TEXT_HI());
        ui.interact(pr, Id::new("points"), Sense::hover()).on_hover_text("GOLD 0 · CLIPPY 190");
        // cloud pill
        let cr = slot(150.0);
        let cresp = ui.interact(cr, Id::new("cloudpill"), Sense::click()).on_hover_text(tr("Cloud: 4.66 GB of 10 GB", "クラウド：4.66 GB / 10 GB", "Nuvem: 4,66 GB de 10 GB")).on_hover_cursor(CursorIcon::PointingHand);
        p.rect(cr, 18, SURF1(), Stroke::new(1.0, if cresp.hovered() { alpha(ACCENT(), 0.5) } else { LINE() }), StrokeKind::Inside);
        icons::draw(&p, Pos2::new(cr.left() + 20.0, cr.center().y), 16.0, Icon::Cloud, ACCENT_GLOW());
        p.text(Pos2::new(cr.left() + 36.0, cr.center().y - 6.0), Align2::LEFT_CENTER, tr("4.66 / 10 GB", "4.66 / 10 GB", "4,66 / 10 GB"), semibold(11.5), TEXT_HI());
        progress(&p, Rect::from_min_size(Pos2::new(cr.left() + 36.0, cr.center().y + 6.0), egui::vec2(100.0, 4.0)), 0.466, ACCENT());
        if cresp.clicked() {
            self.go(&ctx, Page::Account);
        }
    }

    // ------------------------------------------------------------ rail

    fn rail(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let collapsed = self.rail_collapsed || ui.ctx().content_rect().width() < 1180.0;
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, LINE()));
        let inner = rect.shrink2(egui::vec2(12.0, 14.0));
        let mut y = inner.top();

        // primary action
        let nr = Rect::from_min_size(Pos2::new(inner.left(), y), egui::vec2(inner.width(), 42.0));
        let nresp = ui.interact(nr, Id::new("newcanvas"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_button(ui, nr, &nresp, Some(Icon::Plus), if collapsed { "" } else { tr("New canvas", "新規キャンバス", "Nova tela") }, Btn::Primary);
        if nresp.clicked() {
            self.new_canvas(&ctx);
        }
        y += 58.0;

        let items: [(Page, Icon, &str, Option<usize>); 4] = [
            (Page::Home, Icon::Home, tr("Home", "ホーム", "Início"), None),
            (Page::Projects, Icon::Grid, tr("Projects", "プロジェクト", "Projetos"), Some(self.cat.docs.len())),
            (Page::Materials, Icon::Shapes, tr("Materials", "素材", "Materiais"), Some(self.cat.materials.len())),
            (Page::Discover, Icon::Compass, tr("Assets", "素材を探す", "Assets"), None),
        ];
        let label_col = |p: &egui::Painter, y: f32, text: &str| {
            if !collapsed {
                p.text(Pos2::new(inner.left() + 10.0, y), Align2::LEFT_CENTER, text, semibold(11.0), TEXT_LOW());
            }
        };
        label_col(&p, y + 6.0, tr("NAVIGATE", "メニュー", "NAVEGAR"));
        y += 20.0;
        let mut rows = vec![];
        for (pg, ic, label, count) in items {
            rows.push((Rect::from_min_size(Pos2::new(inner.left(), y), egui::vec2(inner.width(), 40.0)), pg, ic, label, count));
            y += 44.0;
        }
        let bottom_items: [(Page, Icon, &str); 1] = [(Page::Account, Icon::User, tr("Account & license", "アカウントとライセンス", "Conta e licença"))];
        let mut by = inner.bottom() - 44.0 * 3.0;
        for (pg, ic, label) in bottom_items {
            rows.push((Rect::from_min_size(Pos2::new(inner.left(), by), egui::vec2(inner.width(), 40.0)), pg, ic, label, None));
            by += 44.0;
        }
        // sliding selection pill
        if let Some((r, ..)) = rows.iter().find(|r| r.1 == self.page) {
            let ty = ctx.animate_value_with_time(Id::new("rail-sel"), r.top(), 0.24);
            let sel = Rect::from_min_size(Pos2::new(r.left(), ty), r.size());
            p.rect_filled(sel, 10, alpha(ACCENT(), 0.14));
            p.rect_filled(Rect::from_min_size(Pos2::new(sel.left() - 12.0, sel.top() + 10.0), egui::vec2(3.0, 20.0)), 2, ACCENT());
        }
        for (r, pg, ic, label, count) in rows {
            let resp = ui.interact(r, Id::new(("nav", label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let resp = if collapsed { resp.on_hover_text(label) } else { resp };
            let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            let on = self.page == pg;
            if !on {
                p.rect_filled(r, 10, alpha(SURF2(), hv));
            }
            let col = if on { TEXT_HI() } else { lerp(TEXT_MID(), TEXT_HI(), hv) };
            let ix = if collapsed { r.center().x } else { r.left() + 22.0 };
            icons::draw(&p, Pos2::new(ix + hv * 1.5, r.center().y), 18.0, ic, if on { ACCENT_GLOW() } else { col });
            if !collapsed {
                p.text(Pos2::new(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, label, if on { semibold(14.0) } else { regular(14.0) }, col);
                if let Some(n) = count {
                    p.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, fmt_int(n), regular(12.0), TEXT_LOW());
                }
            }
            if resp.clicked() {
                self.go(&ctx, pg);
            }
        }
        // settings + collapse
        let sr = Rect::from_min_size(Pos2::new(inner.left(), by), egui::vec2(inner.width(), 40.0));
        let sresp = ui.interact(sr, Id::new("nav-settings"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hv = ctx.animate_bool_with_time(sresp.id, sresp.hovered(), 0.12);
        p.rect_filled(sr, 10, alpha(SURF2(), hv));
        let ix = if collapsed { sr.center().x } else { sr.left() + 22.0 };
        icons::draw(&p, Pos2::new(ix, sr.center().y), 18.0, Icon::Gear, lerp(TEXT_MID(), TEXT_HI(), hv));
        if !collapsed {
            p.text(Pos2::new(sr.left() + 44.0, sr.center().y), Align2::LEFT_CENTER, tr("Settings", "設定", "Configurações"), regular(14.0), lerp(TEXT_MID(), TEXT_HI(), hv));
        }
        if sresp.clicked() {
            self.settings_open = true;
        }
        by += 44.0;
        let cr = Rect::from_min_size(Pos2::new(inner.left(), by), egui::vec2(inner.width(), 40.0));
        let cresp = ui.interact(cr, Id::new("nav-collapse"), Sense::click()).on_hover_text(if collapsed { "Expandir" } else { "Recolher" });
        let hv = ctx.animate_bool_with_time(cresp.id, cresp.hovered(), 0.12);
        p.rect_filled(cr, 10, alpha(SURF2(), hv));
        icons::draw(&p, Pos2::new(if collapsed { cr.center().x } else { cr.left() + 22.0 }, cr.center().y), 18.0, Icon::Menu, TEXT_LOW());
        if !collapsed {
            p.text(Pos2::new(cr.left() + 44.0, cr.center().y), Align2::LEFT_CENTER, tr("Collapse menu", "メニューを折りたたむ", "Recolher menu"), regular(13.0), TEXT_LOW());
        }
        if cresp.clicked() {
            self.rail_collapsed = !self.rail_collapsed;
        }
        // separator above bottom group
        let sy = inner.bottom() - 44.0 * 3.0 - 10.0;
        p.line_segment([Pos2::new(inner.left(), sy), Pos2::new(inner.right(), sy)], Stroke::new(1.0, LINE()));
    }

    // ------------------------------------------------------------ overlays

    fn overlays(&mut self, ctx: &egui::Context) {
        self.model_inputs(ctx);
        let t = self.time(ctx);
        let screen = ctx.content_rect();
        let motion = if self.st.reduce_motion { 0.0 } else { 1.0 };

        // startup toast
        if let Some((i, at)) = self.toast {
            let age = (t - at) as f32;
            if age > 0.0 {
                let k = ease_out((age / 0.35).min(1.0));
                let out = ((age - 9.0) / 0.3).clamp(0.0, 1.0);
                let a = (k - out).max(0.0);
                let w = 360.0;
                let pos = Pos2::new(screen.right() - w - 20.0 + (1.0 - a) * 40.0 * motion, 70.0);
                let note = self.cat.notes[i].clone();
                let mut action = 0;
                egui::Area::new(Id::new("toast")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
                    ui.set_opacity(a);
                    egui::Frame::NONE
                        .fill(SURF1())
                        .stroke(Stroke::new(1.0, alpha(ACCENT(), 0.45)))
                        .corner_radius(14)
                        .shadow(egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: shade(0.5) })
                        .inner_margin(16)
                        .show(ui, |ui| {
                            ui.set_width(w - 32.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                                ui.painter().rect_filled(r, 10, alpha(ACCENT(), 0.18));
                                icons::draw(ui.painter(), r.center(), 17.0, Icon::Sparkle, ACCENT_GLOW());
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(tr("UPDATE AVAILABLE", "アップデートがあります", "ATUALIZAÇÃO DISPONÍVEL")).font(semibold(10.5)).color(BLUE()));
                                    ui.add_space(-6.0);
                                    ui.label(egui::RichText::new(note.title()).font(semibold(14.5)).color(TEXT_HI()));
                                });
                            });
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(note.summary()).font(regular(12.5)).color(TEXT_MID()));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if button_h(ui, None, tr("See what’s new", "変更点を見る", "Ver o que mudou"), Btn::Primary, 32.0).clicked() {
                                    action = 1;
                                }
                                if button_h(ui, None, tr("Later", "あとで", "Depois"), Btn::Ghost, 32.0).clicked() {
                                    action = 2;
                                }
                            });
                        });
                });
                if action == 1 {
                    self.bell_open = true;
                    self.bell_opened_at = t;
                    self.note_open = Some(i);
                    self.toast = None;
                } else if action == 2 || a <= 0.0 && age > 9.0 {
                    self.toast = None;
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after_secs(-age);
            }
        }

        if self.bell_open {
            self.notification_panel(ctx, t, screen, motion);
        }

        // flash snackbar
        if let Some((msg, at)) = self.flash.clone() {
            let age = (t - at) as f32;
            if age > 3.0 {
                self.flash = None;
            } else {
                let a = (age / 0.2).min(1.0) * (1.0 - ((age - 2.6) / 0.4).clamp(0.0, 1.0));
                egui::Area::new(Id::new("flash"))
                    .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -26.0 + (1.0 - a) * 16.0 * motion))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        ui.set_opacity(a);
                        egui::Frame::NONE.fill(SURF3()).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, LINE())).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                icons::draw(ui.painter(), r.center(), 14.0, Icon::Check, OK());
                                ui.label(egui::RichText::new(msg).font(regular(13.5)).color(TEXT_HI()));
                            });
                        });
                    });
                ctx.request_repaint();
            }
        }

        if self.settings_open {
            self.settings_modal(ctx);
        }
        if self.p3d.is_some() {
            self.preview3d_modal(ctx);
        }
        if self.keys_open {
            self.keys_modal(ctx);
        }
        if self.palette_open {
            self.palette(ctx);
        }
        if let Some((i, mut name)) = self.renaming.take() {
            let mut keep = true;
            let modal = egui::Modal::new(Id::new("rename")).frame(modal_frame()).show(ctx, |ui| {
                ui.set_width(380.0);
                heading(ui, tr("Rename in Hub", "Hubで名前を変更", "Renomear no Hub"), Some(tr("Only the name shown here changes — the .clip file stays the same.", "ここに表示される名前だけが変わります。.clipファイルはそのままです。", "Só o nome exibido aqui muda — o arquivo .clip continua igual.")));
                ui.add_space(8.0);
                let r = ui.add(egui::TextEdit::singleline(&mut name).font(regular(15.0)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 8)));
                r.request_focus();
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if button(ui, Some(Icon::Check), tr("Save", "保存", "Salvar"), Btn::Primary).clicked() || enter {
                        let uuid = self.cat.docs[i].uuid.clone();
                        if name.trim().is_empty() || name == self.cat.docs[i].name {
                            self.st.aliases.remove(&uuid);
                        } else {
                            self.st.aliases.insert(uuid, name.trim().to_string());
                        }
                        self.st.save();
                        keep = false;
                    }
                    if button(ui, None, tr("Cancel", "キャンセル", "Cancelar"), Btn::Ghost).clicked() {
                        keep = false;
                    }
                });
            });
            if modal.should_close() {
                keep = false;
            }
            if keep {
                self.renaming = Some((i, name));
            }
        }
    }

    fn notification_panel(&mut self, ctx: &egui::Context, t: f64, screen: Rect, motion: f32) {
        let age = ((t - self.bell_opened_at) as f32 / 0.22).min(1.0);
        let k = ease_out(age);
        if age < 1.0 {
            ctx.request_repaint();
        }
        let w = 400.0;
        let pos = Pos2::new(screen.right() - w - 150.0, 62.0 - (1.0 - k) * 10.0 * motion);
        let mut close = false;
        let area = egui::Area::new(Id::new("bellpanel")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.set_opacity(k);
            egui::Frame::NONE
                .fill(SURF1())
                .stroke(Stroke::new(1.0, LINE()))
                .corner_radius(14)
                .shadow(egui::Shadow { offset: [0, 16], blur: 40, spread: 0, color: shade(0.6) })
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(w - 32.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Notifications", "お知らせ", "Notificações")).font(semibold(16.0)).color(TEXT_HI()));
                        let n = self.unread();
                        if n > 0 {
                            ui.label(egui::RichText::new(fill(tr("{} new", "{}件の新着", "{} novas"), &[&n])).font(regular(12.0)).color(BLUE()));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Close, tr("Close", "閉じる", "Fechar"), 28.0).clicked() {
                                close = true;
                            }
                            if n > 0 && ui.add(egui::Label::new(egui::RichText::new(tr("Mark all as read", "すべて既読にする", "Marcar como lidas")).font(regular(12.5)).color(BLUE())).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                for (i, nn) in self.cat.notes.iter_mut().enumerate() {
                                    nn.unread = false;
                                    self.st.read_notes.insert(i.to_string());
                                }
                                self.st.save();
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        for (lbl, f) in [(tr("All", "すべて", "Tudo"), None), (tr("Updates", "アップデート", "Atualizações"), Some(NoteKind::Update)), (tr("Events", "イベント", "Eventos"), Some(NoteKind::Event)), (tr("Materials", "素材", "Materiais"), Some(NoteKind::Materials))] {
                            if chip(ui, lbl, self.note_filter == f).clicked() {
                                self.note_filter = f;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    let notes: Vec<(usize, Note)> = self.cat.notes.iter().cloned().enumerate().filter(|(_, n)| self.note_filter.is_none_or(|f| n.kind == f)).collect();
                    for (i, n) in notes {
                        let open = self.note_open == Some(i);
                        let resp = note_row(ui, &n, open);
                        if resp.clicked() {
                            self.note_open = if open { None } else { Some(i) };
                            if self.cat.notes[i].unread {
                                self.cat.notes[i].unread = false;
                                self.st.read_notes.insert(i.to_string());
                                self.st.save();
                            }
                        }
                        if open {
                            ui.horizontal(|ui| {
                                ui.add_space(44.0);
                                if button_h(ui, Some(Icon::External), tr("Open full page", "ページ全体を開く", "Abrir página completa"), Btn::Secondary, 30.0).clicked() {
                                    self.open_url(ctx, &n.url());
                                }
                            });
                            ui.add_space(4.0);
                        }
                    }
                });
        });
        let clicked_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !Rect::from_center_size(Pos2::new(screen.right() - 8.0 - 40.0 * 3.0 - 7.0 * 3.0 - 36.0 * 2.0 - 12.0 - 18.0, 28.0), Vec2::splat(40.0)).contains(p));
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) || (clicked_outside && self.auto.is_none() && age >= 1.0) {
            self.bell_open = false;
        }
    }

    fn settings_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let modal = egui::Modal::new(Id::new("settings")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr("Settings", "設定", "Configurações")).font(semibold(20.0)).color(TEXT_HI()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, tr("Close", "閉じる", "Fechar"), 30.0).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            let max_h = (ctx.content_rect().height() - 170.0).max(320.0);
            egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            let row = |ui: &mut egui::Ui, title: &str, sub: &str, v: &mut bool| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(title).font(regular(14.0)).color(TEXT_HI()));
                        ui.add_space(-6.0);
                        ui.label(egui::RichText::new(sub).font(regular(12.0)).color(TEXT_LOW()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| toggle(ui, v).changed())
                })
                .inner
                .inner
            };
            card(ui, |ui| {
                heading(ui, tr("Language", "言語", "Idioma"), Some(tr("28 languages. Starts with your Windows language.", "28言語。最初はWindowsの言語に合わせます。", "28 idiomas. Começa no idioma do Windows.")));
                ui.add_space(4.0);
                search_field(ui, &mut self.lang_filter, tr("Search languages", "言語を検索", "Buscar idioma"), ui.available_width());
                ui.add_space(6.0);
                if let Some(l) = lang_grid(ui, lang(), &self.lang_filter) {
                    set_lang(l);
                    install_fonts(ctx);
                    self.st.lang = Some(l);
                    self.st.save();
                    ctx.request_repaint();
                }
            });
            ui.add_space(10.0);
            card(ui, |ui| {
                heading(ui, tr("Folders with artwork", "作品フォルダー", "Pastas com obras"), Some(tr("Projects also lists the .clip and .psd files in these folders. The Hub only reads them.", "これらのフォルダーの .clip と .psd もプロジェクトに表示します。Hubは読み取るだけです。", "Projetos também mostra os arquivos .clip e .psd destas pastas. O Hub só lê os arquivos.")));
                ui.add_space(4.0);
                let mut remove = None;
                for (k, f) in self.st.folders.iter().enumerate() {
                    ui.horizontal(|ui| {
                        icons::draw(ui.painter(), ui.cursor().min + egui::vec2(9.0, 12.0), 15.0, Icon::Folder, TEXT_MID());
                        ui.add_space(24.0);
                        ui.label(egui::RichText::new(f).font(regular(13.5)).color(TEXT_HI()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Close, tr("Remove", "削除", "Remover"), 26.0).clicked() {
                                remove = Some(k);
                            }
                        });
                    });
                }
                if let Some(k) = remove {
                    self.st.folders.remove(k);
                    self.st.save();
                    self.scan_folders(ctx);
                    if self.st.folders.is_empty() {
                        self.files.clear();
                        self.merge_files();
                    }
                }
                let n = self.files.len();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if button(ui, Some(Icon::Plus), tr("Add folder", "フォルダーを追加", "Adicionar pasta"), Btn::Secondary).clicked() {
                        let slot = self.picked_folder.clone();
                        let c = ctx.clone();
                        localfiles::pick_folder(move |p| {
                            if let Ok(mut s) = slot.lock() {
                                *s = p;
                            }
                            c.request_repaint();
                        });
                    }
                    if button(ui, Some(Icon::Search), tr("Scan again", "再スキャン", "Procurar de novo"), Btn::Ghost).clicked() {
                        self.scan_folders(ctx);
                    }
                    let status = if self.files_rx.is_some() { tr("Reading files…", "ファイルを読み込み中…", "Lendo arquivos…").to_string() } else { fill(tr("{} files found", "{}件のファイル", "{} arquivos encontrados"), &[&fmt_int(n)]) };
                    ui.label(egui::RichText::new(status).font(regular(12.5)).color(TEXT_LOW()));
                });
            });
            ui.add_space(10.0);
            card(ui, |ui| {
                heading(ui, tr("Appearance", "外観", "Aparência"), Some(tr("Light or dark. System follows the Windows setting.", "ライトまたはダーク。システムはWindowsの設定に従います。", "Claro ou escuro. Sistema segue o Windows.")));
                ui.add_space(4.0);
                let mut ti = self.st.theme as usize;
                let items = [(Icon::Monitor, tr("System", "システム", "Sistema"), 0), (Icon::Sun, tr("Light", "ライト", "Claro"), 0), (Icon::Moon, tr("Dark", "ダーク", "Escuro"), 0)];
                if segmented(ui, "theme", &items, &mut ti, 38.0) {
                    self.set_theme(ctx, ti as u8);
                }
            });
            ui.add_space(10.0);
            card(ui, |ui| {
                let mut rm = self.st.reduce_motion;
                if row(ui, tr("Reduce motion", "動きを減らす", "Reduzir movimento"), tr("Turns off transitions and animations", "トランジションとアニメーションをオフにします", "Desliga transições e animações"), &mut rm) {
                    self.st.reduce_motion = rm;
                    ctx.all_styles_mut(|s| s.animation_time = if rm { 0.0 } else { 0.16 });
                    self.st.save();
                }
                ui.separator();
                let mut a = true;
                row(ui, tr("Show news on startup", "起動時にお知らせを表示", "Avisar novidades ao abrir"), tr("Shows a summary when there is an update", "アップデートがあると概要を表示します", "Mostra um resumo quando houver atualização"), &mut a);
                ui.separator();
                let mut b = true;
                row(ui, tr("Download extra materials on startup", "起動時に追加素材をダウンロード", "Baixar materiais adicionais ao iniciar"), tr("Managed by the official Clip Studio", "公式のCLIP STUDIOが管理します", "Gerenciado pelo Clip Studio oficial"), &mut b);
            });
            ui.add_space(10.0);
            card(ui, |ui| {
                heading(ui, tr("This app’s performance", "このアプリのパフォーマンス", "Desempenho deste app"), Some(tr("Measured now, on this PC", "このPCで今計測した値", "Medido agora, neste PC")));
                ui.add_space(6.0);
                let (ws, pv) = self.mem;
                let grid = [
                    (tr("First frame", "最初のフレーム", "Primeiro quadro"), format!("{:.0} ms", self.first_frame_ms.unwrap_or(0.0))),
                    (tr("Catalogs read in", "カタログ読み込み", "Catálogos lidos em"), format!("{:.1} ms", self.cat.load_ms)),
                    (tr("Memory (working set)", "メモリ（ワーキングセット）", "Memória (working set)"), format!("{ws:.0} MB")),
                    (tr("Private memory", "プライベートメモリ", "Memória privada"), format!("{pv:.0} MB")),
                    (tr("Processes", "プロセス", "Processos"), tr("1 (no browser)", "1（ブラウザなし）", "1 (sem navegador)").to_string()),
                    (tr("Threads", "スレッド", "Threads"), if self.threads_now == 0 { "…".to_string() } else { self.threads_now.to_string() }),
                    (tr("Last material search", "直近の素材検索", "Última busca de materiais"), format!("{:.0} µs", self.msearch_us)),
                ];
                egui::Grid::new("perf").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                    for (k, v) in grid {
                        ui.label(egui::RichText::new(k).font(regular(13.0)).color(TEXT_MID()));
                        ui.label(egui::RichText::new(v).font(semibold(13.0)).color(TEXT_HI()));
                        ui.end_row();
                    }
                });
            });
            ui.add_space(10.0);
            let mut open_dir: Option<PathBuf> = None;
            let mut scan = false;
            card(ui, |ui| {
                heading(ui, tr("Disk usage", "ディスク使用量", "Uso de disco"), Some(tr("Read-only: the Hub measures these folders and never changes them.", "読み取り専用：Hubはサイズを測るだけで、フォルダーは変更しません。", "Somente leitura: o Hub mede estas pastas e nunca as altera.")));
                ui.add_space(4.0);
                if let Some(rep) = &self.cache_report {
                    for e in &rep.entries {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(pick(&e.name)).font(semibold(13.0)).color(TEXT_HI()));
                                ui.add_space(-6.0);
                                ui.label(egui::RichText::new(pick(&e.what)).font(regular(11.5)).color(TEXT_LOW()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(ui, Icon::Folder, tr("Show in folder", "フォルダーで表示", "Mostrar na pasta"), 28.0).clicked() {
                                    open_dir = Some(e.path.clone());
                                }
                                ui.label(egui::RichText::new(disk::fmt_bytes(e.bytes)).font(semibold(13.0)).color(if e.cache { TEXT_HI() } else { TEXT_MID() }));
                            });
                        });
                    }
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(fill(
                            tr("Start caches: {} · all listed: {} · measured in {} ms", "STARTのキャッシュ：{} · 合計：{} · 計測 {} ms", "Caches do Start: {} · tudo listado: {} · medido em {} ms"),
                            &[&disk::fmt_bytes(rep.cache_total()), &disk::fmt_bytes(rep.total()), &format!("{:.0}", rep.ms)],
                        ))
                        .font(regular(12.0))
                        .color(TEXT_MID()),
                    );
                }
                let busy = self.cache_rx.is_some();
                let label = if busy { tr("Measuring…", "計測中…", "Medindo…") } else if self.cache_report.is_some() { tr("Measure again", "もう一度計測", "Medir de novo") } else { tr("Measure caches", "キャッシュを計測", "Medir caches") };
                if button(ui, Some(Icon::Bolt), label, Btn::Secondary).clicked() && !busy {
                    scan = true;
                }
            });
            if scan {
                self.start_cache_scan(ctx);
            }
            if let Some(d) = open_dir {
                let _ = std::process::Command::new("explorer").arg(d).spawn();
            }
            ui.add_space(10.0);
            card(ui, |ui| {
                heading(ui, tr("Data source", "データの出どころ", "Fonte dos dados"), Some(if self.demo { tr("Demo mode (generated art)", "デモモード（生成した絵）", "Modo demonstração (artes geradas)") } else { tr("Local Clip Studio catalogs (read-only)", "CLIP STUDIOのローカルカタログ（読み取り専用）", "Catálogos locais do Clip Studio (somente leitura)") }));
                ui.label(egui::RichText::new(celsys_common().display().to_string()).font(regular(12.0)).color(TEXT_LOW()));
                ui.label(egui::RichText::new(fill(tr("Hub state: {}", "Hubの状態ファイル：{}", "Estado do Hub: {}"), &[&state_path().display()])).font(regular(12.0)).color(TEXT_LOW()));
            });
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("Clip Studio Hub 0.1 · personal experiment · unofficial", "Clip Studio Hub 0.1 · 個人の実験 · 非公式", "Clip Studio Hub 0.1 · experimento pessoal · não oficial")).font(regular(11.5)).color(TEXT_LOW()));
        });
        if close || modal.should_close() {
            self.settings_open = false;
        }
    }

    fn palette(&mut self, ctx: &egui::Context) {
        #[derive(Clone)]
        enum Cmd {
            Go(Page),
            New,
            Settings,
            Doc(usize),
            Mat(usize),
        }
        let q = self.palette_q.to_lowercase();
        let mut items: Vec<(Icon, String, String, Cmd)> = vec![];
        for (ic, label, cmd) in [
            (Icon::Plus, tr("New canvas in Clip Studio Paint", "CLIP STUDIO PAINTで新規キャンバス", "Nova tela no Clip Studio Paint"), Cmd::New),
            (Icon::Home, tr("Go to Home", "ホームへ", "Ir para Início"), Cmd::Go(Page::Home)),
            (Icon::Grid, tr("Go to Projects", "プロジェクトへ", "Ir para Projetos"), Cmd::Go(Page::Projects)),
            (Icon::Shapes, tr("Go to Materials", "素材へ", "Ir para Materiais"), Cmd::Go(Page::Materials)),
            (Icon::Compass, tr("Discover Assets and Tips", "ASSETSとTIPSを見る", "Descobrir Assets e Tips"), Cmd::Go(Page::Discover)),
            (Icon::Key, tr("License and activation code", "ライセンスとアクティベーションコード", "Licença e código de ativação"), Cmd::Go(Page::Account)),
            (Icon::Gear, tr("Open settings", "設定を開く", "Abrir configurações"), Cmd::Settings),
        ] {
            if q.is_empty() || label.to_lowercase().contains(&q) {
                items.push((ic, label.to_string(), tr("Command", "コマンド", "Comando").into(), cmd));
            }
        }
        if !q.is_empty() {
            for i in 0..self.cat.docs.len() {
                if items.len() > 14 {
                    break;
                }
                if self.doc_name(i).to_lowercase().contains(&q) {
                    items.push((Icon::Image, self.doc_name(i).to_string(), fill(tr("Artwork · {}", "作品 · {}", "Obra · {}"), &[&relative(&self.cat.docs[i].updated, self.now)]), Cmd::Doc(i)));
                }
            }
            let mut n = 0;
            for (i, m) in self.cat.materials.iter().enumerate() {
                if n >= 6 {
                    break;
                }
                if m.search.contains(&q) {
                    items.push((m.kind.icon(), m.name.clone(), fill(tr("Material · {}", "素材 · {}", "Material · {}"), &[&m.kind.short()]), Cmd::Mat(i)));
                    n += 1;
                }
            }
        }
        self.palette_idx = self.palette_idx.min(items.len().saturating_sub(1));
        let mut run: Option<Cmd> = None;
        let mut close = false;
        let modal = egui::Modal::new(Id::new("palette")).frame(modal_frame().inner_margin(10)).show(ctx, |ui| {
            ui.set_width(620.0);
            let r = search_field(ui, &mut self.palette_q, tr("Type a command, artwork or material…", "コマンド・作品・素材を入力…", "Digite um comando, obra ou material…"), 600.0);
            r.request_focus();
            if r.changed() {
                self.palette_idx = 0;
            }
            ui.input(|i| {
                if i.key_pressed(egui::Key::ArrowDown) {
                    self.palette_idx = (self.palette_idx + 1).min(items.len().saturating_sub(1));
                }
                if i.key_pressed(egui::Key::ArrowUp) {
                    self.palette_idx = self.palette_idx.saturating_sub(1);
                }
                if i.key_pressed(egui::Key::Enter) {
                    run = items.get(self.palette_idx).map(|x| x.3.clone());
                }
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                for (k, (ic, label, sub, cmd)) in items.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), Sense::click());
                    if resp.hovered() {
                        self.palette_idx = k;
                    }
                    let on = k == self.palette_idx;
                    let p = ui.painter();
                    if on {
                        p.rect_filled(rect, 8, alpha(ACCENT(), 0.16));
                    }
                    let ir = Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(30.0));
                    p.rect_filled(ir, 8, if on { alpha(ACCENT(), 0.3) } else { SURF2() });
                    icons::draw(p, ir.center(), 15.0, *ic, if on { ACCENT_GLOW() } else { TEXT_MID() });
                    text_trunc(p, Pos2::new(rect.left() + 50.0, rect.center().y - 10.0), label, regular(14.0), TEXT_HI(), rect.width() - 200.0);
                    p.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, sub, regular(12.0), TEXT_LOW());
                    if resp.clicked() {
                        run = Some(cmd.clone());
                    }
                }
                if items.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| ui.label(egui::RichText::new(tr("Nothing found", "見つかりませんでした", "Nada encontrado")).color(TEXT_LOW())));
                    ui.add_space(20.0);
                }
            });
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("↑↓ move · Enter open · Esc close", "↑↓ 移動 · Enter 開く · Esc 閉じる", "↑↓ navegar · Enter abrir · Esc fechar")).font(regular(11.5)).color(TEXT_LOW()));
        });
        if modal.should_close() {
            close = true;
        }
        if let Some(cmd) = run {
            close = true;
            match cmd {
                Cmd::Go(p) => self.go(ctx, p),
                Cmd::New => self.new_canvas(ctx),
                Cmd::Settings => self.settings_open = true,
                Cmd::Doc(i) => {
                    self.go(ctx, Page::Projects);
                    self.sel = [i].into();
                    self.anchor = Some(i);
                }
                Cmd::Mat(i) => {
                    self.go(ctx, Page::Materials);
                    self.mquery = self.cat.materials[i].name.clone();
                    self.msel = Some(i);
                }
            }
        }
        if close {
            self.palette_open = false;
        }
    }

    fn edge_resize(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let m = 5.0;
        let (l, rr, t, b) = (p.x < r.left() + m, p.x > r.right() - m, p.y < r.top() + m, p.y > r.bottom() - m);
        use egui::viewport::ResizeDirection as D;
        let dir = match (l, rr, t, b) {
            (true, _, true, _) => D::NorthWest,
            (_, true, true, _) => D::NorthEast,
            (true, _, _, true) => D::SouthWest,
            (_, true, _, true) => D::SouthEast,
            (true, ..) => D::West,
            (_, true, ..) => D::East,
            (_, _, true, _) => D::North,
            (_, _, _, true) => D::South,
            _ => return,
        };
        let cur = match dir {
            D::North | D::South => CursorIcon::ResizeVertical,
            D::East | D::West => CursorIcon::ResizeHorizontal,
            D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(cur);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }

    pub fn open_3d_doc(&mut self, ctx: &egui::Context, i: usize) {
        let d = &self.cat.docs[i];
        let sub = fill(tr("Edited {}", "編集 {}", "Editado {}"), &[&relative(&d.updated, self.now)]);
        let t = self.time(ctx);
        self.p3d = Some(preview3d::Preview3d::new(self.doc_name(i).to_string(), sub, format!("d:{}", d.uuid), d.thumb.clone(), t));
    }

    fn preview3d_modal(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.p3d.take() else { return };
        let t = self.time(ctx);
        let tex = self.thumbs.get(&st.key, &st.thumb).map(|(id, size, _)| (id, size));
        let screen = ctx.content_rect();
        let w = (screen.width() - 120.0).clamp(520.0, 1040.0);
        let h = (screen.height() - 170.0).clamp(380.0, 680.0);
        let mut close = false;
        let mut open_file = false;
        let modal = egui::Modal::new(Id::new("p3d")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter().rect_filled(r, 10, SURF2());
                icons::draw(ui.painter(), r.center(), 17.0, Icon::Cube, TEXT_HI());
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&st.title).font(semibold(16.0)).color(TEXT_HI()));
                    ui.add_space(-6.0);
                    ui.label(egui::RichText::new(&st.sub).font(regular(12.0)).color(TEXT_LOW()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, tr("Close", "閉じる", "Fechar"), 30.0).clicked() {
                        close = true;
                    }
                    ui.add_space(4.0);
                    if button(ui, Some(Icon::Frame), tr("Reset view", "表示をリセット", "Redefinir vista"), Btn::Ghost).clicked() {
                        st.reset(t);
                    }
                    let spin = if st.spin { tr("Stop turning", "回転を止める", "Parar giro") } else { tr("Turn slowly", "ゆっくり回す", "Girar devagar") };
                    if button(ui, Some(Icon::Play), spin, Btn::Ghost).clicked() {
                        st.spin = !st.spin;
                    }
                    if st.model.is_some() {
                        ui.add_space(4.0);
                        if icon_button(ui, Icon::Layers, tr("Swap up axis", "上方向を切り替え", "Trocar eixo"), 30.0).on_hover_text(tr("For files saved with Z pointing up (Blender, 3D printing)", "Zが上のファイル用（Blender・3Dプリントなど）", "Para arquivos salvos com Z para cima (Blender, impressão 3D)")).clicked() {
                            if let Some(md) = st.model.as_mut() {
                                std::sync::Arc::make_mut(md).swap_up();
                                st.invalidate();
                            }
                        }
                        let wire = if st.wire { tr("Hide mesh", "メッシュを隠す", "Ocultar malha") } else { tr("Show mesh", "メッシュを表示", "Mostrar malha") };
                        if icon_button(ui, Icon::Grid, wire, 30.0).clicked() {
                            st.wire = !st.wire;
                        }
                    }
                    if icon_button(ui, Icon::Folder, tr("Open 3D file", "3Dファイルを開く", "Abrir arquivo 3D"), 30.0).clicked() {
                        open_file = true;
                    }
                });
            });
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            ui.painter().rect_filled(rect, 12, BG0());
            if preview3d::show(ui, rect, &mut st, tex, t) {
                ctx.request_repaint();
            }
            if tex.is_none() && self.thumbs.is_pending(&st.key) {
                ctx.request_repaint();
            }
        });
        if open_file {
            self.pick_model(ctx);
        }
        if close || modal.should_close() {
            return;
        }
        self.p3d = Some(st);
    }

    /// Looks for .clip / .psd files in the chosen folders on a background thread.
    pub fn scan_folders(&mut self, ctx: &egui::Context) {
        if self.demo {
            return;
        }
        let roots: Vec<PathBuf> = self.st.folders.iter().map(PathBuf::from).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        self.files_rx = Some(rx);
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("folder-scan".into()).spawn(move || {
            let docs = localfiles::scan(&roots);
            let paths: Vec<(String, PathBuf)> = docs.iter().filter_map(|d| Some((d.uuid.clone(), d.file.clone()?))).collect();
            if tx.send(FilesMsg::Docs(docs)).is_err() {
                return;
            }
            ctx.request_repaint();
            // size, resolution and layers, file by file (only reads)
            for (k, (id, p)) in paths.into_iter().enumerate() {
                if let Some(info) = localfiles::info(&p) {
                    if tx.send(FilesMsg::Info(id, info)).is_err() {
                        return;
                    }
                }
                if k % 8 == 7 {
                    ctx.request_repaint();
                }
            }
            let _ = tx.send(FilesMsg::Done);
            ctx.request_repaint();
        });
    }

    /// Catalog artworks plus folder files (a file already in the catalog is listed once).
    fn merge_files(&mut self) {
        self.cat.docs.retain(|d| !d.uuid.starts_with("file:"));
        let key = |p: &PathBuf| p.to_string_lossy().to_lowercase();
        let mut used = vec![false; self.files.len()];
        let by_path: HashMap<String, usize> = self.files.iter().enumerate().filter_map(|(i, d)| Some((key(d.file.as_ref()?), i))).collect();
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, d) in self.files.iter().enumerate() {
            if let Some(n) = d.file.as_ref().and_then(|p| p.file_name()) {
                by_name.entry(n.to_string_lossy().to_lowercase()).or_default().push(i);
            }
        }
        for d in self.cat.docs.iter_mut() {
            let Some(f) = d.file.clone() else { continue };
            if let Some(&i) = by_path.get(&key(&f)) {
                used[i] = true;
            } else if !f.exists() {
                // the catalog still points where the file used to be: follow it to where it is now
                let name = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if let Some(&i) = by_name.get(&name).and_then(|v| v.iter().find(|&&i| !used[i])) {
                    used[i] = true;
                    d.file = self.files[i].file.clone();
                }
            }
        }
        let extra: Vec<data::Doc> = self.files.iter().zip(&used).filter(|(_, u)| !**u).map(|(d, _)| d.clone()).collect();
        self.cat.docs.extend(extra);
        self.cat.docs.sort_by(|a, b| b.updated.cmp(&a.updated));
        self.sel.clear();
        self.anchor = None;
    }

    fn poll_files(&mut self, ctx: &egui::Context) {
        let picked = self.picked_folder.lock().ok().and_then(|mut s| s.take());
        if let Some(p) = picked {
            let s = p.display().to_string();
            if !self.st.folders.iter().any(|f| f.eq_ignore_ascii_case(&s)) {
                self.st.folders.push(s);
                self.st.save();
                self.scan_folders(ctx);
            }
        }
        let Some(rx) = self.files_rx.as_ref() else { return };
        let mut merge = false;
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                FilesMsg::Docs(d) => {
                    self.files = d;
                    merge = true;
                }
                FilesMsg::Info(id, i) => {
                    self.file_info.insert(id, i);
                }
                FilesMsg::Done => done = true,
            }
        }
        if merge {
            self.merge_files();
        }
        if done {
            self.files_rx = None;
        }
    }

    /// Reads a .glb / .gltf / .obj / .stl from disk and shows its real mesh.
    pub fn open_model(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let t = self.time(ctx);
        match model3d::load(path) {
            Ok(m) => {
                let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                // the home folder shows as ~, so screenshots and screen shares don't reveal the user name
                let folder = path.parent().map(|p| p.display().to_string().replace('/', "\\")).unwrap_or_default();
                let folder = match std::env::var("USERPROFILE") {
                    Ok(home) if folder.to_lowercase().starts_with(&home.to_lowercase()) => format!("~{}", &folder[home.len()..]),
                    _ => folder,
                };
                self.p3d = Some(preview3d::Preview3d::new(name, folder, String::new(), data::Thumb::None, t).with_model(m));
            }
            Err(e) => self.flash(ctx, fill(tr("Could not open this 3D file: {}", "この3Dファイルを開けませんでした：{}", "Não deu para abrir este arquivo 3D: {}"), &[&e])),
        }
    }

    /// Opens the Windows file dialog; the choice arrives on a later frame.
    pub fn pick_model(&mut self, ctx: &egui::Context) {
        let slot = self.picked.clone();
        let ctx = ctx.clone();
        model3d::pick_file(move |p| {
            if let Ok(mut s) = slot.lock() {
                *s = p;
            }
            ctx.request_repaint();
        });
    }

    /// File dialog results, files dropped on the window, and the command-line file.
    fn model_inputs(&mut self, ctx: &egui::Context) {
        let picked = self.picked.lock().ok().and_then(|mut s| s.take());
        if let Some(p) = picked {
            self.open_model(ctx, &p);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if let Some(p) = dropped.iter().find(|p| model3d::is_model_path(p)) {
            self.open_model(ctx, p);
        } else if !dropped.is_empty() {
            self.flash(ctx, tr("Drop a .glb, .gltf, .obj or .stl file to see it in 3D", ".glb・.gltf・.obj・.stl をドロップすると3Dで見られます", "Solte um arquivo .glb, .gltf, .obj ou .stl para ver em 3D"));
        }
        if !self.model_arg_done && self.auto.is_none() {
            self.model_arg_done = true;
            if let Some(p) = self.model_arg.clone() {
                self.open_model(ctx, &p);
            }
        }
        // while a file hovers over the window: a drop target over everything
        let hovering = ctx.input(|i| i.raw.hovered_files.iter().any(|f| f.path.as_ref().is_none_or(|p| model3d::is_model_path(p))));
        if hovering {
            let screen = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("drop-3d")));
            p.rect_filled(screen, 0, alpha(BG0(), 0.82));
            let r = screen.shrink(28.0);
            p.rect_stroke(r, 18, Stroke::new(2.0, alpha(ACCENT(), 0.8)), StrokeKind::Inside);
            icons::draw(&p, r.center() - egui::vec2(0.0, 30.0), 44.0, Icon::Cube, TEXT_HI());
            p.text(r.center() + egui::vec2(0.0, 26.0), Align2::CENTER_CENTER, tr("Drop to see it in 3D", "ドロップして3Dで表示", "Solte para ver em 3D"), semibold(20.0), TEXT_HI());
            p.text(r.center() + egui::vec2(0.0, 54.0), Align2::CENTER_CENTER, ".glb · .gltf · .obj · .stl", regular(13.0), TEXT_LOW());
        }
    }

    /// Every keyboard shortcut and mouse gesture, in one sheet (F1).
    fn keys_modal(&mut self, ctx: &egui::Context) {
        let groups: [(&str, Vec<(&str, &str)>); 3] = [
            (tr("Everywhere", "どこでも", "Em qualquer lugar"), vec![
                ("Ctrl K", tr("Search artwork, materials and commands", "作品・素材・コマンドを検索", "Buscar obras, materiais e comandos")),
                ("F1", tr("Show this sheet", "この一覧を表示", "Mostrar esta lista")),
                ("Esc", tr("Close a panel or dialog", "パネルやダイアログを閉じる", "Fechar painel ou janela")),
            ]),
            (tr("Projects", "プロジェクト", "Projetos"), vec![
                ("Ctrl A", tr("Select everything shown", "表示中をすべて選択", "Selecionar tudo o que aparece")),
                ("Shift", tr("Click to add a range", "クリックで範囲を追加", "Clique para somar um intervalo")),
                ("Ctrl", tr("Click to add or remove one", "クリックで1つ追加・解除", "Clique para somar ou tirar um")),
                ("F2", tr("Rename in Hub", "Hubで名前を変更", "Renomear no Hub")),
                ("Space", tr("Preview in 3D", "3Dでプレビュー", "Ver em 3D")),
                ("Del", tr("Hide from Hub", "Hubで非表示", "Ocultar do Hub")),
            ]),
            (tr("3D preview", "3Dプレビュー", "Prévia 3D"), vec![
                (tr("Drag", "ドラッグ", "Arrastar"), tr("Turn the artwork", "作品を回す", "Girar a obra")),
                (tr("Wheel", "ホイール", "Roda"), tr("Zoom", "ズーム", "Zoom")),
                (tr("Double-click", "ダブルクリック", "Duplo clique"), tr("Back to the front view", "正面に戻す", "Voltar à vista de frente")),
            ]),
        ];
        let mut close = false;
        let modal = egui::Modal::new(Id::new("keys")).frame(modal_frame()).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr("Keyboard shortcuts", "キーボードショートカット", "Atalhos de teclado")).font(semibold(20.0)).color(TEXT_HI()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, tr("Close", "閉じる", "Fechar"), 30.0).clicked() {
                        close = true;
                    }
                });
            });
            for (title, rows) in &groups {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(title.to_uppercase()).font(semibold(11.0)).color(TEXT_LOW()));
                ui.add_space(2.0);
                for (key, what) in rows {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), Sense::hover());
                    let p = ui.painter();
                    p.text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, *what, regular(13.5), TEXT_HI());
                    // each key of a chord in its own cap, right-aligned
                    let mut x = r.right();
                    for part in key.rsplit(' ') {
                        x = kbd(p, Pos2::new(x, r.center().y), part).left() - 4.0;
                    }
                }
            }
        });
        if close || modal.should_close() {
            self.keys_open = false;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (k, a, esc, f2, del, space) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::K),
                i.modifiers.command && i.key_pressed(egui::Key::A),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F2),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::Space),
            )
        });
        let typing = ctx.egui_wants_keyboard_input();
        if k {
            self.palette_open = !self.palette_open;
            self.palette_q.clear();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.keys_open = !self.keys_open;
        }
        if self.page == Page::Projects && !typing && !self.palette_open && self.renaming.is_none() {
            if a {
                self.sel = self.visible_docs().into_iter().collect();
            }
            if esc {
                self.sel.clear();
            }
            if f2 && self.sel.len() == 1 {
                let i = *self.sel.iter().next().unwrap();
                self.renaming = Some((i, self.doc_name(i).to_string()));
            }
            if del && !self.sel.is_empty() {
                self.hide_selected(ctx);
            }
            if space && self.sel.len() == 1 && self.p3d.is_none() {
                let i = *self.sel.iter().next().unwrap();
                self.open_3d_doc(ctx, i);
            }
        }
    }

    pub fn hide_selected(&mut self, ctx: &egui::Context) {
        let n = self.sel.len();
        for i in self.sel.drain() {
            self.st.hidden.insert(self.cat.docs[i].uuid.clone());
        }
        self.st.save();
        self.flash(ctx, fill(tr("{} artwork(s) hidden from the Hub — no files were deleted", "{}件をHubで非表示にしました（ファイルは削除していません）", "{} obra(s) ocultada(s) do Hub — os arquivos não foram apagados"), &[&n]));
    }

    // ------------------------------------------------------------ scripted runs

    fn start_cache_scan(&mut self, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(disk::scan_caches());
            ctx.request_repaint();
        });
        self.cache_rx = Some(rx);
    }

    /// Results from background work: the cache scan and the catalog watcher.
    fn poll_background(&mut self, ctx: &egui::Context) {
        self.poll_web(ctx);
        self.poll_files(ctx);
        if let Some(rep) = self.cache_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.cache_report = Some(rep);
            self.cache_rx = None;
        }
        let Some(new) = self.cat_rx.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        let added = new.materials.len() as i64 - self.cat.materials.len() as i64;
        let docs_added = new.docs.len() as i64 - self.cat.docs.len() as i64;
        self.cat.docs = new.docs;
        self.merge_files();
        self.cat.materials = new.materials;
        self.cat.load_ms = new.load_ms;
        self.mfilter_key = ("\u{0}".into(), None, false);
        self.sel.clear();
        self.anchor = None;
        self.msel = None;
        if added > 0 {
            self.flash(ctx, fill(tr("{} new material(s) installed — ready to use", "新しい素材が{}件インストールされました", "{} material(is) novo(s) instalado(s) — pronto(s) para usar"), &[&added]));
        } else if docs_added > 0 {
            self.flash(ctx, fill(tr("{} new artwork(s) found", "新しい作品が{}件見つかりました", "{} obra(s) nova(s) encontrada(s)"), &[&docs_added]));
        }
    }

    fn auto_step(&mut self, ctx: &egui::Context) {
        let t = self.time(ctx);
        let Some(auto) = self.auto.as_mut() else { return };
        if let Ok(img) = auto.rx.try_recv() {
            let name = SHOTS[auto.step];
            let [w, h] = img.size();
            let _ = image::save_buffer(auto.out.join(format!("{name}.png")), img.as_raw(), w as u32, h as u32, image::ColorType::Rgba8);
            auto.step += 1;
            auto.step_at = t;
            auto.waiting = false;
        }
        let auto = self.auto.as_ref().unwrap();
        let (step, step_at, waiting, bench) = (auto.step, auto.step_at, auto.waiting, auto.bench);
        let limit = SHOTS.len();
        if step >= limit {
            self.write_metrics(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if t - step_at < 0.05 && !waiting {
            // configure the scene for this step
            self.bell_open = false;
            self.palette_open = false;
            self.settings_open = false;
            self.sel.clear();
            self.list_view = false;
            if SHOTS[step] != "asset-detail" {
                self.detail = None;
            }
            if SHOTS[step] != "preview3d" {
                self.p3d = None;
            }
            self.keys_open = SHOTS[step] == "keys";
            match SHOTS[step] {
                "settings" => {
                    self.go(ctx, Page::Home);
                    self.settings_open = true;
                    if self.cache_report.is_none() && self.cache_rx.is_none() {
                        self.start_cache_scan(ctx);
                    }
                }
                "home" => self.go(ctx, Page::Home),
                "projects" => {
                    self.go(ctx, Page::Projects);
                    self.sel = [1, 2, 5].into();
                }
                "projects-list" => {
                    self.go(ctx, Page::Projects);
                    self.list_view = true;
                    self.scope = 0;
                }
                "materials" => {
                    self.go(ctx, Page::Materials);
                    self.mkind = Some(Kind::Brush);
                    self.msel = Some(1);
                }
                "notifications" => {
                    self.go(ctx, Page::Home);
                    self.bell_open = true;
                    self.bell_opened_at = t;
                    self.note_open = Some(0);
                }
                "palette" => {
                    self.go(ctx, Page::Home);
                    self.palette_open = true;
                    self.palette_q = "ill".into();
                }
                "account" => self.go(ctx, Page::Account),
                "preview3d" => {
                    self.go(ctx, Page::Projects);
                    if self.p3d.is_none() {
                        match self.model_arg.clone() {
                            Some(p) => self.open_model(ctx, &p),
                            None => self.open_3d_doc(ctx, 0),
                        }
                    }
                }
                "asset-detail" => {
                    self.go(ctx, Page::Discover);
                    if self.detail.is_none() {
                        self.open_detail(ctx, 1910183);
                    }
                }
                _ => self.go(ctx, Page::Discover),
            }
        }
        ctx.request_repaint();
        let web_ready = (self.feed_live || self.feed_err.is_some()) && self.detail.as_ref().is_none_or(|d| d.1.is_some() || d.2);
        let settled = t - step_at > 1.4 && self.thumbs.pending_count() == 0 && self.cache_rx.is_none() && (web_ready || t - step_at > 25.0) && t - self.web_at > 1.0;
        if !settled && t - step_at > 30.0 && (t * 10.0) as i64 % 50 == 0 {
            eprintln!("capture waiting: pending={} cache={} web_ready={} web_quiet={:.1}s", self.thumbs.pending_count(), self.cache_rx.is_some(), web_ready, t - self.web_at);
        }
        if settled && !waiting {
            if bench {
                self.auto.as_mut().unwrap().step += 1;
                self.auto.as_mut().unwrap().step_at = t;
                self.mem = memory_mb();
            } else {
                let tx = self.auto.as_ref().unwrap().tx.clone();
                ctx.request_screenshot(move |img| {
                    let _ = tx.send(img);
                });
                self.auto.as_mut().unwrap().waiting = true;
            }
        }
    }

    fn write_metrics(&mut self, _ctx: &egui::Context) {
        let Some(auto) = self.auto.as_ref() else { return };
        // search benchmark: 200 queries over every material
        let qs = ["brush", "folhas", "3d", "pose", "texture", "ink", "ブラシ", "ribbon"];
        let t0 = Instant::now();
        let mut hits = 0usize;
        for k in 0..200 {
            let q = qs[k % qs.len()];
            hits += self.cat.materials.iter().filter(|m| m.search.contains(q)).count();
        }
        let search_us = t0.elapsed().as_secs_f64() * 1e6 / 200.0;
        let (ws, pv) = memory_mb();
        let json = serde_json::json!({
            "source": self.cat.source,
            "documents": self.cat.docs.len(),
            "materials": self.cat.materials.len(),
            "first_frame_ms": self.first_frame_ms,
            "repaint_area_pct": stats(&self.damage_pct),
            "tab_switch_ui_each_ms": self.switch_ui_ms.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>(),
            "tab_switch_pages": self.switch_pages.clone(),
            "catalog_load_ms": self.cat.load_ms,
            "working_set_mb": ws,
            "private_mb": pv,
            "search_all_materials_us": search_us,
            "search_hits_check": hits,
            "processes": 1,
            "threads": thread_count(),
            "tab_switch_frame_ms": stats(&self.switch_ms),
            "tab_switch_ui_ms": stats(&self.switch_ui_ms),
            "frame_ms": stats(&self.frame_ms),
            "frames": self.frame_ms.len(),
        });
        let name = if auto.bench { "metrics-real.json" } else { "metrics-demo.json" };
        let _ = std::fs::write(auto.out.join(name), serde_json::to_string_pretty(&json).unwrap_or_default());
    }
}

/// avg / p95 / max of a list of frame times
fn stats(v: &[f64]) -> serde_json::Value {
    if v.is_empty() {
        return serde_json::Value::Null;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let avg = s.iter().sum::<f64>() / s.len() as f64;
    let p95 = s[((s.len() as f64 * 0.95) as usize).min(s.len() - 1)];
    serde_json::json!({ "avg": avg, "p95": p95, "max": s[s.len() - 1], "count": s.len() })
}

pub fn modal_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURF1())
        .stroke(Stroke::new(1.0, LINE()))
        .corner_radius(16)
        .inner_margin(22)
        .shadow(egui::Shadow { offset: [0, 20], blur: 50, spread: 0, color: shade(0.6) })
}

fn note_row(ui: &mut egui::Ui, n: &Note, open: bool) -> egui::Response {
    let font = regular(12.5);
    let w = ui.available_width();
    let sum_h = if open { 54.0 } else { 18.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 46.0 + sum_h), Sense::click());
    let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || open, 0.12);
    let p = ui.painter();
    p.rect_filled(rect, 10, alpha(SURF2(), hv));
    let (col, ic, tag) = match n.kind {
        NoteKind::Update => (ACCENT(), Icon::Sparkle, tr("Update", "アップデート", "Atualização")),
        NoteKind::Event => (VIOLET(), Icon::Star, tr("Event", "イベント", "Evento")),
        NoteKind::Materials => (OK(), Icon::Shapes, tr("Materials", "素材", "Materiais")),
    };
    let ir = Rect::from_min_size(rect.min + egui::vec2(8.0, 10.0), Vec2::splat(30.0));
    p.rect_filled(ir, 8, alpha(col, 0.16));
    icons::draw(p, ir.center(), 15.0, ic, col);
    p.text(Pos2::new(rect.left() + 48.0, rect.top() + 16.0), Align2::LEFT_CENTER, tag.to_uppercase(), semibold(10.0), col);
    p.text(Pos2::new(rect.right() - 12.0, rect.top() + 16.0), Align2::RIGHT_CENTER, n.date(), regular(11.0), TEXT_LOW());
    text_trunc(p, Pos2::new(rect.left() + 48.0, rect.top() + 24.0), n.title(), semibold(13.5), TEXT_HI(), w - 70.0);
    text_wrap(p, Pos2::new(rect.left() + 48.0, rect.top() + 44.0), n.summary(), font, TEXT_MID(), w - 64.0, if open { 3 } else { 1 });
    if n.unread {
        p.circle_filled(Pos2::new(rect.left() + 40.0, rect.top() + 11.0), 4.0, BLUE());
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn logo_mark(p: &egui::Painter, r: Rect) {
    // rounded square with a vertical gradient + a brush-stroke "swoosh"
    let steps = 12;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let band = Rect::from_min_max(Pos2::new(r.left(), r.top() + r.height() * t), Pos2::new(r.right(), r.top() + r.height() * (t + 1.0 / steps as f32) + 0.5));
        let _ = band;
    }
    p.rect_filled(r, 9, TEXT_HI());
    let c = r.center();
    let s = r.width() / 2.0;
    let pts: Vec<Pos2> = (0..=24)
        .map(|i| {
            let a = std::f32::consts::PI * (0.25 + 1.45 * i as f32 / 24.0);
            Pos2::new(c.x + a.cos() * s * 0.52, c.y + a.sin() * s * 0.52)
        })
        .collect();
    p.add(egui::epaint::PathShape::line(pts, Stroke::new(s * 0.2, BG0())));
    p.circle_filled(Pos2::new(c.x + s * 0.38, c.y - s * 0.36), s * 0.12, BLUE());
}

impl App {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(self.boot.elapsed().as_secs_f64() * 1000.0);
            self.page_at = self.time(&ctx);
        }
        let t = self.time(&ctx);
        // live stats for Settings: sampled off the UI thread (the thread snapshot
        // walks every thread on the system and can take tens of ms)
        if let Some((m, n)) = self.stats_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.mem = m;
            self.threads_now = n;
            self.stats_rx = None;
        }
        if t - self.mem_at > 1.0 && self.settings_open && self.stats_rx.is_none() {
            self.mem_at = t;
            let (tx, rx) = std::sync::mpsc::channel();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send((memory_mb(), thread_count()));
                c.request_repaint();
            });
            self.stats_rx = Some(rx);
            ctx.request_repaint_after_secs(1.0);
        }
        self.ensure_feed(&ctx);
        thumbs::set_scale(ctx.pixels_per_point());
        if std::mem::take(&mut self.warm_text) {
            if let Some(f) = &self.feed {
                let p = ui.painter();
                for c in f.sections.iter().flat_map(|s| s.cards.iter()) {
                    for (txt, font) in [(&c.title, semibold(13.0)), (&c.author, regular(12.0)), (&c.kind, regular(11.0))] {
                        let _ = p.layout_no_wrap(txt.clone(), font, TEXT_HI());
                    }
                }
                for c in &f.categories {
                    let _ = p.layout_no_wrap(c.title.clone(), regular(15.5), TEXT_HI());
                }
            }
        }
        self.thumbs.pump(&ctx);
        self.poll_background(&ctx);
        self.shortcuts(&ctx);
        if self.auto.is_some() {
            self.auto_step(&ctx);
        }

        egui::Panel::top("top")
            .exact_size(56.0)
            .frame(egui::Frame::NONE.fill(BG1()))
            .show(ui, |ui| self.top_bar(ui));
        let rail_w = ctx.animate_value_with_time(Id::new("railw"), if self.rail_collapsed || ctx.content_rect().width() < 1180.0 { 76.0 } else { 236.0 }, 0.2);
        egui::Panel::left("rail")
            .exact_size(rail_w)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(BG1()))
            .show(ui, |ui| self.rail(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG0()).inner_margin(egui::Margin { left: 28, right: 28, top: 22, bottom: 0 }))
            .show(ui, |ui| {
                let k = if self.st.reduce_motion { 1.0 } else { ((t - self.page_at) as f32 / 0.24).clamp(0.0, 1.0) };
                if k < 1.0 {
                    ctx.request_repaint();
                }
                let e = ease_out(k);
                ui.set_opacity(e);
                ui.add_space((1.0 - e) * 14.0);
                match self.page {
                    Page::Home => self.page_home(ui),
                    Page::Projects => self.page_projects(ui),
                    Page::Materials => self.page_materials(ui),
                    Page::Discover => self.page_discover(ui),
                    Page::Account => self.page_account(ui),
                }
            });
        self.overlays(&ctx);
        self.asset_detail(&ctx);
        self.edge_resize(&ctx);
    }
}

fn app_icon() -> egui::IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // rounded square mask
            let r = 14.0;
            let dx = (fx - fx.clamp(r, n as f32 - r)).abs();
            let dy = (fy - fy.clamp(r, n as f32 - r)).abs();
            let inside = (dx * dx + dy * dy).sqrt() <= r;
            if !inside {
                continue;
            }
            let t = fy / n as f32;
            let (r0, g0, b0) = (0xF4 as f32, 0xF4 as f32, 0xF4 as f32);
            let (r1, g1, b1) = (0xC8 as f32, 0xC8 as f32, 0xCC as f32);
            let mut c = [r0 + (r1 - r0) * t, g0 + (g1 - g0) * t, b0 + (b1 - b0) * t];
            // swoosh ring
            let (cx, cy) = (32.0, 32.0);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let ang = (fy - cy).atan2(fx - cx);
            let in_arc = !(ang > -1.75 && ang < -0.35);
            if (d - 16.5).abs() < 3.6 && in_arc {
                c = [10.0, 10.0, 11.0];
            } else if ((fx - 44.0).powi(2) + (fy - 20.0).powi(2)).sqrt() < 4.0 {
                c = [0x2F as f32, 0x7B as f32, 255.0];
            }
            let i = (y * n + x) * 4;
            rgba[i..i + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}


// ---------------------------------------------------------------- window loop (winit + CPU renderer)
//
// No OpenGL or DirectX: egui's meshes are filled on the CPU (soft.rs) and copied to
// the window with GDI through softbuffer. Frames are drawn only when something
// changes, at most once per display refresh.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct Repaint(Instant);

struct Win {
    window: Rc<Window>,
    state: egui_winit::State,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    _context: softbuffer::Context<Rc<Window>>,
    shown: bool,
}

struct Runner {
    app: App,
    ctx: egui::Context,
    builder: Option<egui::ViewportBuilder>,
    win: Option<Win>,
    soft: soft::Soft,
    info: egui::ViewportInfo,
    next_paint: Option<Instant>,
    last_paint: Instant,
    frame_gap: Duration,
    /// --px WxH --ppp N: render off-screen at an exact pixel size (4K screenshots)
    offscreen: Option<(usize, usize, f32)>,
    off_buf: Vec<u32>,
}

impl Runner {
    fn schedule(&mut self, at: Instant) {
        let at = at.max(self.last_paint + self.frame_gap);
        self.next_paint = Some(self.next_paint.map_or(at, |t| t.min(at)));
    }

    fn paint(&mut self, el: &ActiveEventLoop) {
        let Some(win) = self.win.as_mut() else { return };
        self.last_paint = Instant::now();
        let t0 = Instant::now();
        let mut raw = win.state.take_egui_input(&win.window);
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &win.window, false);
        if let Some((w, h, ppp)) = self.offscreen {
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32 / ppp, h as f32 / ppp)));
            self.info.native_pixels_per_point = Some(ppp);
            self.ctx.set_zoom_factor(1.0);
        }
        raw.viewports.insert(egui::ViewportId::ROOT, self.info.clone());
        let app = &mut self.app;
        let out = self.ctx.run_ui(raw, |ui| app.ui(ui));
        let ui_ms = t0.elapsed().as_secs_f64() * 1000.0;
        win.state.handle_platform_output(&win.window, out.platform_output);
        self.soft.set_textures(&out.textures_delta);
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);

        let mut shots = vec![];
        let mut close = false;
        let mut delay = Duration::MAX;
        for (_, vo) in out.viewport_output {
            delay = delay.min(vo.repaint_delay);
            close |= vo.commands.iter().any(|c| matches!(c, egui::ViewportCommand::Close));
            let mut actions = vec![];
            egui_winit::process_viewport_commands(&self.ctx, &mut self.info, vo.commands, &win.window, &mut actions);
            for a in actions {
                match a {
                    egui_winit::ActionRequested::Screenshot(cb) => shots.push(cb),
                    egui_winit::ActionRequested::Cut => win.state.egui_input_mut().events.push(egui::Event::Cut),
                    egui_winit::ActionRequested::Copy => win.state.egui_input_mut().events.push(egui::Event::Copy),
                    egui_winit::ActionRequested::Paste => {
                        if let Some(t) = win.state.clipboard_text() {
                            win.state.egui_input_mut().events.push(egui::Event::Paste(t.replace("\r\n", "\n")));
                        }
                    }
                    _ => {}
                }
            }
        }

        if let Some((w, h, _)) = self.offscreen {
            self.off_buf.resize(w * h, 0);
            self.soft.paint(&mut self.off_buf, w, h, &prims, out.pixels_per_point, BG0());
            for cb in shots.drain(..) {
                cb.complete(Arc::new(soft::to_image(&self.off_buf, w, h)));
            }
        }
        let size = win.window.inner_size();
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
            if win.surface.resize(w, h).is_ok() {
                if let Ok(mut buf) = win.surface.buffer_mut() {
                    let (w, h) = (w.get() as usize, h.get() as usize);
                    // only what changed since the last frame is rasterized and presented
                    let kept = buf.age() == 1;
                    let damage = self.soft.paint_damaged(&mut buf, kept, w, h, &prims, out.pixels_per_point, BG0());
                    if self.app.auto.is_some() {
                        self.app.damage_pct.push(self.soft.last_damage_px as f64 * 100.0 / (w * h) as f64);
                    }
                    for cb in shots.drain(..) {
                        cb.complete(Arc::new(soft::to_image(&buf, w, h)));
                    }
                    let rects: Vec<softbuffer::Rect> = damage
                        .iter()
                        .filter_map(|r| Some(softbuffer::Rect { x: r[0] as u32, y: r[1] as u32, width: NonZeroU32::new((r[2] - r[0]) as u32)?, height: NonZeroU32::new((r[3] - r[1]) as u32)? }))
                        .collect();
                    // nothing changed (e.g. the window was uncovered): show the kept frame
                    let _ = if rects.is_empty() { buf.present() } else { buf.present_with_damage(&rects) };
                }
            }
        }
        self.soft.free_textures(&out.textures_delta);
        if self.app.auto.is_some() {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            self.app.frame_ms.push(ms);
            if self.app.switched {
                self.app.switch_ms.push(ms);
                self.app.switch_ui_ms.push(ui_ms);
                self.app.switch_pages.push(format!("{:?}", self.app.page));
            }
        }
        self.app.switched = false;
        if !win.shown {
            // the window appears only once its first frame is ready: no white flash
            win.window.set_visible(true);
            win.shown = true;
            if self.app.first_frame_ms.is_some() {
                self.app.first_frame_ms = Some(self.app.boot.elapsed().as_secs_f64() * 1000.0);
            }
        }
        if close {
            el.exit();
        } else if delay < Duration::from_secs(3600) {
            self.schedule(Instant::now() + delay);
        }
    }
}

impl ApplicationHandler<Repaint> for Runner {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Some(builder) = self.builder.take() else { return };
        let attrs = egui_winit::create_winit_window_attributes(&self.ctx, builder).with_visible(false);
        let window = Rc::new(el.create_window(attrs).expect("window"));
        if let Some(hz) = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()) {
            self.frame_gap = Duration::from_secs_f64(1000.0 / hz.max(30_000) as f64);
        }
        let state = egui_winit::State::new(self.ctx.clone(), egui::ViewportId::ROOT, el, Some(window.scale_factor() as f32), None, None);
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("softbuffer surface");
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &window, true);
        self.win = Some(Win { window, state, surface, _context: context, shown: false });
        self.paint(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        let Some(win) = self.win.as_mut() else { return };
        match ev {
            WindowEvent::CloseRequested => return el.exit(),
            WindowEvent::RedrawRequested => return self.paint(el),
            _ => {}
        }
        let r = win.state.on_window_event(&win.window, &ev);
        if r.repaint {
            let now = Instant::now();
            if matches!(ev, WindowEvent::Resized(_)) {
                // resizing: paint right away so the edges never show garbage
                self.paint(el);
            } else {
                self.schedule(now);
            }
        }
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: Repaint) {
        self.schedule(ev.0);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        match self.next_paint {
            Some(t) if t <= Instant::now() => {
                self.next_paint = None;
                if let Some(w) = &self.win {
                    w.window.request_redraw();
                }
                el.set_control_flow(ControlFlow::Wait);
            }
            Some(t) => el.set_control_flow(ControlFlow::WaitUntil(t)),
            None => el.set_control_flow(ControlFlow::Wait),
        }
    }
}

fn main() {
    let boot = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let flag = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let auto = if let Some(dir) = flag("--shot") {
        let _ = std::fs::create_dir_all(&dir);
        Some((dir, false))
    } else {
        flag("--bench").map(|dir| {
            let _ = std::fs::create_dir_all(&dir);
            (dir, true)
        })
    };
    let size = if auto.is_some() { [1600.0, 1000.0] } else { [1440.0, 900.0] };
    let builder = egui::ViewportBuilder::default()
        .with_title("Clip Studio Hub")
        .with_inner_size(size)
        .with_min_inner_size([980.0, 620.0])
        .with_decorations(false)
        .with_icon(app_icon());

    let el = EventLoop::<Repaint>::with_user_event().build().expect("event loop");
    let ctx = egui::Context::default();
    let proxy = Mutex::new(el.create_proxy());
    ctx.set_request_repaint_callback(move |info| {
        let _ = proxy.lock().map(|p| p.send_event(Repaint(Instant::now() + info.delay)));
    });
    let mut app = App::new(&ctx, demo, auto, boot);
    app.model_arg = args.iter().skip(1).map(PathBuf::from).find(|p| model3d::is_model_path(p) && p.is_file());
    if let Some(l) = args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)) {
        set_lang(Lang::from_code(l).unwrap_or(Lang::En));
        install_fonts(&ctx);
    }
    if let Some(t) = args.iter().position(|a| a == "--theme").and_then(|i| args.get(i + 1)) {
        set_dark(t != "light");
        apply_style(&ctx);
    }
    let mut runner = Runner {
        app,
        ctx,
        builder: Some(builder),
        win: None,
        soft: soft::Soft::new(),
        info: egui::ViewportInfo::default(),
        next_paint: None,
        offscreen: args.iter().position(|a| a == "--px").and_then(|i| args.get(i + 1)).and_then(|s| {
            let (w, h) = s.split_once('x')?;
            let ppp = args.iter().position(|a| a == "--ppp").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(2.0);
            Some((w.parse().ok()?, h.parse().ok()?, ppp))
        }),
        off_buf: vec![],
        last_paint: Instant::now(),
        frame_gap: Duration::from_millis(16),
    };
    let _ = el.run_app(&mut runner);
}

impl App {
    /// Starts (or restarts, after a language change) the Assets feed thread.
    fn ensure_feed(&mut self, ctx: &egui::Context) {
        let lang = lang().web().to_string();
        if self.feed_lang == lang {
            return;
        }
        self.feed_lang = lang.clone();
        self.feed_live = false;
        self.feed_err = None;
        let (tx, rx) = std::sync::mpsc::channel();
        if std::env::var_os("HUB_NO_WEB").is_some() {
            // no network at all (clean screenshots, air-gapped PCs): the Hub shows its offline state
            let _ = tx.send(web::Msg::Offline("HUB_NO_WEB".into()));
        } else {
            web::start(lang, tx.clone(), ctx.clone());
        }
        self.web_rx = Some(rx);
        self.web_tx = Some(tx);
    }

    fn poll_web(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.web_rx.as_ref() else { return };
        while let Ok(m) = rx.try_recv() {
            self.web_at = ctx.input(|i| i.time);
            match m {
                web::Msg::Feed(f, live) => {
                    self.warm_text = true;
                    self.feed_live |= live;
                    if live {
                        self.feed_err = None;
                    }
                    self.feed = Some(f);
                }
                web::Msg::Offline(e) => self.feed_err = Some(e),
                web::Msg::Detail(d) => {
                    if let Some(open) = self.detail.as_mut().filter(|o| o.0 == d.id) {
                        open.1 = Some(d);
                    }
                }
                web::Msg::DetailFailed(id) => {
                    if let Some(open) = self.detail.as_mut().filter(|o| o.0 == id) {
                        open.2 = true;
                    }
                }
            }
        }
    }

    pub fn open_detail(&mut self, ctx: &egui::Context, id: u64) {
        let t = self.time(ctx);
        self.detail = Some((id, None, false, t));
        if let Some(tx) = self.web_tx.clone() {
            web::load_detail(lang().web().to_string(), id, tx, ctx.clone());
        }
    }
}
