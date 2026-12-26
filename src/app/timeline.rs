use super::widgets::{self, elided, fmt_minutes, fmt_time};
use super::{App, View};
use crate::config::CalMode;
use crate::i18n::{self, tr, trf, T};
use crate::model::{local_midnight_utc, When};
use crate::platform;
use crate::theme;
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike, Utc};
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, CursorIcon, Id, Rect, Sense, Ui};

const HOUR_H: f32 = 42.0;
const GUTTER: f32 = 36.0;
const CHIP_H: f32 = 17.0;
const MIN_BLOCK_H: f32 = 18.0;

struct Placed {
    idx: usize,
    start: f32,
    end: f32,
    col: usize,
    cols: usize,
}

enum Action {
    Details(String),
    Url(String),
    NewEvent(NaiveDate, Option<u32>),
    OpenDay(NaiveDate),
    OpenAgenda(NaiveDate),
}

impl App {
    pub(super) fn timeline(&mut self, ui: &mut Ui, height: f32) {
        let (pal, lang) = (self.pal, self.lang);
        let mode = self.store.config.view_mode;
        let days: Vec<NaiveDate> = match mode {
            CalMode::Week => (0..7).map(|i| self.week_first() + Duration::days(i)).collect(),
            _ => vec![self.selected],
        };
        let mut action = None;
        let top = ui.cursor().top();
        let w = ui.available_width();
        let col_w = (w - GUTTER) / days.len() as f32;
        let col_x = |i: usize, left: f32| left + GUTTER + col_w * i as f32;

        if mode == CalMode::Week {
            let (row, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
            for (i, &d) in days.iter().enumerate() {
                let r = Rect::from_min_size(pos2(col_x(i, row.left()), row.top()), vec2(col_w, row.height()));
                let resp = ui
                    .interact(r, Id::new(("tl-day", d)), Sense::click())
                    .on_hover_text(capitalize_date(lang, d))
                    .on_hover_cursor(CursorIcon::PointingHand);
                let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                if hover > 0.0 {
                    ui.painter().rect_filled(r.shrink(1.0), CornerRadius::same(6), pal.hover.gamma_multiply(hover));
                }
                let is_today = d == self.today;
                let wd_color = if is_today { pal.accent } else { pal.dim };
                ui.painter().text(
                    pos2(r.center().x, r.top() + 9.0),
                    Align2::CENTER_CENTER,
                    i18n::weekday_short(lang, d.weekday()),
                    theme::font(11.0),
                    wd_color,
                );
                let num_center = pos2(r.center().x, r.top() + 25.0);
                if is_today {
                    ui.painter().circle_filled(num_center, 10.0, pal.accent);
                } else if d == self.selected {
                    ui.painter().circle_stroke(num_center, 10.0, theme::line(pal.accent));
                }
                let num_color = if is_today { pal.on_accent } else { pal.text };
                ui.painter().text(num_center, Align2::CENTER_CENTER, d.day().to_string(), theme::semibold(12.5), num_color);
                if resp.clicked() {
                    action = Some(Action::OpenDay(d));
                }
            }
        }

        let max_rows = if mode == CalMode::Week { 2 } else { 3 };
        let all_day: Vec<Vec<usize>> = days
            .iter()
            .map(|d| {
                self.day_index
                    .get(d)
                    .map(|l| l.iter().copied().filter(|&i| self.merged[i].when.is_all_day()).collect())
                    .unwrap_or_default()
            })
            .collect();
        let rows = all_day.iter().map(|l| l.len().min(max_rows)).max().unwrap_or(0);
        if rows > 0 {
            let strip_h = rows as f32 * (CHIP_H + 2.0) + 2.0;
            let (strip, _) = ui.allocate_exact_size(vec2(w, strip_h), Sense::hover());
            for (i, list) in all_day.iter().enumerate() {
                let overflow = list.len() > max_rows;
                for (row, &idx) in list.iter().enumerate().take(max_rows) {
                    let r = Rect::from_min_size(
                        pos2(col_x(i, strip.left()) + 1.0, strip.top() + 2.0 + row as f32 * (CHIP_H + 2.0)),
                        vec2(col_w - 2.0, CHIP_H),
                    );
                    if overflow && row == max_rows - 1 {
                        let more = list.len() - (max_rows - 1);
                        let resp = ui
                            .interact(r, Id::new(("tl-more", days[i])), Sense::click())
                            .on_hover_text(self.chip_list_tip(&list[max_rows - 1..]))
                            .on_hover_cursor(CursorIcon::PointingHand);
                        ui.painter().rect_filled(r, CornerRadius::same(4), pal.hover);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("+{more}"), theme::font(11.0), pal.dim);
                        if resp.clicked() {
                            action = Some(if mode == CalMode::Week {
                                Action::OpenDay(days[i])
                            } else {
                                Action::OpenAgenda(days[i])
                            });
                        }
                        break;
                    }
                    if let Some(a) = self.all_day_chip(ui, r, idx, days[i]) {
                        action = Some(a);
                    }
                }
            }
        }

        let used = ui.cursor().top() - top;
        let scroll_h = (height - used).max(40.0);
        let key = (mode, days[0]);
        if self.timeline_key != Some(key) {
            self.timeline_key = Some(key);
            self.timeline_scroll = Some(self.initial_scroll(&days));
        }
        let mut area = egui::ScrollArea::vertical()
            .id_salt("timeline")
            .auto_shrink([false, false])
            .max_height(scroll_h);
        if let Some(y) = self.timeline_scroll.take() {
            area = area.vertical_scroll_offset(y);
        }
        area.show(ui, |ui| {
            let w = ui.available_width();
            let col_w = (w - GUTTER) / days.len() as f32;
            let (content, bg) = ui.allocate_exact_size(vec2(w, HOUR_H * 24.0 + 8.0), Sense::click());
            let painter = ui.painter().clone();
            let y_of = |min: f32| content.top() + 4.0 + min / 60.0 * HOUR_H;
            let x_of = |i: usize| content.left() + GUTTER + col_w * i as f32;

            let line = theme::line(pal.border);
            for h in 0..=24 {
                let y = y_of(h as f32 * 60.0);
                painter.line_segment([pos2(content.left() + GUTTER - 3.0, y), pos2(content.right(), y)], line);
                if h > 0 && h < 24 {
                    painter.text(
                        pos2(content.left() + GUTTER - 6.0, y),
                        Align2::RIGHT_CENTER,
                        fmt_minutes(h * 60, self.h24),
                        theme::font(10.5),
                        pal.faint,
                    );
                }
            }
            for i in 0..=days.len() {
                let x = x_of(i);
                painter.line_segment([pos2(x, y_of(0.0)), pos2(x, y_of(24.0 * 60.0))], line);
            }

            let slot_at = |pos: egui::Pos2| -> Option<(NaiveDate, u32)> {
                if pos.x < content.left() + GUTTER {
                    return None;
                }
                let i = (((pos.x - content.left() - GUTTER) / col_w) as usize).min(days.len() - 1);
                let min = ((pos.y - y_of(0.0)) / HOUR_H * 60.0).clamp(0.0, 24.0 * 60.0 - 1.0) as u32;
                Some((days[i], min / 30 * 30))
            };
            let slot_id = Id::new("tl-slot");
            if bg.secondary_clicked() || bg.double_clicked() {
                if let Some(slot) = bg.interact_pointer_pos().and_then(slot_at) {
                    ui.data_mut(|d| d.insert_temp(slot_id, slot));
                    if bg.double_clicked() {
                        action = Some(Action::NewEvent(slot.0, Some(slot.1)));
                    }
                }
            }
            let h24 = self.h24;
            bg.context_menu(|ui| {
                if let Some((d, min)) = ui.data(|m| m.get_temp::<(NaiveDate, u32)>(slot_id)) {
                    let text = trf(lang, T::NewEventAt, fmt_minutes(min, h24));
                    if ui.button(widgets::glyph_text(theme::glyph::ADD, &text)).clicked() {
                        action = Some(Action::NewEvent(d, Some(min)));
                        ui.close_menu();
                    }
                }
            });

            for (i, &d) in days.iter().enumerate() {
                for p in self.place_day(d) {
                    let sub_w = col_w / p.cols as f32;
                    let x0 = x_of(i) + sub_w * p.col as f32;
                    let y0 = y_of(p.start);
                    let y1 = y_of(p.end).max(y0 + MIN_BLOCK_H);
                    let r = Rect::from_min_max(pos2(x0 + 1.5, y0 + 1.0), pos2(x0 + sub_w - 1.5, y1 - 1.0));
                    if let Some(a) = self.timed_block(ui, &painter, r, p.idx, d) {
                        action = Some(a);
                    }
                }
            }

            if let Some(i) = days.iter().position(|&d| d == self.today) {
                let now = Local::now();
                let y = y_of((now.hour() * 60 + now.minute()) as f32);
                let (x0, x1) = (x_of(i), x_of(i + 1));
                painter.line_segment([pos2(x0, y), pos2(x1, y)], egui::Stroke::new(1.5_f32, pal.error));
                painter.circle_filled(pos2(x0, y), 3.5, pal.error);
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
            }
        });

        match action {
            Some(Action::Details(id)) => self.set_view(View::Event(id)),
            Some(Action::Url(url)) => platform::open_url(&url),
            Some(Action::NewEvent(d, min)) => {
                self.selected = d;
                self.start_new_event_at(d, min);
            }
            Some(Action::OpenDay(d)) => {
                self.selected = d;
                self.set_month(d);
                self.set_cal_mode(CalMode::Day);
            }
            Some(Action::OpenAgenda(d)) => {
                self.selected = d;
                self.set_month(d);
                self.set_cal_mode(CalMode::Month);
            }
            None => {}
        }
    }

