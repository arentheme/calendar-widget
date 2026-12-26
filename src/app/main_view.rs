use super::widgets::{self, ease_out, elided, fmt_clock, fmt_time, icon_button, paint_glyph, primary_button};
use super::{App, View};
use crate::config::{CalMode, ClockMode};
use crate::i18n::{self, capitalize, tr, trf, T};
use crate::model::When;
use crate::platform;
use crate::theme::{self, glyph};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Utc};
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, CursorIcon, Id, Rect, RichText, Sense, Ui};

const HEADER_H: f32 = 62.0;
const CELL_H: f32 = 36.0;
const MONTH_ANIM: f32 = 0.22;

enum RowAction {
    Details(String),
    Url(String),
    NewEvent(NaiveDate),
}

impl App {
    pub(super) fn main_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.header(ui, ctx);
        self.nav_row(ui);
        if self.store.config.view_mode != CalMode::Month {
            let h = (ui.available_height() - 26.0).max(40.0);
            self.timeline(ui, h);
            self.footer(ui);
            return;
        }
        self.month_grid(ui);
        ui.add_space(6.0);
        let y = ui.cursor().top();
        ui.painter().line_segment(
            [pos2(ui.max_rect().left(), y), pos2(ui.max_rect().right(), y)],
            theme::line(self.pal.border),
        );
        ui.add_space(8.0);

