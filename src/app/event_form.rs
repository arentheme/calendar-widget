use super::widgets::{self, color_dot, fmt_minutes, primary_button};
use super::{App, View};
use crate::config::ProviderKind;
use crate::i18n::{self, capitalize, tr, trf, T};
use crate::model::{local_midnight_utc, Alarm, Event, Meeting, NewEvent, Repeat, Scope, When};
use crate::providers::random_id;
use crate::sync;
use crate::theme::{self, glyph, CALENDAR_COLORS};
use chrono::{Duration, Local, NaiveDate, TimeZone, Timelike, Utc};
use eframe::egui::{self, vec2, Align, Color32, Id, RichText, Ui};

const STEP_MIN: u32 = 15;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum MeetingChoice {
    #[default]
    None,
    Native,
    Jitsi(usize),
    Custom,
}

pub struct EditTarget {
    pub account_id: String,
    pub calendar_id: String,
    pub event_id: String,
    pub original: Event,
    pub scope: Scope,
}

#[derive(Default)]
pub struct EventForm {
    pub calendar: Option<(String, String)>,
    pub title: String,
    pub location: String,
    pub description: String,
    pub all_day: bool,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub start_min: u32,
    pub end_min: u32,
    pub meeting: MeetingChoice,
    pub custom_link: String,
    pub repeat: Repeat,
    pub alarm: Alarm,
    alarm_initial: Alarm,
    pub busy: bool,
    pub error: Option<String>,
    pub edit: Option<EditTarget>,
    focus_title: bool,
}

struct Target {
    account_id: String,
    calendar_id: String,
    kind: ProviderKind,
    label: String,
    color: Color32,
}

impl App {
    pub(super) fn start_new_event(&mut self, date: NaiveDate) {
        self.start_new_event_at(date, None);
    }

    pub(super) fn start_new_event_at(&mut self, date: NaiveDate, minute: Option<u32>) {
        let now = Local::now();
        let start_min = if let Some(m) = minute {
            m.min(24 * 60 - 2 * STEP_MIN)
        } else if date == now.date_naive() {
            ((now.hour() + 1) * 60).min(23 * 60)
        } else {
            9 * 60
        };
        let targets = self.write_targets();
        let calendar = self
            .store
            .config
            .last_calendar
            .clone()
            .filter(|(a, c)| targets.iter().any(|t| &t.account_id == a && &t.calendar_id == c))
            .or_else(|| targets.first().map(|t| (t.account_id.clone(), t.calendar_id.clone())));
        self.form = EventForm {
            calendar,
            start_date: date,
            end_date: date,
            start_min,
            end_min: (start_min + 60).min(24 * 60 - STEP_MIN),
            focus_title: true,
            ..Default::default()
        };
        self.set_view(View::NewEvent);
    }

    pub(super) fn start_edit_event(&mut self, ev: &Event, scope: Scope) {
        if ev.source.is_none() {
            return;
        }
        let local = |t: chrono::DateTime<Utc>| {
            let l = t.with_timezone(&Local);
            (l.date_naive(), l.hour() * 60 + l.minute())
        };
        let (all_day, start_date, start_min, end_date, end_min) = match ev.when {
            When::AllDay { start, end } => (true, start, 9 * 60, (end - Duration::days(1)).max(start), 10 * 60),
            When::Timed { start, end } => {
                let (sd, sm) = local(start);
                let (ed, em) = local(end);
                (false, sd, sm, ed, em)
            }
        };
        self.form = EventForm {
            calendar: Some((ev.account_id.clone(), ev.calendar_id.clone())),
            title: ev.title.clone(),
            location: ev.location.clone(),
            description: ev.description.clone(),
            all_day,
            start_date,
            end_date,
            start_min,
            end_min,
            repeat: match (ev.recurring, scope) {
                (false, _) => Repeat::None,
                (true, Scope::One) => Repeat::Unchanged,
                (true, Scope::All) => ev.rrule.as_deref().map(Repeat::from_rrule).unwrap_or(Repeat::Unchanged),
            },
            alarm: Alarm::from_alarms(&ev.alarms),
            alarm_initial: Alarm::from_alarms(&ev.alarms),
            edit: Some(EditTarget {
                account_id: ev.account_id.clone(),
                calendar_id: ev.calendar_id.clone(),
                event_id: ev.id.clone(),
                original: ev.clone(),
                scope,
            }),
            focus_title: true,
            ..Default::default()
        };
        self.set_view(View::NewEvent);
    }

