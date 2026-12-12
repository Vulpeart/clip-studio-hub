//! Community picks from CLIP STUDIO ASSETS — the same lists the official site shows
//! ("Today's top materials", "New", banners, categories), with real images and links.
//!
//! Offline first: the last feed is kept on disk and shown instantly at startup; one
//! background thread refreshes it (on start if older than 20 min, then every 30 min).
//! Nothing here ever runs on the UI thread, and nothing is ever sent to the site
//! besides a plain page request — no account, no cookies, no login.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SITE: &str = "https://assets.clip-studio.com";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) ClipStudioHub/0.2";
const REFRESH_SECS: u64 = 30 * 60;
const STALE_SECS: i64 = 20 * 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Card {
    pub id: u64,
    pub title: String,
    pub kind: String,
    pub author: String,
    pub avatar: String,
    pub thumb: String,
    pub downloads: u64,
    /// e.g. [("free","Free")] or [("gold","100 G"), ("cp","100 CP")]
    pub price: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    pub more: String,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Banner {
    pub img: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Category {
    pub title: String,
    pub img: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Feed {
    pub fetched: i64,
    pub lang: String,
    pub banners: Vec<Banner>,
    pub sections: Vec<Section>,
    pub categories: Vec<Category>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Detail {
    pub id: u64,
    pub title: String,
    pub original_title: String,
    pub author: String,
    pub avatar: String,
    pub thumb: String,
    pub downloads: u64,
    pub favorites: u64,
    pub lead: String,
    pub kind: String,
    pub tags: Vec<String>,
    pub software: Vec<String>,
    pub published: String,
    pub updated: String,
    pub images: Vec<String>,
}

/// What the background thread reports to the UI.
pub enum Msg {
    Feed(Feed, bool), // feed, from_network
    Offline(String),
    Detail(Detail),
    DetailFailed(u64),
}

impl Card {
    pub fn url(&self, lang: &str) -> String {
        format!("{SITE}/{lang}/detail?id={}", self.id)
    }
    pub fn is_free(&self) -> bool {
        self.price.iter().any(|(k, _)| k == "free")
    }
}

// ---------------------------------------------------------------- disk cache

pub fn cache_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
    Path::new(&base).join("ClipStudioHub").join("web")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Where a remote image lives on disk once downloaded.
pub fn img_path(url: &str) -> PathBuf {
    cache_dir().join("img").join(format!("{:016x}", fnv(url)))
}

fn feed_path(lang: &str) -> PathBuf {
    cache_dir().join(format!("feed-{lang}.json"))
}

fn detail_path(lang: &str, id: u64) -> PathBuf {
    cache_dir().join("detail").join(format!("{lang}-{id}.json"))
}

pub fn load_cached(lang: &str) -> Option<Feed> {
    serde_json::from_str(&std::fs::read_to_string(feed_path(lang)).ok()?).ok()
}

fn save<T: Serialize>(path: &Path, v: &T) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string(v) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

/// Drops cached images nobody has looked at for two weeks. Only touches our own folder.
fn prune_images() {
    let Ok(rd) = std::fs::read_dir(cache_dir().join("img")) else { return };
    let limit = SystemTime::now() - Duration::from_secs(14 * 86400);
    for e in rd.flatten() {
        if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < limit) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// ---------------------------------------------------------------- network

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(UA)
        .build()
        .into()
}

fn get_text(url: &str) -> Result<String, String> {
    agent().get(url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())
}

/// Downloads one image into the cache (atomic rename, so a half file is never decoded).
pub fn fetch_image(url: &str) -> Option<PathBuf> {
    let path = img_path(url);
    if path.exists() {
        // touch: keeps images that are still in use out of the prune
        let _ = std::fs::File::options().append(true).open(&path).and_then(|f| f.set_modified(SystemTime::now()));
        return Some(path);
    }
    let bytes = agent().get(url).call().ok()?.body_mut().with_config().limit(16 << 20).read_to_vec().ok()?;
    let _ = std::fs::create_dir_all(path.parent()?);
    let tmp = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&tmp, bytes).ok()?;
    std::fs::rename(&tmp, &path).ok()?;
    Some(path)
}

/// Starts the feed thread: cached feed first (instant), then the network.
pub fn start(lang: String, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("assets-feed".into())
        .spawn(move || {
            let mut fresh_at = 0i64;
            if let Some(f) = load_cached(&lang) {
                fresh_at = f.fetched;
                // a feed fetched minutes ago is as good as live: no second download
                let fresh = now() - fresh_at < STALE_SECS;
                if tx.send(Msg::Feed(f, fresh)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            prune_images();
            loop {
                if now() - fresh_at >= STALE_SECS {
                    let msg = match fetch_feed(&lang) {
                        Ok(f) => {
                            save(&feed_path(&lang), &f);
                            fresh_at = f.fetched;
                            Msg::Feed(f, true)
                        }
                        Err(e) => Msg::Offline(e),
                    };
                    if tx.send(msg).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_secs(REFRESH_SECS));
                fresh_at = 0;
            }
        })
        .ok();
}

pub fn fetch_feed(lang: &str) -> Result<Feed, String> {
    let html = get_text(&format!("{SITE}/{lang}/"))?;
    let feed = parse_home(&html, lang);
    if feed.sections.iter().all(|s| s.cards.is_empty()) {
        return Err("the page had no materials".into());
    }
    Ok(feed)
}

/// Loads one material page on a short-lived thread (cache first, then network).
pub fn load_detail(lang: String, id: u64, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let path = detail_path(&lang, id);
        let cached: Option<Detail> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok());
        if let Some(d) = cached.clone() {
            let _ = tx.send(Msg::Detail(d));
            ctx.request_repaint();
        }
        match get_text(&format!("{SITE}/{lang}/detail?id={id}")).map(|h| parse_detail(&h, id)) {
            Ok(d) if !d.title.is_empty() => {
                save(&path, &d);
                let _ = tx.send(Msg::Detail(d));
            }
            _ if cached.is_none() => {
                let _ = tx.send(Msg::DetailFailed(id));
            }
            _ => {}
        }
        ctx.request_repaint();
    });
}

// ---------------------------------------------------------------- HTML parsing
// The site is server-rendered; a handful of stable class names is all we need.

fn after<'a>(s: &'a str, pat: &str) -> Option<&'a str> {
    s.find(pat).map(|i| &s[i + pat.len()..])
}
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let r = after(s, a)?;
    Some(&r[..r.find(b)?])
}

pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Keeps line breaks (`<br>`) for multi-line text such as a material's lead.
fn clean_lines(s: &str) -> String {
    s.replace("<br />", "\n").replace("<br/>", "\n").replace("<br>", "\n").lines().map(clean).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn abs(u: &str) -> String {
    let u = u.replace("&amp;", "&");
    if u.starts_with("//") {
        format!("https:{u}")
    } else if u.starts_with('/') {
        format!("{SITE}{u}")
    } else {
        u
    }
}

fn num(s: &str) -> u64 {
    s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)
}

/// Text of the first `data-translated-text` element (falls back to the whole block).
fn translated(block: &str) -> String {
    after(block, "data-translated-text")
        .and_then(|r| after(r, ">"))
        .and_then(|r| r.find("</").map(|i| clean(&r[..i])))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| clean(block))
}

fn parse_card(c: &str) -> Option<Card> {
    if c.contains("{{") {
        return None; // client-side template, not a real card
    }
    let id = between(c, "detail?id=", "\"").map(num)?;
    let h6 = between(c, "<h6", "</h6>").unwrap_or("");
    let author_block = between(c, "materialCard__cardAuthor", "</a>").unwrap_or("");
    let mut price = vec![];
    if let Some(ul) = between(c, "materialCard__price\"", "</ul>") {
        for li in ul.split("<li").skip(1) {
            let kind = if li.starts_with(" class=\"materialCard__priceFree") {
                "free"
            } else if li.contains("priceGold") {
                "gold"
            } else {
                "cp"
            };
            let text = clean(&li[li.find('>').map_or(0, |i| i + 1)..li.find("</li>").unwrap_or(li.len())]);
            if !text.is_empty() {
                price.push((kind.to_string(), text));
            }
        }
    }
    Some(Card {
        id,
        title: translated(after(h6, ">").unwrap_or(h6)),
        kind: after(c, "materialCard__materialTypeLink").and_then(|r| between(r, ">", "</a>")).map(clean).unwrap_or_default(),
        author: between(author_block, "<p>", "</p>").map(clean).unwrap_or_default(),
        avatar: between(author_block, "<img src=\"", "\"").map(abs).unwrap_or_default(),
        thumb: after(c, "materialCard__thumbmailImage").and_then(|r| between(r, "src=\"", "\"")).map(abs).unwrap_or_default(),
        downloads: between(c, "materialCard__favoriteCount\">", "</div>").and_then(|s| after(s, "</i>")).map(num).unwrap_or(0),
        price,
    })
}

