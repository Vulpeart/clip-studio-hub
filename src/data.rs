//! Reads the Celsys catalogs READ-ONLY and keeps the hub's own state in its own file.

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::i18n::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loc {
    Local,
    Synced,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub uuid: String,
    pub name: String,
    pub updated: String, // yyyymmddhhmmss
    pub created: String,
    pub working_ms: i64,
    pub loc: Loc,
    pub favorite: bool,
    pub team: bool,
    pub thumb: Thumb,
    pub file: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub enum Thumb {
    File(PathBuf),
    Demo(u64, u8), // seed, style
    /// remote image (CLIP STUDIO ASSETS), downloaded once into the disk cache
    Web(String),
    /// a .clip or .psd file in one of the user's folders (preview read from the file)
    Local(PathBuf),
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Brush,
    Image,
    ThreeD,
    Pose,
    Balloon,
    Frame,
    Action,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Brush, Kind::Image, Kind::ThreeD, Kind::Pose, Kind::Balloon, Kind::Frame, Kind::Action, Kind::Other];
    pub fn from_celsys(s: &str) -> Kind {
        match s {
            "brush" | "other_tool" => Kind::Brush,
            "image" | "catalog" => Kind::Image,
            "pose" => Kind::Pose,
            "balloon" => Kind::Balloon,
            "frame_template" => Kind::Frame,
            "auto_action" => Kind::Action,
            k if k.starts_with("3d") || k.ends_with("_v4") || k == "skysphere" || k == "proportion" => Kind::ThreeD,
            _ => Kind::Other,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Brush => tr("Brushes and tools", "ブラシとツール", "Pincéis e ferramentas"),
            Kind::Image => tr("Images and textures", "画像とテクスチャ", "Imagens e texturas"),
            Kind::ThreeD => tr("3D models", "3Dモデル", "Modelos 3D"),
            Kind::Pose => tr("Poses", "ポーズ", "Poses"),
            Kind::Balloon => tr("Balloons", "フキダシ", "Balões"),
            Kind::Frame => tr("Frame templates", "コマ枠テンプレート", "Modelos de quadro"),
            Kind::Action => tr("Auto actions", "オートアクション", "Ações automáticas"),
            Kind::Other => tr("Other", "その他", "Outros"),
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Kind::Brush => tr("Brush", "ブラシ", "Pincel"),
            Kind::Image => tr("Image", "画像", "Imagem"),
            Kind::ThreeD => "3D",
            Kind::Pose => tr("Pose", "ポーズ", "Pose"),
            Kind::Balloon => tr("Balloon", "フキダシ", "Balão"),
            Kind::Frame => tr("Frame", "コマ枠", "Quadro"),
            Kind::Action => tr("Action", "アクション", "Ação"),
            Kind::Other => tr("Other", "その他", "Outro"),
        }
    }
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Kind::Brush => Icon::Brush,
            Kind::Image => Icon::Image,
            Kind::ThreeD => Icon::Cube,
            Kind::Pose => Icon::Pose,
            Kind::Balloon => Icon::Bubble,
            Kind::Frame => Icon::Frame,
            Kind::Action => Icon::Bolt,
            Kind::Other => Icon::Layers,
        }
    }
    pub fn tint(self) -> egui::Color32 {
        use crate::theme::*;
        match self {
            Kind::Brush => ACCENT(),
            Kind::Image => OK(),
            Kind::ThreeD => VIOLET(),
            Kind::Pose => WARN(),
            Kind::Balloon => ACCENT_GLOW(),
            Kind::Frame => TEXT_MID(),
            Kind::Action => DANGER(),
            Kind::Other => TEXT_LOW(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Material {
    pub uuid: String,
    pub name: String,
    pub kind: Kind,
    pub tags: Vec<String>,
    pub search: String, // lowercase name + tags, built once
    pub thumb: Thumb,
    pub folder: Option<PathBuf>,
    pub downloaded: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteKind {
    Update,
    Event,
    Materials,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub kind: NoteKind,
    pub title: Tr,
    pub summary: Tr,
    pub date: (i32, usize, u32),
    /// Celsys site; the language segment is added when opened
    pub site: &'static str,
    pub unread: bool,
}

impl Note {
    pub fn title(&self) -> &'static str {
        pick(&self.title)
    }
    pub fn summary(&self) -> &'static str {
        pick(&self.summary)
    }
    pub fn date(&self) -> String {
        short_date(self.date.0, self.date.1, self.date.2)
    }
    pub fn url(&self) -> String {
        web(self.site)
    }
}

/// "Nov 30, 2026" · "2026年11月30日" · "30 nov 2026"
pub fn short_date(y: i32, m: usize, d: u32) -> String {
    let i = m.clamp(1, 12) - 1;
    match lang() {
        Lang::En => format!("{} {d}, {y}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][i]),
        Lang::Ja => format!("{y}年{m}月{d}日"),
        Lang::Pt => format!("{d} {} {y}", ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"][i]),
        _ => table_date(false, y, m, d, 0).unwrap_or_default(),
    }
}

pub struct Catalog {
    pub docs: Vec<Doc>,
    pub materials: Vec<Material>,
    pub notes: Vec<Note>,
    pub source: String,
    pub load_ms: f64,
}

// ---------------------------------------------------------------- paths

pub fn celsys_common() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    Path::new(&appdata).join(r"CELSYSUserData\CELSYS\CLIPStudioCommon")
}

pub fn paint_exe() -> Option<PathBuf> {
    let base = Path::new(r"C:\Program Files\CELSYS");
    let direct = base.join(r"CLIP STUDIO 1.5\CLIP STUDIO PAINT\CLIPStudioPaint.exe");
    if direct.exists() {
        return Some(direct);
    }
    for e in std::fs::read_dir(base).ok()?.flatten() {
        let p = e.path().join(r"CLIP STUDIO PAINT\CLIPStudioPaint.exe");
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Celsys stores paths Mac OS 9 style: `C::Users:name:x.clip`, `.:95:78:<uuid>`.
pub fn hfs_to_windows(hfs: &str, relative_base: &Path) -> PathBuf {
    if let Some(rest) = hfs.strip_prefix(".:") {
        let mut p = relative_base.to_path_buf();
        for part in rest.split(':') {
            p.push(part);
        }
        return p;
    }
    if let Some((drive, rest)) = hfs.split_once("::") {
        let mut s = format!("{drive}:\\");
        s.push_str(&rest.replace(':', "\\"));
        return PathBuf::from(s);
    }
    PathBuf::from(hfs.replace(':', "\\"))
}

fn material_folder(path: &str) -> PathBuf {
    let common = celsys_common().join("Material");
    if let Some(rest) = path.strip_prefix(".:") {
        let mut parts = rest.split(':');
        if let Some(first) = parts.next() {
            if first.starts_with("Install") {
                let mut p = PathBuf::from(r"C:\ProgramData\CELSYS\CLIPStudio\Common\Material\Install");
                for part in parts {
                    p.push(part);
                }
                return p;
            }
        }
    }
    hfs_to_windows(path, &common)
}

fn open_ro(path: &Path) -> rusqlite::Result<Connection> {
    // Read-only + no mutex: the Paint may be open and holding its own locks.
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
}

// ---------------------------------------------------------------- real data

pub fn load_real() -> Result<Catalog, String> {
    let t0 = std::time::Instant::now();
    let common = celsys_common();
    let doc_db = open_ro(&common.join(r"DocumentDB\CatalogDocument.cmdb")).map_err(|e| e.to_string())?;
    let mut st = doc_db
        .prepare(
            "SELECT m.DocumentName, m.UpdateTime, m.CreateTime, IFNULL(m.WorkingTime,0), m.Path, m.DocumentPath,
                    IFNULL(c.CloudSync,0), IFNULL(c.Favorite,0), IFNULL(c.TeamProduction,0), m.CatalogUuid, m.CloudSyncTime
             FROM DocumentModifier m LEFT JOIN CatalogMetaData c ON c.ModifierID = m._PW_ID",
        )
        .map_err(|e| e.to_string())?;
    let doc_base = common.join("Document");
    let docs: Vec<Doc> = st
        .query_map([], |r| {
            let name: String = r.get::<_, Option<String>>(0)?.unwrap_or_default();
            let path: String = r.get::<_, Option<String>>(4)?.unwrap_or_default();
            let dpath: Option<String> = r.get(5)?;
            let cloud: i64 = r.get(6)?;
            let sync_time: Option<String> = r.get(10)?;
            let folder = hfs_to_windows(&path, &doc_base);
            let thumb = folder.join(r"thumbnail\thumbnail.png");
            Ok(Doc {
                uuid: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
                name,
                updated: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                created: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                working_ms: r.get(3)?,
                loc: if cloud != 0 || sync_time.is_some() { Loc::Synced } else { Loc::Local },
                favorite: r.get::<_, i64>(7)? != 0,
                team: r.get::<_, i64>(8)? != 0,
                thumb: Thumb::File(thumb),
                file: dpath.map(|d| hfs_to_windows(&d, &doc_base)),
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mat_db = open_ro(&common.join(r"MaterialDB\CatalogMaterial.cmdb")).map_err(|e| e.to_string())?;
    let mut st = mat_db
        .prepare(
            "SELECT m.MaterialName, m.Path, IFNULL(c.MaterialKind,''), IFNULL(i.FreeWord,''), m.CatalogUuid, IFNULL(c.Downloaded,0)
             FROM MaterialModifier m
             LEFT JOIN CatalogMetaData c ON c.ModifierID = m._PW_ID
             LEFT JOIN MaterialInterpret i ON i.ModifierID = m._PW_ID",
        )
        .map_err(|e| e.to_string())?;
    let materials: Vec<Material> = st
        .query_map([], |r| {
            let name: String = r.get::<_, Option<String>>(0)?.unwrap_or_default();
            let path: String = r.get::<_, Option<String>>(1)?.unwrap_or_default();
            let kind = Kind::from_celsys(&r.get::<_, String>(2)?);
            let free: String = r.get(3)?;
            let folder = material_folder(&path);
            let thumb = folder.join(r"thumbnail\thumbnail.png");
            let tags: Vec<String> = free.split('\t').skip(1).filter(|t| !t.is_empty()).map(str::to_string).collect();
            Ok(Material {
                uuid: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                search: format!("{} {}", name, tags.join(" ")).to_lowercase(),
                name,
                kind,
                tags,
                thumb: Thumb::File(thumb),
                folder: Some(folder),
                downloaded: r.get::<_, i64>(5)? != 0 || !path.starts_with(".:Install"),
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut docs = docs;
    docs.sort_by(|a, b| b.updated.cmp(&a.updated));
    Ok(Catalog {
        docs,
        materials,
        notes: sample_notes(),
        source: "Local Clip Studio catalogs (read-only)".into(),
        load_ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

// ---------------------------------------------------------------- demo data

fn rng(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

pub fn load_demo() -> Catalog {
    let t0 = std::time::Instant::now();
    let mut s = 0x9E3779B97F4A7C15u64;
    let names = [
        "Illustration 1207", "Character turnaround", "Illustration 1202", "Forest light study",
        "Illustration 1121", "Full body sheet", "Illustration 1111", "Comic page 04",
        "Animation test 03", "Character lineup", "Light study — forest", "Zine cover vol.2",
        "Cat sketches", "Sketch", "Night city background", "Hands study", "Pose turnaround",
        "Webtoon ep.04", "Autumn palette", "Illustration 1019", "Illustration 1020", "Illustration 1022",
        "Illustration 1102", "Illustration 1024", "Illustration 1104", "Illustration 1031",
        "Illustration 1008", "Illustration 1006", "Illustration 0919", "Illustration 0928",
        "Illustration 0924", "Illustration 0925", "Animation test 01", "Illustration 0810",
        "Portrait", "Shop mascot", "Fabric folds study", "Chibi set", "Short storyboard",
        "Illustration 0729", "Illustration 0803", "Illustration 0805",
    ];
    let mut docs = Vec::new();
    let mut day = 7i64; // days back from 2026-12-07
    for (i, n) in names.iter().enumerate() {
        let r = rng(&mut s);
        day += (r % 3) as i64;
        let (y, m, d) = civil_from_days(days_from_civil(2026, 12, 7) - day + 7);
        let hh = (r >> 8) % 24;
        let mm = (r >> 16) % 60;
        docs.push(Doc {
            uuid: format!("demo-{i}"),
            name: n.to_string(),
            updated: format!("{y:04}{m:02}{d:02}{hh:02}{mm:02}00"),
            created: String::new(),
            working_ms: ((r >> 20) % 18_000_000 + 600_000) as i64,
            loc: if r % 3 == 0 { Loc::Synced } else { Loc::Local },
            favorite: r % 7 == 0,
            team: r % 11 == 0,
            thumb: Thumb::Demo(r, (r >> 40) as u8 % 4),
            file: None,
        });
    }
    docs[0].updated = "20261207015800".into();

    let mat_names: [(&str, Kind, &str); 24] = [
        ("Ink pen", Kind::Brush, "ink pen line"),
        ("Leaf scatter", Kind::Brush, "leaves nature"),
        ("Soft airbrush", Kind::Brush, "airbrush soft"),
        ("Dust particles", Kind::Brush, "dust particles light"),
        ("Clean lineart", Kind::Brush, "line outline"),
        ("Watercolor wash", Kind::Brush, "watercolor paint"),
        ("Stripe pattern", Kind::Brush, "stripes pattern"),
        ("Hair strands", Kind::Brush, "hair strands"),
        ("Paper texture brush", Kind::Brush, "texture paper"),
        ("Halftone texture pack", Kind::Image, "texture halftone"),
        ("Lace ribbon", Kind::Image, "lace decoration"),
        ("Tree silhouettes", Kind::Image, "trees landscape"),
        ("Room props set", Kind::ThreeD, "interior props"),
        ("Courtyard fountain", Kind::ThreeD, "fountain building"),
        ("Cat ears", Kind::ThreeD, "ears accessory"),
        ("Character model A", Kind::ThreeD, "character"),
        ("Head model", Kind::ThreeD, "head 3d"),
        ("Body model", Kind::ThreeD, "body"),
        ("Sitting cross-legged", Kind::Pose, "pose sitting"),
        ("Running", Kind::Pose, "pose action"),
        ("Shout balloon", Kind::Balloon, "speech shout"),
        ("4-panel frames", Kind::Frame, "comic layout"),
        ("Glossy leather action", Kind::Action, "gloss leather"),
        ("Phone prop", Kind::ThreeD, "phone object"),
    ];
    let mut materials = Vec::new();
    for k in 0..1709usize {
        let (n, kind, tags) = mat_names[k % mat_names.len()];
        let r = rng(&mut s);
        let name = if k < mat_names.len() { n.to_string() } else { format!("{n} {}", k / mat_names.len() + 1) };
        let tags: Vec<String> = tags.split(' ').map(str::to_string).collect();
        materials.push(Material {
            uuid: format!("m{k}"),
            search: format!("{} {}", name, tags.join(" ")).to_lowercase(),
            name,
            kind,
            tags,
            thumb: Thumb::Demo(r, 10 + kind as u8),
            folder: None,
            downloaded: k % 5 == 0,
        });
    }
    Catalog {
        docs,
        materials,
        notes: sample_notes(),
        source: "Demo mode (generated art)".into(),
        load_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}

pub fn sample_notes() -> Vec<Note> {
    vec![
        Note {
            kind: NoteKind::Update,
            title: ["Clip Studio Paint EX 5.2 is out", "CLIP STUDIO PAINT EX 5.2 公開", "Clip Studio Paint EX 5.2 disponível"],
            summary: [
                "Try the latest version free: new features for manga, webtoon and animation, and handier tools.",
                "最新版を無料で試せます。マンガ・ウェブトゥーン・アニメーション向けの新機能と、使いやすくなったツール。",
                "Teste grátis a versão mais recente: novos recursos para mangá, webtoon e animação, e ferramentas mais práticas.",
            ],
            date: (2026, 11, 30),
            site: "https://www.clipstudio.net/",
            unread: true,
        },
        Note {
            kind: NoteKind::Event,
            title: ["Submit your “Tips of the Month”", "「今月のTIPS」募集中", "Envie seu “Tips do Mês”"],
            summary: [
                "US$10,000 in prizes every month. Topics: clothing folds, proportions without redrawing, and your own calendar.",
                "毎月賞金総額1万米ドル。テーマは服のしわ、描き直さないプロポーション調整、オリジナルカレンダー。",
                "US$ 10.000 em prêmios todo mês. Temas: dobras nas roupas, proporções sem redesenhar e calendário próprio.",
            ],
            date: (2026, 11, 30),
            site: "https://tips.clip-studio.com/",
            unread: true,
        },
        Note {
            kind: NoteKind::Materials,
            title: ["Favorite Christmas materials — #CSPChristmas", "お気に入りのクリスマス素材 #CSPChristmas", "Materiais favoritos de Natal — #CSPChristmas"],
            summary: [
                "Share your favorite holiday materials on social media for a chance to win Clippy. Until Dec 16.",
                "お気に入りのクリスマス素材をSNSでシェアしてCLIPPYを当てよう。12月16日まで。",
                "Compartilhe seus materiais natalinos favoritos nas redes e concorra a Clippy. Até 16/12.",
            ],
            date: (2026, 11, 28),
            site: "https://assets.clip-studio.com/",
            unread: true,
        },
        Note {
            kind: NoteKind::Event,
            title: ["Learn creative processes with videos", "動画で制作の流れを学ぶ", "Aprenda processos de criação com vídeos"],
            summary: [
                "Dynamic animation: the timeline and frames explained in a video tutorial.",
                "躍動感のあるアニメーション：タイムラインとフレームを動画講座で解説。",
                "Animações dinâmicas: linha do tempo e frames explicados em um tutorial em vídeo.",
            ],
            date: (2026, 11, 20),
            site: "https://tips.clip-studio.com/",
            unread: false,
        },
    ]
}

// ---------------------------------------------------------------- hub state

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HubState {
    /// None = follow the Windows display language
    pub lang: Option<Lang>,
    /// 0 = follow Windows, 1 = light, 2 = dark
    pub theme: u8,
    pub favorites: HashSet<String>,
    pub aliases: HashMap<String, String>,
    pub hidden: HashSet<String>,
    pub read_notes: HashSet<String>,
    pub reduce_motion: bool,
    /// materials starred in the Hub (kept locally, works offline)
    pub assets_saved: Vec<crate::web::Card>,
    /// folders whose .clip and .psd files appear in Projects (read only)
    pub folders: Vec<String>,
    /// false until the folder list was set up once (then D:\ is suggested if it exists)
    pub folders_chosen: bool,
}

pub fn state_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    Path::new(&appdata).join("ClipStudioHub").join("state.json")
}

impl HubState {
    pub fn load() -> Self {
        std::fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let p = state_path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }
}

// ---------------------------------------------------------------- time

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Seconds since epoch of a Celsys timestamp (treated as local wall-clock).
pub fn stamp_secs(s: &str) -> Option<i64> {
    if s.len() < 14 {
        return None;
    }
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let days = days_from_civil(n(0, 4)?, n(4, 6)?, n(6, 8)?);
    Some(days * 86400 + n(8, 10)? * 3600 + n(10, 12)? * 60 + n(12, 14)?)
}

pub fn now_local_secs(demo: bool) -> i64 {
    if demo {
        return stamp_secs("20261207060000").unwrap();
    }
    let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    utc + local_offset_secs()
}

#[repr(C)]
struct SystemTime16 {
    y: u16,
    mo: u16,
    dow: u16,
    d: u16,
    h: u16,
    mi: u16,
    s: u16,
    ms: u16,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(t: *mut SystemTime16);
    fn GetSystemTime(t: *mut SystemTime16);
}
fn local_offset_secs() -> i64 {
    unsafe {
        let mut a = std::mem::zeroed::<SystemTime16>();
        let mut b = std::mem::zeroed::<SystemTime16>();
        GetLocalTime(&mut a);
        GetSystemTime(&mut b);
        let f = |t: &SystemTime16| days_from_civil(t.y as i64, t.mo as i64, t.d as i64) * 86400 + t.h as i64 * 3600 + t.mi as i64 * 60;
        let off = f(&a) - f(&b);
        (off as f64 / 900.0).round() as i64 * 900
    }
}

pub fn relative(stamp: &str, now: i64) -> String {
    let Some(t) = stamp_secs(stamp) else { return "—".into() };
    let d = (now - t).max(0);
    match d {
        0..=59 => tr("just now", "たった今", "agora mesmo").into(),
        60..=3599 => fill(tr("{} min ago", "{}分前", "há {} min"), &[&(d / 60)]),
        3600..=86399 => fill(tr("{} h ago", "{}時間前", "há {} h"), &[&(d / 3600)]),
        86400..=172799 => tr("yesterday", "昨日", "ontem").into(),
        _ if d < 86400 * 30 => fill(tr("{} days ago", "{}日前", "há {} dias"), &[&(d / 86400)]),
        _ => {
            let mo: usize = stamp[4..6].parse().unwrap_or(1);
            short_date(stamp[0..4].parse().unwrap_or(2026), mo, stamp[6..8].parse().unwrap_or(1))
        }
    }
}

pub fn hours(ms: i64) -> String {
    let mins = ms / 60_000;
    if mins < 60 {
        match lang() {
            Lang::Ja => format!("{mins}分"),
            _ => format!("{mins} min"),
        }
    } else {
        match lang() {
            Lang::Ja => format!("{}時間{:02}分", mins / 60, mins % 60),
            _ => format!("{}h {:02}m", mins / 60, mins % 60),
        }
    }
}
