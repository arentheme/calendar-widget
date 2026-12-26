use super::widgets::{elided, holiday_badge, holiday_logo, paint_logo, primary_button, provider_badge, text_field};
use super::{App, View};
use crate::config::{new_id, Account, ProviderKind, Secret};
use crate::i18n::{tr, Lang, T};
use crate::providers::{Job, CALDAV_PRESETS, ICLOUD_URL};
use crate::theme::{self, Palette};
use crate::{oauth, platform, sync};
use eframe::egui::{self, pos2, vec2, CornerRadius, CursorIcon, Rect, Response, RichText, Sense, Ui};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub struct AddForm {
    pub kind: Option<ProviderKind>,
    pub url: String,
    pub username: String,
    pub password: String,
    pub name: String,
    pub holidays: bool,
    pub country: Option<usize>,
    pub countries: Vec<(usize, String)>,
    pub busy: bool,
    pub cancel: Option<Arc<AtomicBool>>,
    pub error: Option<String>,
}

impl App {
    pub(super) fn add_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let (pal, lang) = (self.pal, self.lang);
        if self.sub_header(ui, ctx, tr(lang, T::AddAccount)) && !self.add.busy {
            if self.add.kind.is_some() {
                self.add = AddForm::default();
            } else {
                let back = if self.store.config.accounts.is_empty() { View::Main } else { View::Settings };
                self.set_view(back);
            }
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match self.add.kind {
                None => {
                    ui.label(RichText::new(tr(lang, T::ChooseProvider)).color(pal.dim));
                    ui.add_space(6.0);
                    for kind in ProviderKind::ALL {
                        if provider_tile(ui, kind, lang, &pal).clicked() {
                            self.add = AddForm { kind: Some(kind), ..Default::default() };
                        }
                        ui.add_space(6.0);
                    }
                    let holidays = tile(ui, &pal, tr(lang, T::ProvHolidays), tr(lang, T::ProvHolidaysDesc), |ui, r| {
                        egui::Image::new(holiday_logo()).paint_at(ui, r);
                    });
                    if holidays.clicked() {
                        self.add = holiday_form();
                    }
                }
                Some(kind) => self.add_form(ui, kind),
            }
        });
    }

    fn add_form(&mut self, ui: &mut Ui, kind: ProviderKind) {
        let (pal, lang) = (self.pal, self.lang);
        let holidays = self.add.holidays;
        ui.horizontal(|ui| {
            if holidays {
                holiday_badge(ui, 28.0);
                ui.label(RichText::new(tr(lang, T::ProvHolidays)).font(theme::semibold(16.0)).color(pal.text));
            } else {
                provider_badge(ui, kind, 28.0, &pal);
                ui.label(RichText::new(kind.name()).font(theme::semibold(16.0)).color(pal.text));
            }
        });
        ui.add_space(8.0);

        let busy = self.add.busy;
        let mut config_changed = false;
        let form = &mut self.add;
        let cfg = &mut self.store.config;
        let oauth = matches!(kind, ProviderKind::Google | ProviderKind::Microsoft);

        ui.add_enabled_ui(!busy, |ui| match kind {
            ProviderKind::Google | ProviderKind::Microsoft => {
                let desc = if kind == ProviderKind::Google { T::ProvGoogleDesc } else { T::ProvMicrosoftDesc };
                ui.label(RichText::new(tr(lang, desc)).color(pal.dim));
                let missing = if kind == ProviderKind::Google {
                    cfg.google_creds().id.is_empty()
                } else {
                    cfg.microsoft_creds().id.is_empty()
                };
                if missing {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr(lang, T::DevCredsHint)).font(theme::font(12.0)).color(pal.dim));
                    if kind == ProviderKind::Google {
                        config_changed |= text_field(ui, tr(lang, T::ClientId), &mut cfg.google_client_id, false);
                        config_changed |= text_field(ui, tr(lang, T::ClientSecret), &mut cfg.google_client_secret, true);
                    } else {
                        config_changed |= text_field(ui, tr(lang, T::ClientId), &mut cfg.microsoft_client_id, false);
                    }
                }
            }
            ProviderKind::ICloud => {
                text_field(ui, tr(lang, T::AppleId), &mut form.username, false);
                text_field(ui, tr(lang, T::AppPassword), &mut form.password, true);
                ui.label(RichText::new(tr(lang, T::ICloudHint)).font(theme::font(12.0)).color(pal.dim));
                if ui.link("account.apple.com").clicked() {
                    platform::open_url("https://account.apple.com/account/manage");
                }
            }
            ProviderKind::CalDav => {
                ui.label(tr(lang, T::Preset));
                let selected = CALDAV_PRESETS
                    .iter()
                    .find(|(_, url)| *url == form.url)
                    .map(|(n, _)| *n)
                    .unwrap_or(tr(lang, T::Custom));
                egui::ComboBox::from_id_salt("preset").selected_text(selected).width(ui.available_width()).show_ui(ui, |ui| {
                    for (name, url) in CALDAV_PRESETS {
                        if ui.selectable_label(form.url == *url, *name).clicked() {
                            form.url = url.to_string();
                        }
                    }
                });
                ui.add_space(4.0);
                text_field(ui, tr(lang, T::ServerUrl), &mut form.url, false);
                text_field(ui, tr(lang, T::Username), &mut form.username, false);
                text_field(ui, tr(lang, T::Password), &mut form.password, true);
                ui.label(RichText::new(tr(lang, T::CalDavHint)).font(theme::font(12.0)).color(pal.dim));
            }
            ProviderKind::Ics if form.holidays => {
                ui.label(RichText::new(tr(lang, T::ProvHolidaysDesc)).color(pal.dim));
                ui.add_space(6.0);
                ui.label(tr(lang, T::Country));
                let selected = form
                    .country
                    .and_then(|c| form.countries.iter().find(|(i, _)| *i == c))
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("country").selected_text(selected).width(ui.available_width()).height(320.0).show_ui(ui, |ui| {
                    for (i, name) in &form.countries {
                        if ui.selectable_label(form.country == Some(*i), name).clicked() {
                            form.country = Some(*i);
                        }
                    }
                });
            }
            ProviderKind::Ics => {
                ui.label(RichText::new(tr(lang, T::ProvIcsDesc)).color(pal.dim));
                text_field(ui, tr(lang, T::IcsUrl), &mut form.url, false);
                text_field(ui, tr(lang, T::DisplayName), &mut form.name, false);
            }
        });

        ui.add_space(12.0);
        let ready = match kind {
            ProviderKind::Google => !cfg.google_creds().id.is_empty(),
            ProviderKind::Microsoft => !cfg.microsoft_creds().id.is_empty(),
            ProviderKind::ICloud => !form.username.trim().is_empty() && !form.password.is_empty(),
            ProviderKind::CalDav => !form.url.trim().is_empty() && !form.username.trim().is_empty(),
            ProviderKind::Ics if form.holidays => form.country.is_some(),
            ProviderKind::Ics => !form.url.trim().is_empty(),
        };

        let mut start = false;
        if busy {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(16.0));
                let text = if oauth { tr(lang, T::WaitingBrowser) } else { tr(lang, T::Connecting) };
                ui.label(RichText::new(text).color(pal.dim));
            });
            if oauth && ui.button(tr(lang, T::Cancel)).clicked() {
                if let Some(c) = &form.cancel {
                    c.store(true, Ordering::Relaxed);
                }
            }
        } else {
            let label = if oauth { tr(lang, T::SignIn) } else { tr(lang, T::Connect) };
            let w = ui.available_width();
            start = ui.add_enabled_ui(ready, |ui| primary_button(ui, label, &pal, w)).inner.clicked();
        }
        if let Some(err) = &form.error {
            ui.add_space(6.0);
            ui.label(RichText::new(err).font(theme::font(12.0)).color(pal.error));
        }

        if config_changed {
            self.store.save_config();
            self.push_jobs();
        }
        if start {
            self.start_connect(kind);
        }
    }

    fn start_connect(&mut self, kind: ProviderKind) {
        let cfg = &self.store.config;
        let f = &mut self.add;
        let mut account = Account {
            id: new_id(),
            kind,
            label: String::new(),
            server_url: String::new(),
            username: String::new(),
            calendars: Vec::new(),
        };
        let mut secret = Secret::default();
        match kind {
            ProviderKind::Google | ProviderKind::Microsoft => {}
            ProviderKind::ICloud => {
                account.server_url = ICLOUD_URL.into();
                account.username = f.username.trim().into();
                account.label = account.username.clone();
                secret.password = Some(f.password.trim().replace(' ', ""));
            }
            ProviderKind::CalDav => {
                account.server_url = f.url.trim().into();
                account.username = f.username.trim().into();
                let host = url::Url::parse(&account.server_url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or_else(|| account.server_url.clone());
                account.label = format!("{} · {}", account.username, host);
                secret.password = Some(f.password.clone());
            }
            ProviderKind::Ics if f.holidays => {
                let Some(country) = f.country.and_then(|i| crate::holidays::COUNTRIES.get(i)) else { return };
                account.server_url = country.url(self.lang);
            }
            ProviderKind::Ics => {
                account.server_url = f.url.trim().into();
                account.label = f.name.trim().into();
            }
        }

        let job = Job { account, secret, google: cfg.google_creds(), microsoft: cfg.microsoft_creds(), range: self.range };
        let cancel = Arc::new(AtomicBool::new(false));
        f.cancel = Some(cancel.clone());
        f.busy = true;
        f.error = None;

        let done_page = tr(self.lang, T::SignedInPage).to_string();
        let repaint = self.ctx.clone();
        sync::connect(job, self.msg_tx.clone(), move || repaint.request_repaint(), move |job| {
            let (spec, creds) = match job.account.kind {
                ProviderKind::Google => (&oauth::GOOGLE, job.google.clone()),
                ProviderKind::Microsoft => (&oauth::MICROSOFT, job.microsoft.clone()),
                _ => return Ok(()),
            };
            job.secret = oauth::authorize(spec, &creds, &cancel, &done_page)?.into_secret();
            Ok(())
        });
    }
}

