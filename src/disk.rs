//! Disk-side helpers, all read-only:
//! * `scan_caches` measures the folders where Clip Studio keeps caches and backups.
//!   It only reads sizes; it never opens, moves or deletes a file, and it never
//!   looks inside the Certification folder.
//! * `watch_catalogs` notices when Clip Studio adds materials or saves a document
//!   (the catalog files change) and reloads the catalogs in the background.

use crate::data::{celsys_common, load_real, Catalog};
use crate::i18n::Tr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime};

pub struct CacheEntry {
    pub name: Tr,
    pub what: Tr,
    pub path: PathBuf,
    pub bytes: u64,
    pub files: u64,
    /// true for caches that Clip Studio Start builds for itself
    pub cache: bool,
}

pub struct CacheReport {
    pub entries: Vec<CacheEntry>,
    pub ms: f64,
}

impl CacheReport {
    pub fn total(&self) -> u64 {
        self.entries.iter().map(|e| e.bytes).sum()
    }
    pub fn cache_total(&self) -> u64 {
        self.entries.iter().filter(|e| e.cache).map(|e| e.bytes).sum()
    }
}

fn walk(p: &Path, bytes: &mut u64, files: &mut u64) {
    let Ok(rd) = std::fs::read_dir(p) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(&e.path(), bytes, files);
        } else if let Ok(m) = e.metadata() {
            *bytes += m.len();
            *files += 1;
        }
    }
}

pub fn scan_caches() -> CacheReport {
    let t0 = Instant::now();
    let roaming = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let celsys = roaming.join("CELSYS");
    let mut list: Vec<(Tr, Tr, PathBuf, bool)> = vec![(
        ["Start · document cache", "START・ドキュメントキャッシュ", "Start · cache de documentos"],
        ["Copies of .clip files kept by Clip Studio Start (promenade\\dbcache)", "CLIP STUDIOが保持する.clipファイルのコピー（promenade\\dbcache）", "Cópias de arquivos .clip guardadas pelo Clip Studio Start (promenade\\dbcache)"],
        celsys.join(r"promenade\dbcache"),
        true,
    )];
    // one folder per installed version of Start (e.g. CLIPStudio\1.5.0)
    if let Ok(rd) = std::fs::read_dir(celsys.join("CLIPStudio")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("Certification") || !e.path().is_dir() {
                continue;
            }
            list.push((
                ["Start · web cache", "START・Webキャッシュ", "Start · cache web"],
                ["WebView2 cache of the Start window (CacheData)", "STARTの画面を表示するWebView2のキャッシュ（CacheData）", "Cache WebView2 da janela do Start (CacheData)"],
                e.path().join("CacheData"),
                true,
            ));
            list.push((
                ["Start · browser profile", "START・ブラウザープロファイル", "Start · perfil do navegador"],
                ["WebView2 profile of the Start window (WebView)", "STARTの画面のWebView2プロファイル（WebView）", "Perfil WebView2 da janela do Start (WebView)"],
                e.path().join("WebView"),
                true,
            ));
        }
    }
    let user = roaming.join(r"CELSYSUserData\CELSYS");
    list.push((
        ["Paint · first backups", "PAINT・初回バックアップ", "Paint · backups iniciais"],
        ["Backups Paint makes when a file is first opened", "ファイルを最初に開いたときのPAINTのバックアップ", "Backups que o Paint faz ao abrir um arquivo"],
        user.join(r"CLIPStudioPaintData\InitialBackup"),
        false,
    ));
    list.push((
        ["Paint · document backups", "PAINT・ドキュメントバックアップ", "Paint · backups de documentos"],
        ["Automatic backups of your artworks", "作品の自動バックアップ", "Backups automáticos das suas obras"],
        user.join(r"CLIPStudioPaintData\DocumentBackup"),
        false,
    ));
    list.push((
        ["Installed materials", "インストール済み素材", "Materiais instalados"],
        ["Brushes, images and 3D you downloaded — not a cache", "ダウンロードしたブラシ・画像・3D（キャッシュではありません）", "Pincéis, imagens e 3D que você baixou — não é cache"],
        celsys_common().join("Material"),
        false,
    ));
    let entries = list
        .into_iter()
        .filter(|(_, _, p, _)| p.is_dir())
        .map(|(name, what, path, cache)| {
            let (mut bytes, mut files) = (0, 0);
            walk(&path, &mut bytes, &mut files);
            CacheEntry { name, what, path, bytes, files, cache }
        })
        .collect();
    CacheReport { entries, ms: t0.elapsed().as_secs_f64() * 1000.0 }
}

pub fn fmt_bytes(b: u64) -> String {
    let mb = b as f64 / 1_048_576.0;
    let s = if mb >= 1024.0 { format!("{:.2} GB", mb / 1024.0) } else { format!("{mb:.0} MB") };
    if crate::i18n::decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}

fn stamp(paths: &[PathBuf]) -> Vec<Option<SystemTime>> {
    paths.iter().map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).collect()
}

/// Polls the catalog files' modification times every two seconds (a few
/// microseconds of work) and sends a fresh catalog when Clip Studio changes them.
pub fn watch_catalogs(tx: Sender<Catalog>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("catalog-watch".into())
        .spawn(move || {
            let common = celsys_common();
            let paths: Vec<PathBuf> = ["MaterialDB\\CatalogMaterial.cmdb", "DocumentDB\\CatalogDocument.cmdb"]
                .iter()
                .flat_map(|f| {
                    let p = common.join(f);
                    let wal = PathBuf::from(format!("{}-wal", p.display()));
                    [p, wal]
                })
                .collect();
            let mut last = stamp(&paths);
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let now = stamp(&paths);
                if now == last {
                    continue;
                }
                // let Clip Studio finish writing before reading
                std::thread::sleep(Duration::from_millis(600));
                last = stamp(&paths);
                if let Ok(cat) = load_real() {
                    if tx.send(cat).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        })
        .ok();
}
