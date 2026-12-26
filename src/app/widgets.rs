use crate::config::ProviderKind;
use crate::i18n::{self, tr, Lang, T};
use crate::model::{Event, When};
use crate::theme::{self, Palette};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Weekday};
use eframe::egui::{self, vec2, Color32, CornerRadius, FontId, Galley, Id, Pos2, Rect, Response, RichText, Sense, Stroke, Ui};
use std::hash::Hash;
use std::sync::Arc;

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn paint_glyph(ui: &Ui, center: Pos2, glyph: &str, size: f32, color: Color32, angle: f32) {
    let galley = ui.painter().layout_no_wrap(glyph.to_string(), theme::icon(size), color);
    let pivot = galley.mesh_bounds.center().to_vec2();
    let (s, c) = angle.sin_cos();
    let rotated = vec2(pivot.x * c - pivot.y * s, pivot.x * s + pivot.y * c);
    ui.painter().add(egui::epaint::TextShape::new(center - rotated, galley, color).with_angle(angle));
}

#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    id: impl Hash,
    glyph: &str,
    tip: &str,
    color: Color32,
    pal: &Palette,
    angle: f32,
) -> Response {
    let resp = ui.interact(rect, Id::new(("icon-btn", id)), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    if t > 0.0 {
        let fill = if resp.is_pointer_button_down_on() { pal.border } else { pal.hover };
        ui.painter().rect_filled(rect.shrink(2.0), CornerRadius::same(5), fill.gamma_multiply(t));
    }
    let c = if color == pal.dim { theme::lerp_color(pal.dim, pal.text, t) } else { color };
    paint_glyph(ui, rect.center(), glyph, 13.0, c, angle);
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    }
}

pub fn glyph_text(glyph: &str, text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let fmt = |font| egui::TextFormat { font_id: font, color: Color32::PLACEHOLDER, valign: egui::Align::Center, ..Default::default() };
    job.append(glyph, 0.0, fmt(theme::icon(12.0)));
    if !text.is_empty() {
        job.append(text, 8.0, fmt(theme::font(14.0)));
    }
    job
}

pub fn primary_button(ui: &mut Ui, text: &str, pal: &Palette, width: f32) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(theme::semibold(14.0)).color(pal.on_accent))
            .fill(pal.accent)
            .stroke(Stroke::NONE)
            .min_size(vec2(width, 32.0)),
    )
}

pub fn section(ui: &mut Ui, title: &str, pal: &Palette) {
    ui.add_space(12.0);
    ui.label(RichText::new(title).font(theme::semibold(14.0)).color(pal.text));
    ui.add_space(4.0);
}

pub fn hint(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.label(RichText::new(text).font(theme::font(12.0)).color(pal.dim));
}

pub fn text_field(ui: &mut Ui, label: &str, value: &mut String, password: bool) -> bool {
    ui.label(RichText::new(label).font(theme::font(12.5)));
    let changed = ui
        .add(egui::TextEdit::singleline(value).password(password).desired_width(f32::INFINITY))
        .changed();
    ui.add_space(4.0);
    changed
}

pub fn provider_logo(kind: ProviderKind) -> egui::ImageSource<'static> {
    match kind {
        ProviderKind::Google => egui::include_image!("../../assets/google.svg"),
        ProviderKind::Microsoft => egui::include_image!("../../assets/microsoft.svg"),
        ProviderKind::ICloud => egui::include_image!("../../assets/apple.svg"),
        ProviderKind::CalDav => egui::include_image!("../../assets/caldav.svg"),
        ProviderKind::Ics => egui::include_image!("../../assets/ics.svg"),
    }
}

pub fn paint_logo(ui: &Ui, rect: Rect, kind: ProviderKind, pal: &Palette) {
    egui::Image::new(provider_logo(kind)).paint_at(ui, rect);
    if !pal.dark && matches!(kind, ProviderKind::Google | ProviderKind::Microsoft | ProviderKind::ICloud) {
        ui.painter().rect_stroke(rect, CornerRadius::same((rect.width() * 0.25) as u8), theme::line(pal.border), egui::StrokeKind::Inside);
    }
}

pub fn account_badge(ui: &mut Ui, acc: &crate::config::Account, size: f32, pal: &Palette) {
    if acc.kind == ProviderKind::Ics && crate::holidays::is_holiday_feed(&acc.server_url) {
        holiday_badge(ui, size);
    } else {
        provider_badge(ui, acc.kind, size, pal);
    }
}