    fn initial_scroll(&self, days: &[NaiveDate]) -> f32 {
        let minute = if days.contains(&self.today) {
            let now = Local::now();
            (now.hour() * 60 + now.minute()) as f32 - 90.0
        } else {
            days.iter()
                .flat_map(|&d| self.place_day(d))
                .map(|p| p.start)
                .fold(None, |m: Option<f32>, s| Some(m.map_or(s, |m| m.min(s))))
                .map(|s| s - 30.0)
                .unwrap_or(8.0 * 60.0)
        };
        (minute.max(0.0) / 60.0 * HOUR_H).max(0.0)
    }

    fn place_day(&self, day: NaiveDate) -> Vec<Placed> {
        let Some(list) = self.day_index.get(&day) else { return Vec::new() };
        let day_start = local_midnight_utc(day);
        let day_end = local_midnight_utc(day + Duration::days(1));
        let day_len = (day_end - day_start).num_minutes() as f32;
        let min_len = MIN_BLOCK_H / HOUR_H * 60.0;
        let mut items: Vec<Placed> = list
            .iter()
            .filter_map(|&idx| match self.merged[idx].when {
                When::Timed { start, end } => {
                    let s = (start.max(day_start) - day_start).num_minutes() as f32;
                    let e = (end.min(day_end) - day_start).num_minutes() as f32;
                    Some(Placed { idx, start: s, end: e.max(s).min(day_len), col: 0, cols: 1 })
                }
                When::AllDay { .. } => None,
            })
            .collect();
        items.sort_by(|a, b| a.start.total_cmp(&b.start).then(b.end.total_cmp(&a.end)));

        let mut group_start = 0;
        let mut col_ends: Vec<f32> = Vec::new();
        let mut group_end = f32::MIN;
        for i in 0..items.len() {
            let (s, e) = (items[i].start, items[i].end.max(items[i].start + min_len));
            if s >= group_end && !col_ends.is_empty() {
                let cols = col_ends.len();
                items[group_start..i].iter_mut().for_each(|p| p.cols = cols);
                col_ends.clear();
                group_start = i;
            }
            let col = match col_ends.iter().position(|&end| end <= s) {
                Some(c) => c,
                None => {
                    col_ends.push(f32::MIN);
                    col_ends.len() - 1
                }
            };
            col_ends[col] = e;
            items[i].col = col;
            group_end = if i == group_start { e } else { group_end.max(e) };
        }
        let cols = col_ends.len().max(1);
        let n = items.len();
        items[group_start..n].iter_mut().for_each(|p| p.cols = cols);
        items
    }

