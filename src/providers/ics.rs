use super::{DiscoveredCalendar, Job, SyncOutput};
use crate::{ical, net};
use anyhow::{Context, Result};

const FEED_ID: &str = "feed";

pub fn sync(job: &mut Job) -> Result<SyncOutput> {
    let source = job.account.server_url.trim();
    let text = if source.starts_with("webcal") || source.starts_with("http://") || source.starts_with("https://") {
        fetch_feed(source)?
    } else {
        std::fs::read_to_string(source).with_context(|| format!("Cannot read {source}"))?
    };

    let parsed = ical::parse(&text);
    if parsed.events.is_empty() && !text.contains("BEGIN:VCALENDAR") {
        anyhow::bail!("This address does not return an iCalendar file");
    }
    let events = ical::expand(&parsed, &job.range, &job.account.id, FEED_ID);
    let name = parsed.name.clone().unwrap_or_else(|| job.account.label.clone());
    Ok(SyncOutput {
        label: parsed.name.clone(),
        calendars: vec![DiscoveredCalendar {
            id: FEED_ID.into(),
            name,
            color: parsed.color.filter(|c| c.starts_with('#') && c.len() >= 7).map(|c| c[..7].to_string()),
            default_enabled: true,
            writable: false,
        }],
        events,
    })
}

pub(super) fn fetch_feed(url: &str) -> Result<String> {
    let url = url.trim();
    match url.strip_prefix("webcals://").or_else(|| url.strip_prefix("webcal://")) {
        Some(rest) => download(&format!("https://{rest}")),
        None => download(url),
    }
}

fn download(url: &str) -> Result<String> {
    let resp = net::agent(true).get(url).call().map_err(net::error)?;
    net::read_body(resp)
}