    fn write_targets(&self) -> Vec<Target> {
        let mut out = Vec::new();
        for acc in &self.store.config.accounts {
            for (i, cal) in acc.calendars.iter().enumerate().filter(|(_, c)| c.writable) {
                let fallback = theme::parse_hex(CALENDAR_COLORS[i % CALENDAR_COLORS.len()]).unwrap_or(Color32::GRAY);
                out.push(Target {
                    account_id: acc.id.clone(),
                    calendar_id: cal.id.clone(),
                    kind: acc.kind,
                    label: format!("{} — {}", cal.name, acc.label),
                    color: theme::parse_hex(cal.shown_color()).unwrap_or(fallback),
                });
            }
        }
        out
    }

    pub(super) fn event_form_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let (pal, lang, h24) = (self.pal, self.lang, self.h24);
        let editing = self.form.edit.is_some();
        let heading = if editing { tr(lang, T::EditEvent) } else { tr(lang, T::NewEvent) };
        if self.sub_header(ui, ctx, heading) && !self.form.busy {
            let back = self.form.edit.take().map(|t| View::Event(t.event_id)).unwrap_or(View::Main);
            self.set_view(back);
            return;
        }
        let targets = self.write_targets();
        if targets.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(tr(lang, T::NoWritable)).color(pal.dim));
            return;
        }

        let jitsi_servers = self.store.config.jitsi_host_list();
        let series_scope = self.form.edit.as_ref().filter(|t| t.original.recurring).map(|t| t.scope);
        let mut submit = false;
        let busy = self.form.busy;
        let f = &mut self.form;
        let selected = f
            .calendar
            .as_ref()
            .and_then(|(a, c)| targets.iter().position(|t| &t.account_id == a && &t.calendar_id == c))
            .unwrap_or(0);
        let target = &targets[selected];

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(scope) = series_scope {
                let text = if scope == Scope::One { T::OnlyThisEvent } else { T::AllEvents };
                ui.label(RichText::new(tr(lang, text)).font(theme::semibold(12.5)).color(pal.accent));
                ui.add_space(4.0);
            }
            ui.add_enabled_ui(!busy, |ui| {
                ui.label(RichText::new(tr(lang, T::EventTitle)).font(theme::font(12.5)));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut f.title)
                        .font(theme::font(15.0))
                        .desired_width(f32::INFINITY)
                        .margin(vec2(8.0, 6.0)),
                );
                if std::mem::take(&mut f.focus_title) {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                ui.add_space(8.0);

                ui.label(RichText::new(tr(lang, T::Calendar)).font(theme::font(12.5)));
                ui.horizontal(|ui| {
                    color_dot(ui, target.color);
                    if editing {
                        ui.add(egui::Label::new(RichText::new(&target.label).color(pal.text)).truncate());
                        return;
                    }
                    egui::ComboBox::from_id_salt("ev-cal")
                        .selected_text(&target.label)
                        .width(ui.available_width())
                        .truncate()
                        .show_ui(ui, |ui| {
                            for t in &targets {
                                let on = t.account_id == target.account_id && t.calendar_id == target.calendar_id;
                                let text = RichText::new(format!("●  {}", t.label));
                                if ui.selectable_label(on, text.color(t.color)).clicked() {
                                    f.calendar = Some((t.account_id.clone(), t.calendar_id.clone()));
                                }
                            }
                        });
                });
                ui.add_space(8.0);

                if ui.checkbox(&mut f.all_day, tr(lang, T::AllDay)).changed() {
                    let choices: &[i64] = if f.all_day { &Alarm::ALL_DAY } else { &Alarm::TIMED };
                    if let Alarm::Before(m) = f.alarm {
                        if !choices.contains(&m) {
                            f.alarm = Alarm::None;
                        }
                    }
                }
                ui.add_space(4.0);
                let before = (f.start_date, f.start_min);
                egui::Grid::new("ev-when").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(tr(lang, T::Starts));
                    date_stepper(ui, &mut f.start_date, lang);
                    if !f.all_day {
                        time_combo(ui, "st", &mut f.start_min, h24);
                    }
                    ui.end_row();
                    let shift = (f.start_date - before.0).num_minutes() + f.start_min as i64 - before.1 as i64;
                    if shift != 0 {
                        let end = f.end_date.and_hms_opt(0, 0, 0).unwrap_or_default()
                            + Duration::minutes(f.end_min as i64 + shift);
                        f.end_date = end.date();
                        f.end_min = end.time().num_seconds_from_midnight() / 60;
                    }
                    ui.label(tr(lang, T::Ends));
                    date_stepper(ui, &mut f.end_date, lang);
                    if !f.all_day {
                        time_combo(ui, "et", &mut f.end_min, h24);
                    }
                    ui.end_row();
                });
                ui.add_space(8.0);

                if series_scope != Some(Scope::One) {
                    ui.label(RichText::new(tr(lang, T::Repeat)).font(theme::font(12.5)));
                    let start = f.start_date;
                    let name = |r: Repeat| repeat_label(r, start, lang);
                    egui::ComboBox::from_id_salt("ev-repeat")
                        .selected_text(name(f.repeat))
                        .width(ui.available_width())
                        .truncate()
                        .show_ui(ui, |ui| {
                            if series_scope == Some(Scope::All) {
                                ui.selectable_value(&mut f.repeat, Repeat::Unchanged, name(Repeat::Unchanged));
                            }
                            for r in Repeat::CHOICES {
                                ui.selectable_value(&mut f.repeat, r, name(r));
                            }
                        });
                    ui.add_space(8.0);
                }

                ui.label(RichText::new(tr(lang, T::Reminder)).font(theme::font(12.5)));
                let all_day = f.all_day;
                let name = |a: Alarm| alarm_label(a, all_day, lang, h24);
                egui::ComboBox::from_id_salt("ev-alarm")
                    .selected_text(name(f.alarm))
                    .width(ui.available_width())
                    .height(420.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        if f.alarm_initial == Alarm::Unchanged {
                            ui.selectable_value(&mut f.alarm, Alarm::Unchanged, name(Alarm::Unchanged));
                        }
                        ui.selectable_value(&mut f.alarm, Alarm::None, name(Alarm::None));
                        let choices: &[i64] = if all_day { &Alarm::ALL_DAY } else { &Alarm::TIMED };
                        if let Alarm::Before(m) = f.alarm_initial {
                            if !choices.contains(&m) {
                                ui.selectable_value(&mut f.alarm, f.alarm_initial, name(f.alarm_initial));
                            }
                        }
                        for &m in choices {
                            ui.selectable_value(&mut f.alarm, Alarm::Before(m), name(Alarm::Before(m)));
                        }
                    });
                ui.add_space(8.0);

                widgets::text_field(ui, tr(lang, T::Location), &mut f.location, false);

                if !editing {
                    ui.label(RichText::new(tr(lang, T::OnlineMeeting)).font(theme::font(12.5)));
                    let native = match target.kind {
                        ProviderKind::Google => Some("Google Meet"),
                        ProviderKind::Microsoft => Some("Microsoft Teams"),
                        _ => None,
                    };
                    if native.is_none() && f.meeting == MeetingChoice::Native {
                        f.meeting = MeetingChoice::None;
                    }
                    if let MeetingChoice::Jitsi(i) = f.meeting {
                        if i >= jitsi_servers.len() {
                            f.meeting = MeetingChoice::Jitsi(0);
                        }
                    }
                    let name = |m: MeetingChoice| match m {
                        MeetingChoice::None => tr(lang, T::NoneValue).to_string(),
                        MeetingChoice::Native => native.unwrap_or_default().to_string(),
                        MeetingChoice::Jitsi(i) => format!("Jitsi Meet ({})", jitsi_servers.get(i).map(String::as_str).unwrap_or("")),
                        MeetingChoice::Custom => tr(lang, T::CustomLink).to_string(),
                    };
                    egui::ComboBox::from_id_salt("ev-meet")
                        .selected_text(name(f.meeting))
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut f.meeting, MeetingChoice::None, name(MeetingChoice::None));
                            if native.is_some() {
                                ui.selectable_value(&mut f.meeting, MeetingChoice::Native, name(MeetingChoice::Native));
                            }
                            for i in 0..jitsi_servers.len() {
                                ui.selectable_value(&mut f.meeting, MeetingChoice::Jitsi(i), name(MeetingChoice::Jitsi(i)));
                            }
                            ui.selectable_value(&mut f.meeting, MeetingChoice::Custom, name(MeetingChoice::Custom));
                        });
                    if f.meeting == MeetingChoice::Custom {
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut f.custom_link)
                                .hint_text("https://")
                                .desired_width(f32::INFINITY),
                        );
                    }
                    ui.add_space(8.0);
                }

                ui.label(RichText::new(tr(lang, T::Description)).font(theme::font(12.5)));
                ui.add(egui::TextEdit::multiline(&mut f.description).desired_rows(3).desired_width(f32::INFINITY));
            });

            ui.add_space(12.0);
            if busy {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(16.0));
                    ui.label(RichText::new(tr(lang, T::Saving)).color(pal.dim));
                });
            } else {
                let w = ui.available_width();
                let ok = !f.title.trim().is_empty();
                submit |= ui
                    .add_enabled_ui(ok, |ui| primary_button(ui, tr(lang, if editing { T::Save } else { T::Create }), &pal, w))
                    .inner
                    .clicked();
                if !ok {
                    submit = false;
                }
            }
            if let Some(err) = &f.error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).font(theme::font(12.0)).color(pal.error));
            }
        });

        let (account_id, calendar_id) = match &self.form.edit {
            Some(t) => (t.account_id.clone(), t.calendar_id.clone()),
            None => (target.account_id.clone(), target.calendar_id.clone()),
        };
        if submit && !busy {
            self.submit_event(account_id, calendar_id, &jitsi_servers);
        }
    }

    fn submit_event(&mut self, account_id: String, calendar_id: String, jitsi_servers: &[String]) {
        let lang = self.lang;
        let f = &mut self.form;
        f.error = None;

        let when = if f.all_day {
            if f.end_date < f.start_date {
                f.error = Some(tr(lang, T::EndBeforeStart).to_string());
                return;
            }
            When::AllDay { start: f.start_date, end: f.end_date + Duration::days(1) }
        } else {
            let start = local_instant(f.start_date, f.start_min);
            let end = local_instant(f.end_date, f.end_min);
            if end <= start {
                f.error = Some(tr(lang, T::EndBeforeStart).to_string());
                return;
            }
            When::Timed { start, end }
        };

        let meeting = match f.meeting {
            MeetingChoice::None => Meeting::None,
            MeetingChoice::Native => Meeting::Native,
            MeetingChoice::Jitsi(i) => {
                let server = jitsi_servers.get(i).map(String::as_str).unwrap_or("meet.jit.si");
                Meeting::Link(format!("https://{server}/{}", jitsi_room(&f.title)))
            }
            MeetingChoice::Custom => {
                let link = f.custom_link.trim();
                if link.is_empty() {
                    Meeting::None
                } else if link.contains("://") {
                    Meeting::Link(link.to_string())
                } else {
                    Meeting::Link(format!("https://{link}"))
                }
            }
        };

        let event = NewEvent {
            calendar_id: calendar_id.clone(),
            title: f.title.trim().to_string(),
            location: f.location.trim().to_string(),
            description: f.description.trim().to_string(),
            when,
            meeting,
            repeat: f.repeat,
            alarm: if f.edit.is_some() && f.alarm == f.alarm_initial { Alarm::Unchanged } else { f.alarm },
        };
        let Some(job) = self.job_for(&account_id) else { return };
        self.form.busy = true;
        let repaint = self.ctx.clone();
        if let Some(t) = &self.form.edit {
            sync::change_event(job, t.original.clone(), Some(event), t.scope, self.msg_tx.clone(), move || repaint.request_repaint());
            return;
        }
        self.store.config.last_calendar = Some((account_id, calendar_id));
        self.store.save_config();
        sync::create_event(job, event, self.msg_tx.clone(), move || repaint.request_repaint());
    }
}

