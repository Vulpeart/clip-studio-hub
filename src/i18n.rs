//! 28 languages. English, Japanese and Portuguese are written beside the code that shows
//! them: `tr("Home", "ホーム", "Início")`. The other 25 live in `i18n/<code>.json`, keyed by
//! the English text, embedded in the exe and parsed only when that language is first used.
//! The language starts from the Windows display language and can be changed in Settings.
//!
//! To add or change a string: edit the `tr(...)` call, run `node i18n/extract.mjs`, then
//! translate the new keys and check them with `node i18n/check.mjs <codes>`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

macro_rules! langs {
    ($( $v:ident, $code:literal, $native:literal, $english:literal, $web:literal, $file:expr; )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum Lang { $($v),* }
        impl Lang {
            pub const ALL: &'static [Lang] = &[$(Lang::$v),*];
            /// Short code, as used on the command line (`--lang de`) and in `i18n/<code>.json`.
            pub fn code(self) -> &'static str { match self { $(Lang::$v => $code),* } }
            /// The language's own name, as shown in the picker.
            pub fn native(self) -> &'static str { match self { $(Lang::$v => $native),* } }
            /// English name, shown under the native one and used by the search in the picker.
            pub fn english(self) -> &'static str { match self { $(Lang::$v => $english),* } }
            /// Locale segment used by the Celsys websites (English where they have no page).
            pub fn web(self) -> &'static str { match self { $(Lang::$v => $web),* } }
            fn source(self) -> Option<&'static str> { match self { $(Lang::$v => $file),* } }
        }
    };
}

langs! {
    En,   "en",    "English",          "English",              "en-us", None;
    Ja,   "ja",    "日本語",            "Japanese",             "ja-jp", None;
    Pt,   "pt",    "Português",        "Portuguese (Brazil)",  "pt-br", None;
    Es,   "es",    "Español",          "Spanish",              "es-es", Some(include_str!("../i18n/es.json"));
    Fr,   "fr",    "Français",         "French",               "fr-fr", Some(include_str!("../i18n/fr.json"));
    De,   "de",    "Deutsch",          "German",               "de-de", Some(include_str!("../i18n/de.json"));
    It,   "it",    "Italiano",         "Italian",              "en-us", Some(include_str!("../i18n/it.json"));
    Nl,   "nl",    "Nederlands",       "Dutch",                "en-us", Some(include_str!("../i18n/nl.json"));
    Pl,   "pl",    "Polski",           "Polish",               "en-us", Some(include_str!("../i18n/pl.json"));
    Ru,   "ru",    "Русский",          "Russian",              "en-us", Some(include_str!("../i18n/ru.json"));
    Uk,   "uk",    "Українська",       "Ukrainian",            "en-us", Some(include_str!("../i18n/uk.json"));
    Tur,  "tr",    "Türkçe",           "Turkish",              "en-us", Some(include_str!("../i18n/tr.json"));
    Cs,   "cs",    "Čeština",          "Czech",                "en-us", Some(include_str!("../i18n/cs.json"));
    Ko,   "ko",    "한국어",             "Korean",               "ko-kr", Some(include_str!("../i18n/ko.json"));
    ZhCn, "zh-CN", "简体中文",           "Chinese (Simplified)", "en-us", Some(include_str!("../i18n/zh-CN.json"));
    ZhTw, "zh-TW", "繁體中文",           "Chinese (Traditional)","zh-tw", Some(include_str!("../i18n/zh-TW.json"));
    Vi,   "vi",    "Tiếng Việt",       "Vietnamese",           "en-us", Some(include_str!("../i18n/vi.json"));
    Id,   "id",    "Bahasa Indonesia", "Indonesian",           "en-us", Some(include_str!("../i18n/id.json"));
    Ms,   "ms",    "Bahasa Melayu",    "Malay",                "en-us", Some(include_str!("../i18n/ms.json"));
    Fil,  "fil",   "Filipino",         "Filipino",             "en-us", Some(include_str!("../i18n/fil.json"));
    Sv,   "sv",    "Svenska",          "Swedish",              "en-us", Some(include_str!("../i18n/sv.json"));
    Nb,   "nb",    "Norsk bokmål",     "Norwegian",            "en-us", Some(include_str!("../i18n/nb.json"));
    Da,   "da",    "Dansk",            "Danish",               "en-us", Some(include_str!("../i18n/da.json"));
    Fi,   "fi",    "Suomi",            "Finnish",              "en-us", Some(include_str!("../i18n/fi.json"));
    Hu,   "hu",    "Magyar",           "Hungarian",            "en-us", Some(include_str!("../i18n/hu.json"));
    Ro,   "ro",    "Română",           "Romanian",             "en-us", Some(include_str!("../i18n/ro.json"));
    El,   "el",    "Ελληνικά",         "Greek",                "en-us", Some(include_str!("../i18n/el.json"));
    Bg,   "bg",    "Български",        "Bulgarian",            "en-us", Some(include_str!("../i18n/bg.json"));
}

impl Lang {
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.iter().copied().find(|l| l.code().eq_ignore_ascii_case(code))
    }
    fn index(self) -> usize {
        self as usize
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    Lang::ALL.get(LANG.load(Ordering::Relaxed) as usize).copied().unwrap_or(Lang::En)
}

