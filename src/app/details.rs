use super::widgets::{self, paint_glyph, primary_button, strip_html};
use super::{App, View};
use crate::i18n::{tr, T};
use crate::model::{self, Scope};
use crate::platform;
use crate::providers;
use crate::sync;
use crate::theme::{self, glyph};
use eframe::egui::{self, vec2, RichText, Sense, Ui};

impl App {
    pub(super) fn details_view(&mut self, ui: &mut Ui, ctx: &egui::Context, id: &str) {
        let (pal, lang, h24) = (self.pal, self.lang, self.h24);
        let Some(idx) = self.merged.iter().position(|e| e.id == id) else {
            self.set_view(View::Main);
            return;
        };
        let title = widgets::display_title(&self.merged[idx], lang);
        if self.sub_header(ui, ctx, "") {
            self.set_view(View::Main);
            return;
        }
        let ev = self.merged[idx].clone();
        let meta = self.meta[idx];
        let mut open: Option<String> = None;
        let mut copy: Option<String> = None;
        let mut start_edit = false;
        let mut delete = false;
        let mut edit_scope: Option<Scope> = None;
        let mut delete_scope: Option<Scope> = None;
        let mut cancel_prompt = false;
        let kind = self.store.config.accounts.iter().find(|a| a.id == ev.account_id).map(|a| a.kind);
        let editable_account = kind.is_some_and(providers::can_edit);
        let can_one = ev.recurring && kind.is_some_and(|k| providers::can_edit_occurrence(k, &ev));
        let can_all = ev.recurring && kind.is_some_and(|k| providers::can_edit_series(k, &ev));
        let editable = editable_account && ev.source.is_some() && (!ev.recurring || can_one || can_all);
        let prompt = self.series_prompt;
        let (busy, confirm) = (self.details_busy, self.confirm_delete);
        let error = self.details_error.clone();
        let now = ctx.input(|i| i.time);
        let copied_text = tr(lang, T::LinkCopied);
        let just_copied = self.flash.as_ref().is_some_and(|(t, until)| t == copied_text && *until > now);
        if just_copied {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 26.0), Sense::hover());
                ui.painter().rect_filled(r, egui::CornerRadius::same(2), meta.color);
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(&title).font(theme::semibold(19.0)).color(pal.text)).wrap());
            });
            ui.add_space(10.0);

            let row = |ui: &mut Ui, icon: &str, add: &mut dyn FnMut(&mut Ui)| {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 18.0), Sense::hover());
                    paint_glyph(ui, r.center(), icon, 13.0, pal.dim, 0.0);
                    ui.vertical(|ui| add(ui));
                });
                ui.add_space(6.0);
            };

            row(ui, glyph::CLOCK, &mut |ui| {
                ui.label(RichText::new(widgets::time_range(&ev, lang, h24)).color(pal.text));
            });
            if let Some(cal) = self.calendars.get(meta.calendar) {
                row(ui, glyph::CALENDAR, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(meta.color));
                        ui.label(RichText::new(&cal.name).color(pal.text));
                    });
                    ui.label(RichText::new(&cal.account).font(theme::font(12.0)).color(pal.dim));
                });
            }
            if !ev.alarms.is_empty() {
                let all_day = ev.when.is_all_day();
                let text = ev
                    .alarms
                    .iter()
                    .map(|m| super::event_form::alarm_label(model::Alarm::Before(*m), all_day, lang, h24))
                    .collect::<Vec<_>>()
                    .join(" · ");
                row(ui, glyph::BELL, &mut |ui| {
                    ui.add(egui::Label::new(RichText::new(&text).color(pal.text)).wrap());
                });
            }
            let location = ev.location.trim();
            if !location.is_empty() {
                row(ui, glyph::LOCATION, &mut |ui| {
                    if model::is_meeting_url(location) || location.starts_with("http") {
                        if ui.link(location).clicked() {
                            open = Some(location.to_string());
                        }
                    } else {
                        ui.add(egui::Label::new(RichText::new(location).color(pal.text)).wrap());
                    }
                });
            }

            ui.add_space(4.0);
            if let Some(url) = &ev.join_url {
                let w = ui.available_width();
                if primary_button(ui, tr(lang, T::Join), &pal, w).on_hover_text(url).clicked() {
                    open = Some(url.clone());
                }
                ui.add_space(4.0);
            }
            if ev.web_url.is_some() || ev.join_url.is_some() {
                ui.horizontal(|ui| {
                    if let Some(url) = &ev.web_url {
                        if ui.button(widgets::glyph_text(glyph::OPEN, tr(lang, T::OpenInBrowser))).clicked() {
                            open = Some(url.clone());
                        }
                    }
                    if let Some(url) = &ev.join_url {
                        let label = if just_copied {
                            widgets::glyph_text(glyph::CHECK, copied_text)
                        } else {
                            widgets::glyph_text(glyph::COPY, tr(lang, T::CopyLink))
                        };
                        if ui.button(label).on_hover_text(url).clicked() {
                            copy = Some(url.clone());
                        }
                    }
                });
            }

            if editable {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if ui.button(widgets::glyph_text(glyph::EDIT, tr(lang, T::Edit))).clicked() {
                            start_edit = true;
                        }
                        let (text, color) = if confirm && !ev.recurring {
                            (tr(lang, T::ConfirmDelete), pal.error)
                        } else {
                            (tr(lang, T::Delete), pal.text)
                        };
                        let mut label = widgets::glyph_text(glyph::DELETE, text);
                        label.sections.iter_mut().for_each(|s| s.format.color = color);
                        if ui.button(label).clicked() {
                            delete = true;
                        }
                    });
                    if busy {
                        ui.add(egui::Spinner::new().size(14.0));
                    }
                });
                if let (Some(deleting), false) = (prompt, busy) {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(theme::line(pal.border))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let ask = if deleting { T::DeleteRecurringAsk } else { T::EditRecurringAsk };
                            ui.add(egui::Label::new(RichText::new(tr(lang, ask)).color(pal.text)).wrap());
                            ui.add_space(6.0);
                            let color = if deleting { pal.error } else { pal.text };
                            let w = ui.available_width();
                            let choice = |ui: &mut Ui, key: T| {
                                ui.add(egui::Button::new(RichText::new(tr(lang, key)).color(color)).min_size(vec2(w, 30.0))).clicked()
                            };
                            let mut picked = None;
                            if can_one && choice(ui, T::OnlyThisEvent) {
                                picked = Some(Scope::One);
                            }
                            if can_all && choice(ui, T::AllEvents) {
                                picked = Some(Scope::All);
                            }
                            if ui.add(egui::Button::new(tr(lang, T::Cancel)).min_size(vec2(w, 30.0))).clicked() {
                                cancel_prompt = true;
                            }
                            match (picked, deleting) {
                                (Some(s), true) => delete_scope = Some(s),
                                (Some(s), false) => edit_scope = Some(s),
                                _ => {}
                            }
                        });
                }
            } else if editable_account && ev.recurring {
                ui.add_space(2.0);
                widgets::hint(ui, tr(lang, T::RecurringNoEdit), &pal);
            }
            if let Some(err) = &error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).font(theme::font(12.0)).color(pal.error));
            }

            let description = strip_html(&ev.description);
            if !description.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new(tr(lang, T::Description)).font(theme::semibold(13.0)).color(pal.dim));
                ui.add_space(2.0);
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(theme::line(pal.border))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(&description).font(theme::font(13.0)).color(pal.text)).wrap());
                    });
            }
            ui.add_space(12.0);
        });

        if let Some(url) = open {
            platform::open_url(&url);
        }
        if cancel_prompt {
            self.series_prompt = None;
        }
        if start_edit {
            if ev.recurring {
                self.series_prompt = Some(false);
            } else {
                self.start_edit_event(&ev, Scope::All);
                return;
            }
        }
        if let Some(scope) = edit_scope {
            self.series_prompt = None;
            self.start_edit_event(&ev, scope);
            return;
        }
        if delete {
            if ev.recurring {
                self.series_prompt = Some(true);
            } else if !self.confirm_delete {
                self.confirm_delete = true;
            } else {
                self.confirm_delete = false;
                delete_scope = Some(Scope::All);
            }
        }
        if let (Some(scope), true, Some(job)) = (delete_scope, ev.source.is_some(), self.job_for(&ev.account_id)) {
            self.series_prompt = None;
            self.details_busy = true;
            self.details_error = None;
            let repaint = ctx.clone();
            sync::change_event(job, ev.clone(), None, scope, self.msg_tx.clone(), move || repaint.request_repaint());
        }
        if let Some(url) = copy {
            ctx.copy_text(url);
            let until = now + 2.0;
            self.flash = Some((copied_text.to_string(), until));
        }
    }
}