fn repeat_label(r: Repeat, start: NaiveDate, lang: i18n::Lang) -> String {
    use chrono::Datelike;
    match r {
        Repeat::None => tr(lang, T::RepeatNone).to_string(),
        Repeat::Daily => tr(lang, T::RepeatDaily).to_string(),
        Repeat::Weekdays => tr(lang, T::RepeatWeekdays).to_string(),
        Repeat::Weekly => format!("{} ({})", tr(lang, T::RepeatWeekly), i18n::weekday_long(lang, start.weekday())),
        Repeat::Monthly => format!("{} ({})", tr(lang, T::RepeatMonthly), start.day()),
        Repeat::Yearly => format!("{} ({})", tr(lang, T::RepeatYearly), i18n::day_month(lang, start)),
        Repeat::Unchanged => tr(lang, T::RepeatKeep).to_string(),
    }
}

pub fn alarm_label(a: Alarm, all_day: bool, lang: i18n::Lang, h24: bool) -> String {
    let m = match a {
        Alarm::None => return tr(lang, T::ReminderNone).to_string(),
        Alarm::Unchanged => return tr(lang, T::RepeatKeep).to_string(),
        Alarm::Before(m) => m,
    };
    let span = |m: i64| {
        if m % 10080 == 0 {
            trf(lang, T::WeeksBefore, m / 10080)
        } else if m % 1440 == 0 {
            trf(lang, T::DaysBefore, m / 1440)
        } else if m % 60 == 0 {
            trf(lang, T::HoursBefore, m / 60)
        } else {
            trf(lang, T::MinBefore, m)
        }
    };
    if !all_day {
        return if m == 0 { tr(lang, T::AtStart).to_string() } else { span(m) };
    }
    if m <= 0 {
        return fmt_minutes((-m).min(24 * 60 - 1) as u32, h24);
    }
    let days = (m + 1439) / 1440;
    let at = (days * 1440 - m) as u32;
    format!("{}, {}", span(days * 1440), fmt_minutes(at, h24))
}

