//! Design tokens + egui style. One place for every color, radius and font.
//! Two palettes (dark, light) share the same token names; `set_dark` flips them live.
#![allow(non_snake_case)]

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static DARK: AtomicBool = AtomicBool::new(true);

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}
pub fn set_dark(on: bool) {
    DARK.store(on, Ordering::Relaxed);
}

/// Windows "app mode" (Settings → Personalization → Colors). Read-only registry query.
pub fn system_dark() -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, val: *const u16, flags: u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (sub, val) = (w(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w("AppsUseLightTheme"));
    let mut data = 1u32;
    let mut len = 4u32;
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    let r = unsafe { RegGetValueW(HKCU, sub.as_ptr(), val.as_ptr(), 0x10, std::ptr::null_mut(), &mut data as *mut u32 as *mut u8, &mut len) };
    r != 0 || data == 0
}

macro_rules! tokens {
    ($($name:ident = $dark:expr, $light:expr;)*) => {$(
        #[inline]
        pub fn $name() -> Color32 {
            let (d, l): ([u8; 3], [u8; 3]) = ($dark, $light);
            let c = if is_dark() { d } else { l };
            Color32::from_rgb(c[0], c[1], c[2])
        }
    )*};
}

tokens! {
    BG0 = [0x16, 0x16, 0x18], [0xF1, 0xF1, 0xF3];
    BG1 = [0x1B, 0x1B, 0x1E], [0xFA, 0xFA, 0xFB];
    SURF1 = [0x21, 0x21, 0x24], [0xFF, 0xFF, 0xFF];
    SURF2 = [0x29, 0x29, 0x2D], [0xF0, 0xF0, 0xF2];
    SURF3 = [0x34, 0x34, 0x39], [0xE5, 0xE5, 0xE8];
    LINE = [0x30, 0x30, 0x35], [0xDF, 0xDF, 0xE3];
    TEXT_HI = [0xF2, 0xF2, 0xF2], [0x1A, 0x1A, 0x1D];
    TEXT_MID = [0xB4, 0xB4, 0xB8], [0x4C, 0x4C, 0x53];
    TEXT_LOW = [0x80, 0x80, 0x86], [0x84, 0x84, 0x8B];
    // "Accent" is the ink color: white on dark, near-black on light. Monochrome UI.
    ACCENT = [0xEE, 0xEE, 0xEE], [0x26, 0x26, 0x2A];
    ACCENT_GLOW = [0xFF, 0xFF, 0xFF], [0x12, 0x12, 0x15];
    ACCENT_DEEP = [0x38, 0x38, 0x3D], [0xD6, 0xD6, 0xDB];
    // The only color: primary buttons, badges, links. Keep it to ~5% of the screen.
    BLUE = [0x2F, 0x7B, 0xFF], [0x1A, 0x6D, 0xF0];
    DANGER = [0xFF, 0x5C, 0x64], [0xD9, 0x3A, 0x44];
    OK = [0xD4, 0xD4, 0xD6], [0x3E, 0x3E, 0x44];
    WARN = [0xE8, 0xE8, 0xE8], [0x2A, 0x2A, 0x2E];
    VIOLET = [0x8E, 0x8E, 0x92], [0x70, 0x70, 0x77];
}

pub const R_CARD: u8 = 12;
pub const R_BTN: u8 = 8;

pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let (a, b) = (a.to_array(), b.to_array());
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(m(0), m(1), m(2), m(3))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Fonts are memory-mapped from C:\Windows\Fonts: zero bytes in the exe,
/// and the OS shares the pages with every other app that uses Segoe UI.
fn map_font(name: &str) -> Option<&'static [u8]> {
    let path = std::path::Path::new(r"C:\Windows\Fonts").join(name);
    let file = std::fs::File::open(path).ok()?;
    let mmap = unsafe { memmap2::Mmap::map(&file).ok()? };
    let leaked: &'static memmap2::Mmap = Box::leak(Box::new(mmap));
    Some(&leaked[..])
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mut regular_chain = vec![];
    let mut semibold_chain = vec![];
    if let Some(b) = map_font("segoeui.ttf") {
        defs.font_data.insert("segoe".into(), Arc::new(FontData::from_static(b)));
        regular_chain.push("segoe".to_string());
    }
    if let Some(b) = map_font("seguisb.ttf") {
        defs.font_data.insert("segoe-sb".into(), Arc::new(FontData::from_static(b)));
        semibold_chain.push("segoe-sb".to_string());
    }
    // Japanese material names ("画像素材:ブラシ") need a CJK fallback.
    if let Some(b) = map_font("YuGothM.ttc") {
        defs.font_data.insert("yugoth".into(), Arc::new(FontData::from_static(b)));
    }
    if let Some(b) = map_font("YuGothB.ttc") {
        defs.font_data.insert("yugoth-b".into(), Arc::new(FontData::from_static(b)));
    }
    // symbols used in creator names (stars, sparkles, arrows)
    if let Some(b) = map_font("seguisym.ttf") {
        defs.font_data.insert("segsym".into(), Arc::new(FontData::from_static(b)));
    }
    // Korean creator names on Assets
    if let Some(b) = map_font("malgun.ttf") {
        defs.font_data.insert("malgun".into(), Arc::new(FontData::from_static(b)));
    }
    // Chinese UI text: the matching Microsoft font, mapped only when that language is on
    // (Yu Gothic would draw shared characters in Japanese forms).
    let cjk_first: &[&str] = match crate::i18n::lang() {
        crate::i18n::Lang::ZhCn => {
            if let Some(b) = map_font("msyh.ttc") {
                defs.font_data.insert("zh".into(), Arc::new(FontData::from_static(b)));
            }
            &["zh", "yugoth", "malgun"]
        }
        crate::i18n::Lang::ZhTw => {
            if let Some(b) = map_font("msjh.ttc") {
                defs.font_data.insert("zh".into(), Arc::new(FontData::from_static(b)));
            }
            &["zh", "yugoth", "malgun"]
        }
        crate::i18n::Lang::Ko => &["malgun", "yugoth", "zh"],
        _ => &["yugoth", "malgun", "zh"],
    };
    // Simplified Chinese as the last fallback, so "简体中文" in the language list always draws
    if !defs.font_data.contains_key("zh") {
        if let Some(b) = map_font("msyh.ttc") {
            defs.font_data.insert("zh".into(), Arc::new(FontData::from_static(b)));
        }
    }
    let defaults = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = regular_chain.clone();
    prop.extend(cjk_first.iter().map(|s| s.to_string()));
    prop.push("segsym".into());
    prop.extend(defaults.iter().cloned());
    prop.retain(|n| defs.font_data.contains_key(n));
    let mut sb = semibold_chain;
    if matches!(crate::i18n::lang(), crate::i18n::Lang::Ja | crate::i18n::Lang::En | crate::i18n::Lang::Pt) || !cjk_first.contains(&"zh") {
        sb.push("yugoth-b".into());
    }
    sb.extend(prop.iter().cloned());
    defs.families.insert(FontFamily::Proportional, prop);
    sb.retain(|n| defs.font_data.contains_key(n));
    defs.families.insert(FontFamily::Name("semibold".into()), sb);
    ctx.set_fonts(defs);
}

pub fn apply_style(ctx: &egui::Context) {
    let dark = is_dark();
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.animation_time = 0.16;
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.scroll.floating = true;
        s.spacing.scroll.bar_width = 6.0;
        s.text_styles.insert(egui::TextStyle::Body, regular(14.0));
        s.text_styles.insert(egui::TextStyle::Button, regular(14.0));
        s.text_styles.insert(egui::TextStyle::Small, regular(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, semibold(22.0));
        let v = &mut s.visuals;
        v.dark_mode = dark;
        v.panel_fill = BG0();
        v.window_fill = SURF1();
        v.extreme_bg_color = SURF2();
        v.faint_bg_color = SURF1();
        v.override_text_color = None;
        v.hyperlink_color = BLUE();
        v.selection.bg_fill = if dark { Color32::from_rgb(0x3A, 0x3A, 0x3E) } else { Color32::from_rgb(0xCF, 0xDF, 0xFB) };
        v.selection.stroke = Stroke::new(1.0, ACCENT_GLOW());
        v.window_corner_radius = CornerRadius::same(14);
        v.window_stroke = Stroke::new(1.0, LINE());
        v.window_shadow = egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: alpha(Color32::BLACK, if dark { 0.55 } else { 0.16 }) };
        v.popup_shadow = v.window_shadow;
        v.text_cursor.stroke = Stroke::new(2.0, ACCENT_GLOW());
        let w = &mut v.widgets;
        for (st, fill, stroke, text) in [
            (&mut w.noninteractive, SURF1(), LINE(), TEXT_MID()),
            (&mut w.inactive, SURF2(), LINE(), TEXT_HI()),
            (&mut w.hovered, SURF3(), alpha(ACCENT(), 0.6), TEXT_HI()),
            (&mut w.active, SURF3(), ACCENT(), TEXT_HI()),
            (&mut w.open, SURF3(), LINE(), TEXT_HI()),
        ] {
            st.bg_fill = fill;
            st.weak_bg_fill = fill;
            st.bg_stroke = Stroke::new(1.0, stroke);
            st.fg_stroke = Stroke::new(1.5, text);
            st.corner_radius = CornerRadius::same(R_BTN);
            st.expansion = 0.0;
        }
    });
}

/// Shadow color: the same depth reads much heavier on a light background.
pub fn shade(a: f32) -> Color32 {
    alpha(Color32::BLACK, if is_dark() { a } else { a * 0.3 })
}