    fn timed_block(&self, ui: &mut Ui, painter: &egui::Painter, r: Rect, idx: usize, day: NaiveDate) -> Option<Action> {
        let (pal, lang, h24) = (self.pal, self.lang, self.h24);
        let ev = &self.merged[idx];
        let color = self.meta[idx].color;
        let past = matches!(ev.when, When::Timed { end, .. } if end <= Utc::now());
        let resp = ui.interact(r, Id::new(("tl-ev", &ev.id, day)), Sense::click());
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);

        let fill = color.gamma_multiply(if past { 0.14 } else { 0.24 } + 0.1 * hover);
        painter.rect_filled(r, CornerRadius::same(4), fill);
        let bar = if past { color.gamma_multiply(0.5) } else { color };
        painter.rect_filled(
            Rect::from_min_max(r.min, pos2(r.left() + 3.0, r.bottom())),
            CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
            bar,
        );

        let text_color = if past { pal.dim } else { pal.text };
        let inner_w = r.width() - 8.0;
        if inner_w >= 16.0 {
            let title = widgets::display_title(ev, lang);
            let p = painter.with_clip_rect(r.shrink(1.0).intersect(painter.clip_rect()));
            let g = elided(ui, &title, theme::semibold(11.5), text_color, inner_w);
            p.galley(pos2(r.left() + 6.0, r.top() + 2.0), g, text_color);
            if r.height() >= 32.0 {
                if let When::Timed { start, end } = ev.when {
                    let t = format!("{}–{}", fmt_time(start.with_timezone(&Local), h24), fmt_time(end.with_timezone(&Local), h24));
                    let g = elided(ui, &t, theme::font(10.5), pal.dim, inner_w);
                    p.galley(pos2(r.left() + 6.0, r.top() + 17.0), g, pal.dim);
                }
            }
            let location = ev.location.trim().replace('\n', " ");
            if r.height() >= 48.0 && !location.is_empty() {
                let g = elided(ui, &location, theme::font(10.5), pal.dim, inner_w);
                p.galley(pos2(r.left() + 6.0, r.top() + 31.0), g, pal.dim);
            }
        }