        let agenda_h = (ui.available_height() - 26.0).max(40.0);
        if self.store.config.accounts.is_empty() {
            self.welcome(ui, agenda_h);
        } else {
            self.agenda(ui, agenda_h);
        }
        self.footer(ui);
    }

    fn header(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let (pal, lang) = (self.pal, self.lang);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_H), Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            self.go_today();
        }

        let size = 30.0;
        let y = rect.top() + 6.0;
        let mut x = rect.right() - size;
        let btn = |x: f32| Rect::from_min_size(pos2(x, y), vec2(size, size));

        if icon_button(ui, btn(x), "close", glyph::CLOSE, tr(lang, T::Hide), pal.dim, &pal, 0.0).clicked() {
            self.close(ctx);
        }
        x -= size;
        let pinned = self.store.config.always_on_top;
        let pin_color = if pinned { pal.accent } else { pal.dim };
        let pin_glyph = if pinned { glyph::PINNED } else { glyph::PIN };
        if icon_button(ui, btn(x), "pin", pin_glyph, tr(lang, T::Pin), pin_color, &pal, 0.0).clicked() {
            self.store.config.always_on_top = !pinned;
            self.store.save_config();
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if pinned {
                egui::WindowLevel::Normal
            } else {
                egui::WindowLevel::AlwaysOnTop
            }));
        }
        x -= size;
        if icon_button(ui, btn(x), "settings", glyph::SETTINGS, tr(lang, T::Settings), pal.dim, &pal, 0.0).clicked() {
            self.set_view(View::Settings);
        }
        x -= size;
        let angle = if self.syncing {
            ctx.request_repaint();
            (ui.input(|i| i.time) * std::f64::consts::TAU * 0.8 % std::f64::consts::TAU) as f32
        } else {
            0.0
        };
        let refresh_color = if self.syncing { pal.accent } else { pal.dim };
        if icon_button(ui, btn(x), "refresh", glyph::REFRESH, tr(lang, T::Refresh), refresh_color, &pal, angle).clicked() {
            self.sync_now();
        }

        let max_w = x - rect.left() - 6.0;
        let now = Local::now();
        let today = now.date_naive();
        let painter = ui.painter();
        match self.store.config.clock {
            ClockMode::Off => {
                let wd = elided(ui, &capitalize(i18n::weekday_long(lang, today.weekday())), theme::font(13.0), pal.dim, max_w);
                painter.galley(rect.left_top() + vec2(0.0, 8.0), wd, pal.dim);
                let dm = elided(ui, &capitalize(&i18n::day_month(lang, today)), theme::semibold(22.0), pal.text, max_w);
                painter.galley(rect.left_top() + vec2(0.0, 26.0), dm, pal.text);
            }
            mode => {
                let date = format!(
                    "{}, {}",
                    capitalize(i18n::weekday_long(lang, today.weekday())),
                    i18n::day_month(lang, today)
                );
                let d = elided(ui, &date, theme::font(13.0), pal.dim, max_w);
                painter.galley(rect.left_top() + vec2(0.0, 8.0), d, pal.dim);
                let clock = fmt_clock(now, self.h24, mode == ClockMode::Seconds);
                let c = elided(ui, &clock, theme::semibold(22.0), pal.text, max_w);
                painter.galley(rect.left_top() + vec2(0.0, 26.0), c, pal.text);
            }
        }
    }

    fn nav_row(&mut self, ui: &mut Ui) {
        let (pal, lang) = (self.pal, self.lang);
        let mode = self.store.config.view_mode;
        let w = ui.available_width();
        let anim = self.month_anim(ui);
        let (hdr, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());

        let next = Rect::from_min_size(pos2(hdr.right() - 30.0, hdr.top()), vec2(30.0, 30.0));
        let prev = next.translate(vec2(-32.0, 0.0));
        let add = prev.translate(vec2(-34.0, 0.0));
        let (prev_tip, next_tip) = match mode {
            CalMode::Month => (tr(lang, T::PrevMonth), tr(lang, T::NextMonth)),
            _ => (tr(lang, T::Previous), tr(lang, T::Next)),
        };
        if icon_button(ui, prev, "prev", glyph::CHEVRON_LEFT, prev_tip, pal.dim, &pal, 0.0).clicked() {
            self.step_period(-1);
        }
        if icon_button(ui, next, "next", glyph::CHEVRON_RIGHT, next_tip, pal.dim, &pal, 0.0).clicked() {
            self.step_period(1);
        }
        if icon_button(ui, add, "add-event", glyph::ADD, tr(lang, T::NewEvent), pal.dim, &pal, 0.0).clicked() {
            self.start_new_event(self.selected);
        }

        let label = |m: CalMode| match m {
            CalMode::Month => tr(lang, T::ViewMonth),
            CalMode::Week => tr(lang, T::ViewWeek),
            CalMode::Day => tr(lang, T::ViewDay),
        };
        let g = ui.painter().layout_no_wrap(label(mode).to_string(), theme::font(12.5), pal.dim);
        let sw = g.size().x + 26.0;
        let switch = Rect::from_min_size(pos2(add.left() - sw - 2.0, hdr.top() + 3.0), vec2(sw, 24.0));
        let sresp = ui
            .interact(switch, Id::new("view-switch"), Sense::click())
            .on_hover_text(tr(lang, T::ViewMode))
            .on_hover_cursor(CursorIcon::PointingHand);
        let st = ui.ctx().animate_bool_with_time(sresp.id.with("h"), sresp.hovered(), 0.12);
        ui.painter().rect_stroke(
            switch,
            CornerRadius::same(12),
            theme::line(theme::lerp_color(pal.border, pal.dim, st)),
            egui::StrokeKind::Inside,
        );
        let text_color = theme::lerp_color(pal.dim, pal.text, st);
        ui.painter().galley(pos2(switch.left() + 9.0, switch.center().y - g.size().y / 2.0), g, text_color);
        paint_glyph(ui, pos2(switch.right() - 10.0, switch.center().y + 1.0), glyph::CHEVRON_DOWN, 8.0, text_color, 0.0);
        let popup_id = Id::new("view-switch-popup");
        if sresp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        let mut chosen = None;
        egui::popup_below_widget(ui, popup_id, &sresp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(110.0);
            for m in [CalMode::Month, CalMode::Week, CalMode::Day] {
                if ui.selectable_label(m == mode, label(m)).clicked() {
                    chosen = Some(m);
                }
            }
        });
        if let Some(m) = chosen {
            self.set_cal_mode(m);
        }

        let title_rect = Rect::from_min_max(hdr.min, pos2(switch.left() - 6.0, hdr.bottom()));
        let title = match mode {
            CalMode::Month => i18n::month_year(lang, self.month),
            CalMode::Week => {
                let (first, last) = (self.week_first(), self.week_first() + Duration::days(6));
                if first.month() == last.month() {
                    i18n::month_year(lang, first)
                } else {
                    format!("{} – {}", i18n::month_year(lang, first), i18n::month_year(lang, last))
                }
            }
            CalMode::Day => capitalize(&i18n::long_date(lang, self.selected)),
        };
        let title_resp = ui
            .interact(title_rect, Id::new("month-title"), Sense::click())
            .on_hover_text(tr(lang, T::GoToToday))
            .on_hover_cursor(CursorIcon::PointingHand);
        let ht = ui.ctx().animate_bool_with_time(title_resp.id, title_resp.hovered(), 0.12);
        let title_color = theme::lerp_color(pal.text, pal.accent, ht);
        {
            let mut p = ui.painter().clone();
            p.multiply_opacity(anim);
            let off = (1.0 - anim) * 10.0 * self.month_dir;
            let off = if mode == CalMode::Month { off } else { 0.0 };
            let g = elided(ui, &title, theme::semibold(15.0), title_color, title_rect.width());
            p.galley(pos2(hdr.left() + off, hdr.center().y - g.size().y / 2.0), g, title_color);
        }
        if title_resp.clicked() {
            self.go_today();
        }
    }

    fn month_anim(&self, ui: &Ui) -> f32 {
        let now_t = ui.input(|i| i.time);
        let anim = ease_out(((now_t - self.month_since) as f32 / MONTH_ANIM).max(0.0));
        if anim < 1.0 {
            ui.ctx().request_repaint();
        }
        anim
    }

    pub(super) fn step_period(&mut self, dir: i64) {
        match self.store.config.view_mode {
            CalMode::Month => self.set_month(widgets::add_months(self.month, dir as i32)),
            mode => {
                self.selected += Duration::days(if mode == CalMode::Week { 7 * dir } else { dir });
                self.set_month(self.selected);
            }
        }
    }

    pub(super) fn set_cal_mode(&mut self, mode: CalMode) {
        if self.store.config.view_mode != mode {
            if self.store.config.view_mode == CalMode::Month && widgets::first_of_month(self.selected) != self.month {
                self.selected = if widgets::first_of_month(self.today) == self.month { self.today } else { self.month };
            }
            self.store.config.view_mode = mode;
            self.store.save_config();
        }
    }

    pub(super) fn week_first(&self) -> NaiveDate {
        let back = (self.selected.weekday().num_days_from_monday() + 7 - self.week_start.num_days_from_monday()) % 7;
        self.selected - Duration::days(back as i64)
    }

    fn month_grid(&mut self, ui: &mut Ui) {
        let (pal, lang) = (self.pal, self.lang);
        let w = ui.available_width();
        let anim = self.month_anim(ui);

        let week_numbers = self.store.config.week_numbers;
        let gutter = if week_numbers { 24.0 } else { 0.0 };

        let cell_w = (w - gutter) / 7.0;
        let (wd_rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
        for i in 0..7 {
            let wd = widgets::weekday_add(self.week_start, i);
            let center = pos2(wd_rect.left() + gutter + cell_w * (i as f32 + 0.5), wd_rect.center().y);
            ui.painter().text(center, Align2::CENTER_CENTER, i18n::weekday_short(lang, wd), theme::font(12.0), pal.dim);
        }

        let offset = (self.month.weekday().num_days_from_monday() + 7 - self.week_start.num_days_from_monday()) % 7;
        let grid_start = self.month - Duration::days(offset as i64);
        let (grid, _) = ui.allocate_exact_size(vec2(w, CELL_H * 6.0), Sense::hover());
        let slide = vec2((1.0 - anim) * 28.0 * self.month_dir, 0.0);
        let mut painter = ui.painter().with_clip_rect(grid.expand2(vec2(6.0, 0.0)));
        painter.multiply_opacity(anim);
        let radius = (cell_w * 0.4).min(12.5);
        let cell_rect = |idx: i64| {
            let (row, col) = (idx / 7, idx % 7);
            Rect::from_min_size(
                pos2(grid.left() + gutter + cell_w * col as f32, grid.top() + CELL_H * row as f32),
                vec2(cell_w, CELL_H),
            )
        };
        let circle_center = |cell: Rect| cell.center() - vec2(0.0, 4.0);

        if week_numbers {
            for row in 0..6 {
                let week = (grid_start + Duration::days(row * 7 + 3)).iso_week().week();
                let y = circle_center(cell_rect(row * 7)).y;
                let pos = pos2(grid.left() + gutter / 2.0, y) + slide;
                painter.text(pos, Align2::CENTER_CENTER, week.to_string(), theme::font(11.0), pal.faint);
            }
        }

        let sel_idx = (self.selected - grid_start).num_days();
        if (0..42).contains(&sel_idx) {
            let target = circle_center(cell_rect(sel_idx));
            let ctx = ui.ctx();
            let id = Id::new(("sel", self.month));
            let sx = ctx.animate_value_with_time(id.with("x"), target.x, 0.16);
            let sy = ctx.animate_value_with_time(id.with("y"), target.y, 0.16);
            let c = pos2(sx, sy) + slide;
            painter.circle_filled(c, radius, pal.hover);
            painter.circle_stroke(c, radius, theme::line(pal.accent));
        }

        let mut clicked = None;
        let mut new_event = None;
        for idx in 0..42 {
            let d = grid_start + Duration::days(idx);
            let cell = cell_rect(idx);
            let resp = ui.interact(cell, Id::new(("day", d)), Sense::click());
            let in_month = d.month() == self.month.month();
            let is_today = d == self.today;
            let center = circle_center(cell) + slide;

            let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
            if is_today {
                painter.circle_filled(center, radius, pal.accent);
            } else if hover > 0.0 && d != self.selected {
                painter.circle_filled(center, radius, pal.hover.gamma_multiply(hover));
            }
            let color = if is_today {
                pal.on_accent
            } else if in_month {
                pal.text
            } else {
                pal.faint
            };
            let font = if is_today { theme::semibold(13.0) } else { theme::font(13.0) };
            painter.text(center, Align2::CENTER_CENTER, d.day().to_string(), font, color);

            if let Some(list) = self.day_index.get(&d) {
                let mut dots = Vec::with_capacity(3);
                for &i in list {
                    let c = self.meta[i].color;
                    if !dots.contains(&c) {
                        dots.push(c);
                        if dots.len() == 3 {
                            break;
                        }
                    }
                }
                let step = 6.0;
                let total = (dots.len() as f32 - 1.0) * step;
                let mut dx = center.x - total / 2.0;
                let dy = center.y + radius + 5.0;
                for c in dots {
                    let c = if in_month { c } else { c.gamma_multiply(0.45) };
                    painter.circle_filled(pos2(dx, dy), 2.0, c);
                    dx += step;
                }
            }
            if resp.clicked() {
                clicked = Some(d);
            }
            resp.context_menu(|ui| {
                if ui.button(widgets::glyph_text(glyph::ADD, tr(lang, T::NewEvent))).clicked() {
                    new_event = Some(d);
                    ui.close_menu();
                }
            });
        }
        if let Some(d) = clicked {
            self.selected = d;
            if d.month() != self.month.month() {
                self.set_month(d);
            }
        }
        if let Some(d) = new_event {
            self.selected = d;
            self.start_new_event(d);
        }
    }

    fn agenda(&mut self, ui: &mut Ui, height: f32) {
        let (pal, lang) = (self.pal, self.lang);
        let days = self.store.config.agenda_days.clamp(1, 60) as i64;
        let mut action: Option<RowAction> = None;

        egui::ScrollArea::vertical()
            .id_salt(("agenda", self.selected))
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let mut shown_any = false;
                for i in 0..days {
                    let d = self.selected + Duration::days(i);
                    let list = self.day_index.get(&d);
                    let pinned_day = d == self.selected || d == self.today;
                    if list.is_none() && !pinned_day {
                        continue;
                    }
                    let rel = if d == self.today {
                        Some(tr(lang, T::Today))
                    } else if d == self.today + Duration::days(1) {
                        Some(tr(lang, T::Tomorrow))
                    } else {
                        None
                    };
                    let date = capitalize(&i18n::long_date(lang, d));
                    let text = match rel {
                        Some(r) => format!("{r} · {date}"),
                        None => date,
                    };
                    let color = if d == self.today { pal.accent } else { pal.dim };
                    if shown_any {
                        ui.add_space(6.0);
                    }
                    let hdr = ui.add(
                        egui::Label::new(RichText::new(text).font(theme::semibold(12.5)).color(color)).sense(Sense::click()),
                    );
                    hdr.context_menu(|ui| {
                        if ui.button(widgets::glyph_text(glyph::ADD, tr(lang, T::NewEvent))).clicked() {
                            action = Some(RowAction::NewEvent(d));
                            ui.close_menu();
                        }
                    });
                    ui.add_space(2.0);
                    shown_any = true;

                    match list {
                        Some(list) => {
                            for &idx in list {
                                if let Some(a) = self.event_row(ui, idx, d) {
                                    action = Some(a);
                                }
                            }
                        }
                        None => {
                            let msg = if i == 0 && self.day_index.keys().all(|k| *k < d || *k >= d + Duration::days(days)) {
                                trf(lang, T::NoEventsAhead, days)
                            } else {
                                tr(lang, T::NoEvents).to_string()
                            };
                            let r = ui.add(
                                egui::Label::new(RichText::new(msg).font(theme::font(13.0)).color(pal.faint))
                                    .sense(Sense::click()),
                            );
                            r.context_menu(|ui| {
                                if ui.button(widgets::glyph_text(glyph::ADD, tr(lang, T::NewEvent))).clicked() {
                                    action = Some(RowAction::NewEvent(d));
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                }
            });
        match action {
            Some(RowAction::Details(id)) => self.set_view(View::Event(id)),
            Some(RowAction::Url(url)) => platform::open_url(&url),
            Some(RowAction::NewEvent(d)) => {
                self.selected = d;
                self.start_new_event(d);
            }
            None => {}
        }
    }

    fn event_row(&self, ui: &mut Ui, idx: usize, day: NaiveDate) -> Option<RowAction> {
        let (pal, lang, h24) = (self.pal, self.lang, self.h24);
        let ev = &self.merged[idx];
        let meta = self.meta[idx];
        let now = Utc::now();
        let today = self.today;

        let location = ev.location.trim().replace('\n', " ");
        let cal_name = if self.multi_calendar { self.calendars.get(meta.calendar).map(|c| c.name.as_str()) } else { None };
        let two_lines = !location.is_empty() || cal_name.is_some();
        let h = if two_lines { 46.0 } else { 34.0 };
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let painter = ui.painter().clone();
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        if hover > 0.0 {
            painter.rect_filled(rect, CornerRadius::same(6), pal.hover.gamma_multiply(hover));
        }

        let past = match ev.when {
            When::Timed { end, .. } => end <= now,
            When::AllDay { end, .. } => end <= today,
        };
        let text_color = if past { pal.dim } else { pal.text };
        let color = meta.color;
        let bar_color = if past { color.gamma_multiply(0.5) } else { color };
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(3.0, h - 12.0)),
            CornerRadius::same(2),
            bar_color,
        );

        let time_x = rect.left() + 14.0;
        let mut time_w: f32 = if h24 { 44.0 } else { 62.0 };
        match ev.when {
            When::AllDay { .. } => {
                let g = elided(ui, tr(lang, T::AllDay), theme::font(12.0), pal.dim, 110.0);
                time_w = time_w.max(g.size().x);
                painter.galley(pos2(time_x, rect.top() + 9.0), g, pal.dim);
            }
            When::Timed { start, end } => {
                let s = start.with_timezone(&Local);
                let e = end.with_timezone(&Local);
                let l1 = if s.date_naive() < day { "…".to_string() } else { fmt_time(s, h24) };
                let ends_after =
                    e.date_naive() > day && !(e.time() == NaiveTime::MIN && e.date_naive() == day + Duration::days(1));
                let l2 = if end == start {
                    String::new()
                } else if ends_after {
                    "…".to_string()
                } else {
                    fmt_time(e, h24)
                };
                painter.text(pos2(time_x, rect.top() + 7.0), Align2::LEFT_TOP, l1, theme::font(13.0), text_color);
                if !l2.is_empty() {
                    painter.text(pos2(time_x, rect.top() + 23.0), Align2::LEFT_TOP, l2, theme::font(11.5), pal.dim);
                }
            }
        }

        let mut right = rect.right() - 6.0;
        let mut join_clicked = false;
        if let Some(url) = &ev.join_url {
            if !past {
                let g = painter.layout_no_wrap(tr(lang, T::Join).to_string(), theme::semibold(12.0), pal.on_accent);
                let bw = g.size().x + 18.0;
                let br = Rect::from_min_size(pos2(right - bw, rect.top() + 7.0), vec2(bw, 22.0));
                let jr = ui
                    .interact(br, Id::new(("join", &ev.id, day)), Sense::click())
                    .on_hover_text(url)
                    .on_hover_cursor(CursorIcon::PointingHand);
                let jt = ui.ctx().animate_bool_with_time(jr.id.with("h"), jr.hovered(), 0.1);
                painter.rect_filled(br, CornerRadius::same(11), pal.accent.gamma_multiply(1.0 - 0.15 * jt));
                painter.galley(br.center() - g.size() / 2.0, g, pal.on_accent);
                join_clicked = jr.clicked();
                right = br.left() - 6.0;
            }
        }
        if let When::Timed { start, end } = ev.when {
            if day == today {
                let badge = if now >= start && now < end {
                    Some((tr(lang, T::Now).to_string(), pal.accent))
                } else if start > now && start - now <= Duration::minutes(60) {
                    let mins = ((start - now).num_seconds() + 59) / 60;
                    Some((trf(lang, T::InMinutes, mins), pal.dim))
                } else {
                    None
                };
                if let Some((text, c)) = badge {
                    let g = painter.layout_no_wrap(text, theme::semibold(11.5), c);
                    let pos = pos2(right - g.size().x, rect.top() + 10.0);
                    right = pos.x - 6.0;
                    painter.galley(pos, g, c);
                }
            }
        }

        let text_x = time_x + time_w + 8.0;
        let title_w = (right - text_x).max(20.0);
        let title = widgets::display_title(ev, lang);
        let g = elided(ui, &title, theme::font(14.0), text_color, title_w);
        painter.galley(pos2(text_x, rect.top() + 6.0), g, text_color);
        if two_lines {
            let line_right = rect.right() - 6.0;
            let mut x = text_x;
            let y = rect.top() + 25.0;
            if let Some(name) = cal_name {
                let max = if location.is_empty() { line_right - x } else { ((line_right - x) * 0.5).max(40.0) };
                let c = if past { color.gamma_multiply(0.6) } else { color };
                let g = elided(ui, name, theme::semibold(12.0), c, max);
                let gw = g.size().x;
                painter.galley(pos2(x, y), g, c);
                x += gw;
                if !location.is_empty() {
                    painter.text(pos2(x + 4.0, y), Align2::LEFT_TOP, "·", theme::font(12.0), pal.faint);
                    x += 12.0;
                }
            }
            if !location.is_empty() {
                let g = elided(ui, &location, theme::font(12.0), pal.dim, (line_right - x).max(20.0));
                painter.galley(pos2(x, y), g, pal.dim);
            }
        }

        let mut tip = title;
        if let Some(c) = self.calendars.get(meta.calendar) {
            tip.push_str(&format!("\n{} · {}", c.name, c.account));
        }
        if !location.is_empty() {
            tip.push('\n');
            tip.push_str(&location);
        }
        let resp = resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand);

        let mut action = None;
        resp.context_menu(|ui| {
            if let Some(url) = ev.join_url.as_ref().filter(|_| !past) {
                if ui.button(tr(lang, T::Join)).clicked() {
                    action = Some(RowAction::Url(url.clone()));
                    ui.close_menu();
                }
            }
            if let Some(url) = &ev.web_url {
                if ui.button(tr(lang, T::OpenInBrowser)).clicked() {
                    action = Some(RowAction::Url(url.clone()));
                    ui.close_menu();
                }
            }
            if ui.button(widgets::glyph_text(glyph::ADD, tr(lang, T::NewEvent))).clicked() {
                action = Some(RowAction::NewEvent(day));
                ui.close_menu();
            }
        });

        if join_clicked {
            ev.join_url.clone().map(RowAction::Url)
        } else if resp.clicked() {
            Some(RowAction::Details(ev.id.clone()))
        } else {
            action
        }
    }

    fn welcome(&mut self, ui: &mut Ui, height: f32) {
        let (pal, lang) = (self.pal, self.lang);
        let mut add = false;
        ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(height * 0.15);
                ui.label(RichText::new(glyph::CALENDAR).font(theme::icon(34.0)).color(pal.faint));
                ui.add_space(10.0);
                ui.label(RichText::new(tr(lang, T::Welcome)).color(pal.dim));
                ui.add_space(14.0);
                add = primary_button(ui, tr(lang, T::AddAccount), &pal, 180.0).clicked();
            });
            ui.allocate_space(ui.available_size());
        });
        if add {
            self.add = super::AddForm::default();
            self.set_view(View::AddAccount);
        }
    }

    fn footer(&mut self, ui: &mut Ui) {
        let (pal, lang) = (self.pal, self.lang);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        let now = ui.input(|i| i.time);
        let offline_text = self.offline.then(|| {
            let age = match self.last_sync {
                Some(t) if t.date_naive() == self.today => fmt_time(t, self.h24),
                Some(t) => format!("{} {}", crate::i18n::day_month(lang, t.date_naive()), fmt_time(t, self.h24)),
                None => "—".to_string(),
            };
            trf(lang, T::Offline, age)
        });
        let flash = self.flash.as_ref().filter(|(_, until)| *until > now).map(|(t, _)| t.clone());
        if let Some(text) = flash {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            paint_glyph(ui, rect.left_center() + vec2(6.0, 0.0), glyph::CHECK, 11.0, pal.accent, 0.0);
            ui.painter().text(rect.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, text, theme::font(12.0), pal.accent);
        } else {
            self.flash = None;
            let text = if let Some(t) = &offline_text {
                t.clone()
            } else if self.syncing {
                tr(lang, T::Syncing).to_string()
            } else if let Some(t) = self.last_sync {
                trf(lang, T::Updated, fmt_time(t, self.h24))
            } else if self.store.config.accounts.is_empty() {
                String::new()
            } else {
                tr(lang, T::NotSynced).to_string()
            };
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, text, theme::font(12.0), pal.faint);
        }

        if let Some(rel) = &self.update {
            let x = if self.errors.is_empty() { rect.right() - 40.0 } else { rect.right() - 68.0 };
            let r = Rect::from_min_size(pos2(x, rect.top() - 3.0), vec2(26.0, 26.0));
            let tip = trf(lang, T::UpdateAvailable, &rel.version);
            if icon_button(ui, r, "update", glyph::DOWNLOAD, &tip, pal.accent, &pal, 0.0).clicked() {
                platform::open_url(&rel.page);
            }
        }

        if !self.errors.is_empty() {
            let details: Vec<String> = self
                .errors
                .iter()
                .map(|(id, e)| {
                    let name =
                        self.store.config.accounts.iter().find(|a| a.id == *id).map(|a| a.label.as_str()).unwrap_or(id);
                    format!("{name}: {e}")
                })
                .collect();
            let title = offline_text.unwrap_or_else(|| tr(lang, T::SyncErrors).to_string());
            let tip = format!("{title}\n\n{}", details.join("\n"));
            let r = Rect::from_min_size(pos2(rect.right() - 40.0, rect.top() - 3.0), vec2(26.0, 26.0));
            if icon_button(ui, r, "errors", glyph::WARNING, &tip, pal.error, &pal, 0.0).clicked() {
                self.set_view(View::Settings);
            }
        }
    }

    pub(super) fn sub_header(&mut self, ui: &mut Ui, ctx: &egui::Context, title: &str) -> bool {
        let pal = self.pal;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let back = Rect::from_min_size(pos2(rect.left() - 6.0, rect.top() + 6.0), vec2(32.0, 32.0));
        let clicked = icon_button(ui, back, "back", glyph::BACK, tr(self.lang, T::Back), pal.text, &pal, 0.0).clicked();
        let max_w = rect.width() - 34.0 - 36.0;
        let g = elided(ui, title, theme::semibold(17.0), pal.text, max_w);
        ui.painter().galley(pos2(rect.left() + 34.0, rect.center().y - g.size().y / 2.0), g, pal.text);
        let close = Rect::from_min_size(pos2(rect.right() - 30.0, rect.top() + 7.0), vec2(30.0, 30.0));
        if icon_button(ui, close, "close", glyph::CLOSE, tr(self.lang, T::Hide), pal.dim, &pal, 0.0).clicked() {
            self.close(ctx);
        }
        clicked
    }

    pub(super) fn resize_grip(&self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let size = 16.0;
        egui::Area::new(Id::new("resize-grip"))
            .fixed_pos(screen.max - vec2(size, size))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::drag());
                let resp = resp.on_hover_cursor(CursorIcon::ResizeNwSe);
                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
                }
                let c = if resp.hovered() { self.pal.dim } else { self.pal.faint };
                for (dx, dy) in [(11.0, 11.0), (7.0, 11.0), (11.0, 7.0)] {
                    ui.painter().circle_filled(rect.min + vec2(dx, dy), 1.0, c);
                }
            });
    }
}