pub fn parse_home(html: &str, lang: &str) -> Feed {
    let mut feed = Feed { fetched: now(), lang: lang.to_string(), ..Default::default() };

    // banner carousel
    if let Some(car) = between(html, "id=\"carousel_banners\"", "</section>") {
        for a in car.split("<a class=\"carousel__link\" href=\"").skip(1) {
            let url = abs(&a[..a.find('"').unwrap_or(0)]);
            if let Some(img) = between(a, "src=\"", "\"") {
                let b = Banner { img: abs(img), url };
                if !feed.banners.iter().any(|x| x.img == b.img) {
                    feed.banners.push(b);
                }
            }
        }
    }

    // material sections
    for chunk in html.split("<div class=\"materialHeader index\">").skip(1) {
        let Some(h4) = between(chunk, "<h4>", "</h4>") else { continue };
        let title = clean(h4.split("<small>").next().unwrap_or(""));
        let more = between(h4, "href=\"", "\"").map(abs).unwrap_or_default();
        let body = chunk.split("recommendedMaterialBanners").next().unwrap_or(chunk);
        let cards: Vec<Card> = body.split("<li class=\"materialCard\"").skip(1).filter_map(parse_card).collect();
        if !title.is_empty() && !cards.is_empty() {
            feed.sections.push(Section { title, more, cards });
        }
    }

    // "Recommended Materials" category tiles
    if let Some(rec) = after(html, "<div class=\"recommendedMaterialBanners\"") {
        let rec = &rec[..rec.find("</section>").unwrap_or(rec.len().min(20_000))];
        for a in rec.split("<a href=\"").skip(1) {
            let url = abs(&a[..a.find('"').unwrap_or(0)]);
            if let (Some(img), Some(alt)) = (between(a, "<img src=\"", "\""), between(a, "alt=\"", "\"")) {
                feed.categories.push(Category { title: clean(alt), img: abs(img), url });
            }
        }
    }
    feed
}

pub fn parse_detail(html: &str, id: u64) -> Detail {
    let info = between(html, "class=\"materialInformation__basicInfoContainer\"", "commonButtonContainer").unwrap_or("");
    let title_block = after(info, "materialInformation__title").and_then(|r| between(r, ">", "</h1>")).unwrap_or("");
    let author = between(info, "materialInformation__author", "</a>").unwrap_or("");
    let area = between(html, "<section class=\"materialDetailArea\">", "</section>").unwrap_or("");
    let zone = |name: &str| -> Vec<String> {
        area.split("materialDetailArea__zone")
            .find(|z| between(z, "materialDetailArea__title\">", "</div>").is_some_and(|t| clean(t) == name))
            .map(|z| z.split("materialDetailArea__button\"").skip(1).filter_map(|b| between(b, ">", "</a>")).map(clean).collect())
            .unwrap_or_default()
    };
    let meta = |label: &str| between(area, label, "</p>").map(clean).unwrap_or_default();
    let lead = between(html, "<div class=\"materialLead\">", "</div>")
        .map(|b| after(b, "data-translated-text").and_then(|r| after(r, ">")).and_then(|r| r.find("</span>").map(|i| clean_lines(&r[..i]))).unwrap_or_else(|| clean_lines(b)))
        .unwrap_or_default();
    let mut images = vec![];
    if let Some(desc) = between(html, "materialDescriptionContent", "data-original-text") {
        for s in desc.split("<img src=\"").skip(1) {
            if let Some(u) = s.split('"').next() {
                images.push(abs(u));
            }
        }
    }
    let kinds = zone("Type");
    Detail {
        id,
        title: translated(title_block),
        original_title: between(title_block, "data-original-text>", "</span>").map(clean).unwrap_or_default(),
        author: between(author, "materialInformation__authorName\">", "</span>").map(clean).unwrap_or_default(),
        avatar: between(author, "<img src=\"", "\"").map(abs).unwrap_or_default(),
        thumb: between(info, "<img src=\"", "\"").map(abs).unwrap_or_default(),
        downloads: after(info, "downloadCount__count").and_then(|r| between(r, ">", "</span>")).map(num).unwrap_or(0),
        favorites: between(html, "data-favorite-count=\"", "\"").map(num).unwrap_or(0),
        lead,
        kind: if kinds.is_empty() { zone("種類").join(", ") } else { kinds.join(", ") },
        tags: zone("Tag"),
        software: zone("Compatible software"),
        published: meta("Published :</span>"),
        updated: meta("Last updated :</span>"),
        images,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_saved_pages() {
        let dir = std::env::var("WEB_FIXTURES").unwrap_or_default();
        if let Ok(h) = std::fs::read_to_string(format!("{dir}/home.html")) {
            let f = super::parse_home(&h, "en-us");
            println!("{:#?}", (&f.banners, f.sections.iter().map(|s| (&s.title, s.cards.len(), s.cards.first())).collect::<Vec<_>>(), &f.categories));
            assert!(f.sections.len() >= 3);
        }
        if let Ok(h) = std::fs::read_to_string(format!("{dir}/d.html")) {
            let d = super::parse_detail(&h, 1910183);
            println!("{d:#?}");
            assert_eq!(d.favorites, 6788);
        }
    }
}