fn local_instant(date: NaiveDate, minutes: u32) -> chrono::DateTime<Utc> {
    let naive = date.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(minutes as i64);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| local_midnight_utc(date) + Duration::minutes(minutes as i64))
}

fn jitsi_room(title: &str) -> String {
    let mut slug = String::new();
    for word in title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if slug.len() > 32 {
            break;
        }
        if !slug.is_empty() {
            slug.push('-');
        }
        slug.extend(word.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()));
    }
    let slug = slug.trim_matches('-').to_string();
    let rand: String = random_id().chars().take(8).collect();
    if slug.is_empty() {
        format!("meeting-{rand}")
    } else {
        format!("{slug}-{rand}")
    }
}

fn date_stepper(ui: &mut Ui, date: &mut NaiveDate, lang: i18n::Lang) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if ui.add(egui::Button::new(widgets::glyph_text(glyph::CHEVRON_LEFT, "")).small()).clicked() {
            *date -= Duration::days(1);
        }
        let text = capitalize(&i18n::long_date(lang, *date));
        ui.add_sized(vec2(118.0, 20.0), egui::Label::new(RichText::new(text).font(theme::font(12.5))).truncate());
        if ui.add(egui::Button::new(widgets::glyph_text(glyph::CHEVRON_RIGHT, "")).small()).clicked() {
            *date += Duration::days(1);
        }
    });
}

fn time_combo(ui: &mut Ui, id: &str, minutes: &mut u32, h24: bool) {
    let scrolled = Id::new(("time-scrolled", id));
    let res = egui::ComboBox::from_id_salt(("time", id))
        .selected_text(fmt_minutes(*minutes, h24))
        .width(76.0)
        .height(220.0)
        .show_ui(ui, |ui| {
            let done = ui.data(|d| d.get_temp::<bool>(scrolled)).unwrap_or(false);
            let mut m = 0;
            while m < 24 * 60 {
                let on = *minutes == m;
                let r = ui.selectable_label(on, fmt_minutes(m, h24));
                if r.clicked() {
                    *minutes = m;
                }
                if !done && (on || (*minutes > m && *minutes < m + STEP_MIN)) {
                    r.scroll_to_me(Some(Align::Center));
                }
                m += STEP_MIN;
            }
            ui.data_mut(|d| d.insert_temp(scrolled, true));
        });
    if res.inner.is_none() {
        ui.data_mut(|d| d.remove::<bool>(scrolled));
    }
}