fn holiday_form() -> AddForm {
    use crate::holidays::{default_country, COUNTRIES};
    let mut countries: Vec<(usize, String)> = COUNTRIES.iter().enumerate().map(|(i, c)| (i, c.name())).collect();
    countries.sort_by_key(|(_, n)| n.to_lowercase());
    let country = default_country().and_then(|d| COUNTRIES.iter().position(|c| std::ptr::eq(c, d)));
    AddForm { kind: Some(ProviderKind::Ics), holidays: true, country, countries, ..Default::default() }
}

fn tile(ui: &mut Ui, pal: &Palette, name: &str, desc: &str, logo: impl FnOnce(&Ui, Rect)) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(rect, CornerRadius::same(8), theme::lerp_color(pal.surface, pal.hover, t));
    ui.painter().rect_stroke(rect, CornerRadius::same(8), theme::line(pal.border), egui::StrokeKind::Inside);
    logo(ui, Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(32.0, 32.0)));
    let max_w = rect.width() - 68.0;
    let x = rect.left() + 56.0;
    let g = elided(ui, name, theme::semibold(14.0), pal.text, max_w);
    ui.painter().galley(pos2(x, rect.top() + 10.0), g, pal.text);
    let g = elided(ui, desc, theme::font(12.0), pal.dim, max_w);
    ui.painter().galley(pos2(x, rect.top() + 30.0), g, pal.dim);
    resp
}

fn provider_tile(ui: &mut Ui, kind: ProviderKind, lang: Lang, pal: &Palette) -> Response {
    let desc = match kind {
        ProviderKind::Google => tr(lang, T::ProvGoogleDesc),
        ProviderKind::Microsoft => tr(lang, T::ProvMicrosoftDesc),
        ProviderKind::ICloud => tr(lang, T::ProvICloudDesc),
        ProviderKind::CalDav => tr(lang, T::ProvCalDavDesc),
        ProviderKind::Ics => tr(lang, T::ProvIcsDesc),
    };
    let name = if kind == ProviderKind::Ics { tr(lang, T::ProvIcs) } else { kind.name() };
    tile(ui, pal, name, desc, |ui, r| paint_logo(ui, r, kind, pal))
}