pub fn set_lang(l: Lang) {
    // parse the table now, not in the middle of the next frame
    let _ = table(l);
    LANG.store(l.index() as u8, Ordering::Relaxed);
}

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// Windows display language mapped to the closest supported one; English otherwise.
pub fn system_lang() -> Lang {
    let id = unsafe { GetUserDefaultUILanguage() };
    match id & 0x3ff {
        0x11 => Lang::Ja,
        0x16 => Lang::Pt,
        0x0a => Lang::Es,
        0x0c => Lang::Fr,
        0x07 => Lang::De,
        0x10 => Lang::It,
        0x13 => Lang::Nl,
        0x15 => Lang::Pl,
        0x19 => Lang::Ru,
        0x22 => Lang::Uk,
        0x1f => Lang::Tur,
        0x05 => Lang::Cs,
        0x12 => Lang::Ko,
        // Chinese: PRC and Singapore write Simplified; Taiwan, Hong Kong and Macao Traditional
        0x04 => match id >> 10 {
            0x02 | 0x04 => Lang::ZhCn,
            _ => Lang::ZhTw,
        },
        0x2a => Lang::Vi,
        0x21 => Lang::Id,
        0x3e => Lang::Ms,
        0x64 => Lang::Fil,
        0x1d => Lang::Sv,
        0x14 => Lang::Nb,
        0x06 => Lang::Da,
        0x0b => Lang::Fi,
        0x0e => Lang::Hu,
        0x18 => Lang::Ro,
        0x08 => Lang::El,
        0x02 => Lang::Bg,
        _ => Lang::En,
    }
}

/// One parsed `i18n/<code>.json`: English text → translation, plus date words.
pub struct Table {
    map: HashMap<&'static str, &'static str>,
    pub months: Vec<&'static str>,
    pub months_short: Vec<&'static str>,
    /// Monday first.
    pub weekdays: Vec<&'static str>,
    pub date_long: &'static str,
    pub date_short: &'static str,
}

static TABLES: [OnceLock<Option<Table>>; 32] = [const { OnceLock::new() }; 32];

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Each language is parsed at most once per run; its strings then live for the whole run.
pub fn table(l: Lang) -> Option<&'static Table> {
    TABLES[l.index()]
        .get_or_init(|| {
            let src = l.source()?;
            let raw: HashMap<String, serde_json::Value> = serde_json::from_str(src).ok()?;
            let list = |k: &str| -> Vec<&'static str> {
                raw.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| leak(s.to_string())).collect()).unwrap_or_default()
            };
            let text = |k: &str, d: &'static str| raw.get(k).and_then(|v| v.as_str()).map(|s| leak(s.to_string())).unwrap_or(d);
            let mut map = HashMap::with_capacity(raw.len());
            for (k, v) in &raw {
                if let (false, Some(v)) = (k.starts_with('@'), v.as_str()) {
                    map.insert(leak(k.clone()), leak(v.to_string()));
                }
            }
            Some(Table {
                months: list("@months"),
                months_short: list("@months_short"),
                weekdays: list("@weekdays"),
                date_long: text("@date_long", "{wd}, {d} {mo}"),
                date_short: text("@date_short", "{d} {mo} {y}"),
                map,
            })
        })
        .as_ref()
}

#[inline]
pub fn tr(en: &'static str, ja: &'static str, pt: &'static str) -> &'static str {
    match lang() {
        Lang::En => en,
        Lang::Ja => ja,
        Lang::Pt => pt,
        l => table(l).and_then(|t| t.map.get(en).copied()).unwrap_or(en),
    }
}

/// A three-language string stored in data (news items); other languages look up the English.
pub type Tr = [&'static str; 3];

pub fn pick(t: &Tr) -> &'static str {
    tr(t[0], t[1], t[2])
}

/// Date in a table language. `long`: "Monday, December 7"; otherwise "Dec 7, 2026".
/// `wd` is 0 for Monday. None for English, Japanese and Portuguese (formatted by the caller).
pub fn table_date(long: bool, y: i32, m: usize, d: u32, wd: usize) -> Option<String> {
    let t = table(lang())?;
    let mi = m.clamp(1, 12) - 1;
    let (tpl, months) = if long { (t.date_long, &t.months) } else { (t.date_short, &t.months_short) };
    Some(
        tpl.replace("{wd}", t.weekdays.get(wd % 7).copied().unwrap_or(""))
            .replace("{mo}", months.get(mi).copied().unwrap_or(""))
            .replace("{d}", &d.to_string())
            .replace("{y}", &y.to_string())
            .trim_matches(|c: char| c == ',' || c.is_whitespace())
            .to_string(),
    )
}

/// Thousands separator for counts like "1,709".
pub fn thousands_sep() -> &'static str {
    match lang() {
        Lang::En | Lang::Ja | Lang::Ko | Lang::ZhCn | Lang::ZhTw | Lang::Ms | Lang::Fil => ",",
        Lang::Fr | Lang::Pl | Lang::Ru | Lang::Uk | Lang::Cs | Lang::Sv | Lang::Nb | Lang::Fi | Lang::Hu | Lang::Bg => "\u{202f}",
        _ => ".",
    }
}

/// Whether decimals are written with a comma ("4,66 GB").
pub fn decimal_comma() -> bool {
    !matches!(lang(), Lang::En | Lang::Ja | Lang::Ko | Lang::ZhCn | Lang::ZhTw | Lang::Ms | Lang::Fil)
}

/// Fills each `{}` in a translated template with the next argument.
pub fn fill(tpl: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut it = args.iter();
    let mut rest = tpl;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// A Celsys web address in the current language, e.g. `web("https://assets.clip-studio.com/")`.
pub fn web(base: &str) -> String {
    format!("{}{}/", base, lang().web())
}
