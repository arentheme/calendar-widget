mod accounts;
mod details;
mod event_form;
mod main_view;
mod settings;
mod timeline;
mod widgets;

use crate::config::{Cache, CalendarInfo, Secret, Store, ThemePref, TimeFormat, WeekStart, WindowGeom};
use crate::i18n::{tr, trf, Lang, T};
use crate::model::{self, Event, FetchRange, When};
use crate::notify::{Notifier, Reminder};
use crate::providers::{Job, SyncOutput};
use crate::sync::{self, Cmd, Msg};
use crate::theme::{self, Palette, CALENDAR_COLORS};
use crate::tray::{Tray, TrayCmd};
use crate::{applog, platform, shell};
use chrono::{DateTime, Duration, Local, NaiveDate, Timelike, Utc, Weekday};
use eframe::egui::{self, Color32};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

use accounts::AddForm;
use event_form::EventForm;

pub const DEFAULT_SIZE: [f32; 2] = [360.0, 640.0];

#[derive(Clone, PartialEq, Eq)]
enum View {
    Main,
    Settings,
    AddAccount,
    NewEvent,
    Event(String),
}

#[derive(Clone, Copy)]
struct EventMeta {
    color: Color32,
    calendar: usize,
}

struct CalendarMeta {
    name: String,
    account: String,
}

#[derive(Clone, PartialEq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

pub struct App {
    ctx: egui::Context,
    store: Store,
    hwnd: isize,
    lang: Lang,
    pal: Palette,
    week_start: Weekday,
    h24: bool,
    cjk_loaded: bool,
    autostart: bool,

    sync_tx: Sender<Cmd>,
    msg_tx: Sender<Msg>,
    msg_rx: Receiver<Msg>,
    tray: Option<Tray>,
    tray_rx: Receiver<TrayCmd>,
    quitting: Arc<AtomicBool>,
    notifier: Notifier,
    open_rx: Receiver<String>,

    events: HashMap<String, Vec<Event>>,
    previews: Vec<(String, Event, Instant)>,
    merged: Vec<Event>,
    meta: Vec<EventMeta>,
    calendars: Vec<CalendarMeta>,
    multi_calendar: bool,
    day_index: HashMap<NaiveDate, Vec<usize>>,

    range: FetchRange,
    today: NaiveDate,
    month: NaiveDate,
    selected: NaiveDate,
    view: View,
    view_since: f64,
    month_since: f64,
    month_dir: f32,
    timeline_key: Option<(crate::config::CalMode, NaiveDate)>,
    timeline_scroll: Option<f32>,
    add: AddForm,
    form: EventForm,
    details_busy: bool,
    confirm_delete: bool,
    confirm_remove: Option<String>,
    series_prompt: Option<bool>,
    details_error: Option<String>,
    recording_hotkey: bool,
    backup_note: Option<(String, bool)>,
    file_dialog_open: bool,
    update: Option<crate::update::Release>,
    update_state: UpdateState,
    update_auto: Arc<AtomicBool>,
    flash: Option<(String, f64)>,

    syncing: bool,
    last_sync: Option<DateTime<Local>>,
    offline: bool,
    round_ok: bool,
    round_network_failed: bool,
    first_sync_logged: bool,
    errors: BTreeMap<String, String>,

    geom_pending: Option<(WindowGeom, Instant)>,
    last_theme_check: Instant,
    start_in_tray: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, store: Store, start_in_tray: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        egui_extras::install_image_loaders(&ctx);
        let mut hwnd = widgets::window_handle(cc);
        if hwnd == 0 {
            hwnd = platform::find_own_window();
        }

        let lang = store.config.language.unwrap_or_else(system_lang);
        let pal = Palette::new(resolve_dark(store.config.theme), custom_accent(&store.config.accent));
        theme::install_fonts(&ctx, lang == Lang::Zh);
        theme::apply(&ctx, &pal);
        platform::style_window(hwnd, pal.border_rgb());
        model::set_extra_meeting_hosts(store.config.meeting_host_list());

        let (msg_tx, msg_rx) = channel();
        let repaint = ctx.clone();
        let sync_tx = sync::spawn(msg_tx.clone(), move || repaint.request_repaint());

        let quitting = Arc::new(AtomicBool::new(false));
        let (tray_tx, tray_rx) = channel();
        let tray = Tray::new(lang, hwnd, ctx.clone(), tray_tx, quitting.clone());

