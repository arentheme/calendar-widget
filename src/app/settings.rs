use super::widgets::{self, account_badge, hint, paint_glyph, section, text_field};
use super::{resolve_dark, system_lang, App, UpdateState, View};
use crate::config::{ClockMode, Hotkey, ThemePref, TimeFormat, WeekStart};
use crate::i18n::{self, capitalize, tr, trf, Lang, T};
use crate::notify::Reminder;
use crate::theme::{self, glyph, ACCENT_PRESETS, CALENDAR_COLORS};
use crate::{model, platform, shell};
use chrono::{Duration, Utc, Weekday};
use eframe::egui::{self, vec2, Color32, CornerRadius, CursorIcon, Id, RichText, Sense, Ui};

const REMIND_CHOICES: [Option<u32>; 6] = [None, Some(0), Some(5), Some(10), Some(15), Some(30)];

impl App {
    pub(super) fn settings_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let (pal, lang) = (self.pal, self.lang);
        if self.sub_header(ui, ctx, tr(lang, T::Settings)) {
            self.recording_hotkey = false;
            self.set_view(View::Main);
            return;
        }

        let mut dirty = false;
        let mut resync = false;
        let mut lang_changed = false;
        let mut theme_changed = false;
        let mut locale_changed = false;
        let mut jobs_changed = false;
        let mut shell_changed = false;
        let mut reminders_changed = false;
        let mut hosts_changed = false;
        let mut reset_pos = false;
        let mut test_toast = false;
        let mut remove: Option<String> = None;
        let mut confirm_remove = self.confirm_remove.clone();
        let (mut export, mut import, mut check_now) = (false, false, false);
        let backup_note = self.backup_note.clone();
        let (update, update_state) = (self.update.clone(), self.update_state.clone());
        let dialog_open = self.file_dialog_open;
        let mut add = false;
        let mut autostart = self.autostart;
        let mut autostart_changed = false;
        let mut recording = self.recording_hotkey;
        let errors = &self.errors;
        let cfg = &mut self.store.config;

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());

            section(ui, tr(lang, T::Accounts), &pal);
            for acc in cfg.accounts.iter_mut() {
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(theme::line(pal.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            account_badge(ui, acc, 28.0, &pal);
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&acc.label).font(theme::semibold(14.0)).color(pal.text))
                                        .truncate(),
                                );
                                ui.label(RichText::new(acc.kind.name()).font(theme::font(12.0)).color(pal.dim));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let b = ui
                                    .add(egui::Button::new(RichText::new(glyph::DELETE).font(theme::icon(13.0))).frame(false))
                                    .on_hover_text(tr(lang, T::Remove));
                                if b.clicked() {
                                    confirm_remove = match confirm_remove.as_deref() {
                                        Some(id) if id == acc.id => None,
                                        _ => Some(acc.id.clone()),
                                    };
                                }
                            });
                        });
                        if confirm_remove.as_deref() == Some(acc.id.as_str()) {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(trf(lang, T::RemoveAccountAsk, &acc.label)).font(theme::font(12.5)).color(pal.text),
                                )
                                .wrap(),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let yes = egui::Button::new(RichText::new(tr(lang, T::Remove)).color(Color32::WHITE))
                                    .fill(Color32::from_rgb(196, 43, 28));
                                if ui.add(yes).clicked() {
                                    remove = Some(acc.id.clone());
                                    confirm_remove = None;
                                }
                                if ui.button(tr(lang, T::Cancel)).clicked() {
                                    confirm_remove = None;
                                }
                            });
                        }
                        if let Some(err) = errors.get(&acc.id) {
                            ui.label(RichText::new(err).font(theme::font(12.0)).color(pal.error));
                        }
                        if !acc.calendars.is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(tr(lang, T::Calendars)).font(theme::font(12.0)).color(pal.dim));
                            for (i, cal) in acc.calendars.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    let fallback = theme::parse_hex(CALENDAR_COLORS[i % CALENDAR_COLORS.len()]).unwrap_or(Color32::GRAY);
                                    let provider = theme::parse_hex(&cal.color).unwrap_or(fallback);
                                    let shown = theme::parse_hex(cal.shown_color()).unwrap_or(provider);
                                    let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                                    let resp = resp.on_hover_text(tr(lang, T::CalendarColor)).on_hover_cursor(CursorIcon::PointingHand);
                                    let grow = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                                    ui.painter().circle_filled(r.center(), 5.0 + 1.5 * grow, shown);
                                    let popup = Id::new(("cal-color", &acc.id, &cal.id));
                                    if resp.clicked() {
                                        ui.memory_mut(|m| m.toggle_popup(popup));
                                    }
                                    egui::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                                        ui.set_min_width(190.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                            let key = format!("{}/{}", acc.id, cal.id);
                                            if swatch(ui, &format!("{key}/p"), provider, cal.custom_color.is_none(), true, tr(lang, T::ProviderColor), &pal) {
                                                cal.custom_color = None;
                                                dirty = true;
                                            }
                                            for hex in ACCENT_PRESETS {
                                                let c = theme::parse_hex(hex).unwrap_or(Color32::GRAY);
                                                let on = cal.custom_color.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(hex));
                                                if swatch(ui, &format!("{key}/{hex}"), c, on, false, hex, &pal) {
                                                    cal.custom_color = Some(hex.to_string());
                                                    dirty = true;
                                                }
                                            }
                                        });
                                    });
                                    if ui.checkbox(&mut cal.enabled, &cal.name).changed() {
                                        dirty = true;
                                        resync = true;
                                    }
                                });
                            }
                        }
                    });
                ui.add_space(6.0);
            }
            if ui.button(widgets::glyph_text(glyph::ADD, tr(lang, T::AddAccount))).clicked() {
                add = true;
            }

            section(ui, tr(lang, T::General), &pal);
            let label_w = (ui.available_width() - 12.0 - 150.0 - 8.0).clamp(80.0, 220.0);
            egui::Grid::new("general").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                grid_label(ui, tr(lang, T::Language), label_w);
                let current = cfg.language.map(|l| l.native_name()).unwrap_or(tr(lang, T::SystemDefault));
                egui::ComboBox::from_id_salt("lang").selected_text(current).width(150.0).truncate().show_ui(ui, |ui| {
                    lang_changed |= ui.selectable_value(&mut cfg.language, None, tr(lang, T::SystemDefault)).changed();
                    for l in Lang::ALL {
                        lang_changed |= ui.selectable_value(&mut cfg.language, Some(l), l.native_name()).changed();
                    }
                });
                ui.end_row();

                grid_label(ui, tr(lang, T::WeekStart), label_w);
                let ws_name = |w: WeekStart| match w {
                    WeekStart::System => tr(lang, T::SystemDefault).to_string(),
                    WeekStart::Monday => capitalize(i18n::weekday_long(lang, Weekday::Mon)),
                    WeekStart::Saturday => capitalize(i18n::weekday_long(lang, Weekday::Sat)),
                    WeekStart::Sunday => capitalize(i18n::weekday_long(lang, Weekday::Sun)),
                };
                egui::ComboBox::from_id_salt("week").selected_text(ws_name(cfg.week_start)).width(150.0).truncate().show_ui(ui, |ui| {
                    for w in [WeekStart::System, WeekStart::Monday, WeekStart::Saturday, WeekStart::Sunday] {
                        locale_changed |= ui.selectable_value(&mut cfg.week_start, w, ws_name(w)).changed();
                    }
                });
                ui.end_row();

                grid_label(ui, tr(lang, T::TimeFormat), label_w);
                let tf_name = |t: TimeFormat| match t {
                    TimeFormat::System => tr(lang, T::SystemDefault),
                    TimeFormat::H24 => tr(lang, T::H24),
                    TimeFormat::H12 => tr(lang, T::H12),
                };
                egui::ComboBox::from_id_salt("time").selected_text(tf_name(cfg.time_format)).width(150.0).truncate().show_ui(ui, |ui| {
                    for t in [TimeFormat::System, TimeFormat::H24, TimeFormat::H12] {
                        locale_changed |= ui.selectable_value(&mut cfg.time_format, t, tf_name(t)).changed();
                    }
                });
                ui.end_row();

                grid_label(ui, tr(lang, T::DaysToShow), label_w);
                dirty |= ui.add(egui::Slider::new(&mut cfg.agenda_days, 1..=60)).changed();
                ui.end_row();

                grid_label(ui, tr(lang, T::SyncEvery), label_w);
                jobs_changed |= ui
                    .add(egui::Slider::new(&mut cfg.sync_minutes, 5..=120).suffix(tr(lang, T::Minutes)))
                    .changed();
                ui.end_row();
            });

            section(ui, tr(lang, T::Appearance), &pal);
            egui::Grid::new("appearance").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                grid_label(ui, tr(lang, T::Theme), label_w);
                let theme_name = |t: ThemePref| match t {
                    ThemePref::System => tr(lang, T::SystemDefault),
                    ThemePref::Dark => tr(lang, T::Dark),
                    ThemePref::Light => tr(lang, T::Light),
                };
                egui::ComboBox::from_id_salt("theme").selected_text(theme_name(cfg.theme)).width(150.0).truncate().show_ui(ui, |ui| {
                    for t in [ThemePref::System, ThemePref::Dark, ThemePref::Light] {
                        theme_changed |= ui.selectable_value(&mut cfg.theme, t, theme_name(t)).changed();
                    }
                });
                ui.end_row();

                grid_label(ui, tr(lang, T::Clock), label_w);
                let clock_name = |c: ClockMode| match c {
                    ClockMode::Off => tr(lang, T::Off),
                    ClockMode::Minutes => tr(lang, T::ClockMinutes),
                    ClockMode::Seconds => tr(lang, T::ClockSeconds),
                };
                egui::ComboBox::from_id_salt("clock").selected_text(clock_name(cfg.clock)).width(150.0).truncate().show_ui(ui, |ui| {
                    for c in [ClockMode::Off, ClockMode::Minutes, ClockMode::Seconds] {
                        dirty |= ui.selectable_value(&mut cfg.clock, c, clock_name(c)).changed();
                    }
                });
                ui.end_row();
            });
            ui.add_space(4.0);
            dirty |= ui.checkbox(&mut cfg.week_numbers, tr(lang, T::WeekNumbers)).changed();
            ui.add_space(6.0);
            ui.label(tr(lang, T::AccentColor));
            ui.add_space(2.0);
            let system_accent = platform::accent_color(resolve_dark(cfg.theme))
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .unwrap_or(pal.accent);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if swatch(ui, "sys", system_accent, cfg.accent.is_none(), true, tr(lang, T::SystemDefault), &pal) {
                    cfg.accent = None;
                    theme_changed = true;
                }
                for hex in ACCENT_PRESETS {
                    let c = theme::parse_hex(hex).unwrap_or(Color32::GRAY);
                    let on = cfg.accent.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(hex));
                    if swatch(ui, hex, c, on, false, hex, &pal) {
                        cfg.accent = Some(hex.to_string());
                        theme_changed = true;
                    }
                }
            });

            section(ui, tr(lang, T::Behavior), &pal);
            if ui.checkbox(&mut cfg.always_on_top, tr(lang, T::Pin)).changed() {
                dirty = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if cfg.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            dirty |= ui.checkbox(&mut cfg.close_to_tray, tr(lang, T::CloseToTray)).changed();
            autostart_changed |= ui.checkbox(&mut autostart, tr(lang, T::StartWithWindows)).changed();
            ui.add_enabled_ui(autostart, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    if ui.checkbox(&mut cfg.start_hidden, tr(lang, T::StartHidden)).changed() {
                        dirty = true;
                        autostart_changed = true;
                    }
                });
            });
            dirty |= ui.checkbox(&mut cfg.show_in_taskbar, tr(lang, T::ShowInTaskbar)).changed();

            ui.add_space(6.0);
            ui.label(tr(lang, T::Hotkey));
            let rec_win = Id::new("hotkey-rec-win");
            if recording {
                let mut win = ui.data(|d| d.get_temp::<bool>(rec_win)).unwrap_or(false);
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(theme::line(pal.accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(tr(lang, T::PressKeys)).color(pal.accent));
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut win, "Win +");
                            if ui.button(tr(lang, T::Cancel)).clicked() {
                                recording = false;
                            }
                        });
                    });
                ui.data_mut(|d| d.insert_temp(rec_win, win));
                match capture_hotkey(ctx, win) {
                    Capture::Key(hk) => {
                        cfg.hotkey = Some(hk);
                        recording = false;
                        shell_changed = true;
                    }
                    Capture::Clear => {
                        cfg.hotkey = None;
                        recording = false;
                        shell_changed = true;
                    }
                    Capture::Cancel => recording = false,
                    Capture::Nothing => {}
                }
            } else {
                ui.horizontal(|ui| {
                    let label = cfg.hotkey.map(|h| h.label()).unwrap_or_else(|| tr(lang, T::NoneValue).to_string());
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(theme::line(pal.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(label).font(theme::semibold(13.0)).color(pal.text));
                        });
                    if ui.button(tr(lang, T::Change)).clicked() {
                        recording = true;
                        let win = cfg.hotkey.map(|h| h.win).unwrap_or(true);
                        ui.data_mut(|d| d.insert_temp(rec_win, win));
                    }
                    if cfg.hotkey.is_some() && ui.button(widgets::glyph_text(glyph::DELETE, "")).on_hover_text(tr(lang, T::Remove)).clicked() {
                        cfg.hotkey = None;
                        shell_changed = true;
                    }
                });
                if cfg.hotkey.is_some() && shell::hotkey_failed() {
                    ui.label(RichText::new(tr(lang, T::HotkeyInUse)).font(theme::font(12.0)).color(pal.error));
                }
            }

            ui.add_space(6.0);
            let supported = shell::taskbar_clock_supported();
            ui.add_enabled_ui(supported || cfg.replace_taskbar_clock, |ui| {
                shell_changed |= ui.checkbox(&mut cfg.replace_taskbar_clock, tr(lang, T::ReplaceClock)).changed();
            });
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                let text = if supported { tr(lang, T::ReplaceClockHint) } else { tr(lang, T::ReplaceClockUnsupported) };
                ui.add(egui::Label::new(RichText::new(text).font(theme::font(12.0)).color(pal.dim)).wrap());
            });

            ui.add_space(6.0);
            reset_pos = ui.button(tr(lang, T::ResetPosition)).clicked();

            section(ui, tr(lang, T::Notifications), &pal);
            let remind_name = |m: Option<u32>| match m {
                None => tr(lang, T::Off).to_string(),
                Some(0) => tr(lang, T::AtStart).to_string(),
                Some(n) => trf(lang, T::MinBefore, n),
            };
            ui.horizontal(|ui| {
                ui.label(tr(lang, T::Remind));
                egui::ComboBox::from_id_salt("remind")
                    .selected_text(remind_name(cfg.notify_minutes))
                    .width(150.0).truncate()
                    .show_ui(ui, |ui| {
                        for m in REMIND_CHOICES {
                            reminders_changed |= ui.selectable_value(&mut cfg.notify_minutes, m, remind_name(m)).changed();
                        }
                    });
            });
            reminders_changed |= ui.checkbox(&mut cfg.calendar_alarms, tr(lang, T::CalendarAlarms)).changed();
            reminders_changed |= ui.checkbox(&mut cfg.all_day_notice, tr(lang, T::AllDayNotice)).changed();
            ui.add_space(4.0);
            test_toast = ui.button(tr(lang, T::TestNotification)).clicked();

            section(ui, tr(lang, T::Meetings), &pal);
            ui.label(RichText::new(tr(lang, T::JitsiServers)).font(theme::font(12.5)));
            let r = ui.add(
                egui::TextEdit::singleline(&mut cfg.jitsi_servers)
                    .hint_text("meet.jit.si")
                    .desired_width(f32::INFINITY),
            );
            if r.lost_focus() {
                hosts_changed = true;
            }
            hint(ui, tr(lang, T::JitsiServersHint), &pal);
            ui.add_space(6.0);
            ui.label(RichText::new(tr(lang, T::MeetingHosts)).font(theme::font(12.5)));
            let r = ui.add(
                egui::TextEdit::singleline(&mut cfg.meeting_hosts)
                    .hint_text("bbb.example.com, talk.example.org")
                    .desired_width(f32::INFINITY),
            );
            if r.lost_focus() {
                hosts_changed = true;
            }
            hint(ui, tr(lang, T::MeetingHostsHint), &pal);

            ui.add_space(10.0);
            egui::CollapsingHeader::new(RichText::new(tr(lang, T::DevCreds)).font(theme::semibold(13.0)))
                .default_open(false)
                .show(ui, |ui| {
                    hint(ui, tr(lang, T::DevCredsHint), &pal);
                    if ui
                        .link(widgets::glyph_text(glyph::OPEN, crate::guide::FILE_NAME))
                        .on_hover_text(tr(lang, T::DevGuide))
                        .clicked()
                    {
                        crate::guide::open();
                    }
                    ui.add_space(4.0);
                    jobs_changed |=
                        text_field(ui, &format!("Google · {}", tr(lang, T::ClientId)), &mut cfg.google_client_id, false);
                    jobs_changed |= text_field(
                        ui,
                        &format!("Google · {}", tr(lang, T::ClientSecret)),
                        &mut cfg.google_client_secret,
                        true,
                    );
                    jobs_changed |=
                        text_field(ui, &format!("Microsoft · {}", tr(lang, T::ClientId)), &mut cfg.microsoft_client_id, false);
                });

            section(ui, tr(lang, T::Backup), &pal);
            ui.add_enabled_ui(!dialog_open, |ui| {
                ui.horizontal_wrapped(|ui| {
                    export = ui.button(tr(lang, T::ExportSettings)).clicked();
                    import = ui.button(tr(lang, T::ImportSettings)).clicked();
                });
            });
            hint(ui, tr(lang, T::BackupHint), &pal);
            if let Some((text, is_error)) = &backup_note {
                let color = if *is_error { pal.error } else { pal.accent };
                ui.add(egui::Label::new(RichText::new(text).font(theme::font(12.0)).color(color)).wrap());
            }

            section(ui, tr(lang, T::About), &pal);
            ui.label(
                RichText::new(format!("Calendar Widget {}", crate::update::CURRENT))
                    .font(theme::semibold(13.0))
                    .color(pal.text),
            );
            hint(ui, tr(lang, T::AboutText), &pal);
            if crate::update::repo().is_some() {
                ui.add_space(6.0);
                if ui.checkbox(&mut cfg.check_updates, tr(lang, T::CheckUpdatesAuto)).changed() {
                    dirty = true;
                }
                ui.horizontal_wrapped(|ui| {
                    let checking = update_state == UpdateState::Checking;
                    if ui.add_enabled(!checking, egui::Button::new(tr(lang, T::CheckNow))).clicked() {
                        check_now = true;
                    }
                    match (&update, &update_state) {
                        (_, UpdateState::Checking) => {
                            ui.add(egui::Spinner::new().size(14.0));
                            ui.label(RichText::new(tr(lang, T::Checking)).font(theme::font(12.0)).color(pal.dim));
                        }
                        (Some(rel), _) => {
                            ui.label(RichText::new(trf(lang, T::UpdateAvailable, &rel.version)).font(theme::semibold(12.5)).color(pal.accent));
                        }
                        (None, UpdateState::UpToDate) => {
                            ui.label(RichText::new(tr(lang, T::UpToDate)).font(theme::font(12.0)).color(pal.dim));
                        }
                        _ => {}
                    }
                });
                if let Some(rel) = &update {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(url) = &rel.download {
                            if widgets::primary_button(ui, tr(lang, T::Download), &pal, 0.0).clicked() {
                                platform::open_url(url);
                            }
                        }
                        if ui.link(tr(lang, T::ReleaseNotes)).clicked() {
                            platform::open_url(&rel.page);
                        }
                    });
                }
                if let UpdateState::Failed(e) = &update_state {
                    ui.add(egui::Label::new(RichText::new(trf(lang, T::UpdateCheckFailed, e)).font(theme::font(12.0)).color(pal.error)).wrap());
                }
            }
            ui.add_space(6.0);
            if ui.button(tr(lang, T::OpenAppFolder)).on_hover_text(crate::config::dir().display().to_string()).clicked() {
                let dir = crate::config::dir();
                let _ = std::fs::create_dir_all(&dir);
                platform::open_url(&dir.display().to_string());
            }
            ui.add_space(12.0);
        });

        self.recording_hotkey = recording;
        self.confirm_remove = confirm_remove;
        self.update_auto.store(self.store.config.check_updates, std::sync::atomic::Ordering::Relaxed);
        if export || import {
            self.backup_note = None;
            self.pick_settings_file(export);
        }
        if check_now {
            self.check_updates_now();
        }
        if autostart_changed {
            self.autostart = autostart;
            platform::set_autostart(autostart, self.store.config.start_hidden);
        }
        if let Some(id) = remove {
            self.remove_account(&id);
        }
        if add {
            self.add = super::AddForm::default();
            self.set_view(View::AddAccount);
        }
        if lang_changed {
            self.lang = self.store.config.language.unwrap_or_else(system_lang);
            if let Some(t) = &self.tray {
                t.set_lang(self.lang);
            }
            if self.lang == Lang::Zh && !self.cjk_loaded {
                self.cjk_loaded = true;
                theme::install_fonts(&self.ctx, true);
            }
            reminders_changed = true;
        }
        if theme_changed {
            self.apply_theme();
        }
        if locale_changed {
            self.resolve_locale_prefs();
            reminders_changed = true;
        }
        if shell_changed {
            self.apply_shell_settings();
        }
        if hosts_changed {
            model::set_extra_meeting_hosts(self.store.config.meeting_host_list());
            resync = true;
        }
        if reset_pos {
            self.reset_position(ctx);
        }
        if lang_changed
            || theme_changed
            || locale_changed
            || jobs_changed
            || dirty
            || shell_changed
            || reminders_changed
            || hosts_changed
        {
            self.store.save_config();
        }
        if dirty {
            self.rebuild();
        } else if reminders_changed {
            self.push_reminders();
        }
        if jobs_changed || resync {
            self.push_jobs();
        }
        if resync {
            self.sync_now();
        }
        if test_toast {
            let now = Utc::now();
            self.notifier.show_now(
                Reminder {
                    id: String::new(),
                    title: "Calendar Widget".into(),
                    body: tr(lang, T::TestNotificationBody).into(),
                    end: now + Duration::minutes(30),
                    join_url: None,
                    due: Vec::new(),
                },
                tr(lang, T::Join),
            );
        }
    }
}

