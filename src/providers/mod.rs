mod caldav;
mod google;
mod ics;
mod ics_edit;
mod microsoft;

use crate::config::{Account, ClientCreds, ProviderKind, Secret};
use crate::model::{Event, FetchRange, NewEvent, Scope};
use crate::oauth::{OAuthSpec, Session};
use anyhow::Result;
use std::sync::Mutex;

pub const ICLOUD_URL: &str = "https://caldav.icloud.com/";

pub const CALDAV_PRESETS: &[(&str, &str)] = &[
    ("Nextcloud", "https://your-server/remote.php/dav"),
    ("Fastmail", "https://caldav.fastmail.com/dav/"),
    ("Yahoo", "https://caldav.calendar.yahoo.com/"),
    ("mailbox.org", "https://dav.mailbox.org/caldav/"),
    ("Zoho", "https://calendar.zoho.com/caldav/"),
    ("GMX", "https://caldav.gmx.net/"),
    ("Yandex", "https://caldav.yandex.ru/"),
];

#[derive(Clone)]
pub struct Job {
    pub account: Account,
    pub secret: Secret,
    pub google: ClientCreds,
    pub microsoft: ClientCreds,
    pub range: FetchRange,
}

#[derive(Clone, Debug)]
pub struct DiscoveredCalendar {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub default_enabled: bool,
    pub writable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SyncOutput {
    pub label: Option<String>,
    pub calendars: Vec<DiscoveredCalendar>,
    pub events: Vec<Event>,
}

pub fn sync(job: &mut Job) -> Result<SyncOutput> {
    match job.account.kind {
        ProviderKind::Google => google::sync(job),
        ProviderKind::Microsoft => microsoft::sync(job),
        ProviderKind::ICloud | ProviderKind::CalDav => caldav::sync(job),
        ProviderKind::Ics => ics::sync(job),
    }
}

pub fn create_event(job: &mut Job, event: &NewEvent) -> Result<()> {
    match job.account.kind {
        ProviderKind::Google => google::create(job, event),
        ProviderKind::Microsoft => microsoft::create(job, event),
        ProviderKind::ICloud | ProviderKind::CalDav => caldav::create(job, event),
        ProviderKind::Ics => anyhow::bail!("Internet calendars are read-only"),
    }
}

pub fn can_edit(kind: ProviderKind) -> bool {
    !matches!(kind, ProviderKind::Ics)
}

pub fn update_event(job: &mut Job, original: &Event, event: &NewEvent, scope: Scope) -> Result<()> {
    let source = original.source.as_deref().ok_or_else(|| anyhow::anyhow!("This event cannot be edited"))?;
    match job.account.kind {
        ProviderKind::ICloud | ProviderKind::CalDav => caldav::update(job, source, event, original, scope),
        ProviderKind::Google => google::update(job, source, event, original, scope),
        ProviderKind::Microsoft => microsoft::update(job, source, event, original, scope),
        ProviderKind::Ics => anyhow::bail!("Internet calendars are read-only"),
    }
}

pub fn delete_event(job: &mut Job, original: &Event, scope: Scope) -> Result<()> {
    let source = original.source.as_deref().ok_or_else(|| anyhow::anyhow!("This event cannot be deleted"))?;
    match job.account.kind {
        ProviderKind::ICloud | ProviderKind::CalDav => caldav::delete(job, source, original, scope),
        ProviderKind::Google => {
            let id = match (scope, &original.series_id) {
                (Scope::All, Some(series)) => series.as_str(),
                _ => source,
            };
            google::delete(job, id, &original.calendar_id)
        }
        ProviderKind::Microsoft => {
            let id = match (scope, &original.series_id) {
                (Scope::All, Some(series)) => series.as_str(),
                _ => source,
            };
            microsoft::delete(job, id)
        }
        ProviderKind::Ics => anyhow::bail!("Internet calendars are read-only"),
    }
}

pub fn can_edit_series(kind: ProviderKind, ev: &Event) -> bool {
    match kind {
        ProviderKind::ICloud | ProviderKind::CalDav => ev.source.is_some(),
        ProviderKind::Google | ProviderKind::Microsoft => ev.series_id.is_some(),
        ProviderKind::Ics => false,
    }
}

pub fn can_edit_occurrence(kind: ProviderKind, ev: &Event) -> bool {
    match kind {
        ProviderKind::ICloud | ProviderKind::CalDav => ev.source.is_some() && ev.recurrence_id.is_some(),
        ProviderKind::Google | ProviderKind::Microsoft => ev.source.is_some(),
        ProviderKind::Ics => false,
    }
}

pub fn random_id() -> String {
    let mut buf = [0u8; 12];
    let _ = getrandom::getrandom(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn calendar_enabled(account: &Account, id: &str, default: bool) -> bool {
    account.calendars.iter().find(|c| c.id == id).map(|c| c.enabled).unwrap_or(default)
}

fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|s| {
        let handles: Vec<_> = items.iter().map(|it| s.spawn(|| f(it))).collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

fn fetch_parallel<C: Sync>(
    agent: &ureq::Agent,
    spec: &'static OAuthSpec,
    creds: &ClientCreds,
    secret: &mut Secret,
    calendars: &[C],
    fetch: impl Fn(&mut Session, &C) -> Result<Vec<Event>> + Sync,
) -> Result<Vec<Event>> {
    let shared = Mutex::new(secret.clone());
    let results = parallel(calendars, |cal| {
        let mut local = shared.lock().map(|s| s.clone()).unwrap_or_default();
        let result = fetch(&mut Session { agent, spec, creds, secret: &mut local }, cal);
        if let Ok(mut best) = shared.lock() {
            if local.expires_at > best.expires_at {
                *best = local;
            }
        }
        result
    });
    *secret = shared.into_inner().unwrap_or_default();
    collect_events(results)
}

fn collect_events(results: Vec<Result<Vec<Event>>>) -> Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut first_err = None;
    let mut any_ok = results.is_empty();
    for r in results {
        match r {
            Ok(mut ev) => {
                any_ok = true;
                events.append(&mut ev);
            }
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    match (any_ok, first_err) {
        (false, Some(e)) => Err(e),
        _ => Ok(events),
    }
}