        let repaint = ctx.clone();
        shell::start(hwnd, store.config.hotkey, store.config.replace_taskbar_clock, move || repaint.request_repaint());

        let (open_tx, open_rx) = channel();
        let repaint = ctx.clone();
        let notifier = Notifier::spawn(move |id| {
            let _ = open_tx.send(id);
            platform::show_window(hwnd);
            repaint.request_repaint();
        });

        let today = Local::now().date_naive();
        let cache = Store::load_cache();
        let mut app = Self {
            ctx,
            hwnd,
            lang,
            pal,
            week_start: Weekday::Mon,
            h24: true,
            cjk_loaded: lang == Lang::Zh,
            autostart: platform::autostart_enabled(),
            sync_tx,
            msg_tx,
            msg_rx,
            tray,
            tray_rx,
            quitting,
            notifier,
            open_rx,
            events: cache.events,
            previews: Vec::new(),
            merged: Vec::new(),
            meta: Vec::new(),
            calendars: Vec::new(),
            multi_calendar: false,
            day_index: HashMap::new(),
            range: FetchRange::from_local_days(
                widgets::add_months(widgets::first_of_month(today), -1),
                today + Duration::days(120),
            ),
            today,
            month: widgets::first_of_month(today),
            selected: today,
            view: View::Main,
            view_since: 0.0,
            month_since: -10.0,
            month_dir: 0.0,
            timeline_key: None,
            timeline_scroll: None,
            add: AddForm::default(),
            form: EventForm::default(),
            details_busy: false,
            confirm_delete: false,
            confirm_remove: None,
            series_prompt: None,
            details_error: None,
            recording_hotkey: false,
            backup_note: None,
            file_dialog_open: false,
            update: None,
            update_state: UpdateState::Idle,
            update_auto: Arc::new(AtomicBool::new(store.config.check_updates)),
            flash: None,
            syncing: false,
            last_sync: cache.synced_at,
            offline: false,
            round_ok: false,
            round_network_failed: false,
            first_sync_logged: false,
            errors: BTreeMap::new(),
            geom_pending: None,
            last_theme_check: Instant::now(),
            start_in_tray,
            store,
        };
        if start_in_tray {
            platform::set_cloaked(hwnd, true);
        }
        platform::spawn_paint_watchdog(hwnd);
        std::thread::spawn(|| {
            crate::guide::ensure();
        });
        if app.autostart {
            platform::set_autostart(true, app.store.config.start_hidden);
        }
        app.spawn_update_checker();
        app.resolve_locale_prefs();
        app.rebuild();
        app.push_jobs();
        if !app.store.config.accounts.is_empty() {
            let _ = app.sync_tx.send(Cmd::SyncNow);
        }
        app
    }

    fn set_view(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            self.confirm_delete = false;
            self.confirm_remove = None;
            self.series_prompt = None;
            self.details_error = None;
            self.view_since = self.ctx.input(|i| i.time);
        }
    }

    fn set_month(&mut self, month: NaiveDate) {
        let month = widgets::first_of_month(month);
        if month != self.month {
            self.month_dir = if month > self.month { 1.0 } else { -1.0 };
            self.month_since = self.ctx.input(|i| i.time);
            self.month = month;
            self.ensure_range();
        }
    }

    fn resolve_locale_prefs(&mut self) {
        let cfg = &self.store.config;
        self.week_start = match cfg.week_start {
            WeekStart::System => platform::first_day_of_week(),
            WeekStart::Monday => Weekday::Mon,
            WeekStart::Saturday => Weekday::Sat,
            WeekStart::Sunday => Weekday::Sun,
        };
        self.h24 = match cfg.time_format {
            TimeFormat::System => platform::uses_24h(),
            TimeFormat::H24 => true,
            TimeFormat::H12 => false,
        };
    }

    fn apply_theme(&mut self) {
        self.pal = Palette::new(resolve_dark(self.store.config.theme), custom_accent(&self.store.config.accent));
        theme::apply(&self.ctx, &self.pal);
        platform::style_window(self.hwnd, self.pal.border_rgb());
    }

    fn rebuild(&mut self) {
        self.calendars.clear();
        let mut lookup: HashMap<(&str, &str), EventMeta> = HashMap::new();
        for acc in &self.store.config.accounts {
            for (i, cal) in acc.calendars.iter().enumerate().filter(|(_, c)| c.enabled) {
                let fallback = theme::parse_hex(CALENDAR_COLORS[i % CALENDAR_COLORS.len()]).unwrap_or(Color32::GRAY);
                lookup.insert(
                    (acc.id.as_str(), cal.id.as_str()),
                    EventMeta { color: theme::parse_hex(cal.shown_color()).unwrap_or(fallback), calendar: self.calendars.len() },
                );
                self.calendars.push(CalendarMeta { name: cal.name.clone(), account: acc.label.clone() });
            }
        }
        self.multi_calendar = self.calendars.len() > 1;

        let mut visible: Vec<(Event, EventMeta)> = Vec::new();
        let now = Instant::now();
        self.previews.retain(|(_, _, until)| *until > now);
        let previews = self.previews.iter().map(|(acc, e, _)| (acc, e));
        let synced = self.events.iter().flat_map(|(acc, evs)| evs.iter().map(move |e| (acc, e)));
        for (acc_id, e) in synced.chain(previews) {
            if let Some(m) = lookup.get(&(acc_id.as_str(), e.calendar_id.as_str())) {
                visible.push((e.clone(), *m));
            }
        }
        visible.sort_by(|(a, _), (b, _)| {
            (a.when.sort_instant(), !a.when.is_all_day(), &a.title).cmp(&(b.when.sort_instant(), !b.when.is_all_day(), &b.title))
        });

        let needs_cjk = visible.iter().any(|(e, _)| widgets::has_cjk(&e.title) || widgets::has_cjk(&e.location));
        let (merged, meta): (Vec<Event>, Vec<EventMeta>) = visible.into_iter().unzip();
        self.merged = merged;
        self.meta = meta;

        self.day_index.clear();
        for (i, e) in self.merged.iter().enumerate() {
            let (first, last) = e.when.local_days();
            let mut d = first;
            for _ in 0..62 {
                if d > last {
                    break;
                }
                self.day_index.entry(d).or_default().push(i);
                d += Duration::days(1);
            }
        }

        if needs_cjk && !self.cjk_loaded {
            self.cjk_loaded = true;
            theme::install_fonts(&self.ctx, true);
        }
        self.push_reminders();
    }

    fn push_reminders(&self) {
        let now = Utc::now();
        let horizon = now + Duration::days(2);
        let cfg = &self.store.config;
        let today = Local::now().date_naive();
        let reminders = self
            .merged
            .iter()
            .filter_map(|e| {
                let (start, end) = match e.when {
                    When::Timed { start, end } => (start, end),
                    When::AllDay { start, end } => (model::local_midnight_utc(start), model::local_midnight_utc(end)),
                };
                if end <= now {
                    return None;
                }
                let mut due: Vec<DateTime<Utc>> = Vec::new();
                if let (When::Timed { .. }, Some(m)) = (&e.when, cfg.notify_minutes) {
                    due.push(start - Duration::minutes(m as i64));
                }
                if cfg.calendar_alarms {
                    due.extend(e.alarm_instants());
                }
                due.retain(|d| *d > now - Duration::minutes(10) && *d < horizon);
                due.sort_unstable();
                due.dedup();
                if due.is_empty() {
                    return None;
                }
                let mut body = widgets::reminder_body(e, self.h24);
                let day = e.when.local_days().0;
                if day != today {
                    let date = if day == today + Duration::days(1) {
                        tr(self.lang, T::Tomorrow).to_string()
                    } else {
                        crate::i18n::capitalize(&crate::i18n::long_date(self.lang, day))
                    };
                    body = if body.is_empty() { date } else { format!("{date} · {body}") };
                }
                Some(Reminder {
                    id: e.id.clone(),
                    title: widgets::display_title(e, self.lang),
                    body,
                    end,
                    join_url: e.join_url.clone(),
                    due,
                })
            })
            .collect();
        self.notifier.update(reminders, tr(self.lang, T::Join));
    }

    fn notice_all_day(&mut self) {
        let today = Local::now().date_naive();
        let cfg = &self.store.config;
        if !cfg.all_day_notice || cfg.all_day_noticed == Some(today) || cfg.accounts.is_empty() {
            return;
        }
        let events: Vec<&Event> =
            self.day_index.get(&today).into_iter().flatten().map(|&i| &self.merged[i]).filter(|e| e.when.is_all_day()).collect();
        let titles: Vec<String> = events.iter().map(|e| widgets::display_title(e, self.lang)).collect();
        let id = match events[..] {
            [e] => e.id.clone(),
            _ => String::new(),
        };
        self.store.config.all_day_noticed = Some(today);
        self.store.save_config();
        if titles.is_empty() {
            return;
        }
        let start = model::local_midnight_utc(today);
        let title = format!("{} · {}", tr(self.lang, T::Today), crate::i18n::capitalize(&crate::i18n::long_date(self.lang, today)));
        self.notifier.show_now(
            Reminder { id, title, body: titles.join("\n"), end: start + Duration::days(1), join_url: None, due: Vec::new() },
            tr(self.lang, T::Join),
        );
    }

    fn job_for(&self, account_id: &str) -> Option<Job> {
        let cfg = &self.store.config;
        let account = cfg.accounts.iter().find(|a| a.id == account_id)?;
        Some(Job {
            account: account.clone(),
            secret: self.store.secrets.get(&account.id).cloned().unwrap_or_default(),
            google: cfg.google_creds(),
            microsoft: cfg.microsoft_creds(),
            range: self.range,
        })
    }

    fn push_jobs(&self) {
        let cfg = &self.store.config;
        let jobs = cfg.accounts.iter().filter_map(|a| self.job_for(&a.id)).collect();
        let interval = std::time::Duration::from_secs(cfg.sync_minutes.max(1) as u64 * 60);
        let _ = self.sync_tx.send(Cmd::Configure { jobs, interval });
    }

    fn sync_now(&self) {
        let _ = self.sync_tx.send(Cmd::SyncNow);
    }

    fn apply_shell_settings(&self) {
        let cfg = &self.store.config;
        shell::configure(cfg.hotkey, cfg.replace_taskbar_clock);
    }

    fn ensure_range(&mut self) {
        let need_start = model::local_midnight_utc(self.month - Duration::days(7));
        let need_end = model::local_midnight_utc(self.month + Duration::days(42 + 60));
        if need_start < self.range.start || need_end > self.range.end {
            self.range.start = self.range.start.min(need_start);
            self.range.end = self.range.end.max(need_end);
            self.push_jobs();
            self.sync_now();
        }
    }

    fn spawn_update_checker(&self) {
        if crate::update::repo().is_none() {
            return;
        }
        let (tx, auto, repaint) = (self.msg_tx.clone(), self.update_auto.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(30));
            loop {
                if auto.load(Ordering::Relaxed) {
                    let result = crate::update::check().map_err(|e| format!("{e:#}"));
                    let _ = tx.send(Msg::UpdateChecked { manual: false, result });
                    repaint.request_repaint();
                }
                std::thread::sleep(std::time::Duration::from_secs(crate::update::INTERVAL_SECS));
            }
        });
    }

    fn check_updates_now(&mut self) {
        self.update_state = UpdateState::Checking;
        let (tx, repaint) = (self.msg_tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let result = crate::update::check().map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::UpdateChecked { manual: true, result });
            repaint.request_repaint();
        });
    }

    fn pick_settings_file(&mut self, export: bool) {
        if self.file_dialog_open {
            return;
        }
        self.file_dialog_open = true;
        let (tx, repaint, hwnd) = (self.msg_tx.clone(), self.ctx.clone(), self.hwnd);
        let name = crate::backup::file_name();
        std::thread::spawn(move || {
            let picked = platform::json_file_dialog(hwnd, export, &name);
            let _ = tx.send(Msg::SettingsFile { export, path: picked.unwrap_or_default() });
            repaint.request_repaint();
        });
    }

    fn settings_file_chosen(&mut self, export: bool, path: std::path::PathBuf) {
        self.file_dialog_open = false;
        if path.as_os_str().is_empty() {
            return;
        }
        let lang = self.lang;
        if export {
            let note = match std::fs::write(&path, crate::backup::export(&self.store.config)) {
                Ok(()) => {
                    applog::info!("settings exported");
                    (trf(lang, T::SettingsExported, path.display()), false)
                }
                Err(e) => (trf(lang, T::BackupFailed, e), true),
            };
            self.backup_note = Some(note);
            return;
        }
        let imported = std::fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|b| crate::backup::import(&b, &self.store.config, &self.store.secrets));
        match imported {
            Ok(imp) => {
                applog::info!("settings imported ({} accounts left out)", imp.skipped.len());
                self.store.config = imp.config;
                self.store.save_config();
                self.apply_all_settings();
                self.backup_note = Some(if imp.skipped.is_empty() {
                    (tr(self.lang, T::SettingsImported).to_string(), false)
                } else {
                    (trf(self.lang, T::ImportSkipped, imp.skipped.join(", ")), false)
                });
            }
            Err(e) => {
                applog::warning!("settings import failed: {e:#}");
                self.backup_note = Some((trf(lang, T::BackupFailed, format!("{e:#}")), true));
            }
        }
    }

    fn apply_all_settings(&mut self) {
        let cfg = &self.store.config;
        self.lang = cfg.language.unwrap_or_else(system_lang);
        if let Some(t) = &self.tray {
            t.set_lang(self.lang);
        }
        if self.lang == Lang::Zh && !self.cjk_loaded {
            self.cjk_loaded = true;
            theme::install_fonts(&self.ctx, true);
        }
        self.update_auto.store(cfg.check_updates, Ordering::Relaxed);
        self.ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if cfg.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        model::set_extra_meeting_hosts(cfg.meeting_host_list());
        self.apply_theme();
        self.resolve_locale_prefs();
        self.apply_shell_settings();
        self.rebuild();
        self.push_jobs();
        self.sync_now();
    }

    fn flash(&mut self, text: String) {
        let now = self.ctx.input(|i| i.time);
        self.flash = Some((text, now + 3.0));
    }

    fn handle_messages(&mut self) {
        let mut changed = false;
        let mut notice = false;
        while let Ok(msg) = self.msg_rx.try_recv() {
            match msg {
                Msg::SyncStarted => {
                    self.syncing = true;
                    self.round_ok = false;
                    self.round_network_failed = false;
                }
                Msg::AccountSynced { account_id, result, secret } => {
                    if !self.store.config.accounts.iter().any(|a| a.id == account_id) {
                        continue;
                    }
                    self.update_secret(&account_id, secret);
                    let name = self.account_name(&account_id);
                    match result {
                        Ok(out) => {
                            self.round_ok = true;
                            if self.errors.remove(&account_id).is_some() {
                                applog::info!("sync {name}: working again");
                            }
                            self.apply_output(&account_id, out);
                        }
                        Err(e) => {
                            let network = sync::is_network_error(&e);
                            self.round_network_failed |= network;
                            let before = self.errors.get(&account_id);
                            if before.is_none() || (!network && before != Some(&e)) {
                                applog::warning!("sync {name}: {e}");
                            }
                            self.errors.insert(account_id, e);
                        }
                    }
                    changed = true;
                }
                Msg::SyncFinished => {
                    self.syncing = false;
                    notice = true;
                    if self.round_ok {
                        self.last_sync = Some(Local::now());
                        Store::save_cache(&Cache { events: self.events.clone(), synced_at: self.last_sync });
                    }
                    let offline = !self.round_ok && self.round_network_failed;
                    if offline != self.offline {
                        self.offline = offline;
                        if offline {
                            applog::warning!("network: offline, showing cached data");
                        } else {
                            applog::info!("network: back online");
                        }
                    }
                    if !self.first_sync_logged {
                        self.first_sync_logged = true;
                        let events: usize = self.events.values().map(Vec::len).sum();
                        applog::info!(
                            "first sync: {} account(s), {} failing, {events} events",
                            self.store.config.accounts.len(),
                            self.errors.len()
                        );
                    }
                }
                Msg::Connected { mut account, secret, output } => {
                    self.add = AddForm::default();
                    if account.label.is_empty() {
                        account.label = output.label.clone().unwrap_or_else(|| account.kind.name().to_string());
                    }
                    let id = account.id.clone();
                    applog::info!("account added: {}", account.kind.name());
                    self.store.config.accounts.push(account);
                    self.store.secrets.insert(id.clone(), secret);
                    self.store.save_secrets();
                    self.apply_output(&id, output);
                    self.store.save_config();
                    self.set_view(View::Main);
                    self.push_jobs();
                    changed = true;
                }
                Msg::UpdateChecked { manual, result } => match result {
                    Ok(release) => {
                        if let Some(r) = &release {
                            if self.update.as_ref() != Some(r) {
                                applog::info!("update available: {}", r.version);
                            }
                        }
                        self.update_state = if release.is_none() { UpdateState::UpToDate } else { UpdateState::Idle };
                        self.update = release;
                    }
                    Err(e) => {
                        if manual {
                            applog::warning!("update check failed: {e}");
                            self.update_state = UpdateState::Failed(e);
                        }
                    }
                },
                Msg::SettingsFile { export, path } => self.settings_file_chosen(export, path),
                Msg::ConnectFailed(e) => {
                    self.add.busy = false;
                    self.add.cancel = None;
                    if e != "Cancelled" {
                        applog::warning!("adding account failed: {e}");
                        self.add.error = Some(e);
                    }
                }
                Msg::EventCreated { account_id, event, result } => {
                    self.form.busy = false;
                    match &result {
                        Ok(()) => applog::info!("event created in {}", self.account_name(&account_id)),
                        Err(e) => applog::warning!("creating event in {} failed: {e}", self.account_name(&account_id)),
                    }
                    match result {
                        Ok(()) => {
                            let until = Instant::now() + std::time::Duration::from_secs(600);
                            let preview = event.preview(&account_id);
                            self.previews.push((account_id, preview, until));
                            changed = true;
                            self.selected = self.form.start_date;
                            self.set_month(self.form.start_date);
                            self.form = EventForm::default();
                            self.set_view(View::Main);
                            self.flash(tr(self.lang, T::EventCreated).to_string());
                            self.sync_now();
                        }
                        Err(e) => self.form.error = Some(e),
                    }
                }
                Msg::EventChanged { account_id, original, scope, event, result } => {
                    self.form.busy = false;
                    self.details_busy = false;
                    let series = original.recurring && scope == model::Scope::All;
                    let action = match (event.is_some(), original.recurring, series) {
                        (true, true, true) => "editing series",
                        (true, true, false) => "editing occurrence",
                        (true, false, _) => "editing",
                        (false, true, true) => "deleting series",
                        (false, true, false) => "deleting occurrence",
                        (false, false, _) => "deleting",
                    };
                    match &result {
                        Ok(()) => applog::info!("{action} event in {}: done", self.account_name(&account_id)),
                        Err(e) => applog::warning!("{action} event in {} failed: {e}", self.account_name(&account_id)),
                    }
                    match (result, event) {
                        (Ok(()), updated) => {
                            let gone = |e: &Event| {
                                if series {
                                    (e.source.is_some() && e.source == original.source)
                                        || (original.series_id.is_some() && e.series_id == original.series_id)
                                } else if original.recurring {
                                    e.id == original.id
                                } else {
                                    e.id == original.id || (e.source.is_some() && e.source == original.source)
                                }
                            };
                            if let Some(evs) = self.events.get_mut(&account_id) {
                                evs.retain(|e| !gone(e));
                            }
                            self.previews.retain(|(_, e, _)| !gone(e));
                            match updated {
                                Some(_) if series => {
                                    self.form = EventForm::default();
                                    self.set_view(View::Main);
                                    self.flash(tr(self.lang, T::EventUpdated).to_string());
                                }
                                Some(ev) => {
                                    let mut preview = ev.preview(&account_id);
                                    preview.source = original.source.clone();
                                    if original.recurring {
                                        preview.recurring = true;
                                        preview.recurrence_id = original.recurrence_id.clone();
                                        preview.rrule = original.rrule.clone();
                                        preview.series_id = original.series_id.clone();
                                    }
                                    let caldav = self.store.config.accounts.iter().any(|a| {
                                        a.id == account_id && matches!(a.kind, crate::config::ProviderKind::CalDav | crate::config::ProviderKind::ICloud)
                                    });
                                    if let Some(t) = self.form.edit.as_ref() {
                                        preview.id = match t.event_id.rsplit_once('@') {
                                            Some((uid, _)) if caldav => format!("{uid}@{}", ev.when.sort_instant().timestamp()),
                                            _ => t.event_id.clone(),
                                        };
                                    }
                                    let id = preview.id.clone();
                                    let until = Instant::now() + std::time::Duration::from_secs(600);
                                    self.previews.push((account_id, preview, until));
                                    self.form = EventForm::default();
                                    self.set_view(View::Event(id));
                                    self.flash(tr(self.lang, T::EventUpdated).to_string());
                                }
                                None => {
                                    self.set_view(View::Main);
                                    self.flash(tr(self.lang, T::EventDeleted).to_string());
                                }
                            }
                            changed = true;
                            self.sync_now();
                        }
                        (Err(e), Some(_)) => self.form.error = Some(e),
                        (Err(e), None) => self.details_error = Some(e),
                    }
                }
            }
        }
        if changed {
            self.rebuild();
        }
        if notice {
            self.notice_all_day();
        }
    }

    fn update_secret(&mut self, account_id: &str, secret: Secret) {
        if self.store.secrets.get(account_id) != Some(&secret) {
            self.store.secrets.insert(account_id.to_string(), secret);
            self.store.save_secrets();
        }
    }

    fn apply_output(&mut self, account_id: &str, out: SyncOutput) {
        let Some(acc) = self.store.config.accounts.iter_mut().find(|a| a.id == account_id) else { return };
        let calendars: Vec<CalendarInfo> = out
            .calendars
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let prev = acc.calendars.iter().find(|c| c.id == d.id);
                CalendarInfo {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    color: d
                        .color
                        .clone()
                        .or_else(|| prev.map(|p| p.color.clone()))
                        .unwrap_or_else(|| CALENDAR_COLORS[i % CALENDAR_COLORS.len()].to_string()),
                    enabled: prev.map(|p| p.enabled).unwrap_or(d.default_enabled),
                    writable: d.writable,
                    custom_color: prev.and_then(|p| p.custom_color.clone()),
                }
            })
            .collect();
        let mut dirty = false;
        if acc.label.is_empty() {
            if let Some(l) = out.label {
                acc.label = l;
                dirty = true;
            }
        }
        if acc.calendars != calendars {
            acc.calendars = calendars;
            dirty = true;
        }
        self.previews.retain(|(acc, p, _)| {
            acc != account_id
                || !out.events.iter().any(|e| e.calendar_id == p.calendar_id && e.title == p.title && e.when == p.when)
        });
        self.events.insert(account_id.to_string(), out.events);
        if dirty {
            self.store.save_config();
        }
    }

    fn account_name(&self, id: &str) -> String {
        match self.store.config.accounts.iter().find(|a| a.id == id) {
            Some(a) => format!("{} '{}'", a.kind.name(), a.label),
            None => format!("account {id}"),
        }
    }

    fn remove_account(&mut self, id: &str) {
        applog::info!("account removed: {}", self.account_name(id));
        self.store.config.accounts.retain(|a| a.id != id);
        self.store.secrets.remove(id);
        self.events.remove(id);
        self.errors.remove(id);
        self.store.save_config();
        self.store.save_secrets();
        Store::save_cache(&Cache { events: self.events.clone(), synced_at: self.last_sync });
        self.push_jobs();
        self.rebuild();
    }

    fn go_today(&mut self) {
        self.today = Local::now().date_naive();
        self.selected = self.today;
        self.set_month(self.today);
    }

    fn hide(&mut self) {
        self.recording_hotkey = false;
        platform::hide_window(self.hwnd);
    }

    fn close(&mut self, ctx: &egui::Context) {
        if self.store.config.close_to_tray {
            self.hide();
        } else {
            self.quitting.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn reset_position(&mut self, ctx: &egui::Context) {
        let (x, y, w, h) = platform::default_window_rect(DEFAULT_SIZE[0], DEFAULT_SIZE[1]);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        self.store.config.window = Some(WindowGeom { x, y, w, h });
        self.store.save_config();
    }

    fn open_event(&mut self, id: &str) {
        if let Some(e) = self.merged.iter().find(|e| e.id == id) {
            let day = e.when.local_days().0;
            self.selected = day;
            self.set_month(day);
            self.set_view(View::Event(id.to_string()));
        }
    }

    fn track_geometry(&mut self, ctx: &egui::Context) {
        let (outer, inner) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
        let (Some(o), Some(inn)) = (outer, inner) else { return };
        if o.min.x < -10_000.0 || inn.width() < 50.0 {
            return;
        }
        let g = WindowGeom { x: o.min.x, y: o.min.y, w: inn.width(), h: inn.height() };
        if self.store.config.window == Some(g) {
            self.geom_pending = None;
            return;
        }
        match self.geom_pending {
            Some((pending, since)) if pending == g => {
                if since.elapsed().as_millis() > 700 {
                    self.store.config.window = Some(g);
                    self.store.save_config();
                    self.geom_pending = None;
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(800));
                }
            }
            _ => {
                self.geom_pending = Some((g, Instant::now()));
                ctx.request_repaint_after(std::time::Duration::from_millis(800));
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.recording_hotkey {
            return;
        }
        let (esc, refresh, left, right, home, new) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F5) || (i.modifiers.command && i.key_pressed(egui::Key::R)),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.alt && i.key_pressed(egui::Key::Home),
                i.modifiers.command && i.key_pressed(egui::Key::N),
            )
        });
        if refresh {
            self.sync_now();
        }
        if esc && !self.add.busy && !self.form.busy {
            match self.view {
                View::Main => self.hide(),
                View::AddAccount if self.add.kind.is_some() => self.add = AddForm::default(),
                View::AddAccount => self.set_view(View::Settings),
                _ => self.set_view(View::Main),
            }
        }
        if self.view == View::Main {
            if left {
                self.step_period(-1);
            }
            if right {
                self.step_period(1);
            }
            if home {
                self.go_today();
            }
            if new {
                self.start_new_event(self.selected);
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_in_tray {
            if ctx.cumulative_pass_nr() >= 1 && platform::is_window_visible(self.hwnd) {
                self.start_in_tray = false;
                platform::hide_window(self.hwnd);
                platform::set_cloaked(self.hwnd, false);
            } else {
                ctx.request_repaint();
            }
        }
        self.handle_messages();
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCmd::Refresh => self.sync_now(),
                TrayCmd::Settings => self.set_view(View::Settings),
            }
        }
        while let Ok(id) = self.open_rx.try_recv() {
            self.open_event(&id);
        }

        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting.load(Ordering::SeqCst)
            && self.store.config.close_to_tray
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide();
        }

        let now = Local::now();
        if now.date_naive() != self.today {
            let was_today = self.selected == self.today;
            self.today = now.date_naive();
            if was_today {
                self.go_today();
            }
            self.push_reminders();
            self.notice_all_day();
        }

        if !self.start_in_tray && !platform::is_window_visible(self.hwnd) {
            return;
        }

        if self.store.config.theme == ThemePref::System && self.last_theme_check.elapsed().as_secs() >= 5 {
            self.last_theme_check = Instant::now();
            let fresh = Palette::new(resolve_dark(ThemePref::System), custom_accent(&self.store.config.accent));
            if fresh != self.pal {
                self.apply_theme();
            }
        }

        self.handle_keys(ctx);
        self.track_geometry(ctx);

        let frame = egui::Frame::new().fill(self.pal.bg).inner_margin(egui::Margin::symmetric(14, 6));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let t = widgets::ease_out(((ui.input(|i| i.time) - self.view_since) / 0.18) as f32);
            if t < 1.0 {
                ui.multiply_opacity(t);
                ui.add_space((1.0 - t) * 8.0);
                ui.ctx().request_repaint();
            }
            match self.view.clone() {
                View::Main => self.main_view(ui, ctx),
                View::Settings => self.settings_view(ui, ctx),
                View::AddAccount => self.add_view(ui, ctx),
                View::NewEvent => self.event_form_view(ui, ctx),
                View::Event(id) => self.details_view(ui, ctx, &id),
            }
        });
        self.resize_grip(ctx);

        let wait = if self.store.config.clock == crate::config::ClockMode::Seconds {
            1000 - (now.timestamp_subsec_millis() as u64).min(999)
        } else {
            (60 - now.second() as u64) * 1000
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(wait.max(50)));
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        let (ctrl, alt, shift) = platform::modifier_state();
        let fix = |m: &mut egui::Modifiers| {
            m.ctrl &= ctrl;
            m.command &= ctrl;
            m.alt &= alt;
            m.shift &= shift;
        };
        fix(&mut raw.modifiers);
        for e in &mut raw.events {
            if let egui::Event::PointerButton { modifiers, .. } = e {
                fix(modifiers);
            }
        }
    }

    fn on_exit(&mut self) {
        self.store.save_config();
    }
}

fn system_lang() -> Lang {
    Lang::from_locale(&platform::user_locale())
}

fn resolve_dark(pref: ThemePref) -> bool {
    match pref {
        ThemePref::System => !platform::system_prefers_light(),
        ThemePref::Dark => true,
        ThemePref::Light => false,
    }
}

fn custom_accent(accent: &Option<String>) -> Option<Color32> {
    accent.as_deref().and_then(theme::parse_hex)
}