fn swatch(ui: &mut Ui, id: &str, color: Color32, selected: bool, system: bool, tip: &str, pal: &theme::Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let resp = resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(Id::new(("swatch", id)), resp.hovered() || selected, 0.12);
    let c = rect.center();
    let r = 9.0 + 2.0 * t;
    ui.painter().circle_filled(c, r, color);
    if system {
        paint_glyph(ui, c, "A", 11.0, Color32::WHITE, 0.0);
    }
    if selected {
        ui.painter().circle_stroke(c, r + 2.5, theme::line(pal.text));
        if !system {
            paint_glyph(ui, c, glyph::CHECK, 10.0, Color32::WHITE, 0.0);
        }
    }
    resp.clicked()
}

enum Capture {
    Nothing,
    Key(Hotkey),
    Clear,
    Cancel,
}

fn capture_hotkey(ctx: &egui::Context, win: bool) -> Capture {
    ctx.input(|i| {
        for e in &i.events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                match key {
                    egui::Key::Escape => return Capture::Cancel,
                    egui::Key::Backspace => return Capture::Clear,
                    _ => {}
                }
                let Some(vk) = egui_key_to_vk(*key) else { continue };
                let hk = Hotkey { ctrl: modifiers.ctrl, alt: modifiers.alt, shift: modifiers.shift, win, vk };
                let is_fkey = (0x70..=0x87).contains(&vk);
                if hk.ctrl || hk.alt || hk.win || is_fkey {
                    return Capture::Key(hk);
                }
            }
        }
        Capture::Nothing
    })
}

fn egui_key_to_vk(key: egui::Key) -> Option<u32> {
    use egui::Key;
    let vk = match key {
        Key::Space => 0x20,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::ArrowLeft => 0x25,
        Key::ArrowUp => 0x26,
        Key::ArrowRight => 0x27,
        Key::ArrowDown => 0x28,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::Enter => 0x0D,
        Key::Tab => 0x09,
        _ => {
            let name = key.name();
            let mut chars = name.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_uppercase() || c.is_ascii_digit() => c as u32,
                (Some('F'), Some(_)) => match name[1..].parse::<u32>() {
                    Ok(n @ 1..=24) => 0x6F + n,
                    _ => return None,
                },
                _ => return None,
            }
        }
    };
    Some(vk)
}
fn grid_label(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.scope(|ui| {
        ui.set_max_width(width);
        ui.add(egui::Label::new(text).wrap());
    });
}