pub fn holiday_logo() -> egui::ImageSource<'static> {
    egui::include_image!("../../assets/holidays.svg")
}

pub fn holiday_badge(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    egui::Image::new(holiday_logo()).paint_at(ui, rect);
}

pub fn provider_badge(ui: &mut Ui, kind: ProviderKind, size: f32, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_logo(ui, rect, kind, pal);
}

pub fn elided(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(10.0));
    ui.fonts(|f| f.layout_job(job))
}

pub fn color_dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, color);
}

pub fn window_handle(cc: &eframe::CreationContext<'_>) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

pub fn fmt_time(t: DateTime<Local>, h24: bool) -> String {
    if h24 {
        t.format("%H:%M").to_string()
    } else {
        t.format("%-I:%M %p").to_string()
    }
}

pub fn fmt_clock(t: DateTime<Local>, h24: bool, seconds: bool) -> String {
    match (h24, seconds) {
        (true, false) => t.format("%H:%M").to_string(),
        (true, true) => t.format("%H:%M:%S").to_string(),
        (false, false) => t.format("%-I:%M %p").to_string(),
        (false, true) => t.format("%-I:%M:%S %p").to_string(),
    }
}

pub fn fmt_minutes(minutes: u32, h24: bool) -> String {
    let t = chrono::NaiveTime::from_hms_opt(minutes / 60 % 24, minutes % 60, 0).unwrap_or_default();
    if h24 {
        t.format("%H:%M").to_string()
    } else {
        t.format("%-I:%M %p").to_string()
    }
}

pub fn display_title(e: &Event, lang: Lang) -> String {
    if e.title.trim().is_empty() {
        tr(lang, T::NoTitle).to_string()
    } else {
        e.title.replace('\n', " ")
    }
}

pub fn time_range(e: &Event, lang: Lang, h24: bool) -> String {
    match e.when {
        When::AllDay { start, end } => {
            let last = (end - Duration::days(1)).max(start);
            if last == start {
                format!("{} · {}", i18n::capitalize(&i18n::long_date(lang, start)), tr(lang, T::AllDay))
            } else {
                format!("{} – {}", i18n::day_month(lang, start), i18n::day_month(lang, last))
            }
        }
        When::Timed { start, end } => {
            let s = start.with_timezone(&Local);
            let e = end.with_timezone(&Local);
            if s.date_naive() == e.date_naive() || end == start {
                let date = i18n::capitalize(&i18n::long_date(lang, s.date_naive()));
                if end == start {
                    format!("{date} · {}", fmt_time(s, h24))
                } else {
                    format!("{date} · {} – {}", fmt_time(s, h24), fmt_time(e, h24))
                }
            } else {
                format!(
                    "{} {} – {} {}",
                    i18n::day_month(lang, s.date_naive()),
                    fmt_time(s, h24),
                    i18n::day_month(lang, e.date_naive()),
                    fmt_time(e, h24)
                )
            }
        }
    }
}

pub fn reminder_body(e: &Event, h24: bool) -> String {
    let mut body = match e.when {
        When::Timed { start, end } => {
            format!("{} – {}", fmt_time(start.with_timezone(&Local), h24), fmt_time(end.with_timezone(&Local), h24))
        }
        When::AllDay { .. } => String::new(),
    };
    if !e.location.trim().is_empty() {
        if !body.is_empty() {
            body.push_str(" · ");
        }
        body.push_str(e.location.trim());
    }
    body
}

pub fn strip_html(s: &str) -> String {
    if !s.contains('<') && !s.contains('&') {
        return s.trim().to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            rest = &rest[start..];
            break;
        };
        let tag = rest[start + 1..start + end].trim_start_matches('/').to_ascii_lowercase();
        if tag.starts_with("br") || tag.starts_with("p") || tag.starts_with("div") || tag.starts_with("li") {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut result = String::new();
    let mut blank = 0;
    for line in out.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        result.push_str(line.trim_end());
        result.push('\n');
    }
    result.trim().to_string()
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).unwrap_or(d)
}

pub fn weekday_add(w: Weekday, n: u32) -> Weekday {
    (0..n).fold(w, |w, _| w.succ())
}

pub fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}'))
}