        let resp = resp.on_hover_text(self.event_tip(idx)).on_hover_cursor(CursorIcon::PointingHand);
        let mut action = None;
        resp.context_menu(|ui| action = self.event_menu(ui, idx, day, past));
        if resp.clicked() {
            Some(Action::Details(ev.id.clone()))
        } else {
            action
        }
    }

    fn all_day_chip(&self, ui: &mut Ui, r: Rect, idx: usize, day: NaiveDate) -> Option<Action> {
        let (pal, lang) = (self.pal, self.lang);
        let ev = &self.merged[idx];
        let color = self.meta[idx].color;
        let past = matches!(ev.when, When::AllDay { end, .. } if end <= self.today);
        let resp = ui.interact(r, Id::new(("tl-chip", &ev.id, day)), Sense::click());
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let fill = color.gamma_multiply(if past { 0.35 } else { 0.75 } + 0.2 * hover);
        ui.painter().rect_filled(r, CornerRadius::same(4), fill);
        if r.width() >= 24.0 {
            let title = widgets::display_title(ev, lang);
            let g = elided(ui, &title, theme::font(11.0), pal.on_accent, r.width() - 8.0);
            ui.painter().galley(pos2(r.left() + 4.0, r.center().y - g.size().y / 2.0), g, pal.on_accent);
        }
        let resp = resp.on_hover_text(self.event_tip(idx)).on_hover_cursor(CursorIcon::PointingHand);
        let mut action = None;
        resp.context_menu(|ui| action = self.event_menu(ui, idx, day, past));
        if resp.clicked() {
            Some(Action::Details(ev.id.clone()))
        } else {
            action
        }
    }

    fn event_menu(&self, ui: &mut Ui, idx: usize, day: NaiveDate, past: bool) -> Option<Action> {
        let lang = self.lang;
        let ev = &self.merged[idx];
        let mut action = None;
        if let Some(url) = ev.join_url.as_ref().filter(|_| !past) {
            if ui.button(tr(lang, T::Join)).clicked() {
                action = Some(Action::Url(url.clone()));
                ui.close_menu();
            }
        }
        if let Some(url) = &ev.web_url {
            if ui.button(tr(lang, T::OpenInBrowser)).clicked() {
                action = Some(Action::Url(url.clone()));
                ui.close_menu();
            }
        }
        if ui.button(widgets::glyph_text(theme::glyph::ADD, tr(lang, T::NewEvent))).clicked() {
            action = Some(Action::NewEvent(day, None));
            ui.close_menu();
        }
        action
    }

    fn event_tip(&self, idx: usize) -> String {
        let ev = &self.merged[idx];
        let mut tip = widgets::display_title(ev, self.lang);
        tip.push('\n');
        tip.push_str(&widgets::time_range(ev, self.lang, self.h24));
        if let Some(c) = self.calendars.get(self.meta[idx].calendar) {
            tip.push_str(&format!("\n{} · {}", c.name, c.account));
        }
        let location = ev.location.trim();
        if !location.is_empty() {
            tip.push('\n');
            tip.push_str(location);
        }
        tip
    }

    fn chip_list_tip(&self, list: &[usize]) -> String {
        list.iter().map(|&i| widgets::display_title(&self.merged[i], self.lang)).collect::<Vec<_>>().join("\n")
    }
}

fn capitalize_date(lang: crate::i18n::Lang, d: NaiveDate) -> String {
    i18n::capitalize(&i18n::long_date(lang, d))
}
