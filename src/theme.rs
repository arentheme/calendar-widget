use crate::platform;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Vec2, Visuals,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub error: Color32,
}

impl Palette {
    pub fn new(dark: bool, custom_accent: Option<Color32>) -> Self {
        let accent = match custom_accent {
            Some(c) if dark => lerp_color(c, Color32::WHITE, 0.22),
            Some(c) => c,
            None => platform::accent_color(dark)
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .unwrap_or(if dark { Color32::from_rgb(0x60, 0xcd, 0xff) } else { Color32::from_rgb(0x00, 0x5f, 0xb8) }),
        };
        let lum = 0.299 * accent.r() as f32 + 0.587 * accent.g() as f32 + 0.114 * accent.b() as f32;
        let on_accent = if lum > 150.0 { Color32::BLACK } else { Color32::WHITE };
        if dark {
            Self {
                dark,
                bg: Color32::from_rgb(0x20, 0x20, 0x20),
                surface: Color32::from_rgb(0x2b, 0x2b, 0x2b),
                hover: Color32::from_rgb(0x33, 0x33, 0x33),
                border: Color32::from_rgb(0x3a, 0x3a, 0x3a),
                text: Color32::from_rgb(0xf3, 0xf3, 0xf3),
                dim: Color32::from_rgb(0xa8, 0xa8, 0xa8),
                faint: Color32::from_rgb(0x6c, 0x6c, 0x6c),
                accent,
                on_accent,
                error: Color32::from_rgb(0xff, 0x99, 0xa4),
            }
        } else {
            Self {
                dark,
                bg: Color32::from_rgb(0xf3, 0xf3, 0xf3),
                surface: Color32::from_rgb(0xfb, 0xfb, 0xfb),
                hover: Color32::from_rgb(0xe6, 0xe6, 0xe6),
                border: Color32::from_rgb(0xdc, 0xdc, 0xdc),
                text: Color32::from_rgb(0x1b, 0x1b, 0x1b),
                dim: Color32::from_rgb(0x5c, 0x5c, 0x5c),
                faint: Color32::from_rgb(0xa0, 0xa0, 0xa0),
                accent,
                on_accent,
                error: Color32::from_rgb(0xc4, 0x2b, 0x1c),
            }
        }
    }

    pub fn border_rgb(&self) -> [u8; 3] {
        [self.border.r(), self.border.g(), self.border.b()]
    }
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = line(p.border);
    v.extreme_bg_color = if p.dark { Color32::from_rgb(0x1a, 0x1a, 0x1a) } else { Color32::WHITE };
    v.faint_bg_color = p.surface;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = line(p.accent);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(60) };

    let r = CornerRadius::same(5);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bg;
    w.noninteractive.weak_bg_fill = p.bg;
    w.noninteractive.bg_stroke = line(p.border);
    w.noninteractive.fg_stroke = line(p.text);
    w.inactive.bg_fill = p.surface;
    w.inactive.weak_bg_fill = p.surface;
    w.inactive.bg_stroke = line(p.border);
    w.inactive.fg_stroke = line(p.text);
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = line(p.border);
    w.hovered.fg_stroke = line(p.text);
    w.active.bg_fill = p.accent;
    w.active.weak_bg_fill = p.hover;
    w.active.bg_stroke = line(p.accent);
    w.active.fg_stroke = line(p.text);
    w.open = w.hovered;
    for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        wv.corner_radius = r;
        wv.expansion = 0.0;
    }

    let mut style = (*ctx.style()).clone();
    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.animation_time = 0.14;
    style.spacing.button_padding = Vec2::new(12.0, 5.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.combo_width = 180.0;
    style.spacing.tooltip_width = 260.0;
    style.text_styles = [
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Heading, semibold(18.0)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();

    ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.set_style(style);
}

pub fn line(color: Color32) -> Stroke {
    Stroke::new(1.0_f32, color)
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub mod glyph {
    pub const CHEVRON_LEFT: &str = "\u{E76B}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const PIN: &str = "\u{E718}";
    pub const PINNED: &str = "\u{E840}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const BACK: &str = "\u{E72B}";
    pub const DELETE: &str = "\u{E74D}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const CALENDAR: &str = "\u{E787}";
    pub const ADD: &str = "\u{E710}";
    pub const CHECK: &str = "\u{E73E}";
    pub const LOCATION: &str = "\u{E707}";
    pub const CLOCK: &str = "\u{E823}";
    pub const BELL: &str = "\u{EA8F}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const COPY: &str = "\u{E8C8}";
    pub const EDIT: &str = "\u{E70F}";
    pub const DOWNLOAD: &str = "\u{E896}";
}

pub fn install_fonts(ctx: &egui::Context, cjk: bool) {
    let dir = platform::fonts_dir();
    let load = |file: &str, index: u32| -> Option<Arc<FontData>> {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        Some(Arc::new(data))
    };

    let mut defs = FontDefinitions::default();
    let defaults = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let mut regular: Vec<String> = Vec::new();
    let mut bold: Vec<String> = Vec::new();
    let mut icons: Vec<String> = Vec::new();

    if let Some(f) = load("segoeui.ttf", 0) {
        defs.font_data.insert("ui".into(), f);
        regular.push("ui".into());
    }
    if let Some(f) = load("seguisb.ttf", 0) {
        defs.font_data.insert("ui-semibold".into(), f);
        bold.push("ui-semibold".into());
    } else {
        bold.extend(regular.iter().cloned());
    }
    if let Some(f) = load("SegoeIcons.ttf", 0).or_else(|| load("segmdl2.ttf", 0)) {
        defs.font_data.insert("icons".into(), f);
        icons.push("icons".into());
    }
    if cjk {
        if let Some(f) = load("msyh.ttc", 1).or_else(|| load("simsun.ttc", 0)) {
            defs.font_data.insert("cjk".into(), f);
            regular.push("cjk".into());
            bold.push("cjk".into());
        }
    }
    if let Some(f) = load("seguisym.ttf", 0) {
        defs.font_data.insert("symbols".into(), f);
        regular.push("symbols".into());
        bold.push("symbols".into());
    }

    regular.extend(defaults.iter().cloned());
    bold.extend(defaults.iter().cloned());
    icons.extend(defaults.iter().cloned());
    defs.families.insert(FontFamily::Proportional, regular);
    defs.families.insert(FontFamily::Name("semibold".into()), bold);
    defs.families.insert(FontFamily::Name("icons".into()), icons);
    ctx.set_fonts(defs);
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

pub const ACCENT_PRESETS: [&str; 12] = [
    "#0078D4", "#0099BC", "#00B294", "#10893E", "#498205", "#FFB900", "#FF8C00", "#E74856", "#E3008C", "#C239B3",
    "#8764B8", "#7A7574",
];

pub const CALENDAR_COLORS: [&str; 8] =
    ["#4f9ee8", "#5fb85b", "#e8605a", "#f2994a", "#a47ae2", "#3fb6b0", "#e87ab3", "#e8c547"];
